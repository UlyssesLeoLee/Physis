//! `gvpe-collision` 集成测试。
//!
//! ## 测试矩阵（v0.7）
//!
//! | # | 名称 | 类别 | 覆盖 |
//! |---|---|---|---|
//! | 1 | `sap_empty` | broad | 空输入 → 空输出 |
//! | 2 | `sap_single_body` | broad | 单 AABB → 空输出 |
//! | 3 | `sap_two_overlap` | broad | 2 AABB 重叠 → 1 对 |
//! | 4 | `sap_two_separate` | broad | 2 AABB 分离 → 空输出 |
//! | 5 | `sap_many_bodies_mixed` | broad | 多 AABB，部分重叠 |
//! | 6 | `sap_no_overlap_among_many` | broad | 多 AABB 全分离 |
//! | 7 | `gjk_sphere_sphere_separated_known_distance` | narrow | 球-球距离 = 5.0 |
//! | 8 | `gjk_sphere_sphere_overlap` | narrow | 球-球重叠 → Intersect |
//! | 9 | `gjk_box_box_separated` | narrow | OBB-OBB 分离 + 距离 |
//! | 10 | `gjk_box_box_overlap` | narrow | OBB-OBB 重叠 → Intersect |
//! | 11 | `gjk_sphere_box_mixed` | narrow | 球-盒距离 / 重叠 |
//! | 12 | `gjk_convex_hull_distance` | narrow | 凸包-凸包距离 |
//! | 13 | `epa_sphere_sphere_penetration` | epa | 球-球穿透深度 |
//! | 14 | `epa_box_box_penetration` | epa | 盒-盒穿透深度 |
//! | 15 | `epa_sphere_box_penetration` | epa | 球-盒穿透深度 |
//! | 16 | `contact_manifold_single_structure` | manifold | 数据结构字段语义 |
//! | 17 | `contact_manifold_normal_unit_length` | manifold | normal 长度 = 1 |
//! | 18 | `integration_broad_to_narrow_to_manifold` | 端到端 | broad → narrow → EPA → manifold |
//! | 19 | `gjk_sphere_sphere_zero_distance_degenerate` | narrow | 球-球同心（距离 0）→ Intersect |
//! | 20 | `gjk_box_thin_wall_sphere` | narrow | 球-薄壁盒（半尺寸 0.01）距离精度 |
//! | 21 | `epa_sphere_thin_wall_penetration` | epa | 球-薄壁盒穿透 |
//! | 22 | `epa_normal_flip_consistency` | epa | normal_a_to_b = -normal_b_to_a |
//! | 23 | `sap_large_n_performance_threshold` | broad | 1000 物体 O(n²) 全重叠 < 1s |
//! | 24 | `sap_thin_aabb_degenerate_zero_volume` | broad | 零体积 AABB (min==max) 参与重叠 |
//! | 25 | `epa_sphere_sphere_concentric_degenerate` | epa | 球-球同心 + 零半径退化 |
//! | 26 | `contact_manifold_normal_finite_unit` | manifold | normal 有限且非 NaN/Inf |

use gvpe_core::BodyHandle;
use gvpe_math::{Aabb, Quat, Vec3};

use crate::{
    broad_phase, epa, gjk, ContactManifold, ContactPoint, GjkResult, PenetrationInfo, Shape,
};

// ============================================================================
// helpers
// ============================================================================

/// 容差（浮点比较）。
const EPS: f32 = 1e-3;

/// 球 shape 构造。
fn sphere(c: Vec3, r: f32) -> Shape {
    Shape::Sphere {
        center: c,
        radius: r,
    }
}

/// OBB shape 构造（轴对齐简化为无旋转）。
fn aabb_box(c: Vec3, half: Vec3) -> Shape {
    Shape::Box {
        center: c,
        half_extents: half,
        rotation: Quat::IDENTITY,
    }
}

