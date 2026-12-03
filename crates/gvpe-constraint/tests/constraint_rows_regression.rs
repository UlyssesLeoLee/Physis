//! `gvpe-constraint` 约束行回归（**公开 API** 视角）。
//!
//! ## 为什么要有这一层
//!
//! crate 内只有一个 `src/tests.rs` 单元测试模块，与被测代码**同 crate**。
//! 真正会出事的回归是**公开面**回归：`pub use` 导出被改动、`pub fn` 签名被改动、
//! 公开结构体字段被改动 —— 这些都会让下游 crate（`gvpe-runtime` / `gvpe-solver` /
//! `gvpe-ffi`）编译失败或行为漂移，而 crate 内单元测试**照样全绿**。
//!
//! 本文件只经由 `gvpe_constraint` 的**公开导出**调用，钉住下列契约：
//!
//! - **`JointSpec` canonicalize 等价类**：去重判据 = 内容全序比较
//!   `compare_joint_specs`；等价类边界 = `(body_a, body_b, kind, anchor_a,
//!   anchor_b, rest_length, compliance)` 七个字段；
//! - **`ContactManifold` canonicalize 等价类**：同上，比较键 =
//!   `(body_a, body_b, 点数, 逐点 (position, normal, penetration))`；
//! - **顺序不变性**：任意输入排列经规范化后产出的行序列**逐位**相同；
//! - **关节行的雅可比布局与双边边界**：点行 3 条 / 距离行 1 条 / 固定关节 6 条
//!   （`MAX_JOINT_ROWS`），边界一律 `[-inf, +inf]`；
//! - **接触行的行数与单边边界**：每接触点 3 行（`ROWS_PER_CONTACT`），法向行
//!   `lower = 0` / `upper = +inf`，摩擦行 `bias = 0`；
//! - **Baumgarte bias 的符号约定**：接触法向行 `bias = -bias_beta·depth/dt`，
//!   关节点行 `bias = +bias_beta·C/dt`；
//! - **warm-start 行为**：命中 → 恢复法向 `lambda` 并把摩擦 box 撑到
//!   `±mu·|lambda|`；未命中 → 冷启动（`lambda = 0`）。
//!
//! ## 已知缺口（characterization）
//!
//! `build_frame_rows`（`gvpe-runtime` 实际调用的**生产路径**）**不**把关节 warm
//! 缓存喂给关节行 —— 关节行每个子步仍从零构建。本文件用 `known_gap_*` 命名的
//! 测试固化这一**当前真实行为**。依据：`crates/gvpe-constraint/src/lib.rs` 的
//! `KNOWN_GAPS` #10（"能力已落地 / 接线被上游阻塞"）与
//! `crates/gvpe-constraint/src/frame.rs` 的 `build_frame_rows` 文档
//! （"`warm` **只喂给接触路径**：关节行是冷启动的"）。
//!
//! ## crate 级 lint 允许说明
//!
//! 与 crate 根 `lib.rs` 对齐：
//! - `clippy::doc_markdown`：集成测试的模块级 doc 沿用 crate 内注释风格；
//! - `clippy::many_single_char_names`：约束夹具里的 `a` / `b` / `n` 是物理惯例；
//! - `clippy::missing_const_for_fn`：测试夹具不需要 `const fn`。

#![allow(clippy::doc_markdown)]
#![allow(clippy::many_single_char_names)]
#![allow(clippy::missing_const_for_fn)]

use core::cmp::Ordering;

use gvpe_collision::{ContactManifold, ContactPoint};
use gvpe_constraint::{
    build_frame_rows, build_frame_rows_with_warm, build_joint_row, build_joint_rows_into_with_warm,
    canonicalize_joint_specs, canonicalize_manifolds, compare_joint_specs, compare_manifolds,
    BodyFrames, ContactAnchors, ContactConfig, ContactConstraint, ContactKey, FrameWarmStart,
    JointConfig, JointKey, JointKind, JointSpec, JointWarmStartCache, WarmStartCache,
    MAX_JOINT_ROWS, ROWS_PER_CONTACT,
};
use gvpe_core::BodyHandle;
use gvpe_math::{Quat, Vec3};
use gvpe_solver::{BodySlab, ConstraintRow};

// ============================================================================
// 夹具
// ============================================================================

/// 数值断言：`|actual - expected| <= tol`（对有限值）。
fn assert_close(actual: f32, expected: f32, tol: f32, tag: &str) {
    assert!(
        (actual - expected).abs() <= tol,
        "{tag}: 实际 {actual}，期望 {expected}，容差 {tol}"
    );
}

/// 无穷值断言（按位比较，避开浮点相等比较）。
fn assert_inf_eq(actual: f32, expected: f32, tag: &str) {
    assert_eq!(actual.to_bits(), expected.to_bits(), "{tag}: 无穷值不一致");
}

/// 关节规格的 body 句柄。
fn body(index: u32) -> BodyHandle {
    BodyHandle::new(index, 0)
}

/// 接触点。
fn point(position: Vec3, normal: Vec3, penetration: f32) -> ContactPoint {
    ContactPoint {
        position,
        normal,
        penetration,
    }
}

