//! 精筛（narrow phase）专路径：SAT（Separating Axis Theorem）。
//!
//! 依据 `GVPE-DOC-06`（06_collision_design.md）§6.3：SAT 是 MVP 内
//! **Box-Box**、**Box-Plane**、**Sphere-Box** 的主选算法。crate 根
//! `KNOWN_GAPS` #1 记录了"实现用 GJK+EPA、design doc MVP 选 SAT"的偏差；
//! 本模块补齐 SAT 专路径，**GJK + EPA 路径保持不变**（仍作为通用兜底）。
//!
//! ## SAT 基本式
//!
//! 对候选轴 `L`（单位向量）：`sep(L) = |t · L| - (rA + rB)`，其中
//! `t = centerB - centerA`，`rA = Σ |axisA_i · L| · halfA_i`（OBB 投影半径）。
//! - `sep > 0` → 该轴上分离；`max sep` 即最小分离量。
//! - `sep <= 0` → 该轴上重叠；`max sep` 即**最小穿透轴**（最小平移量 MTV）。
//!
//! Box-Box 需检查 15 根轴：各自 3 根面法向 + 9 根面法向叉积。近乎平行的面
//! （叉积长度 `< AXIS_EPS`）跳过该轴（平行面轴已被自身面法向覆盖）。
//!
//! ## 法向约定
//!
//! 与 [`crate::GjkResult`] / [`crate::PenetrationInfo`] 一致：`normal_a_to_b` 是
//! **A 指向 B 的单位法向**，沿 `+normal_a_to_b` 平移 **B** 即可分离。方向由
//! `sign(t · L)` 决定（`t · L == 0` 时取 `+L`）。
//!
//! [`crate::PenetrationInfo`] 侧 [`crate::epa`] 的符号可能与本模块不同
//! （EPA 走 Minkowski 差的世界方向），调用方做跨路径比较时需按各自契约换算。
//!
//! ## 非盒形状 / 非有限输入
//!
//! 三个 `sat_*` 入口在**形状组合不受支持**或**输入含非有限值**时返回 `None`，
//! 调用方回退 GJK + EPA 兜底。全程无 panic。
//!
//! ## 边界相切
//!
//! `sep == 0` 归入 `Overlapping`（`penetration == 0`），与 `Aabb::overlaps` 的
//! "边界相切视为重叠"语义保持一致。
//!
//! ## v0.19：`ConvexHull` 面结构 SAT 专路径（[`sat_convex_hull_box`] /
//! [`sat_convex_hull_hull`]）
//!
//! [`crate::convex_hull`]（v0.18）已给出点云的**真凸多面体**面结构（朝外三角面 +
//! 半空间截距），本节在其上落地**真正的分离轴测试**。
//!
//! ### 候选轴集合与完备性论证
//!
//! 分离轴定理（SAT）的完备形式：对两个凸多面体 `A`、`B`，若存在分离平面，
//! 则必存在一根分离轴落在下列三类之一：
//!
//! | 轴类 | 数量 | 依据 |
//! |---|---|---|
//! | `A` 的面法向 | `F_A` | Minkowski 差 `A ⊖ B` 上离原点最近的点是 `A` 的面支撑点时 |
//! | `B` 的面法向 | `F_B` | 同上，对称地是 `B` 的面支撑点时 |
//! | 边-边叉积 | `E_A × E_B` | 最近点对是 `A` 的边与 `B` 的边的**最近点对**时 |
//!
//! **论证**（最小平移向量 = Minkowski 差 `C = A ⊖ B` 上离原点最近的边界点）：
//! `C = A + (−B)`。两个凸多面体作 Minkowski 和，其边界面结构是**顶点-面、
//! 面-顶点、边-边**三种组合（这是 Minkowski 和的经典性质：`∂(P⊕Q)` 的每个面
//! 都能写成 `P` 的某个面加 `Q` 的某个面）。故离原点最近点的**位置**必属以下
//! 三类之一，其所在面的外法向（即 MTV 方向）于是必为：
//! - `A` 的面法向（顶点-面 / 面-顶点的面法向就是其中一方的面法向，取反即另一侧）；
//! - `B` 的面法向；
//! - 边-边的叉积方向（面-边组合给出 `边法向 × 面法向`，而面法向已被前两类覆盖，
//!   真正的边-边组合给出 `e_A × e_B`）。
//!
//! 三类轴穷尽，故 `A` 的面法向 ∪ `B` 的面法向 ∪ 边-边叉积是**完备**候选集。
//!
//! ### 复杂度：`E × 3`，不是 `E × E`
//!
//! 对 **`ConvexHull × Obb`**：凸包有 `E` 条**互异**边，但 OBB 只有 **3** 个互异
//! 方向（3 组基轴，每组含 `±` 对棱共 `4` 条棱，方向只有 3 个）。因此边-边叉积
//! 轴的数量是 **`E_A × 3`**，而非 `E_A × E_B`（`E_B = 12`）。总轴数
//! `= F_A + 3 + E_A × 3`。这是 OBB 相对一般凸多面体的关键结构优势。
//!
//! 对 **`ConvexHull × ConvexHull`**：两个凸包各有 `E` 条互异边 ⇒ `E_A × E_B`。
//!
//! ### 并列最小轴的选择规则
//!
//! 平行体（平行盒、立方体 × 立方体等）的最小平移轴**有并列**：多个方向的
//! `sep` 恰好相等。本实现的规则是：
//!
//! > **首个并列者胜（first-wins），按固定枚举顺序。** 采用 `sep > best + SAT_EPS`
//! > 的严格大于比较（与既有 [`box_box_axis`] 同一判据），因此**严格更好**的轴才
//! > 替换当前最优；相等（含 `SAT_EPS` 内）时保留**枚举顺序更早**的那根。
//!
//! 枚举顺序固定为：`A` 的面法向（`faces` 的 `indices` 字典序）→ `B` 的面法向 →
//! 边-边叉积（边按 `(min_index, max_index)` 字典序，外层 `A` 边、内层 `B` 边）。
//! 由于 [`crate::convex_hull`] 的 `faces` 已按 `indices` 字典序排序且边表字典序
//! 去重，该顺序与输入点云的顶点编号一一对应 ⇒ 同输入恒定输出（逐位可复现）。
//!
//! **深度与法向都只依赖 `sep` 数值**：并列轴给出**相同的 `sep`**，故**深度不受
//! 并列选择影响**（唯一确定）；只有**法向**在并列时依赖枚举顺序。这是本实现
//! 最重要的不变式：`sat_symmetry_*` / `sat_tie_depth_is_invariant_to_axis_choice`
//! 两个测试即钉住它。
//!
//! ### 退化 / 非有限输入契约
//!
//! | 输入 | 行为 |
//! |---|---|
//! | `hull.status != Full`（`TooFewPoints` / `Collinear` / `Coplanar` / `NonFiniteInput`） | 返回 `None`（调用方回退 GJK + EPA） |
//! | hull 顶点 / 面法向含非有限值 | 返回 `None` |
//! | OBB 中心 / 半尺寸含非有限值 | 返回 `None` |
//! | OBB 基轴非单位（`\|axis\| ∉ [1-OBB_TOL, 1+OBB_TOL]`） | 返回 `None` |
//! | OBB 基轴非正交（`\|axis_i · axis_j\| > OBB_TOL`, `i≠j`） | 返回 `None` |
//! | **OBB 半尺寸为 0**（零体积：点 / 线 / 面） | **不返 `None`**，正常计算（见下） |
//! | 两个 shape 实际分离 | 返回 [`SatResult::Separated`]，`distance` = 最大 `sep` |
//!
//! **零体积 OBB 不返 `None`**：半尺寸为 0 的 OBB 是退化的但**仍有定义**的
//! 点集（点 / 线段 / 平面片）。此时投影半径公式 `Σ\|axis_i · L\| · half_i` 仍然
//! 正确（该项贡献 0），SAT 语义完好。把它判为 `None` 会让"薄片 / 线条状碰撞体"
//! 静默回退到 GJK+EPA，反而丢精度。**非正交 / 非单位基轴则必须返 `None`** —
//! 那说明 `Obb` 违反了"正交单位基"的数据契约，投影半径公式不成立，静默给出
//! 错误数字比返 `None` 更糟。
//!
//! ### 法向约定
//!
//! 与本模块其余入口一致：`normal_a_to_b` 是 **A 指向 B** 的单位法向，沿
//! `+normal_a_to_b` 平移 **B** 即可分离。定向下标由 `t = c_B − c_A` 在轴上的
//! 符号给出（复用 [`orient_axis`]）。
//!
//! ### 与 EPA 的关系（**重要**）
//!
//! SAT 与 EPA 在重叠时算的是**同一个量**（Minkowski 差的最短平移），测试
//! `sat_hull_box_matches_epa_on_random_overlapping_configs` 实测两者一致。
//! 但**本原语不修复静置穿透**：小凸包落在大盒里时，全局最小平移向量指向
//! "把大盒推开"而不是"把凸包顶起来" —— 无论 SAT 还是 EPA，语义都是错的。
//! 见 `sat_alone_does_not_fix_resting_penetration_is_still_open`。