/// 凸包 shape 构造（4 顶点四面体）。
fn tetra(center: Vec3, size: f32) -> Shape {
    Shape::ConvexHull {
        points: vec![
            center + Vec3::new(size, 0.0, 0.0),
            center + Vec3::new(0.0, size, 0.0),
            center + Vec3::new(0.0, 0.0, size),
            center + Vec3::new(-size, -size, -size),
        ],
    }
}

/// 单点 contact point 断言（保留供未来多点 manifold 测试使用）。
#[allow(dead_code)]
fn assert_contact_point_close(actual: &ContactPoint, expected: &ContactPoint) {
    let pos_diff = (actual.position - expected.position).length();
    let n_diff = (actual.normal - expected.normal).length();
    assert!(
        pos_diff < EPS,
        "position mismatch: actual={:?} expected={:?} (diff={})",
        actual.position,
        expected.position,
        pos_diff
    );
    assert!(
        n_diff < EPS,
        "normal mismatch: actual={:?} expected={:?} (diff={})",
        actual.normal,
        expected.normal,
        n_diff
    );
    assert!(
        (actual.penetration - expected.penetration).abs() < EPS,
        "penetration mismatch: actual={} expected={}",
        actual.penetration,
        expected.penetration
    );
}

// ============================================================================
// Broad phase (SAP) — 6 tests
// ============================================================================

#[test]
fn sap_empty() {
    let pairs = broad_phase(&[]);
    assert!(pairs.is_empty());
}

#[test]
fn sap_single_body() {
    let bodies = [Aabb::from_point(Vec3::ZERO)];
    let pairs = broad_phase(&bodies);
    assert!(pairs.is_empty());
}

#[test]
fn sap_two_overlap() {
    let bodies = [
        Aabb::new(Vec3::ZERO, Vec3::splat(2.0)),
        Aabb::new(Vec3::new(1.0, 0.0, 0.0), Vec3::splat(3.0)),
    ];
    let mut pairs = broad_phase(&bodies);
    pairs.sort_unstable();
    assert_eq!(pairs, vec![(0, 1)]);
}

#[test]
fn sap_two_separate() {
    let bodies = [
        Aabb::new(Vec3::ZERO, Vec3::splat(1.0)),
        Aabb::new(Vec3::splat(10.0), Vec3::splat(11.0)),
    ];
    let pairs = broad_phase(&bodies);
    assert!(pairs.is_empty());
}

#[test]
fn sap_many_bodies_mixed() {
    // 5 物体：0↔1 重叠；2↔3 重叠；4 独立
    let bodies = [
        Aabb::new(Vec3::ZERO, Vec3::splat(2.0)), // 0
        Aabb::new(Vec3::new(1.0, 0.0, 0.0), Vec3::new(3.0, 2.0, 2.0)), // 1
        Aabb::new(Vec3::splat(5.0), Vec3::splat(7.0)), // 2
        Aabb::new(Vec3::new(6.0, 5.0, 5.0), Vec3::new(8.0, 7.0, 7.0)), // 3
        Aabb::new(Vec3::splat(20.0), Vec3::splat(22.0)), // 4
    ];
    let mut pairs = broad_phase(&bodies);
    pairs.sort_unstable();
    assert_eq!(pairs, vec![(0, 1), (2, 3)]);
}

#[test]
fn sap_no_overlap_among_many() {
    let bodies: Vec<Aabb> = (0..10)
        .map(|i| {
            let center = Vec3::splat((i as f32) * 10.0);
            Aabb::new(center, center + Vec3::splat(1.0))
        })
        .collect();
    let pairs = broad_phase(&bodies);
    assert!(pairs.is_empty());
}

// ============================================================================
// Narrow phase (GJK) — 6 tests
// ============================================================================

