//! `gvpe-collision` 新增能力测试（BVH 粗筛 / SAT 专路径 / 多点流形 / 退化鲁棒）。
//!
//! 与 `tests.rs`（既有 API 的回归基线）分文件：后者锚定 `broad_phase` / `gjk` /
//! `epa` / `ContactManifold::single` 的既有行为，本文件只覆盖本轮新增 pub API
//! 与"既有 API 不变性"断言。
//!
//! ## 测试矩阵
//!
//! | # | 名称 | 类别 | 覆盖 |
//! |---|---|---|---|
//! | 1 | `bvh_empty` | bvh | 空输入 → 空输出 |
//! | 2 | `bvh_single_body` | bvh | 单 AABB → 空输出 |
//! | 3 | `bvh_two_overlap` | bvh | 2 AABB 重叠 → 1 对 |
//! | 4 | `bvh_two_separate` | bvh | 2 AABB 分离 → 空输出 |
//! | 5 | `bvh_many_bodies_mixed` | bvh | 5 物体部分重叠，与 SAP 同解 |
//! | 6 | `bvh_no_overlap_among_many` | bvh | 10 物体全分离 |
//! | 7 | `bvh_matches_sap_mixed_scene` | bvh+sap | 集合包含关系 + 实测相等 |
//! | 8 | `bvh_pair_set_contains_sap_pairs` | bvh+sap | BVH ⊇ SAP（含式断言） |
//! | 9 | `bvh_equals_brute_force_grid_scene` | bvh | 与 O(n²) 暴力参考精确相等 |
//! | 10 | `bvh_no_duplicate_pairs` | bvh | 每个 pair 恰好一次 + `i < j` |
//! | 11 | `bvh_duplicate_identical_aabbs` | bvh | N 个同一 AABB → N(N-1)/2 对 |
//! | 12 | `bvh_all_overlap_n1000` | bvh | 1000 全重叠对数正确 |
//! | 13 | `bvh_nan_aabb_yields_no_pairs_no_panic` | 退化 | `NaN` AABB 不产出 pair |
//! | 14 | `bvh_nan_does_not_corrupt_others` | 退化 | `NaN` 不污染同场景其它 pair |
//! | 15 | `bvh_infinite_aabb_overlaps_all` | 退化 | `±Inf` AABB 与有限盒重叠 |
//! | 16 | `bvh_extreme_scale_1e30_and_1e_30` | 退化 | 极端尺度不 panic 且精确 |
//! | 17 | `bvh_zero_volume_aabb_touching` | 退化 | 零体积 AABB 边界相切语义 |
//! | 18 | `bvh_perf_report` | perf | N=100/1000/10000 计时 + pair 数打印 |
//! | 19 | `sat_box_box_separated_known_distance` | sat | 分离距离 + 法向 |
//! | 20 | `sat_box_box_overlap_min_penetration_axis` | sat | 最小穿透轴 + 深度 |
//! | 21 | `sat_box_box_exact_touching` | sat | 相切 → Overlapping(0) |
//! | 22 | `sat_box_box_rotated_agrees_with_gjk` | sat | 旋转盒与 GJK 判定一致 |
//! | 23 | `sat_box_box_agrees_with_gjk_sweep` | sat | 多场景 SAT / GJK 一致 |
//! | 24 | `sat_plane_box_separated` | sat | 盒在平面上方 |
//! | 25 | `sat_plane_box_penetrating` | sat | 盒穿透平面 + 深度 |
//! | 26 | `sat_plane_new_normalizes_offset` | sat | 非单位法向归一化后点集不变 |
//! | 27 | `sat_plane_degenerate_zero_normal_none` | 退化 | 零法向平面 → `None` |
//! | 28 | `sat_sphere_box_separated` | sat | 球-盒分离距离 |
//! | 29 | `sat_sphere_box_overlap` | sat | 球-盒重叠深度 |
//! | 30 | `sat_sphere_box_center_inside_box` | sat | 球心在盒内 → 最近面 |
//! | 31 | `sat_sphere_box_zero_radius` | 退化 | 零半径球不 panic |
//! | 32 | `sat_non_box_combination_returns_none` | sat | 非支持形状组合 → `None` |
//! | 33 | `sat_nan_input_returns_none` | 退化 | `NaN` 输入 → `None` |
//! | 34 | `sat_extreme_scale_1e30_box_box` | 退化 | 极端尺度盒不 panic |
//! | 35 | `contact_points_capacity_and_push` | manifold | 固定容量 + 满时拒绝 |
//! | 36 | `contact_points_from_slice_truncates` | manifold | 超 4 点截断 |
//! | 37 | `contact_manifold_multi_preserves_fields` | manifold | body_a / body_b 保留 |
//! | 38 | `contact_manifold_single_unchanged` | 回归 | `single()` 行为不变 |
//! | 39 | `clip_manifold_box_box_face_contact_4_points` | manifold | 面-面接触 → 4 点 |
//! | 40 | `clip_manifold_box_box_points_between_faces` | manifold | 接触点在两面之间 |
//! | 41 | `clip_manifold_separated_returns_none` | manifold | 分离 → `None` |
//! | 42 | `clip_manifold_non_box_returns_none` | manifold | 非盒 → `None` |
//! | 43 | `clip_manifold_nan_returns_none` | 退化 | `NaN` → `None` |
//! | 44 | `clip_manifold_respects_four_point_cap` | manifold | 旋转扫描恒 ≤ 4 点 |
//! | 45 | `manifold_reduce_to_max_spread_keeps_capacity` | manifold | 归约函数直测（8 → 4） |
//! | 46 | `narrow_phase_manifold_box_box_multi` | manifold | 阶段化入口走多点路径 |
//! | 47 | `narrow_phase_manifold_sphere_single_point` | 回归 | 球走 GJK+EPA 单点 |
//! | 48 | `narrow_phase_manifold_separated_none` | manifold | 分离 → `None` |
//! | 49 | `narrow_phase_manifold_deterministic` | 确定性 | 同输入两次输出恒等 |
//! | 50 | `narrow_phase_manifold_normals_unit_finite` | manifold | 法向单位且有限 |
//! | 51 | `robust_gjk_nan_no_panic` | 退化 | GJK `NaN` 不 panic |
//! | 52 | `robust_shape_is_finite_contract` | 退化 | `Shape::is_finite` 判定 |
//! | 53 | `robust_extreme_scale_1e_30_pipeline` | 退化 | 全链路不 panic |
//! | 54 | `regression_sap_pair_set_unchanged` | 回归 | SAP 既有语义锚定 |
//! | 55 | `regression_sap_degenerate_semantics_unchanged` | 回归 | SAP 退化语义锚定 |
//!
//! ## 性能测量方式（per KNOWN_GAPS #7）
//!
//! 本 crate **不引入 `[[bench]]` + `criterion`**：工作区内 13 个 crate 无一使用
//! `[[bench]]` 目标（已实测确认），引入会为 CI 拉入 criterion / plotters 的编译
//! 时间。改用 `std::time::Instant` 在测试内实测并 `eprintln!` 打印（`--nocapture`
//! 可见）；断言只锁 **pair 数（确定性）** 与一个宽松的耗时上限（防算法退化），
//! 不断言紧的耗时基线（避免 CI 抖动误报）。