use gvpe_math::Vec3;

use crate::hull::ConvexHull;
use crate::shape::Shape;

/// 近乎平行的面轴判定阈值（叉积长度）。
const AXIS_EPS: f32 = 1e-6;

/// 投影半径累加 / 分离判定的相对容差。
const SAT_EPS: f32 = 1e-6;

/// SAT 结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SatResult {
    /// 两 shape 分离。
    Separated {
        /// 最小分离量（`>= 0`；相切时为 `0`）。
        distance: f32,
        /// A → B 的单位法向（沿 `+normal` 平移 B 可分离）。
        normal_a_to_b: Vec3,
    },
    /// 两 shape 重叠。
    Overlapping {
        /// 最小穿透轴上的穿透深度（`>= 0`）。
        penetration: f32,
        /// A → B 的单位法向（沿 `+normal` 平移 B 深度即可分离）。
        normal_a_to_b: Vec3,
    },
}

impl SatResult {
    /// 是否分离。
    #[inline]
    #[must_use]
    pub fn is_separated(self) -> bool {
        matches!(self, Self::Separated { .. })
    }

    /// 是否重叠。
    #[inline]
    #[must_use]
    pub fn is_overlapping(self) -> bool {
        matches!(self, Self::Overlapping { .. })
    }
}

/// 无限平面：`normal · x = offset` 的半空间边界。
///
/// **法向必须单位长度** —— [`Plane::new`] 会归一化 `normal` 并同步缩放 `offset`，
/// 保证平面点集不变；零向量 / 非有限法向归一化为 [`Vec3::ZERO`]（平面未定义），
/// 此时 [`sat_plane_box`] 返回 `None`。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    /// 单位法向（指向半空间内部，即"远离平面"的方向）。
    pub normal: Vec3,
    /// 有符号偏移：`normal · x = offset`。
    pub offset: f32,
}

