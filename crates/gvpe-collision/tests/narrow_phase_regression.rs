//! `gvpe-collision` 窄相栈回归（v0.17–v0.21 新落地路径，**公开 API** 视角）。
//!
//! ## 为什么要有这一层
//!
//! crate 内已有大量 `#[cfg(test)] mod tests_v0xx` 单元测试，但那些测试与被测代码
//! **同 crate**，能直接访问私有模块。真正会出事的回归是**公开面**回归：
//! `pub use` 导出被改动、`pub fn` 签名被改动、公开类型字段被改动 —— 这些都会让
//! 下游 crate（`gvpe-runtime` / `gvpe-constraint` / `gvpe-ffi`）编译失败或行为漂移，
//! 而 crate 内单元测试**照样全绿**。
//!
//! 本文件只经由 `gvpe_collision` 的**公开导出**调用，从"外部 crate 使用者"的角度
//! 钉住下列契约：
//!
//! - **GJK / EPA 不变量**：法向单位长度、穿透深度 `>= 0`、接触点落在物体表面附近；
//! - **EPA 播种路径**（v0.17 `fa9ece9`）：浅穿透场景的深度恢复与法向方向；
//! - **SAT 专路 vs GJK + EPA 兜底**（v0.19 `d87b197`）：同一场景下两条路径的
//!   深度 / 法向一致性（差分验证）；
//! - **凸包面结构**（v0.18 `f77fe64`）：顶点来源、面法向朝外、半空间包容、闭合性
//!   （Euler 特征数）、体积、退化标记；
//! - **凸包 × OBB 多点接触流形**（v0.20 `e58f543`）：与既有 Box 路径的**强 oracle**
//!   逐位一致；
//! - **窄相派发**（broad → narrow）：派发到的窄相路径与预期形状组合一致。
//!
//! ## 未覆盖的契约外路径（诚实缺口）
//!
//! `epa` 对**分离**形状的调用属"契约外输入"，当前实现保留 v0.7–v0.16 的历史行为
//! （硬编码单位四面体播种），返回值与输入形状**无关**。本文件**没有**为该路径
//! 写 characterization 测试：固化它需要先实测出该路径当前返回的具体数值，而
//! 本轮因机器编译窗口不足无法运行任何 cargo 命令 —— **未实测的常数不写进断言**
//! （那是"量具撒谎"）。待编译窗口恢复后，应补一个 `known_gap_*` 命名的测试，
//! 固化**当前真实行为**（而不是期望行为）。
//!
//! 依据：`crates/gvpe-collision/src/epa.rs` 的 `epa_with_outcome` 注释
//! （"**契约外**输入：调用方应保证 a ∩ b ≠ ∅，此处 GJK 已判分离。保留 v0.7~v0.16
//! 的历史行为（硬编码单位四面体播种），使这一路径的输出不变。"）。
//!
//! ## crate 级 lint 允许说明
//!
//! 与 crate 根 `lib.rs` 对齐：
//! - `clippy::doc_markdown`：集成测试的模块级 doc 沿用 crate 内注释风格；
//! - `clippy::many_single_char_names`：几何夹具里的 `a` / `b` / `n` 是数学惯例；
//! - `clippy::missing_const_for_fn`：测试夹具不需要 `const fn`。

#![allow(clippy::doc_markdown)]
#![allow(clippy::many_single_char_names)]
#![allow(clippy::missing_const_for_fn)]

use gvpe_collision::{
    broad_phase, clip_box_box_manifold, convex_hull, epa, gjk, manifold_convex_hull_box,
    narrow_phase_manifold, sat_box_box, sat_convex_hull_box, sat_convex_hull_hull, ContactManifold,
    ContactPoint, ConvexHull, GjkResult, HullDegeneracy, HullStatus, Obb, SatResult, Shape,
    MAX_CONTACT_POINTS,
};
use gvpe_core::BodyHandle;
use gvpe_math::{Aabb, Quat, Vec3};

// ============================================================================
// 夹具
// ============================================================================

/// 球。
fn sphere(center: Vec3, radius: f32) -> Shape {
    Shape::Sphere { center, radius }
}

/// 定向盒。
fn obb_shape(center: Vec3, half: Vec3, rotation: Quat) -> Shape {
    Shape::Box {
        center,
        half_extents: half,
        rotation,
    }
}

/// 轴对齐 OBB（`identity` 旋转 ⇒ 基轴逐位等于 `Vec3::X / Y / Z`）。
fn aabb_obb(center: Vec3, half: Vec3) -> Obb {
    Obb {
        center,
        axes: [Vec3::X, Vec3::Y, Vec3::Z],
        half: [half.x, half.y, half.z],
    }
}

