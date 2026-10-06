//! v0.18 凸包面结构（[`crate::convex_hull`]）验收测试。
//!
//! 本轮交付的是**前置原语**：点云 → 真凸多面体面结构。它**不**解决
//! `ConvexHull × Box` 静置穿透问题（那需要下一步的"基于面法向的分离轴 / 支撑点
//! 生成接触流形"窄相），测试也不做任何此类断言 —— 见
//! `hull_alone_does_not_fix_resting_penetration_is_still_open` 的显式记录测试。
//!
//! 全部判据为闭式或暴力可验证：
//! 1. 每面半空间包含（`O(F·N)` 暴力）；
//! 2. 法向单位 + 朝外（用凸包内点 `interior` 判符号）；
//! 3. 紧致性（随机方向 argmax 必须落在面上）；
//! 4. 体积对照（散度定理 vs 解析体积）；
//! 5. 退化输入不 panic；
//! 6. 确定性（逐位相同）；
//! 7. 规模冒烟（1000 点）。

use gvpe_math::Vec3;

use crate::{convex_hull, ConvexHull, HullDegeneracy, HullStatus};

/// 确定性 LCG（不引新依赖；与 tests_v010 同款思路，独立实现避免耦合）。
fn lcg(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    ((*seed >> 8) as f32) / ((1u32 << 24) as f32)
}

/// 单位正方体 8 顶点（边长 `s`，中心 `c`）。
fn cube_vertices(c: Vec3, s: f32) -> Vec<Vec3> {
    let h = s * 0.5;
    [
        (-1.0, -1.0, -1.0),
        (1.0, -1.0, -1.0),
        (1.0, 1.0, -1.0),
        (-1.0, 1.0, -1.0),
        (-1.0, -1.0, 1.0),
        (1.0, -1.0, 1.0),
        (1.0, 1.0, 1.0),
        (-1.0, 1.0, 1.0),
    ]
    .iter()
    .map(|&(x, y, z)| c + Vec3::new(x * h, y * h, z * h))
    .collect()
}

/// 正四面体 4 顶点（外接球半径 `r`，解析体积 `8r³/(9√3)`）。
fn regular_tetra_vertices(r: f32) -> Vec<Vec3> {
    [
        (1.0, 1.0, 1.0),
        (1.0, -1.0, -1.0),
        (-1.0, 1.0, -1.0),
        (-1.0, -1.0, 1.0),
    ]
    .iter()
    .map(|&(x, y, z)| Vec3::new(x, y, z) * (r / 3.0_f32.sqrt()))
    .collect()
}

/// 直角三棱柱：底面直角三角形 `(0,0),(w,0),(0,w)`，高 `h`（沿 +z）。
/// 解析体积 `w²h/2`。
fn right_prism_vertices(w: f32, h: f32) -> Vec<Vec3> {
    let b = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(w, 0.0, 0.0),
        Vec3::new(0.0, w, 0.0),
    ];
    let top: Vec<Vec3> = b.iter().map(|p| *p + Vec3::new(0.0, 0.0, h)).collect();
    b.into_iter().chain(top).collect()
}

/// 判定 1：每个面把所有输入点关在 `n·x ≤ offset` 一侧（暴力 `O(F·N)`）。
///
/// 容差按包围盒尺度放宽到 `1e-4 · diag`，与 `hull` 模块的 `1e-6` 内部容差同量级
/// 但更宽，避免 `f32` 降精度噪声误报。
fn assert_halfspace_contains(hull: &ConvexHull, pts: &[Vec3], tol: f32) {
    assert!(hull.is_valid(), "hull 应为 Full");
    assert!(!hull.faces.is_empty(), "非退化输入应有面");
    for (fi, f) in hull.faces.iter().enumerate() {
        for &p in pts {
            let d = f.normal.dot(p) - f.offset;
            assert!(
                d <= tol,
                "面 {fi} 未包含点 ({:.6},{:.6},{:.6}): n·p - offset = {d:e} > {tol:e}",
                p.x,
                p.y,
                p.z
            );
        }
    }
}

/// 判定 2：法向模长为 1，且内点严格在半空间内侧。
fn assert_normals_unit_and_outward(hull: &ConvexHull) {
    for (fi, f) in hull.faces.iter().enumerate() {
        let len = f.normal.length();
        assert!((len - 1.0).abs() < 1e-5, "面 {fi} 法向非单位: |n| = {len}");
        let d = f.normal.dot(hull.interior) - f.offset;
        assert!(
            d < 0.0,
            "面 {fi} 法向朝内: 内点在 n·x ≥ offset 一侧 (d = {d:e})"
        );
    }
}