impl Plane {
    /// 构造平面（`normal` 归一化，`offset` 同步缩放）。
    ///
    /// - 平面定义：`normal · x = offset`，`normal` 指向半空间内部；
    /// - 归一化不改变点集：`normalize(n)` 与 `offset / |n|` 描述同一平面；
    /// - `normal` 为零向量或含 `NaN` / `Inf` → 归一化为 [`Vec3::ZERO`]，
    ///   该平面未定义（`sat_plane_box` 返 `None`）。
    #[must_use]
    pub fn new(normal: Vec3, offset: f32) -> Self {
        let len_sq = normal.length_squared();
        if !len_sq.is_finite() || len_sq <= 0.0 {
            return Self {
                normal: Vec3::ZERO,
                offset: 0.0,
            };
        }
        let len = len_sq.sqrt();
        Self {
            normal: normal * (1.0 / len),
            offset: offset / len,
        }
    }

    /// 有符号距离：正 = 点在半空间内部，负 = 在平面下方。
    #[inline]
    #[must_use]
    pub fn signed_distance(self, p: Vec3) -> f32 {
        self.normal.dot(p) - self.offset
    }
}

/// Box-Box SAT 专路径。
///
/// **要求** `a` / `b` 均为 [`Shape::Box`]；否则返回 `None`（回退 GJK + EPA）。
/// 输入含非有限值（`NaN` / `Inf`）同样返回 `None`。
///
/// 15 根候选轴全部参与最小平移量搜索；返回
/// [`SatResult::Overlapping`] 时 `normal_a_to_b` 沿最小穿透轴。
///
/// ## 例子
///
/// ```
/// use gvpe_collision::sat_box_box;
/// use gvpe_collision::Shape;
/// use gvpe_math::{Quat, Vec3};
///
/// let a = Shape::Box { center: Vec3::ZERO, half_extents: Vec3::splat(1.0), rotation: Quat::IDENTITY };
/// let b = Shape::Box {
///     center: Vec3::new(1.5, 0.0, 0.0),
///     half_extents: Vec3::splat(1.0),
///     rotation: Quat::IDENTITY,
/// };
/// let r = sat_box_box(&a, &b).expect("box-box 支持 SAT");
/// assert!(r.is_overlapping());
/// ```
#[must_use]
pub fn sat_box_box(a: &Shape, b: &Shape) -> Option<SatResult> {
    let (a_box, b_box) = (as_box(a)?, as_box(b)?);
    let axis = box_box_axis(&a_box, &b_box)?;
    let best = axis.best;
    let normal = orient_axis(a_box.center, b_box.center, best.axis);
    if best.sep > SAT_EPS {
        Some(SatResult::Separated {
            distance: best.sep,
            normal_a_to_b: normal,
        })
    } else {
        Some(SatResult::Overlapping {
            penetration: -best.sep,
            normal_a_to_b: normal,
        })
    }
}