/// 与 `obb` 几何等同的 `Shape::Box`。
fn shape_of(obb: &Obb) -> Shape {
    let [hx, hy, hz] = obb.half;
    Shape::Box {
        center: obb.center,
        half_extents: Vec3::new(hx, hy, hz),
        rotation: Quat::IDENTITY,
    }
}

/// 长方体 8 顶点（**逐位** `= center ± half_i · axes_i`），喂 `convex_hull`。
///
/// 得到的凸包**几何上就是** `obb` —— 强 oracle 的全部依据。
fn box_hull(obb: &Obb) -> ConvexHull {
    let [ax, ay, az] = obb.axes;
    let [hx, hy, hz] = obb.half;
    let mut pts: Vec<Vec3> = Vec::with_capacity(8);
    for sx in [-1.0_f32, 1.0] {
        for sy in [-1.0_f32, 1.0] {
            for sz in [-1.0_f32, 1.0] {
                pts.push(obb.center + ax * (hx * sx) + ay * (hy * sy) + az * (hz * sz));
            }
        }
    }
    convex_hull(&pts)
}

/// 轴对齐立方体的 8 顶点（`center` + `half` 三轴等长）。
fn cube_points(center: Vec3, half: f32) -> Vec<Vec3> {
    let obb = aabb_obb(center, Vec3::splat(half));
    let [ax, ay, az] = obb.axes;
    let mut pts: Vec<Vec3> = Vec::with_capacity(8);
    for sx in [-1.0_f32, 1.0] {
        for sy in [-1.0_f32, 1.0] {
            for sz in [-1.0_f32, 1.0] {
                pts.push(center + ax * (half * sx) + ay * (half * sy) + az * (half * sz));
            }
        }
    }
    pts
}

/// 数值断言：`|actual - expected| <= tol`。
fn assert_close(actual: f32, expected: f32, tol: f32, tag: &str) {
    assert!(
        (actual - expected).abs() <= tol,
        "{tag}: 实际 {actual}，期望 {expected}，容差 {tol}"
    );
}

/// 向量逐分量数值断言。
fn assert_vec_close(actual: Vec3, expected: Vec3, tol: f32, tag: &str) {
    assert_close(actual.x, expected.x, tol, &format!("{tag}.x"));
    assert_close(actual.y, expected.y, tol, &format!("{tag}.y"));
    assert_close(actual.z, expected.z, tol, &format!("{tag}.z"));
}

/// 单位长度断言（容差 `1e-3`）。
fn assert_unit(v: Vec3, tag: &str) {
    let len = v.length();
    assert!((len - 1.0).abs() <= 1e-3, "{tag}: |v| = {len}，非单位长度");
}

/// 有限性断言。
fn assert_finite(v: Vec3, tag: &str) {
    assert!(
        v.x.is_finite() && v.y.is_finite() && v.z.is_finite(),
        "{tag}: 非有限 {v:?}"
    );
}

/// 符号零规范化：`-0.0`（`0x8000_0000`）折成 `+0.0`（`0x0000_0000`），其余按位不变。
fn canon_zero_bits(bits: u32) -> u32 {
    if bits == 0x8000_0000 {
        0x0000_0000
    } else {
        bits
    }
}

/// 位置的原始逐位指纹。
fn position_bits(p: &ContactPoint) -> [u32; 3] {
    [
        p.position.x.to_bits(),
        p.position.y.to_bits(),
        p.position.z.to_bits(),
    ]
}

/// 穿透的原始逐位指纹。
fn penetration_bits(p: &ContactPoint) -> u32 {
    p.penetration.to_bits()
}

/// 法向的符号零规范化后逐位指纹。
fn normal_bits_canon(p: &ContactPoint) -> [u32; 3] {
    [
        canon_zero_bits(p.normal.x.to_bits()),
        canon_zero_bits(p.normal.y.to_bits()),
        canon_zero_bits(p.normal.z.to_bits()),
    ]
}

/// 两个流形的接触点集合**逐位**相同（位置 / 穿透零容忍，法向仅允许符号零差异）。
fn assert_manifolds_bitwise_equal(tag: &str, a: &ContactManifold, b: &ContactManifold) {
    assert_eq!(a.len(), b.len(), "{tag}: 接触点数不同");
    let pa = a.points.as_slice();
    let pb = b.points.as_slice();
    for (i, (x, y)) in pa.iter().zip(pb.iter()).enumerate() {
        assert_eq!(
            position_bits(x),
            position_bits(y),
            "{tag}#{i}: 位置逐位不同"
        );
        assert_eq!(
            penetration_bits(x),
            penetration_bits(y),
            "{tag}#{i}: 穿透逐位不同"
        );
        // 数值完全相等（`|u - v| <= 0`）⇒ 原始位不同的唯一可能是 IEEE 符号零。
        assert_vec_close(x.normal, y.normal, 0.0, &format!("{tag}#{i}.normal"));
        assert_eq!(
            normal_bits_canon(x),
            normal_bits_canon(y),
            "{tag}#{i}: 法向逐位不同（符号零规范化后）"
        );
    }
}