/// 判定 3：随机方向上的 argmax 点必须落在某个面上（面结构紧致）。
fn assert_support_tight(hull: &ConvexHull, pts: &[Vec3], dirs: &[Vec3], tol: f32) {
    for &d in dirs {
        let mut best = pts[0];
        let mut best_dot = f32::NEG_INFINITY;
        for &p in pts {
            let v = p.dot(d);
            if v > best_dot {
                best_dot = v;
                best = p;
            }
        }
        // argmax 点必须是凸包顶点（顶点集是输入的子集）。
        assert!(
            hull.vertices.contains(&best),
            "argmax 点 {best:?} 不是凸包顶点 ⇒ 面结构不紧致"
        );
        // 且必须**落在某个面上**（到该面平面距离 ≈ 0）。
        let on_surface = hull
            .faces
            .iter()
            .any(|f| (f.normal.dot(best) - f.offset).abs() <= tol);
        assert!(on_surface, "argmax 点 {best:?} 不在任何面上 ⇒ 面结构不紧致");
    }
}

/// 立方体：判定 1 + 2 + 3 + 体积 8s³。
#[test]
fn hull_cube_halfspace_unit_outward_tight_and_volume() {
    let s = 2.0;
    let pts = cube_vertices(Vec3::new(1.0, -3.0, 0.5), s);
    let h = convex_hull(&pts);
    assert_eq!(h.status, HullStatus::Full, "立方体应非退化");
    assert_halfspace_contains(&h, &pts, 1e-4);
    assert_normals_unit_and_outward(&h);

    let mut seed = 0x00C0_0B00_u32;
    let dirs: Vec<Vec3> = (0..64)
        .map(|_| {
            Vec3::new(
                lcg(&mut seed).mul_add(2.0, -1.0),
                lcg(&mut seed).mul_add(2.0, -1.0),
                lcg(&mut seed).mul_add(2.0, -1.0),
            )
            .normalize()
        })
        .collect();
    assert_support_tight(&h, &pts, &dirs, 1e-3);

    let analytic = s as f64 * s as f64 * s as f64;
    let v = h.volume();
    assert!(
        (v - analytic).abs() / analytic < 1e-5,
        "立方体体积 {v} vs 解析 {analytic}"
    );
}

/// 正四面体：体积 vs `8r³/(9√3)`。
#[test]
fn hull_regular_tetra_volume_matches_analytic() {
    let r = 3.0;
    let pts = regular_tetra_vertices(r);
    let h = convex_hull(&pts);
    assert_eq!(h.status, HullStatus::Full);
    assert_eq!(h.faces.len(), 4, "四面体恰 4 面");
    assert_halfspace_contains(&h, &pts, 1e-4);
    assert_normals_unit_and_outward(&h);
    let analytic = 8.0 * (r as f64).powi(3) / (9.0 * 3.0_f64.sqrt());
    let v = h.volume();
    println!(
        "hull_regular_tetra_volume_matches_analytic: r={r} got={v:.12} analytic={analytic:.12} abs_err={:.3e} rel_err={:.3e}",
        (v - analytic).abs(),
        (v - analytic).abs() / analytic
    );
    assert!(
        (v - analytic).abs() / analytic < 1e-5,
        "正四面体体积 {v} vs 解析 {analytic}"
    );
}

/// 任意直三棱柱：体积 vs `w²h/2`（多组参数）。
#[test]
fn hull_prism_volume_matches_analytic_sweep() {
    for &(w, h) in &[(1.0_f32, 1.0_f32), (0.3, 4.0), (2.5, 0.125)] {
        let pts = right_prism_vertices(w, h);
        let hull = convex_hull(&pts);
        assert_eq!(hull.status, HullStatus::Full, "w={w} h={h}");
        assert_halfspace_contains(&hull, &pts, 1e-4);
        assert_normals_unit_and_outward(&hull);
        let analytic = w as f64 * w as f64 * h as f64 * 0.5;
        let v = hull.volume();
        let rel = (v - analytic).abs() / analytic;
        println!(
            "hull_prism_volume_matches_analytic_sweep: w={w} h={h} got={v:.12} analytic={analytic:.12} abs_err={:.3e} rel_err={rel:.3e}",
            (v - analytic).abs()
        );
        assert!(
            rel < 1e-4,
            "棱柱 w={w} h={h} 体积 {v} vs 解析 {analytic} (rel {rel:e})"
        );
    }
}

