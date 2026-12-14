//! **真实 CI 回归固化**：GJK 退化四面体误判相交 + EPA 种子过严（2026-12-13）。
//!
//! ## 来源
//!
//! GitHub Actions run **49173299479**（`dev` @ `bdd4ffd`）在 Linux runner 上由
//! `sat_gjk_differential_proptest` 抓到两个失败（proptest 报出的 **minimal failing
//! input**，即 shrink 后的最小反例）：
//!
//! | job | 失败模式 |
//! |---|---|
//! | `Full CI (main / dev)` | `GJK 判重叠但 EPA 未产出穿透信息` |
//! | `Cross-Platform Build (ubuntu-22.04-arm)` | `SAT 与 GJK 结论分叉`（SAT 分离 `0.1319` vs GJK 相交） |
//!
//! 本地 Windows 256 cases 全绿纯属种子运气 —— 用这两个最小输入可**确定性复现**。
//!
//! ## 两个缺陷
//!
//! 1. **GJK 退化四面体误判相交**（`narrow_phase::reduce_simplex`）：四点共面时
//!    对顶点也在该平面上，`origin_outside_of_plane` 的 `sign_d ≈ 0`，四个面一致判
//!    「原点不外排」⇒ 误报 `Intersect`。实测 `|6V| / (|e1||e2||e3|) = 1.87e-10`。
//! 2. **EPA 种子过严**（`epa::contains_origin_strict`）：余量 `tol = 1e-4 × scale`
//!    在浅穿透下无法满足（实测原点距 face 0 仅 `2.48e-4 < tol ≈ 3.5e-4`），
//!    导致所有候选种子被判非法 ⇒ `epa` 返回 `None`。
//!
//! ## 本文件为什么带独立真值判定
//!
//! 判「谁对」不能靠库自己的两条路径互相投票。本文件实现**不依赖 `sat_*` / `gjk` /
//! `epa`** 的暴力分离轴判定：候选轴 = 盒 3 轴 ∪ 凸包面法向 ∪（凸包边 × 盒轴），
//! 逐轴用解析投影算区间间隙。`max gap > 0` ⇒ 分离（该 gap 是分离距离的**下界**，
//! 且候选轴集对「凸包 × 盒」是完备的）；否则重叠。
//!
//! 断言因此是**三方一致**：独立暴力 ⇔ SAT ⇔ GJK（+ EPA），而不是两两一致。

#![allow(clippy::many_single_char_names)]
#![allow(clippy::doc_markdown)]

use gvpe_collision::{
    convex_hull, epa, gjk, sat_convex_hull_box, GjkResult, HullStatus, Obb, SatResult, Shape,
};
use gvpe_math::{Quat, Vec3};

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// 盒在轴 `n`（须归一）上的解析投影区间 `(min, max)`。
fn box_extents(center: Vec3, axes: &[Vec3; 3], half: Vec3, n: Vec3) -> (f32, f32) {
    let c = center.dot(n);
    let rx = half.x * axes[0].dot(n).abs();
    let ry = half.y * axes[1].dot(n).abs();
    let rz = half.z * axes[2].dot(n).abs();
    let r = rx + ry + rz;
    (c - r, c + r)
}

/// 点集在轴 `n` 上的投影区间。
fn pts_extents(pts: &[Vec3], n: Vec3) -> (f32, f32) {
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for p in pts {
        let d = p.dot(n);
        lo = lo.min(d);
        hi = hi.max(d);
    }
    (lo, hi)
}

/// 沿轴 `n` 的区间间隙（负数 = 重叠深度）。
fn axis_gap(pts: &[Vec3], center: Vec3, axes: &[Vec3; 3], half: Vec3, n: Vec3) -> f32 {
    let len = n.length();
    if len < 1e-12 {
        return f32::NEG_INFINITY;
    }
    let n = n / len;
    let (alo, ahi) = pts_extents(pts, n);
    let (blo, bhi) = box_extents(center, axes, half, n);
    (blo - ahi).max(alo - bhi)
}