/// Plane-Box SAT 专路径（A = 平面，B = 盒）。
///
/// **要求** `b` 为 [`Shape::Box`] 且 `plane.normal` 非零且有限；否则返回 `None`。
/// 法向 `+normal_a_to_b`（= 平面法向）平移盒即分离。
#[must_use]
pub fn sat_plane_box(plane: &Plane, b: &Shape) -> Option<SatResult> {
    let b_box = as_box(b)?;
    let n = plane.normal;
    if !n.x.is_finite() || !n.y.is_finite() || !n.z.is_finite() {
        return None;
    }
    if n.length_squared() <= AXIS_EPS {
        return None; // 未定义平面
    }
    // 盒在 -n 方向上的支撑点（离平面最近的角点）
    let dist = plane.signed_distance(support_along(&b_box, -n));
    if dist > SAT_EPS {
        Some(SatResult::Separated {
            distance: dist,
            normal_a_to_b: n,
        })
    } else {
        Some(SatResult::Overlapping {
            penetration: -dist,
            normal_a_to_b: n,
        })
    }
}

/// Sphere-Box SAT 专路径（A = 球，B = 盒）。
///
/// **要求** `a` 为 [`Shape::Sphere`]、`b` 为 [`Shape::Box`]；否则返回 `None`。
/// 球心落在盒内时，按**最近面**给出最小穿透轴与深度。
#[must_use]
pub fn sat_sphere_box(a: &Shape, b: &Shape) -> Option<SatResult> {
    let (center, radius) = match a {
        Shape::Sphere { center, radius } => (*center, *radius),
        _ => return None,
    };
    let b_box = as_box(b)?;
    if !center.x.is_finite()
        || !center.y.is_finite()
        || !center.z.is_finite()
        || !radius.is_finite()
    {
        return None;
    }

    // 球心到 OBB 的最近点（世界空间）
    let closest = closest_point_on_obb(&b_box, center);
    let d = center - closest;
    let dist = d.length();

    if dist > radius {
        // 球面与盒分离：surface distance = dist - radius
        let normal = if dist > 0.0 { d / dist } else { Vec3::X };
        return Some(SatResult::Separated {
            distance: dist - radius,
            normal_a_to_b: normal,
        });
    }

    // 重叠：球心在外 → 沿 d 方向穿透 (radius - dist)；
    // 球心在盒内 → 沿最近面法向穿透 (radius + 面内距离)
    if dist > AXIS_EPS {
        return Some(SatResult::Overlapping {
            penetration: radius - dist,
            normal_a_to_b: d / dist,
        });
    }
    let (normal, face_dist) = nearest_face(&b_box, center);
    Some(SatResult::Overlapping {
        penetration: radius + face_dist,
        normal_a_to_b: normal,
    })
}

// ============================================================================
// 内部：OBB 表示与辅助
// ============================================================================

