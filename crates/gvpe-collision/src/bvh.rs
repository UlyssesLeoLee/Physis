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
/// 中间结构，由 [`build_bvh`] 构建、由 [`collect_pairs`] 遍历；不直接对外暴露，
/// 对外入口是 [`bvh_broad_phase`]。
#[derive(Clone, Debug)]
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

/// 构建 AABB BVH（median split）。
///
/// 空输入返回 `nodes` 为空的 Bvh（`bvh_broad_phase` 相应返回空 pair 集）。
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
    build_node(bodies, &mut indices, &centroids, &mut bvh.nodes);
    bvh
}

/// 递归构建单个节点；返回该节点在 `nodes` 中的索引。
fn build_node(
    bodies: &[Aabb],
    indices: &mut [usize],
    centroids: &[Vec3],
    nodes: &mut Vec<BvhNode>,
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
    let mut sorted: Vec<usize> = indices.to_vec();
    sorted.sort_by(|&x, &y| {
        let cx = axis_component(centroids[x], axis);
        let cy = axis_component(centroids[y], axis);
        cx.partial_cmp(&cy).unwrap_or(std::cmp::Ordering::Equal)
    });
    indices.copy_from_slice(&sorted);

    // 父节点必须先占位（保证父索引 < 子索引）
    let node_idx = nodes.len();
    nodes.push(BvhNode {
        aabb: bounds,
        kind: NodeKind::Inner { left: 0, right: 0 },
    });

    let mid = indices.len() / 2;
    let (left_slice, right_slice) = indices.split_at_mut(mid);
    let left = build_node(bodies, left_slice, centroids, nodes);
    let right = build_node(bodies, right_slice, centroids, nodes);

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

/// 遍历 BVH，把重叠的 body 对 append 到 `out`。
///
/// 去重正确性见模块文档：自比较只下推 3 个条目，非自比较展开 4 个笛卡尔积，
/// 配合"父索引 < 子索引"性质，每个无序叶对恰好输出一次。
pub fn collect_pairs(bvh: &Bvh, bodies: &[Aabb], out: &mut Vec<(BodyIndex, BodyIndex)>) {
    let Some(root) = bvh.root() else {
        return;
    };
    // 栈容量：二叉树节点对展开的最坏栈深远小于此，留足余量。
    let mut stack: Vec<(usize, usize)> = Vec::with_capacity(64);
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