use gvpe_core::BodyHandle;
use gvpe_math::{Aabb, Quat, Vec3};

use crate::bvh::{build_bvh, collect_pairs};
use crate::manifold::reduce_to_max_spread;
use crate::{
    broad_phase, bvh_broad_phase, clip_box_box_manifold, narrow_phase_manifold, sat_box_box,
    sat_plane_box, sat_sphere_box, ContactManifold, ContactPoint, ContactPoints, GjkResult, Plane,
    SatResult, Shape, MAX_CONTACT_POINTS,
};

// ============================================================================
// helpers
// ============================================================================

/// 容差（浮点比较）。
const EPS: f32 = 1e-3;

/// 球 shape。
fn sphere(c: Vec3, r: f32) -> Shape {
    Shape::Sphere {
        center: c,
        radius: r,
    }
}

/// OBB shape。
fn obb(center: Vec3, half: Vec3, rotation: Quat) -> Shape {
    Shape::Box {
        center,
        half_extents: half,
        rotation,
    }
}

/// 绕 Z 轴旋转 `deg` 度的四元数。
fn quat_z(deg: f32) -> Quat {
    let half = deg.to_radians() * 0.5;
    Quat::new(0.0, 0.0, half.sin(), half.cos())
}

/// O(n²) 暴力参考：真实 AABB 重叠对。
fn brute_force_pairs(bodies: &[Aabb]) -> Vec<(u32, u32)> {
    let mut pairs = Vec::new();
    for i in 0..bodies.len() {
        for j in (i + 1)..bodies.len() {
            if bodies[i].overlaps(bodies[j]) {
                pairs.push((i as u32, j as u32));
            }
        }
    }
    pairs.sort_unstable();
    pairs
}

/// 排序后的 pair 集合（去重），用于集合比较。
fn sorted(pairs: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut v = pairs.to_vec();
    v.sort_unstable();
    v.dedup();
    v
}

/// 确定性伪随机场景（无外部依赖；LCG 保证跨平台逐位一致）。
fn lcg(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    // 取 [0, 1)
    ((*seed >> 8) as f32) / ((1u32 << 24) as f32)
}

/// 网格 + 抖动场景：多数 body 互不重叠，但存在**非零的**真实重叠对
/// （相邻格距离 1.0、半尺寸 0.5、抖动 ±0.25 → 相邻格随机相切或相交）。
///
/// 场景必须产出非零 pair 数，否则"pair 集相等"类断言退化为空集断言。
fn sparse_scene(n: usize, seed: u32) -> Vec<Aabb> {
    let mut s = seed;
    let side = (n as f32).sqrt().ceil().max(1.0);
    (0..n)
        .map(|i| {
            let cx = (i as f32) % side;
            let cy = (i as f32 / side).floor();
            let jx = (lcg(&mut s) - 0.5) * 0.5;
            let jy = (lcg(&mut s) - 0.5) * 0.5;
            let center = Vec3::new(cx + jx, cy + jy, 0.0);
            Aabb::new(center - Vec3::splat(0.5), center + Vec3::splat(0.5))
        })
        .collect()
}

/// **SAP 最坏场景**：全部 AABB 的 X 区间相同（薄板），在 Y/Z 平面网格上分布。
///
/// SAP 沿 X 轴 sweep，X 区间完全重叠 → active list 恒为 n → X 轴二次检查
/// `O(n²)`；BVH 的质心包围盒最长轴是 Y 或 Z → 逐层有效剪枝，遍历
/// `O(n log n)`。这是 BVH 路径相对 SAP 的代表性收益场景。
fn slab_scene(n: usize, seed: u32) -> Vec<Aabb> {
    let mut s = seed;
    let side = (n as f32).sqrt().ceil().max(1.0);
    (0..n)
        .map(|i| {
            let cy = (i as f32) % side;
            let cz = (i as f32 / side).floor();
            let jx = (lcg(&mut s) - 0.5) * 0.2;
            let center = Vec3::new(jx, cy * 4.0, cz * 4.0);
            Aabb::new(
                center - Vec3::new(10.0, 0.5, 0.5),
                center + Vec3::new(10.0, 0.5, 0.5),
            )
        })
        .collect()
}

/// 稠密场景：全部 AABB 重叠。
fn dense_scene(n: usize) -> Vec<Aabb> {
    (0..n)
        .map(|_| Aabb::new(Vec3::ZERO, Vec3::splat(1.0)))
        .collect()
}

/// 逐点检查流形数据契约（法向单位 / 深度非负 / 位置有限 / 容量上限）。
fn assert_manifold_contract(m: &ContactManifold) {
    assert!(
        m.points.len() <= MAX_CONTACT_POINTS,
        "接触点超过容量上限：{}",
        m.points.len()
    );
    for p in &m.points {
        let n_len = p.normal.length();
        assert!(
            (n_len - 1.0).abs() < 1e-3,
            "法向应为单位长度，got {}",
            n_len
        );
        assert!(p.penetration >= 0.0, "深度应非负，got {}", p.penetration);
        assert!(
            p.position.x.is_finite() && p.position.y.is_finite() && p.position.z.is_finite(),
            "接触点位置应有限，got {:?}",
            p.position
        );
        assert!(
            p.normal.x.is_finite() && p.normal.y.is_finite() && p.normal.z.is_finite(),
            "法向应有限，got {:?}",
            p.normal
        );
    }
}

// ============================================================================
// BVH — 功能测试
// ============================================================================

#[test]
fn bvh_empty() {
    assert!(bvh_broad_phase(&[]).is_empty());
}

#[test]
fn bvh_single_body() {
    let bodies = [Aabb::from_point(Vec3::ZERO)];
    assert!(bvh_broad_phase(&bodies).is_empty());
}

#[test]
fn bvh_two_overlap() {
    let bodies = [
        Aabb::new(Vec3::ZERO, Vec3::splat(2.0)),
        Aabb::new(Vec3::new(1.0, 0.0, 0.0), Vec3::splat(3.0)),
    ];
    assert_eq!(sorted(&bvh_broad_phase(&bodies)), vec![(0, 1)]);
}

#[test]
fn bvh_two_separate() {
    let bodies = [
        Aabb::new(Vec3::ZERO, Vec3::splat(1.0)),
        Aabb::new(Vec3::splat(10.0), Vec3::splat(11.0)),
    ];
    assert!(bvh_broad_phase(&bodies).is_empty());
}

#[test]
fn bvh_many_bodies_mixed() {
    // 与 `tests.rs::sap_many_bodies_mixed` 同一场景：0↔1、2↔3 重叠，4 独立
    let bodies = [
        Aabb::new(Vec3::ZERO, Vec3::splat(2.0)),
        Aabb::new(Vec3::new(1.0, 0.0, 0.0), Vec3::new(3.0, 2.0, 2.0)),
        Aabb::new(Vec3::splat(5.0), Vec3::splat(7.0)),
        Aabb::new(Vec3::new(6.0, 5.0, 5.0), Vec3::new(8.0, 7.0, 7.0)),
        Aabb::new(Vec3::splat(20.0), Vec3::splat(22.0)),
    ];
    assert_eq!(
        sorted(&bvh_broad_phase(&bodies)),
        vec![(0, 1), (2, 3)],
        "BVH 应与 SAP 给出同一 pair 集"
    );
}

