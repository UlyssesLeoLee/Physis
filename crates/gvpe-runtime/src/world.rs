//! `World`：帧循环与世界状态。
//!
//! 一个 [`World`] 持有一组刚体与形状规格，[`World::step`] 走完整管线：
//!
//! ```text
//! for substep in 0..substeps:
//!     1. 同步世界形状 + AABB      （位姿 → gvpe_collision::Shape / Aabb）
//!     2. 宽相                     （AABB BVH → 候选对）
//!     3. 窄相                     （候选对 → ContactManifold）
//!     4. 流形规范化               （全序排序 + 去重，消除输入顺序依赖）
//!     5. 物理岛构建               （union-find，接触边 **+ 关节边** → 连通分量）
//!     6. 外力累积                 （重力写进 accumulated_force）
//!     7. 约束行构建               （流形 + 关节 → ConstraintRow，带 warm-start）
//!     8. 求解 + 积分              （gvpe_solver::Solver，SI 迭代）
//!     9. 护栏                     （限速 + 发散守卫）
//!    10. warm-start 快照          （本帧法向冲量写回缓存）
//! ```
//!
//! ## 关节
//!
//! [`World::add_joint`] 收 [`gvpe_constraint::JointSpec`]（球窝 / 距离 / 固定 /
//! **铰链**），关节在第 7 步产出约束行、**追加在接触行之后**（与
//! `gvpe_constraint::build_frame_rows` 规定的行序一致），并在第 5 步作为
//! union-find 的边参与岛构建 —— 即**刚性相连的两个 body 必落进同一岛**。
//!
//! ## 确定性
//!
//! 步进结果**逐位可复现**：第 4 步的流形规范化把同一组接触的不同输入排列
//! 收敛到同一行序；关节侧由 [`World::add_joint`] 保证 `joint_order` 恒按
//! `compare_joint_specs` 全序有序（插入即二分定位，删除保序），两者合起来
//! 使「接触行 → 关节行」的行序与调用方的 `add_joint` 顺序无关。求解器按
//! 行序做 Gauss–Seidel 扫描（行序即语义，见 `gvpe_constraint::frame` 的模块
//! 文档）；第 2 步的宽相产出经 AABB 索引成对比较，与插入顺序无关。
//! `tests::determinism::*` 用两次独立构造的等价 `World` 逐位比对位姿与速度
//! 来守这条契约。
//!
//! ## 不做什么
//!
//! - 不并行：求解**已按岛分区 fan-out**（见 `World::solve_partitioned` 的
//!   说明），但仍是**串行**的 —— 本仓至今没有创建任何 OS 线程
//!   （`gvpe-scheduler` 的 `pool()` 返回具体 `SequentialPool`，其文档自述
//!   "不创建任何 OS 线程"）。岛级**并行**见 `KNOWN_GAPS` #2，仍开放；
//! - 不做连续碰撞检测（CCD）与穿透后回溯（speculative contacts）。

use gvpe_collision::{ContactManifold, Shape};
use gvpe_constraint::{
    build_joint_rows_into, canonicalize_manifolds, compare_joint_specs, ContactAnchors,
    ContactConfig, ContactConstraint, JointConfig, JointSpec, WarmStartCache,
};
use gvpe_core::BodyHandle;
use gvpe_island::{ContactPair, IslandId, Islands};
use gvpe_math::{Aabb, Quat, Vec3};
use gvpe_solver::{BodySlab, ConstraintRow, SleepState, Solver, SolverConfig};

use crate::config::{StepStats, WorldConfig};
use crate::error::RuntimeError;
use crate::shape::{position_is_finite, quat_is_finite, ShapeSpec};

/// 铰链轴的最小长度平方（退化门槛）。
///
/// 与 `gvpe-constraint` 的 `MIN_AXIS_LEN_SQ` **同值同义** —— 入口的拒绝门槛
/// 必须与行构建阶段的丢弃门槛一致，否则同一个关节会在两处得到不同结论。
const MIN_HINGE_AXIS_LEN_SQ: f32 = 1e-12;

/// body 的上一份可信状态（发散守卫的回滚点）。
#[derive(Clone, Copy, Debug)]
struct Snapshot {
    position: Vec3,
    rotation: Quat,
    lin_vel: Vec3,
    ang_vel: Vec3,
}

/// 刚体入池描述。
#[derive(Clone, Debug, PartialEq)]
pub struct BodyDesc {
    /// 形状规格（局部空间）。
    pub shape: ShapeSpec,
    /// 初始世界位置。
    pub position: Vec3,
    /// 初始世界旋转。
    pub rotation: Quat,
    /// 质量（千克）。`<= 0` 视为静态体。
    pub mass: f32,
    /// 主轴对齐对角惯量 `[Ixx, Iyy, Izz]`。静态体忽略。
    pub inertia_diag: [f32; 3],
    /// 初始线速度（米/秒）。
    pub lin_vel: Vec3,
    /// 初始角速度（弧度/秒）。
    pub ang_vel: Vec3,
    /// 线性阻尼系数（单位 `1/s`）；`0.0` = 无阻尼。
    ///
    /// 衰减按指数近似 `1 / (1 + k * dt)` 施加，**在约束求解之前**（见
    /// `gvpe_solver::Solver::apply_damping` 的文档）。**默认 `0.0`** ⇒ 不施加
    /// 任何阻尼 ⇒ 既有全部数值**逐位不变**。
    ///
    /// **（2026-12-23）** 非有限或为负 ⇒ [`World::add_body`] 报
    /// [`RuntimeError::InvalidShape`]。求解器侧的守卫是 `k > 0.0` ⇒ 负值会被
    /// **静默当成无阻尼**（「以为加了阻尼、实际没加」），故在入口就报错。
    pub damping_linear: f32,
    /// 角阻尼系数（单位 `1/s`）；`0.0` = 无阻尼。语义同上。
    ///
    /// **（2026-12-23）** 非有限或为负 ⇒ [`World::add_body`] 报
    /// [`RuntimeError::InvalidShape`]（理由同 [`damping_linear`](Self::damping_linear)）。
    pub damping_angular: f32,
}

impl BodyDesc {
    /// 球体描述（惯量按均质实心球 `2/5 * m * r²` 填）。
    #[must_use]
    pub fn sphere(position: Vec3, radius: f32, mass: f32) -> Self {
        let inertia = if mass > 0.0 {
            let i = 0.4 * mass * radius * radius;
            [i, i, i]
        } else {
            [0.0; 3]
        };
        Self {
            shape: ShapeSpec::sphere(radius),
            position,
            rotation: Quat::IDENTITY,
            mass,
            inertia_diag: inertia,
            lin_vel: Vec3::ZERO,
            ang_vel: Vec3::ZERO,
            damping_linear: 0.0,
            damping_angular: 0.0,
        }
    }

    /// 立方体描述（惯量按均质实心立方体 `1/6 * m * a²`（`a` = 边长）填）。
    #[must_use]
    pub fn cube(position: Vec3, half_extent: f32, mass: f32) -> Self {
        let side = half_extent * 2.0;
        let inertia = if mass > 0.0 {
            let i = side * side * mass / 6.0;
            [i, i, i]
        } else {
            [0.0; 3]
        };
        Self {
            shape: ShapeSpec::cube(half_extent),
            position,
            rotation: Quat::IDENTITY,
            mass,
            inertia_diag: inertia,
            lin_vel: Vec3::ZERO,
            ang_vel: Vec3::ZERO,
            damping_linear: 0.0,
            damping_angular: 0.0,
        }
    }

    /// 覆盖初始线速度。
    #[must_use]
    pub const fn with_linear_velocity(mut self, v: Vec3) -> Self {
        self.lin_vel = v;
        self
    }

    /// 覆盖初始角速度。
    #[must_use]
    pub const fn with_angular_velocity(mut self, w: Vec3) -> Self {
        self.ang_vel = w;
        self
    }

    /// 设置线 / 角阻尼系数（单位 `1/s`；`0.0` = 无阻尼）。
    ///
    /// 衰减按指数近似 `1 / (1 + k * dt)` 施加，**在约束求解之前** ——
    /// 见 `gvpe_solver::Solver::apply_damping` 的文档（为什么必须在求解之前：
    /// 两端阻尼系数不同的关节体才不会在子步结束时留下残余相对速度）。
    ///
    /// **默认 `0.0`** ⇒ 不施加任何阻尼 ⇒ 既有全部数值**逐位不变**。
    ///
    /// **（2026-12-23）** 负值 / 非有限值**不会**在这里报错，而是在
    /// [`World::add_body`] 处被拒（[`RuntimeError::InvalidShape`]）——
    /// 构造器保持 `const`、零成本；校验统一放在入口。
    #[must_use]
    pub const fn with_damping(mut self, linear: f32, angular: f32) -> Self {
        self.damping_linear = linear;
        self.damping_angular = angular;
        self
    }
}

// ───────────── 约束行按岛分区（`KNOWN_GAPS` #2 的 fan-out 单元） ─────────────
//
// 分区是 `World::solve_partitioned` 的 fan-out 单元：每个物理岛一个桶（**含
// 无行的空岛**），桶序 = 岛号升序。它被做成**构造期即校验**的验证类型，让
// "分区忠实于输入"成为类型不变量，而不是注释里的一句承诺。
//
// 「为什么不能按岛逐个调 `Solver::solve`」这条曾经的前提**仍然成立**：
// `solve` 是 whole-world 的（内部 `integrate` / `tick_sleep` 都遍历整个
// `BodySlab`），调 N 次会把每个体积分 N 次。fan-out 走的是
// `Solver::resize_scratch` / `Solver::solve_rows` / `Solver::integrate_and_sleep`
// 三段式（`gvpe-solver` 侧为此开了最小接缝），整世界阶段只跑一次。
//
// **`KNOWN_GAPS` #2 仍然开放**：fan-out 是**串行**的。`gvpe-scheduler` 的
// `pool()` 返回具体 `SequentialPool`，其文档自述"不创建任何 OS 线程"，所以
// 本仓至今**没有任何线程**。这里买到的是保正确性的分解 + 上线程的接缝，
// **没有加速**。

/// 行分区失败原因。
///
/// 全部是**显式报错**而非静默丢行：本仓曾因索引域混用（`slot_index` vs 稠密
/// 索引）让接触边被 `normalize_edges` 当成"越界边"整条丢弃（修复见 `9fd19d8`）
/// —— 静默丢弃的代价远高于报错。
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RowPartitionError {
    /// 岛映射与当前 body 集不同步（典型：删体 / 加体后**尚未**步进）。
    #[error(
        "岛映射的 body 数为 {islands}，与当前稠密 body 数 {bodies} 不同步（增删体后未步进？）"
    )]
    StaleIslands {
        /// 岛映射（`Islands`）自带的 body 数（稠密域）。
        islands: u32,
        /// 当前 `World` 的稠密 body 数。
        bodies: u32,
    },

    /// 行的某个端点句柄无法解析成稠密索引（已删体 / generation 过期 / 槽位越界）。
    #[error("第 {row} 行的 {endpoint} 端点无法解析成稠密索引（句柄已失效或槽位越界？）")]
    StaleEndpoint {
        /// 输入行序中的行号。
        row: u32,
        /// 出问题的端点名（`body_a` / `body_b`）。
        endpoint: &'static str,
    },

    /// 行的两个端点落在**不同**物理岛 —— 该行无法忠实归入单个桶。
    #[error("第 {row} 行的两端分属不同物理岛（{island_a} / {island_b}），无法归入单个桶")]
    SplitRow {
        /// 输入行序中的行号。
        row: u32,
        /// `body_a` 所属岛。
        island_a: IslandId,
        /// `body_b` 所属岛。
        island_b: IslandId,
    },

    /// 行解析出的岛编号没有对应的桶（岛编号越界）。
    ///
    /// 与 [`StaleIslands`](Self::StaleIslands) / [`StaleEndpoint`](Self::StaleEndpoint)
    /// 同属「索引域不一致」家族：**今天不可达** —— [`resolve_island`] 返回的
    /// `IslandId` 来自 `Islands::island_of`，而 `Islands` 的 `batches().len()`
    /// 恒等于 `island_count`、桶又是照着 `batches()` 一一建出来的，所以编号必在
    /// 桶下标域内。
    ///
    /// 保留它的理由只有一条：`IslandId::new` 是 `pub const fn`，将来的 API 存在
    /// 绕过 `Islands::from_contacts` 直接造出越界编号的路径。与其那时在库内部
    /// panic，不如现在就把这条路径归到"可诊断的 `Err`"这一族里 —— 这也是本枚举
    /// 存在的统一风格：索引域风险一律报错，一律不 panic。
    ///
    /// 本变体**没有测试覆盖**，因为 `Islands` 的字段全私有、且只有
    /// `from_contacts` / `from_contacts_checked` / `from_aabbs` / `rebuild`
    /// 四个构造器，它们都维持该不变量，测试无法从外部造出越界编号。
    #[error("第 {row} 行解析出岛编号 {island}，但只建了 {island_count} 个桶（岛编号越界？）")]
    IslandIdOutOfRange {
        /// 输入行序中的行号。
        row: u32,
        /// 越界的岛编号。
        island: IslandId,
        /// 实际建出的桶数（恒等于 `Islands::count()`）。
        island_count: usize,
    },

    /// 构造期自检失败：分区结果与「逐行恰一分桶 / 桶内为输入子序列」不符。
    ///
    /// 这只可能来自本模块自身的 bug —— 类型是**私有字段 + 私有构造器**，
    /// [`RowPartition`] 根本不可能在自检之外被造出来。所以这条分支不可达，
    /// 它存在的意义只有一个：把"忠实性靠推理"降级为"忠实性靠断言"。将来谁
    /// 动了分桶逻辑破坏了不变量，这里会立刻失败，而不是静默产出一个错分区。
    #[error("分区构造期自检失败：{0}")]
    InvariantViolated(&'static str),
}

/// 单个物理岛的约束行桶。
#[derive(Clone, Debug, PartialEq)]
pub struct RowBucket {
    /// island 编号。数组下标即编号（与 [`Islands::batches()`] 同序升序）。
    pub island: IslandId,
    /// 桶内行，**保持输入相对行序**（稳定分桶）。
    pub rows: Vec<ConstraintRow>,
    /// `rows[k]` 在输入行序中的下标，**严格升序**、与 `rows` 等长同序。
    ///
    /// 这一串下标是「桶内为输入行序的子序列」与「每行恰一分桶」的机器可验证
    /// 凭证：构造期正是拿它做 [`RowPartition::build`] 里的 P1 / P2 校验。
    pub source: Vec<u32>,
}

/// 约束行的按岛稳定分区。
///
/// ## 构造期即校验
///
/// 私有构造器 [`RowPartition::build`] 在返回前把三条不变量跑成断言，违反即
/// [`RowPartitionError::InvariantViolated`]。因此**持有 [`RowPartition`] 就等价于
/// 「下面三条性质成立」**，不依赖调用方信任文档：
///
/// 1. **P1 恰一归属**：每行出现在且仅出现在一个桶里（`seen` 位图抓重复，
///    行数比对 + `seen` 全 true 抓丢失）；
/// 2. **P2 稳定 + 逐位忠实**：桶内 `source` 严格升序（故桶内是输入行序的
///    **子序列**），且 `rows[k]` 与 `input[source[k]]` **逐位**相同
///    （用 `f32::to_bits` 比，不用 `PartialEq` —— 后者会把 `+0.0 == -0.0`、
///    `NaN != NaN` 判成"相同"或"不同"，正好放过"行被改写"这类回归）；
/// 3. **P3 岛一致性**：行的两个端点解析出的岛号相等，且等于所在桶的编号
///    （不等即 [`RowPartitionError::SplitRow`]）。
///
/// ## 「拼接 == 输入行序」是**条件**成立，不是恒等
///
/// 把各桶按编号升序拼接，其结果**恒为**「输入行序按岛做的稳定 group-by」，
/// 即上面 P1 + P2 的推论。但它与**输入行序本身**逐位相同，只在输入行序**已经
/// 按岛分组**时成立。真实帧里 `build_rows` 先按 BVH 宽相序产出接触行、再把关节
/// 行追加在末尾，两个簇的行可以交替出现 —— 此时拼接与输入同序**不成立**，
/// [`Self::order_preserved`] 会如实报 `false`。这不是分区出错，而是"未来按岛
/// 求解能否复现串行行序"这个问题的真实答案，必须由它自己回答而不是被断言掩盖。
#[derive(Clone, Debug, PartialEq)]
pub struct RowPartition {
    /// 桶数组，编号升序、含无行的空岛。
    buckets: Vec<RowBucket>,
    /// 拼接是否与输入行序逐位同序（见类型文档末段）。
    order_preserved: bool,
}

impl RowPartition {
    /// 空的分区（零个桶）。只能被 `rebuild_into` 填充。
    const fn empty() -> Self {
        Self {
            buckets: Vec::new(),
            order_preserved: false,
        }
    }

    /// 构造并校验一个分区（**唯一**构造路径）。
    ///
    /// 见 [`Self::rebuild_into`] —— 本方法只负责"新建一个空壳再填"。
    /// 分区是 `World` 每子步都要重建的东西，所以生产路径走
    /// `rebuild_into`（复用桶的容量），本方法只服务于"一次性快照"的场合。
    fn build(
        rows: &[ConstraintRow],
        islands: &Islands,
        bodies: &BodySlab,
        slot_to_dense: &[u32],
        dense_body_count: u32,
    ) -> Result<Self, RowPartitionError> {
        let mut partition = Self::empty();
        partition.rebuild_into(rows, islands, bodies, slot_to_dense, dense_body_count)?;
        Ok(partition)
    }