/// 独立暴力判定：返回 `max gap`（`> 0` ⇒ 分离）。
fn brute_force_max_gap(
    pts: &[Vec3],
    face_normals: &[Vec3],
    edges: &[Vec3],
    center: Vec3,
    axes: &[Vec3; 3],
    half: Vec3,
) -> f32 {
    let mut best = f32::NEG_INFINITY;
    for ax in axes {
        best = best.max(axis_gap(pts, center, axes, half, *ax));
    }
    for n in face_normals {
        best = best.max(axis_gap(pts, center, axes, half, *n));
    }
    for e in edges {
        for ax in axes {
            best = best.max(axis_gap(pts, center, axes, half, e.cross(*ax)));
        }
    }
    best
}

/// 从凸包面结构收集面法向与去重边方向。
fn hull_axes(hull: &gvpe_collision::ConvexHull) -> (Vec<Vec3>, Vec<Vec3>) {
    let normals: Vec<Vec3> = hull.faces.iter().map(|f| f.normal).collect();
    let mut edges: Vec<Vec3> = Vec::new();
    for f in &hull.faces {
        let p = [
            hull.vertices[f.indices[0]],
            hull.vertices[f.indices[1]],
            hull.vertices[f.indices[2]],
        ];
        for i in 0..3 {
            let e = p[(i + 1) % 3] - p[i];
            if e.length() > 1e-9 && !edges.iter().any(|x: &Vec3| (*x - e).length() < 1e-9) {
                edges.push(e);
            }
        }
    }
    (normals, edges)
}

struct Fixture {
    cloud: Vec<Vec3>,
    center: Vec3,
    half: Vec3,
    rot: Quat,
}

/// 三方一致性断言：独立暴力 ⇔ SAT ⇔ GJK（+ EPA）。
fn assert_three_way_agree(name: &str, fx: &Fixture) {
    let hull = convex_hull(&fx.cloud);
    assert_eq!(
        hull.status,
        HullStatus::Full,
        "{name}: 凸包应非退化（`ConvexHull::vertices` 原样保留重复点，重复点不算退化）"
    );

    let axes = [
        fx.rot.rotate_vec3(Vec3::X),
        fx.rot.rotate_vec3(Vec3::Y),
        fx.rot.rotate_vec3(Vec3::Z),
    ];
    let (normals, edges) = hull_axes(&hull);
    let truth = brute_force_max_gap(&hull.vertices, &normals, &edges, fx.center, &axes, fx.half);

    let obb = Obb {
        center: fx.center,
        axes,
        half: [fx.half.x, fx.half.y, fx.half.z],
    };
    let sat = sat_convex_hull_box(&hull, &obb).expect("SAT 专路应支持该组合");

    let shape_a = Shape::ConvexHull {
        points: fx.cloud.clone(),
    };
    let shape_b = Shape::Box {
        center: fx.center,
        half_extents: fx.half,
        rotation: fx.rot,
    };
    let g = gjk(&shape_a, &shape_b);

    if truth > 0.0 {
        // 独立判定：分离。
        let SatResult::Separated { distance, .. } = sat else {
            panic!("{name}: 独立判定分离（gap = {truth}），但 SAT = {sat:?}");
        };
        assert!(
            (distance - truth).abs() <= 1e-5,
            "{name}: SAT 分离距离 {distance} 与独立暴力 {truth} 不一致"
        );
        let GjkResult::Separated {
            distance: g_dist, ..
        } = g
        else {
            panic!("{name}: 独立判定分离（gap = {truth}），但 GJK = {g:?} —— 退化四面体误判相交");
        };
        assert!(
            (g_dist - truth).abs() <= 1e-5,
            "{name}: GJK 分离距离 {g_dist} 与独立暴力 {truth} 不一致"
        );
    } else {
        // 独立判定：重叠。
        let SatResult::Overlapping { penetration, .. } = sat else {
            panic!("{name}: 独立判定重叠（gap = {truth}），但 SAT = {sat:?}");
        };
        assert!(
            (penetration + truth).abs() <= 1e-5,
            "{name}: SAT 穿透深度 {penetration} 与独立暴力 {truth} 不一致"
        );
        assert!(
            matches!(g, GjkResult::Intersect),
            "{name}: 独立判定重叠，但 GJK = {g:?}"
        );
        // EPA 必须产出穿透信息（浅穿透是本回归的核心）。
        let info = epa(&shape_a, &shape_b)
            .unwrap_or_else(|| panic!("{name}: GJK 判重叠但 EPA 未产出穿透信息"));
        assert!(
            info.penetration.is_finite() && info.penetration > 0.0,
            "{name}: EPA 穿透深度必须有限且为正，实测 {}",
            info.penetration
        );
        assert!(
            (info.penetration - penetration).abs() <= 1e-5,
            "{name}: EPA 穿透深度 {} 与 SAT {penetration} 不一致",
            info.penetration
        );
        let n_len = info.normal_a_to_b.length();
        assert!(
            (n_len - 1.0).abs() <= 1e-3,
            "{name}: EPA 法向必须为单位长度，实测 {n_len}"
        );
    }
}