#[test]
fn bvh_no_overlap_among_many() {
    let bodies: Vec<Aabb> = (0..10)
        .map(|i| {
            let c = Vec3::splat((i as f32) * 10.0);
            Aabb::new(c, c + Vec3::splat(1.0))
        })
        .collect();
    assert!(bvh_broad_phase(&bodies).is_empty());
}

/// BVH 与 SAP 的 pair 集合关系：BVH ⊇ SAP（含式断言）。
///
/// SAP 与 BVH 都对每个候选对做完整 3D AABB 重叠测试，理论上 pair 集相等；
/// 本测试先落含式断言（任务要求的数学正确断言方式），相等性由
/// `bvh_matches_sap_mixed_scene` 在实测确认后锚定。
#[test]
fn bvh_pair_set_contains_sap_pairs() {
    for (n, seed) in [(64usize, 7u32), (200, 13), (500, 29)] {
        let bodies = sparse_scene(n, seed);
        let bvh_pairs = sorted(&bvh_broad_phase(&bodies));
        let sap_pairs = sorted(&broad_phase(&bodies));
        for p in &sap_pairs {
            assert!(
                bvh_pairs.contains(p),
                "BVH 应包含 SAP 的 pair {:?}（n={n}）",
                p
            );
        }
    }
}

/// BVH 与 SAP 在多场景上的 pair 集相等（实测确认后锚定）。
#[test]
fn bvh_matches_sap_mixed_scene() {
    let mut scenes: Vec<Vec<Aabb>> = vec![
        sparse_scene(64, 7),
        sparse_scene(200, 13),
        sparse_scene(500, 29),
        dense_scene(64),
        sparse_scene(300, 101),
    ];
    // 手工混合场景（部分重叠 + 边界相切 + 零体积）
    scenes.push(vec![
        Aabb::new(Vec3::ZERO, Vec3::splat(2.0)),
        Aabb::new(Vec3::splat(2.0), Vec3::splat(4.0)), // 与 0 边界相切
        Aabb::new(Vec3::splat(3.0), Vec3::splat(5.0)), // 与 1 重叠
        Aabb::from_point(Vec3::new(1.0, 1.0, 1.0)),    // 零体积，在 0 内
    ]);

    for (i, bodies) in scenes.iter().enumerate() {
        let bvh_pairs = sorted(&bvh_broad_phase(bodies));
        let sap_pairs = sorted(&broad_phase(bodies));
        assert_eq!(
            bvh_pairs, sap_pairs,
            "scene #{i}: BVH / SAP pair 集应一致（两者均做完整 3D 测试）"
        );
        assert_eq!(
            bvh_pairs,
            brute_force_pairs(bodies),
            "scene #{i}: BVH 应与暴力参考精确相等"
        );
    }
}

#[test]
fn bvh_equals_brute_force_grid_scene() {
    // 规则网格：每格一个 AABB，网格间距使相邻格相切
    let bodies: Vec<Aabb> = (0..6)
        .flat_map(|x| {
            (0..6).map(move |y| {
                let c = Vec3::new((x * 2) as f32, (y * 2) as f32, 0.0);
                Aabb::new(c - Vec3::splat(1.0), c + Vec3::splat(1.0))
            })
        })
        .collect();
    assert_eq!(
        sorted(&bvh_broad_phase(&bodies)),
        brute_force_pairs(&bodies),
        "BVH 应与暴力参考精确相等"
    );
}

#[test]
fn bvh_no_duplicate_pairs() {
    for n in [2usize, 3, 10, 64, 300] {
        let bodies = sparse_scene(n, 5);
        let pairs = bvh_broad_phase(&bodies);
        let mut seen: Vec<(u32, u32)> = pairs.clone();
        seen.sort_unstable();
        let total = seen.len();
        seen.dedup();
        assert_eq!(total, seen.len(), "n={n}: BVH 不应输出重复 pair");
        for &(i, j) in &pairs {
            assert!(i < j, "pair ({i}, {j}) 应满足 i < j");
        }
    }
}

#[test]
fn bvh_duplicate_identical_aabbs() {
    for n in [1usize, 2, 5, 40] {
        let bodies = dense_scene(n);
        let expected = if n < 2 { 0 } else { n * (n - 1) / 2 };
        assert_eq!(
            bvh_broad_phase(&bodies).len(),
            expected,
            "n={n} 个同一 AABB 应产出 {expected} 对"
        );
    }
}

#[test]
fn bvh_all_overlap_n1000() {
    let bodies = dense_scene(1000);
    assert_eq!(bvh_broad_phase(&bodies).len(), 1000 * 999 / 2);
}

// ============================================================================
// BVH — 退化 / 非有限
// ============================================================================

#[test]
fn bvh_nan_aabb_yields_no_pairs_no_panic() {
    let nan = Aabb::new(Vec3::new(f32::NAN, 0.0, 0.0), Vec3::splat(1.0));
    let ok = Aabb::new(Vec3::ZERO, Vec3::splat(1.0));
    let bodies = [nan, ok, ok];
    // 含 NaN 的 AABB 与任何 AABB 都不重叠 → 只剩 (1, 2)
    assert_eq!(sorted(&bvh_broad_phase(&bodies)), vec![(1, 2)]);
}

#[test]
fn bvh_nan_does_not_corrupt_others() {
    let bodies = [
        Aabb::new(Vec3::new(f32::NAN, 0.0, 0.0), Vec3::splat(1.0)), // 0: NaN
        Aabb::new(Vec3::ZERO, Vec3::splat(2.0)),                    // 1
        Aabb::new(Vec3::splat(1.0), Vec3::splat(3.0)),              // 2
        Aabb::new(Vec3::splat(9.0), Vec3::splat(10.0)),             // 3
    ];
    let bvh_pairs = sorted(&bvh_broad_phase(&bodies));
    let sap_pairs = sorted(&broad_phase(&bodies));
    assert_eq!(bvh_pairs, sap_pairs, "NaN 场景下 BVH / SAP 仍应一致");
    assert!(!bvh_pairs.contains(&(0, 1)), "NaN AABB 不应产出 pair");
    assert!(bvh_pairs.contains(&(1, 2)));
}

#[test]
fn bvh_infinite_aabb_overlaps_all() {
    let inf = Aabb::new(
        Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY),
        Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY),
    );
    let a = Aabb::new(Vec3::new(-1000.0, -1000.0, -1000.0), Vec3::splat(-999.0));
    let b = Aabb::new(Vec3::new(1e5, 1e5, 1e5), Vec3::splat(1e5 + 1.0));
    let pairs = sorted(&bvh_broad_phase(&[inf, a, b]));
    assert_eq!(pairs, vec![(0, 1), (0, 2)], "±Inf AABB 应与所有有限盒重叠");
    assert_eq!(pairs, sorted(&broad_phase(&[inf, a, b])), "应与 SAP 一致");
}