/// OBB 世界空间表示：中心 + 3 根世界轴 + 3 个半尺寸。
#[derive(Clone, Copy, Debug)]
pub struct Obb {
    /// 中心。
    pub center: Vec3,
    /// 世界空间基轴（单位向量）。
    pub axes: [Vec3; 3],
    /// 各基轴对应的半尺寸。
    pub half: [f32; 3],
}

/// 把 [`Shape::Box`] 转为 [`Obb`];非 Box 或含非有限值返回 `None`。
pub fn as_box(s: &Shape) -> Option<Obb> {
    let (center, half_extents, rotation) = match s {
        Shape::Box {
            center,
            half_extents,
            rotation,
        } => (*center, *half_extents, *rotation),
        _ => return None,
    };
    if !center.x.is_finite()
        || !center.y.is_finite()
        || !center.z.is_finite()
        || !half_extents.x.is_finite()
        || !half_extents.y.is_finite()
        || !half_extents.z.is_finite()
    {
        return None;
    }
    let axes = [
        rotation.rotate_vec3(Vec3::X),
        rotation.rotate_vec3(Vec3::Y),
        rotation.rotate_vec3(Vec3::Z),
    ];
    // 旋转分量非有限 → 投影出的基轴也会非有限，在此拦下（避免 NaN 渗入 SAT）。
    for l in axes {
        if !l.x.is_finite() || !l.y.is_finite() || !l.z.is_finite() {
            return None;
        }
    }
    Some(Obb {
        center,
        axes,
        half: [half_extents.x, half_extents.y, half_extents.z],
    })
}

/// 中心差向量 `t` 在轴 `l` 上的符号定向：`t · l >= 0` → `+l`，否则 `-l`。
#[inline]
pub fn orient_axis(c_a: Vec3, c_b: Vec3, axis: Vec3) -> Vec3 {
    if (c_b - c_a).dot(axis) >= 0.0 {
        axis
    } else {
        -axis
    }
}

/// OBB 在轴 `l` 上的投影半径。
///
/// 逐级 `mul_add` 累加（每步单次舍入，`clippy::suboptimal_flops`）—— 投影半径参与
/// `sep` 的差值计算，减少舍入误差对"恰好相切"判定的影响。
#[inline]
fn project_radius(obb: &Obb, l: Vec3) -> f32 {
    let r0 = obb.axes[0].dot(l).abs() * obb.half[0];
    let r1 = obb.axes[1].dot(l).abs().mul_add(obb.half[1], r0);
    obb.axes[2].dot(l).abs().mul_add(obb.half[2], r1)
}

/// OBB 沿 `dir` 方向的支撑点（世界空间）。
#[inline]
pub fn support_along(obb: &Obb, dir: Vec3) -> Vec3 {
    let mut p = obb.center;
    for i in 0..3 {
        let s = if obb.axes[i].dot(dir) >= 0.0 {
            obb.half[i]
        } else {
            -obb.half[i]
        };
        p = p + obb.axes[i] * s;
    }
    p
}

/// 候选轴上的分离量。
#[derive(Clone, Copy, Debug)]
pub struct AxisOverlap {
    /// 分离量（`> 0` 分离，`<= 0` 重叠）。
    pub sep: f32,
    /// 单位轴向量（**未定向**；方向由 `orient` 决定）。
    pub axis: Vec3,
}

/// Box-Box 15 轴 SAT 搜索结果。
#[derive(Clone, Copy, Debug)]
pub struct BoxBoxSat {
    /// `sep` 最大的轴 = 最小分离 / 最小穿透轴。
    pub best: AxisOverlap,
    /// 最小穿透轴来自哪一侧：`true` = 来自 `a` 的面法向（参考体 = a）。
    pub best_from_a: bool,
}

