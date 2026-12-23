//! `gvpe-constraint` 测试。
//!
//! 分组：接触翻译正确性 / 退化鲁棒 / 确定性（顺序不变性）/ warm-start /
//! 帧级批量构建 / 关节行 / 求解器对接 / property-based。
//!
//! `float_cmp` 口径（per 仓约定）：
//! - **按精确构造的值**（bias、行边界、雅可比分量、摩擦上下界）→ 逐位比较 +
//!   函数级 `#[allow(clippy::float_cmp)]` + 同行理由注释（这些值由
//!   `0 / 0.5 / 1` 等可精确表示的常量构造，且相等性本身就是确定性契约）；
//! - **计算结果**（单位化、叉积、旋转、求解器速度）→ 带容差的比较。

use core::cmp::Ordering;

use gvpe_collision::{ContactManifold, ContactPoint, PenetrationInfo};
use gvpe_core::BodyHandle;
use gvpe_math::{Quat, Vec3};
use gvpe_solver::{BodySlab, ConstraintRow, Island, Solver, SolverConfig};
use pretty_assertions::assert_eq;
use proptest::prelude::*;

use super::*;

// ============================================================================
// 辅助
// ============================================================================

fn h(i: u32) -> BodyHandle {
    BodyHandle::new(i, 0)
}

fn pnt(position: Vec3, normal: Vec3, penetration: f32) -> ContactPoint {
    ContactPoint {
        position,
        normal,
        penetration,
    }
}

/// 精确可表示的配置：`bias = ±0.5 * C / 0.5 = ±C`（无浮点误差）。
fn exact_contact_cfg() -> ContactConfig {
    ContactConfig {
        bias_beta: 0.5,
        dt: 0.5,
        mu: 0.5,
        max_penetration: 1.0,
    }
}

fn exact_joint_cfg() -> JointConfig {
    JointConfig {
        bias_beta: 0.5,
        dt: 0.5,
    }
}

/// A 在原点、B 在 `(2, 0, 0)`，接触点 `(1, 0.5, 0)`，法向 `+Y`。
///
/// 由此 `r_a = (1, 0.5, 0)`、`r_b = (-1, 0.5, 0)`（可精确表示的二进制小数），
/// `r_a × n = (0, 0, 1)`、`r_b × n = (0, 0, -1)`，用于逐位断言雅可比。
fn standard_manifold(penetration: f32) -> ContactManifold {
    ContactManifold::single(
        h(0),
        h(1),
        pnt(Vec3::new(1.0, 0.5, 0.0), Vec3::Y, penetration),
    )
}

fn standard_anchors() -> ContactAnchors {
    ContactAnchors::new(Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0))
}

/// 流形的确定性位置快照（只依赖 `body_a`，故规范化重排后仍然对位）。
fn anchors_of(m: &ContactManifold) -> ContactAnchors {
    ContactAnchors::new(Vec3::ZERO, Vec3::new(m.body_a.index as f32, 0.0, 0.0))
}

fn slab_with_bodies(specs: &[(f32, Vec3)]) -> (BodySlab, Vec<BodyHandle>) {
    let mut bodies = BodySlab::with_capacity(specs.len());
    let mut handles = Vec::with_capacity(specs.len());
    for &(mass, position) in specs {
        let (handle, _slot) = bodies
            .insert_dynamic(mass, [1.0, 1.0, 1.0])
            .expect("slab 容量足够");
        bodies
            .get_mut(handle)
            .expect("刚插入的 body 应可取到")
            .position = position;
        handles.push(handle);
    }
    (bodies, handles)
}

fn approx_eq(got: Vec3, want: Vec3, tol: f32) {
    assert!(
        (got - want).length() <= tol,
        "got {got:?} want {want:?} (tol {tol})"
    );
}

fn lin(row: &ConstraintRow) -> Vec3 {
    Vec3::new(row.jacobian[0], row.jacobian[1], row.jacobian[2])
}

// ============================================================================
// 一、接触翻译正确性
// ============================================================================

#[test]
fn single_point_emits_three_rows() {
    let c = ContactConstraint::build(
        &standard_manifold(0.25),
        standard_anchors(),
        &exact_contact_cfg(),
    );

    assert_eq!(c.len(), 3);
    assert_eq!(c.rows().len(), 3);
    assert_eq!(c.point_count(), 1);
    assert_eq!(c.keys(), [ContactKey::new(h(0), h(1), 0)].as_slice());
    assert_eq!(c.body_a(), h(0));
    assert_eq!(c.body_b(), h(1));
    assert_eq!(c.stats().contacts_accepted, 1);
    assert_eq!(c.stats().contacts_skipped, 0);
    assert_eq!(c.stats().contacts_sanitized, 0);
    assert!(!c.is_empty());
    assert!(!c.stats().has_degenerate());
}

/// 法向行的雅可比必须与 `ConstraintRow::contact_normal` 的布局逐位一致：
/// `J_a_lin = -n`、`J_a_ang = -(r_a × n)`、`J_b_lin = +n`、`J_b_ang = +(r_b × n)`。
#[test]
// 逐位比较是确定性契约：分量由 0 / 1 / 2 / 0.5 等可精确表示的输入构造。
#[allow(clippy::float_cmp)]
fn normal_row_jacobian_matches_contact_layout() {
    let c = ContactConstraint::build(
        &standard_manifold(0.0),
        standard_anchors(),
        &exact_contact_cfg(),
    );
    let row = c.normal_row(0).expect("1 个接触点");

    assert_eq!(row.body_a, h(0));
    assert_eq!(row.body_b, h(1));
    // J_a_lin = -n = (0, -1, 0)
    assert_eq!(&row.jacobian[0..3], &[0.0, -1.0, 0.0]);
    // J_a_ang = -(r_a × n) = -(0, 0, 1)
    assert_eq!(&row.jacobian[3..6], &[0.0, 0.0, -1.0]);
    // J_b_lin = +n = (0, 1, 0)
    assert_eq!(&row.jacobian[6..9], &[0.0, 1.0, 0.0]);
    // J_b_ang = +(r_b × n) = (0, 0, -1)
    assert_eq!(&row.jacobian[9..12], &[0.0, 0.0, -1.0]);
}

/// 法向行是**单边**行（只推不拉）：`lower = 0`、`upper = +inf`；compliance 恒 0。
#[test]
// `lower = 0.0` / `compliance = 0.0` 是按契约精确写入的常量。
#[allow(clippy::float_cmp)]
fn normal_row_bounds_are_unilateral() {
    let c = ContactConstraint::build(
        &standard_manifold(0.1),
        standard_anchors(),
        &exact_contact_cfg(),
    );
    let row = c.normal_row(0).expect("1 个接触点");
    assert_eq!(row.lower, 0.0);
    assert!(row.upper.is_infinite() && row.upper.is_sign_positive());
    assert_eq!(row.compliance, 0.0);
}

/// `bias = -bias_beta * depth / dt`（`0.5 * 0.5 / 0.5 = 0.5`，可精确表示）。
#[test]
// bias 由三个二进制精确值构造，逐位比较无误差。
#[allow(clippy::float_cmp)]
fn normal_row_bias_matches_baumgarte_formula() {
    let c = ContactConstraint::build(
        &standard_manifold(0.5),
        standard_anchors(),
        &exact_contact_cfg(),
    );
    assert_eq!(c.normal_row(0).expect("行").bias, -0.5);
}

#[test]
// 零穿透的定义值就是精确 0.0。
#[allow(clippy::float_cmp)]
fn zero_penetration_yields_zero_bias() {
    let c = ContactConstraint::build(
        &standard_manifold(0.0),
        standard_anchors(),
        &exact_contact_cfg(),
    );
    assert_eq!(c.normal_row(0).expect("行").bias, 0.0);
    // 零穿透仍产出 3 行（行数是契约，不随深度变化）
    assert_eq!(c.len(), 3);
}

#[test]
// 夹紧后的定义值是精确 0.0。
#[allow(clippy::float_cmp)]
fn negative_penetration_is_clamped_to_zero() {
    let c = ContactConstraint::build(
        &standard_manifold(-1.0),
        standard_anchors(),
        &exact_contact_cfg(),
    );
    assert_eq!(c.normal_row(0).expect("行").bias, 0.0);
    assert_eq!(c.stats().contacts_accepted, 1);
}

#[test]
// 截断后 bias = 0.5 * 0.25 / 0.5 = 0.25，二进制精确。
#[allow(clippy::float_cmp)]
fn deep_penetration_is_truncated_at_max_penetration() {
    let cfg = ContactConfig {
        max_penetration: 0.25,
        ..exact_contact_cfg()
    };
    let c = ContactConstraint::build(&standard_manifold(10.0), standard_anchors(), &cfg);
    assert_eq!(c.normal_row(0).expect("行").bias, -0.25);
}

#[test]
// 非有限深度按定义值 0.0 处理。
#[allow(clippy::float_cmp)]
fn non_finite_penetration_is_sanitized_to_zero() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let c = ContactConstraint::build(
            &standard_manifold(bad),
            standard_anchors(),
            &exact_contact_cfg(),
        );
        assert_eq!(c.normal_row(0).expect("行").bias, 0.0);
        assert_eq!(c.stats().contacts_sanitized, 1);
        assert_eq!(c.stats().contacts_accepted, 1);
    }
}

#[test]
// 退化 dt 的定义值是精确 0.0 bias。
#[allow(clippy::float_cmp)]
fn non_finite_or_non_positive_dt_yields_zero_bias() {
    for bad_dt in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let cfg = ContactConfig {
            dt: bad_dt,
            ..exact_contact_cfg()
        };
        let c = ContactConstraint::build(&standard_manifold(0.5), standard_anchors(), &cfg);
        assert_eq!(c.normal_row(0).expect("行").bias, 0.0);
    }
}

/// 非单位法向必须先单位化再进雅可比（`(2, 0, 0)` → `(1, 0, 0)`）。
#[test]
// 单位化后 2.0 / 2.0 = 1.0 是二进制精确值。
#[allow(clippy::float_cmp)]
fn non_unit_normal_is_normalized() {
    let m = ContactManifold::single(
        h(0),
        h(1),
        pnt(Vec3::new(1.0, 0.5, 0.0), Vec3::new(2.0, 0.0, 0.0), 0.0),
    );
    let c = ContactConstraint::build(&m, standard_anchors(), &exact_contact_cfg());
    let row = c.normal_row(0).expect("行");
    assert_eq!(&row.jacobian[0..3], &[-1.0, 0.0, 0.0]);
    assert_eq!(&row.jacobian[6..9], &[1.0, 0.0, 0.0]);
}

/// 4 点流形 → 12 行，且键与法向行下标对齐（`3 * i`）。
#[test]
fn four_point_manifold_emits_twelve_rows_with_aligned_keys() {
    let points = [
        pnt(Vec3::new(1.0, 0.5, 0.0), Vec3::Y, 0.1),
        pnt(Vec3::new(1.0, 0.5, 0.5), Vec3::Y, 0.2),
        pnt(Vec3::new(1.5, 0.5, 0.0), Vec3::Y, 0.3),
        pnt(Vec3::new(1.5, 0.5, 0.5), Vec3::Y, 0.4),
    ];
    let m = ContactManifold::multi(h(0), h(1), &points);
    let c = ContactConstraint::build(&m, standard_anchors(), &exact_contact_cfg());

    assert_eq!(c.len(), 12);
    assert_eq!(c.point_count(), 4);
    for i in 0..4 {
        assert_eq!(c.keys()[i].point_index, i as u32);
        assert!(c.normal_row(i).is_some());
        assert!(c.friction_rows(i).is_some());
    }
    assert_eq!(c.stats().contacts_accepted, 4);
}

/// 摩擦行：与法向正交、单位长度、`bias = 0`、冷启动零宽度边界。
#[test]
// 摩擦行的 bias 是构造写入的常量 0.0。
#[allow(clippy::float_cmp)]
fn friction_rows_are_orthonormal_to_normal_and_zero_bias() {
    let c = ContactConstraint::build(
        &standard_manifold(0.5),
        standard_anchors(),
        &exact_contact_cfg(),
    );
    let normal_row = c.normal_row(0).expect("行");
    let [t1_row, t2_row] = c.friction_rows(0).expect("两条摩擦行");

    // `friction_tangent` 令 `J_a_lin = -t`，故行内线性块取负还原切向。
    let t1 = -lin(t1_row);
    let t2 = -lin(t2_row);
    let n = -lin(normal_row);

    assert_eq!(t1_row.bias, 0.0);
    assert_eq!(t2_row.bias, 0.0);
    // 复刻 `gvpe_solver::tangent_pair` 的选轴规则（+Y 法向 → 种子 X）
    approx_eq(t1, n.cross(Vec3::X), 1e-6);
    approx_eq(t2, n.cross(t1), 1e-6);
    assert!(t1.dot(n).abs() <= 1e-6);
    assert!(t2.dot(n).abs() <= 1e-6);
    assert!((t1.length() - 1.0).abs() <= 1e-6);
    assert!((t2.length() - 1.0).abs() <= 1e-6);
}