    /// 就地重建分区（**唯一**填充路径，与 [`Self::build`] 同一份逻辑）。
    ///
    /// # 为什么要有"就地"这一版
    ///
    /// 求解路径每子步都要一份分区（[`crate::World::solve_partitioned`]）。
    /// 每次 `build` 一份新的意味着**每子步 × 每岛**两次 `Vec` 分配
    /// （`rows` / `source`），而分区内容在下一次重建时会被整体丢弃 ——
    /// 这正是 `KNOWN_GAPS` #4 记的那类"缓冲没有跨帧复用"的退化。
    /// 就地重建时，岛数不变就只清内容、刷新岛号，容量全部留下。
    ///
    /// # 出错时的状态
    ///
    /// 返回 `Err` 时 `self` 的内容**未定义**（可能已清空或半填）——
    /// 调用方必须丢弃它，不得读取。本类型没有"部分有效"这种状态。
    fn rebuild_into(
        &mut self,
        rows: &[ConstraintRow],
        islands: &Islands,
        bodies: &BodySlab,
        slot_to_dense: &[u32],
        dense_body_count: u32,
    ) -> Result<(), RowPartitionError> {
        // ── 索引域守卫（第一道，先于任何逐行解析）─────────────────────────
        // `Islands` 只在 `build_islands` 里刷新。增删体后不步进就查，拿到的是
        // 上一帧的 `island_of_body` —— 而稠密索引已整体左移，按它解析出的岛号
        // 会静默错位。先在这里拦下，比逐行解析时才发现更早也更准。
        if islands.body_count() != dense_body_count {
            return Err(RowPartitionError::StaleIslands {
                islands: islands.body_count(),
                bodies: dense_body_count,
            });
        }

        // 桶与 `Islands::batches()` 一一对应、按岛号升序（**含无行的空岛**）：
        // 调度侧 fan-out 的单元数必须等于岛数，否则"有行的岛"会被漏掉；而
        // 桶序稳定正是确定性契约（DEC-006）要求的。
        let batches = islands.batches();
        if self.buckets.len() == batches.len() {
            // 岛数不变：复用 `rows` / `source` 的容量，只清内容 + 刷新岛号。
            for (bucket, batch) in self.buckets.iter_mut().zip(batches) {
                bucket.island = batch.island;
                bucket.rows.clear();
                bucket.source.clear();
            }
        } else {
            self.buckets.clear();
            self.buckets.extend(batches.iter().map(|batch| RowBucket {
                island: batch.island,
                rows: Vec::new(),
                source: Vec::new(),
            }));
        }
        // 桶数在建桶后不再变（循环里只 `get_mut`，不 `push`），故先取出来 ——
        // 越界报错要用它，而报错分支里不能再借桶数组（`get_mut` 的可变借
        // 届时仍然活着）。
        let island_count = self.buckets.len();

        for (index, row) in rows.iter().enumerate() {
            let index = index as u32;
            // ── 索引域守卫（第二道）──────────────────────────────────────
            // 句柄 → 槽位（`bodies.get` 做 generation 校验，删体后返回 `None`）
            // → 稠密索引。**不能**直接读 `handle.index` 当槽位：那跳过了
            // generation 校验，删掉的 body 会被它的复用槽位冒名顶替。
            // 也不能把槽位号当稠密索引用 —— 它来自只增不减的分配游标，删体后
            // 可以 `>= body_count`，会被 `island_of` 判越界。
            let island_a = resolve_island(bodies, slot_to_dense, islands, row.body_a).ok_or(
                RowPartitionError::StaleEndpoint {
                    row: index,
                    endpoint: "body_a",
                },
            )?;
            let island_b = resolve_island(bodies, slot_to_dense, islands, row.body_b).ok_or(
                RowPartitionError::StaleEndpoint {
                    row: index,
                    endpoint: "body_b",
                },
            )?;
            // P3：两端点必须同岛，否则这一行没有"属于哪个岛"的答案。
            if island_a != island_b {
                return Err(RowPartitionError::SplitRow {
                    row: index,
                    island_a,
                    island_b,
                });
            }
            // 分桶。`buckets[island_a.index()]` 在今天**必然**在界内（岛号由
            // `islands.island_of` 给出、桶由 `batches()` 一一建出），但这里仍走
            // `.get()`：库内部不应有 panic 路径，索引域风险统一归到
            // `RowPartitionError` 家族（见 `IslandIdOutOfRange` 的说明）。
            let bucket = self.buckets.get_mut(island_a.index() as usize).ok_or(
                RowPartitionError::IslandIdOutOfRange {
                    row: index,
                    island: island_a,
                    island_count,
                },
            )?;
            bucket.rows.push(*row);
            bucket.source.push(index);
        }

        Self::validate(rows, &self.buckets)?;
        self.order_preserved = is_order_preserved(&self.buckets, rows.len());
        Ok(())
    }

    /// 构造期自检：把 P1 / P2 跑成断言。
    fn validate(rows: &[ConstraintRow], buckets: &[RowBucket]) -> Result<(), RowPartitionError> {
        // P1 的"不重"：位图标记，第二次遇到同一源行即失败。
        let mut seen = vec![false; rows.len()];
        let mut total = 0usize;
        for bucket in buckets {
            total += bucket.rows.len();
            if bucket.rows.len() != bucket.source.len() {
                return Err(RowPartitionError::InvariantViolated(
                    "桶内 rows 与 source 长度不等",
                ));
            }
            for (k, &src) in bucket.source.iter().enumerate() {
                let flag = seen
                    .get_mut(src as usize)
                    .ok_or(RowPartitionError::InvariantViolated("桶内 source 下标越界"))?;
                if *flag {
                    return Err(RowPartitionError::InvariantViolated("同一行被分进多个桶"));
                }
                *flag = true;
                // P2 的"稳定"：桶内 source 严格升序 → 桶内是输入行序的子序列。
                if k > 0 && bucket.source[k - 1] >= src {
                    return Err(RowPartitionError::InvariantViolated(
                        "桶内 source 非严格升序",
                    ));
                }
                // P2 的"逐位忠实"：桶内元素与源行逐位相同。
                let source_row = rows[src as usize];
                if !row_bits_eq(&bucket.rows[k], &source_row) {
                    return Err(RowPartitionError::InvariantViolated(
                        "桶内行与输入行逐位不等",
                    ));
                }
            }
        }
        // P1 的"不丢"：总数相等 + 位图全 true。
        if total != rows.len() {
            return Err(RowPartitionError::InvariantViolated(
                "各桶行数之和与输入行数不等",
            ));
        }
        if seen.iter().any(|flag| !flag) {
            return Err(RowPartitionError::InvariantViolated("存在未归桶的行"));
        }
        Ok(())
    }

    /// 桶数组（编号升序、含无行的空岛；下标即 `island.index()`）。
    #[inline]
    #[must_use]
    pub fn buckets(&self) -> &[RowBucket] {
        &self.buckets
    }

    /// 岛编号升序取某岛的桶；编号越界返回 `None`（**不 panic**）。
    #[inline]
    #[must_use]
    pub fn bucket(&self, island: IslandId) -> Option<&RowBucket> {
        self.buckets.get(island.index() as usize)
    }

    /// 分区覆盖的行数（等于各桶行数之和，构造期已强制与输入行数相等）。
    #[inline]
    #[must_use]
    pub fn row_count(&self) -> usize {
        self.buckets.iter().map(|b| b.rows.len()).sum()
    }

    /// 各桶按编号升序拼接后，是否与**输入行序**逐位同序。
    ///
    /// 等价于「输入行序已经按岛分组」（详见类型文档末段）。真实帧里接触行按
    /// BVH 宽相序产出、关节行追加在末尾，簇间可交替，故它**通常为 `false`** ——
    /// 这正是"未来的按岛求解能否复现串行行序"需要先回答的问题。
    #[inline]
    #[must_use]
    pub const fn order_preserved(&self) -> bool {
        self.order_preserved
    }

    /// 按岛号**升序**逐桶交出**可变**行切片（`KNOWN_GAPS` #2 的 fan-out 入口）。
    ///
    /// 返回的迭代器每次产出一个 `(IslandId, &mut [ConstraintRow])`：**一次只
    /// 借出一个桶**，且遍历顺序就是 `self.buckets` 的下标序 —— 构造期已保证
    /// 桶下标 `==` 岛号（见 `validate`），故遍历序**恒为**岛号升序，调用方
    /// 无从打乱。
    ///
    /// ## 为什么必须是「一次一个桶」而不是 `buckets_mut()`
    ///
    /// `RowBucket` 的 `island` / `source` 字段是 `pub` 的（本类型因此能被
    /// `buckets()` 读出来核对）。一旦交出 `&mut [RowBucket]`，调用方就能改
    /// `source`（P2 的「严格升序 / 子序列」当场失效）、改 `island`（P3 失效），
    /// 或者 `push` / `pop` 改桶长（P1 的「恰一归属」失效）。那三个不变量正是
    /// 本类型存在的**全部**理由，所以本方法**只**交出行切片本身。
    ///
    /// ## 交出可变之后，哪些不变量还活着
    ///
    /// 活着的（由「切片长度固定 + `source` / `island` 不可达」结构性保证，
    /// 不依赖调用方自觉）：
    ///
    /// - **P1 恰一归属**：切片是定长的 `&mut [ConstraintRow]`，没有任何
    ///   增删行的手段，故"每行恰在一个桶里"不变；
    /// - **P2 桶内有序 / 子序列**：`source` 不可写，"桶内是输入行序的子序列"
    ///   这条**归属关系**不变；
    /// - **遍历序 = 岛号升序**：同上。
    ///
    /// 不再成立、且**本来就不该成立**的：
    ///
    /// - **P2 的「逐位忠实」（`rows[k]` 与 `input[source[k]]` 逐位相同）**：
    ///   它是**构造期**性质。求解会原地改写行的 `lambda` / `lower` / `upper`
    ///   那是 `Solver::solve_rows` 唯一会动的三个字段，也是 warm-start
    ///   赖以跨帧累积的东西。手上有可变行切片，就意味着"与输入逐位相同"这条
    ///   断言到此为止；
    /// - [`Self::order_preserved`] 仍是**真**的，但它现在只陈述"哪一行被分到
    ///   哪个桶"这件事（由 `source` 承载），**不再**陈述桶内取值仍等于输入行。
    ///
    /// 还有一条是**调用方的责任**，类型管不住：改写 `body_a` / `body_b` 会让
    /// "两端点同岛"（P3）失效。求解器不碰这两个字段，fan-out 因此不越界。
    pub fn bucket_rows_iter_mut(
        &mut self,
    ) -> impl Iterator<Item = (IslandId, &mut [ConstraintRow])> + '_ {
        self.buckets
            .iter_mut()
            .map(|bucket| (bucket.island, bucket.rows.as_mut_slice()))
    }
}

/// `slot_index` → 稠密索引映射的缓存（`KNOWN_GAPS` #4 的"缓存，但结构上不可能
/// 读到旧值"）。
///
/// # 守卫的密封性论证
///
/// [`Self::map`] 只由三样输入决定：`order`、`slot_high_water`，以及 `order` 里
/// 每个句柄的 `bodies.get` 结果与 `body.slot_index`。而这三样在 `order` 与
/// `slot_high_water` 都不变时**逐项可证不变**：
///
/// 1. `order` 只会变于 [`World::add_body`] 的 `push` 与 [`World::remove_body`]
///    的 `remove` —— 改动点已穷举：全仓仅此两处（`World` 只有一个构造器
///    [`World::with_capacity`]，无 `from_*` / `clear` / `reset` / 反序列化
///    路径，`World` 也不导出 `&mut BodySlab` 的逃逸口）。
/// 2. `slot_high_water` 就是 `BodySlab::next_slot`，只被 `take_slot()` 推进，
///    而 `take_slot()` 只在 `insert_dynamic` / `insert_static` 里被调 —— **只增
///    不减**，`BodySlab::remove` 不碰它。
/// 3. `bodies.get(handle)` 的有效性由 `Slab` 的 generation 决定，唯一能翻转它
///    的操作是 `Slab::free`（generation 自增），而它只能经 `BodySlab::remove`
///    到达 —— `World::remove_body` 里它与 `order.remove(i)` **成对出现**、
///    中间无提前返回（`?` 在前，失败即整体不改动）。槽位被复用时新句柄的
///    generation 已自增，必然不同于 `order` 里的旧句柄，于是 `order` 内容必变。
/// 4. `body.slot_index` 只在 `RigidBody::new_dynamic` / `new_static` 构造时由
///    `take_slot()` 写入，此后全仓**无第二个写入点** —— 故它跟着句柄走，句柄
///    不变故它不变。
///
/// 于是「`order` 与 `slot_high_water` 都不变」蕴含「映射逐位不变」。
///
/// # 为什么**不**用"记得在每个改动点 bump 的 epoch / version"
///
/// 那类设计要求每条改动路径都记得更新计数器，漏一处就**静默**返回过期值 ——
/// 过期映射会让行解析到**错误的物理岛**，本仓已为此吃过两次亏。故本类型
/// **不含任何计数器**：有效性完全由真实输入（`order` 的快照 + 映射长度）判定。
#[derive(Debug, Default)]
struct SlotDenseCache {
    /// 计算 [`Self::map`] 时 `order` 的快照（`World::order` 的一份拷贝）。
    ///
    /// 命中判定就是它与 `World::order` 的逐元素比较（`Vec` 的 `PartialEq` 是
    /// memcmp 式扫描，**零分配**）。
    order: Vec<BodyHandle>,
    /// `slot_index` → 稠密索引；`u32::MAX` = 该槽位无活跃体。
    ///
    /// **长度即缓存住的高水位**：填表时恒按当时的 `slot_high_water` 开，故不必
    /// 再单存一个 `cached_high_water` —— 多存一份就多一处可能与 `map.len()`
    /// 失配的状态，而 `map.len()` 本身就是那次高水位的证词。
    map: Vec<u32>,
}

impl SlotDenseCache {
    /// 取 `slot_index` → 稠密索引映射，必要时现填缓存。
    ///
    /// 返回的借用**只**挂在 `self`（`cache`）上：`bodies` / `order` 的借用在本
    /// 方法返回时即结束。调用方因此能在持有返回值的同时继续可变借用 `World`
    /// 的**其它**字段（分区重建要 `&mut World::partition`）。
    ///
    /// 命中时不做任何分配；未命中时复用两块缓冲的容量（见
    /// [`fill_slot_to_dense`]）。
    fn get_or_fill<'a>(&'a mut self, bodies: &BodySlab, order: &[BodyHandle]) -> &'a [u32] {
        // `map.len()` 这一项不是冗余判据：`order` 相同而高水位变过（加体）时，
        // 旧映射短了一截，按它下标读会漏掉新槽位。
        if self.order != order || self.map.len() != bodies.slot_high_water() {
            fill_slot_to_dense(&mut self.map, bodies, order);
            self.order.clear();
            self.order.extend_from_slice(order);
        }
        &self.map
    }
}

/// 现填一份 `slot_index` → 稠密索引映射到 `map`（**复用其容量**）。
///
/// [`World::slot_to_dense`]（现算）与 [`SlotDenseCache::get_or_fill`]（缓存）
/// 共用这一份逻辑 —— 两者同源同构，区别只在"存哪"，不在"算什么"。
///
/// `clear` + `resize` 而非 `vec![..]`：容量足够时不再向分配器要内存。
fn fill_slot_to_dense(map: &mut Vec<u32>, bodies: &BodySlab, order: &[BodyHandle]) {
    // **长度必须按 `slot_high_water` 开、值才填稠密索引**：两者同域，混用即
    // `9fd19d8` 修的那类错位。
    let high_water = bodies.slot_high_water();
    map.clear();
    map.resize(high_water, u32::MAX);
    for (dense, handle) in order.iter().copied().enumerate() {
        if let Some(body) = bodies.get(handle) {
            let slot = body.slot_index as usize;
            if slot < high_water {
                map[slot] = dense as u32;
            }
        }
    }
}

