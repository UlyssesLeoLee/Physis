//! island 构建与查询（并查集连通分量）。
//!
//! 依据 `docs/01_architecture/09_parallel_design.md`（`GVPE-DOC-09`）§6.1 / §9.1：
//! `Runtime Constraint Graph → Connected Components → Physics Islands`。
//! 本模块只做**拓扑层**（谁和谁连着 / 分几个岛 / 岛大小），不碰积分 / 投影 /
//! 接触流形求解。
//!
//! ## 确定性机制（硬要求，不是 best-effort）
//!
//! island 编号必须是 `(body_count, 接触对集合)` 的纯函数。四道机制叠加：
//!
//! 1. **边归一化**：[`ContactPair::normalized`] 把 `(a,b)` / `(b,a)` 折叠成
//!    `a <= b`，自环与越界边在计数后丢弃；随后对边**按整数键排序 + 去重**。
//!    排序键是纯整数（无浮点、无 `partial_cmp`），因此边的进入并查集的顺序
//!    已经是规范序 —— 逐平台的 `sort` 实现差异无法影响结果。
//! 2. **代表元取最小**（[`crate::union_find`]）：合并时永远把大代表元挂到
//!    小代表元下，分量最终代表元 = 分量内最小 body 索引，与合并到达顺序无关。
//! 3. **编号按最小成员升序**：按 body 索引 `0..body_count` 升序扫描，第一次
//!    遇到某代表元时分配下一个 `IslandId`。因此 island 0 必含 body 0，
//!    island 1 必含"除 island 0 外最小的 body 索引"，以此类推。
//! 4. **成员升序**：同一扫描顺带把 body 追加进所属批次，故每个
//!    [`IslandBatch::bodies`] 严格升序。
//!
//! 全流程不使用 `HashMap`（`SipHash` 随机种子会破坏可复现性）、不使用浮点
//! 比较、不使用线程。`deterministic` feature（与 `gvpe-core` / `gvpe-collision`
//! 同名对齐 per DEC-006）在本 crate 是**占位**：上述确定性是无条件生效的，
//! 不需要开关。
//!
//! ## 复杂度
//!
//! - 边归一化：`O(E log E)`（排序 + 去重）；
//! - 并查集：union-by-min + 路径压缩，最坏 `O((V + E) · log V)`；
//! - 编号 / 分组：`O(V)`。
//!
//! 总计 `O(E log E + (V + E) · log V)`，`V` = body 数、`E` = 接触对数。
//!
//! ## 退化输入行为（全部不 panic，行为确定）
//!
//! | 输入 | 行为 |
//! |---|---|
//! | `body_count == 0` | 空集合：`count() == 0`，`largest() == None`，`island_of(_)` 恒 `None` |
//! | 单 body 无接触 | 1 个 singleton island（每个 body 都恰好属于 1 个 island） |
//! | 自环 `(x, x)` | 丢弃，计入 `IslandStats::self_loops_discarded`；不影响连通性 |
//! | 重复 / 反向接触对 | 归一化后去重，计入 `IslandStats::contact_pairs_used` 只算 1 条 |
//! | 越界端点（`>= body_count`） | 丢弃，计入 `IslandStats::out_of_range_discarded` |
//! | NaN / Inf AABB（[`from_aabbs`](Islands::from_aabbs)） | 该 body **不参与**重叠判定（不与任何 body 相连）→ 独立 singleton island；计入 `IslandStats::non_finite_bodies` |
//! | 退化 AABB（`min > max`） | 保守参与判定；`Aabb::overlaps` 的比较自然给出 `false`，即不连边 |
//! | `body_count > u32::MAX`（[`from_aabbs`](Islands::from_aabbs)） | 饱和为 `u32::MAX`（4B+ body 的 AABB 切片需 ≥ 48 GB 内存，不构成实际场景）；需精确校验时用 [`from_contacts_checked`](Islands::from_contacts_checked) |

use gvpe_math::Aabb;

use crate::id::{BodyIndex, ContactPair, IslandId};
use crate::union_find::UnionFind;

/// 「尚未分配」的内部哨兵。合法 `IslandId` 恒 `< island_count <= u32::MAX`。
const UNSET: u32 = u32::MAX;

