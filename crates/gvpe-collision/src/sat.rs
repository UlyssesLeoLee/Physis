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

use gvpe_math::Vec3;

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