/// 世界：body 池 + 帧循环。
///
/// ## 索引契约
///
/// [`World`] 对外暴露的 body 索引是**稠密**的 `0..body_count()`
/// （[`World::body_count`]）。它与 `gvpe_solver::BodySlab` 的 slab 槽位**不同**
/// —— slab 槽位在 free / 复用后会变，而对外索引必须保持稳定，故用
/// `order: Vec<BodyHandle>` 解耦。`add_body` 追加、`remove_body` 保序压缩
/// （删中间项只从 `order` 移除，对应元素后移；不与末尾交换，因为调用方
/// 普遍按索引持有引用，交换会让引用静默指向别的物体）。
#[derive(Debug)]
pub struct World {
    cfg: WorldConfig,
    bodies: BodySlab,
    /// 稠密索引 → body 句柄。
    order: Vec<BodyHandle>,
    /// 稠密索引 → 形状规格（与 `order` 同序等长）。
    specs: Vec<ShapeSpec>,
    /// 稠密索引 → 上一份可信状态（发散守卫回滚点）。
    good: Vec<Snapshot>,
    /// 稠密索引 → 本步世界 AABB（与 `order` 同序等长）。
    aabbs: Vec<Aabb>,
    /// 稠密索引 → 本步世界形状（与 `order` 同序等长）。
    shapes: Vec<Shape>,
    /// 稠密索引 → 该体本步是否参与碰撞（形状 / 位姿非有限时为 `false`）。
    usable: Vec<bool>,
    /// 稠密索引 → 该体本步是否有接触流形（用于唤醒"悬空却已入睡"的体）。
    touching: Vec<bool>,
    /// 末次子步的宽相候选对（索引指向稠密索引）。
    pairs: Vec<(u32, u32)>,
    /// 宽相 BVH 的跨子步缓冲（`KNOWN_GAPS` #4）。
    ///
    /// 存在的唯一理由是**消掉每子步几百次堆分配**：宽相每子步都要拿
    /// `aabbs` 重走一遍建树，实测 n=997 时 `bvh_broad_phase` 单次调用
    /// 分配 **1005** 次（节点池 + 索引 + 质心 + 每个内部节点一份
    /// `sorted` + 遍历栈 + 归并缓冲），且全部用完即弃。改走
    /// [`gvpe_collision::bvh_broad_phase_into`] 后预热完是 **0** 次。
    ///
    /// **为什么这不是行为变化**：那条路径与 `bvh_broad_phase` 共用同一份
    /// 建树与遍历逻辑（后者只是薄包装），pair 集合**与顺序**逐元素相同，
    /// 而顺序会一路影响流形序 → 行序 → Gauss–Seidel 的累加次序。故本字段
    /// 只换缓冲归属，不换任何计算。
    bvh_scratch: gvpe_collision::BvhScratch,
    /// 末次子步的接触流形。
    manifolds: Vec<ContactManifold>,
    /// 本步的接触约束行。
    rows: Vec<ConstraintRow>,
    /// 本步接触点的 warm-start 键（与 `rows` 的法向行一一对应）。
    keys: Vec<gvpe_constraint::ContactKey>,
    /// 跨帧的 warm-start 缓存。
    warm: WarmStartCache,
    /// 关节存储：`关节 id → 规格`。槽位为 `None` 表示该 id 已失效。
    ///
    /// **id 单调递增、绝不复用**（见 [`World::add_joint`]）：`BodySlab` 用
    /// generation 让过期的 body 句柄查不到东西，关节 id 复用同一套思路 ——
    /// 调用方持有一个已被 `remove_joint` 掉的 id 时，再次 `remove_joint`
    /// 得到「未找到」错误，而**不会静默作用到另一个关节上**。
    joints: Vec<Option<JointSpec>>,
    /// 下一个关节 id（只增不减，`wrapping_add`）。
    next_joint_id: u32,
    /// 活跃关节 id，按 [`compare_joint_specs`] 全序升序（确定性契约）。
    joint_order: Vec<u32>,
    /// 本子步的活跃关节规格（与 `joint_order` 同序；每子步重建、复用缓冲）。
    joint_live: Vec<JointSpec>,
    /// 关节相连的 body 对（`(小, 大)` 规范化 + 去重 + 按句柄全序升序）。
    ///
    /// **用途**：窄相的「关节相连体不互撞」过滤（见 [`Self::narrow_phase`]）。
    ///
    /// **为什么必须过滤**：两个由铰链相连的 box 一旦相对转动就必然互相穿模
    /// （端对端的两段 box 在枢轴处共享一个面），而「接触禁止穿透」与
    /// 「关节要求锚点重合」在枢轴处是**互相矛盾**的两条约束 ——
    /// 求解器在两者之间来回拉扯，表现为场景发散（实测：铰链摆场景在
    /// 两段杆接触时把枢轴拉开 `1.8e-1 m` 并在数帧内发散；把接触去掉
    /// （两段留 `5 cm`）后同一场景稳定摆动）。业界标准做法是让相连体
    /// 不参与彼此碰撞（PhysX `disableCollision` / Bullet `noCollisionConnected`）。
    ///
    /// **维护**：只在关节集合变化时改（[`Self::add_joint`] /
    /// [`Self::remove_joint`] / [`Self::remove_body`]），窄相热路径只读。
    joint_links: Vec<(BodyHandle, BodyHandle)>,
    /// `BodySlab::slot_index` → 稠密索引；`u32::MAX` = 该槽位无活跃体。
    ///
    /// **必须映射的原因**：`slot_index` 来自只增不减的分配游标
    /// （[`BodySlab::slot_high_water`]），删体后会**大于**稠密体数；而
    /// `Islands` 的 `body_count` 参数是稠密数，`normalize_edges` 会把
    /// `端点 >= body_count` 的边**静默丢弃**。把 `slot_index` 直接当稠密
    /// 索引用，会让「加体 → 删体 → step」之后的接触边整条消失。
    dense_of_slot: Vec<u32>,
    /// `slot_index` → 稠密索引映射的**跨子步缓存**，供分区重建的每子步热路径用。
    ///
    /// 与 [`Self::dense_of_slot`] 同源同构却是两份独立缓冲，且**各自按各自的
    /// 时机刷新**：`dense_of_slot` 由 `build_islands` 每子步重填，本缓存由
    /// [`SlotDenseCache::get_or_fill`] 在 `order` / 高水位变化时才重填。
    slot_dense: SlotDenseCache,
    /// 求解器（`dt` 每子步改写，见 `gvpe_solver::Solver::set_dt`）。
    solver: Solver,
    /// 本子步的物理岛（`build_islands` 每子步重建，喂给 `islands.rebuild`）。
    islands: Islands,
    /// 本子步的按岛行分区（`KNOWN_GAPS` #2 的 fan-out 单元）。
    ///
    /// 跨子步**复用**：每子步就地重建（`RowPartition::rebuild_into`），
    /// 岛数不变时只清桶内容、保留 `Vec` 容量。求解器就地改写桶里那几行
    /// `lambda` / `lower` / `upper`，子步结束即丢弃。
    ///
    /// 它**取代**了原先的 `island_rows: Island`（整份扁平行序的求解缓冲）：
    /// 分区的桶里本来就是 `rows` 的**副本**，求解改写副本之后 `rows` 逐位
    /// 不变，于是 `WarmStartCache::capture_from(&self.keys, &self.rows)`
    /// 读到的仍是未被求解改写的那一份 —— 正是 `island_rows` 存在的理由，
    /// 却不必再为此多留一份整表副本、也不必每子步拷一次。
    partition: RowPartition,
    /// 已推进帧数。
    frame: u64,
}

impl Default for World {
    fn default() -> Self {
        Self::new(WorldConfig::default())
    }
}

impl World {
    /// 用配置构造空世界。
    #[must_use]
    pub fn new(cfg: WorldConfig) -> Self {
        Self::with_capacity(cfg, 0)
    }

    /// 用配置构造空世界并预留 body 容量。
    #[must_use]
    pub fn with_capacity(cfg: WorldConfig, body_capacity: usize) -> Self {
        Self {
            cfg,
            bodies: BodySlab::with_capacity(body_capacity),
            order: Vec::with_capacity(body_capacity),
            specs: Vec::with_capacity(body_capacity),
            good: Vec::with_capacity(body_capacity),
            aabbs: Vec::with_capacity(body_capacity),
            shapes: Vec::with_capacity(body_capacity),
            usable: Vec::with_capacity(body_capacity),
            touching: Vec::with_capacity(body_capacity),
            pairs: Vec::new(),
            bvh_scratch: gvpe_collision::BvhScratch::default(),
            manifolds: Vec::new(),
            rows: Vec::new(),
            keys: Vec::new(),
            warm: WarmStartCache::new(),
            joints: Vec::new(),
            next_joint_id: 0,
            joint_order: Vec::new(),
            joint_live: Vec::new(),
            joint_links: Vec::new(),
            dense_of_slot: Vec::new(),
            slot_dense: SlotDenseCache::default(),
            solver: Solver::new(SolverConfig {
                iterations: cfg.iterations,
                bias_beta: cfg.bias_beta,
                // 摩擦系数必须**接到求解器** —— `sync_friction_bounds` 按
                // `μ · |λ_n|` 算摩擦界 ⇒ 求解器里的 μ 才是摩擦强度的唯一入口。
                // （此前这里漏了 μ ⇒ 求解器一直用 `FrictionConfig::default()`
                // 的 0.3 ⇒ `WorldConfig::friction_mu` 是个**死旋钮**，
                // 实测见 `BUILD_VERIFICATION.md` §6.5.20。）
                friction: gvpe_solver::FrictionConfig {
                    mu: cfg.friction_mu,
                },
                ..SolverConfig::default()
            }),
            islands: Islands::from_contacts(0, &[]),
            partition: RowPartition::empty(),
            frame: 0,
        }
    }

    /// 配置引用。
    #[inline]
    #[must_use]
    pub const fn config(&self) -> &WorldConfig {
        &self.cfg
    }

    /// 配置可变引用。
    ///
    /// 供"每步可变"的调用方调整 [`WorldConfig`]（典型例子：FFI 层的
    /// `gvpe_ffi_step_world` 让调用方按帧指定 `substeps`）。改动在**下一次**
    /// [`World::step`] 生效 —— 当前步的 `dt` / `iterations` 已在运行中。
    #[allow(clippy::missing_const_for_fn)]
    pub fn config_mut(&mut self) -> &mut WorldConfig {
        &mut self.cfg
    }

    /// 已推进帧数。
    #[inline]
    #[must_use]
    pub const fn frame(&self) -> u64 {
        self.frame
    }

    /// body 总数（稠密索引上界）。
    #[inline]
    #[must_use]
    pub const fn body_count(&self) -> u32 {
        self.order.len() as u32
    }

    /// 是否无 body。
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// 设置重力（立即生效，作用于后续 [`World::step`]）。
    pub const fn set_gravity(&mut self, gravity: Vec3) {
        self.cfg.gravity = gravity;
    }

    /// 场景总动能（焦耳）。
    ///
    /// `Σ ½·m·|v|² + ½·ω·I·ω`（静态体贡献恒为 0）。用于测试里的能量守恒 /
    /// 能量不增断言。
    #[must_use]
    pub fn total_kinetic_energy(&self) -> f32 {
        let mut sum = 0.0_f32;
        for body in self.bodies.iter() {
            if body.is_static() {
                continue;
            }
            let lin = 0.5 * body.mass * body.lin_vel.length_squared();
            // 逐级 `mul_add`（同 `gvpe_solver::effective_mass` 的写法）：
            // 平方项与惯性缩放的累加顺序不变，只把两次舍入压成一次。
            let [ix, iy, iz] = body.inv_inertia_diag;
            let (wx, wy, wz) = (body.ang_vel.x, body.ang_vel.y, body.ang_vel.z);
            let rot = ix.mul_add(wx * wx, iy.mul_add(wy * wy, iz * wz * wz));
            sum += 0.5_f32.mul_add(rot, lin);
        }
        sum
    }

    /// 场景总动量（千克·米/秒，矢量）。
    #[must_use]
    pub fn total_momentum(&self) -> Vec3 {
        let mut sum = Vec3::ZERO;
        for body in self.bodies.iter() {
            if body.is_static() {
                continue;
            }
            sum = sum + body.lin_vel * body.mass;
        }
        sum
    }

    /// 稠密索引 → body 句柄。
    #[inline]
    #[must_use]
    pub fn handle(&self, index: u32) -> Option<BodyHandle> {
        self.order.get(index as usize).copied()
    }

    /// 稠密索引 → 形状规格。
    #[inline]
    #[must_use]
    pub fn shape_spec(&self, index: u32) -> Option<&ShapeSpec> {
        self.specs.get(index as usize)
    }

    /// 稠密索引 → 位姿。
    #[must_use]
    pub fn transform(&self, index: u32) -> Option<(Vec3, Quat)> {
        let handle = self.order.get(index as usize)?;
        self.bodies.get(*handle).map(|b| (b.position, b.rotation))
    }

    /// 稠密索引 → 速度（线速度, 角速度）。
    #[must_use]
    pub fn velocity(&self, index: u32) -> Option<(Vec3, Vec3)> {
        let handle = self.order.get(index as usize)?;
        self.bodies.get(*handle).map(|b| (b.lin_vel, b.ang_vel))
    }

    /// 稠密索引 → sleep 状态。
    #[must_use]
    pub fn sleep_state(&self, index: u32) -> Option<SleepState> {
        let handle = self.order.get(index as usize)?;
        self.bodies.get(*handle).map(|b| b.sleep)
    }

    /// 稠密索引 → 是否处于 `Sleeping`。
    ///
    /// [`Self::sleep_state`] 的布尔便利形式。存在的意义是让**不依赖
    /// `gvpe-solver`** 的调用方（典型：`gvpe-ffi`）也能查询睡眠状态，
    /// 而不必为了一个 `bool` 把求解器的类型引进自己的依赖图。
    #[inline]
    #[must_use]
    pub fn is_sleeping(&self, index: u32) -> Option<bool> {
        self.sleep_state(index).map(|s| s == SleepState::Sleeping)
    }

    /// 稠密索引 → 质量（静态体为 `0`）。
    #[must_use]
    pub fn mass(&self, index: u32) -> Option<f32> {
        let handle = self.order.get(index as usize)?;
        self.bodies.get(*handle).map(|b| b.mass)
    }

    /// 把末次子步的约束行按物理岛**稳定**分组。
    ///
    /// ## 与求解路径的关系
    ///
    /// 求解**已经**按岛 fan-out（见内部私有方法 `solve_partitioned`）：子步里
    /// 用的是同一份 `RowPartition::rebuild_into` 逻辑，只是建在
    /// `self.partition` 这个**跨子步复用**的缓冲上（避免每子步重新分配桶）。
    /// 本方法则是同一份逻辑的**一次性快照**版本，供调用方在步进之外观察
    /// 分区。
    ///
    /// 因为分区**已经**在求解路径上，本方法不再是"不影响任何东西"的只读
    /// 查询：它返回的 `RowPartition` 与求解器改写的是**同一种行副本**，但两者
    /// 是不同对象。观察分区永远不改变模拟结果（`partition_rows_by_island`
    /// 自己只读 `rows` / `islands` / `bodies`）——
    /// `src/tests.rs` 的 `querying_the_partition_does_not_change_simulation_results`
    /// 逐位钉住了这条。
    ///
    /// 但也**不要**因为"分区早就接上了"就以为岛级并行已经生效：**没有**，
    /// fan-out 是串行的（`KNOWN_GAPS` #2 仍开放）。
    ///
    /// ## 调用时机
    ///
    /// `rows` 与 `islands` 都来自**末次子步**。`step` 之后两者自洽；**增删体后
    /// 未再步进就调用**会因索引域错位被 [`RowPartitionError::StaleIslands`]
    /// 拦下，而不是拿上一帧的岛映射硬算。
    ///
    /// ## 保证（由 [`RowPartition`] 构造期校验强制，不是文档承诺）
    ///
    /// 1. 每行恰入一个桶（不丢不重）；
    /// 2. 桶内行是输入行序的子序列，且与源行**逐位**相同（构造期；一旦把桶的
    ///    行切片可变地交出去求解，见 [`RowPartition::bucket_rows_iter_mut`]，
    ///    这条就不再成立）；
    /// 3. 行的两个端点同岛，桶号即该岛号。
    ///
    /// 至于「各桶拼接 == 输入行序」—— 这只在输入行序**已按岛分组**时成立，见
    /// [`RowPartition::order_preserved`]。
    ///
    /// # Errors
    ///
    /// [`RowPartitionError`]：岛映射与 body 集不同步、行的端点句柄失效、
    /// 行的两端点分属不同岛、岛编号越界，或构造期自检失败。**本方法不 panic。**
    pub fn partition_rows_by_island(&self) -> Result<RowPartition, RowPartitionError> {
        RowPartition::build(
            &self.rows,
            &self.islands,
            &self.bodies,
            &self.slot_to_dense(),
            self.body_count(),
        )
    }

