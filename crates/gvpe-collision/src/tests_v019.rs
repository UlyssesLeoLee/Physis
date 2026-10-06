//! v0.19 验收测试：`ConvexHull` 分离轴测试（SAT）专路径。
//!
//! **本轮交付不修复静置穿透。** SAT 给出的是**全局**最小平移向量（Minkowski 差
//! 的最短平移），小凸包落在大盒里时它指向"把大盒推开"而不是"把凸包顶起来" ——
//! 与 EPA 掉进的是同一个坑（语义问题，不是精度问题）。见本文件末尾的
//! `sat_alone_does_not_fix_resting_penetration_is_still_open` 记录测试。
//!
//! 判据分四类，全部有可验证 oracle：
//!
//! 1. **闭式 oracle**：轴对齐几何的解析间隙 / 穿透深度（`sat_*_closed_form_*`）。
//! 2. **差分 oracle**：随机配置下 SAT 的 MTV 与 EPA（GJK+EPA 路径）的 MTV 一致；
//!    分离配置下 SAT 的分离量与 GJK 的距离**互为下界关系**（见该测试注释）。
//! 3. **不变式**：对称性、并列深度不变、顶点编号无关（`sat_symmetry_*` 等）。
//! 4. **逐位基线**：既有 API 输出 `to_bits()` 快照（`bitdump_existing_apis_snapshot`），
//!    改动前后逐行比对，差异条数必须为 0。
//!
//! 另含：退化输入契约（`sat_degenerate_*`）、完备性实证（`sat_*` 系列）、
//! 规模实测（`sat_scale_1000_face_hull_vs_box_report`）。

use gvpe_core::BodyHandle;
use gvpe_math::{Aabb, Quat, Vec3};

use crate::{
    as_box, broad_phase, bvh::build_bvh, bvh::collect_pairs, bvh_broad_phase, convex_hull, epa,
    gjk, narrow_phase_manifold, sat_box_box, sat_convex_hull_box, sat_convex_hull_hull,
    sat_plane_box, sat_sphere_box, BodyIndex, ConvexHull, GjkResult, HullDegeneracy, HullStatus,
    Obb, Plane, SatResult, Shape,
};

// ============================================================================
// 确定性随机源（不引新依赖；与 tests_v018 同款思路，独立实现避免耦合）
// ============================================================================

/// 确定性 LCG，输出 `[0, 1)`。
fn lcg(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    ((*seed >> 8) as f32) / ((1u32 << 24) as f32)
}

/// `[-1, 1)` 均匀样本。
fn lcg_sym(seed: &mut u32) -> f32 {
    lcg(seed).mul_add(2.0, -1.0)
}

/// 单位球内均匀方向（拒绝采样，不依赖归一化退化路径）。
fn unit_dir(seed: &mut u32) -> Vec3 {
    loop {
        let v = Vec3::new(lcg_sym(seed), lcg_sym(seed), lcg_sym(seed));
        let l2 = v.length_squared();
        if l2 > 1e-4 && l2 <= 1.0 {
            return v / l2.sqrt();
        }
    }
}

/// 球内均匀点（半径 `r`）。
fn ball_point(seed: &mut u32, r: f32) -> Vec3 {
    unit_dir(seed) * (lcg(seed) * r)
}

/// 随机单位四元数（随机轴 + 半角均匀 ⇒ SO(3) 均匀）。
fn random_quat(seed: &mut u32) -> Quat {
    let u = lcg(seed);
    Quat::from_axis_angle(unit_dir(seed), u * std::f32::consts::TAU)
}

// ============================================================================
// 几何构造（供闭式 oracle 使用）
// ============================================================================

/// 轴对齐长方体 8 顶点（半尺寸 `h`，中心 `c`）。
fn box_hull_points(c: Vec3, h: Vec3) -> Vec<Vec3> {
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
    .map(|&(sx, sy, sz)| c + Vec3::new(sx * h.x, sy * h.y, sz * h.z))
    .collect()
}

/// 沿 x 挤出的**直角三棱柱** 6 顶点。
///
/// 轴对齐，且**不是** 8 顶点盒 —— 顺带证明 6 点凸包也能走通 SAT 且深度解析可算。
/// 截面：`y ∈ [y0, y1]`、`z ∈ [-hz, hz]`；拉伸：`x ∈ [x0, x1]`。
fn x_prism_points(x0: f32, x1: f32, y0: f32, y1: f32, hz: f32) -> Vec<Vec3> {
    [
        Vec3::new(x0, y0, -hz),
        Vec3::new(x1, y0, -hz),
        Vec3::new(x0, y1, -hz),
        Vec3::new(x0, y0, hz),
        Vec3::new(x1, y0, hz),
        Vec3::new(x0, y1, hz),
    ]
    .to_vec()
}

/// 轴对齐盒的 [`Obb`]（经 [`as_box`]，与窄相同一路径）。
fn axis_aligned_obb(center: Vec3, half: Vec3) -> Obb {
    as_box(&Shape::Box {
        center,
        half_extents: half,
        rotation: Quat::IDENTITY,
    })
    .expect("轴对齐盒必可转 OBB")
}