/// 球窝（点）关节规格。
fn point_spec(a: BodyHandle, b: BodyHandle, anchor_a: Vec3, anchor_b: Vec3) -> JointSpec {
    JointSpec::Point {
        body_a: a,
        body_b: b,
        anchor_a,
        anchor_b,
        compliance: 0.0,
    }
}

/// 距离关节规格。
fn distance_spec(a: BodyHandle, b: BodyHandle, rest_length: f32) -> JointSpec {
    JointSpec::Distance {
        body_a: a,
        body_b: b,
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        rest_length,
        compliance: 0.0,
    }
}

/// 固定关节规格。
fn fixed_spec(a: BodyHandle, b: BodyHandle) -> JointSpec {
    JointSpec::Fixed {
        body_a: a,
        body_b: b,
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        compliance: 0.0,
    }
}

/// 两个 body 的位姿快照（B 沿 +X 偏移 `1.0`，制造位置误差）。
fn frames() -> BodyFrames {
    BodyFrames::new(
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::new(1.0, 0.0, 0.0),
        Quat::IDENTITY,
    )
}

/// 两个动态 body 的 slab（body 0 与 body 1）。
fn slab_with_two_bodies() -> (BodySlab, BodyHandle, BodyHandle) {
    let mut slab = BodySlab::with_capacity(4);
    let (a, _) = slab
        .insert_dynamic(1.0, [1.0, 1.0, 1.0])
        .expect("动态 body 应插入成功");
    let (b, _) = slab
        .insert_dynamic(1.0, [1.0, 1.0, 1.0])
        .expect("动态 body 应插入成功");
    (slab, a, b)
}

/// 标准接触流形：A = body 0、B = body 1，单点接触，沿 +Y 法向，深度 `penetration`。
fn standard_manifold(penetration: f32) -> ContactManifold {
    ContactManifold::single(
        body(0),
        body(1),
        point(Vec3::new(0.5, 0.0, 0.0), Vec3::Y, penetration),
    )
}

/// 标准接触锚点。
fn standard_anchors() -> ContactAnchors {
    ContactAnchors::new(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0))
}

/// 行的雅可比线性块 A 侧（`J_a_lin`）。
fn jac_a_lin(row: &ConstraintRow) -> Vec3 {
    Vec3::new(row.jacobian[0], row.jacobian[1], row.jacobian[2])
}

/// 行的雅可比线性块 B 侧（`J_b_lin`）。
fn jac_b_lin(row: &ConstraintRow) -> Vec3 {
    Vec3::new(row.jacobian[6], row.jacobian[7], row.jacobian[8])
}

/// 行的雅可比角块 A 侧（`J_a_ang`）。
fn jac_a_ang(row: &ConstraintRow) -> Vec3 {
    Vec3::new(row.jacobian[3], row.jacobian[4], row.jacobian[5])
}

/// 行的雅可比角块 B 侧（`J_b_ang`）。
fn jac_b_ang(row: &ConstraintRow) -> Vec3 {
    Vec3::new(row.jacobian[9], row.jacobian[10], row.jacobian[11])
}

/// 行的雅可比的**逐位**指纹（避开浮点相等比较）。
fn jacobian_bits(row: &ConstraintRow) -> [u32; 12] {
    let mut out = [0_u32; 12];
    for (slot, v) in out.iter_mut().zip(row.jacobian.iter()) {
        *slot = v.to_bits();
    }
    out
}

// ============================================================================
// 判定 1：JointSpec canonicalize 等价类
// ============================================================================

/// 内容完全相同的规格必须被去重；只要有一个字段不同就必须保留。
#[test]
fn canonicalize_joint_specs_dedups_only_identical_specs() {
    let a = body(0);
    let b = body(1);
    let base = point_spec(a, b, Vec3::ZERO, Vec3::ZERO);
    let mut specs = vec![base, base, base];
    let removed = canonicalize_joint_specs(&mut specs);
    assert_eq!(removed, 2, "3 份相同规格应去掉 2 份");
    assert_eq!(specs.len(), 1, "去重后应只剩 1 份");
    assert_eq!(
        compare_joint_specs(&specs[0], &base),
        Ordering::Equal,
        "保留下来的应是等价类代表"
    );
}