    /// 追加一个 body，返回其稠密索引。
    ///
    /// 失败条件（不 panic）：形状规格不合法（[`RuntimeError::InvalidShape`]）、
    /// 位姿 / 速度含 `NaN`（[`RuntimeError::InvalidShape`]）、
    /// 质量非有限、body 数超 `u32::MAX`。
    ///
    /// **（2026-12-23）** 新增失败条件：**阻尼系数非有限或为负**
    /// （[`RuntimeError::InvalidShape`]）。理由见
    /// [`BodyDesc::damping_linear`] —— 求解器把 `k <= 0` 当成无阻尼，
    /// 入口不拦就等于「静默丢弃用户以为已经设上的阻尼」。
    pub fn add_body(&mut self, desc: BodyDesc) -> Result<u32, RuntimeError> {
        if !desc.shape.is_valid() {
            return Err(RuntimeError::InvalidShape(
                "尺寸非正 / 非有限 / 凸包点云为空",
            ));
        }
        if !position_is_finite(desc.position)
            || !quat_is_finite(desc.rotation)
            || !position_is_finite(desc.lin_vel)
            || !position_is_finite(desc.ang_vel)
        {
            return Err(RuntimeError::InvalidShape("位姿 / 速度含 NaN 或 Inf"));
        }
        if !desc.mass.is_finite() {
            return Err(RuntimeError::InvalidShape("质量非有限"));
        }
        // 阻尼系数：**非有限或为负**都拒绝（2026-12-23）。
        //
        // 求解器侧的守卫是 `k > 0.0` ⇒ 负阻尼会被**当成无阻尼静默丢弃**。
        // 那是「用户以为加了阻尼、实际没加」⇒ 宁可报错。
        // 非有限则更糟：`1/(1+k*dt)` 会算出 `NaN` 并污染整个 body 的速度。
        if !desc.damping_linear.is_finite() || desc.damping_linear < 0.0 {
            return Err(RuntimeError::InvalidShape("线性阻尼系数非有限或为负"));
        }
        if !desc.damping_angular.is_finite() || desc.damping_angular < 0.0 {
            return Err(RuntimeError::InvalidShape("角阻尼系数非有限或为负"));
        }
        if self.order.len() >= u32::MAX as usize {
            return Err(RuntimeError::BodyCountOverflow {
                count: self.order.len(),
                max: u32::MAX,
            });
        }

        let (handle, _slot) = if desc.mass > 0.0 {
            self.bodies.insert_dynamic(desc.mass, desc.inertia_diag)
        } else {
            self.bodies.insert_static()
        }
        .map_err(RuntimeError::from)?;

        let body = self
            .bodies
            .get_mut(handle)
            .ok_or(RuntimeError::InvalidShape("刚插入的 body 取不到"))?;
        body.position = desc.position;
        body.rotation = if desc.rotation == Quat::new(0.0, 0.0, 0.0, 0.0) {
            Quat::IDENTITY
        } else {
            desc.rotation.normalize()
        };
        body.lin_vel = desc.lin_vel;
        body.ang_vel = desc.ang_vel;
        // 阻尼系数**跟着 body 走**（存在 `RigidBody` 上），而不是另开一张平行
        // 的表 —— 后者要额外维护「稠密索引 ↔ 槽位」的同步，是本仓吃过的亏
        // （见 `World::order` 的注释：索引域错配会静默改错 body）。
        body.set_damping(desc.damping_linear, desc.damping_angular);

        let index = self.order.len() as u32;
        self.order.push(handle);
        self.specs.push(desc.shape);
        self.good.push(Snapshot {
            position: desc.position,
            rotation: body.rotation,
            lin_vel: desc.lin_vel,
            ang_vel: desc.ang_vel,
        });
        Ok(index)
    }

    /// 移除稠密索引 `index` 处的 body（**保序压缩**）。
    ///
    /// 失败条件：`index >= body_count()`（[`RuntimeError::BodyOutOfBounds`]）。
    pub fn remove_body(&mut self, index: u32) -> Result<(), RuntimeError> {
        let i = index as usize;
        let handle = *self
            .order
            .get(i)
            .ok_or_else(|| RuntimeError::BodyOutOfBounds {
                index,
                count: self.body_count(),
            })?;
        self.bodies.remove(handle).map_err(RuntimeError::from)?;
        self.order.remove(i);
        self.specs.remove(i);
        self.good.remove(i);
        // 接触流形引用 body 句柄，删体后必须丢弃，否则下步会拿到悬垂句柄。
        // 宽相缓存（aabbs / shapes / usable / pairs）按稠密索引寻址，
        // 下一子步的 `sync_shapes` 会整体重建，此处不需同步删。
        self.manifolds
            .retain(|m| m.body_a != handle && m.body_b != handle);
        // 关节同样按 `BodyHandle` 引用 body，删体后必须一并清理。
        // 不清理**不会**导致静默错绑（generation 校验会挡住，`build_joint_rows_into`
        // 把它计入 `joints_skipped`），但会让 `joint_count` 虚高、且每子步为
        // 死句柄做一次无用查找 —— 故在此就地作废。
        //
        // 注意：这里只能把槽位置 `None`，**不能** `retain` 压缩 `joints` ——
        // id 就是下标，压缩会让所有更大的 id 静默错位。
        for slot in &mut self.joints {
            if let Some(spec) = *slot {
                if spec.body_a() == handle || spec.body_b() == handle {
                    *slot = None;
                }
            }
        }
        self.joint_order
            .retain(|&id| self.joints.get(id as usize).and_then(|s| *s).is_some());
        // 删体连带作废了引用它的关节 ⇒ 相连体对表要重建（否则那一对体
        // 会被永久「不互撞」，而关节已经没了）。
        self.sync_joint_links();
        Ok(())
    }

    /// 添加关节，返回其 id。
    ///
    /// `spec` 的 `body_a` / `body_b` 取自 [`World::handle`]（稠密索引 →
    /// [`BodyHandle`]），`anchor_a` / `anchor_b` 是**body 局部系**坐标，
    /// 构建时按 body 旋转转到世界系。
    ///
    /// ## id 契约
    ///
    /// 返回的 id **单调递增、绝不复用**。这与 `BodySlab` 的 generation 是
    /// 同一套防「静默错绑」的设计：调用方可以把 id 长期持有，过期后再次
    /// [`World::remove_joint`] 得到 [`RuntimeError::JointNotFound`]，
    /// 而不会作用到后来创建的另一个关节上。
    ///
    /// ## 拒绝条件
    ///
    /// 下列情形返回 [`RuntimeError`]，**不**接受后再静默丢弃：
    ///
    /// - `body_a == body_b`（自环；`build_joint_row` 也会拒绝，提前拦下
    ///   是为了让调用方在 `add_joint` 处就拿到错误）；
    /// - 任一句柄在本世界中查不到（[`RuntimeError::JointBodyNotFound`]）；
    /// - 锚点非有限；
    /// - 距离关节的 `rest_length` 非有限（负值**允许**，按 `0.0` 处理 ——
    ///   这与 `build_joint_row` 的既有净化规则一致）；
    /// - 铰链关节的 `axis` 非有限或为零向量（方向未定义 ⇒ 退化）；
    /// - 与一个既有活跃关节在 `compare_joint_specs` 下完全相等
    ///   （内容相同的重复关节只会让同一约束被施加两次刚度）。
    ///
    /// # Errors
    ///
    /// 见上；另见 [`RuntimeError::BodyCountOverflow`] 之外的入参类变体。
    pub fn add_joint(&mut self, spec: JointSpec) -> Result<u32, RuntimeError> {
        if spec.body_a() == spec.body_b() {
            return Err(RuntimeError::InvalidJoint("关节两端不能是同一个 body"));
        }
        for handle in [spec.body_a(), spec.body_b()] {
            if self.bodies.get(handle).is_none() {
                return Err(RuntimeError::JointBodyNotFound {
                    index: handle.index,
                    generation: handle.generation,
                });
            }
        }
        if !position_is_finite(spec.anchor_a()) || !position_is_finite(spec.anchor_b()) {
            return Err(RuntimeError::InvalidJoint("关节锚点必须逐分量有限"));
        }
        if let JointSpec::Distance { rest_length, .. } = spec {
            if !rest_length.is_finite() {
                return Err(RuntimeError::InvalidJoint("距离关节的静止长度必须有限"));
            }
        }
        if let Some(axis) = spec.axis() {
            // 铰链轴的方向必须明确：非有限或零向量都判退化（与
            // `build_joint_row` 的同一门槛一致 ⇒ 入口报错与行构建丢弃同口径）。
            if !position_is_finite(axis) {
                return Err(RuntimeError::InvalidJoint("铰链关节的轴必须逐分量有限"));
            }
            if axis.length_squared() <= MIN_HINGE_AXIS_LEN_SQ {
                return Err(RuntimeError::InvalidJoint("铰链关节的轴不能是零向量"));
            }
        }
        // `joint_order` 恒按 `compare_joint_specs` 全序升序，二分定位同时
        // 完成「插入点」与「是否已存在」的判定（比较相等即内容相同）。
        let pos = self.joint_order.partition_point(|&id| {
            self.joints[id as usize]
                .is_some_and(|s| compare_joint_specs(&s, &spec) == core::cmp::Ordering::Less)
        });
        if let Some(&existing) = self.joint_order.get(pos) {
            if let Some(existing_spec) = self.joints[existing as usize] {
                if compare_joint_specs(&existing_spec, &spec) == core::cmp::Ordering::Equal {
                    return Err(RuntimeError::InvalidJoint("与既有活跃关节完全重复"));
                }
            }
        }
        let id = self.next_joint_id;
        self.next_joint_id = self.next_joint_id.wrapping_add(1);
        if self.joints.len() <= id as usize {
            self.joints.resize(id as usize + 1, None);
        }
        self.joints[id as usize] = Some(spec);
        self.joint_order.insert(pos, id);
        // 相连体对表同步：这一对体此后**不参与彼此碰撞**（见 `joint_links`）。
        self.insert_joint_link(spec.body_a(), spec.body_b());
        Ok(id)
    }

    /// 移除关节（按 [`World::add_joint`] 返回的 id）。
    ///
    /// 重复移除同一个 id 返回 [`RuntimeError::JointNotFound`]（id 不复用，
    /// 故不存在「误删到别的关节」的可能）。删体导致的**连带作废**不走这里 ——
    /// 那由 [`World::remove_body`] 直接清掉，`remove_joint` 只接受活跃 id。
    ///
    /// # Errors
    ///
    /// `id` 越界或该槽位已失效时返回 [`RuntimeError::JointNotFound`]。
    pub fn remove_joint(&mut self, id: u32) -> Result<(), RuntimeError> {
        let count = self.joint_order.len();
        let Some(slot) = self.joints.get_mut(id as usize) else {
            return Err(RuntimeError::JointNotFound { id, count });
        };
        if slot.is_none() {
            return Err(RuntimeError::JointNotFound { id, count });
        }
        *slot = None;
        self.joint_order.retain(|&existing| existing != id);
        // 重建相连体对表：同一对体上若还有别的关节，仍应保持「不互撞」。
        self.sync_joint_links();
        Ok(())
    }

    /// 活跃关节数。
    #[inline]
    #[must_use]
    pub const fn joint_count(&self) -> usize {
        self.joint_order.len()
    }

    /// 按 id 取关节规格（`None` = 不存在或已失效）。
    #[inline]
    #[must_use]
    pub fn joint(&self, id: u32) -> Option<JointSpec> {
        self.joints.get(id as usize).copied().flatten()
    }