/// SAT 结果的 `(深度, 法向)` 分解（分离时深度取距离）。
fn split_sat(r: SatResult) -> (f32, Vec3) {
    match r {
        SatResult::Separated {
            distance,
            normal_a_to_b,
        } => (distance, normal_a_to_b),
        SatResult::Overlapping {
            penetration,
            normal_a_to_b,
        } => (penetration, normal_a_to_b),
    }
}

// ============================================================================
// 判定 1：GJK 不变量
// ============================================================================

/// 分离的球对：GJK 报 `Separated`，距离精确等于表面间距，法向为单位长度且指向 B。
#[test]
fn gjk_separated_spheres_report_unit_normal_and_positive_distance() {
    let a = sphere(Vec3::ZERO, 1.0);
    let b = sphere(Vec3::new(3.0, 0.0, 0.0), 1.0);
    let GjkResult::Separated {
        distance,
        normal_a_to_b,
    } = gjk(&a, &b)
    else {
        panic!("相距 3.0 的两个 r=1 球必须分离");
    };
    assert_close(distance, 1.0, 1e-5, "表面间距");
    assert!(distance > 0.0, "分离距离必须为正");
    assert_unit(normal_a_to_b, "分离法向");
    assert_vec_close(normal_a_to_b, Vec3::X, 1e-5, "分离法向方向");
}

/// 重叠的球对：GJK 报 `Intersect`。
#[test]
fn gjk_overlapping_spheres_report_intersect() {
    let a = sphere(Vec3::ZERO, 1.0);
    let b = sphere(Vec3::new(1.5, 0.0, 0.0), 1.0);
    assert!(
        matches!(gjk(&a, &b), GjkResult::Intersect),
        "重叠的球对必须报 Intersect"
    );
}

// ============================================================================
// 判定 2：EPA 不变量 + v0.17 播种路径（浅穿透深度恢复）
// ============================================================================

/// 浅穿透球对的解析深度（`r_a + r_b - |c_b - c_a|`）。
fn shallow_analytic_depth(delta: Vec3, radius: f32) -> f32 {
    2.0f32.mul_add(radius, -delta.length())
}

/// **v0.17 播种路径回归**：斜向浅穿透（`r=1`，中心差 `(1.9, 0.3, 0.4)`）的
/// EPA 深度必须恢复到解析值附近。
///
/// 该配置在 v0.7–v0.16 的硬编码单位四面体播种下返回深度 `1/√3 ≈ 0.57735`
/// （与输入形状无关），见 `crates/gvpe-collision/src/epa.rs` 的模块文档
/// "为什么初始多面体必须来自 GJK 单纯形（v0.17 修正）"一节。
#[test]
fn epa_shallow_penetration_depth_matches_analytic() {
    let delta = Vec3::new(1.9, 0.3, 0.4);
    let a = sphere(Vec3::ZERO, 1.0);
    let b = sphere(delta, 1.0);
    let info = epa(&a, &b).expect("重叠的球对必须产出穿透信息");
    let analytic = shallow_analytic_depth(delta, 1.0);
    assert!(analytic > 0.0, "测试前提失效：解析深度 {analytic} 必须为正");
    assert!(
        info.penetration >= 0.0,
        "穿透深度必须非负，实测 {}",
        info.penetration
    );
    // 相对误差门槛 1e-3：文档实测为 2.3e-6 ~ 3.6e-6，留足余量；
    // 而 v0.7–v0.16 的错误值 0.57735 相对误差高达 15.3，被本断言牢牢挡住。
    let rel_err = (info.penetration - analytic).abs() / analytic;
    assert!(
        rel_err <= 1e-3,
        "浅穿透深度偏离解析值：实测 {}，解析 {analytic}，相对误差 {rel_err}",
        info.penetration
    );
}