#[test]
// 冷启动摩擦边界是精确 0.0 / 0.0。
#[allow(clippy::float_cmp)]
fn cold_start_friction_rows_have_zero_width_bounds() {
    let c = ContactConstraint::build(
        &standard_manifold(0.5),
        standard_anchors(),
        &exact_contact_cfg(),
    );
    for row in c.friction_rows(0).expect("摩擦行") {
        assert_eq!(row.lower, 0.0);
        assert_eq!(row.upper, 0.0);
        assert_eq!(row.lambda, 0.0);
    }
}

#[test]
// mu 退化时摩擦边界是精确 0.0。
#[allow(clippy::float_cmp)]
fn zero_or_invalid_mu_gives_zero_width_friction() {
    for mu in [0.0, -1.0, f32::NAN] {
        let cfg = ContactConfig {
            mu,
            ..exact_contact_cfg()
        };
        let c = ContactConstraint::build(&standard_manifold(0.5), standard_anchors(), &cfg);
        for row in c.friction_rows(0).expect("摩擦行") {
            assert_eq!(row.lower, 0.0);
            assert_eq!(row.upper, 0.0);
        }
    }
}

#[test]
fn build_single_point_rows_helper_matches_build() {
    let point = pnt(Vec3::new(1.0, 0.5, 0.0), Vec3::Y, 0.5);
    let rows = build_single_point_rows(h(0), h(1), point, standard_anchors(), &exact_contact_cfg());
    let expected = ContactConstraint::build(
        &ContactManifold::single(h(0), h(1), point),
        standard_anchors(),
        &exact_contact_cfg(),
    );
    assert_eq!(rows, expected.rows().to_vec());
}

#[test]
fn from_penetration_builds_single_point_constraint() {
    let info = PenetrationInfo {
        normal_a_to_b: Vec3::Y,
        penetration: 0.5,
    };
    let c = ContactConstraint::from_penetration(
        h(0),
        h(1),
        Vec3::new(1.0, 0.5, 0.0),
        &info,
        standard_anchors(),
        &exact_contact_cfg(),
    );
    assert_eq!(c.len(), 3);
    assert_eq!(c.point_count(), 1);
    assert_eq!(c.body_a(), h(0));
    // 与直接走 ContactPoint 的翻译路径逐位一致
    let direct = ContactConstraint::build(
        &ContactManifold::single(h(0), h(1), pnt(Vec3::new(1.0, 0.5, 0.0), Vec3::Y, 0.5)),
        standard_anchors(),
        &exact_contact_cfg(),
    );
    assert_eq!(c.rows(), direct.rows());
}

// ============================================================================
// 二、退化鲁棒（不 panic）
// ============================================================================

#[test]
fn empty_manifold_yields_no_rows() {
    let m = ContactManifold::multi(h(0), h(1), &[]);
    let c = ContactConstraint::build(&m, standard_anchors(), &exact_contact_cfg());
    assert!(c.is_empty());
    assert_eq!(c.len(), 0);
    assert_eq!(c.point_count(), 0);
    assert_eq!(c.stats().manifolds_skipped, 1);
    assert!(c.stats().has_degenerate());
}

#[test]
fn self_manifold_is_skipped() {
    let m = ContactManifold::single(h(3), h(3), pnt(Vec3::ZERO, Vec3::Y, 0.5));
    let c = ContactConstraint::build(&m, standard_anchors(), &exact_contact_cfg());
    assert!(c.is_empty());
    assert_eq!(c.stats().manifolds_skipped, 1);
    assert_eq!(c.stats().contacts_accepted, 0);
}

#[test]
fn non_finite_anchor_positions_skip_whole_manifold() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let anchors = ContactAnchors::new(Vec3::new(bad, 0.0, 0.0), standard_anchors().pos_b);
        assert!(!anchors.is_finite());
        let c = ContactConstraint::build(&standard_manifold(0.5), anchors, &exact_contact_cfg());
        assert!(c.is_empty());
        assert_eq!(c.stats().manifolds_skipped, 1);
    }
}

#[test]
fn non_finite_normal_skips_point_without_panic() {
    for bad in [
        Vec3::new(f32::NAN, 0.0, 0.0),
        Vec3::new(0.0, f32::INFINITY, 0.0),
        Vec3::new(0.0, 0.0, f32::NEG_INFINITY),
    ] {
        let m = ContactManifold::single(h(0), h(1), pnt(Vec3::new(1.0, 0.5, 0.0), bad, 0.5));
        let c = ContactConstraint::build(&m, standard_anchors(), &exact_contact_cfg());
        assert!(c.is_empty());
        assert_eq!(c.stats().contacts_skipped, 1);
        assert_eq!(c.stats().contacts_accepted, 0);
    }
}

#[test]
fn zero_length_normal_skips_point() {
    let m = ContactManifold::single(h(0), h(1), pnt(Vec3::new(1.0, 0.5, 0.0), Vec3::ZERO, 0.5));
    let c = ContactConstraint::build(&m, standard_anchors(), &exact_contact_cfg());
    assert!(c.is_empty());
    assert_eq!(c.stats().contacts_skipped, 1);
}

#[test]
fn non_finite_contact_position_skips_point() {
    let m = ContactManifold::single(h(0), h(1), pnt(Vec3::new(f32::NAN, 0.0, 0.0), Vec3::Y, 0.5));
    let c = ContactConstraint::build(&m, standard_anchors(), &exact_contact_cfg());
    assert!(c.is_empty());
    assert_eq!(c.stats().contacts_skipped, 1);
}

/// 极端尺度：位置差溢出成 `inf` → 力臂非有限 → 跳过该点。
#[test]
fn extreme_scale_lever_arm_overflow_skips_point() {
    let anchors = ContactAnchors::new(Vec3::new(-3.0e38, 0.0, 0.0), Vec3::new(3.0e38, 0.0, 0.0));
    let m = ContactManifold::single(h(0), h(1), pnt(Vec3::new(3.0e38, 0.0, 0.0), Vec3::Y, 0.5));
    let c = ContactConstraint::build(&m, anchors, &exact_contact_cfg());
    assert!(c.is_empty());
    assert_eq!(c.stats().contacts_skipped, 1);
}

/// 部分退化：4 点里 2 点坏 → 其余 2 点照常出行，行数 6，键保留原点序。
#[test]
fn partially_degenerate_manifold_keeps_good_points() {
    let points = [
        pnt(Vec3::new(1.0, 0.5, 0.0), Vec3::Y, 0.1),
        pnt(Vec3::new(1.0, 0.5, 0.5), Vec3::ZERO, 0.2),
        pnt(Vec3::new(1.5, 0.5, 0.0), Vec3::Y, 0.3),
        pnt(Vec3::new(f32::NAN, 0.0, 0.0), Vec3::Y, 0.4),
    ];
    let m = ContactManifold::multi(h(0), h(1), &points);
    let c = ContactConstraint::build(&m, standard_anchors(), &exact_contact_cfg());
    assert_eq!(c.len(), 6);
    assert_eq!(c.point_count(), 2);
    assert_eq!(c.stats().contacts_skipped, 2);
    // 键的 point_index 保留**流形内原序号**（1 与 3 被丢弃）
    assert_eq!(
        c.keys(),
        [
            ContactKey::new(h(0), h(1), 0),
            ContactKey::new(h(0), h(1), 2)
        ]
        .as_slice()
    );
}

// ============================================================================
// 三、确定性（顺序不变性）
// ============================================================================

fn sample_manifolds() -> Vec<ContactManifold> {
    vec![
        ContactManifold::multi(
            h(3),
            h(4),
            &[
                pnt(Vec3::new(5.0, 0.0, 0.0), Vec3::Y, 0.2),
                pnt(Vec3::new(5.5, 0.0, 0.0), Vec3::Y, 0.1),
            ],
        ),
        ContactManifold::single(h(1), h(2), pnt(Vec3::new(1.0, 0.0, 0.0), Vec3::X, 0.3)),
        ContactManifold::single(h(2), h(1), pnt(Vec3::new(1.0, 1.0, 0.0), Vec3::X, 0.4)),
    ]
}

fn rows_of(manifolds: &[ContactManifold]) -> Vec<ConstraintRow> {
    let mut out = Vec::new();
    for m in manifolds {
        out.extend_from_slice(
            ContactConstraint::build(m, anchors_of(m), &exact_contact_cfg()).rows(),
        );
    }
    out
}

#[test]
fn canonicalize_sorts_by_body_pair() {
    let mut ms = sample_manifolds();
    canonicalize_manifolds(&mut ms);
    let pairs: Vec<(u32, u32)> = ms
        .iter()
        .map(|m| (m.body_a.index, m.body_b.index))
        .collect();
    let mut sorted = pairs.clone();
    sorted.sort_unstable();
    assert_eq!(pairs, sorted);
    assert_eq!(
        canonicalize_manifolds(&mut ms),
        0,
        "已规范化的序列不应再去重"
    );
}

#[test]
fn canonicalize_dedups_identical_manifolds() {
    let mut ms = sample_manifolds();
    ms.push(ms[1].clone());
    ms.push(ms[1].clone());
    let removed = canonicalize_manifolds(&mut ms);
    assert_eq!(removed, 2);
    assert_eq!(ms.len(), 3);
}