    /// 按 `compare_joint_specs` 全序升序遍历活跃关节（行序即语义）。
    ///
    /// 迭代顺序**与 `add_joint` 的调用顺序无关** —— 这条确定性契约由
    /// `joint_order` 在插入时即保序维持。
    pub fn joints(&self) -> impl Iterator<Item = (u32, JointSpec)> + '_ {
        self.joint_order.iter().filter_map(|&id| {
            self.joints
                .get(id as usize)
                .copied()
                .flatten()
                .map(|s| (id, s))
        })
    }

    /// 关节相连的两个 body 是否**不参与彼此碰撞**（窄相过滤）。
    ///
    /// 见 [`Self::joint_links`] 的字段文档：相连体同时被「接触」与「关节」
    /// 约束时两条约束互相矛盾，会把场景推爆。
    #[inline]
    fn joint_linked(&self, a: BodyHandle, b: BodyHandle) -> bool {
        let (lo, hi) = link_pair(a, b);
        self.joint_links
            .binary_search_by(|&(x, y)| cmp_link(x, y, lo, hi))
            .is_ok()
    }

    /// 记下一个关节相连的 body 对（幂等：同一对体上的多个关节只记一条）。
    fn insert_joint_link(&mut self, a: BodyHandle, b: BodyHandle) {
        let pair = link_pair(a, b);
        if let Err(pos) = self
            .joint_links
            .binary_search_by(|&(x, y)| cmp_link(x, y, pair.0, pair.1))
        {
            self.joint_links.insert(pos, pair);
        }
    }

    /// 按当前活跃关节**重建**相连体对表（关节增删后调用）。
    ///
    /// 重建而不是增量删，是因为「同一对体上有多个关节」时，删掉其中一个
    /// 并**不**代表这一对体不再相连 —— 增量删会误放行碰撞过滤。
    /// 关节增删是配置期操作（不是热路径），`O(J log J)` 的重建可接受。
    fn sync_joint_links(&mut self) {
        let mut links: Vec<(BodyHandle, BodyHandle)> = self
            .joint_order
            .iter()
            .filter_map(|&id| self.joints.get(id as usize).copied().flatten())
            .map(|s| link_pair(s.body_a(), s.body_b()))
            .collect();
        links.sort_unstable_by(|&(x, y), &(a, b)| cmp_link(x, y, a, b));
        links.dedup();
        self.joint_links = links;
    }

    /// `slot_index` → 稠密索引；该槽位无活跃体时返回 `None`。
    ///
    /// 依赖 [`World::dense_of_slot`] 由当前子步的 `build_islands` 填好。
    #[inline]
    fn dense_of_slot(&self, slot_index: u32) -> Option<u32> {
        match self.dense_of_slot.get(slot_index as usize) {
            Some(&dense) if dense != u32::MAX => Some(dense),
            _ => None,
        }
    }

    /// 现算一份 `slot_index` → 稠密索引映射（`u32::MAX` = 该槽位无活跃体）。
    ///
    /// **每次都新分配一份** —— 只服务两类调用方：只读的
    /// [`Self::partition_rows_by_island`]（收 `&self`，填不了缓存）与测试的
    /// 对照 oracle。热路径（[`Self::solve_partitioned`]，**每子步**一次）走
    /// [`SlotDenseCache::get_or_fill`]，那条路上不再有每子步的分配。
    ///
    /// 与 [`Self::dense_of_slot`] 缓存**同源同构**（同一份 `order` + 同一个
    /// `slot_high_water` + 同一份 [`fill_slot_to_dense`] 填充逻辑），区别只在
    /// **现算 vs 读缓存**：分区是只读查询，可能在子步之外被调用，而
    /// `dense_of_slot` 只在 `build_islands` 里刷新 —— 增删体后不步进就读它，
    /// 会把「稠密索引整体左移」这个事实漏在旧缓存里。
    /// `partition_rows_by_island` 还额外用 `islands.body_count() == body_count()`
    /// 拦下这种不同步，但映射本身先算对，两者不互相依赖。
    ///
    /// 取舍：只读查询**继续现算**而不是也缓存 —— 它不是热路径，且 `&self`
    /// 签名本就不该为"填缓存"而放宽到 `&mut self`（那会把一个纯查询的调用
    /// 点变成可变借用，进而传染给它的所有调用方）。
    fn slot_to_dense(&self) -> Vec<u32> {
        let mut map = Vec::new();
        fill_slot_to_dense(&mut map, &self.bodies, &self.order);
        map
    }

    /// 改写稠密索引处的位姿（teleport）。
    ///
    /// 保持速度不变；同时刷新该体的发散守卫回滚点（teleport 是调用方的
    /// 显式意图，不应被回滚撤销）。
    pub fn set_transform(
        &mut self,
        index: u32,
        position: Vec3,
        rotation: Quat,
    ) -> Result<(), RuntimeError> {
        let i = index as usize;
        let handle = *self
            .order
            .get(i)
            .ok_or_else(|| RuntimeError::BodyOutOfBounds {
                index,
                count: self.body_count(),
            })?;
        if !position_is_finite(position) || !quat_is_finite(rotation) {
            return Err(RuntimeError::InvalidShape("位姿含 NaN 或 Inf"));
        }
        let rotation = if rotation == Quat::new(0.0, 0.0, 0.0, 0.0) {
            Quat::IDENTITY
        } else {
            rotation.normalize()
        };
        if let Some(body) = self.bodies.get_mut(handle) {
            body.position = position;
            body.rotation = rotation;
        }
        if let Some(slot) = self.good.get_mut(i) {
            slot.position = position;
            slot.rotation = rotation;
        }
        Ok(())
    }

    /// 改写稠密索引处的速度。
    pub fn set_velocity(
        &mut self,
        index: u32,
        lin_vel: Vec3,
        ang_vel: Vec3,
    ) -> Result<(), RuntimeError> {
        let i = index as usize;
        let handle = *self
            .order
            .get(i)
            .ok_or_else(|| RuntimeError::BodyOutOfBounds {
                index,
                count: self.body_count(),
            })?;
        if !position_is_finite(lin_vel) || !position_is_finite(ang_vel) {
            return Err(RuntimeError::InvalidShape("速度含 NaN 或 Inf"));
        }
        if let Some(body) = self.bodies.get_mut(handle) {
            body.lin_vel = lin_vel;
            body.ang_vel = ang_vel;
            // 注入速度视作外部唤醒：否则 body 可能在下落中途睡着，
            // 之后 `Solver::integrate` 会整段跳过它，注入的速度永远不生效。
            body.sleep = if body.is_static() {
                SleepState::Static
            } else {
                SleepState::Active
            };
        }
        if let Some(slot) = self.good.get_mut(i) {
            slot.lin_vel = lin_vel;
            slot.ang_vel = ang_vel;
        }
        Ok(())
    }

    /// 推进一帧（`substeps` 个子步，每步 `dt / substeps`）。
    ///
    /// `dt == 0.0` 是合法 no-op。`dt` 非有限或为负返回
    /// [`RuntimeError::InvalidTimeStep`]（**不** panic）。
    pub fn step(&mut self, dt: f32) -> Result<StepStats, RuntimeError> {
        if !dt.is_finite() || dt < 0.0 {
            return Err(RuntimeError::InvalidTimeStep { dt });
        }
        let mut stats = StepStats::default();
        if dt == 0.0 || self.order.is_empty() {
            return Ok(stats);
        }
        let substeps = self.cfg.substeps.max(1);
        let h = dt / substeps as f32;
        stats.substeps = substeps;
        self.solver.set_dt(h);
        // 摩擦系数同步：调用方可以经 [`World::config_mut`] 改 `friction_mu`
        // （「每步可变」的调用方）⇒ 必须在**每帧**把它推进求解器，
        // 否则那个旋钮只在构造时生效一次、之后是死的。
        self.solver.set_friction_mu(self.cfg.friction_mu);
        for _ in 0..substeps {
            self.substep(h, &mut stats)?;
        }
        self.frame = self.frame.wrapping_add(1);
        Ok(stats)
    }

    /// 单个子步的完整管线。
    fn substep(&mut self, h: f32, stats: &mut StepStats) -> Result<(), RuntimeError> {
        self.sync_shapes();
        self.broad_phase(stats);
        self.narrow_phase();
        canonicalize_manifolds(&mut self.manifolds);
        self.build_islands(stats);
        self.apply_gravity();
        // 阻尼（`KNOWN_GAPS` #13）：**在约束求解之前**施加 ⇒ 求解器看到的是
        // 阻尼后的速度 ⇒ 子步结束时关节约束仍被满足（两端阻尼系数不同时尤其
        // 重要）。默认 `k = 0` ⇒ 本步是**逐位 no-op** ⇒ 既有数值不变。
        self.solver.apply_damping(&mut self.bodies);
        self.build_rows(h, stats);
        self.solve_partitioned(stats)?;
        self.wake_unsupported();
        self.apply_guards(stats);
        if self.cfg.warm_start {
            let next = WarmStartCache::capture_from(&self.keys, &self.rows);
            self.warm = next;
        }
        Ok(())
    }

    /// 求解阶段：按岛 fan-out（`KNOWN_GAPS` #2）。
    ///
    /// ```text
    /// resize_scratch 一次（按 slot_high_water，覆盖整片 BodySlab）
    /// for 每个桶（岛号升序）：solve_rows(该桶的行, &mut bodies)
    /// integrate + tick_sleep 一次，在最后
    /// ```
    ///
    /// **本批不引入线程**：`gvpe-scheduler` 的 `pool()` 返回具体
    /// `SequentialPool`，其文档自述"不创建任何 OS 线程"，所以 fan-out 是
    /// **串行**的。这里买到的是保正确性的分解 + 将来上线程的接缝，
    /// **没有加速**。
    ///
    /// ## 逐位等价的前提
    ///
    /// 1. **岛之间不共享 body**：岛由 `build_islands` 用「接触边 ∪ 关节边」
    ///    求出，而每一行的两个端点都来自同一对接触 / 同一个关节 —— 所以同一
    ///    行必同岛，不同岛的行**不碰同一个 body**。于是
    ///    `Solver::flush_scratch` 的成员集在两个岛之间不相交，扫完一个岛不会
    ///    动到另一个岛的冲量。
    /// 2. **`sync_friction_bounds` 的 3 行一组识别不跨桶**：它只能在传进去的
    ///    那一段行切片内部找 `[normal, t1, t2]`。一个接触组的 3 行在输入行序
    ///    里是连续的、又同属一岛，故在桶内仍然连续。
    /// 3. 由 1 + 2，每桶扫 `iterations` 轮与"整表扫 `iterations` 轮"在该桶上
    ///    给出相同结果；两个整世界阶段各跑一次，于是整帧逐位相同。
    ///
    /// 条件 1 + 2 成立时这就是**可证**的等价，而不是"实测没变"。
    /// `tests/golden_island_fanout.rs` 用 123 个 `to_bits()` 把它钉死
    /// （该场景每帧 `order_preserved() == true`，实测 480/480 帧）。
    ///
    /// ## 上面第 2 条的一个**真实**例外（如实记录）
    ///
    /// `sync_friction_bounds` 的判据只是「`rows[i].bias != 0` 且后两行
    /// `bias == 0`」，它不检查那三行是不是**同一个接触组**。接触法向行后面紧跟
    /// 的必然是本组的 `t1` / `t2`，所以接触永远不会误判；但**关节行可以**：
    /// 距离 / 点关节的行带 `bias = -bias_beta * 误差 / dt`，误差非零时
    /// `bias != 0`，而整表扫描可能把它后面**另一个岛**的两行零 `bias` 行
    /// 认成一组，给它们刷上 `±μ·|λ_joint|` 的摩擦界。
    ///
    /// fan-out 之后这种跨桶误识别**不再发生**（桶内看不到别岛的行）。因此：
    /// 在「多个关节岛 + 至少一个带非零误差的关节」这类帧里，按岛 fan-out 与
    /// 旧的整表顺序**可能**有位差 —— 方向是"把一个原本错误的摩擦界去掉"。
    /// 本仓库当前的所有测试场景（含 123 常量的 golden 场景）都不落在这一类里，
    /// 故实测无一 bit 变化；这条记录在此是为了让"逐位等价"这句话有个明确的
    /// 适用边界，而不是被当成无条件的定理。
    ///
    /// ## `RowPartitionError` 在本管线里不可达（逐变体论证）
    ///
    /// 分区由**本子步刚刷新过的** `rows` / `islands` / `bodies` 建：
    ///
    /// - `StaleIslands`：要求 `islands.body_count() != body_count()`。但
    ///   `build_islands`（本方法上游第 5 步）刚用 `self.body_count()` 作参数
    ///   调过 `islands.rebuild`，两者必然相等。
    /// - `StaleEndpoint`：要求某行端点句柄过不了 `bodies.get` 的 generation
    ///   校验。行的句柄来自 `build_rows` 遍历 `self.manifolds` 时的同一次
    ///   `bodies.get`，而这中间没有任何增删体。
    /// - `SplitRow`：要求一行的两端解析出不同岛。`build_islands` 的边集
    ///   **就是** `build_rows` 的行端点集（接触取自同一份 `manifolds`，关节取自
    ///   同一份 `joints()`；关节被 `joints_skipped` 丢弃只会**少**一行，不会
    ///   多出一行跨岛行），故每行两端由构造就同岛。
    /// - `IslandIdOutOfRange`：岛号来自 `islands.island_of`，桶照
    ///   `islands.batches()` 一一建出，必在界内。
    /// - `InvariantViolated`：构造期自检，只可能来自本模块自身的 bug。
    ///
    /// ## 万一真发生了：退回整份行序，并且**记账**
    ///
    /// 上面五条里任何一条被证伪都是**索引域失配**：此时"哪行属于哪个岛"
    /// 已经不可信，按岛求解等于把一份可能错位的映射喂进求解器 —— 那正是本仓
    /// 吃过两次亏的静默错误（被静默丢弃的边、被静默重映射的索引）。所以
    /// **不继续按岛解**，而是退回本批次之前的行为（整份扁平行序一次求解，
    /// 位级正确），并把 [`StepStats::partition_fallbacks`] 加一。
    ///
    /// 这个退回**是响的**，不是静默兜底：它有公开计数器，而正常帧该计数器
    /// 恒为 `0`。之所以不 `panic` / 不 `expect`：`World::step` 是 C ABI
    /// （`gvpe-ffi`）可达的入口，跨 FFI 边界 panic 会直接 abort 进程；本 crate
    /// 的失败通道是 [`RuntimeError`]，而 `RuntimeError` 的变体集合由
    /// `gvpe-ffi` 的穷尽 `match` 钉住（新增变体会连带改 C 侧错误码表）。
    fn solve_partitioned(&mut self, stats: &mut StepStats) -> Result<(), RuntimeError> {
        // 分区失败 → 退回整份行序（见本方法文档末节）。
        //
        // 映射走缓存而非现算：`order` 在两次增删体之间不变，故稳态下（本分支
        // 首次填充之后）每帧 `substeps` 次调用**全部命中**，一次分配都不做；
        // 只有增删体或首次调用才真正重填一次。
        //
        // 借用说明（三处都必须不相交，故先各自取值）：
        // - `dense_body_count` 先算出来 —— `body_count()` 收 `&self`（整个
        //   `World`），会与 `slot_dense` 的 `&mut` 冲突；
        // - `get_or_fill` 的返回值只挂在 `self.slot_dense` 上，`&self.bodies` /
        //   `&self.order` 的借用当场结束；
        // - 于是 `&mut self.partition`（重绑定借用）与上两者是不同字段，并存合法。
        let dense_body_count = self.body_count();
        let slot_to_dense = self.slot_dense.get_or_fill(&self.bodies, &self.order);
        if self
            .partition
            .rebuild_into(
                &self.rows,
                &self.islands,
                &self.bodies,
                slot_to_dense,
                dense_body_count,
            )
            .is_err()
        {
            stats.partition_fallbacks += 1;
            let mut flat = self.rows.clone();
            self.solver.resize_scratch(&self.bodies);
            self.solver.solve_rows(&mut flat, &mut self.bodies)?;
            self.solver.integrate_and_sleep(&mut self.bodies);
            return Ok(());
        }

        // scratch 按整片 BodySlab 的槽位上界定尺寸，**只定一次**：每桶各定一次
        // 会把前桶累积的冲量清成 0。
        self.solver.resize_scratch(&self.bodies);

        // 逐桶求解，岛号升序（`bucket_rows_iter_mut` 的遍历序就是桶下标序，
        // 而桶下标 == 岛号，见 `RowPartition::validate`）。空岛照样被访问，
        // `solve_rows` 对空行切片直接返回 —— 空岛是"这一子步它没有约束"，
        // 不是"它不存在"。
        //
        // 借用说明：`self.partition` 是 `World` 的字段，而 `for` 体里借的是
        // `self.solver` / `self.bodies` 两个**互不相交**的字段，编译期即可确认。
        for (_island, rows) in self.partition.bucket_rows_iter_mut() {
            self.solver.solve_rows(rows, &mut self.bodies)?;
        }

        // 整世界阶段：每个 body 只被积分一次、只 tick 一次 sleep。
        self.solver.integrate_and_sleep(&mut self.bodies);
        Ok(())
    }

    /// 同步世界形状与 AABB（稠密索引 → `aabbs` / `shapes` / `usable`）。
    fn sync_shapes(&mut self) {
        self.aabbs.clear();
        self.shapes.clear();
        self.usable.clear();
        let m = self.cfg.aabb_margin;
        let margin = Vec3::new(m, m, m);
        for (i, handle) in self.order.iter().copied().enumerate() {
            let (position, rotation) = self
                .bodies
                .get(handle)
                .map_or((Vec3::ZERO, Quat::IDENTITY), |b| (b.position, b.rotation));
            let spec = &self.specs[i];
            if let (Some(bb), Some(shape)) = (
                spec.aabb(position, rotation),
                spec.to_world(position, rotation),
            ) {
                self.aabbs.push(expand(bb, margin));
                self.shapes.push(shape);
                self.usable.push(true);
            } else {
                // 形状合法但位姿发散（divergence guard 尚未回滚 / 本步刚发散）：
                // 退化为零体积盒并在窄相跳过 —— NaN 参与的宽相比较对一切为假，
                // 与其让它静默漏检，不如显式标记不可用。
                self.aabbs.push(Aabb::ZERO);
                self.shapes.push(Shape::Sphere {
                    center: Vec3::ZERO,
                    radius: f32::MIN_POSITIVE,
                });
                self.usable.push(false);
            }
        }
    }

    /// 宽相：AABB BVH 产出候选对。
    ///
    /// 走 [`gvpe_collision::bvh_broad_phase_into`] 而非
    /// `bvh_broad_phase`：后者每子步从零建树并返回全新 `Vec`，实测 n=997 时
    /// 单次 **1005 次堆分配**（`KNOWN_GAPS` #4）。前者复用 `self.bvh_scratch`
    /// 的节点池 / 索引 / 质心 / 归并缓冲 / 遍历栈，预热后 0 次。
    ///
    /// `self.pairs` 改为**就地清空重填**而不是被整体替换，容量跨帧留下 ——
    /// 它原先是被 `=` 整个换掉的，这也是每子步 1 次分配的来源之一。
    ///
    /// pair 集合与顺序不变，所以窄相 → 流形 → 行序 → 求解结果的整条链
    /// 逐位不变（黄金常量零改动即证据）。
    fn broad_phase(&mut self, stats: &mut StepStats) {
        gvpe_collision::bvh_broad_phase_into(&self.aabbs, &mut self.bvh_scratch, &mut self.pairs);
        stats.broad_phase_pairs += self.pairs.len() as u32;
    }

    /// 窄相：候选对 → 接触流形。
    ///
    /// **两类候选对在这里被跳过**（不产生流形 ⇒ 不产生约束行）：
    /// - **关节相连的两个体**（`KNOWN_GAPS` #12）：铰链要求锚点重合，而接触
    ///   禁止穿透 ⇒ 两条约束互相矛盾；
    /// - **两个都静态的体**（`KNOWN_GAPS` #11）：两者都不可动 ⇒ 接触约束
    ///   **永远无法被满足**（`effective_mass == 0`）⇒ 求解器会按其刻意设计
    ///   报 `DegenerateJacobian` ⇒ 而「静态盒恰好相切」是正常搭景手法。
    fn narrow_phase(&mut self) {
        self.manifolds.clear();
        self.touching.clear();
        self.touching.resize(self.order.len(), false);
        for &(ia, ib) in &self.pairs {
            let (a, b) = (ia as usize, ib as usize);
            if !self.usable.get(a).copied().unwrap_or(false)
                || !self.usable.get(b).copied().unwrap_or(false)
            {
                continue;
            }
            let (Some(ha), Some(hb)) = (self.order.get(a), self.order.get(b)) else {
                continue;
            };
            // **关节相连的两个体不互撞**：铰链让两体在枢轴处相对转动，
            // 而端对端的 box 在枢轴处共享一个面 —— 若同时让它们碰撞，
            // 「接触禁止穿透」与「关节要求锚点重合」互相矛盾，会把场景推爆。
            // 详见 [`Self::joint_links`] 的字段文档与实测数据。
            if self.joint_linked(*ha, *hb) {
                continue;
            }
            // **两个都静态的体之间不存在需要求解的接触**（`KNOWN_GAPS` #11）。
            //
            // 静态体不可动（`inv_mass == 0`）⇒ 两者之间的接触约束**永远无法被
            // 满足**（`effective_mass == 0`）⇒ `gvpe_solver::Solver::solve_row`
            // 按其**刻意设计**报 `DegenerateJacobian`（它拒绝把「静态+静态」
            // 短路掉，理由是「把一个真实错误悄悄吞成成功」）。
            //
            // 但在**运行时**这一层，「两块静态盒恰好相切」是**正常搭景手法**
            // ——「地面由两块方砖拼成」「容器由四块板拼成」「L 形墙用两块拼」
            // 都会产生静态-静态接触 ⇒ 让它们**整帧 `Err`** 是不能接受的。
            //
            // ⇒ 决定在**窄相**就不为这种对产生流形（与上面 `joint_linked`
            // 同款）：两个都不可动的体之间，冲量无意义（行业标准：主流引擎
            // 同样不把两个都不可动的体放进碰撞对）。
            //
            // **求解器侧一个字没动** —— 它的「静态+静态 ⇒ 报错」设计原样保留
            // （低层组件无法知道调用方的意图；是**运行时**决定「这种对不需要
            // 接触」）。直接给求解器喂这种行的其它调用方仍会拿到那个错误。
            if self.both_static(*ha, *hb) {
                continue;
            }
            if let Some(manifold) =
                crate::narrow::narrow_phase(*ha, *hb, &self.shapes[a], &self.shapes[b])
            {
                if !manifold.is_empty() {
                    self.touching[a] = true;
                    self.touching[b] = true;
                    self.manifolds.push(manifold);
                }
            }
        }
    }

    /// 两个句柄是否都指向**静态体**（`mass == 0` ⇒ `inv_mass == 0`）。
    ///
    /// 句柄失效（已删体 / generation 过期）时返回 `false` —— 那条路径由
    /// 上游的 `self.order.get(...)` 守卫先拦掉，这里只是不制造第二套语义。
    fn both_static(&self, a: BodyHandle, b: BodyHandle) -> bool {
        match (self.bodies.get(a), self.bodies.get(b)) {
            (Some(x), Some(y)) => x.is_static() && y.is_static(),
            _ => false,
        }
    }

    /// 物理岛构建（union-find 连通分量）。
    ///
    /// 边集 = **接触边 ∪ 关节边**。关节边不可省：刚性相连的两个 body 若
    /// 落进不同岛，未来的岛级并行（`KNOWN_GAPS` #2）会让同一个约束在两个
    /// 独立求解器里各求一次，互相看不见对方的解。
    fn build_islands(&mut self, stats: &mut StepStats) {
        // 槽位高水位只增不减，故 `dense_of_slot` 必须按它开长度、而不是按
        // `body_count`；值填的是**稠密索引**，`rebuild` 的 `body_count`
        // 参数才是稠密数 —— 两者必须同域。
        let high_water = self.bodies.slot_high_water();
        self.dense_of_slot.clear();
        self.dense_of_slot.resize(high_water, u32::MAX);
        for (dense, handle) in self.order.iter().copied().enumerate() {
            if let Some(body) = self.bodies.get(handle) {
                if (body.slot_index as usize) < high_water {
                    self.dense_of_slot[body.slot_index as usize] = dense as u32;
                }
            }
        }

        let mut pairs: Vec<ContactPair> =
            Vec::with_capacity(self.manifolds.len() + self.joint_order.len());
        for manifold in &self.manifolds {
            let (Some(ba), Some(bb)) = (
                self.bodies.get(manifold.body_a),
                self.bodies.get(manifold.body_b),
            ) else {
                continue;
            };
            // 端点一律转成稠密索引：直接用 `slot_index` 会在删体后越界，
            // 被 `normalize_edges` 当成"越界边"静默丢弃（实测：两球重叠却
            // 报 2 个岛）。
            let (Some(a), Some(b)) = (
                self.dense_of_slot(ba.slot_index),
                self.dense_of_slot(bb.slot_index),
            ) else {
                continue;
            };
            pairs.push(ContactPair { a, b });
        }
        for (_, spec) in self.joints() {
            let (Some(ba), Some(bb)) = (
                self.bodies.get(spec.body_a()),
                self.bodies.get(spec.body_b()),
            ) else {
                continue;
            };
            let (Some(a), Some(b)) = (
                self.dense_of_slot(ba.slot_index),
                self.dense_of_slot(bb.slot_index),
            ) else {
                continue;
            };
            pairs.push(ContactPair { a, b });
        }
        self.islands.rebuild(self.body_count(), &pairs);
        stats.island_count = self.islands.count() as u32;
        stats.largest_island = self.islands.largest_size() as u32;
    }

    /// 把重力写进 `accumulated_force`。
    ///
    /// `Solver::integrate` 按 `accumulated_force * inv_mass * dt` 缩放，
    /// 故要得到 `Δv = g·dt` 需 `F = m·g`。
    fn apply_gravity(&mut self) {
        let g = self.cfg.gravity;
        for body in self.bodies.iter_mut() {
            if body.is_static() {
                continue;
            }
            body.accumulated_force = body.accumulated_force + g * body.mass;
        }
    }

    /// 接触流形 → 约束行（带 warm-start）。
    fn build_rows(&mut self, h: f32, stats: &mut StepStats) {
        let cfg = ContactConfig {
            bias_beta: self.cfg.bias_beta,
            dt: h,
            mu: self.cfg.friction_mu,
            max_penetration: self.cfg.max_penetration,
        };
        let warm = if self.cfg.warm_start {
            Some(&self.warm)
        } else {
            None
        };
        self.rows.clear();
        self.keys.clear();
        for manifold in &self.manifolds {
            let (Some(ba), Some(bb)) = (
                self.bodies.get(manifold.body_a),
                self.bodies.get(manifold.body_b),
            ) else {
                continue;
            };
            let anchors = ContactAnchors::new(ba.position, bb.position);
            let constraint =
                ContactConstraint::build_with_warm_start(manifold, anchors, &cfg, warm);
            if let Some(cache) = warm {
                stats.warm_start_hits += constraint
                    .keys()
                    .iter()
                    .filter(|k| cache.get(k).is_some())
                    .count() as u32;
            }
            self.keys.extend_from_slice(constraint.keys());
            self.rows.extend_from_slice(constraint.rows());
        }
        // 关节行**追加在接触行之后** —— 与 `gvpe_constraint::build_frame_rows`
        // 规定的行序一致，求解器按行序做 Gauss–Seidel 扫描（行序即语义）。
        // 接触侧仍是上面的手写循环而非 `build_frame_rows` 调用，是为了保住
        // `warm_start_hits` 的逐接触记账（`BuildReport` 不带该计数）。
        let joint_cfg = JointConfig {
            bias_beta: self.cfg.bias_beta,
            dt: h,
        };
        let before_joints = self.rows.len();
        self.joint_live.clear();
        self.joint_live.reserve(self.joint_order.len());
        for &id in &self.joint_order {
            if let Some(spec) = self.joints[id as usize] {
                self.joint_live.push(spec);
            }
        }
        let report =
            build_joint_rows_into(&self.joint_live, &self.bodies, &joint_cfg, &mut self.rows);
        stats.joint_rows += (self.rows.len() - before_joints) as u32;
        stats.joints_skipped += report.stats.joints_skipped;
        stats.constraint_rows += self.rows.len() as u32;
        stats.contact_manifolds += self.manifolds.len() as u32;
    }

    /// 唤醒「已入睡但本步无任何接触」的体（前提：重力非零）。
    ///
    /// ## 为什么需要
    ///
    /// `gvpe_solver::Solver::solve` 在 `integrate` 之后才 `tick_sleep`，
    /// 而 `tick_sleep` 只看速度阈值、不看有没有支撑接触。于是存在这条死路：
    /// 体在**零重力**下静止 → 速度恒为 0 → 入 `Sleeping` → 之后调用方把
    /// 重力改成非零 → `Solver::integrate` 整段跳过 `Sleeping` 的体 →
    /// 重力**永远不生效**。实测复现：`set_gravity` 后再跑 600 帧，位置
    /// 一毫米不动。
    ///
    /// ## 判据
    ///
    /// 重力非零 **且** 该体本步 `touching == false` → 它在自由空间里，
    /// 却被判为"静止"。这不是静止，是卡死。静置在支撑面上的体每步都有
    /// 接触流形（`touching == true`），不受本规则影响。
    ///
    /// 静态体（`SleepState::Static`）不在 `Sleeping` 态，天然被排除。
    fn wake_unsupported(&mut self) {
        if self.cfg.gravity == Vec3::ZERO {
            return;
        }
        for (i, handle) in self.order.iter().copied().enumerate() {
            if self.touching.get(i).copied().unwrap_or(true) {
                continue;
            }
            if let Some(body) = self.bodies.get_mut(handle) {
                if body.sleep == SleepState::Sleeping {
                    body.sleep = SleepState::Active;
                    body.frames_below_threshold = 0;
                }
            }
        }
    }

    /// 护栏：限速 + 发散守卫。
    fn apply_guards(&mut self, stats: &mut StepStats) {
        if let Some(max_speed) = self.cfg.max_speed {
            if max_speed.is_finite() && max_speed > 0.0 {
                for body in self.bodies.iter_mut() {
                    if body.is_static() {
                        continue;
                    }
                    let speed = body.lin_vel.length();
                    if speed.is_finite() && speed > max_speed {
                        body.lin_vel = body.lin_vel * (max_speed / speed);
                        stats.speed_clamps += 1;
                    }
                }
            }
        }
        if !self.cfg.divergence_guard {
            return;
        }
        for (i, handle) in self.order.iter().copied().enumerate() {
            let Some(body) = self.bodies.get_mut(handle) else {
                continue;
            };
            let diverged = !position_is_finite(body.position)
                || !position_is_finite(body.lin_vel)
                || !position_is_finite(body.ang_vel)
                || !quat_is_finite(body.rotation);
            if !diverged {
                self.good[i] = Snapshot {
                    position: body.position,
                    rotation: body.rotation,
                    lin_vel: body.lin_vel,
                    ang_vel: body.ang_vel,
                };
                continue;
            }
            let snapshot = self.good[i];
            body.position = snapshot.position;
            body.rotation = snapshot.rotation;
            body.lin_vel = snapshot.lin_vel;
            body.ang_vel = snapshot.ang_vel;
            body.accumulated_force = Vec3::ZERO;
            body.accumulated_torque = Vec3::ZERO;
            body.sleep = if body.is_static() {
                SleepState::Static
            } else {
                SleepState::Active
            };
            stats.guard_rollbacks += 1;
        }
    }
}