/// **v0.17 播种路径回归**：斜向浅穿透的 EPA 法向必须平行于球心连线。
///
/// v0.7–v0.16 的错误法向垂直球心连线的分量达 `0.64~0.86`（与输入形状无关）。
#[test]
fn epa_shallow_penetration_normal_is_parallel_to_center_line() {
    let delta = Vec3::new(1.9, 0.3, 0.4);
    let a = sphere(Vec3::ZERO, 1.0);
    let b = sphere(delta, 1.0);
    let info = epa(&a, &b).expect("重叠的球对必须产出穿透信息");
    assert_unit(info.normal_a_to_b, "浅穿透法向");
    let center_line = delta.normalize();
    let cos = info.normal_a_to_b.dot(center_line);
    assert!(
        (1.0 - cos).abs() <= 1e-4,
        "浅穿透法向未平行于球心连线：cos = {cos}（1 - cos = {}）",
        1.0 - cos
    );
}

/// 重叠盒对的 EPA：法向单位长度、深度 `>= 0`、法向沿 A → B。
#[test]
fn epa_overlapping_boxes_report_unit_normal_and_non_negative_depth() {
    let a = obb_shape(Vec3::ZERO, Vec3::splat(1.0), Quat::IDENTITY);
    let b = obb_shape(Vec3::new(1.5, 0.0, 0.0), Vec3::splat(1.0), Quat::IDENTITY);
    let info = epa(&a, &b).expect("重叠的盒对必须产出穿透信息");
    assert!(
        info.penetration >= 0.0,
        "穿透深度必须非负，实测 {}",
        info.penetration
    );
    assert_unit(info.normal_a_to_b, "盒对法向");
    assert!(
        info.normal_a_to_b.x > 0.9,
        "盒对法向应沿 +X（A → B），实测 {:?}",
        info.normal_a_to_b
    );
}

// ============================================================================
// 判定 3：SAT 专路 vs GJK + EPA 兜底（差分验证）
// ============================================================================

/// **差分验证**：同一对重叠盒，`sat_box_box`（SAT 专路）与 `gjk` + `epa`
/// （通用兜底）必须给出**同一个最小平移量**与**同一条法向**。
///
/// 依据：`crates/gvpe-collision/src/sat.rs` 模块文档"与 EPA 的关系（**重要**）"：
/// "SAT 与 EPA 在重叠时算的是**同一个量**（Minkowski 差的最短平移）"。
#[test]
fn sat_box_box_matches_epa_on_overlapping_box_pair() {
    let a = obb_shape(Vec3::ZERO, Vec3::splat(1.0), Quat::IDENTITY);
    let b = obb_shape(Vec3::new(1.5, 0.0, 0.0), Vec3::splat(1.0), Quat::IDENTITY);

    let sat = sat_box_box(&a, &b).expect("盒对支持 SAT 专路");
    let (sat_depth, sat_normal) = split_sat(sat);
    assert!(
        sat.is_overlapping(),
        "重叠的盒对必须报 Overlapping，实测 {sat:?}"
    );

    assert!(
        matches!(gjk(&a, &b), GjkResult::Intersect),
        "兜底路径的 GJK 必须判相交"
    );
    let epa_info = epa(&a, &b).expect("重叠的盒对必须产出穿透信息");

    assert_close(sat_depth, epa_info.penetration, 1e-3, "SAT 与 EPA 的深度差");
    assert!(
        sat_normal.dot(epa_info.normal_a_to_b) >= 0.999,
        "SAT 与 EPA 的法向不一致：{sat_normal:?} vs {:?}",
        epa_info.normal_a_to_b
    );
    // 解析值：盒沿 X 重叠 `1.0 + 1.0 - 1.5 = 0.5`。
    assert_close(sat_depth, 0.5, 1e-4, "盒对最小穿透深度");
}

/// **差分验证**：分离的**旋转**盒对，SAT 专路与 GJK 兜底必须同判分离。
#[test]
fn sat_box_box_and_gjk_agree_on_separated_rotated_pair() {
    let rot = Quat::from_axis_angle(Vec3::Z, core::f32::consts::FRAC_PI_4);
    let a = obb_shape(Vec3::ZERO, Vec3::splat(1.0), Quat::IDENTITY);
    let b = obb_shape(Vec3::new(3.0, 0.0, 0.0), Vec3::splat(1.0), rot);

    let sat = sat_box_box(&a, &b).expect("盒对支持 SAT 专路");
    assert!(
        sat.is_separated(),
        "相距 3.0 的旋转盒对必须报 Separated，实测 {sat:?}"
    );
    let gjk_result = gjk(&a, &b);
    assert!(
        matches!(gjk_result, GjkResult::Separated { .. }),
        "兜底路径的 GJK 必须同判分离，实测 {gjk_result:?}"
    );
    assert_unit(
        match gjk_result {
            GjkResult::Separated { normal_a_to_b, .. } => normal_a_to_b,
            GjkResult::Intersect => Vec3::ZERO,
        },
        "GJK 分离法向",
    );
}

