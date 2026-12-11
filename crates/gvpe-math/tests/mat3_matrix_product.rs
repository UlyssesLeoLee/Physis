//! `Mat3::mul_mat3` 的矩阵乘积回归 —— **刻意用非对称算子**。
//!
//! # 为什么要有这个文件
//!
//! 仓库里原本已有两处 `mul_mat3` 的用例，但它们用的都是**结果对称**的算子：
//!
//! - `crates/gvpe-math/src/tests.rs::mat3_inverse_works`：`inv · m`，期望 `I`；
//! - `crates/gvpe-math/src/tests.rs::mat3_from_quat_is_orthogonal`：`R · Rᵀ`，期望 `I`。
//!
//! 而 `I` 与 `R · Rᵀ` 都是**对称矩阵**，转置一个对称矩阵还是它自己 —— 所以这两条
//! 用例**结构上无法区分**「标准乘积」与「乘积的转置」。
//!
//! # 这个文件钉住什么
//!
//! `Mat3::mul_mat3` 曾把 `rhs` 的**列**喂给 `mul_vec3`，于是每个分量算的是
//! `self · rhs` 的**列**，再按**行**摆回去 —— 结果等于把乘积**转置**了一次。
//!
//! 本文件用**非对称**算子补上这块盲区：转置后的矩阵与正确乘积逐元素不同，
//! 因此**修复前必失败**。
//!
//! 约定（与 `Mat3::mul_vec3` 一致）：`self · rhs` 的第 i 行 = `self` 的第 i 行
//! 与 `rhs` 的第 i 列的点积。
//!
//! 回归命令：
//!
//! ```text
//! cargo test -p gvpe-math --test mat3_matrix_product
//! ```

use gvpe_math::{Mat3, Vec3};

/// 非对称算子 A（行主序展开）。
const A: [f32; 9] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 10.0];
/// 非对称算子 B（行主序展开）。
const B: [f32; 9] = [2.0, 0.0, 1.0, 1.0, 3.0, 0.0, 0.0, 1.0, 4.0];

/// 数值容差（`f32` 有效位约 7 位；这里的期望值都是小整数，1e-5 足够）。
const EPS: f32 = 1e-5;

const fn mat(v: [f32; 9]) -> Mat3 {
    Mat3::new(v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7], v[8])
}

/// 断言两个矩阵逐元素相等（带容差），失败时打印逐元素差值。
fn assert_mat_eq(actual: Mat3, expected: [f32; 9], what: &str) {
    let e = mat(expected);
    for (i, (a, b)) in actual.m.iter().zip(e.m.iter()).enumerate() {
        assert!(
            (a.x - b.x).abs() < EPS && (a.y - b.y).abs() < EPS && (a.z - b.z).abs() < EPS,
            "{what} 的第 {i} 行不符：期望 ({}, {}, {})，实测 ({}, {}, {})",
            b.x,
            b.y,
            b.z,
            a.x,
            a.y,
            a.z
        );
    }
}

/// 手算的 `A · B`：
///
/// ```text
/// A = | 1  2  3 |      B = | 2  0  1 |
///     | 4  5  6 |          | 1  3  0 |
///     | 7  8 10 |          | 0  1  4 |
/// ```
///
/// ```text
/// A·B = |  4   9  13 |
///       | 13  21  28 |
///       | 22  34  47 |
/// ```
///
/// 其**转置**是 `| 4 13 22 | / | 9 21 34 | / | 13 28 47 |` —— 与上面逐元素不同，
/// 这正是本文件能抓住「返回转置」那个缺陷的原因。
const AB: [f32; 9] = [4.0, 9.0, 13.0, 13.0, 21.0, 28.0, 22.0, 34.0, 47.0];
/// `(A · B)ᵀ` —— 修复前的实现返回的就是它。
const AB_TRANSPOSED: [f32; 9] = [4.0, 13.0, 22.0, 9.0, 21.0, 34.0, 13.0, 28.0, 47.0];

#[test]
fn mul_mat3_is_the_standard_matrix_product() {
    assert_mat_eq(mat(A).mul_mat3(mat(B)), AB, "A·B");
}

