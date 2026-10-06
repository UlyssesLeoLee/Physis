//! 窄相派发：球体组合走闭式解，其余回落到 `gvpe_collision`。
//!
//! ## 为什么需要这一层
//!
//! [`gvpe_collision::narrow_phase_manifold`] 只对 **Box × Box** 走多点裁剪，
//! 其余组合一律走 GJK + EPA（`gvpe-collision` 自己的 `KNOWN_GAPS` #1 记的
//! 就是"SAT 专路径没接进派发表"）。实测（本 crate 落地时的探针，v0.12）：
//!
//! | 组合 | 派发路径 | 实测结果 |
//! |---|---|---|
//! | Box × Box | `clip_box_box_manifold` | ✅ 4 盒堆叠精确停在 `[0.4999, 1.4999, 2.4999, 3.4999]`，速度严格 0，全部进入 `Sleeping` |
//! | Sphere × Sphere | GJK + EPA | ❌ 球心共线于 x 轴，法向却带出 y/z 分量，动能从 4 J 涨到 34 J |
//! | Sphere × Box | GJK + EPA | ❌ 球直接穿过地面（400 帧后 y = −217） |
//! | `ConvexHull` × Box | GJK + EPA | ❌ 同样穿过地面（4 秒后 y = −77.6） |
//!
//! 球-球/球-盒的闭式解只有几行且完全精确，且 `gvpe_collision` 已经导出了
//! 所需的 OBB 工具（`as_box` / `closest_point_on_obb`）。本模块在**帧循环侧**
//! 补上这两条路径，不改动 `gvpe_collision` 的任何既有函数。
//!
//! ## 未覆盖的组合
//!
//! `ConvexHull` 参与的组合仍然回落到 GJK + EPA，而该路径**实测法向不可靠**。
//! 本模块不假装它能用：这类组合在 `gvpe-runtime` 的 `KNOWN_GAPS` #3 里
//! 显式记为"未验证"。**2026-10-06 修正归因**：原文把这一条归咎于「EPA 收敛性」，实测**证伪** —— 该配置下 EPA **12 轮精确收敛**（gap = 0），返回 depth 4.75 / normal -y，而 -y 正是该几何的**全局最小平移向量**（小凸包落在大盒里，沿 -y 把大盒推出去比把凸包顶起来快得多）。EPA 语义正确，是**语义本身对「静置」无用**。同一批实测确实修掉了一个真缺陷：`epa.rs` 的初始多面体曾是硬编码单位四面体（与 Minkowski 差无关），浅穿透下深度相对误差高达 65.8、法向垂直分量 0.744，已改为 GJK 终止单纯形播种并降到 3.4e-6 / 0.0026。但**那不是凸包穿地的原因**，改完凸包照样穿。要修得靠「深穿透方向偏置」这类启发式，本仓明确不做 —— 正确解法是给凸包实现解析窄相。调用方若依赖凸包接触，必须自行验证 |

use gvpe_collision::{ContactManifold, ContactPoint, Shape};
use gvpe_core::BodyHandle;
use gvpe_math::Vec3;

/// 球心落在盒内的退化阈值（米）。
///
/// 小于该值时 `delta.normalize()` 失去意义（方向由浮点噪声决定），改走
/// "最小平移轴"分支。
const CENTER_INSIDE_EPS: f32 = 1.0e-6;

/// 窄相派发：产出一个接触流形（无接触返回 `None`，不 panic）。
///
/// 返回 `None` 的条件：形状分离、输入含非有限值、或底层算法数值失败。
#[must_use]
pub fn narrow_phase(
    body_a: BodyHandle,
    body_b: BodyHandle,
    a: &Shape,
    b: &Shape,
) -> Option<ContactManifold> {
    match (a, b) {
        (
            Shape::Sphere {
                center: ca,
                radius: ra,
            },
            Shape::Sphere {
                center: cb,
                radius: rb,
            },
        ) => sphere_sphere(body_a, body_b, *ca, *ra, *cb, *rb),
        (
            Shape::Sphere {
                center: cs,
                radius: r,
            },
            shape_b @ Shape::Box { .. },
        ) => {
            let manifold = sphere_box(body_a, body_b, *cs, *r, shape_b)?;
            Some(manifold)
        }
        (
            shape_a @ Shape::Box { .. },
            Shape::Sphere {
                center: cs,
                radius: r,
            },
        ) => {
            // 球在 body_b 侧：先按"球=A、盒=B"算，再整体翻转 A/B 与法向。
            let flipped = sphere_box(body_b, body_a, *cs, *r, shape_a)?;
            Some(flip(flipped))
        }
        _ => gvpe_collision::narrow_phase_manifold(body_a, body_b, a, b),
    }
}

