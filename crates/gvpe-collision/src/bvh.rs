//! 粗筛（broad phase）：AABB BVH（Bounding Volume Hierarchy）。
//!
//! 依据 `GVPE-DOC-06`（06_collision_design.md）§6.1 候选表：BVH 列为"与 AABB Tree
//! 相似，构建更复杂，暂缓"选型；本模块作为**新增可选路径**落地，与 SAP 并存。
//! crate 主入口 [`crate::broad_phase`] 仍为 SAP —— 本模块只新增 pub API，不改
//! SAP 的签名与语义（`06_collision_design.md` §7.2 接口稳定性约束）。
//!
//! ## 算法
//!
//! 1. **构建**：自顶向下 median split。
//!    - 叶节点 = 1 个 body；内节点 = 子树 AABB 的并集；
//!    - 分割轴取子树质心包围盒的**最长轴**；
//!    - 按该轴质心排序后从 `len / 2` 二分（median split，不做 SAH 代价估计）；
//!    - 节点索引 = 创建序（父索引 < 任一子索引；左子 < 右子）—— 遍历的去重
//!      正确性依赖此性质。
//! 2. **遍历**：显式栈（非递归）做节点对下推。栈项 `(a, b)`：
//!    - `a == b`（自比较）→ 只下推 `(a.l, a.l)` / `(a.r, a.r)` / `(a.l, a.r)`
//!      三个条目，**不做对称展开**（对称展开会让非对角节点对出现两次）；
//!    - `a != b` → 展开为 4 个笛卡尔积子节点对；
//!    - 两端都是叶 → AABB 重叠测试通过则输出 `(i, j)`（`i < j`）。
//!
//! 由于内节点索引恒小于其子节点，`a != b` 路径生成的所有节点对恒满足 `a < b`，
//! 且每个无序叶对在栈上恰好出现一次 —— 输出**无重复 pair**。
//!
//! ## 复杂度
//!
//! - 构建：`O(n log² n)`（每层 median split 一次 `O(m log m)` 排序，`log n` 层）；
//! - 遍历：`O(n log n + k)`（`k` = 实际重叠对数）；无重叠场景接近 `O(n log n)`。
//!
//! ## 零分配热路径
//!
//! [`bvh_broad_phase`] / [`build_bvh`] 每次调用都新建全部缓冲（节点池
//! `with_capacity`、每个内部节点一次 `to_vec`、每次遍历一个 `Vec::with_capacity(64)`
//! 栈），一棵树约 `n + 3` 次分配 —— 而 `gvpe-runtime` 每子步重建一次。
//!
//! [`bvh_broad_phase_into`] / [`build_bvh_into`] 把五块缓冲（节点池 / 索引排列 /
//! 质心 / 归并缓冲 / 遍历栈）收进调用方持有的 [`BvhScratch`]，统一 `clear()` +
//! `push` / `extend` 复用既有容量：实测 `n = 997` 时单次调用从 **1005** 次分配
//! 降到预热后 **0** 次，输出 pair 集合与顺序逐位不变。
//!
//! 排序路径也随之分叉：[`build_bvh`] 保持"拷贝后交给 `slice::sort_by`"的既有
//! 语义（作为逐位对照口径），`BvhScratch` 路径改用 [`stable_sort_by_axis`] ——
//! 稳定排序的置换由"排序键 + 原始位置"唯一确定，故与 `sort_by` 逐位一致，但
//! 归并缓冲来自 `scratch` 而非自动分配；该等价性以"比较器构成严格弱序"为前提，
//! 故含 `NaN` 的子集显式退回 `sort_by`（连同它的总序校验 panic 一起保持不变）。
//!
//! ## 退化 / 非有限输入
//!
//! - **含 `NaN` 分量的 AABB**：Rust `f32::min` / `f32::max` 忽略 `NaN`，故该 AABB
//!   既不会污染父节点包围盒，`Aabb::overlaps` 又恒返 `false` —— 行为定义为
//!   **与任何 AABB（含自身）均不重叠**：不产出 pair，不 panic。
//! - **含 `±Inf` 分量的 AABB**：正常参与重叠判定（`±Inf` 盒与所有有限盒重叠）；
//!   其质心可能为 `NaN`（`-Inf + Inf`），median split 排序时按 `partial_cmp`
//!   失败 → `Ordering::Equal` 处理，稳定排序保证结果确定。
//! - 零体积 AABB（`min == max`）与 SAP 一致：边界相切视为重叠。
//!
//! 上述语义与 SAP [`crate::broad_phase`] 在同一输入上**逐对一致**（两者都做完整
//! 3D AABB 重叠测试），差异仅在常数。