/// AABB 各向外扩 `margin`。
fn expand(bb: Aabb, margin: Vec3) -> Aabb {
    Aabb::new(bb.min - margin, bb.max + margin)
}

/// `BodyHandle` 全序比较（`BodyHandle` 未实现 `Ord`）。
///
/// 与 `gvpe-constraint` 的 `cmp_handle` 同口径（先 `index` 后 `generation`）。
#[inline]
fn cmp_handle(a: BodyHandle, b: BodyHandle) -> core::cmp::Ordering {
    a.index
        .cmp(&b.index)
        .then_with(|| a.generation.cmp(&b.generation))
}

/// 关节相连对：把 `(a, b)` 规范化成 `(小, 大)`（按 [`cmp_handle`]）。
#[inline]
fn link_pair(a: BodyHandle, b: BodyHandle) -> (BodyHandle, BodyHandle) {
    if cmp_handle(a, b) == core::cmp::Ordering::Greater {
        (b, a)
    } else {
        (a, b)
    }
}

/// 相连对 `(x, y)` 与 `(a, b)` 的全序比较。
#[inline]
fn cmp_link(x: BodyHandle, y: BodyHandle, a: BodyHandle, b: BodyHandle) -> core::cmp::Ordering {
    cmp_handle(x, a).then_with(|| cmp_handle(y, b))
}

/// `slot_index` → 稠密索引；槽位无活跃体 / 越界时 `None`。
///
/// `map` 的**长度**按 `slot_high_water` 开、`u32::MAX` 表示"该槽位无活跃体"，
/// 它的**值**才是稠密索引 —— 两个域必须同域，混用就是 `9fd19d8` 修的那类错位。
fn lookup_dense(slot_to_dense: &[u32], slot: u32) -> Option<u32> {
    match slot_to_dense.get(slot as usize) {
        Some(&dense) if dense != u32::MAX => Some(dense),
        _ => None,
    }
}

/// 行端点句柄 → 所属岛（`handle` → 槽位 → 稠密索引 → 岛）。
///
/// 任一环失败都返回 `None`，由调用方转成可定位的 [`RowPartitionError`]。
/// `bodies.get` 是**唯一**做 generation 校验的一环：删掉的 body 句柄在此返回
/// `None`，而它的槽位可能已被新 body 复用 —— 跳过这一步就会静默错绑。
fn resolve_island(
    bodies: &BodySlab,
    slot_to_dense: &[u32],
    islands: &Islands,
    handle: BodyHandle,
) -> Option<IslandId> {
    let body = bodies.get(handle)?;
    let dense = lookup_dense(slot_to_dense, body.slot_index)?;
    islands.island_of(dense)
}

/// 各桶 `source` 按桶序展平后是否恰为 `0..row_count`（升序、无洞）。
///
/// 即「拼接结果与输入行序逐位同序」。构造期已证 P1（每行恰一份）+ P2（桶内逐位
/// 忠实），故这个升序条件与「拼接逐位等于输入」互为充要。
fn is_order_preserved(buckets: &[RowBucket], row_count: usize) -> bool {
    let mut expected = 0usize;
    for bucket in buckets {
        for &src in &bucket.source {
            if src as usize != expected {
                return false;
            }
            expected += 1;
        }
    }
    expected == row_count
}

/// 两个 [`ConstraintRow`] 是否**逐位**相同。
///
/// 不能用 `PartialEq`：`f32` 的 `+0.0 == -0.0` 为真、`NaN != NaN` 也为真 ——
/// 两者都会把"位不同"判成"相同"，正好放过"行被改写"这类回归。句柄是整数，
/// `PartialEq` 对整数是位安全的，可直接用。
fn row_bits_eq(a: &ConstraintRow, b: &ConstraintRow) -> bool {
    a.body_a == b.body_a
        && a.body_b == b.body_b
        && a.jacobian
            .iter()
            .zip(&b.jacobian)
            .all(|(x, y)| x.to_bits() == y.to_bits())
        && a.bias.to_bits() == b.bias.to_bits()
        && a.compliance.to_bits() == b.compliance.to_bits()
        && a.lambda.to_bits() == b.lambda.to_bits()
        && a.lower.to_bits() == b.lower.to_bits()
        && a.upper.to_bits() == b.upper.to_bits()
}

// ───────────────────────── 白盒测试 ─────────────────────────
//
// 发散守卫的触发前提是 body 状态含 `NaN`，而公开 API（`add_body` /
// `set_transform` / `set_velocity`）已在入口处拦截这类输入。因此这里直接
// 操作私有状态注入 `NaN`，验证守卫本身确实会回滚 —— 守卫是纵深防御，
// 不能因为"正常路径走不到"就既不实现也不测。

#[cfg(test)]
mod tests {
    use super::*;

    /// 往指定 body 的位姿里注入 `NaN`，绕过公开 API 的校验。
    fn poison(world: &mut World, index: u32) {
        let handle = world.order[index as usize];
        let body = world.bodies.get_mut(handle).expect("body 在池中");
        body.position = Vec3::new(f32::NAN, f32::NAN, f32::NAN);
    }

    #[test]
    fn divergence_guard_rolls_back_to_last_good_state() {
        // `substeps = 1` 让"回滚"可逐位断言：多子步时守卫在每个子步末各跑
        // 一次，第一次回滚后第二个子步会正常积分，末态自然不再等于回滚点。
        let mut w = World::new(WorldConfig {
            substeps: 1,
            ..WorldConfig::default()
        });
        w.add_body(BodyDesc::cube(Vec3::new(0.0, -0.5, 0.0), 5.0, 0.0))
            .unwrap();
        let ball = w
            .add_body(BodyDesc::sphere(Vec3::new(0.0, 3.0, 0.0), 0.5, 1.0))
            .unwrap();

        // 先跑几帧建立可信回滚点。
        for _ in 0..5 {
            w.step(1.0 / 60.0).unwrap();
        }
        let good = w.transform(ball).unwrap();

        poison(&mut w, ball);
        let stats = w.step(1.0 / 60.0).unwrap();
        assert_eq!(stats.guard_rollbacks, 1, "含 NaN 的 body 应被回滚一次");
        assert_eq!(
            w.transform(ball).unwrap(),
            good,
            "回滚后应恢复到上一份可信状态"
        );
        // 质量不是确定性契约（它在 `add_body` 时定死、之后无人改写），
        // 这里要抓的是"回滚没有把 body 的物理量改坏"，故用容差而非逐位。
        assert!(
            (w.mass(ball).unwrap() - 1.0).abs() < 1.0e-6,
            "回滚后质量应仍为 1，实际 {}",
            w.mass(ball).unwrap()
        );
    }

    #[test]
    fn divergence_guard_wakes_the_rolled_back_body() {
        let mut w = World::new(WorldConfig {
            substeps: 4,
            iterations: 12,
            ..WorldConfig::default()
        });
        w.add_body(BodyDesc::cube(Vec3::new(0.0, -1.0, 0.0), 1.0, 0.0))
            .unwrap();
        let ball = w
            .add_body(BodyDesc::sphere(Vec3::new(0.0, 0.5, 0.0), 0.5, 1.0))
            .unwrap();
        for _ in 0..300 {
            w.step(1.0 / 60.0).unwrap();
        }
        assert_eq!(
            w.sleep_state(ball).unwrap(),
            SleepState::Sleeping,
            "前置条件：静置的球应已入睡"
        );

        poison(&mut w, ball);
        let stats = w.step(1.0 / 60.0).unwrap();
        assert_eq!(stats.guard_rollbacks, 1);
        assert_eq!(
            w.sleep_state(ball).unwrap(),
            SleepState::Active,
            "回滚后必须唤醒 —— 否则回滚到静止速度的体仍被 integrate 跳过"
        );
    }

    #[test]
    fn divergence_guard_can_be_disabled() {
        let mut w = World::new(WorldConfig {
            substeps: 1,
            divergence_guard: false,
            ..WorldConfig::default()
        });
        w.add_body(BodyDesc::cube(Vec3::new(0.0, -0.5, 0.0), 5.0, 0.0))
            .unwrap();
        let ball = w
            .add_body(BodyDesc::sphere(Vec3::new(0.0, 3.0, 0.0), 0.5, 1.0))
            .unwrap();
        for _ in 0..5 {
            w.step(1.0 / 60.0).unwrap();
        }
        poison(&mut w, ball);
        let stats = w.step(1.0 / 60.0).unwrap();
        assert_eq!(stats.guard_rollbacks, 0, "守卫关闭时不应回滚");
        let (p, _) = w.transform(ball).unwrap();
        assert!(p.y.is_nan(), "守卫关闭时 NaN 会传播（这正是关闭它的代价）");
    }

    #[test]
    fn unusable_shape_marks_body_out_of_collision() {
        // 位姿发散的 body 在窄相前应被标记为 `usable = false`，
        // 而不是让含 NaN 的 AABB 参与宽相（NaN 比较恒为假 → 静默漏检）。
        let mut w = World::new(WorldConfig {
            substeps: 1,
            divergence_guard: false,
            ..WorldConfig::default()
        });
        w.add_body(BodyDesc::cube(Vec3::new(0.0, -0.5, 0.0), 5.0, 0.0))
            .unwrap();
        let ball = w
            .add_body(BodyDesc::sphere(Vec3::new(0.0, 0.5, 0.0), 0.5, 1.0))
            .unwrap();
        poison(&mut w, ball);
        let stats = w.step(1.0 / 60.0).unwrap();
        assert_eq!(
            stats.contact_manifolds, 0,
            "位姿发散的体不得产出任何接触流形"
        );
    }