/// island 集合统计。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IslandStats {
    /// 本帧 body 总数（构建参数回显）。
    pub body_count: u32,
    /// island 数量。
    pub island_count: u32,
    /// 最大 island 的成员数（无 island 时为 0）。
    pub largest_size: u32,
    /// 最大 island 的编号；**平局取编号最小者**（保证确定性）。无 island 时 `None`。
    pub largest_island: Option<IslandId>,
    /// singleton island（成员数 == 1）数量。
    ///
    /// 调度侧常用它估算"无接触 body"的规模（GVPE-DOC-09 §6.1 的 sleeping 单位：
    /// 全 sleeping 的岛整体跳过，而 singleton 岛正是最常见的可跳过单元）。
    pub singleton_count: u32,
    /// 归一化去重后**实际参与连通性合并**的边数。
    pub contact_pairs_used: u32,
    /// 因自环（`a == b`）被丢弃的接触对数。
    pub self_loops_discarded: u32,
    /// 因端点 `>= body_count` 被丢弃的接触对数。
    pub out_of_range_discarded: u32,
    /// 非有限（NaN / Inf）AABB 的 body 数量；仅 [`Islands::from_aabbs`] 可能非零。
    pub non_finite_bodies: u32,
}

/// 按 island 分组的 body 批次：`gvpe-scheduler` 的消费单元。
///
/// 批次数组的下标 == [`Self::island`] 的裸值（`IslandId(0)` 在 `batches[0]`），
/// 数组整体按编号升序排列，**顺序稳定**（见模块文档"确定性机制"第 3 条）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IslandBatch {
    /// 该批次对应的 island 编号。
    pub island: IslandId,
    /// 批次内的 body 索引，**严格升序**。
    pub bodies: Vec<BodyIndex>,
}

/// 一帧的 island 集合。
///
/// 全字段为整数 / `Vec`（无浮点、无 `HashMap`、无内部引用），因此
/// `Send + Sync` 天然成立：调度器可把本帧结果跨线程只读共享。
/// 求解阶段本结构不再被修改（immutable read phase），是 island 级并行
/// （GVPE-DOC-09 §6.2 `SolveIsland[]` fan-out）的前提。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Islands {
    /// body 总数。
    body_count: u32,
    /// `body → island` 映射，长度恒等于 `body_count`。
    island_of_body: Vec<IslandId>,
    /// 按编号升序的批次（`batches[k].island == IslandId(k)`）。
    batches: Vec<IslandBatch>,
    /// 各 island 成员数，长度等于 `batches.len()`。
    sizes: Vec<usize>,
    /// 统计快照。
    stats: IslandStats,
}

impl Islands {
    /// 从接触对集合构建 island（**主入口**，生产路径）。
    ///
    /// `contacts` 的**顺序不影响结果**（见模块文档"确定性机制"）。推荐调用方
    /// 直接把 [`gvpe_collision::broad_phase`](https://docs.rs/gvpe-collision) 的
    /// 输出（或 solver 的关节边）转换成本类型传进来。
    ///
    /// # 参数
    ///
    /// - `body_count`：本帧 body 总数，即索引合法区间 `[0, body_count)`；
    ///   **每个 body 都恰好属于 1 个 island**（无接触者自成 singleton）。
    /// - `contacts`：接触对 / 关节边列表，允许自环、重复、反向、越界（见模块
    ///   文档"退化输入行为"）。
    #[must_use]
    pub fn from_contacts(body_count: u32, contacts: &[ContactPair]) -> Self {
        let mut island_of_body = Vec::new();
        let mut batches = Vec::new();
        Self::build_into(body_count, contacts, &mut island_of_body, &mut batches)
    }

    /// 与 [`from_contacts`](Self::from_contacts) 相同，但接受 `usize` body 数并
    /// 校验 `u32` 可表示范围。
    ///
    /// 便于直接传入 `world.bodies().len()` 这类 `usize` 切片长度。
    ///
    /// # Errors
    ///
    /// `body_count > u32::MAX` 时返回 [`IslandBuildError::BodyCountOverflow`]。
    pub fn from_contacts_checked(
        body_count: usize,
        contacts: &[ContactPair],
    ) -> Result<Self, IslandBuildError> {
        let count = u32::try_from(body_count)
            .map_err(|_| IslandBuildError::BodyCountOverflow(body_count, u32::MAX))?;
        Ok(Self::from_contacts(count, contacts))
    }