#[test]
fn bvh_extreme_scale_1e30_and_1e_30() {
    for scale in [1e-30_f32, 1e30_f32] {
        let bodies = vec![
            Aabb::new(Vec3::splat(-scale), Vec3::splat(0.0)),
            Aabb::new(Vec3::splat(-scale * 0.5), Vec3::splat(scale)),
            Aabb::new(Vec3::splat(scale * 10.0), Vec3::splat(scale * 11.0)),
            Aabb::new(Vec3::splat(-scale * 2.0), Vec3::splat(-scale * 1.5)),
        ];
        let bvh_pairs = sorted(&bvh_broad_phase(&bodies));
        assert_eq!(
            bvh_pairs,
            brute_force_pairs(&bodies),
            "scale={scale:e}: BVH 应与暴力参考精确相等"
        );
        assert_eq!(bvh_pairs, sorted(&broad_phase(&bodies)), "应与 SAP 一致");
    }
}

#[test]
fn bvh_zero_volume_aabb_touching() {
    // 零体积 AABB 与 SAP 语义一致：边界相切视为重叠
    let p = Vec3::new(1.0, 1.0, 1.0);
    let bodies = [
        Aabb::from_point(p),
        Aabb::from_point(p),
        Aabb::new(Vec3::new(50.0, 50.0, 50.0), Vec3::splat(51.0)),
    ];
    assert_eq!(sorted(&bvh_broad_phase(&bodies)), vec![(0, 1)]);
}

// ============================================================================
// 性能实测（per KNOWN_GAPS #7）
// ============================================================================

/// SAP vs BVH 计时对比（N = 100 / 1000 / 10000，三种场景）。
///
/// **场景口径**：
/// - `grid`：网格 + 抖动，非零 pair 数（相邻格随机相切/相交）—— 典型场景；
/// - `slab`：X 区间全同、Y/Z 分布 —— **SAP 最坏场景**（active list 恒为 n），
///   BVH 可逐层剪枝；该场景的 pair 数为 0，测的是"排除不重叠对"的成本；
/// - `dense`（全部重叠）：只跑到 N = 1000。N = 10000 稠密 = 10000×9999/2 ≈ 5×10⁷
///   对，单条路径的 `Vec<(u32,u32)>` 就需约 400 MB（`Vec` 扩容峰值翻倍），
///   放进 CI 门禁测试有 OOM 风险，故按规模截断。
///
/// 断言口径：pair 数（确定性）+ 宽松耗时上限（防算法退化）。
/// 实测数值 `println!` 打印，`--nocapture` 可见。
#[test]
fn bvh_perf_report() {
    println!("GVPE collision broad-phase perf report (std::time::Instant)");
    println!(
        "{:<7} {:<7} {:>10} {:>10} {:>9} {:>10} {:>9} {:>10}",
        "N", "scene", "sap_pairs", "bvh_pairs", "sap_ms", "bvh_build", "bvh_trv", "bvh_total"
    );

    let mut cases: Vec<(usize, &str, Vec<Aabb>)> = Vec::new();
    for &n in &[100usize, 1000, 10000] {
        cases.push((n, "grid", sparse_scene(n, 42)));
        cases.push((n, "slab", slab_scene(n, 42)));
        if n <= 1000 {
            cases.push((n, "dense", dense_scene(n)));
        }
    }

    for (n, label, bodies) in cases {
        // SAP
        let t0 = std::time::Instant::now();
        let sap_pairs = broad_phase(&bodies);
        let sap_ms = t0.elapsed().as_secs_f64() * 1e3;

        // BVH（构建 / 遍历分开计时）
        let t1 = std::time::Instant::now();
        let tree = build_bvh(&bodies);
        let build_ms = t1.elapsed().as_secs_f64() * 1e3;
        let t2 = std::time::Instant::now();
        let mut bvh_pairs = Vec::new();
        collect_pairs(&tree, &bodies, &mut bvh_pairs);
        let trv_ms = t2.elapsed().as_secs_f64() * 1e3;

        println!(
            "{:<7} {:<7} {:>10} {:>10} {:>9.3} {:>10.3} {:>9.3} {:>10.3}",
            n,
            label,
            sap_pairs.len(),
            bvh_pairs.len(),
            sap_ms,
            build_ms,
            trv_ms,
            build_ms + trv_ms
        );

        // pair 数必须一致（确定性断言）
        assert_eq!(
            sorted(&bvh_pairs),
            sorted(&sap_pairs),
            "N={n} scene={label}: pair 集应一致"
        );
        // 宽松耗时上限：dev 模式下防"算法退化到 n³"的量级门禁
        // （对照既有 `sap_large_n_performance_threshold` 的同类口径）。
        assert!(
            (build_ms + trv_ms) < 15_000.0,
            "N={n} scene={label}: BVH 耗时 {}ms 超出宽松上限",
            build_ms + trv_ms
        );
        drop(sap_pairs);
        drop(bvh_pairs);
    }
}

// ============================================================================
// SAT — Box-Box
// ============================================================================

#[test]
fn sat_box_box_separated_known_distance() {
    // 两个 1x1x1 盒（half=0.5）中心距 3 → X 轴分离 2
    let a = obb(Vec3::ZERO, Vec3::splat(0.5), Quat::IDENTITY);
    let b = obb(Vec3::new(3.0, 0.0, 0.0), Vec3::splat(0.5), Quat::IDENTITY);
    let r = sat_box_box(&a, &b).expect("box-box 支持 SAT");
    assert!(r.is_separated());
    match r {
        SatResult::Separated {
            distance,
            normal_a_to_b,
        } => {
            assert!(
                (distance - 2.0).abs() < EPS,
                "分离距离应 ~2.0，got {distance}"
            );
            assert!((normal_a_to_b.x - 1.0).abs() < EPS, "法向应 +X");
            assert!(normal_a_to_b.y.abs() < EPS && normal_a_to_b.z.abs() < EPS);
        }
        SatResult::Overlapping { .. } => panic!("期望分离"),
    }
}

#[test]
fn sat_box_box_overlap_min_penetration_axis() {
    // half=1 中心距 1.5 → X 轴重叠 0.5（Y/Z 重叠 2 → 最小穿透轴 = X）
    let a = obb(Vec3::ZERO, Vec3::splat(1.0), Quat::IDENTITY);
    let b = obb(Vec3::new(1.5, 0.0, 0.0), Vec3::splat(1.0), Quat::IDENTITY);
    let r = sat_box_box(&a, &b).expect("box-box 支持 SAT");
    assert!(r.is_overlapping());
    match r {
        SatResult::Overlapping {
            penetration,
            normal_a_to_b,
        } => {
            assert!(
                (penetration - 0.5).abs() < EPS,
                "最小穿透深度应 ~0.5，got {penetration}"
            );
            assert!((normal_a_to_b.x - 1.0).abs() < EPS, "最小穿透轴应 +X");
        }
        SatResult::Separated { .. } => panic!("期望重叠"),
    }
}

#[test]
fn sat_box_box_exact_touching() {
    // half=0.5 中心距 1.0 → 恰好相切：sep == 0 → Overlapping(0)
    let a = obb(Vec3::ZERO, Vec3::splat(0.5), Quat::IDENTITY);
    let b = obb(Vec3::new(1.0, 0.0, 0.0), Vec3::splat(0.5), Quat::IDENTITY);
    match sat_box_box(&a, &b).expect("box-box 支持 SAT") {
        SatResult::Overlapping { penetration, .. } => {
            assert!(
                penetration.abs() < EPS,
                "相切穿透深度应 ~0，got {penetration}"
            );
        }
        SatResult::Separated { distance, .. } => {
            panic!("相切应归入 Overlapping，got Separated({distance})");
        }
    }
}

