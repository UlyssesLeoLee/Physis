//! 窄相派发：球体组合走闭式解，其余回落到 `gvpe_collision`。
//!
//! ## 为什么需要这一层
//!
//! [`gvpe_collision::narrow_phase_manifold`] 只对 **Box × Box** 走多点裁剪，
//! 其余组合一律走 GJK + EPA（`gvpe-collision` 自己的 `KNOWN_GAPS` #1 记的
//! 就是"SAT 专路径没接进派发表"）。实测（本 crate 落地时的探针，v0.12）：
//!
//! **下表左三列是 v0.12 探针的原始记录 —— 记的是「本模块落地**前**、
//! 各组合在 `gvpe_collision::narrow_phase_manifold` 单一路径下的实测」**，
//! 原样保留以免改写历史。其中 Sphere×Sphere / Sphere×Box 两行的 ❌ 是
//! 促成 v0.12 写解析闭式解的动机，不是现状。现状见最后一列。
//!
//! | 组合 | v0.12 派发路径 | v0.12 探针实测（历史记录） | 现状（v0.21） |
//! |---|---|---|---|
//! | Box × Box | `clip_box_box_manifold` | ✅ 4 盒堆叠精确停在 `[0.4999, 1.4999, 2.4999, 3.4999]`，速度严格 0，全部进入 `Sleeping` | 不变 |
//! | Sphere × Sphere | GJK + EPA | ❌ 球心共线于 x 轴，法向却带出 y/z 分量，动能从 4 J 涨到 34 J | 已改走解析闭式解（v0.12），**本轮未复测** |
//! | Sphere × Box | GJK + EPA | ❌ 球直接穿过地面（400 帧后 y = −217） | 已改走解析闭式解（v0.12），**本轮未复测** |
//! | `ConvexHull` × Box | GJK + EPA | ❌ 穿过地面，240 帧 @ 60Hz = 4 秒后 y = **−77.811615**、接触流形全程 **0** | ✅ **v0.21 修复**：接面结构 SAT 专路径后末态 y = **0.564604**、接触流形峰值 **4**，全程 min y 与盒对照组**逐位相同**（0.395750） |
//! | `ConvexHull` × Sphere / `ConvexHull` × `ConvexHull` | GJK + EPA | （v0.12 未覆盖） | ❌ 未验证 —— 该路径的距离读数已知是坏的，见下方「仍未覆盖的组合」 |
//!
//! 球-球/球-盒的闭式解只有几行且完全精确，且 `gvpe_collision` 已经导出了
//! 所需的 OBB 工具（`as_box` / `closest_point_on_obb`）。本模块在**帧循环侧**
//! 补上这两条路径，不改动 `gvpe_collision` 的任何既有函数。
//!
//! ## `ConvexHull` × Box（v0.21 接入）
//!
//! `gvpe-collision` 的 v0.18/19/20 三个凸包原语（`convex_hull` /
//! `sat_convex_hull_box` / `manifold_convex_hull_box`）此前**零调用** ——
//! `Shape::ConvexHull` 参与的组合一律 `_ =>` 兜底到 `narrow_phase_manifold`，
//! 即 GJK + EPA，而该路径对 `ConvexHull × Box` 实测 5/5 返 `None`
//! ⇒ 凸包完全不产生接触，直接穿地。
//!
//! 本模块在派发表里给 `ConvexHull × Box`（两个方向）接上面结构 SAT 专路径，
//! 产出 ≤ 4 点流形。三个要点：
//!
//! - **占位句柄必须改写**：`manifold_convex_hull_box` 不接 body 参数，填的是
//!   占位句柄 `{0,0}` / `{1,0}`，由 [`hull_box`] 改写成真实句柄；
//! - **只有退化壳回落 GJK + EPA**：Full 壳 + SAT 判分离直接返 `None`
//!   （SAT 完备性已判决，回落只会在最热路径上白付 ~2.83 us/候选对，见
//!   [`hull_box`] 的「何时回落，何时不回落」）；
//! - **面提取在热路径上**：`convex_hull` 每对每子步重跑一次，且因为
//!   `ShapeSpec::ConvexHull` 的点云是**局部空间**、每帧被 `sync_shapes`
//!   重新投影成世界坐标，**无法跨帧缓存**。取舍见 `KNOWN_GAPS` #8。
//!
//! ## 仍未覆盖的组合
//!
//! `ConvexHull` 参与的**其余**组合（非 `Box`，例如 `ConvexHull × Sphere`、
//! `ConvexHull × ConvexHull`）仍然回落到 GJK + EPA，而该路径**实测不可信**
//! —— v0.21 已定位到 `gvpe-collision/src/narrow_phase.rs:281` 的 `do_line`
//! 把未归一化的搜索方向当距离上报（实测穿透 0.10 m 的形状报出 608.4 m），
//! 见 `gvpe-runtime` 的 `KNOWN_GAPS` #8。本模块不假装它能用：这类组合的
//! 接触结果**未验证**。**2026-10-06 修正归因**：原文把「凸包穿地」归咎于
//! 「EPA 收敛性」，实测**证伪** —— 该配置下 EPA **12 轮精确收敛**（gap = 0），
//! 返回 depth 4.75 / normal -y，而 -y 正是该几何的**全局最小平移向量**（小凸包
//! 落在大盒里，沿 -y 把大盒推出去比把凸包顶起来快得多）。EPA 语义正确，是
//! **语义本身对「静置」无用**。同一批实测确实修掉了一个真缺陷：`epa.rs` 的
//! 初始多面体曾是硬编码单位四面体（与 Minkowski 差无关），浅穿透下深度相对
//! 误差高达 65.8、法向垂直分量 0.744，已改为 GJK 终止单纯形播种并降到
//! 3.4e-6 / 0.0026。但**那不是凸包穿地的原因** —— 真因是 GJK 在点云凸包 ×
//! 盒上误报分离、接触流形恒为 0，凸包全程自由落体（v0.21 实测：240 帧 @ 60Hz
//! = 4 秒后 y = −77.811615，与 ½·9.8·16 = 78.4 的自由落体吻合，接触流形全程 0）。
//! **v0.21 已用解析 SAT 路径取代该组合的 GJK 路径**，凸包静置实测末态
//! y = 0.564604、接触流形峰值 4，与盒对照组逐位同高。
//!
//! 另注：`manifold_convex_hull_box` 给出的是**全局**最小平移向量，**不**修复
//! 静置穿透（该函数的文档已明写）。本模块只保证**产出流形**，静置稳定化是
//! 求解器约束行的事，两者都做完凸包才可能静置不穿地。 |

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
        (Shape::ConvexHull { points }, shape_b @ Shape::Box { .. }) => {
            let manifold = hull_box(body_a, body_b, points, shape_b)?;
            Some(manifold)
        }
        (shape_a @ Shape::Box { .. }, Shape::ConvexHull { points }) => {
            // 凸包在 body_b 侧：先按"凸包=A、盒=B"算，再整体翻转 A/B 与法向。
            let flipped = hull_box(body_b, body_a, points, shape_a)?;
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

/// 凸包-盒（OBB）多点接触流形。**凸包是 `body_a`、盒是 `body_b`**，法向沿 A→B
/// （与 `manifold_convex_hull_box` 的 `normal_a_to_b` 同约定）。
///
/// 走 `gvpe_collision` 的 v0.18/19/20 面结构原语：`convex_hull` 从点云提取
/// 顶点 + 朝外面 + 半空间截距，`manifold_convex_hull_box` 在其上做 SAT 选轴
/// + 支撑面裁剪，产出 ≤ 4 点流形。
///
/// ## 占位句柄必须改写
///
/// `manifold_convex_hull_box` **不接 body 参数** —— 它填的是占位句柄
/// `{0,0}` / `{1,0}`（见该函数文档）。本函数**必须**把两个句柄改写成传入的
/// 真实 [`BodyHandle`]，否则调用方拿到的流形会指向两个不存在的 body。
///
/// ## 何时回落，何时不回落
///
/// **只有退化壳（`status != Full`）才回落**到既有的
/// [`gvpe_collision::narrow_phase_manifold`]（GJK + EPA 的 argmax 隐式壳）。
/// 实测依据：3 个共线点压进盒里时面结构路径无从下手，而 GJK + EPA 返
/// `Some(1)` —— 回落是**那条配置唯一**能出接触的路径，删不得。
///
/// **Full 壳 + SAT 判分离 ⇒ 直接返 `None`，不回落。** 这条是 v0.21 的
/// 收敛项（此前一律回落）：SAT 候选轴的完备性已被 `tests_v019` 的稠密
/// oracle 判决，`Separated` 是权威判决；而回落要付出 `convex_hull` 的
/// ~2.83 us（release 实测）加一次 `points.to_vec()` 分配，**且**买回的是一个
/// 距离被放大 `|ab|²` 的 GJK 判决。宽相筛出的候选对里**不相切的占多数**，
/// 这笔开销原本落在最热的路径上。
///
/// 行为变更的代价边界：`Full` 壳在 4 组配置（`cube_inside` / `tetra_thin` /
/// `tetra_inside` / `cube_big_over`）下 GJK + EPA **全部返 `None`**，故这次收敛
/// 不改变任何一条既有观测行为；`degenerate_hull_falls_back_to_gjk_epa_manifold`
/// 守护退化壳回落仍然有效。
#[must_use]
fn hull_box(
    body_a: BodyHandle,
    body_b: BodyHandle,
    points: &[Vec3],
    box_shape: &Shape,
) -> Option<ContactManifold> {
    // 非有限点云：`convex_hull` 会整体放弃（`Degenerate(NonFiniteInput)`），
    // 但先挡掉，省掉一次面提取，也保证"含非有限输入 ⇒ None"的契约不受
    // 回落路径影响。
    if points.iter().any(|p| !is_finite(*p)) {
        return None;
    }
    let obb = gvpe_collision::as_box(box_shape)?;
    let hull = gvpe_collision::convex_hull(points);
    if hull.status != gvpe_collision::HullStatus::Full {
        // 退化壳：面结构不可信，**回落是这条路径唯一能出接触的场合**
        // （实测：3 个共线点压进盒里，GJK + EPA 的 argmax 隐式壳返 `Some(1)`，
        // 而面结构路径无从下手）。详见函数文档「何时回落」。
        let hull_shape = Shape::ConvexHull {
            points: points.to_vec(),
        };
        return gvpe_collision::narrow_phase_manifold(body_a, body_b, &hull_shape, box_shape);
    }
    // Full 壳：SAT 判分离时**直接**返 `None`，**不**回落 GJK + EPA。
    //
    // 依据（v0.21 实测，非推断）：
    // - `sat_convex_hull_box` 的候选轴完备性已由 `tests_v019::
    //   sat_axis_set_is_complete_vs_dense_directions`（40,000 方向两阶段精修
    //   oracle）判决：`candidate_above_sampled == 0`、稠密 argmax 与候选轴
    //   夹角实测 < 2.0°。⇒ `Separated` 是**权威**判决，不是启发式。
    // - 面提取是**内近似**，但顶点误差只有 `REL_EPS = 1e-6 · scale`
    //   （`hull.rs`）—— 判分离漏掉的「薄片」在这个量级，不是厘米级。
    // - Full 壳在 4 组配置下 GJK + EPA **全部返 `None`** ⇒ 回落从未救过
    //   Full 壳；保留它只是让**多数不相切的候选对**白付 `convex_hull` 的
    //   ~2.83 us（release 实测）加一次 `points.to_vec()` 分配。
    // - 而 GJK 的距离本就不可信：`do_line` 的 `cross.cross(ab)` 从未归一化
    //   （`gvpe-collision/src/narrow_phase.rs:281`），上报的 `distance` 被
    //   `|ab|²` 放大 —— 实测两个穿透 0.10 m 的形状报出 608.4 m（见
    //   `gvpe-runtime` 的 `KNOWN_GAPS` #9）。**方向是对的，量是坏的**。
    let mut manifold = gvpe_collision::manifold_convex_hull_box(&hull, &obb)?;
    // 改写占位句柄 → 真实句柄（v0.21 接入的核心断言之一）。
    manifold.body_a = body_a;
    manifold.body_b = body_b;
    Some(manifold)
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

    // ───────────────── v0.21：ConvexHull × Box 派发接入 ─────────────────

    /// 长方体 8 顶点的世界坐标点云（逐位 `center ± half_i`）。
    ///
    /// 轴对齐，因此喂给 `convex_hull` 得到的壳**几何上就是同参数 OBB** ——
    /// 这是 `gvpe-collision::manifold_convex_hull_box` 文档里"喂立方体 8 顶点
    /// 得到的凸包与 `clip_box_box_manifold` 逐位相同"那条契约的前提。
    fn hull_points(center: Vec3, half: Vec3) -> Vec<Vec3> {
        let mut out = Vec::with_capacity(8);
        for sx in [-1.0_f32, 1.0] {
            for sy in [-1.0_f32, 1.0] {
                for sz in [-1.0_f32, 1.0] {
                    out.push(center + Vec3::new(sx * half.x, sy * half.y, sz * half.z));
                }
            }
        }
        out
    }

    fn hull_shape(center: Vec3, half: Vec3) -> Shape {
        Shape::ConvexHull {
            points: hull_points(center, half),
        }
    }

    /// 逐位比较两个流形（句柄 + 每个接触点的全部浮点字段）。
    fn assert_manifold_bitwise_eq(actual: &ContactManifold, expected: &ContactManifold, ctx: &str) {
        assert_eq!(actual.body_a, expected.body_a, "{ctx}: body_a 不符");
        assert_eq!(actual.body_b, expected.body_b, "{ctx}: body_b 不符");
        assert_eq!(actual.len(), expected.len(), "{ctx}: 接触点数不符");
        for (i, (a, e)) in actual
            .points
            .as_slice()
            .iter()
            .zip(expected.points.as_slice())
            .enumerate()
        {
            assert_eq!(
                a.position.x.to_bits(),
                e.position.x.to_bits(),
                "{ctx}[{i}]: position.x 不符"
            );
            assert_eq!(
                a.position.y.to_bits(),
                e.position.y.to_bits(),
                "{ctx}[{i}]: position.y 不符"
            );
            assert_eq!(
                a.position.z.to_bits(),
                e.position.z.to_bits(),
                "{ctx}[{i}]: position.z 不符"
            );
            assert_eq!(
                a.normal.x.to_bits(),
                e.normal.x.to_bits(),
                "{ctx}[{i}]: normal.x 不符"
            );
            assert_eq!(
                a.normal.y.to_bits(),
                e.normal.y.to_bits(),
                "{ctx}[{i}]: normal.y 不符"
            );
            assert_eq!(
                a.normal.z.to_bits(),
                e.normal.z.to_bits(),
                "{ctx}[{i}]: normal.z 不符"
            );
            assert_eq!(
                a.penetration.to_bits(),
                e.penetration.to_bits(),
                "{ctx}[{i}]: penetration 不符"
            );
        }
    }

    /// 流形里不应出现非有限浮点（退化输入的"不 panic 且不产出垃圾"契约）。
    fn assert_manifold_all_finite(m: &ContactManifold, ctx: &str) {
        assert!(!m.is_empty(), "{ctx}: 不应产出 0 点流形");
        for (i, p) in m.points.as_slice().iter().enumerate() {
            assert!(
                is_finite(p.position) && is_finite(p.normal) && p.penetration.is_finite(),
                "{ctx}[{i}]: 非有限接触点 {:?} pen={}",
                p.position,
                p.penetration
            );
        }
    }

    /// 核心断言：`manifold_convex_hull_box` 填的是**占位句柄** `{0,0}` / `{1,0}`，
    /// 派发层必须把它们改写成传入的真实 [`BodyHandle`]。
    #[test]
    fn hull_box_rewrites_placeholder_body_handles() {
        let ha = BodyHandle::new(7, 0);
        let hb = BodyHandle::new(9, 0);
        // 立方体凸包半尺寸 0.5 居中原点（y ∈ [-0.5, 0.5]）；地面盒顶面 y = 0 ⇒ 沿 y 重叠 0.5。
        let hull = hull_shape(Vec3::ZERO, Vec3::splat(0.5));
        let ground = obb(Vec3::new(0.0, -5.0, 0.0), Vec3::splat(5.0));
        let m = narrow_phase(ha, hb, &hull, &ground).expect("重叠的凸包-盒应产出流形");
        assert_eq!(m.body_a, ha, "body_a 应改写成 {ha:?}，实际 {:?}", m.body_a);
        assert_eq!(m.body_b, hb, "body_b 应改写成 {hb:?}，实际 {:?}", m.body_b);
        // 反向断言：不得残留任一占位句柄。
        assert_ne!(
            m.body_a,
            BodyHandle::new(0, 0),
            "body_a 仍是占位句柄 {{0,0}} —— 占位句柄未被改写"
        );
        assert_ne!(
            m.body_b,
            BodyHandle::new(1, 0),
            "body_b 仍是占位句柄 {{1,0}} —— 占位句柄未被改写"
        );
        assert_manifold_all_finite(&m, "凸包×盒");

        // Box × ConvexHull 方向：`flip()` 交换句柄后仍须还原成 (ha, hb)。
        let rev = narrow_phase(ha, hb, &ground, &hull).expect("盒×凸包应产出流形");
        assert_eq!(rev.body_a, ha, "翻转后 body_a 应仍是 {ha:?}");
        assert_eq!(rev.body_b, hb, "翻转后 body_b 应仍是 {hb:?}");
    }

    /// A/B 交换对称性：接触点数不变，法向逐位取反，位置 / 穿透深度逐位不变。
    #[test]
    fn hull_box_swap_flips_normal_bitwise() {
        let ha = BodyHandle::new(7, 0);
        let hb = BodyHandle::new(9, 0);
        let hull = hull_shape(Vec3::ZERO, Vec3::splat(0.5));
        let ground = obb(Vec3::new(0.0, -5.0, 0.0), Vec3::splat(5.0));
        let fwd = narrow_phase(ha, hb, &hull, &ground).expect("凸包×盒应产出流形");
        let rev = narrow_phase(ha, hb, &ground, &hull).expect("盒×凸包应产出流形");
        // > 1 点才说明走的是多点 SAT 裁剪而非 GJK + EPA 单点回落。
        assert!(
            fwd.len() > 1,
            "凸包×盒应走多点 SAT 裁剪，实际 {} 点（回落路径只会给 1 点）",
            fwd.len()
        );
        assert_eq!(fwd.len(), rev.len(), "A/B 交换不应改变接触点数");
        for i in 0..fwd.len() {
            let a = fwd.points.as_slice()[i];
            let b = rev.points.as_slice()[i];
            assert_eq!(
                b.normal.x.to_bits(),
                (-a.normal.x).to_bits(),
                "[{i}] 交换后 normal.x 应逐位取反"
            );
            assert_eq!(
                b.normal.y.to_bits(),
                (-a.normal.y).to_bits(),
                "[{i}] 交换后 normal.y 应逐位取反"
            );
            assert_eq!(
                b.normal.z.to_bits(),
                (-a.normal.z).to_bits(),
                "[{i}] 交换后 normal.z 应逐位取反"
            );
            // 位置与穿透深度是 A/B 无关量，必须逐位不变。
            assert_eq!(
                b.position.x.to_bits(),
                a.position.x.to_bits(),
                "[{i}] 交换后 position.x 应逐位不变"
            );
            assert_eq!(
                b.position.z.to_bits(),
                a.position.z.to_bits(),
                "[{i}] 交换后 position.z 应逐位不变"
            );
            assert_eq!(
                b.penetration.to_bits(),
                a.penetration.to_bits(),
                "[{i}] 交换后 penetration 应逐位不变"
            );
        }
    }

    /// 明确分离 ⇒ `None`（两个方向都要）。
    #[test]
    fn clearly_separated_hull_box_returns_none() {
        let ha = BodyHandle::new(7, 0);
        let hb = BodyHandle::new(9, 0);
        // 凸包底面 y = 9.5，地面盒顶面 y = 0 ⇒ 间隙 9.5。
        let hull = hull_shape(Vec3::new(0.0, 10.0, 0.0), Vec3::splat(0.5));
        let ground = obb(Vec3::new(0.0, -5.0, 0.0), Vec3::splat(5.0));
        assert!(
            narrow_phase(ha, hb, &hull, &ground).is_none(),
            "明确分离的凸包×盒不应产出流形"
        );
        assert!(
            narrow_phase(ha, hb, &ground, &hull).is_none(),
            "明确分离的盒×凸包不应产出流形"
        );
    }

    /// 退化点云**不得 panic**：共线 / 单点 / 共面 / 空点云四条都要走通。
    #[test]
    fn degenerate_hull_point_cloud_does_not_panic() {
        let ha = BodyHandle::new(7, 0);
        let hb = BodyHandle::new(9, 0);
        let ground = obb(Vec3::new(0.0, -5.0, 0.0), Vec3::splat(5.0));
        let cases: [(&str, Vec<Vec3>); 4] = [
            (
                "3 个共线点",
                vec![
                    Vec3::new(0.0, -1.0, 0.0),
                    Vec3::new(0.0, 0.0, 0.0),
                    Vec3::new(0.0, 1.0, 0.0),
                ],
            ),
            ("单点", vec![Vec3::ZERO]),
            (
                "共面四边形",
                vec![
                    Vec3::new(-1.0, 0.0, -1.0),
                    Vec3::new(1.0, 0.0, -1.0),
                    Vec3::new(1.0, 0.0, 1.0),
                    Vec3::new(-1.0, 0.0, 1.0),
                ],
            ),
            ("空点云", Vec::new()),
        ];
        for (name, points) in cases {
            let hull = Shape::ConvexHull {
                points: points.clone(),
            };
            let status = gvpe_collision::convex_hull(&points).status;
            assert_ne!(
                status,
                gvpe_collision::HullStatus::Full,
                "{name} 应当被判为退化壳（用例前提失效）"
            );
            // 不 panic 是本测试的主断言；若返流形则必须是有限值。
            if let Some(m) = narrow_phase(ha, hb, &hull, &ground) {
                assert_manifold_all_finite(&m, name);
            }
            if let Some(m) = narrow_phase(ha, hb, &ground, &hull) {
                assert_manifold_all_finite(&m, name);
            }
        }
    }

    /// 非有限点云 ⇒ `None`，不 panic（两个方向）。
    #[test]
    fn non_finite_hull_points_return_none_not_panic() {
        let ha = BodyHandle::new(7, 0);
        let hb = BodyHandle::new(9, 0);
        let ground = obb(Vec3::new(0.0, -5.0, 0.0), Vec3::splat(5.0));
        let mut nan_points = hull_points(Vec3::ZERO, Vec3::splat(0.5));
        nan_points[3] = Vec3::new(f32::NAN, 0.0, 0.0);
        let nan_hull = Shape::ConvexHull {
            points: nan_points.clone(),
        };
        assert!(
            narrow_phase(ha, hb, &nan_hull, &ground).is_none(),
            "含 NaN 的凸包点云应返 None"
        );
        assert!(
            narrow_phase(ha, hb, &ground, &nan_hull).is_none(),
            "含 NaN 的凸包点云（盒在前）应返 None"
        );

        let mut inf_points = hull_points(Vec3::ZERO, Vec3::splat(0.5));
        inf_points[0].y = f32::INFINITY;
        let inf_hull = Shape::ConvexHull { points: inf_points };
        assert!(
            narrow_phase(ha, hb, &inf_hull, &ground).is_none(),
            "含 +Inf 的凸包点云应返 None"
        );
        // 非有限盒同样走 `as_box` ⇒ None。
        assert!(
            narrow_phase(
                ha,
                hb,
                &obb(Vec3::new(0.0, -5.0, f32::INFINITY), Vec3::splat(5.0)),
                &hull_shape(Vec3::ZERO, Vec3::splat(0.5)),
            )
            .is_none(),
            "含 +Inf 的盒应返 None"
        );
    }

    /// 退化壳的**回落有效性实证**：GJK + EPA 对退化凸包仍能出单点流形，
    /// 面结构 SAT 路径不能 ⇒ 删掉回落分支这里就会从 `Some` 退化成 `None`。
    ///
    /// 这是回归保护：无条件替换会让原本能出流形的配置退化。
    #[test]
    fn degenerate_hull_falls_back_to_gjk_epa_manifold() {
        let ha = BodyHandle::new(7, 0);
        let hb = BodyHandle::new(9, 0);
        let ground = obb(Vec3::new(0.0, -5.0, 0.0), Vec3::splat(5.0));
        // 3 个共线点：去重后 < 4 ⇒ `Degenerate(TooFewPoints)`，面结构不可用。
        let collinear = vec![
            Vec3::new(0.0, -1.0, 0.0),
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ];
        let hull = Shape::ConvexHull {
            points: collinear.clone(),
        };
        // 用例前提：面结构路径确实不可用（否则本测试测的就不是回落）。
        assert_ne!(
            gvpe_collision::convex_hull(&collinear).status,
            gvpe_collision::HullStatus::Full,
            "3 个共线点应当被判为退化壳（用例前提失效）"
        );
        // 回落目标：既有 GJK + EPA 路径对该配置确实产出单点流形。
        let expected = gvpe_collision::narrow_phase_manifold(ha, hb, &hull, &ground)
            .expect("GJK + EPA 对退化凸包×盒应产出单点流形（回落路径的前提）");
        assert_eq!(expected.len(), 1, "GJK + EPA 产出的是单点流形");
        let actual = narrow_phase(ha, hb, &hull, &ground)
            .expect("退化点云必须回落到 GJK + EPA，而不是退化成 None");
        assert_manifold_bitwise_eq(&actual, &expected, "退化点云回落结果");
        // 交换方向同样回落：句柄回到 (ha, hb)，法向逐位取反。
        let rev = narrow_phase(ha, hb, &ground, &hull)
            .expect("盒×退化凸包同样必须回落，而不是退化成 None");
        assert_eq!(rev.len(), actual.len(), "回落流形的点数应对称");
        for i in 0..actual.len() {
            assert_eq!(
                rev.points.as_slice()[i].normal.y.to_bits(),
                (-actual.points.as_slice()[i].normal.y).to_bits(),
                "[{i}] 回落流形交换后法向应逐位取反"
            );
        }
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