/// 非凸点云（球面采样 + 中心点）：判定 1-3 全部成立，且面数远多于 4。
#[test]
fn hull_nonconvex_cloud_is_outer_hull() {
    let mut seed = 0x5EED;
    let mut pts = Vec::new();
    for i in 0..120 {
        // 黄金角球面采样（无重复、无共面系统性偏差）。
        let t = (i as f64 + 0.5) * 2.399_963_229_728_653_f64;
        let z = 2.0_f64.mul_add(-((i as f64 + 0.5) / 120.0), 1.0);
        let r = (1.0 - z * z).max(0.0).sqrt();
        pts.push(Vec3::new(
            (r * t.cos()) as f32,
            (r * t.sin()) as f32,
            z as f32,
        ));
        let _ = &mut seed;
        let _ = lcg(&mut seed);
    }
    // 内部点：必须被忽略（不能撑出面）。
    pts.push(Vec3::ZERO);
    pts.push(Vec3::new(0.5, -0.5, 0.25));

    let hull = convex_hull(&pts);
    assert_eq!(hull.status, HullStatus::Full);
    assert!(hull.faces.len() > 4, "球面点云应有多面体面");
    assert_halfspace_contains(&hull, &pts, 1e-4);
    assert_normals_unit_and_outward(&hull);

    let mut seed2 = 0xBEEF;
    let dirs: Vec<Vec3> = (0..128)
        .map(|_| {
            Vec3::new(
                lcg(&mut seed2).mul_add(2.0, -1.0),
                lcg(&mut seed2).mul_add(2.0, -1.0),
                lcg(&mut seed2).mul_add(2.0, -1.0),
            )
            .normalize()
        })
        .collect();
    assert_support_tight(&hull, &pts, &dirs, 1e-3);

    // 内部点不得成为顶点。
    assert!(!hull.vertices.contains(&Vec3::ZERO), "中心点不应是凸包顶点");
    // 体积应接近球（半径 1）体积的合理下界。
    let v = hull.volume();
    assert!(
        v > 2.0,
        "单位球面凸包体积 {v} 应 > 2（远小于 4π/3={:.4}）",
        4.0 * std::f64::consts::PI / 3.0
    );
    assert!(
        v < 4.0 * std::f64::consts::PI / 3.0 + 1e-3,
        "凸包体积 {v} 不应超过球体积"
    );
}

/// 判定 5：退化输入 —— 不 panic，且有显式退化标记（表驱动）。
#[test]
fn hull_degenerate_inputs_no_panic_explicit_marker() {
    let collinear: Vec<Vec3> = (0..6)
        .map(|i| Vec3::new(i as f32, 2.0 * i as f32, -i as f32))
        .collect();
    let coplanar: Vec<Vec3> = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(1.0, 1.0, 0.0),
        Vec3::new(2.0, 2.0, 0.0),
        Vec3::new(-1.0, 3.0, 0.0),
    ]
    .to_vec();
    let cases: Vec<(&str, Vec<Vec3>, HullDegeneracy)> = vec![
        ("empty", Vec::new(), HullDegeneracy::TooFewPoints),
        (
            "single",
            vec![Vec3::new(1.0, 2.0, 3.0)],
            HullDegeneracy::TooFewPoints,
        ),
        (
            "two",
            vec![Vec3::ZERO, Vec3::X],
            HullDegeneracy::TooFewPoints,
        ),
        (
            "three",
            vec![Vec3::ZERO, Vec3::X, Vec3::Y],
            HullDegeneracy::TooFewPoints,
        ),
        (
            "all_identical",
            vec![Vec3::splat(1.0); 9],
            HullDegeneracy::TooFewPoints,
        ),
        ("collinear", collinear, HullDegeneracy::Collinear),
        ("coplanar", coplanar, HullDegeneracy::Coplanar),
        (
            "nan",
            vec![
                Vec3::ZERO,
                Vec3::X,
                Vec3::Y,
                Vec3::Z,
                Vec3::new(f32::NAN, 0.0, 0.0),
            ],
            HullDegeneracy::NonFiniteInput,
        ),
        (
            "pos_inf",
            vec![
                Vec3::ZERO,
                Vec3::X,
                Vec3::Y,
                Vec3::Z,
                Vec3::new(f32::INFINITY, 0.0, 0.0),
            ],
            HullDegeneracy::NonFiniteInput,
        ),
        (
            "neg_inf",
            vec![
                Vec3::ZERO,
                Vec3::X,
                Vec3::Y,
                Vec3::Z,
                Vec3::new(0.0, f32::NEG_INFINITY, 0.0),
            ],
            HullDegeneracy::NonFiniteInput,
        ),
    ];

    for (name, pts, expect) in cases {
        let h = convex_hull(&pts);
        assert_eq!(
            h.status,
            HullStatus::Degenerate(expect),
            "退化输入 {name} 的标记不符"
        );
        assert!(!h.is_valid(), "退化输入 {name} 不应 is_valid");
        assert!(h.faces.is_empty(), "退化输入 {name} 不应产出面");
        assert_eq!(
            h.volume().to_bits(),
            0.0_f64.to_bits(),
            "退化输入 {name} 体积应 0"
        );
        assert_eq!(h.vertices, Vec::<Vec3>::new(), "退化输入 {name} 应无顶点");
    }
}

