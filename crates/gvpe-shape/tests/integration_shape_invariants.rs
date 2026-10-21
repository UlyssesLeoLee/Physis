//! `gvpe-shape` 回归 —— 局部 AABB 不变量 + `ShapeHandle` 共享语义。
//!
//! 背景：`gvpe-shape` 此前**没有集成测试文件**（回归覆盖全部塞在 `src/tests.rs`
//! 单元测试模块里）。本文件以"crate 外部调用方视角"重建不变量基线。
//!
//! 覆盖的不变量：
//! - **containment**：局部 AABB 必须包住形状的所有采样点（broad phase 正确性前提）。
//! - **tightness**：局部 AABB 半尺寸必须等于解析值（不是"差不多大"）。
//! - **scaling**：线性尺寸缩放 `k` 倍 → AABB 半尺寸同步缩放 `k` 倍、AABB 体积缩放 `k³` 倍。
//! - **centroid**：中心对称形状的 AABB 中心 == 形状局部原点。
//! - **trait object 派发**：`&dyn Shape` 上的 `shape_type` / `local_aabb` 与具体类型一致。
//! - **`ShapeHandle` 共享语义**：`Arc` 强引用计数随 clone / drop 增减，多个句柄共享同一资产。
//! - **`ConvexHull`**：`local_aabb` == `Aabb::from_points`（点集包围盒）。
//! - **`Plane`**：保守 AABB 与 `normal` / `offset` 无关。
//!
//! 已知缺口另立文件：`known_gap_plane_aabb_constant.rs`。

// 测试模块 lint 集中允许：与 `crates/gvpe-core/tests/integration_profile_runtime.rs` 同段说明
#![allow(dead_code)]
#![allow(unused_variables)]
#![allow(unused_parens)]
#![allow(missing_docs)]
#![allow(clippy::float_cmp)]
// suboptimal_flops 会建议把 `h + r * s` 改写成 `r.mul_add(s, h)` —— 但 mul_add 是
// **融合乘加**，舍入结果与被测实现的 `h + r * s` 不同；本测试要镜像实现的算术，
// 改成 mul_add 会让边界点的包含判定漂移。故在此显式豁免。
#![allow(clippy::suboptimal_flops)]
#![allow(clippy::cast_possible_wrap)]
#![allow(clippy::cast_lossless)]
#![allow(clippy::cast_sign_loss)]
#![allow(clippy::many_single_char_names)]
#![allow(clippy::uninlined_format_args)]
#![allow(clippy::collection_is_never_read)]
#![allow(clippy::double_parens)]
#![allow(clippy::redundant_closure)]
#![allow(clippy::redundant_closure_for_method_calls)]
#![allow(clippy::needless_borrow)]
#![allow(clippy::too_many_lines)]
#![allow(clippy::items_after_statements)]
#![allow(clippy::doc_markdown)]
#![allow(clippy::unnecessary_cast)]
#![allow(clippy::match_wildcard_for_single_variants)]
#![allow(clippy::missing_const_for_fn)]

use std::sync::Arc;

use gvpe_math::{Aabb, Vec3};
use gvpe_shape::{Box3, Capsule, ConvexHull, Plane, Shape, ShapeHandle, ShapeType, Sphere};

/// 浮点容差。
const EPS: f32 = 1e-5;

/// 球面采样点（轴向 6 点 + 3 组 `0.6² + 0.8² = 1` 型点）。
fn sphere_surface_points(r: f32) -> Vec<Vec3> {
    let mut pts = vec![
        Vec3::new(r, 0.0, 0.0),
        Vec3::new(-r, 0.0, 0.0),
        Vec3::new(0.0, r, 0.0),
        Vec3::new(0.0, -r, 0.0),
        Vec3::new(0.0, 0.0, r),
        Vec3::new(0.0, 0.0, -r),
    ];
    for (a, b) in [(0.6_f32, 0.8_f32), (0.8, 0.6), (-0.6, 0.8)] {
        pts.push(Vec3::new(a * r, b * r, 0.0));
        pts.push(Vec3::new(0.0, a * r, b * r));
        pts.push(Vec3::new(b * r, 0.0, a * r));
    }
    pts
}

/// 胶囊表面采样点（圆柱段侧面 + 两端半球赤道 / 极点 / 45°）。
fn capsule_surface_points(r: f32, h: f32) -> Vec<Vec3> {
    let mut pts = Vec::new();
    for y in [-h, 0.0, h] {
        pts.push(Vec3::new(r, y, 0.0));
        pts.push(Vec3::new(0.0, y, r));
        pts.push(Vec3::new(-r, y, 0.0));
    }
    // sin(45°) = FRAC_1_SQRT_2。写常量而非字面量：clippy::approx_constant 要求用常量名，
    // 且 0.707_106_78_f32 与 FRAC_1_SQRT_2 舍入到**同一个** f32（间距 2.98e-8，
    // 差 1.09e-8 < 半间距），数值完全等价。
    let s = std::f32::consts::FRAC_1_SQRT_2;
    for sign in [1.0_f32, -1.0] {
        pts.push(Vec3::new(0.0, sign * (h + r), 0.0));
        pts.push(Vec3::new(r, sign * h, 0.0));
        pts.push(Vec3::new(r * s, sign * (h + r * s), 0.0));
    }
    pts
}