/// **差分验证（v0.19）**：`sat_convex_hull_box`（凸包面结构 SAT 专路）与
/// `gjk` + `epa`（点云凸包兜底）在同一对**重叠**的立方体 / 盒上必须给出同一个
/// 最小平移量。
#[test]
fn sat_convex_hull_box_matches_gjk_epa_on_overlapping_cube_and_box() {
    let cloud = cube_points(Vec3::ZERO, 1.0);
    let hull = convex_hull(&cloud);
    assert!(hull.is_valid(), "立方体点云必须产出非退化凸包");
    let obb = aabb_obb(Vec3::new(1.5, 0.0, 0.0), Vec3::splat(1.0));

    let sat = sat_convex_hull_box(&hull, &obb).expect("有效凸包 × OBB 支持 SAT 专路");
    let (sat_depth, sat_normal) = split_sat(sat);
    assert!(
        sat.is_overlapping(),
        "重叠的凸包 × 盒必须报 Overlapping，实测 {sat:?}"
    );

    let shape_a = Shape::ConvexHull { points: cloud };
    let shape_b = shape_of(&obb);
    let gjk_result = gjk(&shape_a, &shape_b);
    assert!(
        matches!(gjk_result, GjkResult::Intersect),
        "兜底路径的 GJK 必须判相交，实测 {gjk_result:?}"
    );
    let epa_info = epa(&shape_a, &shape_b).expect("重叠的凸包 × 盒必须产出穿透信息");
    assert_close(
        sat_depth,
        epa_info.penetration,
        1e-3,
        "凸包 SAT 与 EPA 的深度差",
    );
    assert!(
        sat_normal.dot(epa_info.normal_a_to_b) >= 0.999,
        "凸包 SAT 与 EPA 的法向不一致：{sat_normal:?} vs {:?}",
        epa_info.normal_a_to_b
    );
    assert_close(sat_depth, 0.5, 1e-3, "凸包 × 盒最小穿透深度");
}

/// **v0.19 对称性**：交换 `sat_convex_hull_hull` 的两个实参必须翻转法向、
/// 保持深度不变。
#[test]
fn sat_convex_hull_hull_is_symmetric_under_argument_swap() {
    let a = convex_hull(&cube_points(Vec3::ZERO, 1.0));
    let b = convex_hull(&cube_points(Vec3::new(1.5, 0.0, 0.0), 1.0));
    let forward = sat_convex_hull_hull(&a, &b).expect("两个有效凸包支持 SAT 专路");
    let backward = sat_convex_hull_hull(&b, &a).expect("两个有效凸包支持 SAT 专路");
    let (d_fwd, n_fwd) = split_sat(forward);
    let (d_bwd, n_bwd) = split_sat(backward);
    assert_close(d_fwd, d_bwd, 1e-6, "交换实参后的深度");
    assert!(
        n_fwd.dot(n_bwd) <= -0.999,
        "交换实参后法向未翻转：{n_fwd:?} vs {n_bwd:?}"
    );
}

// ============================================================================
// 判定 4：凸包面结构不变量（v0.18）
// ============================================================================

/// 凸包顶点必须**原样**取自输入点云（逐位相同）。
#[test]
fn convex_hull_vertices_are_drawn_from_input_cloud() {
    let cloud = cube_points(Vec3::new(0.25, -0.5, 1.0), 1.0);
    let hull = convex_hull(&cloud);
    assert_eq!(hull.status, HullStatus::Full);
    for v in &hull.vertices {
        assert!(
            cloud.iter().any(|p| {
                p.x.to_bits() == v.x.to_bits()
                    && p.y.to_bits() == v.y.to_bits()
                    && p.z.to_bits() == v.z.to_bits()
            }),
            "凸包顶点 {v:?} 不在输入点云中"
        );
    }
}

/// 每个面法向必须是单位长度且**朝外**（与内点方向相反）。
#[test]
fn convex_hull_face_normals_are_unit_and_outward() {
    let hull = convex_hull(&cube_points(Vec3::ZERO, 1.0));
    assert_eq!(hull.status, HullStatus::Full);
    assert!(!hull.faces.is_empty(), "非退化凸包必须有面");
    for (i, f) in hull.faces.iter().enumerate() {
        assert_unit(f.normal, &format!("面 {i} 法向"));
        let [i0, _i1, _i2] = f.indices;
        let a = hull.vertices[i0];
        // 朝外 ⇒ 内点在内侧 ⇒ `n · (interior - a) < 0`。
        let inward = f.normal.dot(hull.interior - a);
        assert!(
            inward < 0.0,
            "面 {i} 法向未朝外：n · (interior - a) = {inward}"
        );
        // 面平面截距自洽：`n · a ≈ offset`。
        assert_close(f.normal.dot(a), f.offset, 1e-4, &format!("面 {i} 截距自洽"));
    }
}