    /// 零重力下入睡的体，在重力出现后必须被唤醒。
    ///
    /// 没有 `wake_unsupported` 时的实测：改重力后再跑 600 帧，位置一毫米
    /// 不动 —— `Solver::integrate` 整段跳过 `Sleeping` 的体，重力永远不生效。
    #[test]
    fn gravity_wakes_a_body_that_slept_in_free_space() {
        let mut w = World::new(WorldConfig {
            gravity: Vec3::ZERO,
            substeps: 4,
            iterations: 12,
            ..WorldConfig::default()
        });
        let free = w
            .add_body(BodyDesc::sphere(Vec3::new(0.0, 10.0, 0.0), 0.5, 1.0))
            .unwrap();
        let resting = w
            .add_body(BodyDesc::sphere(Vec3::new(3.0, 0.5, 0.0), 0.5, 1.0))
            .unwrap();
        w.add_body(BodyDesc::cube(Vec3::new(3.0, -1.0, 0.0), 1.0, 0.0))
            .unwrap();

        for _ in 0..300 {
            w.step(1.0 / 60.0).unwrap();
        }
        assert_eq!(
            w.sleep_state(free).unwrap(),
            SleepState::Sleeping,
            "前置条件：自由空间中零速度的体应入睡"
        );
        assert_eq!(
            w.sleep_state(resting).unwrap(),
            SleepState::Sleeping,
            "前置条件：有支撑的体也应入睡"
        );

        w.set_gravity(Vec3::new(0.0, -9.81, 0.0));
        for _ in 0..60 {
            w.step(1.0 / 60.0).unwrap();
        }
        let (p, _) = w.transform(free).unwrap();
        assert!(p.y < 9.5, "自由空间中醒来的体应开始下落，实际 {}", p.y);
        assert_eq!(
            w.sleep_state(resting).unwrap(),
            SleepState::Sleeping,
            "有支撑接触的体不应被误唤醒"
        );
    }

    // ───────────── 约束行按岛分区（`KNOWN_GAPS` #2 的 fan-out 单元） ─────────────
    //
    // 放在白盒模块里的理由：忠实性断言要拿**输入行序**做对照，而 `World::rows`
    // 是私有缓冲，只有 `world` 的子模块能直接看到。公开 API 侧的交叉校验在
    // `tests.rs`（桶数 vs `StepStats::island_count`）与
    // `tests/golden_island_fanout.rs`（访问序列 vs 岛号升序）。

    /// 3 簇互不相连的球 → **实测 3 个岛**。
    ///
    /// 前置条件本身就是断言对象：若有人改窄相 / 关节接线让簇粘连，`island_count`
    /// 会掉到 2 甚至 1，此时下面的分区断言就变成"对 1 个岛也成立"的空断言。
    /// 故 `island_count >= 3` 必须写死在测试体里，不能只靠"场景看起来是 3 簇"。
    fn three_island_scene() -> World {
        let mut w = World::new(WorldConfig {
            substeps: 1,
            gravity: Vec3::ZERO,
            ..WorldConfig::default()
        });
        // 簇 0：接触相连（两球重叠）。
        w.add_body(BodyDesc::sphere(Vec3::ZERO, 0.5, 1.0)).unwrap();
        w.add_body(BodyDesc::sphere(Vec3::new(0.9, 0.0, 0.0), 0.5, 1.0))
            .unwrap();
        // 簇 1：接触相连（两球重叠）。与簇 0 相距 20 m，AABB 绝不重叠。
        w.add_body(BodyDesc::sphere(Vec3::new(20.0, 0.0, 0.0), 0.5, 1.0))
            .unwrap();
        w.add_body(BodyDesc::sphere(Vec3::new(20.9, 0.0, 0.0), 0.5, 1.0))
            .unwrap();
        // 簇 2：**零接触**，靠距离关节相连（专测关节行也进分区）。
        // 静止长度取当前间距 2 m，关节在初始位姿下即被满足 → 不产生运动。
        let c0 = w
            .add_body(BodyDesc::sphere(Vec3::new(40.0, 0.0, 0.0), 0.2, 1.0))
            .unwrap();
        let c1 = w
            .add_body(BodyDesc::sphere(Vec3::new(42.0, 0.0, 0.0), 0.2, 1.0))
            .unwrap();
        w.add_joint(JointSpec::Distance {
            body_a: w.handle(c0).unwrap(),
            body_b: w.handle(c1).unwrap(),
            anchor_a: Vec3::ZERO,
            anchor_b: Vec3::ZERO,
            rest_length: 2.0,
            compliance: 0.0,
        })
        .unwrap();
        w
    }

    /// 逐条核对分区对输入行的忠实性（P1 恰一归属 / P2 稳定 + 逐位 / P3 岛一致）。
    ///
    /// 抽成 helper 是为了让"性质"只有**一处**定义：三个测试各抄一遍的话，迟早
    /// 有一份被改弱而没人发现。任一条不成立都会带上行号 / 岛号 / 源行号失败。
    fn assert_partition_is_faithful(w: &World, p: &RowPartition) {
        let input: &[ConstraintRow] = &w.rows;

        // 桶与岛一一对应、按编号升序（含无行的空岛）。
        assert_eq!(
            p.buckets().len(),
            w.islands.count(),
            "桶数须等于岛数（每个岛一个桶，含空岛）"
        );
        for (k, bucket) in p.buckets().iter().enumerate() {
            assert_eq!(
                bucket.island.index() as usize,
                k,
                "桶下标须即岛号（升序、与 batches() 同序）"
            );
            assert_eq!(
                bucket.rows.len(),
                bucket.source.len(),
                "岛 {k}：rows 与 source 必须等长同序"
            );
        }

        // P1「不丢」：各桶行数之和等于输入行数。
        assert_eq!(
            p.buckets().iter().map(|b| b.rows.len()).sum::<usize>(),
            input.len(),
            "各桶行数之和须等于输入行数（不丢行）"
        );

        // P1「不重」+ P2「稳定 / 逐位」+ P3「岛一致」：逐行核对。
        let dense_map = w.slot_to_dense();
        let mut seen = vec![false; input.len()];
        for (k, bucket) in p.buckets().iter().enumerate() {
            for (i, (&src, row)) in bucket.source.iter().zip(&bucket.rows).enumerate() {
                let flag = seen
                    .get_mut(src as usize)
                    .unwrap_or_else(|| panic!("岛 {k} 引用了不存在的源行 {src}"));
                assert!(!*flag, "源行 {src} 被分进了多个桶（重复）");
                *flag = true;

                if i > 0 {
                    assert!(
                        bucket.source[i - 1] < src,
                        "岛 {k} 的 source 必须严格升序（稳定分桶），实测 {} 后是 {src}",
                        bucket.source[i - 1]
                    );
                }
                assert!(
                    row_bits_eq(row, &input[src as usize]),
                    "岛 {k} 桶内第 {i} 行与输入第 {src} 行必须逐位相同"
                );

                // P3：两个端点各自解析出的岛号，都必须等于所在桶的编号。
                for (end, handle) in [("body_a", row.body_a), ("body_b", row.body_b)] {
                    let body = w.bodies.get(handle).expect("端点句柄应有效");
                    let dense = dense_map[body.slot_index as usize];
                    assert_ne!(dense, u32::MAX, "{end} 的槽位应映射到稠密索引");
                    assert_eq!(
                        w.islands.island_of(dense),
                        Some(bucket.island),
                        "岛 {k} 桶内第 {i} 行的 {end} 岛号须等于桶号"
                    );
                }
            }
        }
        assert!(seen.iter().all(|f| *f), "存在未归桶的行（静默丢行）");
    }

    #[test]
    fn row_partition_assigns_every_row_to_exactly_one_island() {
        let mut w = three_island_scene();
        let stats = w.step(1.0 / 60.0).unwrap();

        // ── 硬前置：场景必须真的产出 >= 3 个互不相连的岛 ──
        assert!(
            stats.island_count >= 3,
            "本测试的前提是 >= 3 个互不相连的岛，实测 {} —— 场景退化会让分区断言变成空断言",
            stats.island_count
        );
        assert_eq!(stats.island_count, 3, "3 簇应各成一岛");
        assert_eq!(stats.contact_manifolds, 2, "簇 0 / 簇 1 各一处接触");
        assert_eq!(stats.joint_rows, 1, "簇 2 的距离关节产出 1 行");
        assert_eq!(stats.joints_skipped, 0, "非退化关节不该被跳过");
        assert_eq!(stats.constraint_rows, 7, "2 接触 × 3 行 + 1 关节行 = 7");

        let p = w.partition_rows_by_island().expect("分区应成功");
        assert_partition_is_faithful(&w, &p);

        // 本场景的行序恰好已按岛分组（`canonicalize_manifolds` 把接触流形按
        // body 索引排好、簇 2 的 body 索引又最大，关节行再追加在末尾），所以
        // 拼接**确实**与输入行序逐位同序。这是**场景的性质、不是分区保证** ——
        // 反例见 `partition_flags_whether_concatenation_reproduces_input_row_order`。
        assert!(
            p.order_preserved(),
            "本场景的行序已按岛分组，拼接应与输入行序逐位同序"
        );
        let flat: Vec<u32> = p
            .buckets()
            .iter()
            .flat_map(|b| b.source.iter().copied())
            .collect();
        assert_eq!(
            flat,
            (0..p.row_count() as u32).collect::<Vec<u32>>(),
            "拼接顺序 = 升序 0..n，即与输入行序同序"
        );
        for bucket in p.buckets() {
            for (i, &src) in bucket.source.iter().enumerate() {
                assert!(
                    row_bits_eq(&bucket.rows[i], &w.rows[src as usize]),
                    "拼接顺序下可直接按位置逐位对照输入行序"
                );
            }
        }

        // 逐岛的期望行数：接触组 3 行（法向 + 2 摩擦），关节组 1 行。
        assert_eq!(p.buckets()[0].rows.len(), 3, "岛 0 = 簇 0 的接触组");
        assert_eq!(p.buckets()[1].rows.len(), 3, "岛 1 = 簇 1 的接触组");
        assert_eq!(p.buckets()[2].rows.len(), 1, "岛 2 = 簇 2 的距离关节行");
        assert_eq!(p.row_count(), 7, "分区覆盖的行数");
        assert_eq!(
            p.bucket(p.buckets()[2].island).map(|b| b.rows.len()),
            Some(1),
            "按岛号取桶应与下标取桶一致"
        );
        assert!(
            p.bucket(IslandId::new(99)).is_none(),
            "越界岛号应返回 None 而不是 panic"
        );
    }

    #[test]
    fn partition_flags_whether_concatenation_reproduces_input_row_order() {
        // 这条测试回答「未来按岛求解能否复现串行行序」。答案不是恒 yes：
        // 拼接**恒为**输入行序按岛的稳定 group-by，但与输入行序本身逐位相同
        // 只在输入**已按岛分组**时成立。两条分支都必须被钉住。
        let mut w = World::new(WorldConfig {
            gravity: Vec3::ZERO,
            ..WorldConfig::default()
        });
        for _ in 0..4 {
            w.add_body(BodyDesc::sphere(Vec3::ZERO, 0.5, 1.0)).unwrap();
        }
        let handles: Vec<BodyHandle> = (0..4).map(|i| w.handle(i).unwrap()).collect();
        // 岛 0 = body 0,1；岛 1 = body 2,3。
        let islands = Islands::from_contacts(4, &[ContactPair::new(0, 1), ContactPair::new(2, 3)]);
        // 新建世界的 `slot_index` 恰等于稠密索引（尚未删过体）。
        let dense = vec![0_u32, 1, 2, 3];
        // 用 `bias` 作标签让每行互不相同 —— 否则"逐位相同"这条断言会被
        // 两行内容相同而误判为"通过"。
        let row = |a: usize, b: usize, tag: f32| ConstraintRow {
            body_a: handles[a],
            body_b: handles[b],
            bias: tag,
            ..ConstraintRow::default()
        };

        // (a) 输入已按岛分组 → 拼接逐位等于输入。
        let grouped = [row(0, 1, 0.0), row(1, 0, 1.0), row(2, 3, 2.0)];
        let p = RowPartition::build(&grouped, &islands, &w.bodies, &dense, 4).expect("应成功");
        assert!(p.order_preserved(), "输入已按岛分组时拼接应与输入同序");
        assert_eq!(p.row_count(), grouped.len());
        // `order_preserved` 为真即意味着展平的 source 是 `0..n` 升序，故逐位
        // 对照可以直接按**展平位置**做。
        let mut flat_pos = 0usize;
        for bucket in p.buckets() {
            for (i, src) in bucket.source.iter().enumerate() {
                assert_eq!(*src as usize, flat_pos, "分组输入下 source 即展平位置");
                assert!(
                    row_bits_eq(&bucket.rows[i], &grouped[*src as usize]),
                    "分组输入下拼接须逐位等于输入"
                );
                flat_pos += 1;
            }
        }
        assert_eq!(flat_pos, grouped.len(), "展平行数须等于输入行数");

        // (b) 输入岛间交替 → 拼接是稳定 group-by，但**不等于**输入序。
        let interleaved = [row(0, 1, 0.0), row(2, 3, 2.0), row(1, 0, 1.0)];
        let p = RowPartition::build(&interleaved, &islands, &w.bodies, &dense, 4).expect("应成功");
        assert!(
            !p.order_preserved(),
            "岛间交替时拼接不可能与输入同序，标志必须如实报 false"
        );
        assert_eq!(
            p.buckets()[0].source,
            [0, 2],
            "岛 0 桶 = 输入里属岛 0 的行，保持相对序"
        );
        assert_eq!(p.buckets()[1].source, [1], "岛 1 桶 = 输入里属岛 1 的行");
        assert_eq!(p.row_count(), interleaved.len(), "换序但一行不多一行不少");
        // 拼接是**置换**，不能按位置对照输入，必须按每行自带的 `source` 回到
        // 源行去比 —— 这正是"换序但每一行都逐位不变"的确切含义。
        for bucket in p.buckets() {
            for (i, &src) in bucket.source.iter().enumerate() {
                assert!(
                    row_bits_eq(&bucket.rows[i], &interleaved[src as usize]),
                    "岛 {} 桶内第 {i} 行必须与源行 {src} 逐位相同",
                    bucket.island
                );
            }
        }
    }

    #[test]
    fn row_partition_survives_a_middle_body_removal() {
        let mut w = World::new(WorldConfig {
            substeps: 1,
            gravity: Vec3::ZERO,
            ..WorldConfig::default()
        });
        // 簇 0 = body 0,1（接触）；body 2 是夹在中间的孤立体；簇 1 = body 3,4（接触）。
        w.add_body(BodyDesc::sphere(Vec3::ZERO, 0.5, 1.0)).unwrap();
        w.add_body(BodyDesc::sphere(Vec3::new(0.9, 0.0, 0.0), 0.5, 1.0))
            .unwrap();
        w.add_body(BodyDesc::sphere(Vec3::new(10.0, 0.0, 0.0), 0.5, 1.0))
            .unwrap();
        w.add_body(BodyDesc::sphere(Vec3::new(20.0, 0.0, 0.0), 0.5, 1.0))
            .unwrap();
        w.add_body(BodyDesc::sphere(Vec3::new(20.9, 0.0, 0.0), 0.5, 1.0))
            .unwrap();
        // 末尾再占一个槽位（slot 5）后删掉：删两个体后稠密体数 4，但 body 4 的
        // 槽位号仍是 4 → `slot_index >= body_count`，正是 `9fd19d8` 修的那个错位。
        let gone = w
            .add_body(BodyDesc::sphere(Vec3::new(40.0, 0.0, 0.0), 0.5, 1.0))
            .unwrap();
        w.remove_body(gone).expect("删末尾孤立体");
        w.remove_body(2).expect("删中间孤立体");
        assert_eq!(w.body_count(), 4);

        let stats = w.step(1.0 / 60.0).unwrap();
        assert_eq!(stats.island_count, 2, "两簇各成一岛");
        assert_eq!(stats.largest_island, 2, "最大岛含 2 个体");
        assert_eq!(stats.contact_manifolds, 2, "两处接触都要活下来");

        // 索引域前提（把"这个测试到底在测什么"钉死）：末体的槽位号已越界，
        // 当稠密索引用必然查不到岛。
        let last = w.handle(3).expect("末体句柄");
        let last_slot = w.bodies.get(last).expect("末体").slot_index;
        assert_eq!(last_slot, 4, "末体的槽位号仍是 4");
        assert!(
            last_slot >= w.body_count(),
            "槽位号 {} 必须已 >= 稠密体数 {}，否则本测试没在测索引域错位",
            last_slot,
            w.body_count()
        );
        assert_eq!(
            w.islands.island_of(last_slot),
            None,
            "把槽位号当稠密索引用会查不到岛（这正是要避开的错）"
        );
        assert_eq!(
            w.islands.island_of(3),
            Some(IslandId::new(1)),
            "末体的真稠密索引 3 落在岛 1"
        );

        let p = w
            .partition_rows_by_island()
            .expect("删中间体后分区仍应成功");
        assert_partition_is_faithful(&w, &p);
        assert_eq!(p.row_count(), 6, "2 接触 × 3 行 = 6");
        assert_eq!(p.buckets()[0].rows.len(), 3, "岛 0 3 行");
        assert_eq!(
            p.buckets()[1].rows.len(),
            3,
            "岛 1 3 行（含越界槽位号那一体）"
        );

        // 顺序性质在删中间体之后**依然成立**：拼接顺序 = 升序 `0..n`，即与
        // 删体后的输入行序逐位同序。删体只把稠密索引整体左移（簇 1 的两体
        // 从 3,4 变成 2,3），并没有把两个簇的行交错起来。
        assert!(p.order_preserved(), "删中间体后拼接仍应与输入行序同序");
        let flat: Vec<u32> = p
            .buckets()
            .iter()
            .flat_map(|b| b.source.iter().copied())
            .collect();
        assert_eq!(
            flat,
            (0..p.row_count() as u32).collect::<Vec<u32>>(),
            "拼接顺序须是升序 0..n"
        );
    }