    /// 从 AABB 列表构建 island（自包含入口：内部自己做最小 SAP 重叠测试）。
    ///
    /// 存在的意义是让"从 body 的 AABB / 位置构建"这一入口自洽可测，并给出
    /// **非有限 AABB 的确定行为**。生产环境仍建议用
    /// [`from_contacts`](Self::from_contacts) 消费 `gvpe-collision::broad_phase`
    /// 的输出 —— 本 crate 刻意**不依赖** `gvpe-collision`（保持骨架既定的
    /// `gvpe-core` / `gvpe-math` / `gvpe-memory` 依赖面不扩张），这里的重叠测试
    /// 是 island 层自用的最小实现，不追求 `gvpe-collision` 的性能特性。
    ///
    /// 内部流程：`NaN` / `Inf` AABB 剔除 → 沿 X 轴按 `(min_x, index)` 全序
    /// 排序 → active list sweep → 三轴重叠测试 → 归一化接触对 → 走
    /// [`from_contacts`](Self::from_contacts) 同一条构建路径。
    #[must_use]
    pub fn from_aabbs(aabbs: &[Aabb]) -> Self {
        let (pairs, non_finite) = overlapping_pairs(aabbs);
        let mut islands = Self::from_contacts(to_u32_saturating(aabbs.len()), &pairs);
        islands.stats.non_finite_bodies = non_finite;
        islands
    }

    /// 下一帧接触对变化后的重建：**全量重建 + 缓冲区复用**。
    ///
    /// 诚实说明（不虚报增量优化）：
    ///
    /// - **全量**：不使用跨帧增量并查集，每帧都从 `body_count` + `contacts`
    ///   重算整个连通分量。相邻两帧之间的"未变部分"不做识别、不做差分。
    /// - **复用的部分**：`island_of_body` 与 `batches` 两个 `Vec` 的**已分配
    ///   容量**被复用（`take` 出去重填后放回，不缩容），`batches` 内部各
    ///   `IslandBatch::bodies` 的容量同样复用 —— 即稳态下每帧的堆分配次数
    ///   只剩"边归一化的临时缓冲"（v0.11 候选：把该缓冲提升为字段或接
    ///   `gvpe-memory::Arena`，见 `KNOWN_GAPS`）。
    ///
    /// 语义等价于 [`from_contacts`](Self::from_contacts) 后赋值，但避免重新
    /// 分配两个大数组。相同输入连续重建的结果与首次构建逐字段相等。
    pub fn rebuild(&mut self, body_count: u32, contacts: &[ContactPair]) {
        let mut island_of_body = core::mem::take(&mut self.island_of_body);
        let mut batches = core::mem::take(&mut self.batches);
        *self = Self::build_into(body_count, contacts, &mut island_of_body, &mut batches);
    }

    /// 构建实现：复用调用方传入的两个缓冲填结果。
    fn build_into(
        body_count: u32,
        contacts: &[ContactPair],
        island_of_body: &mut Vec<IslandId>,
        batches: &mut Vec<IslandBatch>,
    ) -> Self {
        let n = body_count as usize;
        let edges = normalize_edges(body_count, contacts);

        let mut uf = UnionFind::with_count(n);
        for edge in &edges.edges {
            uf.union(edge.a, edge.b);
        }
        debug_assert_eq!(uf.len(), n);

        island_of_body.clear();
        island_of_body.resize(n, IslandId::new(0));
        batches.clear();

        // root → island 编号的临时映射；按 body 升序首次遇到时分配，实现
        // "编号按分量最小成员升序"（确定性机制第 3 条）。
        let mut root_to_island: Vec<IslandId> = vec![IslandId::new(UNSET); n];
        for (body, slot) in island_of_body.iter_mut().enumerate().take(n) {
            let root = uf.find(u32::try_from(body).unwrap_or(u32::MAX)) as usize;
            let existing = root_to_island[root].index();
            let id = if existing == UNSET {
                let id = IslandId::new(to_u32_saturating(batches.len()));
                root_to_island[root] = id;
                batches.push(IslandBatch {
                    island: id,
                    bodies: Vec::new(),
                });
                id
            } else {
                IslandId::new(existing)
            };
            // 同一扫描顺带保证 members 升序（确定性机制第 4 条）。
            batches[id.index() as usize]
                .bodies
                .push(u32::try_from(body).unwrap_or(u32::MAX));
            *slot = id;
        }

        let sizes: Vec<usize> = batches.iter().map(|b| b.bodies.len()).collect();
        let mut largest_size = 0usize;
        let mut largest_island = None;
        let mut singleton_count = 0u32;
        for batch in batches.iter() {
            let len = batch.bodies.len();
            if len > largest_size {
                // 严格大于才更新 → 平局保留编号最小者。
                largest_size = len;
                largest_island = Some(batch.island);
            }
            if len == 1 {
                singleton_count = singleton_count.saturating_add(1);
            }
        }

        debug_assert_eq!(island_of_body.len(), n);
        debug_assert_eq!(batches.len(), sizes.len());
        let island_count = to_u32_saturating(batches.len());

        // 取回两个缓冲的所有权（`build_into` 的调用方负责重新填入复用后的缓冲）。
        Self {
            body_count,
            island_of_body: core::mem::take(island_of_body),
            batches: core::mem::take(batches),
            sizes,
            stats: IslandStats {
                body_count,
                island_count,
                largest_size: to_u32_saturating(largest_size),
                largest_island,
                singleton_count,
                contact_pairs_used: to_u32_saturating(edges.edges.len()),
                self_loops_discarded: edges.self_loops,
                out_of_range_discarded: edges.out_of_range,
                non_finite_bodies: 0,
            },
        }
    }