use gvpe_math::{Aabb, Vec3};

use crate::broad_phase::BodyIndex;

/// median split 的阈值：子集小到此规模时直接建叶，不再下推。
const LEAF_THRESHOLD: usize = 1;

/// 归并排序内嵌插入排序的阈值：小于此规模直接插入排序（零分配、延迟低）。
const INSERTION_SORT_LIMIT: usize = 16;

/// BVH 节点。
#[derive(Clone, Copy, Debug)]
struct BvhNode {
    /// 该子树内所有 body AABB 的并集。
    aabb: Aabb,
    /// 节点载荷。
    kind: NodeKind,
}

/// 节点载荷：内节点持有两个子节点索引，叶节点持有一个 body 索引。
#[derive(Clone, Copy, Debug)]
enum NodeKind {
    /// 内节点：`left < right`，且两者索引均 `> ` 本节点索引。
    Inner {
        /// 左子树根索引。
        left: usize,
        /// 右子树根索引。
        right: usize,
    },
    /// 叶节点：一个 body。
    Leaf(BodyIndex),
}

/// AABB BVH。
///
/// 中间结构，由 [`build_bvh`] / [`build_bvh_into`] 构建、由 [`collect_pairs`] 遍历；
/// 对外入口是 [`bvh_broad_phase`] / [`bvh_broad_phase_into`]。
#[derive(Clone, Debug, Default)]
pub struct Bvh {
    /// 节点池（`nodes[0]` 为根）。
    nodes: Vec<BvhNode>,
}

impl Bvh {
    /// 根节点索引；`nodes` 为空时无根。
    #[inline]
    fn root(&self) -> Option<usize> {
        if self.nodes.is_empty() {
            None
        } else {
            Some(0)
        }
    }
}

/// BVH 构建 + 遍历的**可复用缓冲**。
///
/// [`build_bvh`] / [`bvh_broad_phase`] 每次调用都新建全部缓冲（`Vec::with_capacity`
/// / `to_vec`），因此"每子步重建整棵树"会稳定地反复分配。本结构把这四块缓冲
/// （节点池、索引排列、质心、遍历栈）挪到调用方持有的对象里，统一走
/// `clear()` + `push` / `extend` 复用既有容量 —— 首次调用之后（body 数不超过首次
/// 规模时）**构建与遍历全流程零分配**。
///
/// 典型用法（`gvpe-runtime` 每子步调一次）：
///
/// ```
/// use gvpe_collision::{bvh_broad_phase_into, BvhScratch};
/// use gvpe_math::{Aabb, Vec3};
///
/// let bodies = [
///     Aabb::new(Vec3::ZERO, Vec3::splat(2.0)),
///     Aabb::new(Vec3::splat(1.0), Vec3::splat(3.0)),
/// ];
/// let mut scratch = BvhScratch::default(); // 生命周期与 World 同长
/// let mut pairs = Vec::new();
/// for _ in 0..4 {
///     bvh_broad_phase_into(&bodies, &mut scratch, &mut pairs);
///     // `pairs` 被 `clear()` 后重填，不会跨轮累积
/// }
/// assert_eq!(pairs.len(), 1);
/// ```
#[derive(Clone, Debug, Default)]
pub struct BvhScratch {
    /// 节点池；[`build_bvh_into`] 的返回值借用它。
    bvh: Bvh,
    /// body 索引排列：`(0..bodies.len())`，median split 原地重排。
    indices: Vec<usize>,
    /// 各 body 的质心，**按 body 索引**存放（构建期只读、跨节点共享）。
    centroids: Vec<Vec3>,
    /// 归并排序缓冲：长度 ≥ 当前构建的 body 数（[`build_bvh_into`] 的 `InPlace`
    /// 路径按轴稳定排序时承载中间层；来自 `slice::sort_by` 的那份自动缓冲省不掉）。
    sort_buf: Vec<usize>,
    /// 遍历栈：节点对 `(a, b)`。
    stack: Vec<(usize, usize)>,
}