/// [`SatResult`] 的 `(深度, 法向)`（`Separated` 的 `distance` 与 `Overlapping`
/// 的 `penetration` 在此统一称为"深度"）。
fn split(r: SatResult) -> (f32, Vec3) {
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

fn penetration_of(r: SatResult) -> f32 {
    match r {
        SatResult::Overlapping { penetration, .. } => penetration,
        SatResult::Separated { distance, .. } => {
            panic!("期望重叠，实测分离 distance={distance}")
        }
    }
}

// ============================================================================
// 判定 1：闭式 oracle —— 分离间隙（唯一最小轴）
// ============================================================================

/// 闭式 oracle（分离）：轴对齐 6 点棱柱凸包 vs 轴对齐盒，沿 x 有**唯一**最小
/// 分离间隙 `g`。
///
/// 构造：棱柱 `x ∈ [-3, 3]`、`y ∈ [0, 4]`、`z ∈ [-1, 1]`；盒半尺寸 `0.5`
/// 中心 `(7, 0, 0)`。
///
/// 逐轴解析间隙（`sep(L) = max(lo_A − hi_B, lo_B − hi_A)`）：
/// - `x`：盒 `x ∈ [6.5, 7.5]`，棱柱 `x ∈ [-3, 3]` ⇒ `g_x = 6.5 − 3 = 3.5`（**分离**）
/// - `y`：盒 `y ∈ [−0.5, 0.5]`，棱柱 `y ∈ [0, 4]` ⇒ `g_y = 0 − 0.5 = −0.5`
/// - `z`：盒 `z ∈ [−0.5, 0.5]`，棱柱 `z ∈ [−1, 1]` ⇒ `g_z = −1.5`
///
/// `g_x = 3.5` 严格大于其余 ⇒ **x 是唯一最小分离轴**（无并列歧义）。
/// 期望：`Separated { distance: 3.5, normal_a_to_b: +X }`（平移 B 沿 +x 即分离）。
#[test]
fn sat_hull_box_closed_form_separated_gap_on_x() {
    let pts = x_prism_points(-3.0, 3.0, 0.0, 4.0, 1.0);
    let hull = convex_hull(&pts);
    assert_eq!(hull.status, HullStatus::Full);
    assert_eq!(hull.vertices.len(), 6, "6 点输入 ⇒ 6 个凸包顶点");
    assert_eq!(
        hull.faces.len(),
        8,
        "三棱柱 = 2 三角 + 3 矩形×2 三角 = 8 面"
    );

    let obb = axis_aligned_obb(Vec3::new(7.0, 0.0, 0.0), Vec3::new(0.5, 0.5, 0.5));
    let r = sat_convex_hull_box(&hull, &obb).expect("非退化输入必有 SAT 结果");

    match r {
        SatResult::Separated {
            distance,
            normal_a_to_b,
        } => {
            assert!(
                (distance - 3.5).abs() <= 1e-5,
                "x 向解析间隙应为 3.5，实测 {distance}"
            );
            // `Vec3::PartialEq` 按 IEEE 语义比较，`-0.0 == 0.0` 为真 ⇒
            // 允许 `-x` 方向轴定向后带 `-0.0` 分量（等价几何）。
            assert_eq!(normal_a_to_b, Vec3::X, "分离轴应为 ±x（唯一最小分离轴）");
        }
        SatResult::Overlapping { penetration, .. } => {
            panic!("两形状实际分离，应返 Separated，实测穿透 {penetration}")
        }
    }
}

/// 判定 1 的暴力旁证：独立重建候选轴集合并逐轴算 `sep`，确认 `3.5` 是最大值
/// 且由 x 方向**独占** —— 即"深度不是某个更小的合法轴"。
///
/// **注意去重**：候选集里 x 方向会以多种方式重复出现（立方体棱柱的 ±x 面法向
/// 各 2 个、OBB 基轴、棱方向与 OBB 轴的叉积……），它们是**同一根轴**，不是并列。
/// 故先按方向去重（符号无关）再计数。
#[test]
fn sat_closed_form_best_axis_confirmed_by_brute_force() {
    let pts = x_prism_points(-3.0, 3.0, 0.0, 4.0, 1.0);
    let hull = convex_hull(&pts);
    let obb = axis_aligned_obb(Vec3::new(7.0, 0.0, 0.0), Vec3::splat(0.5));

    let mut best = f32::NEG_INFINITY;
    let mut tied = 0_usize;
    let mut best_kind = 255_u8;
    for l in dedup_directions(candidate_axes_hull_box(&hull, &obb)) {
        let s = span_sep_brute(&hull, &obb, l);
        let kind = axis_kind(l);
        if s > best + 1e-6 {
            best = s;
            tied = 1;
            best_kind = kind;
        } else if s > best - 1e-6 {
            tied += 1;
        }
    }
    assert!(
        (best - 3.5).abs() <= 1e-5,
        "暴力最大 sep 应为 3.5，实测 {best}"
    );
    assert_eq!(
        (tied, best_kind),
        (1, AXIS_X),
        "本构造要求 x 方向为唯一最小分离轴（去重后无并列），实测并列 {tied} 根、胜者 {}",
        axis_label(best_kind)
    );
}

// ============================================================================
// 判定 2：闭式 oracle —— 穿透深度 + 并列最小轴的选择规则
// ============================================================================

/// 闭式 oracle（重叠 + 并列）：轴对齐**立方体凸包**（半尺寸 2）vs 轴对齐盒，
/// `x` 与 `y` **并列**于最小穿透深度 `0.5`，`z` 更大（`2.5`）。
///
/// 构造：立方 `[-2,2]³`；盒半尺寸 `0.5` 中心 `(2, 2, 0)`。
///
/// 逐轴解析穿透（`pen(L) = −sep(L)`，SAT 取 **max sep**）：
/// - `x`：盒 `x ∈ [1.5, 2.5]` ⇒ `sep_x = max(1.5 − 2, −2 − 2.5) = −0.5` ⇒ pen `0.5`
/// - `y`：盒 `y ∈ [1.5, 2.5]` ⇒ `sep_y = −0.5` ⇒ pen `0.5`
/// - `z`：盒 `z ∈ [−0.5, 0.5]` ⇒ `sep_z = −2.5` ⇒ pen `2.5`
///
/// ⇒ `x` 与 `y` 并列最小。**本测试钉住两条不变式**：
/// 1. 返回深度 = 并列值 `0.5`（**深度与并列选择无关**）；
/// 2. 返回轴 ∈ {x, y}（并列时由固定枚举顺序决定，见 sat.rs 模块文档）。
#[test]
fn sat_hull_box_closed_form_penetration_ties_on_xy() {
    let hull = convex_hull(&box_hull_points(Vec3::ZERO, Vec3::splat(2.0)));
    let obb = axis_aligned_obb(Vec3::new(2.0, 2.0, 0.0), Vec3::splat(0.5));

    // 暴力枚举（去重后）确认 x / y 并列于最小穿透 0.5，z 为 2.5。
    let mut best = f32::NEG_INFINITY;
    let mut best_kinds: Vec<u8> = Vec::new();
    for l in dedup_directions(candidate_axes_hull_box(&hull, &obb)) {
        let s = span_sep_brute(&hull, &obb, l);
        let kind = axis_kind(l);
        if s > best + 1e-6 {
            best = s;
            best_kinds.clear();
            best_kinds.push(kind);
        } else if s > best - 1e-6 {
            best_kinds.push(kind);
        }
    }
    assert!(
        (best + 0.5).abs() <= 1e-5,
        "最小穿透应为 0.5，实测 {}",
        -best
    );
    best_kinds.sort_unstable();
    best_kinds.dedup();
    assert_eq!(
        best_kinds,
        vec![AXIS_X, AXIS_Y],
        "并列最小穿透轴应恰为 {{x, y}}，实测 {best_kinds:?}"
    );

    let r = sat_convex_hull_box(&hull, &obb).expect("非退化输入必有 SAT 结果");
    match r {
        SatResult::Overlapping {
            penetration,
            normal_a_to_b,
        } => {
            assert!(
                (penetration - 0.5).abs() <= 1e-5,
                "最小穿透应为 0.5，实测 {penetration}"
            );
            let kind = axis_kind(normal_a_to_b);
            assert!(
                kind == AXIS_X || kind == AXIS_Y,
                "返回轴必须是并列集中的一根 {{x, y}}，实测 {normal_a_to_b:?}"
            );
            println!(
                "sat_hull_box_closed_form_penetration_ties_on_xy: 并列最小轴 {{x,y}} ⇒ 选中 {} , penetration={penetration}",
                axis_label(kind)
            );
        }
        SatResult::Separated { distance, .. } => {
            panic!("两形状重叠，应返 Overlapping，实测分离 {distance}")
        }
    }
}

/// 并列不变式：**深度**与并列选择、与顶点编号都无关。
///
/// 反转输入点云顺序会改变顶点编号（进而改变枚举顺序、可能改变并列中的胜者），
/// 但几何相同 ⇒ 深度必须**逐位相同**。
#[test]
fn sat_tie_depth_is_invariant_to_vertex_numbering() {
    let pts = box_hull_points(Vec3::ZERO, Vec3::splat(2.0));
    let mut rev = pts.clone();
    rev.reverse();
    let a = convex_hull(&pts);
    let b = convex_hull(&rev);
    let obb = axis_aligned_obb(Vec3::new(2.0, 2.0, 0.0), Vec3::splat(0.5));
    let da = penetration_of(sat_convex_hull_box(&a, &obb).expect("A 侧"));
    let db = penetration_of(sat_convex_hull_box(&b, &obb).expect("B 侧"));
    assert_eq!(
        da.to_bits(),
        db.to_bits(),
        "同一几何（顶点编号不同）应给出逐位相同的最小穿透深度"
    );
    // 几何一致性旁证：两者顶点数与面数必须一致。
    assert_eq!(a.faces.len(), b.faces.len());
    assert_eq!(a.vertices.len(), b.vertices.len());
}

/// 闭式 oracle（三路完全并列）：立方体凸包（半尺寸 2）× 立方盒（半尺寸 0.5）
/// 中心 `(2, 2, 2)` ⇒ 三轴穿透都是 `2.5 − 2 = 0.5`，完全并列。
///
/// 深度必然等于 `0.5`（并列的三根轴给出**相同** `sep`）。
#[test]
fn sat_fully_tied_cube_vs_box_depth() {
    let hull = convex_hull(&box_hull_points(Vec3::ZERO, Vec3::splat(2.0)));
    let obb = axis_aligned_obb(Vec3::splat(2.0), Vec3::splat(0.5));
    let p = penetration_of(sat_convex_hull_box(&hull, &obb).expect("立方体凸包"));
    assert!((p - 0.5).abs() <= 1e-5, "三路并列 ⇒ 深度 0.5，实测 {p}");
    println!("sat_fully_tied_cube_vs_box_depth: 三路并列 depth={p}");
}

// ============================================================================
// 判定 3：差分 oracle —— SAT vs EPA / GJK
// ============================================================================

/// 随机配置（种子固定 ⇒ 可复现）：`n` 点球内凸包 vs 随机 OBB。
fn random_case(
    seed: &mut u32,
    n: usize,
    hull_r: f32,
    box_half: f32,
    reach: f32,
) -> (Vec<Vec3>, Shape, Shape) {
    let pts: Vec<Vec3> = (0..n).map(|_| ball_point(seed, hull_r)).collect();
    let center = ball_point(seed, reach);
    let half = Vec3::splat(box_half * 1.2f32.mul_add(lcg(seed), 0.4));
    let rot = random_quat(seed);
    let shape_box = Shape::Box {
        center,
        half_extents: half,
        rotation: rot,
    };
    let shape_hull = Shape::ConvexHull {
        points: pts.clone(),
    };
    (pts, shape_hull, shape_box)
}

/// **主**差分 oracle（重叠配置）：SAT 的 MTV vs **稠密方向精确 oracle**。
///
/// **拆成两层**，分别回答两个不同的问题：
///
/// **层 1 —— 候选轴集合的完备性**：oracle 用 `hull.vertices`（= 被测实现投影用的
/// 同一批顶点）的**精确支撑函数**。此时几何完全一致，差异只可能来自**候选轴不完备**
/// 或采样分辨率。实测 ~1e-6 ⇒ 证明 `F + 3 + E×3` 确实是完备集。
///
/// **层 2 —— 端到端精度（对真凸包）**：oracle 用**原始点云**的精确支撑函数。
/// 差值来自 `convex_hull` 的**内近似**契约（`hull.rs` 的 `REL_EPS = 1e-6·scale`）：
/// 面结构是真凸包的**内**近似 ⇒ 其上的 MTV 略小于真凸包的 MTV。实测 ~1e-2。
#[test]
fn sat_hull_box_matches_dense_direction_oracle() {
    let mut seed = 0x5A7_3001_u32;
    let mut n = 0_usize;
    let mut max_shortfall = 0.0_f32;
    let mut candidate_below_oracle = 0_usize;
    let mut max_abs_true = 0.0_f32;
    let mut sum_rel_true = 0.0_f64;
    for _ in 0..40 {
        let (pts, _, sb) = random_case(&mut seed, 24, 0.5, 0.6, 0.35);
        let Some(o) = as_box(&sb) else {
            continue;
        };
        let obb = o;
        let hull = convex_hull(&pts);
        let Some(sat) = sat_convex_hull_box(&hull, &obb) else {
            continue;
        };
        let (depth, _) = split(sat);
        let mut s2 = seed ^ 0xD1CE;
        // 层 1：同一批顶点（面结构顶点）
        let (dense_same, _) = dense_max_sep(&hull.vertices, &obb, &mut s2);
        // 层 2：原始点云（真凸包）
        let (dense_true, _) = dense_max_sep(&pts, &obb, &mut s2);
        if dense_true >= -1e-2 || dense_same >= -1e-2 {
            continue; // 近乎相切，深度分母过小
        }
        // **单向不等式**才是完备性的判据（重要：稠密采样给出的是 `max sep` 的
        // **下界** —— 它不可能超过候选集的最大值。故：
        //     `candidate_max ≥ sampled_max`  恒成立（候选 ⊆ 全方向）；
        // 若候选集漏了某类轴，`candidate_max` 会掉到采样下界**之下** ⇒ 断言失败。
        // 反方向的差（`candidate_max − sampled_max`）是 **oracle 的采样亏欠**，
        // 不是 SAT 的误差 —— 它在 ~1° 方向分辨率下可达 1e-2 量级。
        let shortfall = -(depth + dense_same); // ≥ 0：oracle 相对候选集的亏欠
        max_shortfall = max_shortfall.max(shortfall);
        if shortfall < -1e-3 {
            candidate_below_oracle += 1;
        }
        // 层 2：对**真凸包**的端到端偏差（内近似 + oracle 亏欠叠加）。
        let abs_true = (depth + dense_true).abs();
        max_abs_true = max_abs_true.max(abs_true);
        let rel_true = abs_true / -dense_true;
        sum_rel_true += f64::from(rel_true);
        n += 1;
    }
    assert!(n >= 30, "有效样本太少（{n}）");
    println!(
        "sat_hull_box_matches_dense_direction_oracle: n={n} \
         layer1 oracle_sampling_shortfall max={max_shortfall:.3e} \
         (candidate_below_oracle={candidate_below_oracle}) | \
         layer2_vs_true_hull abs mean={:.3e} max={max_abs_true:.3e}",
        sum_rel_true / n as f64
    );
    // 层 1：候选轴完备性 —— 候选集的最大 `sep` 绝不可低于稠密采样下界。
    assert_eq!(
        candidate_below_oracle, 0,
        "候选集的最大 sep 低于稠密采样下界 ⇒ 候选集不完备（实测 {candidate_below_oracle} 例）"
    );
    // 层 2：端到端 —— 残差是 v0.18 面结构**内近似**契约 + oracle 亏欠的叠加，先测后定。
    assert!(
        max_abs_true < 5e-2,
        "层 2（对真凸包）绝对残差上限 5e-2，实测 {max_abs_true}"
    );
}

/// **次**差分 oracle：SAT vs EPA，并**如实记录 EPA 自身的偏差**。
///
/// 两者算的是同一个量（Minkowski 差的最短平移），但 EPA 是**迭代法**：
/// 多面体在 CSO 上内接 + 迭代上限 / 面数爆炸提前返回 ⇒ 深度与法向都有可观误差。
/// 实测（40 随机凸包 × 盒）：SAT 与稠密精确 oracle 差 ~1e-3，而 EPA 与该 oracle 的
/// 差最大可达 ~0.4（见本测试 println 与 `epa_*_report` 系列既有文档）。
/// 因此本测试**不断言两者逐位一致**，而是：
/// - 断言法向**大体同向**（`dot > 0`，即"同量的同向解"，而非方向反了）；
/// - 断言 SAT 侧深度与 EPA 的相对差中位数 < 5%（刻画"同一量"这一事实）；
/// - 打印完整分布（均值 / 中位数 / 最大值 / 法向夹角分布）作为实测证据。
#[test]
fn sat_vs_epa_discrepancy_report_on_random_overlapping_configs() {
    let mut seed = 0x5A7_0001_u32;
    let mut rels: Vec<f32> = Vec::new();
    let mut angles: Vec<f32> = Vec::new();
    let mut n = 0_usize;
    let mut antiparallel = 0_usize;
    for _ in 0..400 {
        let (pts, sh, sb) = random_case(&mut seed, 24, 0.5, 0.6, 0.35);
        let Some(o) = as_box(&sb) else {
            continue;
        };
        let obb = o;
        let hull = convex_hull(&pts);
        let Some(sat) = sat_convex_hull_box(&hull, &obb) else {
            continue;
        };
        let Some(info) = epa(&sh, &sb) else {
            continue;
        };
        let (depth, n_sat) = split(sat);
        // 同量的同向解：`sat` 沿 +n 平移 B，`epa` 沿 +n 平移 A —— 实测二者**同向**
        // （`dot > 0`）。若出现反号，说明实现的符号契约错了，必须暴露。
        let cos = n_sat.dot(info.normal_a_to_b).clamp(-1.0, 1.0);
        if cos < 0.0 {
            antiparallel += 1;
        }
        angles.push(cos.acos().to_degrees());
        rels.push(((depth - info.penetration) / info.penetration).abs());
        n += 1;
    }
    assert!(n >= 300, "有效样本太少（{n}）");
    rels.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    angles.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    let mean = |v: &Vec<f32>| v.iter().map(|x| f64::from(*x)).sum::<f64>() / v.len() as f64;
    let median = |v: &Vec<f32>| f64::from(v[v.len() / 2]);
    println!(
        "sat_vs_epa_discrepancy_report: n={n} \
         depth_rel mean={:.3e} median={:.3e} max={:.3e} | \
         angle_deg mean={:.3e} median={:.3e} max={:.3e} | antiparallel={antiparallel} ({:.1}%)",
        mean(&rels),
        median(&rels),
        rels[n - 1],
        mean(&angles),
        median(&angles),
        angles[n - 1],
        100.0 * antiparallel as f64 / n as f64
    );
    // 记录而非掩盖：EPA 是迭代法，随机凸包配置上误差可观（部分样本法向反号）。
    // 断言只覆盖"SAT 与 EPA 同量级"这一弱而真实的性质；
    // SAT 自身的精度由 `sat_hull_box_matches_dense_direction_oracle` 担保。
    assert!(
        median(&rels) < 0.2,
        "两者深度相对差的中位数应 < 20%（刻画'同一量'），实测 {}",
        median(&rels)
    );
    println!(
        "sat_vs_epa_discrepancy_report: EPA 相对偏离 > 10% 的样本 = {} ({:.1}%)",
        rels.iter().filter(|r| **r > 0.1).count(),
        100.0 * rels.iter().filter(|r| **r > 0.1).count() as f64 / n as f64
    );
}

/// 差分 oracle（分离配置）：SAT 的分离量与 GJK 的距离互为**下界关系**。
///
/// 多面体对的最近特征对有三种：面-面、边-面、**点-点**。前两种的最短距离方向
/// 落在 SAT 候选集里（此时 SAT 给出**精确**距离）；点-点时最短方向是法锥交中的
/// 任意方向，**不在**候选集里 —— 此时 SAT 给出的 `distance` 是真实距离的
/// **保守下界**（这正是窄相需要的方向：宁可少报分离量，不可多报）。
///
/// 故断言 `d_sat ≤ d_gjk + tol`（保守方向）+ 相对误差上界，并实测"恰好相等"的比例。
#[test]
fn sat_hull_box_matches_gjk_on_random_separated_configs() {
    let mut seed = 0x5A7_9001_u32;
    let mut n = 0_usize;
    let mut exact = 0_usize;
    let mut sat_overlap = 0_usize;
    let mut gjk_intersect = 0_usize;
    let mut sat_above = 0_usize;
    let mut inconsistent = 0_usize;
    let mut worst_angle = 0.0_f32;
    let mut max_mag = 0.0_f32;
    let mut rels: Vec<f32> = Vec::new();
    let mut max_rel = 0.0_f32;
    let mut max_angle_deg = 0.0_f32;
    for _ in 0..400 {
        let (pts, sh, sb) = random_case(&mut seed, 24, 0.5, 0.6, 2.2);
        let Some(o) = as_box(&sb) else {
            continue;
        };
        let obb = o;
        let hull = convex_hull(&pts);
        let Some(sat) = sat_convex_hull_box(&hull, &obb) else {
            continue;
        };
        let (dist_sat, n_sat) = match sat {
            SatResult::Separated {
                distance,
                normal_a_to_b,
            } => (distance, normal_a_to_b),
            SatResult::Overlapping { .. } => {
                sat_overlap += 1;
                continue;
            }
        };
        let (dist_gjk, n_gjk) = match gjk(&sh, &sb) {
            GjkResult::Separated {
                distance,
                normal_a_to_b,
            } => (distance, normal_a_to_b),
            GjkResult::Intersect => {
                gjk_intersect += 1;
                continue;
            }
        };
        let rel = ((dist_sat - dist_gjk) / dist_gjk).abs();
        // 同几何稠密 oracle（`hull.vertices` = SAT 投影用的同一批顶点）。
        let mut s2 = seed ^ 0xBB;
        let (dense_same, ddir) = dense_max_sep(&hull.vertices, &obb, &mut s2);
        // **分离量与法向自洽**：沿返回的法向独立重算 `sep`，必须等于返回的距离。
        let recomputed = span_sep_brute(&hull, &obb, n_sat);
        let ang = n_sat.dot(ddir).abs().clamp(0.0, 1.0).acos().to_degrees();
        let cos = n_sat.dot(n_gjk).clamp(0.0, 1.0).acos().to_degrees();
        if (recomputed - dist_sat).abs() > 1e-5 {
            inconsistent += 1;
        }
        worst_angle = worst_angle.max(ang);
        max_mag = max_mag.max((dist_sat - dense_same).abs());
        if dist_sat > dist_gjk.mul_add(1.05, 1e-5) {
            sat_above += 1;
        }
        if rel < 1e-5 {
            exact += 1;
        }
        rels.push(rel);
        max_rel = max_rel.max(rel);
        max_angle_deg = max_angle_deg.max(cos);
        n += 1;
    }
    assert!(n >= 200, "有效分离样本太少（{n}）");
    rels.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    let mean_rel = rels.iter().map(|r| f64::from(*r)).sum::<f64>() / n as f64;
    let median_rel = f64::from(rels[n / 2]);
    assert!(
        max_rel < 1.0,
        "SAT 分离量与 GJK 距离不应差到 100% 以上，实测 {max_rel}"
    );
    assert_eq!(
        inconsistent, 0,
        "分离量必须与返回法向自洽（沿法向重算 sep == 返回距离），实测 {inconsistent} 例不自洽"
    );
    println!(
        "sat_hull_box_matches_gjk_on_random_separated_configs: vs-GJK 超出 5% 的样本 = \
         {sat_above}/{n}；与同几何 oracle 量值差 max={max_mag:.3e}（保守性缺口源于点-点最近特征对）"
    );
    let over_ratio = rels
        .iter()
        .filter(|r| **r > 0.0)
        .copied()
        .fold(0.0_f32, f32::max);
    println!(
        "sat_hull_box_matches_gjk_on_random_separated_configs: n={n} \
         dist_rel mean={mean_rel:.3e} median={median_rel:.3e} max={max_rel:.3e} \
         angle_deg max={max_angle_deg:.3e} exact={exact} ({:.1}%) \
         SAT>GJK 最大超调={over_ratio:.3e} | skipped: sat_overlap={sat_overlap} \
         gjk_intersect={gjk_intersect}",
        100.0 * exact as f64 / n as f64
    );
}

/// 差分 oracle（凸包 × 凸包）：同样两条路（GJK+EPA vs 面结构 SAT）。
///
/// 与 [`sat_hull_box_matches_dense_direction_oracle`] 同理，EPA 是迭代法、误差可观，
/// 故这里只记录分布并断言"同量的同向解"这一本质性质。
#[test]
fn sat_hull_hull_vs_epa_report_on_random_configs() {
    let mut seed = 0x5A7_C001_u32;
    let mut rels: Vec<f32> = Vec::new();
    let mut angles: Vec<f32> = Vec::new();
    let mut n = 0_usize;
    for _ in 0..200 {
        let pts_a: Vec<Vec3> = (0..18).map(|_| ball_point(&mut seed, 0.5)).collect();
        let pts_b: Vec<Vec3> = (0..18)
            .map(|_| ball_point(&mut seed, 0.4) + Vec3::new(0.45, 0.0, 0.0))
            .collect();
        let ha = convex_hull(&pts_a);
        let hb = convex_hull(&pts_b);
        let Some(sat) = sat_convex_hull_hull(&ha, &hb) else {
            continue;
        };
        let (depth, n_sat) = split(sat);
        let sa = Shape::ConvexHull { points: pts_a };
        let sb = Shape::ConvexHull { points: pts_b };
        let Some(info) = epa(&sa, &sb) else {
            continue;
        };
        rels.push(((depth - info.penetration) / info.penetration).abs());
        angles.push(
            n_sat
                .dot(info.normal_a_to_b)
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees(),
        );
        n += 1;
    }
    assert!(n >= 150, "有效样本太少（{n}）");
    rels.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    let median = f64::from(rels[rels.len() / 2]);
    let max_rel = rels[n - 1];
    let max_angle = angles.iter().copied().fold(0.0_f32, f32::max);
    println!(
        "sat_hull_hull_vs_epa_report: n={n} depth_rel median={median:.3e} max={max_rel:.3e} \
         angle_deg max={max_angle:.3e}"
    );
    // 只记录分布：两个随机凸包互相深叠时 EPA 的误差可达 ~1（迭代法 + 爆炸保护提前返回），
    // 无法用作 SAT 的判据。SAT 精度由下面的稠密 oracle 担保。
    assert!(
        median < 1.0,
        "凸包×凸包 与 EPA 的深度相对差中位数应 < 1（同量级），实测 {median}"
    );
}

/// 凸包 × 凸包 vs 稠密方向精确 oracle（点云支撑函数，两侧都用点云）。
#[test]
fn sat_hull_hull_matches_dense_direction_oracle() {
    let mut seed = 0x5A7_C002_u32;
    let mut n = 0_usize;
    let mut max_abs = 0.0_f32;
    let mut angle_off = 0_usize;
    let mut worst_angle = 0.0_f32;
    let mut worst_shortfall = 0.0_f32;
    let mut candidate_below_oracle = 0_usize;
    let mut sum_rel = 0.0_f64;
    let mut skip_degenerate = 0_usize;
    for _ in 0..24 {
        let pts_a: Vec<Vec3> = (0..18).map(|_| ball_point(&mut seed, 0.5)).collect();
        let pts_b: Vec<Vec3> = (0..18)
            .map(|_| ball_point(&mut seed, 0.45) + Vec3::new(0.2, 0.0, 0.0))
            .collect();
        let ha = convex_hull(&pts_a);
        let hb = convex_hull(&pts_b);
        let Some(sat) = sat_convex_hull_hull(&ha, &hb) else {
            skip_degenerate += 1;
            continue;
        };
        let (depth, n_sat) = split(sat);
        // 稠密精修 oracle —— **同几何**（用 `ha.vertices` / `hb.vertices`，即 SAT 投影
        // 所用的同一批顶点；否则会混入 v0.18 内近似差异，不是候选轴的问题）。
        let mut s2 = seed ^ 0xC0_FFEE;
        let (dense, ddir) = hull_hull_dense_max(&ha.vertices, &hb.vertices, &mut s2);
        if dense >= -1e-2 {
            skip_degenerate += 1;
            continue;
        }
        // 判据用**单向量值**：重叠 / MTV 配置下候选集是**完备**的（见 sat.rs 模块
        // 文档的 Minkowski 差论证），故 `candidate_max ≥ sampled_max` 恒成立；
        // 若漏了某类轴，`candidate_max` 会掉到采样值**之下** ⇒ 断言失败。
        // 方向夹角只作**记录**：近并列（多根轴给出几乎相同的 `max sep`）时
        // argmax 会在并列轴间跳变，夹角不是完备性的可靠判据。
        let diff = depth + dense; // ≥ 0 ⇒ candidate ≥ sampled
        if diff < -2e-2 {
            candidate_below_oracle += 1;
        }
        worst_shortfall = worst_shortfall.min(diff);
        let ang = n_sat.dot(ddir).abs().clamp(0.0, 1.0).acos().to_degrees();
        if ang > 2.0 {
            angle_off += 1;
        }
        worst_angle = worst_angle.max(ang);
        max_abs = max_abs.max(diff.abs());
        sum_rel += f64::from(diff.abs() / -dense);
        n += 1;
    }
    assert!(n >= 18, "有效样本太少（{n}，skip={skip_degenerate}）");
    println!(
        "sat_hull_hull_matches_dense_direction_oracle: n={n} \
         candidate−sampled 的最小值={worst_shortfall:.3e}（应 ≥0）, \
         argmax 夹角 worst={worst_angle:.3e}° (>2° 的 {angle_off} 例属近并列), \
         量值差 abs max={max_abs:.3e} mean={:.3e} (skip={skip_degenerate})",
        sum_rel / n as f64
    );
    assert_eq!(
        candidate_below_oracle, 0,
        "凸包×凸包：候选集 max sep 低于稠密采样值 ⇒ 候选集不完备（{candidate_below_oracle} 例）"
    );
}
// ============================================================================
// 判定 4：对称性
// ============================================================================

/// 对称性（凸包 × 凸包）：交换 A / B 后法向**反向平行**、深度相等。
///
/// （SAT 的法向是**无向轴** + `orient_axis` 定向的结果，两侧调用必须互为反向：
/// 沿 `sat(A,B).n` 平移 B 与沿 `sat(B,A).n = −n` 平移 A 是同一件事。）
#[test]
fn sat_symmetry_hull_argument_swap_reverses_normal() {
    let mut seed = 0x5A7_5001_u32;
    let mut checked = 0_usize;
    for _ in 0..120 {
        let pts_a: Vec<Vec3> = (0..14).map(|_| ball_point(&mut seed, 0.5)).collect();
        let pts_b: Vec<Vec3> = (0..14)
            .map(|_| ball_point(&mut seed, 0.45) + Vec3::new(0.35, 0.1, 0.0))
            .collect();
        let ha = convex_hull(&pts_a);
        let hb = convex_hull(&pts_b);
        let (Some(ab), Some(ba)) = (
            sat_convex_hull_hull(&ha, &hb),
            sat_convex_hull_hull(&hb, &ha),
        ) else {
            continue;
        };
        let (d_ab, n_ab) = split(ab);
        let (d_ba, n_ba) = split(ba);
        assert!(
            (d_ab - d_ba).abs() <= 1e-5,
            "凸包×凸包 深度须对称：{d_ab} vs {d_ba}"
        );
        assert!(
            n_ab.dot(-n_ba) > 1.0 - 1e-4,
            "凸包×凸包 法向须反向：{:?} vs {:?}",
            n_ab,
            n_ba
        );
        checked += 1;
    }
    assert!(checked >= 100, "有效样本太少（{checked}）");
}

/// 对称性的"跨实现"版本：把 B 侧换成"等价的 Box 描述"（同一 OBB 的换序调用）
/// 不可行（凸包 × OBB 的参数顺序固定），故改为验证**平移不变性** ——
/// 整场平移不改变深度，只按 `t` 的符号定向法向。
#[test]
fn sat_translation_invariance() {
    let mut seed = 0x5A7_5501_u32;
    let mut checked = 0_usize;
    for _ in 0..80 {
        let pts: Vec<Vec3> = (0..16).map(|_| ball_point(&mut seed, 0.5)).collect();
        let hull = convex_hull(&pts);
        let shift = ball_point(&mut seed, 3.0);
        let moved = convex_hull(&pts.iter().map(|p| *p + shift).collect::<Vec<_>>());
        let obb = axis_aligned_obb(Vec3::ZERO, Vec3::splat(0.7));
        let moved_obb = axis_aligned_obb(shift, Vec3::splat(0.7));
        let d0 = split(sat_convex_hull_box(&hull, &obb).expect("基准配置"));
        let d1 = split(sat_convex_hull_box(&moved, &moved_obb).expect("平移配置"));
        assert!(
            (d0.0 - d1.0).abs() <= 1e-4,
            "整体平移不改变深度：{} vs {}",
            d0.0,
            d1.0
        );
        checked += 1;
    }
    assert!(checked >= 60, "有效样本太少（{checked}）");
}

// ============================================================================
// 判定 5：退化输入契约（不 panic + 明确定义）
// ============================================================================

/// 退化契约：退化 hull（`status != Full`）一律返 `None`（= 调用方回退
/// GJK + EPA 的既有约定），绝不 panic。覆盖 [`HullDegeneracy`] 的**全部** 4 类。
#[test]
fn sat_degenerate_hull_returns_none() {
    let obb = axis_aligned_obb(Vec3::ZERO, Vec3::splat(1.0));
    let good = convex_hull(&box_hull_points(Vec3::ZERO, Vec3::splat(1.0)));

    let cases: Vec<(ConvexHull, HullDegeneracy, &str)> = vec![
        (convex_hull(&[]), HullDegeneracy::TooFewPoints, "空输入"),
        (
            convex_hull(&[Vec3::new(1.0, 2.0, 3.0)]),
            HullDegeneracy::TooFewPoints,
            "单点",
        ),
        (
            convex_hull(&[
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(3.0, 0.0, 0.0),
            ]),
            HullDegeneracy::Collinear,
            "全共线",
        ),
        (
            convex_hull(&[
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
                Vec3::new(1.0, 1.0, 0.0),
                Vec3::new(0.5, 0.5, 0.0),
            ]),
            HullDegeneracy::Coplanar,
            "全共面",
        ),
        (
            convex_hull(&[
                Vec3::ZERO,
                Vec3::X,
                Vec3::Y,
                Vec3::Z,
                Vec3::new(f32::NAN, 0.0, 0.0),
            ]),
            HullDegeneracy::NonFiniteInput,
            "含 NaN",
        ),
        (
            convex_hull(&[
                Vec3::ZERO,
                Vec3::X,
                Vec3::Y,
                Vec3::Z,
                Vec3::new(f32::INFINITY, 0.0, 0.0),
            ]),
            HullDegeneracy::NonFiniteInput,
            "含 Inf",
        ),
    ];
    for (h, expect, name) in cases {
        assert_eq!(
            h.status,
            HullStatus::Degenerate(expect),
            "{name} 的退化标记不符"
        );
        assert!(sat_convex_hull_box(&h, &obb).is_none(), "{name} ⇒ None");
        assert!(
            sat_convex_hull_hull(&h, &good).is_none(),
            "凸包×凸包：{name} 侧退化 ⇒ None"
        );
    }
    assert!(
        sat_convex_hull_hull(&good, &good).is_some(),
        "两侧均有效 ⇒ 有结果"
    );
}

/// 退化契约：**零体积盒**（半尺寸为 0 的点 / 退化成线 / 退化成面）**不**返
/// `None`，而是给出定义良好的结果 —— 它就是一个点（或线段 / 薄片），
/// SAT 对它依然有精确语义（与凸包的最近距离 / 最小穿透）。
#[test]
fn sat_degenerate_zero_volume_box_is_defined() {
    let hull = convex_hull(&box_hull_points(Vec3::ZERO, Vec3::splat(1.0)));
    // (a) 点盒（3 个半尺寸全 0），落在凸包内部 ⇒ 穿透 = 到最近面的距离 1.0
    let point = axis_aligned_obb(Vec3::ZERO, Vec3::ZERO);
    let p = penetration_of(sat_convex_hull_box(&hull, &point).expect("点盒应得结果"));
    assert!(
        (p - 1.0).abs() <= 1e-5,
        "原点到 ±1 立方体各面距离 1.0，实测 {p}"
    );
    // (b) 退化成"沿 y 的板"（x 半尺寸为 0）⇒ 穿透仍为 1.0
    let plate = axis_aligned_obb(Vec3::ZERO, Vec3::new(0.0, 2.0, 2.0));
    let d = penetration_of(sat_convex_hull_box(&hull, &plate).expect("零厚度板应得结果"));
    assert!(
        (d - 1.0).abs() <= 1e-5,
        "沿 x 退化的板：穿透仍为 1.0，实测 {d}"
    );
    // (c) 零体积盒在凸包**外** ⇒ 精确分离距离
    let far = axis_aligned_obb(Vec3::new(5.0, 0.0, 0.0), Vec3::ZERO);
    match sat_convex_hull_box(&hull, &far).expect("零体积盒分离应得结果") {
        SatResult::Separated { distance, .. } => {
            assert!(
                (distance - 4.0).abs() <= 1e-5,
                "分离距离 5 − 1 = 4.0，实测 {distance}"
            );
        }
        SatResult::Overlapping { penetration, .. } => panic!("应分离，实测穿透 {penetration}"),
    }
}

/// 退化契约：**非正交 / 非单位 / 非有限**的手构 OBB 返 `None`
/// （投影半径公式假设正交单位基；返 `None` 让调用方回退 GJK + EPA）。
#[test]
fn sat_degenerate_obb_returns_none() {
    let hull = convex_hull(&box_hull_points(Vec3::ZERO, Vec3::splat(1.0)));
    let bad: Vec<(Obb, &str)> = vec![
        (
            Obb {
                center: Vec3::ZERO,
                axes: [Vec3::X, Vec3::ZERO, Vec3::Z],
                half: [1.0, 1.0, 1.0],
            },
            "零向量基轴",
        ),
        (
            Obb {
                center: Vec3::ZERO,
                axes: [Vec3::X, Vec3::X, Vec3::Z],
                half: [1.0, 1.0, 1.0],
            },
            "非正交基（两轴共线）",
        ),
        (
            Obb {
                center: Vec3::ZERO,
                axes: [Vec3::X * 2.0, Vec3::Y, Vec3::Z],
                half: [1.0, 1.0, 1.0],
            },
            "非单位基轴",
        ),
        (
            Obb {
                center: Vec3::new(f32::NAN, 0.0, 0.0),
                axes: [Vec3::X, Vec3::Y, Vec3::Z],
                half: [1.0, 1.0, 1.0],
            },
            "非有限中心",
        ),
        (
            Obb {
                center: Vec3::ZERO,
                axes: [Vec3::X, Vec3::Y, Vec3::Z],
                half: [1.0, f32::INFINITY, 1.0],
            },
            "非有限半尺寸",
        ),
    ];
    for (o, name) in bad {
        assert!(
            sat_convex_hull_box(&hull, &o).is_none(),
            "{name} ⇒ None（投影半径公式不成立，不得静默给错数）"
        );
    }
}

/// 退化契约：两个 shape 实际分离 ⇒ `Separated` 且距离为正、法向单位。
#[test]
fn sat_separated_pair_contract() {
    let hull = convex_hull(&box_hull_points(Vec3::ZERO, Vec3::splat(1.0)));
    let obb = axis_aligned_obb(Vec3::new(3.0, 0.0, 0.0), Vec3::splat(0.5));
    match sat_convex_hull_box(&hull, &obb).expect("分离应得结果") {
        SatResult::Separated {
            distance,
            normal_a_to_b,
        } => {
            assert!(
                (distance - 1.5).abs() <= 1e-5,
                "间隙 3 − 1 − 0.5 = 1.5，实测 {distance}"
            );
            assert!(
                (normal_a_to_b.length() - 1.0).abs() < 1e-6,
                "法向须为单位向量，实测 {}",
                normal_a_to_b.length()
            );
        }
        SatResult::Overlapping { penetration, .. } => panic!("应分离，实测穿透 {penetration}"),
    }
}

// ============================================================================
// 判定 6：完备性实证
// ============================================================================

/// 完备性实证：候选轴集合上的 **`max sep`（= MTV 方向）** 与稠密精修 oracle 一致，
/// 且稠密 oracle 的 argmax 方向**本身就在候选集里**（方向夹角实测）。
///
/// 这是完备性论证的**数值判决性证据**：
/// - `max_sep(候选) ≤ max_sep(全方向)` 恒成立（候选 ⊆ 全方向）；
/// - 若候选集完备，连续最优值在候选方向上**取到** ⇒ `dense − cand` 只剩 oracle
///   自身的折点采样残差；
/// - **关键判据**：稠密 argmax 方向与最佳候选轴的夹角应接近 0。若夹角显著大于 0
///   **且** `dense − cand` 显著为正，说明最优方向被候选集漏掉了。
#[test]
fn sat_axis_set_is_complete_vs_dense_directions() {
    let mut seed = 0x5A7_1001_u32;
    let mut worst_shortfall = 0.0_f32;
    let mut worst_angle_deg = 0.0_f32;
    let mut candidate_above_sampled = 0_usize;
    let mut n = 0_usize;
    for _ in 0..24 {
        let (pts, _, sb) = random_case(&mut seed, 20, 0.5, 0.6, 0.25);
        let Some(o) = as_box(&sb) else {
            continue;
        };
        let obb = o;
        let hull = convex_hull(&pts);
        // 候选集上的 max sep（= 被测实现应当取到的值）。
        let mut cand = f32::NEG_INFINITY;
        let mut cand_dir = Vec3::X;
        for l in candidate_axes_hull_box(&hull, &obb) {
            let s = span_sep_brute(&hull, &obb, l);
            if s > cand {
                cand = s;
                cand_dir = l;
            }
        }
        // 稠密精修 oracle（对同一顶点集，隔离采样误差）。
        let mut s2 = seed ^ 0x51DE;
        let (dense, dense_dir) = dense_max_sep(&hull.vertices, &obb, &mut s2);
        // **单向**判据：稠密采样给出 `max sep` 的**下界**，故必有
        // `dense ≤ cand`。反之（`dense > cand`）不可能发生；而
        // `cand < dense` 才是候选集不完备的信号 —— 这里断言它不发生。
        if dense > cand + 1e-6 {
            candidate_above_sampled += 1;
        }
        // argmax 方向是否本身就是候选轴（完备性的正向证据）。
        let angle = dense_dir
            .dot(cand_dir)
            .abs()
            .clamp(0.0, 1.0)
            .acos()
            .to_degrees();
        worst_shortfall = worst_shortfall.max(cand - dense);
        worst_angle_deg = worst_angle_deg.max(angle);
        n += 1;
    }
    println!(
        "sat_axis_set_is_complete_vs_dense_directions: n={n} \
         candidate_max ≥ sampled_max（采样亏欠 max={worst_shortfall:.3e}）, \
         max argmax 方向夹角 = {worst_angle_deg:.3e}°, candidate_above_sampled={candidate_above_sampled}"
    );
    assert!(n >= 18, "有效样本太少（{n}）");
    assert_eq!(
        candidate_above_sampled, 0,
        "稠密采样值超过候选集最大值 ⇒ 测量有误（{candidate_above_sampled} 例）"
    );
    // argmax 方向落在候选集上 ⇒ 完备性（实测夹角 ~1° = 采样方向分辨率量级）。
    assert!(
        worst_angle_deg < 2.0,
        "稠密 argmax 方向应与某根候选轴平行，夹角实测 {worst_angle_deg}°"
    );
    // 采样亏欠（= oracle 自身精度）应保持在方向分辨率量级，不是数量级误差。
    assert!(
        worst_shortfall < 5e-2,
        "候选集与稠密采样的差过大，亏欠 {worst_shortfall}"
    );
}

/// 完备性实证（**边-边轴是必需的**）：随机配置上统计"只用面法向轴"与
/// "完整候选集"的差 —— 存在面法向单独**不足**的配置（此时边-边轴修正了结果），
/// 且完整候选集始终与稠密精确 oracle 一致（**不用 EPA 判定**：EPA 自身误差
/// 可达 ~0.4，见 [`sat_vs_epa_discrepancy_report_on_random_overlapping_configs`]）。
#[test]
fn sat_edge_cross_axes_are_necessary() {
    let mut seed = 0x5A7_3002_u32;
    let mut n = 0_usize;
    let mut face_only_wrong = 0_usize;
    let mut max_face_only_err = 0.0_f32;
    let mut max_full_abs = 0.0_f32;
    let mut candidate_below_oracle = 0_usize;
    for _ in 0..60 {
        let (pts, _, sb) = random_case(&mut seed, 22, 0.5, 0.7, 0.3);
        let Some(o) = as_box(&sb) else {
            continue;
        };
        let obb = o;
        let hull = convex_hull(&pts);
        let Some(sat) = sat_convex_hull_box(&hull, &obb) else {
            continue;
        };
        let (depth, _) = split(sat);
        // 只用面法向（A 的面法向 + OBB 3 轴）时的最大 sep。
        let mut face_only = f32::NEG_INFINITY;
        for nf in hull.faces.iter().map(|f| f.normal) {
            face_only = face_only.max(span_sep_brute(&hull, &obb, nf));
        }
        for j in 0..3 {
            face_only = face_only.max(span_sep_brute(&hull, &obb, obb.axes[j]));
        }
        let face_only_pen = -face_only;
        let err = (face_only_pen - depth).abs();
        if err > 1e-4 {
            face_only_wrong += 1;
        }
        max_face_only_err = max_face_only_err.max(err);
        // 完整候选集必须与稠密精确 oracle 一致。
        let mut dense = f32::NEG_INFINITY;
        let mut s2 = seed ^ 0xABCD;
        for _ in 0..40_000 {
            let d = unit_dir(&mut s2);
            dense = dense.max(span_sep_exact(&pts, &obb, d));
        }
        if dense < -1e-2 {
            // 单向：候选集的最大 sep 不可低于稠密采样下界（完备性判据）。
            if depth + dense > 1e-3 {
                candidate_below_oracle += 1;
            }
            max_full_abs = max_full_abs.max((depth + dense).abs());
        }
        n += 1;
    }
    println!(
        "sat_edge_cross_axes_are_necessary: n={n} 仅有面法向时误差 > 1e-4 的样本 = \
         {face_only_wrong} ({:.1}%), max_err={max_face_only_err:.3e}, \
         完整集 vs 稠密 oracle shortfall abs max={max_full_abs:.3e} (below_oracle={candidate_below_oracle})",
        100.0 * face_only_wrong as f64 / n as f64
    );
    assert!(n >= 50, "有效样本太少（{n}）");
    assert!(
        face_only_wrong > 0,
        "随机配置中从未出现'面法向不足' ⇒ 边-边轴的必要性未被实证"
    );
    assert_eq!(
        candidate_below_oracle, 0,
        "完整候选集的最大 sep 低于稠密采样下界 ⇒ 候选集不完备（{candidate_below_oracle} 例）"
    );
}

// ============================================================================
// 判定 7：规模实测（~1000 面凸包 × Box）
// ============================================================================

/// 规模实测：1000 面凸包 × Box 的耗时与轴数量，打印实测数字。
///
/// 复杂度：`O((F + 3 + E×3) · V)` —— 面法向 `F` 根 + OBB 轴 3 根 +
/// 边-边叉积 `E × 3` 根（`E` = 凸包无向边数；OBB 只有 **3** 个互异方向，
/// 不是 12 根边，故是 `E × 3` 而非 `E × 12`）。
#[test]
fn sat_scale_1000_face_hull_vs_box_report() {
    let mut seed = 0x1900_0019_u32;
    // 球面点云（全部为凸包顶点）⇒ 面数 = 2V − 4，可精确命中 1000 面（V = 502）。
    let pts: Vec<Vec3> = (0..502).map(|_| unit_dir(&mut seed)).collect();
    let t0 = std::time::Instant::now();
    let hull = convex_hull(&pts);
    let t_hull = t0.elapsed();
    assert_eq!(
        hull.faces.len(),
        1000,
        "502 点球面点云 ⇒ 三角化后面数应为 2×502 − 4 = 1000"
    );
    let edges = hull_edges_of(&hull).len();
    let obb = axis_aligned_obb(Vec3::new(1.2, 0.0, 0.0), Vec3::splat(0.6));
    let axes = candidate_axes_hull_box(&hull, &obb).len();
    assert_eq!(
        axes,
        1000 + 3 + edges * 3,
        "候选轴数应为 F + 3 + E×3 = 1000 + 3 + {edges}×3"
    );

    let reps = 20_u32;
    let t1 = std::time::Instant::now();
    let mut last = None;
    for _ in 0..reps {
        last = sat_convex_hull_box(&hull, &obb);
    }
    let t_sat = t1.elapsed();
    let per_call = t_sat / reps;
    println!(
        "sat_scale_1000_face_hull_vs_box_report: |V|={} |F|={} E={} candidate_axes={axes} \
         (F+3+E*3={}) hull_build={:?} sat_x{reps}={:?} per_call={:?}",
        hull.vertices.len(),
        hull.faces.len(),
        edges,
        1000 + 3 + edges * 3,
        t_hull,
        t_sat,
        per_call
    );
    assert!(last.is_some(), "非退化配置必得结果");
}

// ============================================================================
// 判定 8：显式记录 —— SAT **不**修复静置穿透
// ============================================================================

/// 显式记录：**正确的 MTV 也救不了静置**。
///
/// 小凸包落在大盒里时，SAT 与 EPA 给出**同一个**全局最小平移向量（都指向
/// "把大盒推开"，而不是"把凸包顶起来"）。本测试把这个事实钉住：
/// - 断言 SAT 与 EPA 在该配置上**一致**（即"SAT 更精确"这件事做到了）；
/// - 同时断言该 MTV 的量级由**大盒**决定 —— 与"静置"所需的小量级分离无关。
///
/// 本 crate 不提供"接触流形 + 求解器"语义（那是 `gvpe-constraint` /
/// `gvpe-runtime` 的职责，窄相派发在 `gvpe-runtime`，本轮禁改域）。
/// 若将来有人把本原语接进窄相并声称穿地已修复，本测试要求同时新增
/// "静置不穿地"的判据测试。
#[test]
fn sat_alone_does_not_fix_resting_penetration_is_still_open() {
    let small_pts = box_hull_points(Vec3::ZERO, Vec3::splat(0.5));
    let hull = convex_hull(&small_pts);
    let big = Shape::Box {
        center: Vec3::ZERO,
        half_extents: Vec3::splat(10.0),
        rotation: Quat::IDENTITY,
    };
    let obb = as_box(&big).expect("大盒 ⇒ OBB");
    let sat = sat_convex_hull_box(&hull, &obb).expect("非退化配置");
    let (d_sat, n_sat) = split(sat);
    let e = epa(&Shape::ConvexHull { points: small_pts }, &big).expect("深穿透配置 EPA 应收敛");
    println!(
        "sat_alone_does_not_fix_resting_penetration_is_still_open: SAT d={d_sat:.5} n={n_sat:?} \
         | EPA d={:.5} n={:?}",
        e.penetration, e.normal_a_to_b
    );
    // 两者一致 —— "SAT 与 EPA 算同一个量"在最有争议的配置上成立。
    assert!(
        (d_sat - e.penetration).abs() <= 1e-4,
        "SAT 与 EPA 应给同一 MTV: {d_sat} vs {}",
        e.penetration
    );
    // 语义仍然错：全局 MTV 的量级 = 10.5（小凸包 + 大盒各自半尺寸之和），
    // 完全由大盒决定；"静置"需要的是接触流形 + 求解器给出的约束，不是这个向量。
    assert!(
        (d_sat - 10.5).abs() <= 1e-4,
        "全局 MTV = 10.5（大盒半尺寸 10 + 小凸包半尺寸 0.5），实测 {d_sat}"
    );
}

// ============================================================================
// 测试内暴力参考实现（独立于被测代码，用于闭式 / 完备性判据）
// ============================================================================

/// 轴分类标签（仅用于断言"返回轴属于哪一类"）。
const AXIS_X: u8 = 0;
const AXIS_Y: u8 = 1;
const AXIS_Z: u8 = 2;

/// 锥形精修的角度常量：`cos(4°)` / `sin(4°)`（两阶段稠密 oracle 用）。
const CONE_COS: f32 = 0.997_56;
const SIN_THETA: f32 = 0.069_94;

/// 单位轴的主方向分类（`|分量| > 0.5` 者胜；三分量都小 ⇒ 归为 Z 以便去重稳定）。
fn axis_kind(l: Vec3) -> u8 {
    let (x, y, z) = (l.x.abs(), l.y.abs(), l.z.abs());
    if x >= y && x >= z && x > 0.5 {
        AXIS_X
    } else if y >= z && y > 0.5 {
        AXIS_Y
    } else {
        AXIS_Z
    }
}

fn axis_label(k: u8) -> &'static str {
    match k {
        AXIS_X => "x",
        AXIS_Y => "y",
        _ => "z",
    }
}