/// 打乱输入顺序 → 规范化后产出的行序列逐位相同（顺序不变性）。
#[test]
fn shuffled_manifold_order_yields_identical_rows() {
    let base = sample_manifolds();
    let mut canonical = base.clone();
    canonicalize_manifolds(&mut canonical);
    let expected = rows_of(&canonical);
    assert_ne!(expected.len(), 0);

    let perms = [
        [0usize, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    for perm in perms {
        let mut shuffled: Vec<ContactManifold> = perm.iter().map(|&i| base[i].clone()).collect();
        canonicalize_manifolds(&mut shuffled);
        assert_eq!(rows_of(&shuffled), expected, "排列 {perm:?} 的行序必须一致");
    }
}

/// 内容完全相同的流形去重后行数减半（不会对同一接触施加双倍冲量）。
#[test]
fn duplicated_manifolds_do_not_double_rows_after_canonicalize() {
    let mut ms = vec![standard_manifold(0.5), standard_manifold(0.5)];
    let removed = canonicalize_manifolds(&mut ms);
    assert_eq!(removed, 1);
    assert_eq!(rows_of(&ms).len(), 3);
}

#[test]
fn compare_manifolds_is_antisymmetric_and_reflexive() {
    let a = standard_manifold(0.5);
    let b = standard_manifold(0.25);
    assert_eq!(compare_manifolds(&a, &a), Ordering::Equal);
    assert_eq!(compare_manifolds(&a, &b), Ordering::Greater);
    assert_eq!(compare_manifolds(&b, &a), Ordering::Less);
}

// ============================================================================
// 四、warm-start
// ============================================================================

#[test]
// mu = 0.5 × lambda 4.0 = 2.0，均为精确值。
#[allow(clippy::float_cmp)]
fn warm_start_lambda_lands_on_normal_row_and_friction_bounds() {
    let mut cache = WarmStartCache::new();
    cache.record(ContactKey::new(h(0), h(1), 0), 4.0);

    let c = ContactConstraint::build_with_warm_start(
        &standard_manifold(0.5),
        standard_anchors(),
        &exact_contact_cfg(),
        Some(&cache),
    );
    assert_eq!(c.normal_row(0).expect("行").lambda, 4.0);
    for row in c.friction_rows(0).expect("摩擦行") {
        assert_eq!(row.lower, -2.0);
        assert_eq!(row.upper, 2.0);
    }
}

#[test]
// 退化 lambda 的定义值是精确 0.0。
#[allow(clippy::float_cmp)]
fn warm_start_ignores_invalid_or_negative_lambda() {
    for bad in [-1.0, f32::NAN, f32::NEG_INFINITY] {
        let mut cache = WarmStartCache::new();
        cache.record(ContactKey::new(h(0), h(1), 0), bad);
        let c = ContactConstraint::build_with_warm_start(
            &standard_manifold(0.5),
            standard_anchors(),
            &exact_contact_cfg(),
            Some(&cache),
        );
        assert_eq!(c.normal_row(0).expect("行").lambda, 0.0);
        for row in c.friction_rows(0).expect("摩擦行") {
            assert_eq!(row.upper, 0.0);
        }
    }
}

#[test]
// 冷启动 lambda 的定义值是精确 0.0。
#[allow(clippy::float_cmp)]
fn warm_start_missing_key_is_cold_start() {
    let mut cache = WarmStartCache::new();
    cache.record(ContactKey::new(h(9), h(9), 0), 4.0);
    let c = ContactConstraint::build_with_warm_start(
        &standard_manifold(0.5),
        standard_anchors(),
        &exact_contact_cfg(),
        Some(&cache),
    );
    assert_eq!(c.normal_row(0).expect("行").lambda, 0.0);
}

#[test]
fn cache_keeps_entries_sorted_regardless_of_insert_order() {
    let mut cache = WarmStartCache::new();
    for point_index in [3u32, 0, 2, 1] {
        cache.record(ContactKey::new(h(1), h(2), point_index), point_index as f32);
    }
    assert_eq!(cache.len(), 4);
    let keys: Vec<u32> = cache.iter().map(|e| e.key.point_index).collect();
    assert_eq!(keys, vec![0, 1, 2, 3]);
    assert_eq!(cache.get(&ContactKey::new(h(1), h(2), 2)), Some(2.0));
    assert_eq!(cache.get(&ContactKey::new(h(9), h(9), 0)), None);
}

#[test]
fn contact_key_ordering_is_index_then_generation() {
    // 键的排序先看 index 后看 generation：`(1, 0) < (1, 7) < (2, 0)`
    let gen0 = BodyHandle::new(1, 0);
    let gen7 = BodyHandle::new(1, 7);
    assert!(ContactKey::new(gen0, h(0), 0) < ContactKey::new(gen7, h(0), 0));
    assert!(ContactKey::new(gen7, h(0), 0) < ContactKey::new(h(2), h(0), 0));
    // point_index 是最后一层比较键
    assert!(ContactKey::new(gen7, h(0), 0) < ContactKey::new(gen7, h(0), 1));
    // body_b 在 body_a 之后比较
    assert!(ContactKey::new(gen0, h(0), 0) < ContactKey::new(gen0, h(1), 0));
}

#[test]
fn cache_record_replaces_existing_key() {
    let mut cache = WarmStartCache::with_capacity(4);
    cache.record(ContactKey::new(h(1), h(2), 0), 1.0);
    cache.record(ContactKey::new(h(1), h(2), 0), 9.0);
    assert_eq!(cache.len(), 1);
    assert_eq!(cache.get(&ContactKey::new(h(1), h(2), 0)), Some(9.0));
}

#[test]
// 非有限 lambda 按定义值 0.0 入缓存。
#[allow(clippy::float_cmp)]
fn cache_sanitizes_non_finite_lambda() {
    let mut cache = WarmStartCache::new();
    cache.record(ContactKey::new(h(1), h(2), 0), f32::NAN);
    assert_eq!(cache.get(&ContactKey::new(h(1), h(2), 0)), Some(0.0));
}

/// 捕获 → 下一帧复用：法向冲量原样回到法向行。
#[test]
// 3.5 是上一帧人工写入的构造值，回填相等性是 warm-start 的确定性契约。
#[allow(clippy::float_cmp)]
fn capture_then_rebuild_restores_normal_lambda() {
    let mut first = ContactConstraint::build(
        &standard_manifold(0.5),
        standard_anchors(),
        &exact_contact_cfg(),
    );
    first.rows_mut()[0].lambda = 3.5;
    let cache = WarmStartCache::capture(&first);
    assert_eq!(cache.len(), 1);

    let second = ContactConstraint::build_with_warm_start(
        &standard_manifold(0.5),
        standard_anchors(),
        &exact_contact_cfg(),
        Some(&cache),
    );
    assert_eq!(second.normal_row(0).expect("行").lambda, 3.5);
}

#[test]
fn capture_reads_normal_rows_only() {
    let mut c = ContactConstraint::build(
        &standard_manifold(0.5),
        standard_anchors(),
        &exact_contact_cfg(),
    );
    for row in c.rows_mut() {
        row.lambda = 2.0;
    }
    let cache = WarmStartCache::capture(&c);
    // 三个键位中只有法向行的 lambda 会被回写，摩擦行的 lambda 被丢弃
    let cache2 = WarmStartCache::capture_from(c.keys(), c.rows());
    assert_eq!(
        cache.iter().collect::<Vec<_>>(),
        cache2.iter().collect::<Vec<_>>()
    );
}

#[test]
fn capture_from_partial_rows_truncates_instead_of_panicking() {
    let keys = vec![
        ContactKey::new(h(0), h(1), 0),
        ContactKey::new(h(0), h(1), 1),
    ];
    let rows = vec![ConstraintRow::default()]; // 只有 1 行，凑不满一个三元组
    let cache = WarmStartCache::capture_from(&keys, &rows);
    assert!(cache.is_empty());
}

#[test]
fn clear_impulses_resets_lambda() {
    let mut c = ContactConstraint::build(
        &standard_manifold(0.5),
        standard_anchors(),
        &exact_contact_cfg(),
    );
    for row in c.rows_mut() {
        row.lambda = 7.0;
    }
    c.clear_impulses();
    assert!(c.rows().iter().all(|row| row.lambda == 0.0));
}

// ============================================================================
// 五、帧级批量构建
// ============================================================================

#[test]
fn build_contact_rows_into_reports_counts_and_appends() {
    let (bodies, handles) = slab_with_bodies(&[(1.0, Vec3::ZERO), (1.0, Vec3::new(2.0, 0.0, 0.0))]);
    let present = ContactManifold::single(
        handles[0],
        handles[1],
        pnt(Vec3::new(1.0, 0.5, 0.0), Vec3::Y, 0.5),
    );
    let absent = ContactManifold::single(h(77), h(78), pnt(Vec3::ZERO, Vec3::Y, 0.5));

    let mut out: Vec<ConstraintRow> = Vec::with_capacity(8);
    let report = build_contact_rows_into(
        &[present.clone(), absent],
        &bodies,
        &exact_contact_cfg(),
        None,
        &mut out,
    );
    assert_eq!(out.len(), 3);
    assert_eq!(report.rows, 3);
    assert_eq!(report.normal_rows, 1);
    assert_eq!(report.stats.manifolds_seen, 2);
    assert_eq!(report.stats.manifolds_skipped, 1);
    assert_eq!(report.stats.contacts_accepted, 1);
    assert!(report.stats.has_degenerate());
    assert!(format!("{report}").contains("rows: 3"));

    // `*_into` 是追加语义：不清空
    let report2 =
        build_contact_rows_into(&[present], &bodies, &exact_contact_cfg(), None, &mut out);
    assert_eq!(out.len(), 6);
    assert_eq!(report2.rows, 3);
}

/// 行序 = 接触行在前、关节行在后（`GVPE-DOC-18` §18.4）。
#[test]
// 接触 bias = -0.5 * 0.5 / 0.5 = -0.5（精确值）。
#[allow(clippy::float_cmp)]
fn build_frame_rows_places_contacts_before_joints() {
    let (bodies, handles) = slab_with_bodies(&[(1.0, Vec3::ZERO), (1.0, Vec3::new(2.0, 0.0, 0.0))]);
    let manifold = ContactManifold::single(
        handles[0],
        handles[1],
        pnt(Vec3::new(1.0, 0.5, 0.0), Vec3::Y, 0.5),
    );
    let joint = JointSpec::Distance {
        body_a: handles[0],
        body_b: handles[1],
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        rest_length: 1.0,
        compliance: 0.0,
    };

    let mut out: Vec<ConstraintRow> = Vec::new();
    let report = build_frame_rows(
        &[manifold],
        &[joint],
        &bodies,
        &exact_contact_cfg(),
        &exact_joint_cfg(),
        None,
        &mut out,
    );
    assert_eq!(out.len(), 4);
    assert_eq!(report.rows, 4);
    assert_eq!(report.normal_rows, 1);
    assert_eq!(report.stats.joints_built, 1);
    // 前 3 行是接触组（法向 bias 非 0，摩擦行 bias = 0），第 4 行是距离关节行
    assert_eq!(out[0].bias, -0.5);
    assert_eq!(out[1].bias, 0.0);
    assert_eq!(out[2].bias, 0.0);
    assert!(out[3].upper.is_infinite() && out[3].upper.is_sign_positive());
    assert!(out[3].lower.is_infinite() && out[3].lower.is_sign_negative());
}

#[test]
fn build_joint_rows_into_skips_degenerate_joint() {
    let (bodies, handles) = slab_with_bodies(&[(1.0, Vec3::ZERO), (1.0, Vec3::new(2.0, 0.0, 0.0))]);
    let good = JointSpec::Point {
        body_a: handles[0],
        body_b: handles[1],
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        compliance: 0.0,
    };
    let self_joint = JointSpec::Point {
        body_a: handles[0],
        body_b: handles[0],
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        compliance: 0.0,
    };
    let missing = JointSpec::Point {
        body_a: h(90),
        body_b: h(91),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        compliance: 0.0,
    };

    let mut out: Vec<ConstraintRow> = Vec::new();
    let report = build_joint_rows_into(
        &[good, self_joint, missing],
        &bodies,
        &exact_joint_cfg(),
        &mut out,
    );
    assert_eq!(out.len(), 3);
    assert_eq!(report.rows, 3);
    assert_eq!(report.normal_rows, 0);
    assert_eq!(report.stats.joints_seen, 3);
    assert_eq!(report.stats.joints_built, 1);
    assert_eq!(report.stats.joints_skipped, 2);
}

// ============================================================================
// 六、关节
// ============================================================================

fn point_joint(compliance: f32) -> JointSpec {
    JointSpec::Point {
        body_a: h(0),
        body_b: h(1),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        compliance,
    }
}

fn frames() -> BodyFrames {
    BodyFrames::new(
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::new(1.0, 0.0, 0.0),
        Quat::IDENTITY,
    )
}

#[test]
// 轴分量是 ±1 的构造值（`WORLD_AXES` 常量）。
#[allow(clippy::float_cmp)]
fn point_joint_emits_three_bilateral_rows() {
    let row = build_joint_row(&point_joint(0.0), &frames(), &exact_joint_cfg()).expect("点关节");
    assert_eq!(row.kind(), JointKind::Point);
    assert_eq!(row.len(), 3);
    assert_eq!(row.anchor_rows().len(), 3);
    assert_eq!(row.angular_rows().len(), 0);
    for r in row.rows() {
        assert!(r.lower.is_infinite() && r.lower.is_sign_negative());
        assert!(r.upper.is_infinite() && r.upper.is_sign_positive());
    }
    // 三条行分别是世界 X / Y / Z 轴（`J_a_lin = -axis`）
    assert_eq!(row.anchor_rows()[0].jacobian[0], -1.0);
    assert_eq!(row.anchor_rows()[1].jacobian[1], -1.0);
    assert_eq!(row.anchor_rows()[2].jacobian[2], -1.0);
}

/// 双边点约束 `bias = +bias_beta·C/dt`：`C = 1.0`（B 沿 +X 偏移 1）。
#[test]
// 0.5 * 1.0 / 0.5 = 1.0，二进制精确；符号是双边约束的契约。
#[allow(clippy::float_cmp)]
fn point_joint_bias_follows_position_error() {
    let row = build_joint_row(&point_joint(0.0), &frames(), &exact_joint_cfg()).expect("点关节");
    assert_eq!(row.anchor_rows()[0].bias, 1.0);
    assert_eq!(row.anchor_rows()[1].bias, 0.0);
    assert_eq!(row.anchor_rows()[2].bias, 0.0);
}

/// 局部锚点经 body 旋转转到世界系后参与误差 / 力臂计算。
#[test]
fn joint_anchor_is_transformed_by_body_rotation() {
    let spec = JointSpec::Point {
        body_a: h(0),
        body_b: h(1),
        anchor_a: Vec3::new(0.0, 0.0, 1.0),
        anchor_b: Vec3::ZERO,
        compliance: 0.0,
    };
    let rot = Quat::from_axis_angle(Vec3::X, core::f32::consts::FRAC_PI_2);
    let f = BodyFrames::new(Vec3::ZERO, rot, Vec3::ZERO, Quat::IDENTITY);
    let row = build_joint_row(&spec, &f, &exact_joint_cfg()).expect("点关节");
    // 绕 +X 转 90°：(0,0,1) → (0,-1,0)，故与 +Y 轴的误差为 +1
    let y_row = row.anchor_rows()[1];
    assert!((y_row.bias - 1.0).abs() <= 1e-6, "bias = {}", y_row.bias);
    // 与 +X 轴无误差
    assert!(row.anchor_rows()[0].bias.abs() <= 1e-6);
}

#[test]
// 静止长度是被净化后写回的定义值 1.0。
#[allow(clippy::float_cmp)]
fn distance_joint_emits_single_row_along_anchor_delta() {
    let spec = JointSpec::Distance {
        body_a: h(0),
        body_b: h(1),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        rest_length: 1.0,
        compliance: 0.0,
    };
    let row = build_joint_row(&spec, &frames(), &exact_joint_cfg()).expect("距离关节");
    assert_eq!(row.kind(), JointKind::Distance);
    assert_eq!(row.len(), 1);
    assert_eq!(row.anchor_rows().len(), 0);
    // 方向沿锚点连线 +X：`J_a_lin = -d`
    approx_eq(lin(&row.rows()[0]), Vec3::new(-1.0, 0.0, 0.0), 1e-6);
    // len = 1.0, rest = 1.0 → 误差 0 → bias = 0
    assert!(row.rows()[0].bias.abs() <= 1e-6);
    if let JointRow::Distance { rest_length, .. } = row {
        assert_eq!(rest_length, 1.0);
    } else {
        panic!("距离关节行变体不符");
    }
}

#[test]
fn distance_joint_bias_follows_length_error() {
    let spec = JointSpec::Distance {
        body_a: h(0),
        body_b: h(1),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        rest_length: 3.0,
        compliance: 0.0,
    };
    let row = build_joint_row(&spec, &frames(), &exact_joint_cfg()).expect("距离关节");
    // C = len - rest = 1 - 3 = -2 → bias = 0.5 * (-2) / 0.5 = -2
    assert!(
        (row.rows()[0].bias + 2.0).abs() <= 1e-5,
        "bias = {}",
        row.rows()[0].bias
    );
}

#[test]
// 非有限静止长度被净化为定义值 0.0。
#[allow(clippy::float_cmp)]
fn distance_joint_sanitizes_rest_length() {
    let spec = JointSpec::Distance {
        body_a: h(0),
        body_b: h(1),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        rest_length: f32::NAN,
        compliance: 0.0,
    };
    let row = build_joint_row(&spec, &frames(), &exact_joint_cfg()).expect("距离关节");
    if let JointRow::Distance { rest_length, .. } = row {
        assert_eq!(rest_length, 0.0);
    } else {
        panic!("距离关节行变体不符");
    }
}

// ============================================================================
// 铰链关节（v0.23 新增）
// ============================================================================

/// 便捷构造铰链关节规格（轴在 body A 局部系）。
fn hinge_spec(axis: Vec3) -> JointSpec {
    JointSpec::Hinge {
        body_a: h(0),
        body_b: h(1),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        axis,
        compliance: 0.0,
    }
}

/// 取角行的角块（`J_a_ang`）。
fn ang(row: &ConstraintRow) -> Vec3 {
    Vec3::new(row.jacobian[3], row.jacobian[4], row.jacobian[5])
}

#[test]
// 逐位比较是确定性契约：分量由 0 / 1 / -1 等可精确表示的常量构造
// （per 本文件头的 `float_cmp` 口径）。
#[allow(clippy::float_cmp)]
fn hinge_joint_emits_three_point_and_two_angular_rows() {
    let row =
        build_joint_row(&hinge_spec(Vec3::Z), &frames(), &exact_joint_cfg()).expect("铰链关节");
    assert_eq!(row.kind(), JointKind::Hinge);
    assert_eq!(row.len(), 5);
    assert_eq!(row.anchor_rows().len(), 3);
    assert_eq!(row.angular_rows().len(), 2);
    // 点行的线性块非 0；角行的线性块全 0（角行只管角速度）。
    assert_eq!(row.anchor_rows()[0].jacobian[0], -1.0);
    for r in row.angular_rows() {
        assert_eq!(&r.jacobian[0..3], &[0.0, 0.0, 0.0]);
        assert_eq!(&r.jacobian[6..9], &[0.0, 0.0, 0.0]);
    }
}

#[test]
// 两条角行的轴必须**垂直于铰链轴**（否则锁错自由度，摆动不起来）。
fn hinge_angular_rows_are_perpendicular_to_the_hinge_axis() {
    let row =
        build_joint_row(&hinge_spec(Vec3::Z), &frames(), &exact_joint_cfg()).expect("铰链关节");
    let angular = row.angular_rows();
    for r in angular {
        let axis = ang(r);
        assert!(
            (axis.length() - 1.0).abs() <= 1e-5,
            "角行轴必须是单位向量,实际 {}",
            axis.length()
        );
        assert!(
            axis.dot(Vec3::Z).abs() <= 1e-5,
            "角行轴 {axis:?} 必须垂直于铰链轴 Z"
        );
    }
    // 两条角行彼此正交。
    let (u, v) = (ang(&angular[0]), ang(&angular[1]));
    assert!(
        u.dot(v).abs() <= 1e-5,
        "两条角行轴必须正交,实际点积 {}",
        u.dot(v)
    );
}

#[test]
// 铰链轴在 **body A 局部系**:body A 转了,世界轴跟着转。
fn hinge_axis_follows_body_a_rotation() {
    // body A 绕 Y 转 90° ⇒ 局部 +Z 变成世界 +X。
    let rotated = BodyFrames::new(
        Vec3::ZERO,
        Quat::from_axis_angle(Vec3::Y, core::f32::consts::FRAC_PI_2),
        Vec3::new(1.0, 0.0, 0.0),
        Quat::IDENTITY,
    );
    let row =
        build_joint_row(&hinge_spec(Vec3::Z), &rotated, &exact_joint_cfg()).expect("铰链关节");
    for r in row.angular_rows() {
        let axis = ang(r);
        // 角行轴 ⟂ 世界铰链轴(+X) ⇒ 与 +X 的点积为 0。
        assert!(
            axis.dot(Vec3::X).abs() <= 1e-5,
            "body A 转 90° 后铰链轴应为世界 +X,角行轴 {axis:?} 与它的点积应为 0"
        );
    }
}

#[test]
// 退化轴（零向量 / 非有限）⇒ 关节被判退化,返回 `None` 且**不 panic**。
fn hinge_joint_rejects_degenerate_axis() {
    for axis in [
        Vec3::ZERO,
        Vec3::new(f32::NAN, 0.0, 0.0),
        Vec3::new(f32::INFINITY, 0.0, 0.0),
    ] {
        assert!(
            build_joint_row(&hinge_spec(axis), &frames(), &exact_joint_cfg()).is_none(),
            "退化轴 {axis:?} 应被判为退化"
        );
    }
}

#[test]
// 正交补基是**确定性**的:同一根轴必须永远得到同一对角行轴
// （否则关节行序与 warm-start 键会在帧间漂移）。
fn hinge_joint_rows_are_bitwise_deterministic() {
    let a = build_joint_row(&hinge_spec(Vec3::Z), &frames(), &exact_joint_cfg()).expect("铰链");
    let b = build_joint_row(&hinge_spec(Vec3::Z), &frames(), &exact_joint_cfg()).expect("铰链");
    for (ra, rb) in a.rows().iter().zip(b.rows().iter()) {
        assert_eq!(row_bits(ra), row_bits(rb), "同一规格两次构建必须逐位相同");
    }
}

#[test]
// 同一对 body 上两个**铰链轴不同**的铰链是**两个不同的物理约束**
// ⇒ 全序比较必须把它们分开（否则会被判成"重复关节"而互相顶掉）。
fn compare_joint_specs_distinguishes_hinge_axis() {
    let z = hinge_spec(Vec3::Z);
    let x = hinge_spec(Vec3::X);
    assert_ne!(
        compare_joint_specs(&z, &x),
        core::cmp::Ordering::Equal,
        "铰链轴不同 ⇒ 比较结果不能是 Equal"
    );
    assert_eq!(
        compare_joint_specs(&z, &hinge_spec(Vec3::Z)),
        core::cmp::Ordering::Equal,
        "完全相同的铰链规格 ⇒ Equal"
    );
}

#[test]
// warm-start 的键同样必须区分铰链轴（否则冲量会互相顶掉 ⇒ 静默物理错误）。
fn joint_key_distinguishes_hinge_axis() {
    let kz = crate::warm_start::JointKey::of(&hinge_spec(Vec3::Z));
    let kx = crate::warm_start::JointKey::of(&hinge_spec(Vec3::X));
    assert_ne!(kz, kx, "铰链轴不同 ⇒ 键必须不同");
    assert_eq!(
        crate::warm_start::JointKey::of(&hinge_spec(Vec3::Z)),
        kz,
        "同一规格 ⇒ 键必须相同"
    );
}

#[test]
// 既有变体之间的相对顺序**逐位不变**（`axis` 排在比较的最后,
// 且非铰链规格的轴一律 `None`）—— 这是黄金常量不被破坏的前提。
fn hinge_variant_does_not_reorder_existing_kinds() {
    let point = JointSpec::Point {
        body_a: h(0),
        body_b: h(1),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        compliance: 0.0,
    };
    let distance = JointSpec::Distance {
        body_a: h(0),
        body_b: h(1),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        rest_length: 1.0,
        compliance: 0.0,
    };
    let fixed = JointSpec::Fixed {
        body_a: h(0),
        body_b: h(1),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        compliance: 0.0,
    };
    assert!(JointKind::Point < JointKind::Distance);
    assert!(JointKind::Distance < JointKind::Fixed);
    assert!(JointKind::Fixed < JointKind::Hinge);
    assert_eq!(
        compare_joint_specs(&point, &distance),
        core::cmp::Ordering::Less,
        "点关节仍排在距离关节之前"
    );
    assert_eq!(
        compare_joint_specs(&distance, &fixed),
        core::cmp::Ordering::Less,
        "距离关节仍排在固定关节之前"
    );
}

#[test]
fn distance_joint_is_degenerate_when_anchors_coincide() {
    let spec = JointSpec::Distance {
        body_a: h(0),
        body_b: h(1),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        rest_length: 0.0,
        compliance: 0.0,
    };
    let same = BodyFrames::new(Vec3::ZERO, Quat::IDENTITY, Vec3::ZERO, Quat::IDENTITY);
    assert!(build_joint_row(&spec, &same, &exact_joint_cfg()).is_none());
}

#[test]
// 点行线性块分量是 ±1 的构造值。
#[allow(clippy::float_cmp)]
fn fixed_joint_emits_three_point_and_three_angular_rows() {
    let spec = JointSpec::Fixed {
        body_a: h(0),
        body_b: h(1),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        compliance: 0.0,
    };
    let row = build_joint_row(&spec, &frames(), &exact_joint_cfg()).expect("固定关节");
    assert_eq!(row.kind(), JointKind::Fixed);
    assert_eq!(row.len(), 6);
    assert_eq!(row.anchor_rows().len(), 3);
    assert_eq!(row.angular_rows().len(), 3);
    // 前 3 行点约束（线性块非 0），后 3 行角约束（线性块全 0）
    assert_eq!(row.anchor_rows()[0].jacobian[0], -1.0);
    for r in row.angular_rows() {
        assert_eq!(&r.jacobian[0..3], &[0.0, 0.0, 0.0]);
        assert_eq!(&r.jacobian[6..9], &[0.0, 0.0, 0.0]);
    }
}

#[test]
// 角行 bias = 0.0 是契约常量；角块是 ±1 的构造值。
#[allow(clippy::float_cmp)]
fn angular_rows_lock_relative_angular_velocity() {
    let spec = JointSpec::Fixed {
        body_a: h(0),
        body_b: h(1),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        compliance: 0.0,
    };
    let row = build_joint_row(&spec, &frames(), &exact_joint_cfg()).expect("固定关节");
    let x_row = &row.angular_rows()[0];
    assert_eq!(x_row.bias, 0.0);
    // J_a_ang = -X，J_b_ang = +X → J·v = X·(ω_b - ω_a)
    assert_eq!(&x_row.jacobian[3..6], &[-1.0, 0.0, 0.0]);
    assert_eq!(&x_row.jacobian[9..12], &[1.0, 0.0, 0.0]);
    assert_eq!(&row.angular_rows()[1].jacobian[3..6], &[0.0, -1.0, 0.0]);
    assert_eq!(&row.angular_rows()[2].jacobian[3..6], &[0.0, 0.0, -1.0]);
}

#[test]
// compliance 是精确写入 0.25 / 0.0 的构造值。
#[allow(clippy::float_cmp)]
fn joint_compliance_lands_on_every_row() {
    let cfg = exact_joint_cfg();
    let specs = [
        JointSpec::Point {
            body_a: h(0),
            body_b: h(1),
            anchor_a: Vec3::ZERO,
            anchor_b: Vec3::ZERO,
            compliance: 0.25,
        },
        JointSpec::Distance {
            body_a: h(0),
            body_b: h(1),
            anchor_a: Vec3::ZERO,
            anchor_b: Vec3::ZERO,
            rest_length: 1.0,
            compliance: 0.25,
        },
        JointSpec::Fixed {
            body_a: h(0),
            body_b: h(1),
            anchor_a: Vec3::ZERO,
            anchor_b: Vec3::ZERO,
            compliance: 0.25,
        },
    ];
    for spec in specs {
        let row = build_joint_row(&spec, &frames(), &cfg).expect("非退化关节");
        assert!(row.rows().iter().all(|r| r.compliance == 0.25), "{spec:?}");
    }
    // 非有限柔度按 0（硬约束）处理
    let bad = JointSpec::Point {
        body_a: h(0),
        body_b: h(1),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        compliance: f32::NAN,
    };
    let row = build_joint_row(&bad, &frames(), &cfg).expect("非退化关节");
    assert!(row.rows().iter().all(|r| r.compliance == 0.0));
}

#[test]
fn joints_with_non_finite_inputs_are_rejected() {
    let cfg = exact_joint_cfg();
    let nan_spec = JointSpec::Point {
        body_a: h(0),
        body_b: h(1),
        anchor_a: Vec3::new(f32::NAN, 0.0, 0.0),
        anchor_b: Vec3::ZERO,
        compliance: 0.0,
    };
    assert!(build_joint_row(&nan_spec, &frames(), &cfg).is_none());

    let bad_frames = BodyFrames::new(
        Vec3::new(0.0, 0.0, f32::INFINITY),
        Quat::IDENTITY,
        Vec3::ZERO,
        Quat::IDENTITY,
    );
    assert!(!bad_frames.is_finite());
    assert!(build_joint_row(&point_joint(0.0), &bad_frames, &cfg).is_none());

    let bad_quat = BodyFrames::new(
        Vec3::ZERO,
        Quat::new(f32::NAN, 0.0, 0.0, 1.0),
        Vec3::ZERO,
        Quat::IDENTITY,
    );
    assert!(build_joint_row(&point_joint(0.0), &bad_quat, &cfg).is_none());
}

#[test]
fn self_joint_is_rejected() {
    let spec = JointSpec::Fixed {
        body_a: h(2),
        body_b: h(2),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        compliance: 0.0,
    };
    assert!(build_joint_row(&spec, &frames(), &exact_joint_cfg()).is_none());
}

#[test]
fn joint_canonicalize_orders_and_dedups() {
    let a = point_joint(0.0);
    let b = JointSpec::Distance {
        body_a: h(5),
        body_b: h(6),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        rest_length: 1.0,
        compliance: 0.0,
    };
    let mut specs = vec![b, a, b];
    let removed = canonicalize_joint_specs(&mut specs);
    assert_eq!(removed, 1);
    assert_eq!(specs.len(), 2);
    // (0,1) 排在 (5,6) 之前
    assert_eq!(compare_joint_specs(&specs[0], &specs[1]), Ordering::Less);
    assert_eq!(specs[0].body_a(), a.body_a());
}

#[test]
fn joint_shuffled_order_yields_identical_rows() {
    let base = vec![
        JointSpec::Point {
            body_a: h(4),
            body_b: h(7),
            anchor_a: Vec3::ZERO,
            anchor_b: Vec3::ZERO,
            compliance: 0.0,
        },
        point_joint(0.0),
        JointSpec::Distance {
            body_a: h(1),
            body_b: h(2),
            anchor_a: Vec3::ZERO,
            anchor_b: Vec3::ZERO,
            rest_length: 1.0,
            compliance: 0.0,
        },
    ];
    let rows_of_specs = |specs: &[JointSpec]| {
        let mut out: Vec<ConstraintRow> = Vec::new();
        for spec in specs {
            let f = BodyFrames::new(
                Vec3::ZERO,
                Quat::IDENTITY,
                Vec3::new(spec.body_b().index as f32, 0.0, 0.0),
                Quat::IDENTITY,
            );
            if let Some(row) = build_joint_row(spec, &f, &exact_joint_cfg()) {
                out.extend_from_slice(row.rows());
            }
        }
        out
    };
    let mut canonical = base.clone();
    canonicalize_joint_specs(&mut canonical);
    let expected = rows_of_specs(&canonical);
    assert_ne!(expected.len(), 0);

    let mut shuffled = vec![base[2], base[0], base[1]];
    canonicalize_joint_specs(&mut shuffled);
    assert_eq!(rows_of_specs(&shuffled), expected);
}

#[test]
// 线性块分量是 ±1 的构造值。
#[allow(clippy::float_cmp)]
fn flatten_joint_rows_appends_without_clearing() {
    let joints = [
        build_joint_row(&point_joint(0.0), &frames(), &exact_joint_cfg()).expect("点关节"),
        build_joint_row(
            &JointSpec::Distance {
                body_a: h(0),
                body_b: h(1),
                anchor_a: Vec3::ZERO,
                anchor_b: Vec3::ZERO,
                rest_length: 1.0,
                compliance: 0.0,
            },
            &frames(),
            &exact_joint_cfg(),
        )
        .expect("距离关节"),
    ];
    let mut out: Vec<ConstraintRow> = vec![ConstraintRow::default()];
    let added = flatten_joint_rows(&joints, &mut out);
    assert_eq!(added, 4);
    assert_eq!(out.len(), 5, "前置行应保留（追加语义）");
    // 下标 1..3 是点关节行，下标 4 是距离行
    assert_eq!(out[1].jacobian[0], -1.0);
    assert_eq!(out[4].jacobian[0], -1.0);
}

#[test]
fn flatten_joint_specs_counts_skipped() {
    let specs = vec![
        point_joint(0.0),
        JointSpec::Point {
            body_a: h(1),
            body_b: h(1),
            anchor_a: Vec3::ZERO,
            anchor_b: Vec3::ZERO,
            compliance: 0.0,
        },
    ];
    let mut out: Vec<ConstraintRow> = Vec::new();
    let stats = flatten_joint_specs(&specs, &[frames(), frames()], &exact_joint_cfg(), &mut out);
    assert_eq!(out.len(), 3);
    assert_eq!(stats.joints_seen, 2);
    assert_eq!(stats.joints_built, 1);
    assert_eq!(stats.joints_skipped, 1);
}

#[test]
fn joint_row_accessors_and_clear() {
    let mut row = build_joint_row(
        &JointSpec::Fixed {
            body_a: h(0),
            body_b: h(1),
            anchor_a: Vec3::ZERO,
            anchor_b: Vec3::ZERO,
            compliance: 0.0,
        },
        &frames(),
        &exact_joint_cfg(),
    )
    .expect("固定关节");
    for r in row.rows_mut() {
        r.lambda = 5.0;
    }
    row.clear_impulses();
    assert!(row.rows().iter().all(|r| r.lambda == 0.0));
    assert!(!row.is_empty());
    assert_eq!(
        row.anchor_rows().len() + row.angular_rows().len(),
        row.len()
    );
}

#[test]
// compliance 是人工构造的字段值 0.5。
#[allow(clippy::float_cmp)]
fn joint_spec_accessors() {
    let spec = JointSpec::Distance {
        body_a: h(4),
        body_b: h(7),
        anchor_a: Vec3::new(1.0, 0.0, 0.0),
        anchor_b: Vec3::new(0.0, 2.0, 0.0),
        rest_length: 2.0,
        compliance: 0.5,
    };
    assert_eq!(spec.kind(), JointKind::Distance);
    assert_eq!(spec.body_a(), h(4));
    assert_eq!(spec.body_b(), h(7));
    assert_eq!(spec.anchor_a(), Vec3::new(1.0, 0.0, 0.0));
    assert_eq!(spec.anchor_b(), Vec3::new(0.0, 2.0, 0.0));
    assert_eq!(spec.compliance(), 0.5);
    assert_eq!(spec.rest_length(), Some(2.0));
    assert_eq!(point_joint(0.1).rest_length(), None);
    assert_eq!(point_joint(0.1).kind(), JointKind::Point);
    let fixed = JointSpec::Fixed {
        body_a: h(1),
        body_b: h(2),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        compliance: 0.0,
    };
    assert_eq!(fixed.kind(), JointKind::Fixed);
}

// ============================================================================
// 七、与 gvpe-solver 的对接
// ============================================================================

#[test]
fn contact_rows_feed_solver_without_error() {
    let (mut bodies, handles) =
        slab_with_bodies(&[(1.0, Vec3::ZERO), (1.0, Vec3::new(0.0, 0.9, 0.0))]);
    let manifold = ContactManifold::single(
        handles[0],
        handles[1],
        pnt(Vec3::new(0.0, 0.45, 0.0), Vec3::Y, 0.1),
    );
    let anchors = ContactAnchors::new(
        bodies.get(handles[0]).expect("A").position,
        bodies.get(handles[1]).expect("B").position,
    );
    let rows = ContactConstraint::build(&manifold, anchors, &ContactConfig::default()).into_rows();

    let mut island = Island::with_capacity(rows.len());
    for row in rows {
        island.push(row);
    }
    let mut solver = Solver::new(SolverConfig::default());
    solver
        .solve(&mut island, &mut bodies)
        .expect("行应可被求解器消费");
    // 法向行累积了正冲量（把两 body 推开）
    assert!(
        island.rows[0].lambda > 0.0,
        "lambda = {}",
        island.rows[0].lambda
    );
    let va = bodies.get(handles[0]).expect("A").lin_vel;
    let vb = bodies.get(handles[1]).expect("B").lin_vel;
    assert!(va.y < 0.0 && vb.y > 0.0, "va = {va:?} vb = {vb:?}");
}

#[test]
fn static_body_contact_rows_feed_solver() {
    let mut bodies = BodySlab::with_capacity(2);
    let (fixed, _) = bodies.insert_static().expect("静态 body");
    let (dyn_body, _) = bodies
        .insert_dynamic(1.0, [1.0, 1.0, 1.0])
        .expect("动态 body");
    bodies.get_mut(dyn_body).expect("B").position = Vec3::new(0.0, 0.9, 0.0);

    let manifold = ContactManifold::single(
        fixed,
        dyn_body,
        pnt(Vec3::new(0.0, 0.45, 0.0), Vec3::Y, 0.1),
    );
    let mut out: Vec<ConstraintRow> = Vec::new();
    let report = build_contact_rows_into(
        &[manifold],
        &bodies,
        &ContactConfig::default(),
        None,
        &mut out,
    );
    assert_eq!(report.rows, 3);
    assert_eq!(report.stats.manifolds_skipped, 0);

    let mut island = Island::with_capacity(out.len());
    for row in out {
        island.push(row);
    }
    let mut solver = Solver::new(SolverConfig::default());
    solver
        .solve(&mut island, &mut bodies)
        .expect("静态体参与不应报错");
    // 静态体不动，动态体被推开
    assert_eq!(bodies.get(fixed).expect("固定体").lin_vel, Vec3::ZERO);
    let vb = bodies.get(dyn_body).expect("B").lin_vel;
    assert!(vb.y > 0.0, "vb = {vb:?}");
}

/// 极端质量比：行不产生 `NaN`，求解器不报 `DegenerateJacobian`。
#[test]
fn extreme_mass_ratio_is_handled() {
    let (mut bodies, handles) =
        slab_with_bodies(&[(1.0e-8, Vec3::ZERO), (1.0e8, Vec3::new(0.0, 0.9, 0.0))]);
    let manifold = ContactManifold::single(
        handles[0],
        handles[1],
        pnt(Vec3::new(0.0, 0.45, 0.0), Vec3::Y, 0.05),
    );
    let mut out: Vec<ConstraintRow> = Vec::new();
    build_contact_rows_into(
        &[manifold],
        &bodies,
        &ContactConfig::default(),
        None,
        &mut out,
    );
    for row in &out {
        assert!(row.jacobian.iter().all(|v| v.is_finite()));
        assert!(row.bias.is_finite());
    }
    let mut island = Island::with_capacity(out.len());
    for row in out {
        island.push(row);
    }
    let mut solver = Solver::new(SolverConfig::default());
    solver
        .solve(&mut island, &mut bodies)
        .expect("极端质量比不应触发 DegenerateJacobian");
    for body in bodies.iter() {
        assert!(body.lin_vel.x.is_finite() && body.lin_vel.y.is_finite());
        assert!(body.lin_vel.z.is_finite());
        assert!(body.ang_vel.x.is_finite() && body.ang_vel.y.is_finite());
    }
}

/// 点关节行在真实求解中把两个 body 拉近（双边约束确实朝 0 误差收敛）。
#[test]
fn point_joint_rows_pull_bodies_together() {
    let (mut bodies, handles) =
        slab_with_bodies(&[(1.0, Vec3::ZERO), (1.0, Vec3::new(1.0, 0.0, 0.0))]);
    let spec = JointSpec::Point {
        body_a: handles[0],
        body_b: handles[1],
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        compliance: 0.0,
    };
    let mut out: Vec<ConstraintRow> = Vec::new();
    let report = build_joint_rows_into(&[spec], &bodies, &exact_joint_cfg(), &mut out);
    assert_eq!(report.rows, 3);

    let mut island = Island::with_capacity(out.len());
    for row in out {
        island.push(row);
    }
    let mut solver = Solver::new(SolverConfig::default());
    solver
        .solve(&mut island, &mut bodies)
        .expect("点关节行应可求解");

    let va = bodies.get(handles[0]).expect("A").lin_vel;
    let vb = bodies.get(handles[1]).expect("B").lin_vel;
    // A 向 +X、B 向 -X → 间距缩小
    assert!(va.x > 0.0, "va = {va:?}");
    assert!(vb.x < 0.0, "vb = {vb:?}");
    let gap = bodies.get(handles[1]).expect("B").position.x
        - bodies.get(handles[0]).expect("A").position.x;
    assert!(gap < 1.0, "间距应缩小，实际 {gap}");
}

/// 固定关节的角行锁住相对角速度（同向同速 → 相对角速度 0 → 角行不改变它们）。
#[test]
fn fixed_joint_angular_rows_cancel_relative_spin() {
    let (mut bodies, handles) =
        slab_with_bodies(&[(1.0, Vec3::ZERO), (1.0, Vec3::new(0.0, 1.0, 0.0))]);
    bodies.get_mut(handles[0]).expect("A").ang_vel = Vec3::new(0.0, 0.0, 1.0);
    bodies.get_mut(handles[1]).expect("B").ang_vel = Vec3::new(0.0, 0.0, 1.0);
    let spec = JointSpec::Fixed {
        body_a: handles[0],
        body_b: handles[1],
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        compliance: 0.0,
    };
    let mut out: Vec<ConstraintRow> = Vec::new();
    build_joint_rows_into(&[spec], &bodies, &exact_joint_cfg(), &mut out);
    let mut island = Island::with_capacity(out.len());
    for row in out {
        island.push(row);
    }
    let mut solver = Solver::new(SolverConfig::default());
    solver
        .solve(&mut island, &mut bodies)
        .expect("固定关节行应可求解");

    let wa = bodies.get(handles[0]).expect("A").ang_vel;
    let wb = bodies.get(handles[1]).expect("B").ang_vel;
    assert!(wa.z.is_finite() && wb.z.is_finite());
    assert!((wa.z - wb.z).abs() <= 1e-5, "wa = {wa:?} wb = {wb:?}");
}

// ============================================================================
// 八、property-based
// ============================================================================

fn arb_vec3(scale: f32) -> impl Strategy<Value = Vec3> {
    (-scale..scale, -scale..scale, -scale..scale).prop_map(|(x, y, z)| Vec3::new(x, y, z))
}

fn arb_contact_point() -> impl Strategy<Value = ContactPoint> {
    (arb_vec3(4.0), arb_vec3(4.0), 0.0f32..8.0).prop_map(|(position, normal, penetration)| {
        ContactPoint {
            position,
            normal,
            penetration,
        }
    })
}

fn arb_manifold() -> impl Strategy<Value = ContactManifold> {
    (
        1u32..5,
        1u32..5,
        prop::collection::vec(arb_contact_point(), 1..5),
    )
        .prop_map(|(a, b, points)| {
            ContactManifold::multi(BodyHandle::new(a, 0), BodyHandle::new(b, 0), &points)
        })
}

proptest! {
    /// 任意有限输入下，产出行的雅可比 / bias / 边界都不含非有限分量。
    #[test]
    fn rows_are_always_finite(manifolds in prop::collection::vec(arb_manifold(), 1..5)) {
        for m in &manifolds {
            let c = ContactConstraint::build(m, anchors_of(m), &ContactConfig::default());
            for row in c.rows() {
                prop_assert!(row.jacobian.iter().all(|v| v.is_finite()));
                prop_assert!(row.bias.is_finite());
                prop_assert!(row.lambda.is_finite());
                prop_assert!(row.lower.is_finite());
            }
        }
    }

    /// 打乱流形顺序后（规范化再构建）行序列逐位相同。
    #[test]
    fn shuffled_manifolds_give_identical_rows(
        manifolds in prop::collection::vec(arb_manifold(), 1..6),
        shift in 0usize..6,
        reverse in any::<bool>(),
    ) {
        let mut base = manifolds.clone();
        canonicalize_manifolds(&mut base);
        let expected: Vec<ConstraintRow> = base
            .iter()
            .flat_map(|m| {
                ContactConstraint::build(m, anchors_of(m), &exact_contact_cfg())
                    .into_rows()
            })
            .collect();

        let mut shuffled = manifolds;
        if reverse {
            shuffled.reverse();
        } else if !shuffled.is_empty() {
            let k = shift % shuffled.len();
            shuffled.rotate_left(k);
        }
        canonicalize_manifolds(&mut shuffled);
        let actual: Vec<ConstraintRow> = shuffled
            .iter()
            .flat_map(|m| {
                ContactConstraint::build(m, anchors_of(m), &exact_contact_cfg())
                    .into_rows()
            })
            .collect();

        prop_assert_eq!(actual, expected);
    }

    /// `bias` 与 `-bias_beta·clamp(penetration, max)/dt` 一致（计算结果，容差比较）。
    #[test]
    fn bias_matches_formula(
        penetration in 0.0f32..1.0e4,
        bias_beta in 0.0f32..1.0,
        dt in 1.0e-3f32..1.0,
    ) {
        let cfg = ContactConfig { bias_beta, dt, mu: 0.3, max_penetration: 1.0 };
        let m = ContactManifold::single(h(0), h(1), pnt(Vec3::ZERO, Vec3::Y, penetration));
        let c = ContactConstraint::build(&m, ContactAnchors::new(Vec3::ZERO, Vec3::Y), &cfg);
        if let Some(row) = c.normal_row(0) {
            let expected = -bias_beta * penetration.min(1.0) / dt;
            let tol = expected.abs().mul_add(1.0e-4, 1.0e-6);
            prop_assert!(
                (row.bias - expected).abs() <= tol,
                "bias {} expected {} pen {}",
                row.bias,
                expected,
                penetration
            );
        }
    }

    /// 关节行：任意有限输入下不 panic，且产出行的 bias / 雅可比有限。
    #[test]
    fn joint_rows_are_always_finite(
        anchor_a in arb_vec3(4.0),
        anchor_b in arb_vec3(4.0),
        pos_b in arb_vec3(4.0),
        rest in 0.0f32..4.0,
    ) {
        let cfg = exact_joint_cfg();
        let f = BodyFrames::new(Vec3::ZERO, Quat::IDENTITY, pos_b, Quat::IDENTITY);
        let specs = [
            JointSpec::Point { body_a: h(0), body_b: h(1), anchor_a, anchor_b, compliance: 0.0 },
            JointSpec::Distance {
                body_a: h(0), body_b: h(1), anchor_a, anchor_b, rest_length: rest, compliance: 0.0,
            },
            JointSpec::Fixed { body_a: h(0), body_b: h(1), anchor_a, anchor_b, compliance: 0.0 },
        ];
        for spec in specs {
            if let Some(row) = build_joint_row(&spec, &f, &cfg) {
                for r in row.rows() {
                    prop_assert!(r.jacobian.iter().all(|v| v.is_finite()));
                    prop_assert!(r.bias.is_finite());
                }
            }
        }
    }
}

// ============================================================================
// 九、关节 warm-start
// ============================================================================

fn point_spec(a: BodyHandle, b: BodyHandle, anchor_a: Vec3, anchor_b: Vec3) -> JointSpec {
    JointSpec::Point {
        body_a: a,
        body_b: b,
        anchor_a,
        anchor_b,
        compliance: 0.0,
    }
}

fn distance_spec(
    a: BodyHandle,
    b: BodyHandle,
    anchor_a: Vec3,
    anchor_b: Vec3,
    rest_length: f32,
) -> JointSpec {
    JointSpec::Distance {
        body_a: a,
        body_b: b,
        anchor_a,
        anchor_b,
        rest_length,
        compliance: 0.0,
    }
}

fn fixed_spec(a: BodyHandle, b: BodyHandle, anchor_a: Vec3, anchor_b: Vec3) -> JointSpec {
    JointSpec::Fixed {
        body_a: a,
        body_b: b,
        anchor_a,
        anchor_b,
        compliance: 0.0,
    }
}

/// 关节展开后的行数（契约值，由 `joint` 模块的行布局决定）。
fn joint_row_count(kind: JointKind) -> usize {
    match kind {
        JointKind::Point => 3,
        JointKind::Distance => 1,
        JointKind::Fixed => 6,
        JointKind::Hinge => 5,
    }
}

/// 行的逐位快照（确定性断言的唯一口径，见本文件头的 `float_cmp` 约定）。
///
/// 用 `f32::to_bits` 而不是 `PartialEq`：`+0.0 == -0.0` 且 `NaN != NaN`，
/// 两种真实差异都会被 `==` 放过去。
fn row_bits(row: &ConstraintRow) -> (BodyHandle, BodyHandle, Vec<u32>) {
    let mut bits: Vec<u32> = row.jacobian.iter().map(|v| v.to_bits()).collect();
    bits.push(row.bias.to_bits());
    bits.push(row.compliance.to_bits());
    bits.push(row.lambda.to_bits());
    bits.push(row.lower.to_bits());
    bits.push(row.upper.to_bits());
    (row.body_a, row.body_b, bits)
}

/// 两个 body 的点关节场景（A 在原点，B 沿 +X 偏移 `gap`）。
fn joint_slab(gap: f32) -> (BodySlab, Vec<BodyHandle>) {
    slab_with_bodies(&[(1.0, Vec3::ZERO), (1.0, Vec3::new(gap, 0.0, 0.0))])
}

#[test]
// 1.5 / -2.5 / 3.5 是人工写入的构造值，回填相等性是 warm-start 的确定性契约。
#[allow(clippy::float_cmp)]
fn joint_warm_start_hit_populates_initial_lambda() {
    let (bodies, handles) = joint_slab(1.0);
    let spec = point_spec(handles[0], handles[1], Vec3::ZERO, Vec3::ZERO);
    let mut cache = JointWarmStartCache::new();
    cache.record(JointKey::of(&spec), &[1.5, -2.5, 3.5]);

    let mut out: Vec<ConstraintRow> = Vec::new();
    let report = build_joint_rows_into_with_warm(
        &[spec],
        &bodies,
        &exact_joint_cfg(),
        Some(&cache),
        &mut out,
    );
    assert_eq!(report.stats.joints_built, 1);
    assert_eq!(out.len(), 3);
    assert!(out.iter().any(|r| r.lambda != 0.0), "命中后必须有非零初值");
    assert_eq!(out[0].lambda, 1.5);
    assert_eq!(out[1].lambda, -2.5);
    assert_eq!(out[2].lambda, 3.5);
}

#[test]
// 冷启动 lambda 的定义值是精确 0.0。
#[allow(clippy::float_cmp)]
fn joint_warm_start_miss_is_cold_start() {
    let (bodies, handles) = joint_slab(1.0);
    let spec = point_spec(handles[0], handles[1], Vec3::ZERO, Vec3::ZERO);

    // (a) 空缓存
    let empty = JointWarmStartCache::new();
    let mut out: Vec<ConstraintRow> = Vec::new();
    build_joint_rows_into_with_warm(&[spec], &bodies, &exact_joint_cfg(), Some(&empty), &mut out);
    assert!(out.iter().all(|r| r.lambda == 0.0), "空缓存必须冷启动");

    // (b) 缓存里有别的关节
    let mut other = JointWarmStartCache::new();
    other.record(
        JointKey::of(&point_spec(handles[0], handles[1], Vec3::Y, Vec3::Y)),
        &[9.0; 3],
    );
    let mut out: Vec<ConstraintRow> = Vec::new();
    build_joint_rows_into_with_warm(&[spec], &bodies, &exact_joint_cfg(), Some(&other), &mut out);
    assert!(
        out.iter().all(|r| r.lambda == 0.0),
        "键不命中必须冷启动，不能退化成最近的一条"
    );

    // (c) 根本不传缓存
    let mut out: Vec<ConstraintRow> = Vec::new();
    build_joint_rows_into_with_warm(&[spec], &bodies, &exact_joint_cfg(), None, &mut out);
    assert!(out.iter().all(|r| r.lambda == 0.0));
}

#[test]
// 非有限缓存值在记录时按定义值 0.0 落库，回填时行初值也是 0.0。
#[allow(clippy::float_cmp)]
fn joint_warm_start_ignores_non_finite_cached_lambda() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let (bodies, handles) = joint_slab(1.0);
        let spec = point_spec(handles[0], handles[1], Vec3::ZERO, Vec3::ZERO);
        let mut cache = JointWarmStartCache::new();
        cache.record(JointKey::of(&spec), &[bad, bad, bad]);
        assert_eq!(
            cache.get(&JointKey::of(&spec)).expect("命中").values(),
            &[0.0, 0.0, 0.0]
        );

        let mut out: Vec<ConstraintRow> = Vec::new();
        build_joint_rows_into_with_warm(
            &[spec],
            &bodies,
            &exact_joint_cfg(),
            Some(&cache),
            &mut out,
        );
        assert!(
            out.iter().all(|r| r.lambda == 0.0),
            "非有限缓存值不得传播：bad = {bad}"
        );
    }
}