/// 等价类的边界 = 比较键覆盖的**全部七个字段**：任一字段不同都不得合并。
#[test]
fn canonicalize_joint_specs_treats_every_compared_field_as_part_of_the_class() {
    let a = body(0);
    let b = body(1);
    let base = point_spec(a, b, Vec3::ZERO, Vec3::ZERO);

    // body_a 不同。
    let mut different_body_a = vec![base, point_spec(body(2), b, Vec3::ZERO, Vec3::ZERO)];
    // body_b 不同。
    let mut different_body_b = vec![base, point_spec(a, body(2), Vec3::ZERO, Vec3::ZERO)];
    // kind 不同。
    let mut different_kind = vec![base, fixed_spec(a, b)];
    // anchor_a 不同。
    let mut different_anchor_a = vec![base, point_spec(a, b, Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO)];
    // anchor_b 不同。
    let mut different_anchor_b = vec![base, point_spec(a, b, Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0))];
    // compliance 不同。
    let mut different_compliance = vec![
        base,
        JointSpec::Point {
            body_a: a,
            body_b: b,
            anchor_a: Vec3::ZERO,
            anchor_b: Vec3::ZERO,
            compliance: 0.5,
        },
    ];
    // rest_length 不同（Distance kind）。
    let mut different_rest = vec![distance_spec(a, b, 1.0), distance_spec(a, b, 2.0)];

    for (name, specs) in [
        ("body_a", &mut different_body_a),
        ("body_b", &mut different_body_b),
        ("kind", &mut different_kind),
        ("anchor_a", &mut different_anchor_a),
        ("anchor_b", &mut different_anchor_b),
        ("compliance", &mut different_compliance),
        ("rest_length", &mut different_rest),
    ] {
        let removed = canonicalize_joint_specs(specs);
        assert_eq!(removed, 0, "{name} 不同不得被合并");
        assert_eq!(specs.len(), 2, "{name} 不同不得被合并");
    }
}

/// 规范化必须**与输入顺序无关**：同一组规格的不同排列产出同一序列。
#[test]
fn canonicalize_joint_specs_is_order_independent() {
    let a = body(0);
    let b = body(1);
    let s0 = point_spec(a, b, Vec3::ZERO, Vec3::ZERO);
    let s1 = point_spec(a, b, Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO);
    let s2 = fixed_spec(a, b);
    let s3 = distance_spec(a, b, 1.5);

    let mut forward = vec![s0, s1, s2, s3];
    let mut reversed = vec![s3, s2, s1, s0];
    canonicalize_joint_specs(&mut forward);
    canonicalize_joint_specs(&mut reversed);
    assert_eq!(forward.len(), reversed.len());
    for (x, y) in forward.iter().zip(reversed.iter()) {
        assert_eq!(
            compare_joint_specs(x, y),
            Ordering::Equal,
            "规范化后的序列应与输入顺序无关"
        );
    }
}

/// 比较器必须是全序：自反 + 反对称。
#[test]
fn compare_joint_specs_is_reflexive_and_antisymmetric() {
    let a = body(0);
    let b = body(1);
    let x = point_spec(a, b, Vec3::new(1.0, 2.0, 3.0), Vec3::ZERO);
    let y = fixed_spec(a, b);
    assert_eq!(compare_joint_specs(&x, &x), Ordering::Equal);
    assert_eq!(compare_joint_specs(&y, &y), Ordering::Equal);
    assert_eq!(
        compare_joint_specs(&x, &y),
        compare_joint_specs(&y, &x).reverse(),
        "比较器必须反对称"
    );
}

/// `JointKey` 的等价类必须与 canonicalize 的去重类**一致**。
#[test]
fn joint_key_equivalence_class_matches_canonicalize_dedup_class() {
    let a = body(0);
    let b = body(1);
    let x = point_spec(a, b, Vec3::ZERO, Vec3::ZERO);
    let y = point_spec(a, b, Vec3::ZERO, Vec3::ZERO);
    let z = point_spec(a, b, Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO);
    assert_eq!(JointKey::of(&x), JointKey::of(&y), "同内容规格派生同键");
    assert_ne!(JointKey::of(&x), JointKey::of(&z), "异内容规格派生异键");
    assert_eq!(JointKey::of(&x).spec(), x, "键必须能无损回构规格");
}

// ============================================================================
// 判定 2：ContactManifold canonicalize 等价类
// ============================================================================

/// 内容完全相同的流形必须被去重；接触点任一字段不同都必须保留。
#[test]
fn canonicalize_manifolds_dedups_only_identical_manifolds() {
    let m = standard_manifold(0.01);
    let mut same = vec![m.clone(), m.clone()];
    assert_eq!(canonicalize_manifolds(&mut same), 1, "相同流形应去掉 1 份");
    assert_eq!(same.len(), 1);

    let other_depth = ContactManifold::single(
        body(0),
        body(1),
        point(Vec3::new(0.5, 0.0, 0.0), Vec3::Y, 0.02),
    );
    let mut different = vec![m, other_depth];
    assert_eq!(
        canonicalize_manifolds(&mut different),
        0,
        "穿透不同不得被合并"
    );
    assert_eq!(different.len(), 2);
}

/// 规范化后的流形序列必须与输入顺序无关。
#[test]
fn canonicalize_manifolds_is_order_independent() {
    let m0 = standard_manifold(0.01);
    let m1 = ContactManifold::single(
        body(0),
        body(2),
        point(Vec3::new(0.5, 0.0, 0.0), Vec3::Y, 0.02),
    );
    let m2 = ContactManifold::single(
        body(1),
        body(2),
        point(Vec3::new(0.0, 0.5, 0.0), Vec3::X, 0.03),
    );
    let mut forward = vec![m0.clone(), m1.clone(), m2.clone()];
    let mut reversed = vec![m2, m1, m0];
    canonicalize_manifolds(&mut forward);
    canonicalize_manifolds(&mut reversed);
    assert_eq!(forward.len(), reversed.len());
    for (x, y) in forward.iter().zip(reversed.iter()) {
        assert_eq!(
            compare_manifolds(x, y),
            Ordering::Equal,
            "规范化后的流形序列应与输入顺序无关"
        );
    }
}

