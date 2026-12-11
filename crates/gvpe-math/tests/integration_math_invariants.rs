//! `gvpe-math` 回归 —— 四元数 / 矩阵 / 向量 / AABB 的确定性不变量。
//!
//! 背景：`crates/gvpe-math/tests/proptest_vec3.rs` 已覆盖**随机**性质
//! （交换律 / 结合律 / 投影正交性 / AABB 交集 iff 重叠 等）。本文件补的是
//! **确定性具体值**断言：把关键不变式钉成可核对的数字，任何实现漂移都会立刻红。
//!
//! 覆盖的不变量：
//! - **Quat 归一化**：非单位四元数归一化后模长 == 1；零四元数归一化 == `IDENTITY`。
//! - **旋转保长**：`q.rotate_vec3(v)` 与 `v` 等长；绕 X 轴 90° 的**具体**结果。
//! - **逆旋转抵消正旋转**：`q.conjugate()` 是单位四元数的逆（且**仅**对单位四元数成立）。
//! - **旋转矩阵正交性**：`Mat3::from_quat(q)` 行/列正交归一、行列式 == +1、逆转置自洽。
//! - **Vec3 基础运算边界**：零向量归一化 / 零向量投影 / 反射 / lerp 端点 / 距离。
//! - **Aabb 边界**：`intersection` 与 `overlaps` 在**边界相切**时的语义（零体积交集）。

// 测试模块 lint 集中允许：与 `crates/gvpe-core/tests/integration_profile_runtime.rs` 同段说明
#![allow(dead_code)]
#![allow(unused_variables)]
#![allow(unused_parens)]
#![allow(missing_docs)]
#![allow(clippy::float_cmp)]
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

use gvpe_math::{Aabb, Mat3, Quat, Transform, Vec3};

/// 浮点容差（几何断言）。
const EPS: f32 = 1e-5;

/// 浮点容差（矩阵正交性断言，误差累积略大）。
const EPS_MAT: f32 = 1e-4;

/// 标量近似相等。
fn approx_eq(a: f32, b: f32) -> bool {
    (a - b).abs() < EPS
}

/// 向量近似相等。
fn vec3_approx_eq(a: Vec3, b: Vec3) -> bool {
    approx_eq(a.x, b.x) && approx_eq(a.y, b.y) && approx_eq(a.z, b.z)
}

/// 取 `Mat3` 的第 `row` 行第 `col` 列分量。
///
/// `Mat3` 是行优先 `m: [Vec3; 3]`，`Vec3` **没有** `Index` 实现，
/// 因此不能写 `m.m[row][col]` —— 必须显式按列取 `x` / `y` / `z`。
fn mat3_at(m: &Mat3, row: usize, col: usize) -> f32 {
    match col {
        0 => m.m[row].x,
        1 => m.m[row].y,
        _ => m.m[row].z,
    }
}

// ============================================================================
// Quat 归一化
// ============================================================================

#[test]
fn quat_normalize_produces_unit_quaternion() {
    let q = Quat::new(1.0, 2.0, 3.0, 4.0);
    let n = q.normalize();
    assert!(
        (n.length() - 1.0).abs() < 1e-6,
        "归一化后模长 {} != 1",
        n.length()
    );
    // 归一化不改变方向：n 与 q 成正比。
    let scale = n.x / q.x;
    assert!(approx_eq(n.y, q.y * scale));
    assert!(approx_eq(n.z, q.z * scale));
    assert!(approx_eq(n.w, q.w * scale));
    // 幂等：再归一化一次结果不变。
    assert_eq!(n.normalize(), n);
}

#[test]
fn quat_normalize_of_zero_is_identity() {
    assert_eq!(Quat::new(0.0, 0.0, 0.0, 0.0).normalize(), Quat::IDENTITY);
}

#[test]
fn quat_identity_normalize_is_identity() {
    assert_eq!(Quat::IDENTITY.normalize(), Quat::IDENTITY);
    assert!((Quat::IDENTITY.length() - 1.0).abs() < 1e-6);
}

#[test]
fn quat_from_axis_angle_is_unit_for_normalized_axis() {
    let q = Quat::from_axis_angle(Vec3::X, core::f32::consts::FRAC_PI_2);
    assert!(
        (q.length() - 1.0).abs() < 1e-6,
        "单位轴构造的四元数模长 {} != 1",
        q.length()
    );
    // 90° 绕 X：sin(45°)、cos(45°)。
    let s = std::f32::consts::FRAC_1_SQRT_2;
    assert!(approx_eq(q.x, s));
    assert!(approx_eq(q.y, 0.0));
    assert!(approx_eq(q.z, 0.0));
    assert!(approx_eq(q.w, s));
}