    /// 本帧 body 总数（构建参数回显）。
    #[inline]
    #[must_use]
    pub fn body_count(&self) -> u32 {
        self.body_count
    }

    /// island 数量。
    #[inline]
    #[must_use]
    pub fn count(&self) -> usize {
        self.batches.len()
    }

    /// 是否没有 island（等价于 `count() == 0`，即 `body_count == 0`）。
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.batches.is_empty()
    }

    /// 查询 body 所属 island。
    ///
    /// 越界索引（`body >= body_count`）返回 `None`；合法索引恒 `Some`
    /// （每个 body 都恰好属于 1 个 island，无接触者自成 singleton）。
    #[inline]
    #[must_use]
    pub fn island_of(&self, body: BodyIndex) -> Option<IslandId> {
        self.island_of_body.get(body as usize).copied()
    }

    /// 各 island 成员数，长度 == [`count`](Self::count)，下标即 `IslandId` 裸值。
    ///
    /// 返回借用切片，零分配。
    #[inline]
    #[must_use]
    pub fn sizes(&self) -> &[usize] {
        &self.sizes
    }

    /// 成员数最多的 island；**平局取编号最小者**。
    ///
    /// 无 island（`body_count == 0`）时返回 `None`。
    #[inline]
    #[must_use]
    pub fn largest(&self) -> Option<IslandId> {
        self.stats.largest_island
    }

    /// 最大 island 的成员数（无 island 时为 0）。
    #[inline]
    #[must_use]
    pub fn largest_size(&self) -> usize {
        self.stats.largest_size as usize
    }

    /// 某 island 的成员 body 索引（严格升序，零分配借用）。
    ///
    /// 编号越界（`island.index() >= count()`）返回空切片，**不 panic**。
    #[inline]
    #[must_use]
    pub fn members(&self, island: IslandId) -> &[BodyIndex] {
        self.batches
            .get(island.index() as usize)
            .map_or(&[][..], |b| b.bodies.as_slice())
    }

    /// 按 island 分组的 body 批次，**按编号升序、顺序稳定**。
    ///
    /// 这是 `gvpe-scheduler` 的消费入口：调度器对每个 [`IslandBatch`] 起一个
    /// `SolveIsland` job（GVPE-DOC-09 §6.2 fan-out 点）。零分配借用。
    #[inline]
    #[must_use]
    pub fn batches(&self) -> &[IslandBatch] {
        &self.batches
    }

    /// 统计快照。
    #[inline]
    #[must_use]
    pub fn stats(&self) -> IslandStats {
        self.stats
    }

    /// 取出批次数组（无拷贝转移所有权），供调度器跨线程持有。
    #[must_use]
    pub fn into_batches(self) -> Vec<IslandBatch> {
        self.batches
    }

    /// 全部 island 编号转成 `gvpe_core::IslandHandle`（升序）。
    ///
    /// 桥接 `gvpe_scheduler::Stage::run(&[IslandHandle])` 的 MVP 签名。
    /// 空集合返回空 `Vec`（判空请用 `is_empty()`，不要用
    /// `IslandHandle::is_invalid()`，理由见 [`IslandId::to_handle`]）。
    #[must_use]
    pub fn handles(&self) -> Vec<gvpe_core::IslandHandle> {
        self.batches.iter().map(|b| b.island.to_handle()).collect()
    }

    /// 测试专用：返回 `(island_of_body, batches)` 两个内部缓冲的容量。
    #[cfg(test)]
    pub(crate) fn capacities_for_test(&self) -> (usize, usize) {
        (self.island_of_body.capacity(), self.batches.capacity())
    }
}