// ============================================================================
// 判定 3：关节行的雅可比布局与双边边界
// ============================================================================

/// 球窝关节：3 条**双边**点行，雅可比线性块分别是 `-axis` / `+axis`。
#[test]
fn point_joint_emits_three_bilateral_rows() {
    let spec = point_spec(body(0), body(1), Vec3::ZERO, Vec3::ZERO);
    let row =
        build_joint_row(&spec, &frames(), &JointConfig::default()).expect("非退化点关节应产出行");
    assert_eq!(row.kind(), JointKind::Point);
    assert_eq!(row.len(), 3, "球窝关节应产出 3 条点行");
    let rows = row.rows();
    let axes = [Vec3::X, Vec3::Y, Vec3::Z];
    for (i, r) in rows.iter().enumerate() {
        assert_inf_eq(r.lower, f32::NEG_INFINITY, "点行下界");
        assert_inf_eq(r.upper, f32::INFINITY, "点行上界");
        assert_close(r.lambda, 0.0, 0.0, "冷启动点行的 lambda");
        assert_close(
            jac_a_lin(r).dot(axes[i]),
            -1.0,
            1e-6,
            "点行的 J_a_lin = -axis",
        );
        assert_close(
            jac_b_lin(r).dot(axes[i]),
            1.0,
            1e-6,
            "点行的 J_b_lin = +axis",
        );
    }
}

/// 固定关节：3 条点行 + 3 条**角行**；角行的线性块全零、角块是 `-axis` / `+axis`，
/// 且 `bias = 0`（只锁角速度，不修正角位置误差）。
#[test]
fn fixed_joint_emits_three_point_and_three_angular_rows() {
    let spec = fixed_spec(body(0), body(1));
    let row =
        build_joint_row(&spec, &frames(), &JointConfig::default()).expect("非退化固定关节应产出行");
    assert_eq!(row.kind(), JointKind::Fixed);
    assert_eq!(row.len(), 6, "固定关节应产出 6 条行");
    assert_eq!(row.len(), MAX_JOINT_ROWS, "固定关节行数应等于容量上限");
    assert_eq!(row.anchor_rows().len(), 3, "前 3 条应是点行");
    assert_eq!(row.angular_rows().len(), 3, "后 3 条应是角行");

    let axes = [Vec3::X, Vec3::Y, Vec3::Z];
    for (i, r) in row.angular_rows().iter().enumerate() {
        assert_close(r.bias, 0.0, 0.0, "角行不做角位置修正");
        assert_inf_eq(r.lower, f32::NEG_INFINITY, "角行下界");
        assert_inf_eq(r.upper, f32::INFINITY, "角行上界");
        assert_close(jac_a_lin(r).length(), 0.0, 0.0, "角行的线性块 A 侧应全零");
        assert_close(jac_b_lin(r).length(), 0.0, 0.0, "角行的线性块 B 侧应全零");
        assert_close(
            jac_a_ang(r).dot(axes[i]),
            -1.0,
            1e-6,
            "角行的 J_a_ang = -axis",
        );
        assert_close(
            jac_b_ang(r).dot(axes[i]),
            1.0,
            1e-6,
            "角行的 J_b_ang = +axis",
        );
    }
}

/// 距离关节：1 条双边行，线性块沿锚点连线方向。
#[test]
fn distance_joint_emits_single_row_with_bilateral_bounds() {
    let spec = distance_spec(body(0), body(1), 1.0);
    let row =
        build_joint_row(&spec, &frames(), &JointConfig::default()).expect("非退化距离关节应产出行");
    assert_eq!(row.kind(), JointKind::Distance);
    assert_eq!(row.len(), 1, "距离关节应产出 1 条行");
    let r = &row.rows()[0];
    assert_inf_eq(r.lower, f32::NEG_INFINITY, "距离行下界");
    assert_inf_eq(r.upper, f32::INFINITY, "距离行上界");
    // B 在 A 的 +X 方向 1.0 ⇒ 方向 = +X。
    assert_close(jac_a_lin(r).x, -1.0, 1e-6, "距离行的 J_a_lin");
    assert_close(jac_b_lin(r).x, 1.0, 1e-6, "距离行的 J_b_lin");
}

/// 自指关节与锚点重合的距离关节必须被拒绝（返 `None` 而非 panic）。
#[test]
fn degenerate_joints_are_rejected_without_panic() {
    let self_joint = point_spec(body(0), body(0), Vec3::ZERO, Vec3::ZERO);
    assert!(
        build_joint_row(&self_joint, &frames(), &JointConfig::default()).is_none(),
        "自指关节必须被拒绝"
    );
    let coincident = distance_spec(body(0), body(1), 0.0);
    let same_place = BodyFrames::new(Vec3::ZERO, Quat::IDENTITY, Vec3::ZERO, Quat::IDENTITY);
    assert!(
        build_joint_row(&coincident, &same_place, &JointConfig::default()).is_none(),
        "锚点重合的距离关节必须被拒绝"
    );
}