/// 球-球闭式解。法向沿 A→B。
#[must_use]
fn sphere_sphere(
    body_a: BodyHandle,
    body_b: BodyHandle,
    ca: Vec3,
    ra: f32,
    cb: Vec3,
    rb: f32,
) -> Option<ContactManifold> {
    if !is_finite(ca) || !is_finite(cb) || !ra.is_finite() || !rb.is_finite() {
        return None;
    }
    if ra <= 0.0 || rb <= 0.0 {
        return None;
    }
    let delta = cb - ca;
    let dist_sq = delta.length_squared();
    let sum = ra + rb;
    if dist_sq >= sum * sum {
        return None;
    }
    let dist = dist_sq.sqrt();
    let (normal, penetration) = if dist > CENTER_INSIDE_EPS {
        (delta / dist, sum - dist)
    } else {
        // 球心重合：方向无定义，取 +x 作为确定的法向（确定性优先于物理合理）。
        (Vec3::X, sum)
    };
    // 接触点取两球表面之间的中点（与 `clip_box_box_manifold` 的取点惯例一致）。
    let surface_a = ca + normal * ra;
    let surface_b = cb - normal * rb;
    let point = ContactPoint {
        position: (surface_a + surface_b) * 0.5,
        normal,
        penetration,
    };
    Some(ContactManifold::single(body_a, body_b, point))
}

/// 球-盒（OBB）闭式解。球是 `body_a`、盒是 `body_b`，法向沿 A→B。
#[must_use]
fn sphere_box(
    body_a: BodyHandle,
    body_b: BodyHandle,
    center: Vec3,
    radius: f32,
    box_shape: &Shape,
) -> Option<ContactManifold> {
    if !is_finite(center) || !radius.is_finite() || radius <= 0.0 {
        return None;
    }
    let obb = gvpe_collision::as_box(box_shape)?;
    let closest = gvpe_collision::closest_point_on_obb(&obb, center);
    let delta = center - closest;
    let dist_sq = delta.length_squared();
    if dist_sq > radius * radius {
        return None;
    }

    // `normal` 沿 A→B（球→盒），正冲量把球沿 `-normal` 推离盒面。
    let (normal_from_ball_to_box, penetration) = if dist_sq > CENTER_INSIDE_EPS * CENTER_INSIDE_EPS
    {
        let dist = dist_sq.sqrt();
        // `delta` 由盒面指向球心，与 A→B 相反。
        (-delta / dist, radius - dist)
    } else {
        sphere_center_inside_box(obb, center, radius)?
    };

    let surface_ball = center - delta.normalize_or(obb.center - center) * radius;
    let point = ContactPoint {
        position: (closest + surface_ball) * 0.5,
        normal: normal_from_ball_to_box,
        penetration,
    };
    Some(ContactManifold::single(body_a, body_b, point))
}

/// 球心落在 OBB 内部：沿**最小平移轴**推出，法向指向球心所在的那一面。
///
/// 返回 `(法向 A→B, 穿透深度)`。`radius` 计入穿透深度（球面到盒面的距离）。
fn sphere_center_inside_box(
    obb: gvpe_collision::Obb,
    center: Vec3,
    radius: f32,
) -> Option<(Vec3, f32)> {
    let local = center - obb.center;
    let mut best_axis = Vec3::X;
    let mut best_gap = f32::INFINITY;
    let mut best_sign = 1.0_f32;
    for i in 0..3 {
        let axis = obb.axes[i];
        let projected = local.dot(axis);
        // 沿该轴到表面的剩余距离；负值表示球心已越过中心。
        let gap = obb.half[i] - projected.abs();
        if gap < best_gap {
            best_gap = gap;
            best_axis = axis;
            best_sign = if projected < 0.0 { -1.0 } else { 1.0 };
        }
    }
    if !best_gap.is_finite() {
        return None;
    }
    // A→B = 由球心指向所选面的外法向。
    Some((best_axis * best_sign, radius + best_gap))
}

/// 交换流形的 A / B 并翻转法向。
fn flip(mut manifold: ContactManifold) -> ContactManifold {
    manifold.body_a = std::mem::replace(&mut manifold.body_b, manifold.body_a);
    for point in manifold.points.as_mut_slice() {
        point.normal = -point.normal;
    }
    manifold
}

/// `Vec3` 三分量是否全有限。
#[inline]
const fn is_finite(v: Vec3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}

/// `Vec3` 的安全归一化：零向量回退到 `fallback`。
trait NormalizeOr {
    fn normalize_or(self, fallback: Vec3) -> Vec3;
}

impl NormalizeOr for Vec3 {
    fn normalize_or(self, fallback: Vec3) -> Self {
        let len_sq = self.length_squared();
        if len_sq > CENTER_INSIDE_EPS * CENTER_INSIDE_EPS && len_sq.is_finite() {
            self / len_sq.sqrt()
        } else {
            fallback
        }
    }
}