/// Box-Box 15 轴 SAT：返回 `sep` 最大的候选轴。
pub fn box_box_axis(a: &Obb, b: &Obb) -> Option<BoxBoxSat> {
    let t = b.center - a.center;
    let mut best: Option<BoxBoxSat> = None;
    let mut consider = |sep: f32, axis: Vec3, from_a: bool| {
        // MSRV 1.98.1（2026-10-06 由 1.75 迁入）：`Option::is_none_or` 自 1.82
        // 起稳定，原先因 MSRV 1.75 < 1.82 够不着，才改用 `map_or` 等价表达。
        // 1.98.1 ≥ 1.82，该阻塞已解除，此处改用语义直白的 `is_none_or`：
        // 等价映射为 `None → true`（还没有候选轴，首个轴必被采纳）、
        // `Some(cur) → pred(cur)`（与 `map_or(true, pred)` 逐分支相同）。
        let better = best.as_ref().is_none_or(|cur| sep > cur.best.sep + SAT_EPS);
        if better {
            best = Some(BoxBoxSat {
                best: AxisOverlap { sep, axis },
                best_from_a: from_a,
            });
        }
    };

    // 6 根面法向轴
    for i in 0..3 {
        for from_a in [true, false] {
            let l = if from_a { a.axes[i] } else { b.axes[i] };
            let sep = t.dot(l).abs() - (project_radius(a, l) + project_radius(b, l));
            consider(sep, l, from_a);
        }
    }
    // 9 根面法向叉积轴（跳过近乎平行的）
    for i in 0..3 {
        for j in 0..3 {
            let l = a.axes[i].cross(b.axes[j]);
            if l.length_squared() < AXIS_EPS * AXIS_EPS {
                continue;
            }
            let l = l.normalize();
            let sep = t.dot(l).abs() - (project_radius(a, l) + project_radius(b, l));
            consider(sep, l, true);
        }
    }
    best
}

/// 世界空间点 `p` 到 OBB 的最近点。
pub fn closest_point_on_obb(obb: &Obb, p: Vec3) -> Vec3 {
    let d = p - obb.center;
    let mut result = obb.center;
    for i in 0..3 {
        let proj = d.dot(obb.axes[i]).clamp(-obb.half[i], obb.half[i]);
        result = result + obb.axes[i] * proj;
    }
    result
}

/// 盒内点 `p`（局部于中心）到最近面的 `(面法向, 距离)`。
///
/// 距离为正：点确实在盒内；法向指向出该面的方向。
fn nearest_face(obb: &Obb, p: Vec3) -> (Vec3, f32) {
    let d = p - obb.center;
    let mut best_normal = Vec3::X;
    let mut best_dist = f32::MAX;
    for i in 0..3 {
        let coord = d.dot(obb.axes[i]);
        // 该面的距离：coord 到 +half 为 (half - coord)，到 -half 为 (coord + half)
        let to_pos = obb.half[i] - coord;
        let to_neg = coord + obb.half[i];
        if to_pos < best_dist {
            best_dist = to_pos;
            best_normal = obb.axes[i];
        }
        if to_neg < best_dist {
            best_dist = to_neg;
            best_normal = -obb.axes[i];
        }
    }
    (best_normal, best_dist)
}

// ============================================================================
// v0.19：ConvexHull 面结构 SAT 专路径
//
// 完备性论证、并列选择规则、退化契约见本模块顶部文档。以下只放实现。
// ============================================================================

/// OBB 正交单位基的容差（单位长度偏差 + 非正交点积）。
///
/// 超出此容差说明 [`Obb`] 违反"正交单位基"契约，投影半径公式不成立 ⇒ 返 `None`。
const OBB_TOL: f32 = 1e-3;

/// 顶点 / 法向的有限性检查。
fn hull_is_finite(hull: &ConvexHull) -> bool {
    hull.vertices
        .iter()
        .all(|v| v.x.is_finite() && v.y.is_finite() && v.z.is_finite())
        && hull.faces.iter().all(|f| {
            f.normal.x.is_finite()
                && f.normal.y.is_finite()
                && f.normal.z.is_finite()
                && f.offset.is_finite()
        })
}

/// [`Obb`] 的有限性 + 正交单位基契约检查（半尺寸允许为 0 ⇒ 零体积合法）。
fn obb_is_valid(obb: &Obb) -> bool {
    if !(obb.center.x.is_finite() && obb.center.y.is_finite() && obb.center.z.is_finite()) {
        return false;
    }
    if obb.half.iter().any(|h| !h.is_finite()) {
        return false;
    }
    for a in &obb.axes {
        if !(a.x.is_finite() && a.y.is_finite() && a.z.is_finite()) {
            return false;
        }
        let len = a.length();
        if !len.is_finite() || (len - 1.0).abs() > OBB_TOL {
            return false;
        }
    }
    // 正交性：i ≠ j 时点积应接近 0。
    for i in 0..3 {
        for j in (i + 1)..3 {
            if obb.axes[i].dot(obb.axes[j]).abs() > OBB_TOL {
                return false;
            }
        }
    }
    true
}