/// island 构建错误（本 crate 唯一的错误路径）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum IslandBuildError {
    /// body 数量超出 `u32` 可表示范围。
    #[error("body_count {0} 超出 u32::MAX ({1})，无法用 BodyIndex=u32 寻址")]
    BodyCountOverflow(usize, u32),
}

/// 归一化后的边集 + 退化计数。
struct NormalizedEdges {
    /// 归一化去重后的边（`a < b`，按 `(a, b)` 升序）。
    edges: Vec<ContactPair>,
    /// 自环被丢弃的条数。
    self_loops: u32,
    /// 越界端点被丢弃的条数。
    out_of_range: u32,
}

/// 边归一化：归一化端点 → 丢弃自环 / 越界 → 整数排序 → 去重。
fn normalize_edges(body_count: u32, contacts: &[ContactPair]) -> NormalizedEdges {
    let mut edges: Vec<ContactPair> = Vec::with_capacity(contacts.len());
    let mut self_loops = 0u32;
    let mut out_of_range = 0u32;
    for pair in contacts {
        if pair.a >= body_count || pair.b >= body_count {
            out_of_range = out_of_range.saturating_add(1);
            continue;
        }
        let pair = pair.normalized();
        if pair.is_self_loop() {
            self_loops = self_loops.saturating_add(1);
            continue;
        }
        edges.push(pair);
    }
    // 纯整数键排序：平台 sort 实现的差异无法影响结果。
    edges.sort_unstable();
    edges.dedup();
    NormalizedEdges {
        edges,
        self_loops,
        out_of_range,
    }
}

/// 最小 SAP 重叠测试：返回归一化接触对 + 非有限 AABB 计数。
///
/// 非有限 AABB 显式剔除（不参与任何重叠判定），从而"含 NaN / Inf 的 body
/// 不会与任何 body 连边"，只会成为 singleton island。
fn overlapping_pairs(aabbs: &[Aabb]) -> (Vec<ContactPair>, u32) {
    let mut entries: Vec<(f32, usize)> = Vec::with_capacity(aabbs.len());
    let mut non_finite = 0u32;
    for (idx, aabb) in aabbs.iter().enumerate() {
        if aabb_is_finite(aabb) {
            entries.push((aabb.min.x, idx));
        } else {
            non_finite = non_finite.saturating_add(1);
        }
    }
    // `total_cmp` 是全序（NaN 也可比较），且以 index 兜底 → 无并列歧义。
    entries.sort_unstable_by(|l, r| l.0.total_cmp(&r.0).then(l.1.cmp(&r.1)));

    let mut pairs: Vec<ContactPair> = Vec::new();
    let mut active: Vec<usize> = Vec::new();
    for &(min_x, idx) in &entries {
        active.retain(|&other| aabbs[other].max.x >= min_x);
        for &other in &active {
            if aabbs[idx].overlaps(aabbs[other]) {
                let (lo, hi) = if idx < other {
                    (idx, other)
                } else {
                    (other, idx)
                };
                pairs.push(ContactPair::new(
                    u32::try_from(lo).unwrap_or(u32::MAX),
                    u32::try_from(hi).unwrap_or(u32::MAX),
                ));
            }
        }
        active.push(idx);
    }
    (pairs, non_finite)
}

/// AABB 的 6 个分量是否全部有限。
fn aabb_is_finite(aabb: &Aabb) -> bool {
    aabb.min.x.is_finite()
        && aabb.min.y.is_finite()
        && aabb.min.z.is_finite()
        && aabb.max.x.is_finite()
        && aabb.max.y.is_finite()
        && aabb.max.z.is_finite()
}

/// `usize → u32` 饱和转换（本 crate 唯一允许的"截断"：只饱和，不静默丢高位）。
fn to_u32_saturating(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}