/// 关节行是**双边**的（`lower = -inf`），负冲量是合法的"拉"方向冲量，
/// 不能像接触法向行（单边 `lower = 0`）那样被 `> 0.0` 守卫丢掉。
#[test]
// -4.0 是人工写入的构造值；回填相等性即本契约。
#[allow(clippy::float_cmp)]
fn joint_warm_start_preserves_negative_lambda_while_contact_drops_it() {
    let (bodies, handles) = joint_slab(1.0);

    // 关节路径：负值保留。
    let spec = point_spec(handles[0], handles[1], Vec3::ZERO, Vec3::ZERO);
    let mut joint_cache = JointWarmStartCache::new();
    joint_cache.record(JointKey::of(&spec), &[-4.0, 0.0, 0.0]);
    let mut joint_rows: Vec<ConstraintRow> = Vec::new();
    build_joint_rows_into_with_warm(
        &[spec],
        &bodies,
        &exact_joint_cfg(),
        Some(&joint_cache),
        &mut joint_rows,
    );
    assert_eq!(joint_rows[0].lambda, -4.0, "双边行的拉向冲量必须保留");
    assert!(
        joint_rows[0].lower.is_infinite() && joint_rows[0].lower.is_sign_negative(),
        "关节行必须是双边（lower = -inf）"
    );

    // 接触路径：同一个负值被丢掉（单边行的既有口径，不因本轮改动）。
    let mut contact_cache = WarmStartCache::new();
    contact_cache.record(ContactKey::new(handles[0], handles[1], 0), -4.0);
    let manifold = ContactManifold::single(
        handles[0],
        handles[1],
        pnt(Vec3::new(0.5, 0.5, 0.0), Vec3::Y, 0.5),
    );
    let anchors = ContactAnchors::new(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0));
    let c = ContactConstraint::build_with_warm_start(
        &manifold,
        anchors,
        &exact_contact_cfg(),
        Some(&contact_cache),
    );
    assert_eq!(
        c.normal_row(0).expect("行").lambda,
        0.0,
        "单边接触法向行仍按 `> 0.0` 守卫丢弃负值"
    );
}