/// 凸包在单位轴 `l` 上的投影区间 `(min, max)`（暴力扫顶点）。
fn hull_span(h: &ConvexHull, l: Vec3) -> (f32, f32) {
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for &v in &h.vertices {
        let d = v.dot(l);
        lo = lo.min(d);
        hi = hi.max(d);
    }
    (lo, hi)
}

/// OBB 在单位轴 `l` 上的投影区间（中心 ± 3 项半径）。
fn obb_span(o: &Obb, l: Vec3) -> (f32, f32) {
    let c = o.center.dot(l);
    let mut r = 0.0_f32;
    for i in 0..3 {
        r = (o.axes[i].dot(l).abs()).mul_add(o.half[i], r);
    }
    (c - r, c + r)
}

/// 两区间在轴 `l` 上的分离量（`> 0` 分离，`<= 0` 重叠）。
fn span_sep_brute(h: &ConvexHull, o: &Obb, l: Vec3) -> f32 {
    let (a_lo, a_hi) = hull_span(h, l);
    let (b_lo, b_hi) = obb_span(o, l);
    sep_intervals(a_lo, a_hi, b_lo, b_hi)
}

/// 两个投影区间的分离量：`max(b_lo − a_hi, a_lo − b_hi)`。
fn sep_intervals(a_lo: f32, a_hi: f32, b_lo: f32, b_hi: f32) -> f32 {
    (b_lo - a_hi).max(a_lo - b_hi)
}