#[test]
// 解析式按教科书写法保留（`|axis|²·sin² + cos²`），**不**改写成 `mul_add`：
// 这里断言的是「公式长什么样」，容差 1e-5 远大于融合乘加带来的末位差，
// 改写只会让读者对不上公式。门禁 `-D warnings` 下用 allow 显式豁免。
#[allow(clippy::suboptimal_flops)]
fn quat_from_axis_angle_with_unnormalized_axis_is_not_unit() {
    // 文档契约："从旋转轴（**必须归一化**）和角度（弧度）构造"。
    // 解析式：|q|² = |axis|²·sin²(θ/2) + cos²(θ/2)。
    let axis = Vec3::new(2.0, 0.0, 0.0);
    let theta = 1.0_f32;
    let q = Quat::from_axis_angle(axis, theta);
    let s = (theta * 0.5).sin();
    let c = (theta * 0.5).cos();
    let expected_len_sq = axis.length_squared() * s * s + c * c;
    assert!(
        (q.length_squared() - expected_len_sq).abs() < 1e-5,
        "|q|² {} != 解析值 {}",
        q.length_squared(),
        expected_len_sq
    );
    // 非单位轴 → 结果**不是**单位四元数（|q| > 1）。
    assert!(q.length() > 1.0);
    // 归一化后恢复为单位四元数。
    assert!((q.normalize().length() - 1.0).abs() < 1e-6);
}

// ============================================================================
// 旋转保长 + 具体旋转结果
// ============================================================================

#[test]
fn quat_rotate_preserves_vector_length() {
    let q = Quat::from_axis_angle(Vec3::new(1.0, 2.0, 3.0).normalize(), 0.7);
    for v in [
        Vec3::new(1.0, 2.0, 3.0),
        Vec3::new(-4.5, 0.25, 6.0),
        Vec3::new(0.0, 0.0, 0.0),
    ] {
        let r = q.rotate_vec3(v);
        assert!(
            approx_eq(r.length(), v.length()),
            "旋转改变了向量长度：{} != {}",
            r.length(),
            v.length()
        );
    }
}

#[test]
fn quat_rotate_about_x_by_90deg_has_exact_result() {
    // 绕 X 轴 +90°：(x, y, z) → (x, -z, y)。
    let q = Quat::from_axis_angle(Vec3::X, core::f32::consts::FRAC_PI_2);
    let r = q.rotate_vec3(Vec3::new(1.0, 2.0, 3.0));
    assert!(
        vec3_approx_eq(r, Vec3::new(1.0, -3.0, 2.0)),
        "绕 X 90° 结果 {r:?} != (1, -3, 2)"
    );
    // 单位基向量同样。
    assert!(vec3_approx_eq(
        q.rotate_vec3(Vec3::Y),
        Vec3::new(0.0, 0.0, 1.0)
    ));
    assert!(vec3_approx_eq(
        q.rotate_vec3(Vec3::Z),
        Vec3::new(0.0, -1.0, 0.0)
    ));
}

// ============================================================================
// 逆旋转抵消正旋转
// ============================================================================

#[test]
fn quat_conjugate_cancels_forward_rotation() {
    let q = Quat::from_axis_angle(Vec3::new(0.0, 1.0, 1.0).normalize(), 1.1);
    let v = Vec3::new(1.0, -2.0, 0.5);
    // 先正后逆。
    let round_trip = q.conjugate().rotate_vec3(q.rotate_vec3(v));
    assert!(
        vec3_approx_eq(round_trip, v),
        "先正后逆得 {round_trip:?} != {v:?}"
    );
    // 先逆后正。
    let round_trip = q.rotate_vec3(q.conjugate().rotate_vec3(v));
    assert!(
        vec3_approx_eq(round_trip, v),
        "先逆后正得 {round_trip:?} != {v:?}"
    );
}

#[test]
fn quat_unit_conjugate_is_true_inverse() {
    let q = Quat::from_axis_angle(Vec3::Y, 0.9);
    let product = q.mul(q.conjugate());
    assert!(
        approx_eq(product.x, 0.0)
            && approx_eq(product.y, 0.0)
            && approx_eq(product.z, 0.0)
            && approx_eq(product.w, 1.0),
        "单位四元数 q·q* != I，得 {product:?}"
    );
}