/// 盒 8 个角点。
fn box3_corners(he: [f32; 3]) -> Vec<Vec3> {
    let mut pts = Vec::new();
    for sx in [-1.0_f32, 1.0] {
        for sy in [-1.0_f32, 1.0] {
            for sz in [-1.0_f32, 1.0] {
                pts.push(Vec3::new(sx * he[0], sy * he[1], sz * he[2]));
            }
        }
    }
    pts
}

/// AABB 体积（用于缩放律断言）。
fn aabb_volume(a: Aabb) -> f32 {
    let he = a.half_extents();
    (2.0 * he.x) * (2.0 * he.y) * (2.0 * he.z)
}

/// 断言 AABB 包住所有采样点。
fn assert_contains_all(aabb: Aabb, pts: &[Vec3], ctx: &str) {
    for p in pts {
        assert!(aabb.contains(*p), "{ctx}: AABB {aabb:?} 未包住表面点 {p:?}");
    }
}

/// 断言两个 AABB 的半尺寸在容差内逐分量相等。
fn assert_half_extents_eq(actual: Vec3, expected: Vec3, ctx: &str) {
    assert!(
        (actual.x - expected.x).abs() < EPS
            && (actual.y - expected.y).abs() < EPS
            && (actual.z - expected.z).abs() < EPS,
        "{ctx}: 半尺寸 {actual:?} != 期望 {expected:?}"
    );
}

// ============================================================================
// containment：局部 AABB 必须包住形状所有采样点
// ============================================================================

#[test]
fn sphere_local_aabb_contains_all_surface_points() {
    for r in [0.5_f32, 1.0, 2.5] {
        let s = Sphere::new(r);
        let aabb = s.local_aabb();
        let pts = sphere_surface_points(r);
        assert_eq!(pts.len(), 15);
        assert_contains_all(aabb, &pts, &format!("sphere r={r}"));
    }
}

#[test]
fn box3_local_aabb_contains_all_corners() {
    for he in [[1.0_f32, 2.0, 3.0], [0.5, 0.5, 0.5], [4.0, 0.25, 1.75]] {
        let b = Box3::new(he);
        let aabb = b.local_aabb();
        let pts = box3_corners(he);
        assert_eq!(pts.len(), 8);
        assert_contains_all(aabb, &pts, &format!("box3 he={he:?}"));
    }
}

#[test]
fn capsule_local_aabb_contains_all_surface_points() {
    for (r, h) in [(0.5_f32, 1.0_f32), (0.25, 0.0), (1.0, 2.5)] {
        let c = Capsule::new(r, h);
        let aabb = c.local_aabb();
        let pts = capsule_surface_points(r, h);
        assert_eq!(pts.len(), 15);
        assert_contains_all(aabb, &pts, &format!("capsule r={r} h={h}"));
    }
}

#[test]
fn convex_hull_local_aabb_contains_all_points() {
    let pts: Vec<Vec3> = vec![
        Vec3::new(-1.0, -1.0, -1.0),
        Vec3::new(1.0, -1.0, -1.0),
        Vec3::new(-1.0, 1.0, -1.0),
        Vec3::new(1.0, 1.0, -1.0),
        Vec3::new(-1.0, -1.0, 1.0),
        Vec3::new(1.0, -1.0, 1.0),
        Vec3::new(-1.0, 1.0, 1.0),
        Vec3::new(1.0, 1.0, 1.0),
    ];
    let hull = ConvexHull::new(Arc::from(pts.clone().into_boxed_slice())).expect("8 points OK");
    let aabb = hull.local_aabb();
    assert_contains_all(aabb, &pts, "convex hull cube");
    // local_aabb 必须等于点集的包围盒
    assert_eq!(aabb, Aabb::from_points(&pts).expect("非空点集"));
    assert_eq!(hull.num_points(), 8);
}

// ============================================================================
// tightness：局部 AABB 半尺寸 == 解析值
// ============================================================================