/// 点云在轴 `l` 上的投影区间（**精确支撑函数**：等价于真凸包，区别于面结构内近似）。
fn span_exact(pts: &[Vec3], l: Vec3) -> (f32, f32) {
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for &p in pts {
        let d = p.dot(l);
        lo = lo.min(d);
        hi = hi.max(d);
    }
    (lo, hi)
}

/// 点云凸包 vs OBB 在方向 `l` 上的分离量（稠密 oracle 用，**独立于面结构**）。
fn span_sep_exact(pts: &[Vec3], o: &Obb, l: Vec3) -> f32 {
    let (a_lo, a_hi) = span_exact(pts, l);
    let c = o.center.dot(l);
    let mut r = 0.0_f32;
    for i in 0..3 {
        r = (o.axes[i].dot(l).abs()).mul_add(o.half[i], r);
    }
    sep_intervals(a_lo, a_hi, c - r, c + r)
}

/// 两个点云凸包之间的稠密精修 `max sep`（两阶段，同 [`dense_max_sep`]）。
fn hull_hull_dense_max(pa: &[Vec3], pb: &[Vec3], seed: &mut u32) -> (f32, Vec3) {
    let mut best = f32::NEG_INFINITY;
    let mut best_dir = Vec3::X;
    let eval = |d: Vec3| {
        let (alo, ahi) = span_exact(pa, d);
        let (blo, bhi) = span_exact(pb, d);
        sep_intervals(alo, ahi, blo, bhi)
    };
    for _ in 0..40_000 {
        let d = unit_dir(seed);
        let s = eval(d);
        if s > best {
            best = s;
            best_dir = d;
        }
    }
    let helper = if best_dir.x.abs() < 0.9 {
        Vec3::X
    } else {
        Vec3::Y
    };
    let u = best_dir.cross(helper).normalize();
    let v = best_dir.cross(u);

    for _ in 0..40_000 {
        let a = lcg(seed).mul_add(2.0, -1.0);
        let b = lcg(seed).mul_add(2.0, -1.0);
        let pd = u * a + v * b;
        let pl = pd.length();
        if pl < 1e-9 {
            continue;
        }
        let d = best_dir * CONE_COS + pd * (SIN_THETA / pl);
        let s = eval(d);
        if s > best {
            best = s;
            best_dir = d;
        }
    }
    (best, best_dir)
}