#[test]
fn quat_conjugate_is_not_inverse_for_non_unit_quaternion() {
    // 文档契约："四元数共轭（**对单位四元数** = 逆）"。
    // 非单位四元数：q·q* = |q|² · I。
    let q = Quat::new(0.0, 0.0, 0.0, 2.0);
    let product = q.mul(q.conjugate());
    assert!(
        approx_eq(product.x, 0.0)
            && approx_eq(product.y, 0.0)
            && approx_eq(product.z, 0.0)
            && approx_eq(product.w, 4.0),
        "非单位四元数 q·q* 应为 |q|²·I = (0,0,0,4)，得 {product:?}"
    );
}

// ============================================================================
// 旋转矩阵正交性
// ============================================================================

#[test]
// 行列式按代数余子式展开书写（`a·(e·i − f·h) − b·(d·i − f·g) + c·(d·h − e·g)`），
// 保留可对照的展开式；容差 `EPS_MAT` 远大于融合乘加的末位差。
#[allow(clippy::suboptimal_flops)]
fn mat3_from_quat_is_orthogonal_with_unit_determinant() {
    for q in [
        Quat::from_axis_angle(Vec3::X, core::f32::consts::FRAC_PI_2),
        Quat::from_axis_angle(Vec3::new(1.0, 1.0, 1.0).normalize(), 2.0),
        Quat::from_euler_ypr(0.3, -0.2, 0.5),
    ] {
        let m = Mat3::from_quat(q);
        // M · Mᵀ == I（逐元素）。
        let mt = m.transpose();
        let product = m.mul_mat3(mt);
        for row in 0..3 {
            for col in 0..3 {
                let expected = if row == col { 1.0 } else { 0.0 };
                let actual = mat3_at(&product, row, col);
                assert!(
                    (actual - expected).abs() < EPS_MAT,
                    "M·Mᵀ[{row}][{col}] = {actual} != {expected}"
                );
            }
        }
        // 行列式 == +1（右手系旋转，不是镜像）。
        let det = m.m[0].x * (m.m[1].y * m.m[2].z - m.m[1].z * m.m[2].y)
            - m.m[0].y * (m.m[1].x * m.m[2].z - m.m[1].z * m.m[2].x)
            + m.m[0].z * (m.m[1].x * m.m[2].y - m.m[1].y * m.m[2].x);
        assert!((det - 1.0).abs() < EPS_MAT, "旋转矩阵行列式 {det} != +1");
    }
}

#[test]
fn mat3_from_quat_inverse_equals_transpose() {
    let q = Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), 0.42);
    let m = Mat3::from_quat(q);
    let inv = m.inverse().expect("旋转矩阵可逆");
    let mt = m.transpose();
    for row in 0..3 {
        for col in 0..3 {
            let inv_val = mat3_at(&inv, row, col);
            let mt_val = mat3_at(&mt, row, col);
            assert!(
                (inv_val - mt_val).abs() < EPS_MAT,
                "逆矩阵[{row}][{col}] {inv_val} != 转置 {mt_val}"
            );
        }
    }
}

#[test]
fn mat3_from_quat_matches_quat_rotate_vec3() {
    let q = Quat::from_euler_ypr(0.3, -0.2, 0.5);
    let m = Mat3::from_quat(q);
    let v = Vec3::new(1.5, -2.5, 3.5);
    assert!(
        vec3_approx_eq(m.mul_vec3(v), q.rotate_vec3(v)),
        "M·v {:?} != q·v {:?}",
        m.mul_vec3(v),
        q.rotate_vec3(v)
    );
    // `to_mat3` 是 `from_quat` 的镜像。
    assert_eq!(q.to_mat3(), m);
}

// ============================================================================
// Quat slerp
// ============================================================================

#[test]
fn quat_slerp_endpoints_are_exact() {
    let a = Quat::from_axis_angle(Vec3::X, 0.3);
    let b = Quat::from_axis_angle(Vec3::Y, 1.1);
    let at0 = Quat::slerp(a, b, 0.0);
    let at1 = Quat::slerp(a, b, 1.0);
    assert!(
        approx_eq(at0.x, a.x)
            && approx_eq(at0.y, a.y)
            && approx_eq(at0.z, a.z)
            && approx_eq(at0.w, a.w)
    );
    assert!(
        approx_eq(at1.x, b.x)
            && approx_eq(at1.y, b.y)
            && approx_eq(at1.z, b.z)
            && approx_eq(at1.w, b.w)
    );
}