/// 关节点的 `bias` 必须遵循 Baumgarte 公式 `bias = +bias_beta·C/dt`，
/// 其中 `C = (world_b - world_a)·axis`。
#[test]
fn joint_point_bias_follows_baumgarte_formula() {
    let cfg = JointConfig {
        bias_beta: 0.2,
        dt: 0.5,
    };
    let spec = point_spec(body(0), body(1), Vec3::ZERO, Vec3::ZERO);
    let row = build_joint_row(&spec, &frames(), &cfg).expect("应产出行");
    // B 沿 +X 偏移 1.0 ⇒ X 轴点行的 C = 1.0 ⇒ bias = 0.2 * 1.0 / 0.5 = 0.4。
    assert_close(row.rows()[0].bias, 0.4, 1e-5, "X 轴点行的 bias");
    // Y / Z 轴点行的 C = 0 ⇒ bias = 0。
    assert_close(row.rows()[1].bias, 0.0, 1e-6, "Y 轴点行的 bias");
    assert_close(row.rows()[2].bias, 0.0, 1e-6, "Z 轴点行的 bias");
}

// ============================================================================
// 判定 4：接触行的行数、边界与 bias
// ============================================================================

/// 每个接触点产出 3 行（`ROWS_PER_CONTACT`）：法向行 + 2 条摩擦行。
#[test]
fn contact_constraint_emits_three_rows_per_point() {
    assert_eq!(ROWS_PER_CONTACT, 3, "每接触点的行数常量");
    let manifold = ContactManifold::multi(
        body(0),
        body(1),
        &[
            point(Vec3::new(0.25, 0.0, 0.0), Vec3::Y, 0.01),
            point(Vec3::new(0.75, 0.0, 0.0), Vec3::Y, 0.02),
        ],
    );
    let constraint =
        ContactConstraint::build(&manifold, standard_anchors(), &ContactConfig::default());
    assert_eq!(constraint.point_count(), 2, "应接受 2 个接触点");
    assert_eq!(constraint.len(), 6, "2 个接触点应产出 6 行");
    assert_eq!(constraint.keys().len(), 2, "每个法向行对应一个键");
}

/// 法向行是**单边**的（`lower = 0` / `upper = +inf`）；摩擦行 `bias = 0`，
/// 冷启动时 box 零宽度。
#[test]
fn contact_normal_row_is_unilateral_and_friction_rows_are_biased_free() {
    let cfg = ContactConfig {
        bias_beta: 0.2,
        dt: 0.5,
        mu: 0.3,
        max_penetration: 1.0,
    };
    let manifold = standard_manifold(0.1);
    let constraint = ContactConstraint::build(&manifold, standard_anchors(), &cfg);
    let normal = constraint.normal_row(0).expect("第 0 个接触点应有法向行");
    assert_close(normal.lower, 0.0, 0.0, "法向行下界");
    assert_inf_eq(normal.upper, f32::INFINITY, "法向行上界");
    assert_close(
        jac_a_lin(normal).dot(Vec3::Y),
        -1.0,
        1e-6,
        "法向行的 J_a_lin = -n",
    );
    assert_close(
        jac_b_lin(normal).dot(Vec3::Y),
        1.0,
        1e-6,
        "法向行的 J_b_lin = +n",
    );
    // bias = -bias_beta * depth / dt = -0.2 * 0.1 / 0.5 = -0.04。
    assert_close(normal.bias, -0.04, 1e-5, "法向行的 Baumgarte bias");

    let friction = constraint
        .friction_rows(0)
        .expect("第 0 个接触点应有 2 条摩擦行");
    for f in friction {
        assert_close(f.bias, 0.0, 0.0, "摩擦行不做位置修正");
        assert_close(f.lower, 0.0, 0.0, "冷启动摩擦行下界");
        assert_close(f.upper, 0.0, 0.0, "冷启动摩擦行上界");
    }
}

/// 接触法向行的 `bias` 必须是负的（重叠越深修正越强，方向为分离）。
#[test]
fn contact_normal_bias_grows_with_penetration_depth() {
    let cfg = ContactConfig {
        bias_beta: 0.2,
        dt: 0.5,
        mu: 0.3,
        max_penetration: 1.0,
    };
    let shallow = ContactConstraint::build(&standard_manifold(0.1), standard_anchors(), &cfg);
    let deep = ContactConstraint::build(&standard_manifold(0.2), standard_anchors(), &cfg);
    let b_shallow = shallow.normal_row(0).expect("应有法向行").bias;
    let b_deep = deep.normal_row(0).expect("应有法向行").bias;
    assert!(b_shallow < 0.0, "浅穿透的 bias 应为负，实测 {b_shallow}");
    assert!(
        b_deep < b_shallow,
        "更深的穿透应给出更强的修正：{b_deep} vs {b_shallow}"
    );
    assert_close(b_deep, 2.0 * b_shallow, 1e-5, "bias 与深度成正比");
}

// ============================================================================
// 判定 5：warm-start 行为
// ============================================================================