/// 键的碰撞测试（一）：同一对 body 上挂**不同 kind** 的三个关节。
///
/// `(body_a, body_b)` 与 `(body_a, body_b, kind)` 两种朴素键都会在这里错配。
#[test]
// 各关节的值是人工写入的构造值；行数 3 / 1 / 6 各不相同。
#[allow(clippy::float_cmp)]
fn joint_warm_start_does_not_cross_assign_between_kinds_on_same_body_pair() {
    let (bodies, handles) = joint_slab(1.0);
    let (a, b) = (handles[0], handles[1]);
    let specs = vec![
        point_spec(a, b, Vec3::ZERO, Vec3::ZERO),
        distance_spec(a, b, Vec3::ZERO, Vec3::ZERO, 1.0),
        fixed_spec(a, b, Vec3::ZERO, Vec3::ZERO),
    ];
    // 规范化不去重（三者 kind 不同，是三个独立约束）。
    let mut canonical = specs.clone();
    assert_eq!(canonicalize_joint_specs(&mut canonical), 0);
    assert_eq!(canonical.len(), 3);

    let mut cache = JointWarmStartCache::new();
    cache.record(JointKey::of(&specs[0]), &[1.0, 2.0, 3.0]);
    cache.record(JointKey::of(&specs[1]), &[4.0]);
    cache.record(JointKey::of(&specs[2]), &[5.0, 6.0, 7.0, 8.0, 9.0, 10.0]);
    assert_eq!(cache.len(), 3);

    let mut out: Vec<ConstraintRow> = Vec::new();
    let report = build_joint_rows_into_with_warm(
        &specs,
        &bodies,
        &exact_joint_cfg(),
        Some(&cache),
        &mut out,
    );
    assert_eq!(report.stats.joints_built, 3);
    assert_eq!(out.len(), 10);

    let lambdas: Vec<f32> = out.iter().map(|r| r.lambda).collect();
    assert_eq!(
        lambdas,
        vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0],
        "每个关节必须拿回自己那一份，逐行不串位"
    );
}