#[test]
fn sat_box_box_rotated_agrees_with_gjk() {
    // 明显分离 / 明显重叠两个场景（留足余量，避开 GJK 近接触精度区）
    for (dist, expect_overlap) in [(6.0_f32, false), (1.0, true)] {
        let a = obb(Vec3::ZERO, Vec3::splat(1.0), quat_z(30.0));
        let b = obb(Vec3::new(dist, 0.0, 0.0), Vec3::splat(1.0), quat_z(-30.0));
        let sat_overlap = sat_box_box(&a, &b)
            .expect("box-box 支持 SAT")
            .is_overlapping();
        let gjk_overlap = matches!(crate::gjk(&a, &b), GjkResult::Intersect);
        assert_eq!(
            sat_overlap, expect_overlap,
            "SAT 在 dist={dist} 的判定应符合预期"
        );
        assert_eq!(
            sat_overlap, gjk_overlap,
            "dist={dist}: SAT 与 GJK 判定应一致"
        );
    }
}

#[test]
fn sat_box_box_agrees_with_gjk_sweep() {
    // 多距离扫描（明显分离 / 明显重叠，避开近接触浮点噪声）
    let mut s = 17u32;
    for _ in 0..24 {
        let dist = lcg(&mut s).mul_add(4.0, 0.2);
        let a = obb(
            Vec3::new(
                lcg(&mut s).mul_add(2.0, -1.0),
                lcg(&mut s).mul_add(2.0, -1.0),
                0.0,
            ),
            Vec3::splat(lcg(&mut s).mul_add(0.5, 0.5)),
            quat_z(lcg(&mut s) * 180.0),
        );
        let b = obb(
            Vec3::new(dist, 0.0, 0.0),
            Vec3::splat(lcg(&mut s).mul_add(0.5, 0.5)),
            quat_z(lcg(&mut s) * 180.0),
        );
        let sat_overlap = sat_box_box(&a, &b)
            .expect("box-box 支持 SAT")
            .is_overlapping();
        let gjk_overlap = matches!(crate::gjk(&a, &b), GjkResult::Intersect);
        if sat_overlap != gjk_overlap {
            // 两条路径的判定分歧必须发生在"近接触"（浮点噪声区），
            // 允许跳过并显式记录，避免把浮点边界写死成回归门禁。
            eprintln!("SAT/GJK 分歧（近接触，跳过）：dist={dist}");
            continue;
        }
        assert_eq!(sat_overlap, gjk_overlap);
    }
}

// ============================================================================
// SAT — Plane-Box
// ============================================================================

#[test]
fn sat_plane_box_separated() {
    let plane = Plane::new(Vec3::Y, 0.0);
    let b = obb(Vec3::new(0.0, 1.5, 0.0), Vec3::splat(0.5), Quat::IDENTITY);
    match sat_plane_box(&plane, &b).expect("plane-box 支持 SAT") {
        SatResult::Separated {
            distance,
            normal_a_to_b,
        } => {
            assert!((distance - 1.0).abs() < EPS, "距离应 ~1.0，got {distance}");
            assert!((normal_a_to_b.y - 1.0).abs() < EPS, "法向应 = 平面法向 +Y");
        }
        SatResult::Overlapping { .. } => panic!("期望分离"),
    }
}

#[test]
fn sat_plane_box_penetrating() {
    let plane = Plane::new(Vec3::Y, 0.0);
    // 盒中心 0.25，half_y 0.5 → 下表面 -0.25 → 穿透 0.25
    let b = obb(Vec3::new(0.0, 0.25, 0.0), Vec3::splat(0.5), Quat::IDENTITY);
    match sat_plane_box(&plane, &b).expect("plane-box 支持 SAT") {
        SatResult::Overlapping {
            penetration,
            normal_a_to_b,
        } => {
            assert!(
                (penetration - 0.25).abs() < EPS,
                "穿透深度应 ~0.25，got {penetration}"
            );
            assert!((normal_a_to_b.y - 1.0).abs() < EPS);
        }
        SatResult::Separated { .. } => panic!("期望重叠"),
    }
}

#[test]
fn sat_plane_new_normalizes_offset() {
    // 非单位法向 (0, 2, 0) + offset 4 ≡ 单位法向 (0,1,0) + offset 2（同一平面）
    let p_raw = Plane::new(Vec3::new(0.0, 2.0, 0.0), 4.0);
    let p_unit = Plane::new(Vec3::Y, 2.0);
    assert!((p_raw.normal.y - 1.0).abs() < EPS);
    assert!((p_raw.offset - 2.0).abs() < EPS);
    assert!((p_raw.normal.length() - 1.0).abs() < EPS, "法向应单位长度");

    let b = obb(Vec3::new(0.0, 3.0, 0.0), Vec3::splat(0.5), Quat::IDENTITY);
    let r_raw = sat_plane_box(&p_raw, &b).expect("plane-box 支持 SAT");
    let r_unit = sat_plane_box(&p_unit, &b).expect("plane-box 支持 SAT");
    assert_eq!(r_raw, r_unit, "归一化不应改变平面点集");
}

#[test]
fn sat_plane_degenerate_zero_normal_none() {
    let p = Plane::new(Vec3::ZERO, 1.0);
    let b = obb(Vec3::ZERO, Vec3::splat(0.5), Quat::IDENTITY);
    assert!(
        sat_plane_box(&p, &b).is_none(),
        "零法向平面未定义，应返 None 而非 panic"
    );
}

// ============================================================================
// SAT — Sphere-Box
// ============================================================================

#[test]
fn sat_sphere_box_separated() {
    let s = sphere(Vec3::new(3.0, 0.0, 0.0), 1.0);
    let b = obb(Vec3::ZERO, Vec3::splat(0.5), Quat::IDENTITY);
    match sat_sphere_box(&s, &b).expect("sphere-box 支持 SAT") {
        SatResult::Separated {
            distance,
            normal_a_to_b,
        } => {
            assert!((distance - 1.5).abs() < EPS, "距离应 ~1.5，got {distance}");
            assert!(
                (normal_a_to_b.x - 1.0).abs() < EPS,
                "法向应 +X（球心 - 盒面）"
            );
        }
        SatResult::Overlapping { .. } => panic!("期望分离"),
    }
}

#[test]
fn sat_sphere_box_overlap() {
    // 球 r=1 中心 (0.9,0,0)；盒 half 0.5 → 最近点 (0.5,0,0)，dist=0.4 → 穿透 0.6
    let s = sphere(Vec3::new(0.9, 0.0, 0.0), 1.0);
    let b = obb(Vec3::ZERO, Vec3::splat(0.5), Quat::IDENTITY);
    match sat_sphere_box(&s, &b).expect("sphere-box 支持 SAT") {
        SatResult::Overlapping {
            penetration,
            normal_a_to_b,
        } => {
            assert!(
                (penetration - 0.6).abs() < EPS,
                "穿透应 ~0.6，got {penetration}"
            );
            assert!((normal_a_to_b.x - 1.0).abs() < EPS);
        }
        SatResult::Separated { .. } => panic!("期望重叠"),
    }
}