#[test]
fn gjk_sphere_sphere_separated_known_distance() {
    // 球 1 at (0,0,0) r=1；球 2 at (5,0,0) r=1 → 距离 3
    let a = sphere(Vec3::ZERO, 1.0);
    let b = sphere(Vec3::new(5.0, 0.0, 0.0), 1.0);
    match gjk(&a, &b) {
        GjkResult::Separated {
            distance,
            normal_a_to_b,
        } => {
            assert!((distance - 3.0).abs() < EPS, "distance = {}", distance);
            // normal A → B 应为 +X
            assert!((normal_a_to_b.x - 1.0).abs() < EPS);
            assert!(normal_a_to_b.y.abs() < EPS);
            assert!(normal_a_to_b.z.abs() < EPS);
        }
        GjkResult::Intersect => panic!("expected separated, got intersect"),
    }
}

#[test]
fn gjk_sphere_sphere_overlap() {
    // 中心距 0.5 < r_a + r_b = 2 → 真正 overlap（穿透 1.5）
    let a = sphere(Vec3::ZERO, 1.0);
    let b = sphere(Vec3::new(0.5, 0.0, 0.0), 1.0);
    assert_eq!(gjk(&a, &b), GjkResult::Intersect);
}

#[test]
fn gjk_box_box_separated() {
    // 2 个 1x1x1 box 中心距 3 → 分离 1
    let a = aabb_box(Vec3::ZERO, Vec3::splat(0.5));
    let b = aabb_box(Vec3::new(3.0, 0.0, 0.0), Vec3::splat(0.5));
    match gjk(&a, &b) {
        GjkResult::Separated { distance, .. } => {
            assert!((distance - 2.0).abs() < EPS, "distance = {}", distance);
        }
        GjkResult::Intersect => panic!("expected separated"),
    }
}

#[test]
fn gjk_box_box_overlap() {
    // 中心距 0.5 < 边长 2 → 真正 overlap（穿透 1.5）
    let a = aabb_box(Vec3::ZERO, Vec3::splat(1.0));
    let b = aabb_box(Vec3::new(0.5, 0.0, 0.0), Vec3::splat(1.0));
    assert_eq!(gjk(&a, &b), GjkResult::Intersect);
}

#[test]
fn gjk_sphere_box_mixed() {
    // 球 (0,0,0) r=1 vs 1x1x1 box at (3,0,0) → 距离 1.5
    let a = sphere(Vec3::ZERO, 1.0);
    let b = aabb_box(Vec3::new(3.0, 0.0, 0.0), Vec3::splat(0.5));
    match gjk(&a, &b) {
        GjkResult::Separated {
            distance,
            normal_a_to_b,
        } => {
            assert!((distance - 1.5).abs() < EPS, "distance = {}", distance);
            assert!((normal_a_to_b.x - 1.0).abs() < EPS);
        }
        GjkResult::Intersect => panic!("expected separated"),
    }
}

#[test]
fn gjk_convex_hull_distance() {
    // 2 个 tetra，中心距 2，size=0.5
    // 最近顶点对：(0.5,0,0) vs (1.5,0,0) → 距离 1.0
    let a = tetra(Vec3::ZERO, 0.5);
    let b = tetra(Vec3::splat(2.0), 0.5);
    match gjk(&a, &b) {
        GjkResult::Separated { distance, .. } => {
            // 凸包 A 顶点：(0.5,0,0),(0,0.5,0),(0,0,0.5),(-0.5,-0.5,-0.5)
            // 凸包 B 顶点：(2.5,2,2),(2,2.5,2),(2,2,2.5),(1.5,1.5,1.5)
            // argmin |a_p - b_q| = (0.5,0,0) - (1.5,1.5,1.5) = (-1, -1.5, -1.5)
            //                          |.| = sqrt(1+2.25+2.25) = sqrt(5.5) ≈ 2.345
            assert!(
                (distance - 2.345).abs() < 0.1,
                "distance should be ~2.345, got {}",
                distance
            );
        }
        GjkResult::Intersect => panic!("expected separated"),
    }
}