/// 键的碰撞测试（二）：同一对 body 上挂**两个同 kind** 的点关节（锚点不同）。
///
/// 这是 `(body_a, body_b, kind)` 键唯一挡不住的场景——两者行数相同（都是 3 行），
/// 位置差都正确，**只有键**能把它们分开。
#[test]
// 两个关节的值是人工写入的构造值。
#[allow(clippy::float_cmp)]
fn joint_warm_start_does_not_cross_assign_between_same_kind_joints_on_same_pair() {
    let (bodies, handles) = joint_slab(1.0);
    let (a, b) = (handles[0], handles[1]);
    let specs = vec![
        point_spec(a, b, Vec3::ZERO, Vec3::ZERO),
        point_spec(a, b, Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.0, 0.0, 1.0)),
    ];
    // 规范化不去重：锚点不同 = 两个不同关节（FFI 侧它们的 id 也必然不同）。
    let mut canonical = specs.clone();
    assert_eq!(canonicalize_joint_specs(&mut canonical), 0);
    assert_eq!(canonical.len(), 2);

    let mut cache = JointWarmStartCache::new();
    cache.record(JointKey::of(&specs[0]), &[1.0, 2.0, 3.0]);
    cache.record(JointKey::of(&specs[1]), &[-1.0, -2.0, -3.0]);

    let mut out: Vec<ConstraintRow> = Vec::new();
    build_joint_rows_into_with_warm(&specs, &bodies, &exact_joint_cfg(), Some(&cache), &mut out);
    let lambdas: Vec<f32> = out.iter().map(|r| r.lambda).collect();
    assert_eq!(lambdas, vec![1.0, 2.0, 3.0, -1.0, -2.0, -3.0]);
}