/// 判定 5 续：重复点不算退化，且不改变凸包几何。
#[test]
fn hull_duplicate_points_are_deduplicated_not_degenerate() {
    let pts = cube_vertices(Vec3::ZERO, 2.0);
    let base = convex_hull(&pts);
    assert_eq!(base.status, HullStatus::Full);
    // 每个顶点重复 3 次 + 加一批内部重复点。
    let mut dup = Vec::new();
    for _ in 0..3 {
        dup.extend_from_slice(&pts);
    }
    dup.extend_from_slice(&[Vec3::ZERO, Vec3::new(0.1, 0.1, 0.1)]);
    let h = convex_hull(&dup);
    assert_eq!(h.status, HullStatus::Full, "重复点不应算退化");
    assert_eq!(h.vertices, base.vertices, "去重后顶点集应与原一致");
    assert_eq!(h.faces, base.faces, "去重后面集应与原一致");
}

/// 判定 6：确定性 —— 同输入两次调用，`to_bits()` 逐位相同。
#[test]
fn hull_deterministic_bitwise() {
    let mut seed = 0xD371;
    let mut pts: Vec<Vec3> = (0..300)
        .map(|_| Vec3::new(lcg(&mut seed), lcg(&mut seed), lcg(&mut seed)))
        .collect();
    pts.push(Vec3::ZERO);
    let a = convex_hull(&pts);
    let b = convex_hull(&pts);
    assert_eq!(a.vertices.len(), b.vertices.len());
    for (i, (x, y)) in a.vertices.iter().zip(&b.vertices).enumerate() {
        assert_eq!(
            (x.x.to_bits(), x.y.to_bits(), x.z.to_bits()),
            (y.x.to_bits(), y.y.to_bits(), y.z.to_bits()),
            "顶点 {i} 逐位不同"
        );
    }
    assert_eq!(a.faces.len(), b.faces.len(), "面数不同 ⇒ 非确定");
    for (i, (x, y)) in a.faces.iter().zip(&b.faces).enumerate() {
        assert_eq!(x.indices, y.indices, "面 {i} 索引不同");
        assert_eq!(
            (
                x.normal.x.to_bits(),
                x.normal.y.to_bits(),
                x.normal.z.to_bits()
            ),
            (
                y.normal.x.to_bits(),
                y.normal.y.to_bits(),
                y.normal.z.to_bits()
            ),
            "面 {i} 法向逐位不同"
        );
        assert_eq!(
            x.offset.to_bits(),
            y.offset.to_bits(),
            "面 {i} 截距逐位不同"
        );
    }
    assert_eq!(
        a.interior.x.to_bits(),
        b.interior.x.to_bits(),
        "内点逐位不同"
    );
    assert_eq!(a.volume().to_bits(), b.volume().to_bits(), "体积逐位不同");
}

/// 判定 6 续：打乱输入顺序会改变顶点顺序但不改几何（无 HashMap 序依赖的旁证）。
#[test]
fn hull_input_permutation_changes_only_vertex_ordering() {
    let mut pts = cube_vertices(Vec3::new(0.5, 0.25, -0.75), 1.5);
    pts.push(Vec3::new(3.0, 3.0, 3.0));
    pts.push(Vec3::new(-3.0, 2.0, 1.0));
    let a = convex_hull(&pts);
    let mut rev = pts.clone();
    rev.reverse();
    let b = convex_hull(&rev);
    assert_eq!(a.status, b.status);
    assert_eq!(a.vertices.len(), b.vertices.len(), "顶点数应一致");
    // 顶点集合相同（顺序可不同）。
    for v in &a.vertices {
        assert!(b.vertices.contains(v), "反转输入后丢失顶点 {v:?}");
    }
    assert_halfspace_contains(&b, &pts, 1e-4);
}