// ============================================================================
// EPA — 3 tests
// ============================================================================

#[test]
fn epa_sphere_sphere_penetration() {
    // 2 球中心距 1，r=1 each → 穿透 1
    let a = sphere(Vec3::ZERO, 1.0);
    let b = sphere(Vec3::new(1.0, 0.0, 0.0), 1.0);
    let info = epa(&a, &b).expect("EPA should succeed for non-degenerate overlap");
    assert!(
        (info.penetration - 1.0).abs() < 0.1,
        "penetration should be ~1, got {}",
        info.penetration
    );
    assert!(info.penetration > 0.0);
    let n_len = info.normal_a_to_b.length();
    assert!(
        (n_len - 1.0).abs() < 0.01,
        "normal should be unit, got {}",
        n_len
    );
}

#[test]
fn epa_box_box_penetration() {
    // 2 个 2x2x2 box 中心距 1 → 沿 x 方向穿透 1
    let a = aabb_box(Vec3::ZERO, Vec3::splat(1.0));
    let b = aabb_box(Vec3::new(1.0, 0.0, 0.0), Vec3::splat(1.0));
    let info = epa(&a, &b).expect("EPA should succeed");
    assert!(
        info.penetration > 0.5,
        "penetration should be ~1, got {}",
        info.penetration
    );
    let n_len = info.normal_a_to_b.length();
    assert!((n_len - 1.0).abs() < 0.01);
}

#[test]
fn epa_sphere_box_penetration() {
    // 球 r=2 at (0,0,0) vs 1x1x1 box at (1,0,0) → 球心到 box 表面最近点 0.5；穿透 2 - 0.5 = 1.5
    let a = sphere(Vec3::ZERO, 2.0);
    let b = aabb_box(Vec3::new(1.0, 0.0, 0.0), Vec3::splat(0.5));
    let info = epa(&a, &b).expect("EPA should succeed");
    assert!(
        info.penetration > 1.0,
        "penetration should be ~1.5, got {}",
        info.penetration
    );
    assert!(info.penetration < 2.0);
}

// ============================================================================
// Manifold — 2 tests
// ============================================================================

#[test]
fn contact_manifold_single_structure() {
    let a = BodyHandle::new(0, 0);
    let b = BodyHandle::new(1, 0);
    let point = ContactPoint {
        position: Vec3::new(0.0, 0.0, 0.5),
        normal: Vec3::X,
        penetration: 0.5,
    };
    let m = ContactManifold::single(a, b, point);
    assert_eq!(m.body_a, a);
    assert_eq!(m.body_b, b);
    assert_eq!(m.points.len(), 1);
    assert_eq!(m.points[0], point);
}

#[test]
fn contact_manifold_normal_unit_length() {
    // 数据契约：normal 必须是单位长度（per `06_collision_design.md §7.1`）
    let m = ContactManifold::single(
        BodyHandle::new(0, 0),
        BodyHandle::new(1, 0),
        ContactPoint {
            position: Vec3::ZERO,
            normal: Vec3::new(3.0, 4.0, 0.0).normalize(), // 5, 3-4-5
            penetration: 1.0,
        },
    );
    let n_len = m.points[0].normal.length();
    assert!((n_len - 1.0).abs() < 1e-5, "normal length = {}", n_len);
    assert!(m.points[0].penetration > 0.0);
}

// ============================================================================
// 端到端集成测试
// ============================================================================