#[test]
fn local_aabb_half_extents_match_analytic_values() {
    // 球：半尺寸 == r
    assert_half_extents_eq(
        Sphere::new(2.5).local_aabb().half_extents(),
        Vec3::splat(2.5),
        "sphere r=2.5",
    );
    // 盒：半尺寸 == (hx, hy, hz)
    assert_half_extents_eq(
        Box3::new([1.0, 2.0, 3.0]).local_aabb().half_extents(),
        Vec3::new(1.0, 2.0, 3.0),
        "box3 he=(1,2,3)",
    );
    // 胶囊：半尺寸 == (r, h + r, r)
    assert_half_extents_eq(
        Capsule::new(0.5, 1.0).local_aabb().half_extents(),
        Vec3::new(0.5, 1.5, 0.5),
        "capsule r=0.5 h=1.0",
    );
}

#[test]
fn sphere_local_aabb_extreme_points_sit_exactly_on_boundary() {
    // 紧致性：球的 ±r 轴向极值点必须正好落在 AABB 边界上（不是"在内部"）。
    let r = 2.5_f32;
    let aabb = Sphere::new(r).local_aabb();
    assert_eq!(aabb.max, Vec3::new(r, r, r));
    assert_eq!(aabb.min, Vec3::new(-r, -r, -r));
    // 边界点被 contains 判定为在内（闭区间语义）
    assert!(aabb.contains(Vec3::new(r, 0.0, 0.0)));
    assert!(aabb.contains(Vec3::new(0.0, -r, 0.0)));
}

#[test]
fn capsule_total_length_matches_aabb_y_extent() {
    // 胶囊的 AABB Y 向总长必须等于 total_length()（2 * (h + r)）。
    for (r, h) in [(0.5_f32, 1.0_f32), (0.25, 0.0), (1.0, 2.5)] {
        let c = Capsule::new(r, h);
        let aabb = c.local_aabb();
        let y_extent = aabb.max.y - aabb.min.y;
        assert!(
            (y_extent - c.total_length()).abs() < EPS,
            "capsule r={r} h={h}: AABB Y 向 {y_extent} != total_length {}",
            c.total_length()
        );
    }
}

// ============================================================================
// scaling：尺寸缩放 k 倍 → AABB 半尺寸 ×k、体积 ×k³
// ============================================================================

#[test]
fn local_aabb_scales_linearly_with_shape_dimensions() {
    // k 取 2 的幂，保证 f32 乘法逐位精确（不引入舍入噪声）。
    for k in [0.5_f32, 2.0, 4.0] {
        // 球
        let base = Sphere::new(0.5).local_aabb();
        let scaled = Sphere::new(0.5 * k).local_aabb();
        assert_half_extents_eq(
            scaled.half_extents(),
            base.half_extents() * k,
            &format!("sphere k={k}"),
        );

        // 盒
        let base = Box3::new([1.0, 2.0, 3.0]).local_aabb();
        let scaled = Box3::new([1.0 * k, 2.0 * k, 3.0 * k]).local_aabb();
        assert_half_extents_eq(
            scaled.half_extents(),
            base.half_extents() * k,
            &format!("box3 k={k}"),
        );

        // 胶囊
        let base = Capsule::new(0.5, 1.0).local_aabb();
        let scaled = Capsule::new(0.5 * k, 1.0 * k).local_aabb();
        assert_half_extents_eq(
            scaled.half_extents(),
            base.half_extents() * k,
            &format!("capsule k={k}"),
        );
    }
}

#[test]
fn local_aabb_volume_scales_cubically() {
    for k in [0.5_f32, 2.0, 4.0] {
        let base = Sphere::new(0.5).local_aabb();
        let scaled = Sphere::new(0.5 * k).local_aabb();
        let ratio = aabb_volume(scaled) / aabb_volume(base);
        let expected = k * k * k;
        assert!(
            (ratio - expected).abs() < 1e-4,
            "sphere k={k}: 体积比 {ratio} != k³ {expected}"
        );

        let base = Box3::new([1.0, 2.0, 3.0]).local_aabb();
        let scaled = Box3::new([1.0 * k, 2.0 * k, 3.0 * k]).local_aabb();
        let ratio = aabb_volume(scaled) / aabb_volume(base);
        assert!(
            (ratio - expected).abs() < 1e-4,
            "box3 k={k}: 体积比 {ratio} != k³ {expected}"
        );
    }
}

#[test]
fn sphere_aabb_volume_over_shape_volume_is_six_over_pi() {
    // 球的局部 AABB 是外接立方体，体积比 = (2r)³ / (4/3·π·r³) = 6/π。
    // 这把"AABB 保守但非最小体积"钉成可核对的数值。
    let r = 1.0_f32;
    let aabb = Sphere::new(r).local_aabb();
    let sphere_volume = 4.0 / 3.0 * std::f32::consts::PI * r * r * r;
    let ratio = aabb_volume(aabb) / sphere_volume;
    let expected = 6.0 / std::f32::consts::PI;
    assert!(
        (ratio - expected).abs() < 1e-4,
        "球 AABB/球体积比 {ratio} != 6/π {expected}"
    );
}