/// 判定 7：规模冒烟 —— 1000 点随机点云不 panic，耗时打印。
#[test]
fn hull_scale_smoke_1000_points_report() {
    let mut seed = 0x1000;
    let pts: Vec<Vec3> = (0..1000)
        .map(|_| Vec3::new(lcg(&mut seed), lcg(&mut seed), lcg(&mut seed)))
        .collect();
    let t0 = std::time::Instant::now();
    let h = convex_hull(&pts);
    let dt = t0.elapsed();
    println!(
        "hull_scale_smoke_1000_points_report: |V|={} |F|={} elapsed={:?}",
        h.vertices.len(),
        h.faces.len(),
        dt
    );
    assert_eq!(h.status, HullStatus::Full);
    assert_halfspace_contains(&h, &pts, 1e-3);
    assert_normals_unit_and_outward(&h);
    // 1000 点填满 [0,1)^3 ⇒ 凸包体积接近 1（不是 1/6；初稿此处写错过）。
    let v = h.volume();
    assert!(
        v > 0.9 && v <= 1.0 + 1e-6,
        "1000 点单位立方体内凸包体积 {v} 应 ∈ (0.9, 1]"
    );
}

/// 面结构与既有隐式凸包的一致性：新原语与 `Shape::support` 的 argmax 语义一致
/// （证明面结构确实描述了同一个凸包，不是别的东西）。
#[test]
fn hull_faces_agree_with_shape_support() {
    let mut seed = 0xFACE;
    let pts: Vec<Vec3> = (0..80)
        .map(|_| Vec3::new(lcg(&mut seed), lcg(&mut seed), lcg(&mut seed)))
        .collect();
    let shape = crate::Shape::ConvexHull {
        points: pts.clone(),
    };
    let h = convex_hull(&pts);
    let mut seed2 = 0xF00D;
    for _ in 0..64 {
        let d = Vec3::new(
            lcg(&mut seed2).mul_add(2.0, -1.0),
            lcg(&mut seed2).mul_add(2.0, -1.0),
            lcg(&mut seed2).mul_add(2.0, -1.0),
        );
        let d = if d.length_squared() < 1e-6 {
            Vec3::X
        } else {
            d.normalize()
        };
        let a = shape.support(d);
        let b = h.support(d);
        assert!(
            (a - b).length() < 1e-5,
            "支撑点不一致: Shape={a:?} Hull={b:?}"
        );
    }
}

/// 显式记录：本原语**不足以**修复 ConvexHull 静置穿透。
///
/// 该测试不修复任何东西，只把"仍然开放"这一事实钉住：当前
/// [`crate::Shape::ConvexHull`] × Box 没有真 SAT 窄相 —— 窄相派发在
/// `gvpe-runtime`（本轮禁改域），`gvpe-collision` 侧只能新增原语。
/// 若将来有人把 `convex_hull` 接进窄相并声称问题已解决，本测试的存在要求
/// 同时新增"静置不穿地"的解析判据测试。
#[test]
fn hull_alone_does_not_fix_resting_penetration_is_still_open() {
    // 事实记录：小凸包落在大盒里 —— EPA 返回的是全局最小平移向量，
    // 不是"静置所需的把凸包顶起来"方向。窄相派发在 gvpe-runtime（禁改域），
    // 本 crate 侧只新增了面结构原语，未接到任何既有路径。
    let big = crate::Shape::Box {
        center: Vec3::ZERO,
        half_extents: Vec3::new(10.0, 10.0, 10.0),
        rotation: gvpe_math::Quat::IDENTITY,
    };
    let small_pts = cube_vertices(Vec3::ZERO, 1.0);
    let small = crate::Shape::ConvexHull {
        points: small_pts.clone(),
    };
    let info = crate::epa(&small, &big).expect("深穿透配置 EPA 应收敛");
    println!(
        "hull_alone_does_not_fix_resting_penetration_is_still_open: EPA n=({:.4},{:.4},{:.4}) depth={:.4}",
        info.normal_a_to_b.x, info.normal_a_to_b.y, info.normal_a_to_b.z, info.penetration
    );
    // 面结构本身可用（前置原语交付物）。
    let h = convex_hull(&small_pts);
    assert!(h.is_valid(), "面结构本身可用，但尚未被窄相消费");
    assert_eq!(h.faces.len(), 12, "单位立方体 6 面 × 2 三角 = 12 面");
    // 但**没有**任何本 crate 的 pub API 用这个面结构算分离轴 ——
    // `sat_*` 不接受凸包（返回 None），窄相派发仍在 gvpe-runtime。
    assert!(
        crate::sat_box_box(&big, &small).is_none(),
        "sat_box_box 不支持 ConvexHull ⇒ 面结构尚未接入 SAT（若此断言失败需重新评估本原语的前提）"
    );
}