// ───────────────────────── 窄相单元测试 ─────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use gvpe_math::Quat;

    fn handles() -> (BodyHandle, BodyHandle) {
        (BodyHandle::new(0, 0), BodyHandle::new(1, 0))
    }

    fn sphere(center: Vec3, radius: f32) -> Shape {
        Shape::Sphere { center, radius }
    }

    fn obb(center: Vec3, half: Vec3) -> Shape {
        Shape::Box {
            center,
            half_extents: half,
            rotation: Quat::IDENTITY,
        }
    }

    #[test]
    fn separated_sphere_sphere_returns_none() {
        let (ha, hb) = handles();
        // 间距 2.0 > 直径 1.0
        let m = narrow_phase(
            ha,
            hb,
            &sphere(Vec3::ZERO, 0.5),
            &sphere(Vec3::new(2.0, 0.0, 0.0), 0.5),
        );
        assert!(m.is_none(), "分离的球不应产出流形");
    }

    #[test]
    fn sphere_sphere_normal_is_unit_and_along_centers() {
        let (ha, hb) = handles();
        let m = narrow_phase(
            ha,
            hb,
            &sphere(Vec3::new(-0.4, 0.0, 0.0), 0.5),
            &sphere(Vec3::new(0.4, 0.0, 0.0), 0.5),
        )
        .expect("重叠的球应产出流形");
        assert_eq!(m.body_a, ha);
        assert_eq!(m.body_b, hb);
        assert_eq!(m.len(), 1);
        let p = m.points.as_slice()[0];
        assert!(
            (p.normal.length() - 1.0).abs() < 1.0e-6,
            "法向应为单位向量，实际 {}",
            p.normal.length()
        );
        assert!(
            (p.normal.x - 1.0).abs() < 1.0e-6 && p.normal.y.abs() < 1.0e-6,
            "球心沿 x 排列，法向应为 +x，实际 {:?}",
            p.normal
        );
        // 间距 0.8，直径 1.0 → 穿透 0.2
        assert!(
            (p.penetration - 0.2).abs() < 1.0e-5,
            "穿透深度应为 0.2，实际 {}",
            p.penetration
        );
    }

    #[test]
    fn sphere_sphere_is_symmetric_under_swap() {
        // 交换 A/B 只应翻转法向，重叠量与接触点必须逐位不变（对称性契约）。
        #[allow(clippy::float_cmp)]
        fn assert_exact(actual: f32, expected: f32, ctx: &str) {
            assert_eq!(actual, expected, "{ctx}");
        }

        let (ha, hb) = handles();
        let fwd = narrow_phase(
            ha,
            hb,
            &sphere(Vec3::new(-0.4, 0.0, 0.0), 0.5),
            &sphere(Vec3::new(0.4, 0.0, 0.0), 0.5),
        )
        .unwrap();
        let rev = narrow_phase(
            ha,
            hb,
            &sphere(Vec3::new(0.4, 0.0, 0.0), 0.5),
            &sphere(Vec3::new(-0.4, 0.0, 0.0), 0.5),
        )
        .unwrap();
        let fp = fwd.points.as_slice()[0];
        let rp = rev.points.as_slice()[0];
        assert_eq!(rp.normal, -fp.normal, "交换 A/B 后法向应取反");
        assert_exact(
            rp.penetration,
            fp.penetration,
            "穿透深度应对称（A/B 交换不改变重叠量）",
        );
    }

    #[test]
    fn resting_sphere_on_ground_box_is_detected() {
        let (ha, hb) = handles();
        // 盒顶面 y = 0，球心 y = 0.49 → 球底 y = -0.01，穿透 0.01
        let m = narrow_phase(
            ha,
            hb,
            &sphere(Vec3::new(0.0, 0.49, 0.0), 0.5),
            &obb(Vec3::new(0.0, -5.0, 0.0), Vec3::splat(5.0)),
        )
        .expect("贴地球应产出流形");
        let p = m.points.as_slice()[0];
        // 约定：法向沿 A→B，正冲量把 B 沿 +n 推、A 沿 -n 推。
        // 球是 A（在上）、盒是 B（在下），球要被推开 → A 沿 +y 走 → n = -y。
        assert!(
            (p.normal.y + 1.0).abs() < 1.0e-6,
            "球在 A 侧时法向 A→B 应为 -y，实际 {:?}",
            p.normal
        );
        assert!(
            (p.penetration - 0.01).abs() < 1.0e-5,
            "穿透应为 0.01，实际 {}",
            p.penetration
        );
    }

    /// 恰好相切（`dist == radius`）判为**接触**且穿透为 0。
    ///
    /// 判据是 `dist_sq > radius²` 才分离，所以相切（相等）落在接触侧。
    /// 这是有意的：相切时 `penetration = 0` → `bias = 0` → 不产生冲量，
    /// 与"分离"在动力学上等价，但产出一个零穿透流形能让 warm-start 的
    /// 接触键在擦边时保持连续，不至于每帧在"有键 / 无键"之间跳变。
    #[test]
    fn tangent_sphere_box_yields_zero_penetration() {
        let (ha, hb) = handles();
        let m = narrow_phase(
            ha,
            hb,
            &sphere(Vec3::new(0.0, 0.5, 0.0), 0.5),
            &obb(Vec3::new(0.0, -5.0, 0.0), Vec3::splat(5.0)),
        )
        .expect("相切应产出零穿透流形");
        let p = m.points.as_slice()[0];
        assert!(
            p.penetration.abs() < 1.0e-6,
            "相切时穿透应为 0，实际 {}",
            p.penetration
        );
    }

    #[test]
    fn clearly_separated_sphere_box_returns_none() {
        let (ha, hb) = handles();
        // 球底 y = 0.01，明显在盒顶面之上
        let m = narrow_phase(
            ha,
            hb,
            &sphere(Vec3::new(0.0, 0.51, 0.0), 0.5),
            &obb(Vec3::new(0.0, -5.0, 0.0), Vec3::splat(5.0)),
        );
        assert!(m.is_none(), "明确分离的球盒不应产出流形");
    }

    #[test]
    fn sphere_above_box_in_body_b_flips_normal() {
        let (ha, hb) = handles();
        // 盒是 A、球是 B —— 法向应翻转为 +y（把球沿 +n 推上去）。
        let m = narrow_phase(
            ha,
            hb,
            &obb(Vec3::new(0.0, -5.0, 0.0), Vec3::splat(5.0)),
            &sphere(Vec3::new(0.0, 0.49, 0.0), 0.5),
        )
        .expect("贴地球应产出流形");
        assert_eq!(m.body_a, ha, "A 仍是盒");
        assert_eq!(m.body_b, hb, "B 仍是球");
        let p = m.points.as_slice()[0];
        assert!(
            (p.normal.y - 1.0).abs() < 1.0e-6,
            "球在 B 侧时法向 A→B 应为 +y，实际 {:?}",
            p.normal
        );
        assert!((p.penetration - 0.01).abs() < 1.0e-5);
    }

    #[test]
    fn sphere_center_inside_box_pushes_out_along_min_axis() {
        let (ha, hb) = handles();
        // 球心在盒内部，靠近顶面（盒半高 5，球心 y = 4.9）
        let m = narrow_phase(
            ha,
            hb,
            &sphere(Vec3::new(0.0, 4.9, 0.0), 0.5),
            &obb(Vec3::ZERO, Vec3::splat(5.0)),
        )
        .expect("球心在盒内应产出流形");
        let p = m.points.as_slice()[0];
        assert!(
            (p.normal.y - 1.0).abs() < 1.0e-6,
            "球心在顶面附近应沿 +y 推出，实际 {:?}",
            p.normal
        );
        // 球心距顶面 0.1，球半径 0.5 → 穿透 0.6
        assert!(
            (p.penetration - 0.6).abs() < 1.0e-4,
            "穿透应为 0.6，实际 {}",
            p.penetration
        );
    }

    #[test]
    fn box_box_still_routes_to_multi_point_manifold() {
        let (ha, hb) = handles();
        let m = narrow_phase(
            ha,
            hb,
            &obb(Vec3::ZERO, Vec3::splat(0.5)),
            &obb(Vec3::new(0.9, 0.0, 0.0), Vec3::splat(0.5)),
        )
        .expect("重叠的盒应产出流形");
        assert!(m.len() > 1, "盒-盒应走多点裁剪，实际 {} 点", m.len());
    }

    #[test]
    fn non_finite_input_returns_none_not_panic() {
        let (ha, hb) = handles();
        assert!(narrow_phase(
            ha,
            hb,
            &sphere(Vec3::new(f32::NAN, 0.0, 0.0), 0.5),
            &sphere(Vec3::ZERO, 0.5),
        )
        .is_none());
        assert!(narrow_phase(
            ha,
            hb,
            &sphere(Vec3::ZERO, f32::NAN),
            &sphere(Vec3::ZERO, 0.5),
        )
        .is_none());
        assert!(narrow_phase(
            ha,
            hb,
            &sphere(Vec3::ZERO, 0.5),
            &obb(Vec3::new(f32::INFINITY, 0.0, 0.0), Vec3::splat(1.0)),
        )
        .is_none());
    }
}