/// 缓存条目宽度与实际行数不符时**整体冷启动**，绝不把值错位套到别的行。
#[test]
#[allow(clippy::float_cmp)]
fn joint_warm_start_entry_with_mismatched_row_count_is_ignored_wholesale() {
    let (bodies, handles) = joint_slab(1.0);
    let spec = point_spec(handles[0], handles[1], Vec3::ZERO, Vec3::ZERO);
    let key = JointKey::of(&spec);

    // 3 行的 Point 关节只记 1 个值 → 长度守卫拒绝 → 3 行全冷启动。
    let mut cache = JointWarmStartCache::new();
    cache.record(key, &[7.0]);
    let mut out: Vec<ConstraintRow> = Vec::new();
    build_joint_rows_into_with_warm(&[spec], &bodies, &exact_joint_cfg(), Some(&cache), &mut out);
    assert_eq!(out.len(), 3);
    assert!(
        out.iter().all(|r| r.lambda == 0.0),
        "宽度不符必须整体冷启动，不能把 7.0 套到第 0 行"
    );
}

/// 键的等价类恒等于帧级规范化的去重类（`JointKey::of` 与 `compare_joint_specs`）。
#[test]
fn joint_key_equality_matches_canonicalize_dedup_classes() {
    let (a, b) = (h(0), h(1));
    let base = point_spec(a, b, Vec3::ZERO, Vec3::ZERO);

    // 内容相同 → 键相同；且规范化会把它去重成一项。
    let twin = point_spec(a, b, Vec3::ZERO, Vec3::ZERO);
    assert_eq!(JointKey::of(&base), JointKey::of(&twin));
    let mut dup = vec![base, twin];
    assert_eq!(
        canonicalize_joint_specs(&mut dup),
        1,
        "内容相同的规格应被去重"
    );
    assert_eq!(dup.len(), 1);

    // 逐字段扰动：键必须变，且比较器也必须判为不等（两者口径一致）。
    let variants = vec![
        point_spec(b, a, Vec3::ZERO, Vec3::ZERO), // 端点交换（有向）
        point_spec(BodyHandle::new(0, 1), b, Vec3::ZERO, Vec3::ZERO), // generation
        point_spec(a, b, Vec3::Y, Vec3::ZERO),    // anchor_a
        point_spec(a, b, Vec3::ZERO, Vec3::Y),    // anchor_b
        JointSpec::Point {
            // compliance
            body_a: a,
            body_b: b,
            anchor_a: Vec3::ZERO,
            anchor_b: Vec3::ZERO,
            compliance: 0.5,
        },
        distance_spec(a, b, Vec3::ZERO, Vec3::ZERO, 1.0), // kind
        fixed_spec(a, b, Vec3::ZERO, Vec3::ZERO),         // kind
    ];
    for v in &variants {
        assert_ne!(
            JointKey::of(&base),
            JointKey::of(v),
            "扰动后键必须不同：{v:?}"
        );
        assert_ne!(
            compare_joint_specs(&base, v),
            Ordering::Equal,
            "键的比较必须与 compare_joint_specs 同口径：{v:?}"
        );
    }
    // rest_length 只在 Distance 内部起作用：改它必须改键。
    assert_ne!(
        JointKey::of(&distance_spec(a, b, Vec3::ZERO, Vec3::ZERO, 1.0)),
        JointKey::of(&distance_spec(a, b, Vec3::ZERO, Vec3::ZERO, 2.0))
    );
}

/// 键的回构是 `of` 的逆运算（含非 Distance 规格里那个已归一的 `rest_length`）。
#[test]
fn joint_key_round_trips_through_spec() {
    for spec in [
        point_spec(h(0), h(1), Vec3::Y, Vec3::ZERO),
        distance_spec(h(0), h(1), Vec3::ZERO, Vec3::Z, 1.5),
        fixed_spec(h(0), h(1), Vec3::X, Vec3::X),
    ] {
        let key = JointKey::of(&spec);
        assert_eq!(key.spec(), spec);
        assert_eq!(JointKey::of(&key.spec()), key);
    }
    // 手工构造的键（`new`）回构后再 `of` 也必须稳定，含非法 rest_length。
    let manual = JointKey::new(
        h(0),
        h(1),
        JointKind::Point,
        Vec3::ZERO,
        Vec3::ZERO,
        7.0,
        0.0,
        Vec3::ZERO,
    );
    assert_eq!(JointKey::of(&manual.spec()), manual);
}

/// 负零的逐位保持，以及 `PartialEq` 分不出它与正零这件事本身。
#[test]
// `0.0 == -0.0` 正是确定性断言必须比位的原因；0.0 / -0.0 都是构造值。
#[allow(clippy::float_cmp)]
fn joint_warm_start_preserves_negative_zero_bitwise() {
    let (bodies, handles) = joint_slab(1.0);
    let spec = point_spec(handles[0], handles[1], Vec3::ZERO, Vec3::ZERO);
    let mut cache = JointWarmStartCache::new();
    cache.record(JointKey::of(&spec), &[-0.0, 0.0, 0.0]);

    let mut warm: Vec<ConstraintRow> = Vec::new();
    build_joint_rows_into_with_warm(
        &[spec],
        &bodies,
        &exact_joint_cfg(),
        Some(&cache),
        &mut warm,
    );
    let mut cold: Vec<ConstraintRow> = Vec::new();
    build_joint_rows_into(&[spec], &bodies, &exact_joint_cfg(), &mut cold);

    // 负零穿过缓存原样落到行上，位型与冷启动的正零不同。
    assert_eq!(warm[0].lambda.to_bits(), (-0.0f32).to_bits());
    assert_ne!(warm[0].lambda.to_bits(), cold[0].lambda.to_bits());
    assert_eq!(cold[0].lambda.to_bits(), 0.0f32.to_bits());
    // 但 `PartialEq` 认为两者相等：用 `==` 写确定性断言会把这条差异整个放过去。
    assert_eq!(warm[0].lambda, cold[0].lambda);
}

/// 确定性：同一场景跑两次，逐位相同（含真实求解后的 body 状态与关节行 lambda）。
#[test]
fn joint_warm_start_scene_is_bitwise_deterministic() {
    // 场景：4 body + 3 关节（Point / Distance / Fixed 混合），跑 2 帧。
    let run = |seed: Option<&[f32]>| -> Vec<u32> {
        let (mut bodies, handles) = slab_with_bodies(&[
            (1.0, Vec3::ZERO),
            (1.0, Vec3::new(1.0, 0.0, 0.0)),
            (1.0, Vec3::new(0.0, 2.0, 0.0)),
            (1.0, Vec3::new(2.0, 2.0, 0.0)),
        ]);
        let specs = vec![
            point_spec(handles[0], handles[1], Vec3::ZERO, Vec3::ZERO),
            distance_spec(handles[1], handles[2], Vec3::ZERO, Vec3::ZERO, 2.0),
            fixed_spec(handles[2], handles[3], Vec3::ZERO, Vec3::ZERO),
        ];
        let mut cache = JointWarmStartCache::new();
        if let Some(values) = seed {
            // 故意混入 NaN / -inf：守卫必须把它们变成冷启动，两次运行结果仍逐位一致。
            cache.record(JointKey::of(&specs[0]), &[values[0], values[1], values[2]]);
            cache.record(JointKey::of(&specs[1]), &[values[3]]);
            cache.record(
                JointKey::of(&specs[2]),
                &[
                    values[4], values[5], values[6], values[7], values[8], values[9],
                ],
            );
        }
        let mut bits: Vec<u32> = Vec::new();
        for _ in 0..2 {
            let mut out: Vec<ConstraintRow> = Vec::new();
            build_joint_rows_into_with_warm(
                &specs,
                &bodies,
                &exact_joint_cfg(),
                Some(&cache),
                &mut out,
            );
            let mut island = Island::with_capacity(out.len());
            for row in &out {
                island.push(*row);
            }
            let mut solver = Solver::new(SolverConfig::default());
            solver
                .solve(&mut island, &mut bodies)
                .expect("确定性场景应可求解");
            for row in &island.rows {
                bits.extend(row_bits(row).2);
            }
            for body in bodies.iter() {
                bits.push(body.position.x.to_bits());
                bits.push(body.position.y.to_bits());
                bits.push(body.position.z.to_bits());
                bits.push(body.lin_vel.x.to_bits());
                bits.push(body.lin_vel.y.to_bits());
                bits.push(body.lin_vel.z.to_bits());
                bits.push(body.ang_vel.x.to_bits());
                bits.push(body.ang_vel.y.to_bits());
                bits.push(body.ang_vel.z.to_bits());
            }
            // 逐关节切片回写缓存（3 / 1 / 6 行）。
            let mut offset = 0usize;
            let mut keys: Vec<(JointKey, u32)> = Vec::new();
            for spec in &specs {
                let width = joint_row_count(spec.kind());
                cache.record_rows(JointKey::of(spec), &island.rows[offset..offset + width]);
                keys.push((
                    JointKey::of(spec),
                    u32::try_from(width).expect("单关节行数远小于 u32::MAX"),
                ));
                offset += width;
            }
            bits.extend(
                JointWarmStartCache::capture_from(&keys, &island.rows)
                    .iter()
                    .flat_map(|e| e.lambdas.values().iter().map(|v| v.to_bits())),
            );
        }
        bits
    };

    // 冷启动两轮。
    let cold_a = run(None);
    let cold_b = run(None);
    assert_ne!(cold_a.len(), 0);
    assert_eq!(cold_a, cold_b, "冷启动场景两次运行必须逐位相同");

    // 满缓存的脏值（NaN / ±inf）两轮：守卫必须把它们全部变成冷启动。
    let seed = [
        f32::NAN,
        f32::NEG_INFINITY,
        f32::INFINITY,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
        f32::NEG_INFINITY,
        f32::INFINITY,
        f32::NAN,
    ];
    let poisoned_a = run(Some(&seed));
    let poisoned_b = run(Some(&seed));
    assert_eq!(poisoned_a, poisoned_b, "脏缓存两轮也必须逐位相同");
    assert_eq!(
        poisoned_a, cold_a,
        "一整份非有限缓存必须与没有缓存逐位不可区分"
    );
}