#[test]
fn quat_slerp_takes_shorter_arc() {
    // `b` 与 `-b` 表示同一个旋转；slerp 必须走较短弧 ⇒ 两者产生**同一旋转**。
    // （比较旋转结果而非四元数逐位相等：`dot` 用 fma 计算，`a·(-b)` 与 `-(a·b)`
    //   可能相差 1 ULP，逐位相等不是契约保证。）
    let a = Quat::from_axis_angle(Vec3::X, 0.3);
    let b = Quat::from_axis_angle(Vec3::Y, 1.1);
    let neg_b = Quat::new(-b.x, -b.y, -b.z, -b.w);
    let v = Vec3::new(1.0, 2.0, 3.0);
    for t in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
        let r1 = Quat::slerp(a, b, t).rotate_vec3(v);
        let r2 = Quat::slerp(a, neg_b, t).rotate_vec3(v);
        assert!(
            vec3_approx_eq(r1, r2),
            "t={t}: slerp 未走较短弧，{r1:?} != {r2:?}"
        );
    }
}

#[test]
fn quat_from_euler_ypr_roundtrips() {
    let (yaw, pitch, roll) = (0.3_f32, -0.2_f32, 0.5_f32);
    let q = Quat::from_euler_ypr(yaw, pitch, roll);
    let back = q.to_euler_ypr();
    assert!(
        approx_eq(back[0], yaw) && approx_eq(back[1], pitch) && approx_eq(back[2], roll),
        "欧拉角往返得 {back:?} != [{yaw}, {pitch}, {roll}]"
    );
}

// ============================================================================
// Vec3 基础运算边界
// ============================================================================

#[test]
fn vec3_normalize_of_zero_is_zero() {
    assert_eq!(Vec3::ZERO.normalize(), Vec3::ZERO);
    assert_eq!(Vec3::ZERO.normalize_fast(), Vec3::ZERO);
}

#[test]
fn vec3_normalize_produces_unit_length_with_concrete_value() {
    let n = Vec3::new(3.0, 4.0, 0.0).normalize();
    assert!(approx_eq(n.x, 0.6) && approx_eq(n.y, 0.8));
    assert!(approx_eq(n.length(), 1.0));
}

#[test]
fn vec3_dot_and_cross_have_exact_values() {
    assert!((Vec3::new(1.0, 2.0, 3.0).dot(Vec3::new(4.0, 5.0, 6.0)) - 32.0).abs() < 1e-5);
    let c = Vec3::X.cross(Vec3::Y);
    assert_eq!(c, Vec3::Z);
    // 反对称。
    let a = Vec3::new(1.0, 2.0, 3.0);
    let b = Vec3::new(-4.0, 0.5, 6.0);
    assert_eq!(a.cross(b), -b.cross(a));
    // 叉积与两操作数正交。
    let c = a.cross(b);
    assert!(c.dot(a).abs() < 1e-5);
    assert!(c.dot(b).abs() < 1e-5);
}

#[test]
fn vec3_reflect_mirrors_about_unit_normal() {
    // 法线 (0,1,0)，入射 (1,-1,0)：反射后 y 分量变号。
    let v = Vec3::new(1.0, -1.0, 0.0);
    let n = Vec3::Y;
    let r = v.reflect(n);
    assert!(
        vec3_approx_eq(r, Vec3::new(1.0, 1.0, 0.0)),
        "反射得 {r:?} != (1, 1, 0)"
    );
    // 反射保长。
    assert!(approx_eq(r.length(), v.length()));
    // 切向分量不变。
    let tang_v = v - n * v.dot(n);
    let tang_r = r - n * r.dot(n);
    assert!(vec3_approx_eq(tang_v, tang_r));
}

#[test]
fn vec3_project_onto_zero_is_zero_and_onto_axis_is_exact() {
    assert_eq!(
        Vec3::new(1.0, 2.0, 3.0).project_onto(Vec3::ZERO),
        Vec3::ZERO
    );
    assert_eq!(
        Vec3::new(2.0, 3.0, 4.0).project_onto(Vec3::X),
        Vec3::new(2.0, 0.0, 0.0)
    );
}

#[test]
fn vec3_lerp_endpoints_are_exact() {
    let a = Vec3::ZERO;
    let b = Vec3::new(2.0, 4.0, 6.0);
    assert_eq!(Vec3::lerp(a, b, 0.0), a);
    assert_eq!(Vec3::lerp(a, b, 1.0), b);
    assert_eq!(Vec3::lerp(a, b, 0.5), Vec3::new(1.0, 2.0, 3.0));
}