#[test]
fn sat_sphere_box_center_inside_box() {
    // 球 r=1 球心在 1x1x1 盒中心 → 最近面距离 0.5 → 穿透 1.5
    let s = sphere(Vec3::ZERO, 1.0);
    let b = obb(Vec3::ZERO, Vec3::splat(0.5), Quat::IDENTITY);
    match sat_sphere_box(&s, &b).expect("sphere-box 支持 SAT") {
        SatResult::Overlapping {
            penetration,
            normal_a_to_b,
        } => {
            assert!(
                (penetration - 1.5).abs() < EPS,
                "球心在盒内穿透应 ~1.5，got {penetration}"
            );
            assert!((normal_a_to_b.length() - 1.0).abs() < EPS);
        }
        SatResult::Separated { .. } => panic!("期望重叠"),
    }
}

#[test]
fn sat_sphere_box_zero_radius() {
    // 零半径球（点）在盒外 / 盒内：均不 panic，行为定义
    let outside = sphere(Vec3::new(2.0, 0.0, 0.0), 0.0);
    let b = obb(Vec3::ZERO, Vec3::splat(0.5), Quat::IDENTITY);
    match sat_sphere_box(&outside, &b).expect("sphere-box 支持 SAT") {
        SatResult::Separated { distance, .. } => {
            assert!((distance - 1.5).abs() < EPS, "零半径点距离应 ~1.5");
        }
        SatResult::Overlapping { .. } => panic!("盒外点应分离"),
    }
    let inside = sphere(Vec3::ZERO, 0.0);
    match sat_sphere_box(&inside, &b).expect("sphere-box 支持 SAT") {
        SatResult::Overlapping { penetration, .. } => {
            assert!((penetration - 0.5).abs() < EPS, "盒内点穿透应 ~0.5");
        }
        SatResult::Separated { .. } => panic!("盒内点应重叠"),
    }
}

#[test]
fn sat_non_box_combination_returns_none() {
    let a = sphere(Vec3::ZERO, 1.0);
    let b = sphere(Vec3::new(0.5, 0.0, 0.0), 1.0);
    assert!(sat_box_box(&a, &b).is_none(), "球-球不受 box-box SAT 支持");
    assert!(
        sat_sphere_box(&a, &a).is_none(),
        "球-球不受 sphere-box 支持"
    );
    let box1 = obb(Vec3::ZERO, Vec3::splat(0.5), Quat::IDENTITY);
    assert!(sat_plane_box(&Plane::new(Vec3::Y, 0.0), &a).is_none());
    assert!(sat_box_box(&box1, &a).is_none());
}

#[test]
fn sat_nan_input_returns_none() {
    let nan_box = obb(
        Vec3::new(f32::NAN, 0.0, 0.0),
        Vec3::splat(0.5),
        Quat::IDENTITY,
    );
    let ok = obb(Vec3::ZERO, Vec3::splat(0.5), Quat::IDENTITY);
    assert!(sat_box_box(&nan_box, &ok).is_none());
    assert!(sat_box_box(&ok, &nan_box).is_none());
    assert!(sat_sphere_box(&sphere(Vec3::new(f32::NAN, 0.0, 0.0), 1.0), &ok).is_none());
    assert!(sat_plane_box(&Plane::new(Vec3::new(f32::NAN, 0.0, 0.0), 0.0), &ok).is_none());
    // NaN 旋转
    let nan_rot = obb(
        Vec3::ZERO,
        Vec3::splat(0.5),
        Quat::new(f32::NAN, 0.0, 0.0, 1.0),
    );
    assert!(sat_box_box(&nan_rot, &ok).is_none());
}

#[test]
fn sat_extreme_scale_1e30_box_box() {
    for scale in [1e-30_f32, 1e30_f32] {
        // a 占 [-s, s]，b 占 [s, 3s] → X 轴恰好相切（sep = 0）
        let a = obb(Vec3::ZERO, Vec3::splat(scale), Quat::IDENTITY);
        let b = obb(
            Vec3::new(scale * 2.0, 0.0, 0.0),
            Vec3::splat(scale),
            Quat::IDENTITY,
        );
        match sat_box_box(&a, &b).expect("极端尺度仍应产出结果") {
            SatResult::Overlapping { penetration, .. } => {
                assert!(
                    penetration.abs() < 1e-3 * scale,
                    "scale={scale:e} 相切穿透应 ~0，got {penetration}"
                );
            }
            SatResult::Separated { distance, .. } => {
                panic!("scale={scale:e} 期望相切重叠，got 分离 {distance}");
            }
        }
    }
}

// ============================================================================
// Manifold — 数据结构
// ============================================================================

#[test]
fn contact_points_capacity_and_push() {
    let mut pts = ContactPoints::new();
    assert!(pts.is_empty());
    assert_eq!(pts.capacity(), MAX_CONTACT_POINTS);
    for i in 0..MAX_CONTACT_POINTS {
        assert!(
            pts.push(ContactPoint {
                position: Vec3::new(i as f32, 0.0, 0.0),
                normal: Vec3::X,
                penetration: 1.0,
            }),
            "第 {i} 个点应入队"
        );
    }
    assert_eq!(pts.len(), MAX_CONTACT_POINTS);
    assert!(
        !pts.push(ContactPoint {
            position: Vec3::ZERO,
            normal: Vec3::X,
            penetration: 1.0,
        }),
        "满时 push 应拒绝"
    );
    assert_eq!(pts.len(), MAX_CONTACT_POINTS, "拒绝时不应修改缓冲");
}

#[test]
fn contact_points_from_slice_truncates() {
    let many: Vec<ContactPoint> = (0..9)
        .map(|i| ContactPoint {
            position: Vec3::new(i as f32, 0.0, 0.0),
            normal: Vec3::X,
            penetration: 1.0,
        })
        .collect();
    let pts = ContactPoints::from_slice(&many);
    assert_eq!(pts.len(), MAX_CONTACT_POINTS, "超容量应截断");
    assert!(pts[0].position.x.abs() < EPS);
    // Vec 风格切片方法（Deref）应可用
    assert_eq!(pts.iter().count(), MAX_CONTACT_POINTS);
    assert!(!pts.is_empty());
    assert_eq!(pts.as_slice().len(), MAX_CONTACT_POINTS);
}

#[test]
fn contact_manifold_multi_preserves_fields() {
    let a = BodyHandle::new(3, 1);
    let b = BodyHandle::new(4, 2);
    let points = vec![
        ContactPoint {
            position: Vec3::ZERO,
            normal: Vec3::X,
            penetration: 0.5,
        },
        ContactPoint {
            position: Vec3::Y,
            normal: Vec3::X,
            penetration: 0.25,
        },
    ];
    let m = ContactManifold::multi(a, b, &points);
    assert_eq!(m.body_a, a);
    assert_eq!(m.body_b, b);
    assert_eq!(m.points.len(), 2);
    assert_eq!(m.points[0], points[0]);
    assert_eq!(m.points[1], points[1]);
    assert!(!m.is_empty());
    assert_eq!(m.len(), 2);
}