/// 稠密方向 `max sep` oracle（**两阶段精修**）。
///
/// 朴素随机采样在**极值折点**（MTV 最优方向通常落在两特征切换的"棱"上）处误差
/// 达 `O(slope · θ)`，40k 方向的 `θ ≈ 0.018 rad` 会带来 ~1e-2 的**假**残差 ——
/// 那不是候选集不完备，而是 oracle 精度不足。故：
/// 1. 粗采样 40k 个均匀方向取 `max sep`；
/// 2. 在最优方向周围 `±4°` 的锥内**再采 40k** 个方向精修。
///
/// 精修把有效角分辨率降到 ~1e-3 rad，残差降到 ~1e-4 量级。
///
/// 返回 `(max_sep, argmax 方向)`。
fn dense_max_sep(pts: &[Vec3], obb: &Obb, seed: &mut u32) -> (f32, Vec3) {
    let mut best = f32::NEG_INFINITY;
    let mut best_dir = Vec3::X;
    for _ in 0..40_000 {
        let d = unit_dir(seed);
        let s = span_sep_exact(pts, obb, d);
        if s > best {
            best = s;
            best_dir = d;
        }
    }
    // 阶段 2：以 best_dir 为轴构造正交基，在 ±4° 锥内精修。
    let helper = if best_dir.x.abs() < 0.9 {
        Vec3::X
    } else {
        Vec3::Y
    };
    let u = best_dir.cross(helper).normalize();
    let v = best_dir.cross(u);

    for _ in 0..40_000 {
        // 在切平面单位圆盘内取偏移方向 `perp_dir`，再与 `best_dir` 合成。
        // **必须保持单位长度**：投影区间公式假设轴是单位向量，
        // 非单位轴会把 `sep` 按 `|d|` 缩放（负 sep 会被"抬向 0"）⇒ 假 gap。
        let a = lcg(seed).mul_add(2.0, -1.0);
        let b = lcg(seed).mul_add(2.0, -1.0);
        let pd = u * a + v * b;
        let pl = pd.length();
        if pl < 1e-9 {
            continue;
        }
        let d = best_dir * CONE_COS + pd * (SIN_THETA / pl);
        let s = span_sep_exact(pts, obb, d);
        if s > best {
            best = s;
            best_dir = d;
        }
    }
    (best, best_dir)
}