/// 接触 warm-start 命中：法向行 `lambda` 恢复，摩擦 box 撑到 `±mu·|lambda|`。
#[test]
fn contact_warm_start_hit_restores_lambda_and_widens_friction_box() {
    let cfg = ContactConfig {
        bias_beta: 0.2,
        dt: 0.5,
        mu: 0.3,
        max_penetration: 1.0,
    };
    let manifold = standard_manifold(0.1);
    let mut cache = WarmStartCache::new();
    let key = ContactKey::new(manifold.body_a, manifold.body_b, 0);
    cache.record(key, 2.0);

    let constraint =
        ContactConstraint::build_with_warm_start(&manifold, standard_anchors(), &cfg, Some(&cache));
    let normal = constraint.normal_row(0).expect("应有法向行");
    assert_close(normal.lambda, 2.0, 1e-6, "命中后的法向行 lambda");
    let friction = constraint.friction_rows(0).expect("应有摩擦行");
    for f in friction {
        assert_close(f.lower, -0.6, 1e-6, "命中后的摩擦行下界 = -mu·|lambda|");
        assert_close(f.upper, 0.6, 1e-6, "命中后的摩擦行上界 = +mu·|lambda|");
    }
}

/// 接触 warm-start 未命中：冷启动（`lambda = 0`，摩擦 box 零宽度）。
#[test]
fn contact_warm_start_miss_is_cold_start() {
    let cfg = ContactConfig::default();
    let manifold = standard_manifold(0.1);
    let cache = WarmStartCache::new();
    let constraint =
        ContactConstraint::build_with_warm_start(&manifold, standard_anchors(), &cfg, Some(&cache));
    let normal = constraint.normal_row(0).expect("应有法向行");
    assert_close(normal.lambda, 0.0, 0.0, "未命中时的法向行 lambda");
    let friction = constraint.friction_rows(0).expect("应有摩擦行");
    for f in friction {
        assert_close(f.lower, 0.0, 0.0, "未命中时的摩擦行下界");
        assert_close(f.upper, 0.0, 0.0, "未命中时的摩擦行上界");
    }
}

/// 关节 warm-start 命中：逐行冲量按行序对齐写回。
#[test]
fn joint_warm_start_hit_populates_initial_lambda() {
    let (slab, a, b) = slab_with_two_bodies();
    let spec = point_spec(a, b, Vec3::ZERO, Vec3::ZERO);
    let mut cache = JointWarmStartCache::new();
    cache.record(JointKey::of(&spec), &[1.0, 2.0, 3.0]);

    let mut out: Vec<ConstraintRow> = Vec::new();
    let report = build_joint_rows_into_with_warm(
        &[spec],
        &slab,
        &JointConfig::default(),
        Some(&cache),
        &mut out,
    );
    assert_eq!(report.stats.joints_built, 1, "关节应成功产出");
    assert_eq!(out.len(), 3, "球窝关节应产出 3 行");
    assert_close(out[0].lambda, 1.0, 1e-6, "第 0 行的 warm-start lambda");
    assert_close(out[1].lambda, 2.0, 1e-6, "第 1 行的 warm-start lambda");
    assert_close(out[2].lambda, 3.0, 1e-6, "第 2 行的 warm-start lambda");
}

/// 关节 warm-start 未命中：冷启动（`lambda = 0`）。
#[test]
fn joint_warm_start_miss_is_cold_start() {
    let (slab, a, b) = slab_with_two_bodies();
    let spec = point_spec(a, b, Vec3::ZERO, Vec3::ZERO);
    let cache = JointWarmStartCache::new();
    let mut out: Vec<ConstraintRow> = Vec::new();
    build_joint_rows_into_with_warm(
        &[spec],
        &slab,
        &JointConfig::default(),
        Some(&cache),
        &mut out,
    );
    assert_eq!(out.len(), 3);
    for r in &out {
        assert_close(r.lambda, 0.0, 0.0, "未命中时的关节行 lambda");
    }
}

/// `JointLambdas` 的行数守卫：宽度不符时**整体冷启动**（一行都不写）。
#[test]
fn joint_warm_start_with_mismatched_width_is_ignored_wholesale() {
    let (slab, a, b) = slab_with_two_bodies();
    let spec = point_spec(a, b, Vec3::ZERO, Vec3::ZERO);
    let mut cache = JointWarmStartCache::new();
    // 球窝关节有 3 行，这里只塞 1 个冲量 ⇒ 宽度不符。
    cache.record(JointKey::of(&spec), &[7.0]);
    let mut out: Vec<ConstraintRow> = Vec::new();
    build_joint_rows_into_with_warm(
        &[spec],
        &slab,
        &JointConfig::default(),
        Some(&cache),
        &mut out,
    );
    assert_eq!(out.len(), 3);
    for r in &out {
        assert_close(r.lambda, 0.0, 0.0, "宽度不符时必须整体冷启动");
    }
}

// ============================================================================
// 判定 6：帧级行序与顺序不变性
// ============================================================================