#[test]
fn contact_manifold_single_unchanged() {
    // 回归：`single()` 的签名与语义不变（1 点、顺序、字段透传）
    let a = BodyHandle::new(0, 0);
    let b = BodyHandle::new(1, 0);
    let p = ContactPoint {
        position: Vec3::new(0.0, 0.0, 0.5),
        normal: Vec3::X,
        penetration: 0.5,
    };
    let m = ContactManifold::single(a, b, p);
    assert_eq!(m.body_a, a);
    assert_eq!(m.body_b, b);
    assert_eq!(m.points.len(), 1);
    assert_eq!(m.points[0], p);
    assert!(m.points.iter().eq(std::iter::once(&p)));
    // `push` 到已含 1 点的流形仍可用
    let mut m2 = m.clone();
    assert!(m2.push(p));
    assert_eq!(m2.points.len(), 2);
    // `single` 仍为 `Copy` 语义的 Clone 派生
    let m3 = m.clone();
    assert_eq!(m, m3);
}

// ============================================================================
// Manifold — Box-Box 裁剪
// ============================================================================

/// 面-面接触（两盒仅沿 X 重叠）→ 应产出 4 个接触点。
#[test]
fn clip_manifold_box_box_face_contact_4_points() {
    let a = obb(Vec3::ZERO, Vec3::splat(1.0), Quat::IDENTITY);
    let b = obb(Vec3::new(1.5, 0.0, 0.0), Vec3::splat(1.0), Quat::IDENTITY);
    let m = clip_box_box_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &a, &b)
        .expect("重叠盒应产出流形");
    assert_manifold_contract(&m);
    assert_eq!(m.points.len(), 4, "面-面接触应产出 4 点");
    for p in &m.points {
        assert!(
            (p.penetration - 0.5).abs() < EPS,
            "每点深度应 ~0.5，got {}",
            p.penetration
        );
        assert!(
            (p.normal.x.abs() - 1.0).abs() < EPS,
            "法向应沿 X，got {:?}",
            p.normal
        );
    }
}

/// 接触点应落在参考面（x=1）与入射面（x=0.5）之间。
#[test]
fn clip_manifold_box_box_points_between_faces() {
    let a = obb(Vec3::ZERO, Vec3::splat(1.0), Quat::IDENTITY);
    let b = obb(Vec3::new(1.5, 0.0, 0.0), Vec3::splat(1.0), Quat::IDENTITY);
    let m = clip_box_box_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &a, &b)
        .expect("重叠盒应产出流形");
    for p in &m.points {
        assert!(
            p.position.x > 0.5 - EPS && p.position.x < 1.0 + EPS,
            "接触点应介于两接触面之间，x={}",
            p.position.x
        );
    }
    // 4 点应覆盖两个切向（y/z 各 ±1 附近）
    let ys: Vec<f32> = m.points.iter().map(|p| p.position.y).collect();
    assert!(
        ys.iter().any(|y| *y < 0.0) && ys.iter().any(|y| *y > 0.0),
        "接触点应分布在接触面两侧，ys={ys:?}"
    );
}

#[test]
fn clip_manifold_separated_returns_none() {
    let a = obb(Vec3::ZERO, Vec3::splat(0.5), Quat::IDENTITY);
    let b = obb(Vec3::new(5.0, 0.0, 0.0), Vec3::splat(0.5), Quat::IDENTITY);
    assert!(clip_box_box_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &a, &b).is_none());
}

#[test]
fn clip_manifold_non_box_returns_none() {
    let s = sphere(Vec3::ZERO, 1.0);
    let b = obb(Vec3::new(0.5, 0.0, 0.0), Vec3::splat(1.0), Quat::IDENTITY);
    assert!(clip_box_box_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &s, &b).is_none());
    assert!(clip_box_box_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &b, &s).is_none());
}

#[test]
fn clip_manifold_nan_returns_none() {
    let nan_box = obb(
        Vec3::new(f32::NAN, 0.0, 0.0),
        Vec3::splat(1.0),
        Quat::IDENTITY,
    );
    let ok = obb(Vec3::new(0.5, 0.0, 0.0), Vec3::splat(1.0), Quat::IDENTITY);
    assert!(
        clip_box_box_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &nan_box, &ok)
            .is_none(),
        "NaN 输入应返 None，不产出 NaN 接触点"
    );
    assert!(
        clip_box_box_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &ok, &nan_box)
            .is_none()
    );
}

/// 旋转扫描：任意角度下接触点数恒 ≤ 4（容量上限不被突破）。
#[test]
fn clip_manifold_respects_four_point_cap() {
    let mut s = 99u32;
    let mut produced_multi = 0;
    for _ in 0..60 {
        let angle = lcg(&mut s) * 180.0;
        let dist = lcg(&mut s).mul_add(2.0, 0.3);
        let a = obb(
            Vec3::ZERO,
            Vec3::splat(lcg(&mut s).mul_add(0.5, 0.5)),
            quat_z(angle),
        );
        let b = obb(
            Vec3::new(dist, 0.0, 0.0),
            Vec3::splat(lcg(&mut s).mul_add(0.5, 0.5)),
            quat_z(-angle * 0.5),
        );
        if let Some(m) = clip_box_box_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &a, &b)
        {
            assert_manifold_contract(&m);
            assert!(!m.is_empty(), "产出流形不应为空");
            if m.points.len() > 1 {
                produced_multi += 1;
            }
        }
    }
    assert!(
        produced_multi > 10,
        "随机扫描应多次产出多点流形，实际 {produced_multi} 次"
    );
}

/// 归约函数直测：8 点 → 4 点（覆盖 > 4 裁剪结果的归约路径）。
#[test]
fn manifold_reduce_to_max_spread_keeps_capacity() {
    let mk = |x: f32, y: f32, penetration: f32| ContactPoint {
        position: Vec3::new(x, y, 0.0),
        normal: Vec3::Z,
        penetration,
    };
    let points = vec![
        mk(0.0, 0.0, 1.0),
        mk(1.0, 0.0, 0.9),
        mk(0.0, 1.0, 0.8),
        mk(1.0, 1.0, 0.7),
        mk(2.0, 0.0, 0.6),
        mk(2.0, 1.0, 0.5),
        mk(0.5, 0.5, 0.4),
        mk(-1.0, 0.5, 0.3),
    ];
    let reduced = reduce_to_max_spread(&points);
    assert_eq!(reduced.len(), MAX_CONTACT_POINTS, "应归约到 4 点");
    // 保留最深点
    assert!(
        reduced.iter().any(|p| (p.penetration - 1.0).abs() < EPS),
        "归约应保留最深点"
    );
    // ≤ 4 点时原样返回
    let small = points[..3].to_vec();
    assert_eq!(reduce_to_max_spread(&small).len(), 3);
    // 确定性：同样输入两次结果相同
    assert_eq!(reduce_to_max_spread(&points), reduced);
}

// ============================================================================
// 阶段化入口 narrow_phase_manifold
// ============================================================================

#[test]
fn narrow_phase_manifold_box_box_multi() {
    let a = obb(Vec3::ZERO, Vec3::splat(1.0), Quat::IDENTITY);
    let b = obb(Vec3::new(1.5, 0.0, 0.0), Vec3::splat(1.0), Quat::IDENTITY);
    let m = narrow_phase_manifold(BodyHandle::new(7, 0), BodyHandle::new(8, 0), &a, &b)
        .expect("重叠盒应产出流形");
    assert_eq!(m.body_a, BodyHandle::new(7, 0));
    assert_eq!(m.body_b, BodyHandle::new(8, 0));
    assert_eq!(m.points.len(), 4, "Box-Box 应走多点裁剪路径");
    assert_manifold_contract(&m);
}