/// 捕获 → 下一帧复用：关节的逐行冲量原样回到同一行。
#[test]
// 3.5 / -1.5 是上一帧人工写入的构造值，回填相等性即契约。
#[allow(clippy::float_cmp)]
fn joint_warm_start_capture_then_rebuild_restores_lambdas() {
    let (bodies, handles) = joint_slab(1.0);
    let spec = fixed_spec(handles[0], handles[1], Vec3::ZERO, Vec3::ZERO);

    let mut first = build_joint_row(&spec, &frames(), &exact_joint_cfg()).expect("固定关节");
    for (i, row) in first.rows_mut().iter_mut().enumerate() {
        row.lambda = if i % 2 == 0 { 3.5 } else { -1.5 };
    }
    let mut cache = JointWarmStartCache::new();
    cache.record_rows(JointKey::of(&spec), first.rows());
    assert_eq!(cache.len(), 1);

    let mut out: Vec<ConstraintRow> = Vec::new();
    build_joint_rows_into_with_warm(&[spec], &bodies, &exact_joint_cfg(), Some(&cache), &mut out);
    assert_eq!(out.len(), 6);
    let restored: Vec<f32> = out.iter().map(|r| r.lambda).collect();
    assert_eq!(restored, vec![3.5, -1.5, 3.5, -1.5, 3.5, -1.5]);
    // 逐行语义没串：前 3 行是点行（`J_a_lin ≠ 0`），后 3 行是角行（线性块全零）。
    assert!(lin(&out[0]).length() > 0.0);
    assert_eq!(lin(&out[3]).length(), 0.0);
}

/// `apply_joint_warm_start` 也可脱离帧级入口单独用（单关节粒度）。
#[test]
#[allow(clippy::float_cmp)]
fn apply_joint_warm_start_works_on_a_single_joint_row() {
    let spec = point_spec(h(0), h(1), Vec3::ZERO, Vec3::ZERO);
    let mut row = build_joint_row(&spec, &frames(), &exact_joint_cfg()).expect("点关节");
    assert!(row.rows().iter().all(|r| r.lambda == 0.0));

    apply_joint_warm_start(&mut row, &JointLambdas::from_values(&[1.0, 2.0, 3.0]));
    let lambdas: Vec<f32> = row.rows().iter().map(|r| r.lambda).collect();
    assert_eq!(lambdas, vec![1.0, 2.0, 3.0]);

    // 行数不符 → 不写任何一行。
    apply_joint_warm_start(&mut row, &JointLambdas::from_values(&[9.0]));
    let lambdas: Vec<f32> = row.rows().iter().map(|r| r.lambda).collect();
    assert_eq!(lambdas, vec![1.0, 2.0, 3.0], "宽度不符必须保持原值");
}

/// `MAX_JOINT_ROWS` 覆盖全部关节种类：新增更宽的关节类型时这条测试会失败。
#[test]
fn max_joint_rows_covers_every_joint_kind() {
    assert_eq!(MAX_JOINT_ROWS, 6);
    for spec in [
        point_spec(h(0), h(1), Vec3::ZERO, Vec3::ZERO),
        distance_spec(h(0), h(1), Vec3::ZERO, Vec3::ZERO, 1.0),
        fixed_spec(h(0), h(1), Vec3::ZERO, Vec3::ZERO),
    ] {
        let row = build_joint_row(&spec, &frames(), &exact_joint_cfg()).expect("非退化关节");
        assert_eq!(row.len(), joint_row_count(spec.kind()));
        assert!(
            row.len() <= MAX_JOINT_ROWS,
            "{:?} 展开 {} 行，超过缓存宽度 {MAX_JOINT_ROWS}",
            spec.kind(),
            row.len()
        );
    }
    // 超宽输入被截断而不是溢出。
    let wide = JointLambdas::from_values(&[1.0; 16]);
    assert_eq!(wide.len(), MAX_JOINT_ROWS);
    assert_eq!(
        JointLambdas::from_values(&[1.0; 16]).values().len(),
        MAX_JOINT_ROWS
    );
}

/// 缓存的键序维护与插入顺序无关（DEC-006）。
#[test]
fn joint_warm_cache_keeps_entries_sorted_regardless_of_insert_order() {
    let mut cache = JointWarmStartCache::new();
    let a = h(0);
    let specs = [
        fixed_spec(a, h(3), Vec3::ZERO, Vec3::ZERO),
        point_spec(a, h(1), Vec3::ZERO, Vec3::ZERO),
        distance_spec(a, h(2), Vec3::ZERO, Vec3::ZERO, 1.0),
    ];
    for (i, spec) in specs.iter().enumerate() {
        cache.record(JointKey::of(spec), &[i as f32]);
    }
    assert_eq!(cache.len(), 3);
    let keys: Vec<(u32, u32, JointKind)> = cache
        .iter()
        .map(|e| (e.key.body_a.index, e.key.body_b.index, e.key.kind))
        .collect();
    assert_eq!(
        keys,
        vec![
            (0, 1, JointKind::Point),
            (0, 2, JointKind::Distance),
            (0, 3, JointKind::Fixed)
        ]
    );
    for (i, spec) in specs.iter().enumerate() {
        assert_eq!(cache.joint_lambda(&JointKey::of(spec), 0), Some(i as f32));
    }
    assert_eq!(
        cache.joint_lambda(
            &JointKey::of(&point_spec(a, h(9), Vec3::ZERO, Vec3::ZERO)),
            0
        ),
        None
    );
}

#[test]
fn joint_warm_cache_record_replaces_existing_key() {
    let spec = point_spec(h(1), h(2), Vec3::ZERO, Vec3::ZERO);
    let mut cache = JointWarmStartCache::with_capacity(4);
    cache.record(JointKey::of(&spec), &[1.0, 2.0, 3.0]);
    cache.record(JointKey::of(&spec), &[4.0, 5.0, 6.0]);
    assert_eq!(cache.len(), 1);
    assert_eq!(
        cache.get(&JointKey::of(&spec)).expect("命中").values(),
        &[4.0, 5.0, 6.0]
    );
    cache.clear();
    assert!(cache.is_empty());
}

/// `capture_from` 触到行缓冲末尾时截断，不 panic。
#[test]
fn joint_capture_from_truncates_instead_of_panicking() {
    let a = point_spec(h(0), h(1), Vec3::ZERO, Vec3::ZERO);
    let b = distance_spec(h(0), h(1), Vec3::ZERO, Vec3::ZERO, 1.0);
    let keys = vec![(JointKey::of(&a), 3u32), (JointKey::of(&b), 1u32)];
    // 只有 2 行：第一个关节（要 3 行）只拿到 2 行，第二个关节不再捕获。
    let rows = vec![ConstraintRow::default(), ConstraintRow::default()];
    let cache = JointWarmStartCache::capture_from(&keys, &rows);
    assert_eq!(cache.len(), 1);
    assert_eq!(cache.get(&JointKey::of(&a)).expect("命中").len(), 2);
    assert!(cache.get(&JointKey::of(&b)).is_none());
    // 截断出来的宽度（2）与 Point 关节的行数（3）不符 → 整体冷启动，不会错位生效。
    let (bodies, handles) = joint_slab(1.0);
    let spec = point_spec(handles[0], handles[1], Vec3::ZERO, Vec3::ZERO);
    let mut out: Vec<ConstraintRow> = Vec::new();
    build_joint_rows_into_with_warm(&[spec], &bodies, &exact_joint_cfg(), Some(&cache), &mut out);
    assert!(out.iter().all(|r| r.lambda == 0.0));
}

/// 既有冷启动入口的签名与行为都不变：即使缓存里有值，[`build_joint_rows_into`]
/// 也不查它。
#[test]
#[allow(clippy::float_cmp)]
fn build_joint_rows_into_stays_cold_start() {
    let (bodies, handles) = joint_slab(1.0);
    let spec = point_spec(handles[0], handles[1], Vec3::ZERO, Vec3::ZERO);
    let mut cache = JointWarmStartCache::new();
    cache.record(JointKey::of(&spec), &[1.0, 2.0, 3.0]);

    let mut out: Vec<ConstraintRow> = Vec::new();
    let report = build_joint_rows_into(&[spec], &bodies, &exact_joint_cfg(), &mut out);
    assert_eq!(report.stats.joints_built, 1);
    assert_eq!(out.len(), 3);
    assert!(
        out.iter().all(|r| r.lambda == 0.0),
        "生产路径（冷启动入口）不得被 warm 缓存影响"
    );
}

/// 帧级入口：旧的 [`build_frame_rows`] 仍只喂接触路径，关节行保持冷启动。
#[test]
#[allow(clippy::float_cmp)]
fn build_frame_rows_keeps_joint_rows_cold_while_warming_contacts() {
    let (bodies, handles) = joint_slab(1.0);
    let manifold = ContactManifold::single(
        handles[0],
        handles[1],
        pnt(Vec3::new(0.5, 0.5, 0.0), Vec3::Y, 0.5),
    );
    let spec = point_spec(handles[0], handles[1], Vec3::ZERO, Vec3::ZERO);

    let mut contact_cache = WarmStartCache::new();
    contact_cache.record(ContactKey::new(handles[0], handles[1], 0), 4.0);
    let mut joint_cache = JointWarmStartCache::new();
    joint_cache.record(JointKey::of(&spec), &[1.0, 2.0, 3.0]);

    let mut out: Vec<ConstraintRow> = Vec::new();
    build_frame_rows(
        core::slice::from_ref(&manifold),
        &[spec],
        &bodies,
        &exact_contact_cfg(),
        &exact_joint_cfg(),
        Some(&contact_cache),
        &mut out,
    );
    // 前 3 行是接触组（[normal, t1, t2]），后 3 行是点关节。
    assert_eq!(out.len(), 6);
    assert_eq!(out[0].lambda, 4.0, "接触法向行照旧命中 warm 缓存");
    assert_eq!(out[1].lambda, 0.0);
    assert_eq!(out[2].lambda, 0.0);
    assert!(
        out[3..].iter().all(|r| r.lambda == 0.0),
        "旧帧级入口对关节行仍是冷启动"
    );

    // 新入口两张缓存各喂各的，互不串味。
    let mut out: Vec<ConstraintRow> = Vec::new();
    build_frame_rows_with_warm(
        &[manifold],
        &[spec],
        &bodies,
        &exact_contact_cfg(),
        &exact_joint_cfg(),
        FrameWarmStart::new(Some(&contact_cache), Some(&joint_cache)),
        &mut out,
    );
    assert_eq!(out[0].lambda, 4.0);
    let joint_lambdas: Vec<f32> = out[3..].iter().map(|r| r.lambda).collect();
    assert_eq!(joint_lambdas, vec![1.0, 2.0, 3.0]);

    // `FrameWarmStart::NONE` 与不传等价（两张缓存都冷启动）。
    let mut out: Vec<ConstraintRow> = Vec::new();
    build_frame_rows_with_warm(
        &[],
        &[spec],
        &bodies,
        &exact_contact_cfg(),
        &exact_joint_cfg(),
        FrameWarmStart::NONE,
        &mut out,
    );
    assert!(out.iter().all(|r| r.lambda == 0.0));
    assert_eq!(FrameWarmStart::default(), FrameWarmStart::NONE);
}