// ============================================================================
// centroid：中心对称形状的 AABB 中心 == 局部原点
// ============================================================================

#[test]
fn centrally_symmetric_shapes_have_aabb_center_at_origin() {
    assert_eq!(Sphere::new(2.5).local_aabb().center(), Vec3::ZERO);
    assert_eq!(Box3::new([1.0, 2.0, 3.0]).local_aabb().center(), Vec3::ZERO);
    assert_eq!(Capsule::new(0.5, 1.0).local_aabb().center(), Vec3::ZERO);
}

// ============================================================================
// trait object 派发一致性
// ============================================================================

#[test]
fn trait_object_dispatch_matches_concrete_implementation() {
    let sphere = Sphere::new(1.5);
    let dynamic: &dyn Shape = &sphere;
    assert_eq!(dynamic.shape_type(), ShapeType::Sphere);
    assert_eq!(dynamic.local_aabb(), sphere.local_aabb());

    let b = Box3::new([1.0, 2.0, 3.0]);
    let dynamic: &dyn Shape = &b;
    assert_eq!(dynamic.shape_type(), ShapeType::Box3);
    assert_eq!(dynamic.local_aabb(), b.local_aabb());

    let c = Capsule::new(0.5, 1.0);
    let dynamic: &dyn Shape = &c;
    assert_eq!(dynamic.shape_type(), ShapeType::Capsule);
    assert_eq!(dynamic.local_aabb(), c.local_aabb());

    let p = Plane::new(Vec3::Y, 0.0);
    let dynamic: &dyn Shape = &p;
    assert_eq!(dynamic.shape_type(), ShapeType::Plane);
    assert_eq!(dynamic.local_aabb(), p.local_aabb());
}

#[test]
fn shape_handle_is_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<ShapeHandle>();
}

// ============================================================================
// ShapeHandle 的 Arc 共享语义
// ============================================================================

#[test]
fn shape_handle_strong_count_tracks_clone_and_drop() {
    let handle = ShapeHandle::new(Sphere::new(1.0));
    assert_eq!(handle.strong_count(), 1);

    let c1 = handle.clone();
    assert_eq!(handle.strong_count(), 2);
    let c2 = handle.clone();
    assert_eq!(handle.strong_count(), 3);

    // 多个句柄共享同一份资产：AABB 完全一致。
    assert_eq!(c1.as_shape().local_aabb(), handle.as_shape().local_aabb());
    assert_eq!(c2.as_shape().local_aabb(), handle.as_shape().local_aabb());

    drop(c1);
    assert_eq!(handle.strong_count(), 2);
    drop(c2);
    assert_eq!(handle.strong_count(), 1);
}

#[test]
fn shape_handle_from_arc_shares_asset_across_handles() {
    // 加载器场景：一次解析 → Arc<Sphere> → 多个 ShapeHandle 共享同一资产。
    let asset = Arc::new(Box3::cube(0.5));
    let h1 = ShapeHandle::from_arc(Arc::clone(&asset));
    let h2 = ShapeHandle::from_arc(Arc::clone(&asset));
    // asset(1) + h1(1) + h2(1) = 3
    assert_eq!(Arc::strong_count(&asset), 3);
    assert_eq!(h1.strong_count(), 3);
    assert_eq!(h2.strong_count(), 3);
    assert_eq!(h1.as_shape().shape_type(), ShapeType::Box3);
    assert_eq!(h2.as_shape().local_aabb(), Box3::cube(0.5).local_aabb());
}

// ============================================================================
// Plane：保守 AABB 与 normal / offset 无关
// ============================================================================

#[test]
fn plane_local_aabb_is_independent_of_normal_and_offset() {
    // 文档契约：局部 AABB 退化为固定的保守立方体，与 `normal` / `offset` 无关。
    let a = Plane::new(Vec3::Y, 0.0).local_aabb();
    let b = Plane::new(Vec3::new(1.0, 0.0, 0.0), 123.5).local_aabb();
    let c = Plane::new(Vec3::new(0.0, 0.0, -1.0), -42.0).local_aabb();
    assert_eq!(a, b);
    assert_eq!(a, c);
    // 保守立方体仍然包住原点（broad phase 不漏掉原点附近的物体）。
    assert!(a.contains(Vec3::ZERO));
    // 半尺寸是 1 km 量级（常量的具体数值见 known_gap_plane_aabb_constant.rs）。
    assert!(
        a.half_extents().x > 1.0e5 && a.half_extents().x < 1.0e7,
        "plane AABB 半尺寸 {} 应在 1 km 量级",
        a.half_extents().x
    );
}