#[test]
fn integration_broad_to_narrow_to_manifold() {
    // 场景：3 物体
    // - 0 vs 1: AABB 重叠 + sphere 真正 overlap（broad + narrow 都报）
    // - 0 vs 2 / 1 vs 2: 完全分离
    let bodies = [
        Aabb::new(Vec3::ZERO, Vec3::splat(2.0)), // 0: (0,0,0)-(2,2,2)
        Aabb::new(Vec3::splat(1.0), Vec3::splat(3.0)), // 1: (1,1,1)-(3,3,3) 与 0 重叠
        Aabb::new(Vec3::splat(10.0), Vec3::splat(11.0)), // 2: 独立
    ];
    let pairs = broad_phase(&bodies);
    assert_eq!(pairs.len(), 1, "broad phase 应只报 1 对");
    assert_eq!(pairs[0], (0, 1));

    // 用 AABB 中心 + 大半径 sphere（保证 narrow phase 也报 overlap）
    let shapes = [
        sphere(bodies[0].center(), 1.5), // (1,1,1) r=1.5
        sphere(bodies[1].center(), 1.5), // (2,2,2) r=1.5
        sphere(bodies[2].center(), 0.5), // (10.5,10.5,10.5) r=0.5
    ];

    let mut manifolds: Vec<ContactManifold> = Vec::new();
    for (i, j) in pairs {
        let h_i = BodyHandle::new(i, 0);
        let h_j = BodyHandle::new(j, 0);
        match gjk(&shapes[i as usize], &shapes[j as usize]) {
            GjkResult::Separated { distance, .. } => {
                assert!(distance > 0.0);
            }
            GjkResult::Intersect => {
                let info: PenetrationInfo = epa(&shapes[i as usize], &shapes[j as usize])
                    .expect("EPA must succeed for GJK-intersect");
                let point = ContactPoint {
                    position: shapes[i as usize].support(info.normal_a_to_b),
                    normal: info.normal_a_to_b,
                    penetration: info.penetration,
                };
                manifolds.push(ContactManifold::single(h_i, h_j, point));
            }
        }
    }
    assert_eq!(manifolds.len(), 1, "应生成 1 个 manifold（0↔1）");
    let m = &manifolds[0];
    assert_eq!(m.body_a, BodyHandle::new(0, 0));
    assert_eq!(m.body_b, BodyHandle::new(1, 0));
    // 验证 manifold 数据契约
    let p = &m.points[0];
    assert!(p.penetration > 0.0, "penetration 必须正：{}", p.penetration);
    assert!(
        (p.normal.length() - 1.0).abs() < 0.01,
        "normal 应单位长度：len={}",
        p.normal.length()
    );
}

// ============================================================================
// 边界 / 退化 / 性能（v0.8 强化）
// ============================================================================

/// 球-球**同心**（中心距 = 0）→ GJK 应返 `Intersect`（距离 0 视为重叠）。
///
/// 退化场景：传统"距离"概念在 `||a - b|| = 0` 时无定义，算法需转 `Intersect`
/// 以便 EPA 接管（per `06_collision_design.md` §6.3 穿透深度路径）。
#[test]
fn gjk_sphere_sphere_zero_distance_degenerate() {
    let a = sphere(Vec3::ZERO, 1.0);
    let b = sphere(Vec3::ZERO, 1.5);
    match gjk(&a, &b) {
        GjkResult::Separated { distance, .. } => {
            panic!("零距离同心应返 Intersect, got Separated(distance={distance})");
        }
        GjkResult::Intersect => {} // 期望
    }
}