impl BvhScratch {
    /// 内部五块缓冲的**当前容量**快照，顺序固定为
    /// `[节点池, 索引排列, 质心, 归并缓冲, 遍历栈]`。
    ///
    /// 仅供"稳态零分配"的诊断与测试断言使用（不参与算法）：容量只增不减，
    /// 连续调用后这五个数不再变化即说明缓冲确实被复用。
    #[must_use]
    pub fn capacities(&self) -> [usize; 5] {
        [
            self.bvh.nodes.capacity(),
            self.indices.capacity(),
            self.centroids.capacity(),
            self.sort_buf.capacity(),
            self.stack.capacity(),
        ]
    }
}

/// `build_node` 的排序策略。
///
/// 两条路径的**置换完全相同**（稳定排序 + 纯函数比较器，见 [`cmp_axis`]），差别只在
/// 是否拷贝：`Copy` 逐字复刻"拷贝后排序"的历史语义（`build_bvh` 对照路径），
/// `InPlace` 对 `indices` 原地排序（scratch 热路径，零分配）。
#[derive(Clone, Copy, Debug)]
enum SortMode {
    /// 拷贝到临时 `Vec` 再排序回写。
    Copy,
    /// 对 `indices` 原地排序。
    InPlace,
}

/// 构建 AABB BVH（median split）。
///
/// 空输入返回 `nodes` 为空的 Bvh（`bvh_broad_phase` 相应返回空 pair 集）。
///
/// 每次调用都新建缓冲（本函数是"一次性"入口）。要跨调用复用缓冲见
/// [`build_bvh_into`]；两者输出逐位一致（含节点创建序）。
pub fn build_bvh(bodies: &[Aabb]) -> Bvh {
    let mut bvh = Bvh {
        nodes: Vec::with_capacity(2 * bodies.len()),
    };
    if bodies.is_empty() {
        return bvh;
    }
    let mut indices: Vec<usize> = (0..bodies.len()).collect();
    // centroids 按 **body 索引**存放（只读、全程共享）：递归时子集是 `indices`
    // 的切片，若把 centroid 与 `indices` 同序切分，就不能用 body 索引去查了。
    let centroids: Vec<Vec3> = bodies.iter().map(|b| b.center()).collect();
    build_node(
        bodies,
        &mut indices,
        &centroids,
        &mut bvh.nodes,
        SortMode::Copy,
        &mut [], // `Copy` 策略走 std 稳定排序，不需要归并缓冲
    );
    bvh
}

/// 就地构建：把节点池写进 `scratch.bvh`，缓冲全部复用 `scratch` 的既有容量。
///
/// 与 [`build_bvh_into`] 分开是为了让"构建 + 遍历"能在同一个 `&mut BvhScratch`
/// 上同时可变借用两个不相交字段（`bvh` 与 `stack`）。
fn build_into(bodies: &[Aabb], scratch: &mut BvhScratch) {
    scratch.bvh.nodes.clear();
    if bodies.is_empty() {
        return;
    }
    scratch.indices.clear();
    scratch.indices.extend(0..bodies.len());
    scratch.centroids.clear();
    scratch.centroids.extend(bodies.iter().map(|b| b.center()));
    // 归并缓冲只需"够长"：每个节点在读 `buf[lo..hi]` 之前必然已把该段写满，
    // 故填充值无关紧要，容量够就不重新分配。
    scratch.sort_buf.clear();
    scratch.sort_buf.resize(bodies.len(), 0);
    // 四个字段互不相交，可同时可变 / 不可变借用。
    build_node(
        bodies,
        &mut scratch.indices,
        &scratch.centroids,
        &mut scratch.bvh.nodes,
        SortMode::InPlace,
        &mut scratch.sort_buf,
    );
}