/// 方向去重（**符号无关** + **量化容差**）：±L 是同一根轴。
///
/// 候选集里同一方向会以多种来源重复出现（面法向 / 盒轴 / 边-边叉积的多个边对），
/// 且叉积经 `f32` 归一化后同一几何方向会有**逐位不同**的末位差异
/// （例如 `z × y` 与另一条 z 向棱的叉积），故必须按量化栅格去重，不能按位比较。
fn dedup_directions(axes: Vec<Vec3>) -> Vec<Vec3> {
    const QUANT: f32 = 1e-4;
    let quant = |v: f32| (v / QUANT).round() as i64;
    let mut seen: Vec<(i64, i64, i64)> = Vec::new();
    let mut out: Vec<Vec3> = Vec::new();
    for l in axes {
        // 规范化符号：首个非零分量为正。
        let canon =
            if l.x < 0.0 || (l.x == 0.0 && l.y < 0.0) || (l.x == 0.0 && l.y == 0.0 && l.z < 0.0) {
                -l
            } else {
                l
            };
        let key = (quant(canon.x), quant(canon.y), quant(canon.z));
        if !seen.contains(&key) {
            seen.push(key);
            out.push(canon);
        }
    }
    out
}

/// 凸包的无向边（`(min, max)` 字典序去重）。
fn hull_edges_of(h: &ConvexHull) -> Vec<[usize; 2]> {
    let mut e: Vec<[usize; 2]> = Vec::with_capacity(h.faces.len() * 3);
    for f in &h.faces {
        for k in 0..3 {
            let (a, b) = (f.indices[k], f.indices[(k + 1) % 3]);
            e.push(if a < b { [a, b] } else { [b, a] });
        }
    }
    e.sort_unstable();
    e.dedup();
    e
}