/// run 49173299479 / `Full CI (main / dev)`：GJK 判重叠但 EPA 返回 `None`。
///
/// 真值：重叠，穿透 `0.05550611`。根因是 EPA 种子余量要求在浅穿透下无法满足。
#[test]
fn ci_49173299479_epa_returns_none_on_shallow_penetration() {
    let fx = Fixture {
        cloud: vec![
            v(1.484_317_7, -0.341_176_03, -1.310_816_8),
            v(-0.772_372_36, -0.915_316_9, -0.008_493_043),
            v(0.0, 0.0, 0.0),
            v(0.0, 0.0, 0.0),
            v(0.0, 0.0, 0.0),
            v(0.0, 0.0, 0.0),
            v(0.0, 0.0, 0.0),
            v(0.0, -0.544_811_8, 0.0),
        ],
        center: v(-0.228_711_34, -1.533_337_1, -0.774_941_56),
        half: v(0.557_050_8, 0.432_262_5, 0.812_887_9),
        rot: Quat {
            x: -0.429_665_48,
            y: -0.343_022_4,
            z: -0.277_448_65,
            w: 0.787_874_04,
        },
    };
    assert_three_way_agree("ci_49173299479_epa_none", &fx);
}

/// run 49173299479 / `ubuntu-22.04-arm`：SAT 判分离 `0.1319`、GJK 判相交。
///
/// 真值：分离 `0.13188404`。根因是 GJK 终止单纯形四点共面，
/// `origin_outside_of_plane` 四个面一致判「不外排」⇒ 误报相交。
#[test]
fn ci_49173299479_coplanar_simplex_false_intersect() {
    let fx = Fixture {
        cloud: vec![
            v(-0.952_900_23, -1.267_718_4, 0.761_454_46),
            v(0.0, 0.0, 0.0),
            v(0.0, 0.0, 0.0),
            v(1.394_245_7, 0.0, 0.0),
            v(0.895_882_25, 0.794_584_8, 0.835_647_05),
            v(0.0, 0.0, 0.0),
            v(0.0, 0.0, 0.0),
            v(0.0, 0.0, 0.0),
        ],
        center: v(-0.362_016_08, -1.128_579_6, 1.566_176_3),
        half: v(0.476_737_05, 0.541_072_1, 0.747_135_4),
        rot: Quat {
            x: 0.764_540_4,
            y: 0.0,
            z: 0.530_010_16,
            w: 0.366_834_04,
        },
    };
    assert_three_way_agree("ci_49173299479_coplanar", &fx);
}