/// 凸包顶点投影到单位轴 `l` 上的 `(min, max)`。
///
/// `f32` 累加在极端尺度下精度有限，但 SAT 的容差契约本就是 `f32` 级
/// （`AXIS_EPS` / `SAT_EPS`），此处与既有 [`box_box_axis`] 同款精度。
#[inline]
fn hull_span(hull: &ConvexHull, l: Vec3) -> (f32, f32) {
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for &v in &hull.vertices {
        let d = v.dot(l);
        if d < lo {
            lo = d;
        }
        if d > hi {
            hi = d;
        }
    }
    (lo, hi)
}

/// 两个投影区间在轴 `l` 上的分离量：`> 0` 分离，`<= 0` 重叠。
#[inline]
fn span_sep(a: (f32, f32), b: (f32, f32)) -> f32 {
    // A 在 B 之前：B.lo - A.hi；A 在 B 之后：A.lo - B.hi。
    (b.0 - a.1).max(a.0 - b.1)
}

/// 凸包的无向边表（`(min_idx, max_idx)` 字典序去重）。
///
/// 只用被面引用的顶点索引；返回的边可安全用于 `vertices[]` 索引。
fn hull_edges(hull: &ConvexHull) -> Vec<[usize; 2]> {
    let mut edges: Vec<[usize; 2]> = Vec::with_capacity(hull.faces.len() * 3);
    for f in &hull.faces {
        for k in 0..3 {
            let (a, b) = (f.indices[k], f.indices[(k + 1) % 3]);
            edges.push(if a < b { [a, b] } else { [b, a] });
        }
    }
    edges.sort_unstable();
    edges.dedup();
    edges
}

/// 凸包的面法向 + 无向边表（供两条 SAT 入口共用）。
fn hull_axes_and_edges(hull: &ConvexHull) -> (Vec<Vec3>, Vec<[usize; 2]>) {
    let normals: Vec<Vec3> = hull.faces.iter().map(|f| f.normal).collect();
    (normals, hull_edges(hull))
}

/// 记录 SAT 搜索过程中最优轴的累加器（first-wins 并列规则）。
///
/// `consider` 采用与 [`box_box_axis`] **同一判据** `sep > best + SAT_EPS`：
/// 严格更好才替换 ⇒ 并列时保留枚举顺序更早的轴。
struct BestAxis {
    best_sep: f32,
    best_axis: Vec3,
}

impl BestAxis {
    fn new() -> Self {
        Self {
            best_sep: f32::NEG_INFINITY,
            best_axis: Vec3::X,
        }
    }

    #[inline]
    fn consider(&mut self, sep: f32, axis: Vec3) {
        if sep > self.best_sep + SAT_EPS {
            self.best_sep = sep;
            self.best_axis = axis;
        }
    }

    /// 收敛成 [`SatResult`]（方向按 `t = c_B − c_A` 符号定向）。
    fn into_result(self, c_a: Vec3, c_b: Vec3) -> SatResult {
        let normal = orient_axis(c_a, c_b, self.best_axis);
        if self.best_sep > SAT_EPS {
            SatResult::Separated {
                distance: self.best_sep,
                normal_a_to_b: normal,
            }
        } else {
            SatResult::Overlapping {
                penetration: -self.best_sep,
                normal_a_to_b: normal,
            }
        }
    }
}