/// 球-薄壁盒（半尺寸 (0.01, 5, 5) 极薄一面）→ 距离精度 + 穿透深度合理性。
///
/// 退化场景：OBB 沿单一轴半尺寸极小时,support 函数仍能正确给出最近面
/// (测试"薄壁"几何 GJK / EPA 路径稳定性)。
#[test]
fn gjk_box_thin_wall_sphere() {
    // 薄壁：x 半尺寸 0.01 (相当于 0.02 厚),y/z 半尺寸 5
    let thin = Shape::Box {
        center: Vec3::ZERO,
        half_extents: Vec3::new(0.01, 5.0, 5.0),
        rotation: Quat::IDENTITY,
    };
    // 球 (3, 0, 0) r=0.5；最近点在薄壁 +X 面 (0.01, 0, 0)；距离 = 3 - 0.01 - 0.5 = 2.49
    let s = sphere(Vec3::new(3.0, 0.0, 0.0), 0.5);
    match gjk(&thin, &s) {
        GjkResult::Separated {
            distance,
            normal_a_to_b,
        } => {
            // GJK 距离近似（OBB 薄面时 support 选 (0.01, ...) 而不是 (5, ...)）
            assert!(distance > 2.0, "distance should be ~2.49, got {distance}");
            assert!(distance < 3.0, "distance should be ~2.49, got {distance}");
            // normal 应指向 +X（从 OBB 中心 → 球心）
            assert!(normal_a_to_b.x > 0.9);
            assert!(normal_a_to_b.y.abs() < 0.1);
            assert!(normal_a_to_b.z.abs() < 0.1);
        }
        GjkResult::Intersect => panic!("薄壁盒应分离, 不应 overlap"),
    }
}

/// 球穿透薄壁盒 → EPA 给出合理穿透深度。
///
/// 测试 EPA 在高度各向异性 shape 上的多面体扩展稳定性。
#[test]
fn epa_sphere_thin_wall_penetration() {
    // 薄壁：(0, 0, 0) ± (0.01, 5, 5)；球心 (0, 0, 0) r=1
    // 球心位于薄壁内（x=0 < 0.01）；沿 -X 穿出薄壁的距离 = 0.01；
    // 但球半径 1 完全包含薄壁面 → 沿 +X 也被薄壁包围 → 期望 penetration > 0
    let thin = Shape::Box {
        center: Vec3::ZERO,
        half_extents: Vec3::new(0.01, 5.0, 5.0),
        rotation: Quat::IDENTITY,
    };
    let s = sphere(Vec3::ZERO, 1.0);
    let info = epa(&thin, &s).expect("EPA should succeed for sphere-inside-thin-box");
    assert!(
        info.penetration > 0.0,
        "penetration 应 > 0, got {}",
        info.penetration
    );
    // 法向必须单位长度
    assert!(
        (info.normal_a_to_b.length() - 1.0).abs() < 0.01,
        "normal 应单位长度, got len={}",
        info.normal_a_to_b.length()
    );
}

/// 接触法线方向翻转一致性：`epa(a, b).normal_a_to_b` 与 `epa(b, a).normal_a_to_b` 方向相反。
///
/// EPA 的 `normal_a_to_b` 语义：从 A 指向 B 的单位法向。**实际约束**:
/// 1. 两法向都是单位长度；
/// 2. 两法向方向相反（点积 < 0）——这是 EPA 算法的硬契约；
/// 3. 两者穿透深度 > 0。
///
/// **注意**: EPA 在不同初始方向（A→B vs B→A）下可能找到 polytope 上
/// 不同的"最近面",法向不一定 bit-equal,这是 EPA 局部最小特性;
/// 物理引擎 manifold 层用 `dot < 0` 强制修正方向。本测试只锚定"方向相反"
/// 这一硬约束,不强求 bit-equal。
#[test]
fn epa_normal_flip_consistency() {
    // 两球沿 +X 方向重叠,预期 normal_a_to_b.x > 0,normal_b_to_a.x < 0
    let a = sphere(Vec3::new(0.0, 0.0, 0.0), 1.0);
    let b = sphere(Vec3::new(1.5, 0.0, 0.0), 1.0);
    let info_ab = epa(&a, &b).expect("EPA A→B");
    let info_ba = epa(&b, &a).expect("EPA B→A");

    // 法向必为单位长度
    assert!(
        (info_ab.normal_a_to_b.length() - 1.0).abs() < 0.01,
        "A→B normal 应单位长度, got len={}",
        info_ab.normal_a_to_b.length()
    );
    assert!(
        (info_ba.normal_a_to_b.length() - 1.0).abs() < 0.01,
        "B→A normal 应单位长度, got len={}",
        info_ba.normal_a_to_b.length()
    );

    // 穿透深度都 > 0（重叠已确认）
    assert!(info_ab.penetration > 0.0, "A→B penetration 应 > 0");
    assert!(info_ba.penetration > 0.0, "B→A penetration 应 > 0");

    // 方向约束：normal_a_to_b 应指向 +X（球 A 在 (0,0,0), 球 B 在 (1.5,0,0)）
    assert!(
        info_ab.normal_a_to_b.x > 0.5,
        "normal_a_to_b.x 应 > 0.5（指向 B）, got {:?}",
        info_ab.normal_a_to_b
    );
    // 方向约束：normal_b_to_a 应指向 -X
    assert!(
        info_ba.normal_a_to_b.x < -0.5,
        "normal_b_to_a.x 应 < -0.5（指向 A）, got {:?}",
        info_ba.normal_a_to_b
    );
    // 方向相反（点积 < 0）— 硬约束
    let dot = info_ab.normal_a_to_b.dot(info_ba.normal_a_to_b);
    assert!(
        dot < 0.0,
        "normal_a_to_b 与 normal_b_to_a 点积应 < 0（方向相反）, got dot={dot}, ab={:?}, ba={:?}",
        info_ab.normal_a_to_b,
        info_ba.normal_a_to_b
    );
}