/// 帧级入口必须"接触行在前、关节行在后"。
#[test]
fn build_frame_rows_places_contact_rows_before_joint_rows() {
    let (slab, a, b) = slab_with_two_bodies();
    let manifold = ContactManifold::single(a, b, point(Vec3::new(0.5, 0.0, 0.0), Vec3::Y, 0.01));
    let spec = point_spec(a, b, Vec3::ZERO, Vec3::ZERO);
    let mut out: Vec<ConstraintRow> = Vec::new();
    let report = build_frame_rows(
        &[manifold],
        &[spec],
        &slab,
        &ContactConfig::default(),
        &JointConfig::default(),
        None,
        &mut out,
    );
    assert_eq!(report.stats.contacts_accepted, 1, "应接受 1 个接触点");
    assert_eq!(report.stats.joints_built, 1, "应建成 1 个关节");
    assert_eq!(out.len(), 6, "1 个接触点（3 行）+ 1 个球窝关节（3 行）");
    // 前 3 行是接触行（法向 + 摩擦），法向行的法向块沿 +Y。
    assert_close(jac_a_lin(&out[0]).dot(Vec3::Y), -1.0, 1e-6, "接触法向行");
    // 后 3 行是关节点行（J_a_lin = -axis，X 轴）。
    assert_close(jac_a_lin(&out[3]).x, -1.0, 1e-6, "关节 X 轴点行");
    assert_close(jac_a_lin(&out[4]).y, -1.0, 1e-6, "关节 Y 轴点行");
}

/// **顺序不变性**：同一组输入的不同排列，产出的行序列**逐位**相同。
#[test]
fn shuffled_inputs_yield_identical_frame_rows() {
    let (slab, a, b) = slab_with_two_bodies();
    let m0 = ContactManifold::single(a, b, point(Vec3::new(0.25, 0.0, 0.0), Vec3::Y, 0.01));
    let m1 = ContactManifold::single(a, b, point(Vec3::new(0.75, 0.0, 0.0), Vec3::Y, 0.02));
    let j0 = point_spec(a, b, Vec3::ZERO, Vec3::ZERO);
    let j1 = fixed_spec(a, b);

    let mut manifolds = vec![m0.clone(), m1.clone()];
    let mut joints = vec![j0, j1];
    canonicalize_manifolds(&mut manifolds);
    canonicalize_joint_specs(&mut joints);

    let mut forward: Vec<ConstraintRow> = Vec::new();
    build_frame_rows(
        &manifolds,
        &joints,
        &slab,
        &ContactConfig::default(),
        &JointConfig::default(),
        None,
        &mut forward,
    );

    let mut reversed_manifolds = vec![m1, m0];
    let mut reversed_joints = vec![joints[1], joints[0]];
    canonicalize_manifolds(&mut reversed_manifolds);
    canonicalize_joint_specs(&mut reversed_joints);

    let mut backward: Vec<ConstraintRow> = Vec::new();
    build_frame_rows(
        &reversed_manifolds,
        &reversed_joints,
        &slab,
        &ContactConfig::default(),
        &JointConfig::default(),
        None,
        &mut backward,
    );

    assert_eq!(forward.len(), backward.len(), "行数必须一致");
    for (i, (x, y)) in forward.iter().zip(backward.iter()).enumerate() {
        assert_eq!(
            jacobian_bits(x),
            jacobian_bits(y),
            "第 {i} 行的雅可比必须逐位相同"
        );
        assert_eq!(
            x.bias.to_bits(),
            y.bias.to_bits(),
            "第 {i} 行的 bias 必须逐位相同"
        );
        assert_eq!(x.body_a, y.body_a, "第 {i} 行的 body_a 必须一致");
        assert_eq!(x.body_b, y.body_b, "第 {i} 行的 body_b 必须一致");
    }
}

/// 缺 body 的流形 / 关节必须被跳过并计数，不得 panic。
#[test]
fn missing_bodies_are_skipped_and_counted() {
    let (slab, _a, b) = slab_with_two_bodies();
    let missing = body(999);
    let manifold =
        ContactManifold::single(missing, b, point(Vec3::new(0.5, 0.0, 0.0), Vec3::Y, 0.01));
    let spec = point_spec(missing, b, Vec3::ZERO, Vec3::ZERO);
    let mut out: Vec<ConstraintRow> = Vec::new();
    let report = build_frame_rows(
        &[manifold],
        &[spec],
        &slab,
        &ContactConfig::default(),
        &JointConfig::default(),
        None,
        &mut out,
    );
    assert_eq!(report.stats.manifolds_skipped, 1, "缺 body 的流形应被跳过");
    assert_eq!(report.stats.joints_skipped, 1, "缺 body 的关节应被跳过");
    assert!(out.is_empty(), "被跳过的输入不得产出任何行");
}

// ============================================================================
// 判定 7：已知缺口（characterization，断言当前真实行为）
// ============================================================================