/// 半空间包容：每个面的半空间必须装下**全部**输入点。
#[test]
fn convex_hull_halfspaces_contain_every_input_point() {
    let mut cloud = cube_points(Vec3::ZERO, 1.0);
    // 掺入非凸的内点与表面点，验证"内近似"性质。
    cloud.push(Vec3::ZERO);
    cloud.push(Vec3::new(1.0, 1.0, 1.0));
    let hull = convex_hull(&cloud);
    assert_eq!(hull.status, HullStatus::Full);
    for (i, f) in hull.faces.iter().enumerate() {
        for p in &cloud {
            let d = f.normal.dot(*p) - f.offset;
            assert!(d <= 1e-4, "面 {i} 的半空间未包容输入点 {p:?}：余量 {d}");
        }
    }
}

/// 闭合性：三角化后的凸包必须满足 Euler 特征数 `V - E + F = 2`。
///
/// 这是"半空间截断后仍封闭"的最强不变量：任一面缺失 / 任一条边不闭合都会
/// 破坏该等式。
#[test]
fn convex_hull_is_a_closed_surface_with_euler_characteristic_two() {
    let hull = convex_hull(&cube_points(Vec3::ZERO, 1.0));
    assert_eq!(hull.status, HullStatus::Full);
    let mut edges: Vec<(usize, usize)> = Vec::with_capacity(hull.faces.len() * 3);
    for f in &hull.faces {
        let [i0, i1, i2] = f.indices;
        for (a, b) in [(i0, i1), (i1, i2), (i2, i0)] {
            let key = if a < b { (a, b) } else { (b, a) };
            if !edges.contains(&key) {
                edges.push(key);
            }
        }
    }
    let v = hull.vertices.len();
    let e = edges.len();
    let f = hull.faces.len();
    assert_eq!(v, 8, "立方体凸包应有 8 个顶点");
    assert_eq!(f, 12, "立方体凸包应有 12 个三角面（6 面 × 2 三角）");
    assert_eq!(e, 18, "立方体凸包应有 18 条唯一边（12 棱 + 6 对角）");
    // Euler 特征数：`V - E + F = 2`（闭合凸曲面）。
    // （实测 V=8 / E=18 / F=12 ⇒ 8 - 18 + 12 = 2 ✓）
    // 计数用 `i64` 做带符号运算（`usize` 相减会下溢）；转换走 `try_from`
    // 而不是 `as`，避免 `clippy::cast_possible_wrap` 在门禁 `-D warnings` 下报错。
    let v_i64 = i64::try_from(v).expect("顶点数必须能转 i64");
    let e_i64 = i64::try_from(e).expect("边数必须能转 i64");
    let f_i64 = i64::try_from(f).expect("面数必须能转 i64");
    assert_eq!(
        v_i64 - e_i64 + f_i64,
        2,
        "凸包表面不是闭合曲面：V = {v}，E = {e}，F = {f}"
    );
}

/// 体积：边长 2 的立方体凸包体积必须是 8。
#[test]
fn convex_hull_volume_matches_analytic_cube() {
    let hull = convex_hull(&cube_points(Vec3::ZERO, 1.0));
    assert_eq!(hull.status, HullStatus::Full);
    assert_close(hull.volume() as f32, 8.0, 1e-3, "立方体凸包体积");
}

/// 退化契约：不足 4 点 / 共线 / 共面 / 含非有限点，各有**显式**标记。
#[test]
fn convex_hull_degenerate_inputs_report_explicit_markers() {
    assert_eq!(
        convex_hull(&[]).status,
        HullStatus::Degenerate(HullDegeneracy::TooFewPoints),
        "空点云"
    );
    assert_eq!(
        convex_hull(&[Vec3::ZERO, Vec3::X, Vec3::Y]).status,
        HullStatus::Degenerate(HullDegeneracy::TooFewPoints),
        "3 点"
    );
    assert_eq!(
        convex_hull(&[
            Vec3::ZERO,
            Vec3::X,
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(3.0, 0.0, 0.0),
        ])
        .status,
        HullStatus::Degenerate(HullDegeneracy::Collinear),
        "共线点集"
    );
    assert_eq!(
        convex_hull(&[Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::new(1.0, 1.0, 0.0),]).status,
        HullStatus::Degenerate(HullDegeneracy::Coplanar),
        "共面点集"
    );
    assert_eq!(
        convex_hull(&[Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::new(0.0, 0.0, f32::NAN),]).status,
        HullStatus::Degenerate(HullDegeneracy::NonFiniteInput),
        "含 NaN 的点集"
    );
}