#[test]
fn mul_mat3_is_not_the_transpose_of_the_product() {
    let prod = mat(A).mul_mat3(mat(B));
    // 修复前：prod == (A·B)ᵀ。这条断言在修复前**必然失败**。
    assert_mat_eq(prod, AB, "A·B（修复前返回的是它的转置）");
    // 并且明确排除「等于转置」这个可能。
    let transposed = mat(AB_TRANSPOSED);
    assert!(
        (prod.m[0].y - transposed.m[0].y).abs() > EPS
            || (prod.m[1].x - transposed.m[1].x).abs() > EPS,
        "乘积与转置重合，说明 mul_mat3 仍在返回转置"
    );
}

#[test]
fn mul_mat3_agrees_with_mul_vec3_column_by_column() {
    // 定义式检查：`self · rhs` 的第 j 列 = `self · (rhs 的第 j 列)`。
    let a = mat(A);
    let b = mat(B);
    let prod = a.mul_mat3(b);
    let cols = [
        Vec3::new(b.m[0].x, b.m[1].x, b.m[2].x),
        Vec3::new(b.m[0].y, b.m[1].y, b.m[2].y),
        Vec3::new(b.m[0].z, b.m[1].z, b.m[2].z),
    ];
    // `Vec3` 没有 `Index` impl，故按列显式取分量。
    let prod_col = |j: usize| -> Vec3 {
        match j {
            0 => Vec3::new(prod.m[0].x, prod.m[1].x, prod.m[2].x),
            1 => Vec3::new(prod.m[0].y, prod.m[1].y, prod.m[2].y),
            _ => Vec3::new(prod.m[0].z, prod.m[1].z, prod.m[2].z),
        }
    };
    for (j, c) in cols.iter().enumerate() {
        let expect = a.mul_vec3(*c);
        let actual = prod_col(j);
        assert!(
            (actual.x - expect.x).abs() < EPS
                && (actual.y - expect.y).abs() < EPS
                && (actual.z - expect.z).abs() < EPS,
            "第 {j} 列不符：期望 {expect:?}，实测 {actual:?}"
        );
    }
}

#[test]
fn mul_mat3_with_identity_is_the_identity_operand() {
    let a = mat(A);
    assert_mat_eq(a.mul_mat3(Mat3::IDENTITY), A, "A·I");
    assert_mat_eq(Mat3::IDENTITY.mul_mat3(a), A, "I·A");
}

#[test]
fn mul_mat3_is_not_commutative() {
    // 转置的实现同样会让 `A·B` 与 `B·A` 不相等，但数值不同 —— 这条钉住的是
    // 「乘积本身」，不是转置。
    let ab = mat(A).mul_mat3(mat(B));
    let ba = mat(B).mul_mat3(mat(A));
    assert!(
        (ab.m[0].y - ba.m[0].y).abs() > EPS,
        "A·B 与 B·A 不应相等（实测第 0 行 y 分量都是 {}）",
        ab.m[0].y
    );
    // 手算 B·A：
    // B = |2 0 1|  A = |1 2 3|
    //     |1 3 0|      |4 5 6|
    //     |0 1 4|      |7 8 10|
    // B·A = |  9  12  16 |
    //       | 13  17  21 |
    //       | 32  37  46 |
    assert_mat_eq(
        ba,
        [9.0, 12.0, 16.0, 13.0, 17.0, 21.0, 32.0, 37.0, 46.0],
        "B·A",
    );
}

#[test]
fn mul_mat3_composes_with_mul_vec3() {
    // 结合律：`(A·B)·v == A·(B·v)`。
    let a = mat(A);
    let b = mat(B);
    let v = Vec3::new(0.3, -1.7, 2.5);
    let lhs = a.mul_mat3(b).mul_vec3(v);
    let rhs = a.mul_vec3(b.mul_vec3(v));
    assert!(
        (lhs.x - rhs.x).abs() < EPS && (lhs.y - rhs.y).abs() < EPS && (lhs.z - rhs.z).abs() < EPS,
        "结合律被破坏：({lhs:?}) vs ({rhs:?})"
    );
}

#[test]
fn inverse_times_matrix_is_the_identity_for_asymmetric_matrices() {
    // 既有用例 `mat3_inverse_works` 用的是**对角**矩阵，其乘积是对称的 ⇒ 转置看不出来。
    // 这里用一个**非对角**的矩阵重做同一件事。
    let m = Mat3::new(2.0, 1.0, 0.0, 1.0, 3.0, 1.0, 0.0, 1.0, 4.0);
    let inv = m.inverse().expect("该矩阵非奇异");
    assert_mat_eq(
        inv.mul_mat3(m),
        [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        "inv·M",
    );
}