/// **已知缺口**：`build_frame_rows` —— `gvpe-runtime` 实际调用的**生产路径** ——
/// **不**把关节 warm 缓存喂给关节行：即使缓存里有该关节的冲量，关节行的
/// `lambda` 仍是 `0`（冷启动）。
///
/// 本测试固化的是**当前真实行为**，不是期望行为；将来接线完成后本测试会变红，
/// 届时应把 `KNOWN_GAPS` #10 标记为已关闭并更新本文件。
///
/// 依据：`crates/gvpe-constraint/src/lib.rs` 的 `KNOWN_GAPS` #10
/// （"`gvpe-runtime` 调用的仍是冷启动的 `build_joint_rows_into` /
/// `build_frame_rows`：生产里关节行**每个子步仍从零构建**"）与
/// `crates/gvpe-constraint/src/frame.rs` 的 `build_frame_rows` 文档
/// （"`warm` **只喂给接触路径**：关节行是冷启动的"）。
#[test]
fn known_gap_build_frame_rows_keeps_joint_rows_cold_even_with_warm_cache() {
    let (slab, a, b) = slab_with_two_bodies();
    let spec = point_spec(a, b, Vec3::ZERO, Vec3::ZERO);
    let mut joint_cache = JointWarmStartCache::new();
    joint_cache.record(JointKey::of(&spec), &[1.0, 2.0, 3.0]);

    // 生产路径：`build_frame_rows` 的 `warm` 参数只接受接触缓存。
    let mut out: Vec<ConstraintRow> = Vec::new();
    build_frame_rows(
        &[],
        &[spec],
        &slab,
        &ContactConfig::default(),
        &JointConfig::default(),
        None,
        &mut out,
    );
    assert_eq!(out.len(), 3, "球窝关节应产出 3 行");
    for r in &out {
        assert_close(r.lambda, 0.0, 0.0, "生产路径的关节行必须是冷启动");
    }

    // 对照：`build_frame_rows_with_warm` + 关节缓存 ⇒ 关节行被 warm（能力已落地）。
    let mut warmed: Vec<ConstraintRow> = Vec::new();
    build_frame_rows_with_warm(
        &[],
        &[spec],
        &slab,
        &ContactConfig::default(),
        &JointConfig::default(),
        FrameWarmStart::new(None, Some(&joint_cache)),
        &mut warmed,
    );
    assert_eq!(warmed.len(), 3);
    assert_close(warmed[0].lambda, 1.0, 1e-6, "显式喂缓存时关节行被 warm");
    assert_close(warmed[1].lambda, 2.0, 1e-6, "显式喂缓存时关节行被 warm");
    assert_close(warmed[2].lambda, 3.0, 1e-6, "显式喂缓存时关节行被 warm");
}

/// **已知缺口**：`JointLambdas` 的缓存条目**只**按"关节规格全内容"建键，
/// 因此同一对 body 上的**两个内容相同的关节**共用一个键、互相覆盖冲量。
///
/// 本测试固化的是**当前真实行为**（后写入者胜），不是期望行为。
///
/// 依据：`crates/gvpe-constraint/src/warm_start.rs` 的 `JointKey` 文档
/// "失败模式"第 1 条（"未经规范化的输入里若含两个内容完全相同的规格，两者共用
/// 一个键、互相覆盖冲量"）与 `build_joint_rows_into_with_warm` 文档
/// "键的同一性前提"（"调用方应先做 `canonicalize_joint_specs`"）。
#[test]
fn known_gap_duplicate_joint_specs_share_one_warm_start_key() {
    let (slab, a, b) = slab_with_two_bodies();
    let spec = point_spec(a, b, Vec3::ZERO, Vec3::ZERO);
    let mut cache = JointWarmStartCache::new();
    cache.record(JointKey::of(&spec), &[1.0, 2.0, 3.0]);
    // 第二个内容相同但冲量不同的条目覆盖第一个。
    cache.record(JointKey::of(&spec), &[4.0, 5.0, 6.0]);
    assert_eq!(cache.len(), 1, "内容相同的规格共用一个键");

    let mut out: Vec<ConstraintRow> = Vec::new();
    build_joint_rows_into_with_warm(
        &[spec, spec],
        &slab,
        &JointConfig::default(),
        Some(&cache),
        &mut out,
    );
    assert_eq!(out.len(), 6, "两个关节各 3 行");
    // 两个关节都读到「最后写入」的那条冲量，且**按行序逐分量对齐**：
    // 第 `i` 行读第 `i` 个分量 —— 这是 `apply_joint_warm_start` 的契约
    // （`crates/gvpe-constraint/src/warm_start.rs`：`r.lambda = lambdas.warm_lambda(index)`），
    // 本文件上方那条对照测试钉的正是同一条契约（1.0 / 2.0 / 3.0 分行）。
    //
    // （实测事故 2026-12-03：本用例原先断言「所有行都等于 4.0」，于是
    //  第 1 行读到 5.0 时报「分量错位一位」，被误判成引擎缺陷。
    //  实际上引擎的映射是对的，错的是这条断言本身。）
    for (joint_index, joint_rows) in out.chunks(3).enumerate() {
        for (row_index, r) in joint_rows.iter().enumerate() {
            assert_close(
                r.lambda,
                4.0 + row_index as f32,
                1e-6,
                &format!("关节 {joint_index} 第 {row_index} 行：后写入胜出且按行序逐分量对齐"),
            );
        }
    }
}