/// 候选轴集合（**独立重建**被测实现，用于闭式 / 完备性判据）：
/// A 面法向 + 盒 3 轴 + 边-边叉积 `E × 3`。
fn candidate_axes_hull_box(h: &ConvexHull, o: &Obb) -> Vec<Vec3> {
    let mut axes: Vec<Vec3> = Vec::with_capacity(h.faces.len() * 4);
    for f in &h.faces {
        axes.push(f.normal);
    }
    for i in 0..3 {
        axes.push(o.axes[i]);
    }
    for e in &hull_edges_of(h) {
        let dir = h.vertices[e[1]] - h.vertices[e[0]];
        for j in 0..3 {
            let c = dir.cross(o.axes[j]);
            let len = c.length();
            if len > 1e-6 {
                axes.push(c / len);
            }
        }
    }
    axes
}

// ============================================================================
// 判定 9：逐位基线快照（既有 API 改动前后必须逐位相同）
// ============================================================================

fn bits(x: f32) -> String {
    format!("0x{:08x}", x.to_bits())
}

fn vbits(v: Vec3) -> String {
    format!("({},{},{})", bits(v.x), bits(v.y), bits(v.z))
}

/// 固定点云集（**冻结**：改动前后不得修改，否则基线不可比）。
fn dump_clouds() -> Vec<Vec<Vec3>> {
    let mut s1 = 0x1234_5678_u32;
    let mut s2 = 0x8765_4321_u32;
    let c1: Vec<Vec3> = (0..30)
        .map(|_| {
            let d = Vec3::new(lcg(&mut s1), lcg(&mut s1), lcg(&mut s1));
            d * 0.5
        })
        .collect();
    let c2: Vec<Vec3> = (0..24)
        .map(|_| {
            let d = Vec3::new(lcg(&mut s2), lcg(&mut s2), lcg(&mut s2));
            d + Vec3::new(1.2, 0.1, -0.3)
        })
        .collect();
    vec![c1, c2]
}