/// `ConvexHull × Obb` SAT 专路径（A = 凸包，B = OBB）。
///
/// **要求** `hull.is_valid()`（`status == Full`）且 `obb` 满足正交单位基契约；
/// 否则返回 `None`（调用方回退 GJK + EPA，与本模块其余入口一致）。
/// **零体积 OBB（半尺寸 0）不返 `None`** —— 语义仍然正确，见模块文档。
///
/// 候选轴（共 `F + 3 + E × 3` 根，完备性论证见模块文档）：
/// 1. 凸包的 `F` 个面法向；
/// 2. OBB 的 3 根基轴；
/// 3. 凸包 `E` 条边 × OBB 3 个互异方向的叉积（**`E × 3`**，不是 `E × 12`）。
///
/// 并列最小轴按"首个并列者胜 + 固定枚举顺序"选取；深度与并列无关。
#[must_use]
pub fn sat_convex_hull_box(hull: &ConvexHull, obb: &Obb) -> Option<SatResult> {
    if !hull.is_valid() || hull.faces.is_empty() || !hull_is_finite(hull) || !obb_is_valid(obb) {
        return None;
    }
    let (normals, edges) = hull_axes_and_edges(hull);
    let mut best = BestAxis::new();

    // 1. 凸包面法向
    for &n in &normals {
        best.consider(span_sep(hull_span(hull, n), obb_span(obb, n)), n);
    }
    // 2. OBB 基轴
    for i in 0..3 {
        let l = obb.axes[i];
        best.consider(span_sep(hull_span(hull, l), obb_span(obb, l)), l);
    }
    // 3. 边-边叉积（凸包边 × OBB 3 个互异方向）
    for e in &edges {
        let dir = hull.vertices[e[1]] - hull.vertices[e[0]];
        for j in 0..3 {
            let c = dir.cross(obb.axes[j]);
            let len_sq = c.length_squared();
            if len_sq < AXIS_EPS * AXIS_EPS {
                continue; // 近乎平行：该方向已被面法向轴覆盖
            }
            let l = c / len_sq.sqrt();
            best.consider(span_sep(hull_span(hull, l), obb_span(obb, l)), l);
        }
    }
    Some(best.into_result(hull.interior, obb.center))
}

/// OBB 在单位轴 `l` 上的投影区间 `(min, max)`。
///
/// 与 [`hull_span`] 对偶；用既有 [`project_radius`] 保证与 `sat_box_box`
/// 的投影半径**逐位同式**。
#[inline]
fn obb_span(obb: &Obb, l: Vec3) -> (f32, f32) {
    let c = obb.center.dot(l);
    let r = project_radius(obb, l);
    (c - r, c + r)
}

/// `ConvexHull × ConvexHull` SAT 专路径（A、B 均为面结构凸包）。
///
/// **要求**两个凸包都 `is_valid()` 且含有限值；否则返回 `None`。
///
/// 候选轴（共 `F_A + F_B + E_A × E_B` 根，完备性论证见模块文档）：
/// 1. `A` 的面法向；
/// 2. `B` 的面法向；
/// 3. 边-边叉积 `E_A × E_B`（两个凸包各有 `E` 条互异边 ⇒ 与
///    [`sat_convex_hull_box`] 的 `E × 3` 不同，这里是真正的 `E_A × E_B`）。
///
/// 并列最小轴按"首个并列者胜 + 固定枚举顺序"选取；深度与并列无关。
#[must_use]
pub fn sat_convex_hull_hull(a: &ConvexHull, b: &ConvexHull) -> Option<SatResult> {
    if !a.is_valid()
        || !b.is_valid()
        || a.faces.is_empty()
        || b.faces.is_empty()
        || !hull_is_finite(a)
        || !hull_is_finite(b)
    {
        return None;
    }
    let (a_normals, a_edges) = hull_axes_and_edges(a);
    let (b_normals, b_edges) = hull_axes_and_edges(b);
    let mut best = BestAxis::new();

    // 1 + 2. A 与 B 的面法向
    for &n in &a_normals {
        best.consider(span_sep(hull_span(a, n), hull_span(b, n)), n);
    }
    for &n in &b_normals {
        best.consider(span_sep(hull_span(a, n), hull_span(b, n)), n);
    }
    // 3. 边-边叉积
    for ea in &a_edges {
        let da = a.vertices[ea[1]] - a.vertices[ea[0]];
        for eb in &b_edges {
            let db = b.vertices[eb[1]] - b.vertices[eb[0]];
            let c = da.cross(db);
            let len_sq = c.length_squared();
            if len_sq < AXIS_EPS * AXIS_EPS {
                continue;
            }
            let l = c / len_sq.sqrt();
            best.consider(span_sep(hull_span(a, l), hull_span(b, l)), l);
        }
    }
    Some(best.into_result(a.interior, b.interior))
}