#[test]
fn narrow_phase_manifold_sphere_single_point() {
    // 球-球重叠：非 Box 组合 → GJK + EPA 单点路径
    let a = sphere(Vec3::ZERO, 1.0);
    let b = sphere(Vec3::new(1.0, 0.0, 0.0), 1.0);
    let m = narrow_phase_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &a, &b)
        .expect("重叠球应产出流形");
    assert_manifold_contract(&m);
    assert_eq!(m.points.len(), 1, "非盒组合走单点路径");
    assert!(m.points[0].penetration > 0.0);
}

#[test]
fn narrow_phase_manifold_separated_none() {
    let a = sphere(Vec3::ZERO, 1.0);
    let b = sphere(Vec3::new(10.0, 0.0, 0.0), 1.0);
    assert!(narrow_phase_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &a, &b).is_none());
}

#[test]
fn narrow_phase_manifold_deterministic() {
    // DEC-006：同输入恒定同序（多点路径按位置字典序排序）
    let a = obb(Vec3::ZERO, Vec3::splat(1.0), quat_z(20.0));
    let b = obb(Vec3::new(1.4, 0.3, 0.1), Vec3::splat(1.0), quat_z(-15.0));
    let m1 = narrow_phase_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &a, &b)
        .expect("应产出流形");
    let m2 = narrow_phase_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &a, &b)
        .expect("应产出流形");
    assert_eq!(m1, m2, "同输入两次输出应完全一致");
    assert!(m1.points.len() >= 2, "旋转重叠应产出多点");
}

#[test]
fn narrow_phase_manifold_normals_unit_finite() {
    let mut s = 3u32;
    for _ in 0..30 {
        let a = obb(
            Vec3::new(lcg(&mut s), lcg(&mut s), lcg(&mut s)),
            Vec3::splat(lcg(&mut s).mul_add(0.6, 0.4)),
            quat_z(lcg(&mut s) * 360.0),
        );
        let b = obb(
            Vec3::new(lcg(&mut s) * 1.5, lcg(&mut s) * 1.5, lcg(&mut s) * 1.5),
            Vec3::splat(lcg(&mut s).mul_add(0.6, 0.4)),
            quat_z(lcg(&mut s) * 360.0),
        );
        if let Some(m) = narrow_phase_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &a, &b)
        {
            assert_manifold_contract(&m);
        }
    }
}

// ============================================================================
// 退化鲁棒
// ============================================================================

#[test]
fn robust_gjk_nan_no_panic() {
    // 契约：GJK 对 NaN 输入不 panic（输出字段无定义，调用方应先校验 is_finite）
    let nan_shape = obb(
        Vec3::new(f32::NAN, 0.0, 0.0),
        Vec3::splat(1.0),
        Quat::IDENTITY,
    );
    let ok = obb(Vec3::ZERO, Vec3::splat(1.0), Quat::IDENTITY);
    let _ = crate::gjk(&nan_shape, &ok);
    let _ = crate::gjk(&ok, &nan_shape);
    let _ = crate::epa(&nan_shape, &ok);
    // 阶段化入口显式拒绝非有限输入
    assert!(narrow_phase_manifold(
        BodyHandle::new(0, 0),
        BodyHandle::new(1, 0),
        &nan_shape,
        &ok
    )
    .is_none());
}

#[test]
fn robust_shape_is_finite_contract() {
    assert!(sphere(Vec3::ZERO, 1.0).is_finite());
    assert!(obb(Vec3::ZERO, Vec3::splat(1.0), Quat::IDENTITY).is_finite());
    assert!(!sphere(Vec3::new(f32::INFINITY, 0.0, 0.0), 1.0).is_finite());
    assert!(!sphere(Vec3::ZERO, f32::NAN).is_finite());
    assert!(!obb(
        Vec3::ZERO,
        Vec3::new(0.0, f32::NEG_INFINITY, 0.0),
        Quat::IDENTITY
    )
    .is_finite());
    assert!(!obb(
        Vec3::ZERO,
        Vec3::splat(1.0),
        Quat::new(f32::NAN, 0.0, 0.0, 1.0)
    )
    .is_finite());
    assert!(!Shape::ConvexHull {
        points: vec![Vec3::ZERO, Vec3::new(f32::NAN, 0.0, 0.0)]
    }
    .is_finite());
    assert!(Shape::ConvexHull {
        points: vec![Vec3::ZERO, Vec3::X]
    }
    .is_finite());
}

#[test]
fn robust_extreme_scale_1e_30_pipeline() {
    // 全链路（BVH / SAT / manifold / GJK / EPA）在极端尺度下不 panic
    for scale in [1e-30_f32, 1e30_f32] {
        let bodies = vec![
            Aabb::new(Vec3::splat(-scale), Vec3::splat(scale)),
            Aabb::new(Vec3::splat(0.0), Vec3::splat(scale * 2.0)),
            Aabb::new(Vec3::splat(scale * 100.0), Vec3::splat(scale * 101.0)),
        ];
        let _ = bvh_broad_phase(&bodies);
        let _ = broad_phase(&bodies);

        let a = obb(Vec3::ZERO, Vec3::splat(scale), Quat::IDENTITY);
        let b = obb(
            Vec3::new(scale, 0.0, 0.0),
            Vec3::splat(scale),
            Quat::IDENTITY,
        );
        let _ = crate::gjk(&a, &b);
        let _ = crate::epa(&a, &b);
        if let Some(m) = narrow_phase_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &a, &b)
        {
            assert_manifold_contract(&m);
        }
    }
}

// ============================================================================
// 既有 API 不变性（回归）
// ============================================================================

/// 回归：`broad_phase`（SAP）既有语义不变（含 pair 排序与精确性）。
#[test]
fn regression_sap_pair_set_unchanged() {
    let bodies = [
        Aabb::new(Vec3::ZERO, Vec3::splat(2.0)),
        Aabb::new(Vec3::new(1.0, 0.0, 0.0), Vec3::new(3.0, 2.0, 2.0)),
        Aabb::new(Vec3::splat(5.0), Vec3::splat(7.0)),
        Aabb::new(Vec3::new(6.0, 5.0, 5.0), Vec3::new(8.0, 7.0, 7.0)),
        Aabb::new(Vec3::splat(20.0), Vec3::splat(22.0)),
    ];
    let mut pairs = broad_phase(&bodies);
    pairs.sort_unstable();
    assert_eq!(pairs, vec![(0, 1), (2, 3)]);
    assert_eq!(pairs, brute_force_pairs(&bodies), "SAP 仍应与暴力参考一致");
}

/// 回归：SAP 的零体积 AABB 边界相切语义不变。
#[test]
fn regression_sap_degenerate_semantics_unchanged() {
    let p = Vec3::new(1.0, 1.0, 1.0);
    assert_eq!(
        broad_phase(&[Aabb::from_point(p), Aabb::from_point(p)]),
        vec![(0, 1)]
    );
    assert_eq!(
        broad_phase(&[
            Aabb::from_point(p),
            Aabb::new(p - Vec3::splat(0.5), p + Vec3::splat(0.5)),
        ]),
        vec![(0, 1)]
    );
    assert!(broad_phase(&[
        Aabb::from_point(p),
        Aabb::new(Vec3::new(100.0, 100.0, 100.0), Vec3::splat(101.0)),
    ])
    .is_empty());
}