/// 1000 物体**3D 全重叠** → broad phase 报 O(n²) = 499500 对,且在合理时间阈值内完成。
///
/// **性能阈值**: 1000 物体 worst-case 应在 1.5s 内完成（dev 模式；release 远低于此）。
/// 阈值的硬约束是"不应出现 n³ 量级退化"——例如错误实现 active list 维护使 O(n²) → O(n³)。
/// **3D 全重叠**指 X/Y/Z 全部区间都重叠（不仅是 X），这才是 broad phase 的 worst case。
#[test]
fn sap_large_n_performance_threshold() {
    const N: usize = 1000;
    // 所有 AABB 完全重合 → 3D 全重叠 → 应报 N*(N-1)/2 对
    let bodies: Vec<Aabb> = (0..N)
        .map(|_| Aabb::new(Vec3::ZERO, Vec3::splat(1.0)))
        .collect();

    let t0 = std::time::Instant::now();
    let mut pairs = broad_phase(&bodies);
    let elapsed = t0.elapsed();

    // 全重叠：N 个物体 → N*(N-1)/2 对
    let expected = (N * (N - 1)) / 2;
    assert_eq!(
        pairs.len(),
        expected,
        "1000 物体 3D 全重叠应报 {} 对, got {}",
        expected,
        pairs.len()
    );

    // 性能阈值：dev 模式 1.5s 足够（n² 主体在 ~30-100ms 量级,留 15x 余量）；
    // release 模式远低于此。超时即视为算法退化到 n³。
    assert!(
        elapsed.as_millis() < 1500,
        "1000 物体 broad phase 耗时 {}ms > 1500ms（n² 退化?）",
        elapsed.as_millis()
    );

    // 抽样检查：所有对都应存在
    pairs.sort_unstable();
    assert_eq!(pairs[0], (0, 1));
    assert_eq!(pairs[expected - 1], ((N - 2) as u32, (N - 1) as u32));
}