    #[test]
    fn row_partition_rejects_a_stale_island_map_after_body_removal() {
        let mut w = three_island_scene();
        w.step(1.0 / 60.0).unwrap();
        assert!(
            w.partition_rows_by_island().is_ok(),
            "步进后索引域自洽，分区应成功"
        );

        // 删体但**不步进**：稠密索引整体左移，`islands` 仍是上一帧的（body_count 6）。
        w.remove_body(0).expect("删簇 0 的一个体");
        assert_eq!(w.body_count(), 5, "稠密体数已减 1");
        assert_eq!(
            w.partition_rows_by_island(),
            Err(RowPartitionError::StaleIslands {
                islands: 6,
                bodies: 5,
            }),
            "岛映射与 body 集不同步时必须报错，不能拿上一帧的映射硬算"
        );

        // 步进一次后恢复自洽。
        w.step(1.0 / 60.0).unwrap();
        let p = w.partition_rows_by_island().expect("步进后应恢复");
        assert_partition_is_faithful(&w, &p);
    }

    // ───────────── 按岛 fan-out 的求解路径 ─────────────

    /// 手工跑一个子步的管线（到 `solve_partitioned` 为止）。
    ///
    /// 存在的理由：公开 API **造不出**"分区失败"的状态 —— `build_islands`
    /// 每个子步都用 `self.body_count()` 重建岛映射，所以公开路径上分区不可达
    /// 失败（逐变体论证见 `World::solve_partitioned` 的文档）。要验证"万一失败
    /// 会怎样"，只能在子步内部把岛映射改坏，因此这里把管线拆成可控的几步。
    ///
    /// `break_islands` 的时机很讲究：必须落在 `build_islands` **之后**、
    /// `solve_partitioned` **之前**。放早了会被 `build_islands` 自己的重建覆盖
    /// （它每子步都重写 `islands`），放晚了则本子步早已求解完毕。
    fn run_one_substep(w: &mut World, stats: &mut StepStats, break_islands: bool) {
        let h = 1.0 / 240.0;
        w.solver.set_dt(h);
        w.sync_shapes();
        w.broad_phase(stats);
        w.narrow_phase();
        canonicalize_manifolds(&mut w.manifolds);
        w.build_islands(stats);
        if break_islands {
            // 把 `islands` 的 body 域改成与稠密体数不符 → 本子步的
            // `rebuild_into` 必然返回 `StaleIslands`。
            let bogus = w.body_count() + 1;
            w.islands = Islands::from_contacts(bogus, &[]);
        }
        w.apply_gravity();
        w.build_rows(h, stats);
        w.solve_partitioned(stats).expect("求解阶段不应返回 Err");
    }

    /// 跑 `substeps × frames` 个子步，每个子步可选地把岛映射改坏。
    fn run_manual(w: &mut World, substeps: u32, frames: usize, break_islands: bool) -> StepStats {
        let mut stats = StepStats::default();
        for _ in 0..frames {
            for _ in 0..substeps {
                run_one_substep(w, &mut stats, break_islands);
            }
        }
        stats
    }

    /// 把一个世界的全部位姿 + 速度按稠密序摊平成可比较的 `f32` 位模式。
    fn snapshot_bits(w: &World) -> Vec<u32> {
        let mut bits = Vec::new();
        for i in 0..w.body_count() {
            let (lin, ang) = w.velocity(i).expect("body 应存在");
            let (pos, rot) = w.transform(i).expect("body 应存在");
            for v in [lin, ang, pos] {
                bits.push(v.x.to_bits());
                bits.push(v.y.to_bits());
                bits.push(v.z.to_bits());
            }
            for c in [rot.x, rot.y, rot.z, rot.w] {
                bits.push(c.to_bits());
            }
        }
        bits
    }

    /// 分区失败时：退回整份扁平行序求解，**并且记账**（不静默）。
    ///
    /// 三件事一起验：
    ///
    /// 1. **响**：[`StepStats::partition_fallbacks`] 精确等于被改坏的子步数；
    /// 2. **不炸**：`step` / `solve_partitioned` 不 panic、不返回 `Err`
    ///    （`World::step` 是 C ABI 可达入口，跨 FFI 边界 panic 会 abort）；
    /// 3. **结果仍位级正确**：退回路径跑的是本批次之前的行为（整份行序一次
    ///    求解），因此与"分区成功"那条对照组逐位相同。
    #[test]
    fn stale_island_map_falls_back_to_the_flat_row_set_and_is_counted() {
        const SUBSTEPS: u32 = 4;
        const FRAMES: usize = 30;

        let mut healthy = three_island_scene();
        let healthy_stats = run_manual(&mut healthy, SUBSTEPS, FRAMES, false);
        assert_eq!(
            healthy_stats.partition_fallbacks, 0,
            "对照组（岛映射自洽）一次都不该退回"
        );
        assert!(
            healthy_stats.constraint_rows > 0,
            "前置：场景必须真的产出约束行，否则本测试是空断言"
        );
        assert!(
            healthy_stats.island_count >= 3,
            "前置：场景必须 >= 3 个岛，实测 {}",
            healthy_stats.island_count
        );

        let mut broken = three_island_scene();
        let broken_stats = run_manual(&mut broken, SUBSTEPS, FRAMES, true);
        assert_eq!(
            broken_stats.partition_fallbacks,
            SUBSTEPS * FRAMES as u32,
            "每个子步的分区都被改坏 → 必须每个子步都记账一次"
        );
        // 除退回计数外，其余计数器与对照组逐项相同：退回的是**求解方式**，
        // 不是"跳过了这个子步"。
        assert_eq!(
            (
                broken_stats.substeps,
                broken_stats.broad_phase_pairs,
                broken_stats.contact_manifolds,
                broken_stats.constraint_rows,
                broken_stats.island_count,
                broken_stats.largest_island,
                broken_stats.guard_rollbacks,
                broken_stats.speed_clamps,
                broken_stats.warm_start_hits,
                broken_stats.joint_rows,
                broken_stats.joints_skipped,
            ),
            (
                healthy_stats.substeps,
                healthy_stats.broad_phase_pairs,
                healthy_stats.contact_manifolds,
                healthy_stats.constraint_rows,
                healthy_stats.island_count,
                healthy_stats.largest_island,
                healthy_stats.guard_rollbacks,
                healthy_stats.speed_clamps,
                healthy_stats.warm_start_hits,
                healthy_stats.joint_rows,
                healthy_stats.joints_skipped,
            ),
            "退回整份行序只应影响求解方式，不应影响任何其它计数器"
        );
        assert_eq!(
            snapshot_bits(&broken),
            snapshot_bits(&healthy),
            "退回路径必须与按岛 fan-out 逐位相同（本场景行序已按岛分组）"
        );
    }

    /// 正常路径**永远**走按岛 fan-out（退回计数器恒为 0）。
    ///
    /// 这是"退回是例外而不是常态"的正面证据：同样的场景、同样的子步数，
    /// 只要索引域自洽就一次都不退回。
    #[test]
    fn self_consistent_pipeline_never_falls_back() {
        let mut w = three_island_scene();
        let stats = run_manual(&mut w, 4, 60, false);
        assert_eq!(
            stats.partition_fallbacks, 0,
            "索引域自洽时按岛 fan-out 不得退回（管线内分区不可达失败）"
        );
        assert!(
            stats.island_count >= 3,
            "前置：场景必须 >= 3 个岛，实测 {}",
            stats.island_count
        );
    }

    // ───────────── `slot_to_dense` 的跨子步缓存 ─────────────

    /// 缓存守护用的场景：两个岛、每岛两球接触、`substeps = 4`。
    ///
    /// 与 [`three_island_scene`] 分开：那个是 `substeps = 1` 且为分区校验而造，
    /// 而这里要验的是"一帧内多次走热路径"，故必须 `substeps > 1`。
    /// 重力取零：位姿不动、接触逐帧保持，前置（"场景真的产出约束行"）稳定。
    fn slot_cache_scene() -> World {
        let mut w = World::new(WorldConfig {
            substeps: 4,
            gravity: Vec3::ZERO,
            ..WorldConfig::default()
        });
        w.add_body(BodyDesc::sphere(Vec3::ZERO, 0.5, 1.0)).unwrap();
        w.add_body(BodyDesc::sphere(Vec3::new(0.9, 0.0, 0.0), 0.5, 1.0))
            .unwrap();
        w.add_body(BodyDesc::sphere(Vec3::new(20.0, 0.0, 0.0), 0.5, 1.0))
            .unwrap();
        w.add_body(BodyDesc::sphere(Vec3::new(20.9, 0.0, 0.0), 0.5, 1.0))
            .unwrap();
        w
    }

    /// 取「稠密索引 → 槽位」的对应。
    fn slots_by_dense(w: &World) -> Vec<usize> {
        (0..w.body_count())
            .map(|d| {
                let h = w.order[d as usize];
                w.bodies.get(h).expect("句柄应有效").slot_index as usize
            })
            .collect()
    }

    /// 连续多帧、且一帧多子步：缓存与现算逐位相同，行仍解析到正确的岛。
    ///
    /// [`StepStats::partition_fallbacks`] 恒为 0 只说明**没报错**、不说明
    /// **分对了** —— 映射若错了，分区会把行安到错的岛里且一声不响。故这里
    /// 除了逐槽位比映射，还把每个行端点经映射回稠密索引后落到岛域内也钉住。
    #[test]
    fn cache_survives_repeated_steps() {
        let mut w = slot_cache_scene();
        w.step(1.0 / 60.0).unwrap();
        assert!(
            !w.rows.is_empty(),
            "前置：场景必须真的产出约束行，否则本测试是空断言"
        );
        let map_ptr = w.slot_dense.map.as_ptr();

        for frame in 0..5 {
            let stats = w.step(1.0 / 60.0).unwrap();
            assert_eq!(
                stats.partition_fallbacks, 0,
                "第 {frame} 帧：索引域自洽时不得退回整份行序"
            );
            let fresh = w.slot_to_dense();
            let cached = w.slot_dense.get_or_fill(&w.bodies, &w.order);
            assert_eq!(
                cached,
                fresh.as_slice(),
                "第 {frame} 帧：缓存里的映射须与现算逐位相同"
            );
            for row in &w.rows {
                for end in [row.body_a, row.body_b] {
                    let slot = w.bodies.get(end).expect("端点句柄应有效").slot_index as usize;
                    let dense = cached[slot];
                    assert_ne!(
                        dense,
                        u32::MAX,
                        "第 {frame} 帧：端点槽位 {slot} 应映到稠密索引"
                    );
                    assert!(
                        w.islands.island_of(dense).is_some(),
                        "第 {frame} 帧：稠密索引 {dense} 应落在岛映射域内"
                    );
                }
            }
        }
        assert_eq!(
            w.slot_dense.map.as_ptr(),
            map_ptr,
            "`order` 未变，缓存不该另取缓冲（基址不变 = 用的还是同一块内存）"
        );
    }

    /// **加体后不步进**：缓存必须已经失效，映射反映新布局。
    ///
    /// 这是缓存最危险的形状 —— `step` 之后的缓存是热的。若失效判定漏掉"增体"
    /// 这一半，新增槽位在旧映射里根本没有条目（`u32::MAX`），分区便拿它去
    /// 解析行：要么报错，要么解析到**错误的岛**。
    #[test]
    fn add_body_invalidates_cache() {
        let mut w = slot_cache_scene();
        w.step(1.0 / 60.0).unwrap(); // 缓存已热
        let old_count = w.body_count();
        let old_slots = slots_by_dense(&w);

        // 不步进，直接加体。
        let added = w
            .add_body(BodyDesc::sphere(Vec3::new(40.0, 0.0, 0.0), 0.2, 1.0))
            .unwrap();
        assert_eq!(added, old_count, "新增体的稠密索引应接在末尾");

        let fresh = w.slot_to_dense();
        let new_slot = slots_by_dense(&w)[added as usize];
        let cached = w.slot_dense.get_or_fill(&w.bodies, &w.order);
        assert_eq!(
            cached,
            fresh.as_slice(),
            "加体后缓存必须已失效并按新布局重算"
        );
        assert_eq!(
            cached.len(),
            w.bodies.slot_high_water(),
            "映射长度须按槽位高水位开"
        );

        // 旧体的稠密索引一个都不许动（追加发生在末尾）。
        for (d, &slot) in old_slots.iter().enumerate() {
            assert_eq!(cached[slot], d as u32, "旧体 {d} 的稠密索引不应被加体改动");
        }
        // 新体拿到**自己**的稠密索引（过期缓存会让这里拿到 `u32::MAX`）。
        assert_eq!(cached[new_slot], added, "新增体应拿到自己的稠密索引");

        // 公开只读分区 API 仍须自报岛映射已过期，而不是拿旧岛号硬算。
        assert!(
            matches!(
                w.partition_rows_by_island(),
                Err(RowPartitionError::StaleIslands { .. })
            ),
            "加体后不步进，岛映射仍是上一帧的 → 公开 API 必须报 StaleIslands"
        );
    }

    /// 守卫的**长度**那一半：即便 `order` 快照是对的，只要映射长度与高水位
    /// 不符就必须重填。
    ///
    /// 为什么必须单独钉：增体时 `order` 与高水位**总是**同变（`add_body` 先
    /// 插 slab、再 `order.push`），故对所有**可达**路径而言 `order` 判据已经
    /// 足够 —— 反证见"改坏守卫"的实测记录。长度判据兜的是那条唯一例外：
    /// `add_body` 里 `bodies.get_mut` 的 `?` 在 `order.push` **之前**返回
    /// `Err`（刚插进去的句柄取不到，实测不可达），此时 `order` 没变而高水位
    /// 已经涨了，只有长度判据能抓到。手工把缓存改坏来构造该状态。
    #[test]
    fn cache_refills_when_length_disagrees_with_high_water() {
        let mut w = slot_cache_scene();
        w.step(1.0 / 60.0).unwrap();
        let fresh = w.slot_to_dense();
        assert!(fresh.len() > 1, "前置：场景必须不止一个槽位");

        // 制造"`order` 快照正确、映射却短了一截"的缓存。
        w.slot_dense.map.truncate(fresh.len() - 1);
        let cached = w.slot_dense.get_or_fill(&w.bodies, &w.order);
        assert_eq!(
            cached.len(),
            w.bodies.slot_high_water(),
            "长度与高水位不符时必须重填（哪怕 `order` 看着是对的）"
        );
        assert_eq!(cached, fresh.as_slice(), "重填后的映射须与现算逐位相同");
    }

    /// **删体后不步进**：缓存必须已经失效，且稠密索引整体左移。
    ///
    /// 删的是**非末尾项**（稠密索引 1）：`remove_body` 是保序压缩而非
    /// `swap_remove`（见 [`World`] 的索引契约），故其后每个体的稠密索引都减 1。
    /// 过期缓存恰好会让它们**保持不变** —— 行于是静默解析到错误的岛。
    #[test]
    fn remove_body_invalidates_cache() {
        const MID: u32 = 1;
        let mut w = slot_cache_scene();
        w.step(1.0 / 60.0).unwrap(); // 缓存已热
        let old_count = w.body_count();
        assert!(
            old_count > MID + 1,
            "前置：删非末尾项需要至少 3 个体，实测 {old_count}"
        );
        let old_slots = slots_by_dense(&w);
        let old_handles: Vec<BodyHandle> = (0..old_count).map(|d| w.order[d as usize]).collect();
        assert_eq!(
            w.slot_to_dense()[old_slots[MID as usize]],
            MID,
            "前置：删前该槽位应映到稠密索引 {MID}"
        );

        w.remove_body(MID).unwrap(); // 不步进，直接删体
        assert_eq!(w.body_count(), old_count - 1);

        let fresh = w.slot_to_dense();
        // （新布局先取出来：`get_or_fill` 会 `&mut` 借走 `slot_dense`，之后就不能
        // 再整份借 `w` 了。）
        let new_layout: Vec<(u32, usize, BodyHandle)> = (0..w.body_count())
            .map(|d| (d, slots_by_dense(&w)[d as usize], w.order[d as usize]))
            .collect();
        let cached = w.slot_dense.get_or_fill(&w.bodies, &w.order);
        assert_eq!(
            cached,
            fresh.as_slice(),
            "删体后缓存必须已失效并按新布局重算"
        );
        assert_eq!(
            cached.len(),
            w.bodies.slot_high_water(),
            "删体不降高水位，故映射长度不变（这也是守卫里必须比长度的一项）"
        );

        // 被删体的槽位必须落到 `u32::MAX`，不得残留旧稠密索引。
        assert_eq!(
            cached[old_slots[MID as usize]],
            u32::MAX,
            "被删体的槽位不应再映到任何稠密索引"
        );
        // 保序压缩的直接证据：MID 之前的体原地不动，MID 之后的体**左移一位**。
        // （`remove_body` 不用 swap_remove —— 见 `World` 的索引契约。）
        for (new_d, slot, handle) in new_layout {
            let old_d = if new_d < MID { new_d } else { new_d + 1 };
            assert_eq!(
                handle, old_handles[old_d as usize],
                "保序压缩：新稠密索引 {new_d} 应装着旧稠密索引 {old_d} 的体"
            );
            assert_eq!(
                cached[slot], new_d,
                "旧稠密索引 {old_d} 的体，其槽位现在必须映到左移后的 {new_d}"
            );
        }
        assert!(
            matches!(
                w.partition_rows_by_island(),
                Err(RowPartitionError::StaleIslands { .. })
            ),
            "删体后不步进，岛映射仍是上一帧的 → 公开 API 必须报 StaleIslands"
        );
    }
}