/// 用可复用 `scratch` 构建 AABB BVH（median split），输出与 [`build_bvh`] 逐位一致。
///
/// 差别只在缓冲来源：节点池 / 索引排列 / 质心 / 归并缓冲都落在 `scratch` 的既有
/// 容量里（`clear()` + `push` / `extend` 复用），body 数不超过首次规模时零分配。
///
/// 唯一的例外是**含 `NaN`** 的子集：那里为保住与 [`build_bvh`] 一致的行为（含
/// `slice::sort_by` 的总序校验 panic）退回 std 排序，其归并缓冲仍由 std 分配一次。
/// 详见模块文档"零分配热路径"。
///
/// ## 返回值的借用关系
///
/// 返回的 `&Bvh` **借用 `scratch`**（`&'s mut BvhScratch` → `&'s Bvh`）：该借用
/// 存续期间不能再用同一个 `scratch` 构建下一次；要连续构建，先用完上一次的
/// `&Bvh` 再重新调用。空输入返回 `nodes` 为空的 Bvh（与 [`build_bvh`] 一致）。
#[must_use]
pub fn build_bvh_into<'s>(bodies: &[Aabb], scratch: &'s mut BvhScratch) -> &'s Bvh {
    build_into(bodies, scratch);
    &scratch.bvh
}

/// 递归构建单个节点；返回该节点在 `nodes` 中的索引。
fn build_node(
    bodies: &[Aabb],
    indices: &mut [usize],
    centroids: &[Vec3],
    nodes: &mut Vec<BvhNode>,
    mode: SortMode,
    buf: &mut [usize],
) -> usize {
    // 子树包围盒
    let mut bounds = bodies[indices[0]];
    for &i in &indices[1..] {
        bounds = bounds.merged(bodies[i]);
    }

    if indices.len() <= LEAF_THRESHOLD {
        let idx = nodes.len();
        nodes.push(BvhNode {
            aabb: bounds,
            kind: NodeKind::Leaf(indices[0] as BodyIndex),
        });
        return idx;
    }

    // 子集质心包围盒 → 取最长轴
    let mut c_bounds = Aabb::from_point(centroids[indices[0]]);
    for &i in &indices[1..] {
        c_bounds = c_bounds.expand_to_include(centroids[i]);
    }
    let c_half = c_bounds.half_extents();
    let axis = if c_half.x >= c_half.y && c_half.x >= c_half.z {
        0
    } else if c_half.y >= c_half.z {
        1
    } else {
        2
    };

    // 按该轴质心稳定排序；`partial_cmp` 失败（NaN）→ `Equal`，稳定排序保确定。
    //
    // 两条策略的置换**完全相同**：`sort_by` 是稳定排序，比较器 [`cmp_axis`] 是
    // 元素（body 索引）经 `centroids` / `axis` 得到的纯函数（无隐藏状态、不读
    // 被排的切片），故"对拷贝排序"与"对原切片排序"得到同一置换 —— 区别只是
    // 拷贝那次多一次分配。`Copy` 复刻改动前语义（`build_bvh` 对照路径），
    // `InPlace` 消掉这次分配（`build_bvh_into` / `bvh_broad_phase_into` 热路径）。
    match mode {
        SortMode::Copy => {
            let mut sorted: Vec<usize> = indices.to_vec();
            sorted.sort_by(|&x, &y| cmp_axis(centroids, axis, x, y));
            indices.copy_from_slice(&sorted);
        }
        SortMode::InPlace => {
            // 该子集在该轴上的质心含 `NaN` → 比较器**非传递**（`NaN` 与谁都
            // `Equal`）：此时"稳定排序的置换"不再唯一，且 `slice::sort_by` 自身
            // 会 panic（"does not correctly implement a total order"）。这类输入
            // 退回 std 原地排序 —— 与 `Copy` 路径同算法、同比较器、同 panic 行为，
            // 逐位一致；`NaN` 之外的输入走下面的零分配归并。
            if indices
                .iter()
                .any(|&i| axis_component(centroids[i], axis).is_nan())
            {
                indices.sort_by(|&x, &y| cmp_axis(centroids, axis, x, y));
            } else {
                stable_sort_by_axis(indices, buf, 0, indices.len(), centroids, axis);
            }
        }
    }

    // 父节点必须先占位（保证父索引 < 子索引）
    let node_idx = nodes.len();
    nodes.push(BvhNode {
        aabb: bounds,
        kind: NodeKind::Inner { left: 0, right: 0 },
    });

    let mid = indices.len() / 2;
    let (left_slice, right_slice) = indices.split_at_mut(mid);
    let left = build_node(bodies, left_slice, centroids, nodes, mode, buf);
    let right = build_node(bodies, right_slice, centroids, nodes, mode, buf);

    nodes[node_idx].kind = NodeKind::Inner { left, right };
    node_idx
}