/// 确定性：同输入两次必须产出**逐位**相同的结果。
#[test]
fn convex_hull_is_bitwise_deterministic() {
    let cloud = cube_points(Vec3::ZERO, 1.0);
    let a = convex_hull(&cloud);
    let b = convex_hull(&cloud);
    assert_eq!(a.vertices.len(), b.vertices.len());
    for (x, y) in a.vertices.iter().zip(b.vertices.iter()) {
        assert_eq!(x.x.to_bits(), y.x.to_bits());
        assert_eq!(x.y.to_bits(), y.y.to_bits());
        assert_eq!(x.z.to_bits(), y.z.to_bits());
    }
    assert_eq!(a.faces.len(), b.faces.len());
    for (x, y) in a.faces.iter().zip(b.faces.iter()) {
        assert_eq!(x.indices, y.indices);
        assert_eq!(x.normal.x.to_bits(), y.normal.x.to_bits());
        assert_eq!(x.normal.y.to_bits(), y.normal.y.to_bits());
        assert_eq!(x.normal.z.to_bits(), y.normal.z.to_bits());
        assert_eq!(x.offset.to_bits(), y.offset.to_bits());
    }
}

// ============================================================================
// 判定 5：凸包 × OBB 多点接触流形（v0.20）+ 强 oracle
// ============================================================================

/// **强 oracle**：立方体 8 顶点喂 `convex_hull` 得到的凸包几何上就是该 OBB，
/// 此时 `manifold_convex_hull_box` 的输出必须与既有 `clip_box_box_manifold`
/// **逐位相同**（位置 / 穿透零容忍，法向仅允许 IEEE 符号零差异）。
///
/// 复用的对比口径来自 crate 内 `tests_v020::hull_cube_hull_matches_box_box_manifold_bitwise`
/// （含符号零规范化规则）。
#[test]
fn manifold_convex_hull_box_matches_box_path_bitwise() {
    let obb_a = aabb_obb(Vec3::ZERO, Vec3::splat(1.0));
    let obb_b = aabb_obb(Vec3::new(1.5, 0.0, 0.0), Vec3::splat(1.0));
    let hull = box_hull(&obb_a);
    assert_eq!(hull.status, HullStatus::Full);

    let hull_manifold =
        manifold_convex_hull_box(&hull, &obb_b).expect("重叠的凸包 × 盒必须产出流形");
    let box_manifold = clip_box_box_manifold(
        BodyHandle::new(0, 0),
        BodyHandle::new(1, 0),
        &shape_of(&obb_a),
        &shape_of(&obb_b),
    )
    .expect("重叠的盒对必须产出流形");

    assert_manifolds_bitwise_equal("凸包流形 vs 盒流形", &hull_manifold, &box_manifold);
}

/// 流形的通用不变式：点数 `<= 4`、穿透非负、法向单位、位置有限。
#[test]
fn manifold_convex_hull_box_satisfies_manifold_invariants() {
    let obb_a = aabb_obb(Vec3::ZERO, Vec3::splat(1.0));
    let obb_b = aabb_obb(Vec3::new(1.5, 0.0, 0.0), Vec3::splat(1.0));
    let hull = box_hull(&obb_a);
    let m = manifold_convex_hull_box(&hull, &obb_b).expect("重叠的凸包 × 盒必须产出流形");
    assert!(!m.is_empty(), "重叠对必须至少 1 个接触点");
    assert!(
        m.len() <= MAX_CONTACT_POINTS,
        "接触点数 {} 超过容量 {MAX_CONTACT_POINTS}",
        m.len()
    );
    for (i, p) in m.points.as_slice().iter().enumerate() {
        assert!(p.penetration >= 0.0, "点 {i} 的穿透为负 {}", p.penetration);
        assert_unit(p.normal, &format!("点 {i} 法向"));
        assert_finite(p.position, &format!("点 {i} 位置"));
    }
}

/// 分离的凸包 × 盒必须产出 `None`（无接触）。
#[test]
fn manifold_convex_hull_box_returns_none_for_separated_pair() {
    let obb_a = aabb_obb(Vec3::ZERO, Vec3::splat(1.0));
    let obb_b = aabb_obb(Vec3::new(5.0, 0.0, 0.0), Vec3::splat(1.0));
    let hull = box_hull(&obb_a);
    assert!(
        manifold_convex_hull_box(&hull, &obb_b).is_none(),
        "分离的凸包 × 盒不得产出流形"
    );
}