#[test]
fn vec3_distance_matches_pythagoras() {
    let a = Vec3::ZERO;
    let b = Vec3::new(3.0, 4.0, 0.0);
    assert!((b.distance_squared(a) - 25.0).abs() < 1e-5);
    assert!((b.distance(a) - 5.0).abs() < 1e-5);
}

#[test]
fn vec3_division_equals_multiplication_by_reciprocal() {
    let v = Vec3::new(1.0, 2.0, 3.0);
    assert_eq!(v / 2.0, v * 0.5);
}

// ============================================================================
// Aabb 边界
// ============================================================================

#[test]
fn aabb_intersection_on_touching_boundary_is_some_not_none() {
    // 文档契约："边界相切（new_min == new_max）返回零体积 AABB（Some），而非 None"。
    // 情形 A：面接触 —— x 轴退化（厚度 0），y/z 仍有厚度。
    let a = Aabb::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0));
    let b = Aabb::new(Vec3::new(1.0, 0.0, 0.0), Vec3::new(2.0, 1.0, 1.0));
    assert!(a.overlaps(b), "面接触仍算重叠");
    let i = a.intersection(b).expect("面接触仍返回 Some");
    assert_eq!(
        i,
        Aabb::new(Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0))
    );
    let he = i.half_extents();
    assert!(approx_eq(he.x, 0.0), "x 轴退化，厚度应为 0，实为 {}", he.x);
    assert!(approx_eq(he.y, 0.5) && approx_eq(he.z, 0.5));

    // 情形 B：角接触 —— 三个轴全部退化，交集退化为单点，体积为 0。
    let c = Aabb::new(Vec3::new(1.0, 1.0, 1.0), Vec3::new(2.0, 2.0, 2.0));
    assert!(a.overlaps(c));
    let j = a.intersection(c).expect("角接触仍返回 Some");
    assert_eq!(
        j,
        Aabb::new(Vec3::new(1.0, 1.0, 1.0), Vec3::new(1.0, 1.0, 1.0))
    );
    assert_eq!(j.half_extents(), Vec3::ZERO);
}

#[test]
fn aabb_from_points_empty_is_none_and_single_is_zero_volume() {
    assert_eq!(Aabb::from_points(&[]), None);
    let single = Aabb::from_points(&[Vec3::new(1.0, 2.0, 3.0)]).expect("单点");
    assert_eq!(single.min, Vec3::new(1.0, 2.0, 3.0));
    assert_eq!(single.max, Vec3::new(1.0, 2.0, 3.0));
    assert_eq!(single.half_extents(), Vec3::ZERO);
}

#[test]
fn aabb_center_half_extents_roundtrip() {
    let center = Vec3::new(1.0, -2.0, 3.5);
    let he = Vec3::new(0.5, 2.0, 1.25);
    let a = Aabb::from_center_half_extents(center, he);
    assert!(vec3_approx_eq(a.center(), center));
    assert!(vec3_approx_eq(a.half_extents(), he));
}

#[test]
fn aabb_expand_to_include_inner_point_is_identity() {
    let a = Aabb::new(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(1.0, 1.0, 1.0));
    assert_eq!(a.expand_to_include(Vec3::new(0.5, 0.5, 0.5)), a);
    let grown = a.expand_to_include(Vec3::new(2.0, 0.0, 0.0));
    assert_eq!(grown.max.x, 2.0);
    assert_eq!(grown.min, a.min);
}

// ============================================================================
// Transform 逆变换
// ============================================================================

#[test]
fn transform_inverse_cancels_forward_transform() {
    let xf = Transform::new(
        Vec3::new(1.5, -2.0, 0.5),
        Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), 0.6),
    );
    let inv = xf.inverse();
    let v = Vec3::new(3.0, -1.0, 2.0);
    let round_trip = inv.transform_vec3(xf.transform_vec3(v));
    assert!(
        vec3_approx_eq(round_trip, v),
        "先正后逆得 {round_trip:?} != {v:?}"
    );
    let round_trip = xf.transform_vec3(inv.transform_vec3(v));
    assert!(
        vec3_approx_eq(round_trip, v),
        "先逆后正得 {round_trip:?} != {v:?}"
    );
}

#[test]
fn transform_translation_only_inverse_cancels_exactly() {
    let xf = Transform::from_translation(Vec3::new(10.0, -5.0, 2.5));
    let v = Vec3::new(1.0, 2.0, 3.0);
    assert_eq!(xf.inverse().transform_vec3(xf.transform_vec3(v)), v);
}