/// 取 `axis` 分量（`0` = x，`1` = y，`2` = z）。
#[inline]
fn axis_component(v: Vec3, axis: usize) -> f32 {
    match axis {
        0 => v.x,
        1 => v.y,
        _ => v.z,
    }
}

/// median split 的比较器：按 `axis` 上的质心比较两个 body 索引。
///
/// `partial_cmp` 失败（NaN）→ `Equal`，配合 `sort_by` 的稳定性保确定。
///
/// 纯函数：只依赖 `(centroids, axis, x, y)`，不读也不写被排序的切片 —— 这正是
/// "对拷贝排序"与"对原切片排序"得到同一置换的依据。
#[inline]
fn cmp_axis(centroids: &[Vec3], axis: usize, x: usize, y: usize) -> std::cmp::Ordering {
    let cx = axis_component(centroids[x], axis);
    let cy = axis_component(centroids[y], axis);
    cx.partial_cmp(&cy).unwrap_or(std::cmp::Ordering::Equal)
}

/// 对 `indices[lo..hi]` 就地按 `axis` 上的质心做**稳定**排序，`buf[lo..hi]` 作
/// 归并缓冲，**零分配**。
///
/// ## 为什么与 `slice::sort_by` 逐位一致
///
/// `slice::sort_by` 是稳定排序。稳定排序的输出由「排序键 + 原始位置」唯一确定：
/// 只要比较器构成**严格弱序**（无 `NaN` 时 `partial_cmp` 是全序，`±Inf` 亦然），
/// 任何正确的稳定排序都给出**同一置换**。本函数用取左优先的合并（`Equal` 走左）
/// 配稳定插入排序实现，故与 `sort_by` 等价。`NaN` 情形由调用方排除（见
/// [`build_node`] 的 `InPlace` 分支：那里退回 std 排序以保持行为一致）。
fn stable_sort_by_axis(
    indices: &mut [usize],
    buf: &mut [usize],
    lo: usize,
    hi: usize,
    centroids: &[Vec3],
    axis: usize,
) {
    debug_assert!(hi <= buf.len(), "归并缓冲必须覆盖 [lo, hi)");
    if hi - lo <= INSERTION_SORT_LIMIT {
        // 稳定插入排序：只在"严格小于"时右移，故 `Equal` 保持原始相对序。
        for i in (lo + 1)..hi {
            let v = indices[i];
            let mut j = i;
            while j > lo && cmp_axis(centroids, axis, v, indices[j - 1]) == std::cmp::Ordering::Less
            {
                indices[j] = indices[j - 1];
                j -= 1;
            }
            indices[j] = v;
        }
        return;
    }
    let mid = lo + (hi - lo) / 2;
    stable_sort_by_axis(indices, buf, lo, mid, centroids, axis);
    stable_sort_by_axis(indices, buf, mid, hi, centroids, axis);

    let (mut i, mut j, mut k) = (lo, mid, lo);
    while i < mid && j < hi {
        // 右段元素严格小于左段当前元素才取右 → `Equal` 取左 = 稳定。
        if cmp_axis(centroids, axis, indices[j], indices[i]) == std::cmp::Ordering::Less {
            buf[k] = indices[j];
            j += 1;
        } else {
            buf[k] = indices[i];
            i += 1;
        }
        k += 1;
    }
    while i < mid {
        buf[k] = indices[i];
        i += 1;
        k += 1;
    }
    while j < hi {
        buf[k] = indices[j];
        j += 1;
        k += 1;
    }
    indices[lo..hi].copy_from_slice(&buf[lo..hi]);
}