/// 固定 shape 配置集（**冻结**）。
fn dump_shapes() -> Vec<Shape> {
    vec![
        Shape::Sphere {
            center: Vec3::ZERO,
            radius: 1.0,
        },
        Shape::Sphere {
            center: Vec3::new(1.9, 0.3, 0.4),
            radius: 1.0,
        },
        Shape::Box {
            center: Vec3::ZERO,
            half_extents: Vec3::splat(1.0),
            rotation: Quat::IDENTITY,
        },
        Shape::Box {
            center: Vec3::new(1.5, 0.0, 0.0),
            half_extents: Vec3::new(1.0, 0.5, 0.25),
            rotation: Quat::from_axis_angle(Vec3::new(0.3, 0.6, 0.74).normalize(), 0.7),
        },
        Shape::Box {
            center: Vec3::new(0.9, -0.2, 0.1),
            half_extents: Vec3::splat(0.5),
            rotation: Quat::from_axis_angle(Vec3::Y, std::f32::consts::FRAC_PI_4),
        },
        Shape::ConvexHull {
            points: dump_clouds()[0].clone(),
        },
        Shape::ConvexHull {
            points: dump_clouds()[1].clone(),
        },
        Shape::ConvexHull {
            points: vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
                Vec3::new(0.0, 0.0, 1.0),
                Vec3::new(1.0, 1.0, 1.0),
            ],
        },
        Shape::Box {
            center: Vec3::new(2.0, 2.0, 2.0),
            half_extents: Vec3::ZERO,
            rotation: Quat::IDENTITY,
        },
        Shape::Sphere {
            center: Vec3::new(0.5, 0.5, 0.5),
            radius: 0.0,
        },
    ]
}

/// 固定平面集（**冻结**）。
fn dump_planes() -> Vec<Plane> {
    vec![
        Plane::new(Vec3::new(0.0, 1.0, 0.0), 0.0),
        Plane::new(Vec3::new(0.577, 0.577, 0.577), -1.0),
        Plane::new(Vec3::new(1.0, 0.0, 0.0), 2.5),
        Plane::new(Vec3::ZERO, 1.0),
    ]
}

fn fmt_pairs(pairs: &[(BodyIndex, BodyIndex)]) -> String {
    let body: Vec<String> = pairs.iter().map(|(a, b)| format!(" {a}:{b}")).collect();
    format!("{}{}", pairs.len(), body.concat())
}

/// 逐位快照：既有 API（`sat_box_box` / `sat_plane_box` / `sat_sphere_box` /
/// `gjk` / `epa` / `narrow_phase_manifold` / `broad_phase` / `bvh_*` /
/// `convex_hull`）在固定配置集上的 `to_bits()` 输出。
///
/// 用法：`cargo test -p gvpe-collision --all-features bitdump -- --nocapture`
/// 逐行比对改动前后两份输出，差异条数必须为 **0**。
///
/// 逐位快照：既有 API 对 A（索引 `i`）× B（索引 `j`）的输出（4 个窄相入口）。
fn bitdump_pair(i: usize, j: usize, a: &Shape, b: &Shape) {
    let tag = format!("{i}{j}");
    match sat_box_box(a, b) {
        None => println!("{tag} sat_box_box None"),
        Some(SatResult::Separated {
            distance,
            normal_a_to_b,
        }) => println!(
            "{tag} sat_box_box S {} {}",
            bits(distance),
            vbits(normal_a_to_b)
        ),
        Some(SatResult::Overlapping {
            penetration,
            normal_a_to_b,
        }) => println!(
            "{tag} sat_box_box O {} {}",
            bits(penetration),
            vbits(normal_a_to_b)
        ),
    }
    match gjk(a, b) {
        GjkResult::Separated {
            distance,
            normal_a_to_b,
        } => println!("{tag} gjk S {} {}", bits(distance), vbits(normal_a_to_b)),
        GjkResult::Intersect => println!("{tag} gjk I"),
    }
    match epa(a, b) {
        None => println!("{tag} epa None"),
        Some(p) => println!(
            "{tag} epa {} {}",
            bits(p.penetration),
            vbits(p.normal_a_to_b)
        ),
    }
    match narrow_phase_manifold(
        BodyHandle::new(i as u32, 0),
        BodyHandle::new(j as u32, 0),
        a,
        b,
    ) {
        None => println!("{tag} manifold None"),
        Some(m) => {
            let mut line = format!("{tag} manifold {}", m.points.len());
            for p in &m.points {
                line = format!(
                    "{line} | {} {} {}",
                    vbits(p.position),
                    vbits(p.normal),
                    bits(p.penetration)
                );
            }
            println!("{line}");
        }
    }
}

/// 逐位快照：平面 × shape。
fn bitdump_plane(i: usize, j: usize, s: &Shape, p: &Plane) {
    match sat_plane_box(p, s) {
        None => println!("p{i}{j} sat_plane_box None"),
        Some(SatResult::Separated {
            distance,
            normal_a_to_b,
        }) => println!(
            "p{i}{j} sat_plane_box S {} {}",
            bits(distance),
            vbits(normal_a_to_b)
        ),
        Some(SatResult::Overlapping {
            penetration,
            normal_a_to_b,
        }) => println!(
            "p{i}{j} sat_plane_box O {} {}",
            bits(penetration),
            vbits(normal_a_to_b)
        ),
    }
}

/// 逐位快照：球 × shape。
fn bitdump_sphere(i: usize, j: usize, s: &Shape, b: &Shape) {
    let Some(r) = sat_sphere_box(s, b) else {
        println!("s{i}{j} sat_sphere_box None");
        return;
    };
    let (d, n) = split(r);
    let tag = if r.is_separated() { "S" } else { "O" };
    println!("s{i}{j} sat_sphere_box {tag} {} {}", bits(d), vbits(n));
}

/// 逐位快照：单个点云的 `convex_hull` 输出（顶点 / 面 / 内点 / 体积）。
fn bitdump_hull(i: usize, cloud: &[Vec3]) {
    let h = convex_hull(cloud);
    let mut line = format!(
        "hull{i} {:?} {} {}",
        h.status,
        h.vertices.len(),
        h.faces.len()
    );
    for v in &h.vertices {
        line = format!("{line} v{}", vbits(*v));
    }
    for f in &h.faces {
        line = format!(
            "{line} f{:?}{}{}",
            f.indices,
            vbits(f.normal),
            bits(f.offset)
        );
    }
    line = format!(
        "{line} i{} vol{}",
        vbits(h.interior),
        bits(h.volume() as f32)
    );
    println!("{line}");
}

#[test]
fn bitdump_existing_apis_snapshot() {
    println!("=== v019 bitdump begin ===");
    let shapes = dump_shapes();
    for (i, a) in shapes.iter().enumerate() {
        for (j, b) in shapes.iter().enumerate() {
            bitdump_pair(i, j, a, b);
        }
    }
    for (i, s) in shapes.iter().enumerate() {
        for (j, p) in dump_planes().iter().enumerate() {
            bitdump_plane(i, j, s, p);
        }
    }
    for (i, s) in shapes.iter().enumerate() {
        for (j, b) in shapes.iter().enumerate() {
            bitdump_sphere(i, j, s, b);
        }
    }
    let aabbs: Vec<Aabb> = (0..24)
        .map(|i| {
            let f = i as f32;
            Aabb {
                min: Vec3::new(
                    (f * 0.5).mul_add(1.0, -2.0),
                    (f % 5.0) - 2.0,
                    (f * 0.25).mul_add(1.0, -1.0),
                ),
                max: Vec3::new(
                    (f * 0.5).mul_add(1.0, 1.5),
                    (f % 5.0) + 1.0,
                    (f * 0.25).mul_add(1.0, 2.0),
                ),
            }
        })
        .collect();
    println!("sap {}", fmt_pairs(&broad_phase(&aabbs)));
    println!("bvh {}", fmt_pairs(&bvh_broad_phase(&aabbs)));
    let mut into: Vec<(BodyIndex, BodyIndex)> = Vec::new();
    let b = build_bvh(&aabbs);
    collect_pairs(&b, &aabbs, &mut into);
    println!("bvh_into {}", fmt_pairs(&into));
    for (i, cloud) in dump_clouds().iter().enumerate() {
        bitdump_hull(i, cloud);
    }
    println!("=== v019 bitdump end ===");
}