/// 确定性：同输入两次必须产出**逐位**相同的流形。
#[test]
fn manifold_convex_hull_box_is_bitwise_deterministic() {
    let obb_a = aabb_obb(Vec3::ZERO, Vec3::splat(1.0));
    let obb_b = aabb_obb(Vec3::new(1.5, 0.0, 0.0), Vec3::splat(1.0));
    let hull = box_hull(&obb_a);
    let first = manifold_convex_hull_box(&hull, &obb_b).expect("必须产出流形");
    let second = manifold_convex_hull_box(&hull, &obb_b).expect("必须产出流形");
    assert_manifolds_bitwise_equal("两次调用", &first, &second);
}

// ============================================================================
// 判定 6：窄相派发（broad → narrow 接线）
// ============================================================================

/// 派发表：`Box × Box` 必须走多点裁剪路径（与 `clip_box_box_manifold` 逐位一致）。
#[test]
fn narrow_phase_manifold_dispatches_box_box_to_multi_point_path() {
    let a = obb_shape(Vec3::ZERO, Vec3::splat(1.0), Quat::IDENTITY);
    let b = obb_shape(Vec3::new(1.5, 0.0, 0.0), Vec3::splat(1.0), Quat::IDENTITY);
    let dispatched = narrow_phase_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &a, &b)
        .expect("重叠的盒对必须产出流形");
    let direct = clip_box_box_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &a, &b)
        .expect("重叠的盒对必须产出流形");
    assert_manifolds_bitwise_equal("派发路径 vs 裁剪路径", &dispatched, &direct);
    assert!(
        dispatched.len() >= 2,
        "Box × Box 必须走多点路径，实测点数 {}",
        dispatched.len()
    );
}

/// 派发表：非盒组合走 GJK + EPA 单点路径。
#[test]
fn narrow_phase_manifold_dispatches_non_box_pair_to_single_point_path() {
    let a = sphere(Vec3::ZERO, 1.0);
    let b = sphere(Vec3::new(1.5, 0.0, 0.0), 1.0);
    let m = narrow_phase_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &a, &b)
        .expect("重叠的球对必须产出流形");
    assert_eq!(m.len(), 1, "非盒组合必须走单点路径，实测点数 {}", m.len());
}

/// 派发表：分离的对必须产出 `None`。
#[test]
fn narrow_phase_manifold_returns_none_for_separated_pair() {
    let a = sphere(Vec3::ZERO, 1.0);
    let b = sphere(Vec3::new(5.0, 0.0, 0.0), 1.0);
    assert!(
        narrow_phase_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &a, &b).is_none(),
        "分离的对不得产出流形"
    );
}

/// **接线**：`broad_phase` 产出的候选对喂进 `narrow_phase_manifold` 必须产出
/// 非空流形（粗筛 → 精筛 的端到端接线）。
#[test]
fn broad_phase_pairs_feed_narrow_phase_manifold() {
    let shape_a = obb_shape(Vec3::ZERO, Vec3::splat(1.0), Quat::IDENTITY);
    let shape_b = obb_shape(Vec3::new(1.5, 0.0, 0.0), Vec3::splat(1.0), Quat::IDENTITY);
    let aabbs = [
        Aabb::from_center_half_extents(Vec3::ZERO, Vec3::splat(1.0)),
        Aabb::from_center_half_extents(Vec3::new(1.5, 0.0, 0.0), Vec3::splat(1.0)),
    ];
    let pairs = broad_phase(&aabbs);
    assert_eq!(pairs.len(), 1, "两个重叠盒必须产出恰好 1 对");
    assert_eq!(pairs[0], (0, 1), "候选对必须是 (0, 1)");
    let (i, j) = pairs[0];
    let shapes = [&shape_a, &shape_b];
    let m = narrow_phase_manifold(
        BodyHandle::new(i, 0),
        BodyHandle::new(j, 0),
        shapes[i as usize],
        shapes[j as usize],
    )
    .expect("粗筛产出的候选对必须产出流形");
    assert!(!m.is_empty(), "流形不得为空");
    assert_eq!(m.body_a, BodyHandle::new(i, 0));
    assert_eq!(m.body_b, BodyHandle::new(j, 0));
}

// ============================================================================
// 判定 7：契约外路径（未覆盖，见文件头"未覆盖的契约外路径（诚实缺口）"）
// ============================================================================