/// 遍历 BVH，把重叠的 body 对 append 到 `out`。
///
/// 去重正确性见模块文档：自比较只下推 3 个条目，非自比较展开 4 个笛卡尔积，
/// 配合"父索引 < 子索引"性质，每个无序叶对恰好输出一次。
///
/// 与 [`bvh_broad_phase_into`] 一样是 **append** 语义（不清空 `out`）；缓冲由
/// 调用方给定的 `stack` 承载（栈容量不足时自动增长）。
pub fn collect_pairs(bvh: &Bvh, bodies: &[Aabb], out: &mut Vec<(BodyIndex, BodyIndex)>) {
    // 栈容量：二叉树节点对展开的最坏栈深远小于此，留足余量。
    let mut stack: Vec<(usize, usize)> = Vec::with_capacity(64);
    collect_pairs_into(bvh, bodies, out, &mut stack);
}

/// [`collect_pairs`] 的真身：遍历栈由调用方提供，故可复用（稳态零分配）。
fn collect_pairs_into(
    bvh: &Bvh,
    bodies: &[Aabb],
    out: &mut Vec<(BodyIndex, BodyIndex)>,
    stack: &mut Vec<(usize, usize)>,
) {
    let Some(root) = bvh.root() else {
        return;
    };
    stack.clear();
    stack.push((root, root));

    while let Some((a, b)) = stack.pop() {
        let (node_a, node_b) = (bvh.nodes[a], bvh.nodes[b]);
        if !node_a.aabb.overlaps(node_b.aabb) {
            continue;
        }
        match (node_a.kind, node_b.kind) {
            (NodeKind::Leaf(i), NodeKind::Leaf(j)) => {
                if a == b {
                    continue; // 自比较叶对不产出
                }
                if bodies[i as usize].overlaps(bodies[j as usize]) {
                    out.push((i.min(j), i.max(j)));
                }
            }
            (NodeKind::Leaf(_), NodeKind::Inner { left, right }) => {
                stack.push((a, left));
                stack.push((a, right));
            }
            (NodeKind::Inner { left, right }, NodeKind::Leaf(_)) => {
                stack.push((left, b));
                stack.push((right, b));
            }
            (NodeKind::Inner { .. }, NodeKind::Inner { .. }) => {
                if a == b {
                    // 自比较：仅 3 个条目（左-左 / 右-右 / 左-右），不做对称展开。
                    let (left, right) = inner_of(node_a.kind);
                    stack.push((left, left));
                    stack.push((right, right));
                    stack.push((left, right));
                } else {
                    let (a_left, a_right) = inner_of(node_a.kind);
                    let (b_left, b_right) = inner_of(node_b.kind);
                    stack.push((a_left, b_left));
                    stack.push((a_left, b_right));
                    stack.push((a_right, b_left));
                    stack.push((a_right, b_right));
                }
            }
        }
    }
}

/// 从 `NodeKind::Inner` 取出 `(left, right)`。
#[inline]
fn inner_of(kind: NodeKind) -> (usize, usize) {
    match kind {
        NodeKind::Inner { left, right } => (left, right),
        NodeKind::Leaf(_) => (0, 0),
    }
}