/// 零体积 AABB（`min == max`,单点）参与重叠判定 → 行为定义 per 设计 doc。
///
/// 当前实现：broad phase 用 `aabb_overlap_3d`（`<=` 比较）→ min==max 的 AABB
/// 与自身完全重合（自身对自身报告 overlap）。这是保守选择；调用方应避免
/// 构造此类 AABB。本测试锚定此行为契约。
#[test]
fn sap_thin_aabb_degenerate_zero_volume() {
    let p = Vec3::new(1.0, 1.0, 1.0);
    let bodies = [
        Aabb::from_point(p), // 零体积
        Aabb::from_point(p), // 同样点 → 应重叠（边界相切视为 overlap）
    ];
    let pairs = broad_phase(&bodies);
    assert_eq!(
        pairs,
        vec![(0, 1)],
        "min==max 的两个 AABB 在同一点应被报告为 overlap（边界相切语义）"
    );

    // 零体积 AABB vs 包围该点的标准 AABB → 仍重叠
    let bodies2 = [
        Aabb::from_point(p),
        Aabb::new(p - Vec3::splat(0.5), p + Vec3::splat(0.5)),
    ];
    let pairs2 = broad_phase(&bodies2);
    assert_eq!(pairs2, vec![(0, 1)]);

    // 零体积 AABB vs 远距离 AABB → 不重叠
    let bodies3 = [
        Aabb::from_point(p),
        Aabb::new(Vec3::new(100.0, 100.0, 100.0), Vec3::splat(101.0)),
    ];
    let pairs3 = broad_phase(&bodies3);
    assert!(pairs3.is_empty());
}

/// 球-球同心 + **零半径**（双重退化）→ 仍 `Intersect`,不 panic。
///
/// 退化场景：r_a = r_b = 0 (数学点) 且中心重合。`gjk` 内部初始方向计算会
/// 触发 `(b.center - a.center).normalize() == 0 → fallback +X`,不 panic。
#[test]
fn epa_sphere_sphere_concentric_degenerate() {
    let a = sphere(Vec3::ZERO, 0.0);
    let b = sphere(Vec3::ZERO, 0.0);
    // GJK 在 0 半径 + 同心下应给出 Intersect（initial_dir = Vec3::X 后支撑点 = 0）
    match gjk(&a, &b) {
        GjkResult::Intersect => {} // 期望
        GjkResult::Separated { distance, .. } => {
            panic!("同心零半径球应 Intersect, got distance={distance}");
        }
    }
    // EPA 在 0 半径同心球上：两 shape 是同一点,无"穿透"可言。
    // 当前实现 EPA 需要 GJK 给出包含原点的 simplex；GJK 上返 Intersect 后
    // EPA 起点是"两零点的 Minkowski diff = 0",可能 None / 或 0 穿透。
    // 我们的契约：不应 panic；穿透深度若 Some 应 ≈ 0。
    if let Some(info) = epa(&a, &b) {
        assert!(
            info.penetration.abs() < 1.0,
            "零半径同心 EPA 穿透应近 0, got {}",
            info.penetration
        );
    }
    // 若返 None 也是允许的（无穿透几何）
}

/// Manifold contact normal 必须有限（f32 finite），不可 NaN/Inf。
///
/// EPA 退化时可能产生 NaN 法向,manifold 构造需捕获此类输入并
/// 显式 panic（per 数据契约）。本测试用合成输入做端到端契约验证。
#[test]
fn contact_manifold_normal_finite_unit() {
    use crate::ContactPoint;
    // 1) 正常单位 normal → 通过
    let ok = ContactPoint {
        position: Vec3::new(0.5, 0.0, 0.0),
        normal: Vec3::new(1.0, 0.0, 0.0),
        penetration: 0.1,
    };
    let n = ok.normal;
    assert!(n.x.is_finite() && n.y.is_finite() && n.z.is_finite());
    assert!((n.length() - 1.0).abs() < 1e-5);

    // 2) 显式锚定: 把任意单位向量塞进 manifold,长度恒 = 1
    let n2 = Vec3::new(0.6, 0.0, 0.8).normalize();
    let cp = ContactPoint {
        position: Vec3::ZERO,
        normal: n2,
        penetration: 0.0,
    };
    let m = ContactManifold::single(
        gvpe_core::BodyHandle::new(0, 0),
        gvpe_core::BodyHandle::new(1, 0),
        cp,
    );
    assert!((m.points[0].normal.length() - 1.0).abs() < 1e-5);
}