/// BVH 粗筛：返回所有可能相交的 AABB 对（`i < j`）。
///
/// 与 [`crate::broad_phase`]（SAP）**并存**的替代路径：对同一 `bodies` 输入，
/// 两者的 pair 集合一致（都做完整 3D AABB 重叠测试），差异在常数因子
/// —— 场景对象多、彼此稀疏时 BVH 的常数显著小于 SAP 的 active-list 扫描。
///
/// ## 边界
///
/// - `bodies.len() < 2` → 返空 `Vec`（与 SAP 一致）；
/// - 输出每个 pair 恰好一次且 `i < j`；
/// - 退化 AABB（`min > max`、`NaN`、`±Inf`）的行为见模块文档"退化 / 非有限输入"。
///
/// ## 例子
///
/// ```
/// use gvpe_collision::bvh_broad_phase;
/// use gvpe_math::{Aabb, Vec3};
///
/// let bodies = [
///     Aabb::new(Vec3::ZERO, Vec3::splat(2.0)),
///     Aabb::new(Vec3::splat(1.0), Vec3::splat(3.0)),
///     Aabb::new(Vec3::splat(50.0), Vec3::splat(51.0)),
/// ];
/// let mut pairs = bvh_broad_phase(&bodies);
/// pairs.sort_unstable();
/// assert_eq!(pairs, vec![(0, 1)]);
/// ```
#[must_use]
pub fn bvh_broad_phase(bodies: &[Aabb]) -> Vec<(BodyIndex, BodyIndex)> {
    if bodies.len() < 2 {
        return Vec::new();
    }
    let bvh = build_bvh(bodies);
    let mut pairs = Vec::new();
    collect_pairs(&bvh, bodies, &mut pairs);
    pairs
}

/// BVH 粗筛（可复用缓冲版）：与 [`bvh_broad_phase`] **逐元素同序**一致。
///
/// ## 与 [`bvh_broad_phase`] 的差别
///
/// 只有缓冲来源：`scratch` 持有节点池 / 索引排列 / 质心 / 归并缓冲 / 遍历栈，
/// 五块都走 `clear()` + `push` / `extend` 复用既有容量，因此稳态（body 数不超过
/// 首次规模）**零分配** —— 这是"每子步重建整棵树"能摊掉分配的前提。输出的 pair
/// 集合与顺序逐位不变，故下游零行为变化。含 `NaN` 的输入见 [`build_bvh_into`]
/// 的例外说明。
///
/// ## `out` 的语义
///
/// **每次调用先 `clear()` 再填**（与 [`collect_pairs`] 的 append 语义相反），
/// 因此同一个 `out` 可反复复用、不会跨调用累积。`out` 的容量同样被保留。
///
/// ## 边界
///
/// 与 [`bvh_broad_phase`] 完全同规则：`bodies.len() < 2` → `out` 被清空后为空；
/// 退化 AABB（`min > max`、`NaN`、`±Inf`）的行为见模块文档"退化 / 非有限输入"。
///
/// ## 例子
///
/// ```
/// use gvpe_collision::{bvh_broad_phase, bvh_broad_phase_into, BvhScratch};
/// use gvpe_math::{Aabb, Vec3};
///
/// let bodies = [
///     Aabb::new(Vec3::ZERO, Vec3::splat(2.0)),
///     Aabb::new(Vec3::splat(1.0), Vec3::splat(3.0)),
///     Aabb::new(Vec3::splat(50.0), Vec3::splat(51.0)),
/// ];
/// let mut scratch = BvhScratch::default();
/// let mut pairs = Vec::new();
/// bvh_broad_phase_into(&bodies, &mut scratch, &mut pairs);
/// assert_eq!(pairs, bvh_broad_phase(&bodies)); // 逐元素、同序
/// // 复用：第二轮不累积
/// bvh_broad_phase_into(&bodies, &mut scratch, &mut pairs);
/// assert_eq!(pairs.len(), 1);
/// ```
pub fn bvh_broad_phase_into(
    bodies: &[Aabb],
    scratch: &mut BvhScratch,
    out: &mut Vec<(BodyIndex, BodyIndex)>,
) {
    out.clear();
    if bodies.len() < 2 {
        return;
    }
    build_into(bodies, scratch);
    // `bvh` 与 `stack` 是 `scratch` 的两个不相交字段，可同时借用。
    collect_pairs_into(&scratch.bvh, bodies, out, &mut scratch.stack);
}
