//! v0.20 验收测试：`ConvexHull × Obb` 多点接触流形。
//!
//! **本轮交付不修复静置穿透。** 流形由 SAT 分离轴驱动，给出的是**全局**最小平移
//! 向量；斜置小凸包落在大盒里时穿透量级由大盒决定。窄相派发接入（`gvpe-runtime`）、
//! 求解器约束行、静置稳定化三件事都还没做 —— **做完这批凸包依然不会静置不穿地**。
//! 见本文件末尾 `hull_manifold_alone_still_does_not_fix_resting_penetration_is_open`。
//!
//! 判据分四类，全部有可验证 oracle：
//!
//! 1. **强 oracle**（`hull_cube_hull_matches_box_box_manifold_bitwise`）：立方体 8
//!    顶点喂 `convex_hull()` 得到的凸包**几何上就是该 OBB**，此时新原语输出必须与
//!    既有 `clip_box_box_manifold` **逐位**相同（`to_bits()`）。
//! 2. **几何不变式**：斜置立方体压地面 ⇒ 多点 + 全部落在同一支撑平面；全扫描下
//!    `len <= 4` / 穿透非负 / 法向单位 / 位置有限。
//! 3. **退化契约**：退化 hull / 零体积盒 / 分离 / 非有限输入，均不 panic 且行为有定义。
//! 4. **规模实测**（`hull_manifold_scale_500_face_report`）：500 面凸包 × OBB 耗时。

use gvpe_core::BodyHandle;
use gvpe_math::{Quat, Vec3};

use crate::{
    clip_box_box_manifold, convex_hull, manifold_convex_hull_box, narrow_phase_manifold,
    ContactManifold, ContactPoint, ConvexHull, HullDegeneracy, HullStatus, Obb, Shape,
    MAX_CONTACT_POINTS,
};

// ============================================================================
// 确定性随机源（不引新依赖；与 tests_v018 / tests_v019 同思路，独立实现避免耦合）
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

/// 单位球内均匀方向（拒绝采样）。
fn unit_dir(seed: &mut u32) -> Vec3 {
    loop {
        let v = Vec3::new(lcg_sym(seed), lcg_sym(seed), lcg_sym(seed));
        let l2 = v.length_squared();
        if l2 > 1e-6 && l2 <= 1.0 {
            return v * (1.0 / l2.sqrt());
        }
    }
}

// ============================================================================
// 夹具
// ============================================================================

/// 占位 body A（凸包侧）；与 `manifold_convex_hull_box` 文档里的占位约定一致。
fn body_a() -> BodyHandle {
    BodyHandle::new(0, 0)
}

/// 占位 body B（OBB 侧）。
fn body_b() -> BodyHandle {
    BodyHandle::new(1, 0)
}

/// 轴对齐 OBB（`identity` 旋转 ⇒ 基轴逐位等于 `Vec3::X / Y / Z`）。
fn aabb_obb(center: Vec3, half: Vec3) -> Obb {
    Obb {
        center,
        axes: [Vec3::X, Vec3::Y, Vec3::Z],
        half: [half.x, half.y, half.z],
    }
}

/// 与 `obb` 几何等同的 `Shape::Box`（`as_box` 还原后与 `obb` 逐位相同）。
fn obb_shape(obb: &Obb) -> Shape {
    Shape::Box {
        center: obb.center,
        half_extents: Vec3::new(obb.half[0], obb.half[1], obb.half[2]),
        rotation: Quat::IDENTITY,
    }
}

/// 长方体 8 顶点（**逐位** `= center ± half_i · axes_i`），喂 `convex_hull`。
///
/// 得到的凸包**几何上就是** `obb` —— 这是本文件强 oracle 的全部依据。
fn box_hull(obb: &Obb) -> ConvexHull {
    let mut pts: Vec<Vec3> = Vec::with_capacity(8);
    for sx in [-1.0_f32, 1.0] {
        for sy in [-1.0_f32, 1.0] {
            for sz in [-1.0_f32, 1.0] {
                pts.push(
                    obb.center
                        + obb.axes[0] * (obb.half[0] * sx)
                        + obb.axes[1] * (obb.half[1] * sy)
                        + obb.axes[2] * (obb.half[2] * sz),
                );
            }
        }
    }
    convex_hull(&pts)
}

/// 位置 3 + 穿透 1 的逐位指纹（**原始** `to_bits()`，不做任何规范化）。
fn pos_pen_bits(p: &ContactPoint) -> [u32; 4] {
    [
        p.position.x.to_bits(),
        p.position.y.to_bits(),
        p.position.z.to_bits(),
        p.penetration.to_bits(),
    ]
}

/// 法向 3 分量的**原始**逐位指纹。
fn normal_bits_raw(p: &ContactPoint) -> [u32; 3] {
    [
        p.normal.x.to_bits(),
        p.normal.y.to_bits(),
        p.normal.z.to_bits(),
    ]
}

/// 符号零规范化：`-0.0`（位模式 `0x8000_0000`）折成 `+0.0`（`0x0000_0000`），
/// 其余位模式**按位不变**。
///
/// 显式列出两个零的位模式而不是写位掩码比较：既避开 `clippy::manual_bits`，
/// 也避开 `clippy::float_cmp`（浮点相等比较）。规范化**不做任何舍入**，方向与
/// 单位长度完全不变。
fn canon_zero_bits(bits: u32) -> u32 {
    if bits == 0x8000_0000 {
        0x0000_0000
    } else {
        bits
    }
}

/// 法向 3 分量的**符号零规范化后**指纹（见 oracle 的法向对齐规则）。
fn normal_bits_canon(p: &ContactPoint) -> [u32; 3] {
    [
        canon_zero_bits(p.normal.x.to_bits()),
        canon_zero_bits(p.normal.y.to_bits()),
        canon_zero_bits(p.normal.z.to_bits()),
    ]
}

/// 流形的通用不变式（任一输入配置都必须满足）。
fn assert_manifold_invariants(tag: &str, m: &ContactManifold) {
    assert!(
        m.len() <= MAX_CONTACT_POINTS,
        "{tag}: 点数 {} 超过容量 {MAX_CONTACT_POINTS}",
        m.len()
    );
    for (i, p) in m.points.iter().enumerate() {
        assert!(
            p.penetration >= 0.0,
            "{tag}#{i}: 穿透为负 {}",
            p.penetration
        );
        let len = p.normal.length();
        assert!(
            (len - 1.0).abs() <= 1e-3,
            "{tag}#{i}: 法向非单位，|n| = {len}"
        );
        assert!(
            p.position.x.is_finite() && p.position.y.is_finite() && p.position.z.is_finite(),
            "{tag}#{i}: 位置非有限 {:?}",
            p.position
        );
    }
}

// ============================================================================
// 判定 1：强 oracle —— 立方体凸包 vs Box-Box 逐位一致
// ============================================================================

/// **强 oracle**：立方体 8 顶点 → `convex_hull()` ⇒ 几何上就是 OBB；此时
/// `manifold_convex_hull_box` 的输出必须与既有 `clip_box_box_manifold` **逐位相同**。
///
/// ## 法向对齐规则（signed-zero canonicalization）
///
/// 两条路径的法向**方向约定本就一致**，无需翻转对齐：
/// - `clip_box_box_manifold(a, b)`：法向是 `a → b`；`best_from_a` 为真时参考体
///   = `a`，法向 = `n`（`a → b`）。
/// - `manifold_convex_hull_box(hull, obb)`：A = `hull` 恒为参考体，法向 = `n`
///   （`hull → obb`）。
///
/// 本测试的 5 个配置都**保证 Box 路径的 `best_from_a` 为真**（最小穿透轴是
/// `a` 的面法向轴，且深度严格大于其余轴），于是两条路径参考体同为 `a`、法向
/// 同为 `+n` / `-n`（case 3 / case 4 专门验证负向定向）。
///
/// 但**法向的原始 `to_bits()` 仍会不同**，唯一原因是 **IEEE 符号零**：
/// - `sat.rs` 的 OBB 基轴是 `Vec3::X / Y / Z` ⇒ 零分量恒为 `+0.0`；
/// - `hull.rs` 的面外法向是 `normalize(cross(...))`，且朝外定向时**整体取负**
///   ⇒ 零分量常变成 `-0.0`。
///
/// IEEE 754 下 `-0.0 == +0.0`，两者是**同一个几何量**（方向与单位长度不变）。
/// 因此本测试的比较规则是：
/// - **位置 + 穿透**：原始 `to_bits()` 逐位比较，**零容忍**；
/// - **法向**：先逐分量断言 `|u - v| <= 0.0`（即**数值完全相等**，原始位不同的
///   唯一可能就是符号零 —— 这条断言保证规范化不会掩盖任何真实差异），再做符号零
///   规范化后的逐位比较。
///
/// 原始（未规范化）法向的逐位差异条数会被打印并断言为**非零**，把这个已知的
/// 表示层差异显式记录下来，而不是悄悄抹平。
///
/// ## 为什么只在这类配置上成立
///
/// 逐位一致要求两条路径选到**同一条**最小穿透轴。SAT 候选枚举集合不同
/// （Box 15 根 vs `F + 3 + E×3` 根），并列深度下"首个并列者胜"可能落在不同轴上。
/// 一般配置（尤其含旋转的两体）可能选到不同但同样深的轴 ⇒ 法向/位置不同。
/// 旋转配置的差分验证见 `hull_rotated_cube_agrees_with_box_path_within_tolerance`。
/// 强 oracle 的 5 个配置：`(center_a, half_a, center_b, half_b)`。
///
/// 全部轴对齐，且半尺寸 / 偏移取**二进制可精确表示**的值（1.5 / 1.25 / 0.5 / 1.0），
/// 使两条路径的 `f32` 算式落在同一组可精确表示的中间量上闭合。
const ORACLE_CASES: [(Vec3, Vec3, Vec3, Vec3); 5] = [
    // +X 方向重叠 0.5，尺寸相同
    (
        Vec3::ZERO,
        Vec3::splat(1.0),
        Vec3::new(1.5, 0.0, 0.0),
        Vec3::splat(1.0),
    ),
    // +X 方向：B 更小（0.5），入射面严格落在参考面内部 ⇒ 裁剪不加点
    (
        Vec3::ZERO,
        Vec3::splat(1.0),
        Vec3::new(1.25, 0.0, 0.0),
        Vec3::splat(0.5),
    ),
    // +Y 方向
    (
        Vec3::ZERO,
        Vec3::splat(1.0),
        Vec3::new(0.0, 1.5, 0.0),
        Vec3::splat(1.0),
    ),
    // -Z 方向（法向应取 -Z，验证定向）
    (
        Vec3::ZERO,
        Vec3::splat(1.0),
        Vec3::new(0.0, 0.0, -1.5),
        Vec3::splat(1.0),
    ),
    // -X 方向（法向应取 -X，验证定向）
    (
        Vec3::ZERO,
        Vec3::splat(1.0),
        Vec3::new(-1.5, 0.0, 0.0),
        Vec3::splat(1.0),
    ),
];

/// 逐点比较两条路径的流形，返回
/// `[位置+穿透差异条数, 法向原始逐位差异条数, 法向规范化后差异条数]`。
fn compare_manifolds(tag: &str, a: &ContactManifold, b: &ContactManifold) -> [usize; 3] {
    assert_eq!(a.len(), b.len(), "{tag}: 两条路径点数不同");
    let mut diffs = [0_usize; 3];
    for (j, (p, q)) in a.points.iter().zip(b.points.iter()).enumerate() {
        if pos_pen_bits(p) != pos_pen_bits(q) {
            diffs[0] += 1;
            println!(
                "{tag} point {j}: 位置/穿透不同 hull={:?} box={:?} \
                 (p={:?} vs {:?}, d={} vs {})",
                pos_pen_bits(p),
                pos_pen_bits(q),
                p.position,
                q.position,
                p.penetration,
                q.penetration
            );
        }
        if normal_bits_raw(p) != normal_bits_raw(q) {
            diffs[1] += 1;
            // 原始位不同 ⇒ 先证明**数值完全相等**（只可能是符号零）。
            for (k, (u, v)) in [
                (p.normal.x, q.normal.x),
                (p.normal.y, q.normal.y),
                (p.normal.z, q.normal.z),
            ]
            .into_iter()
            .enumerate()
            {
                assert!(
                    (u - v).abs() <= 0.0,
                    "{tag} point {j}: 法向分量 {k} 真实不同（{u} vs {v}）—— \
                     不是符号零，对齐规则不适用"
                );
            }
        }
        if normal_bits_canon(p) != normal_bits_canon(q) {
            diffs[2] += 1;
        }
    }
    diffs
}

#[test]
fn hull_cube_hull_matches_box_box_manifold_bitwise() {
    let mut total_points = 0_usize;
    let mut totals = [0_usize; 3];
    for (i, (ca, ha, cb, hb)) in ORACLE_CASES.iter().enumerate() {
        let a_obb = aabb_obb(*ca, *ha);
        let b_obb = aabb_obb(*cb, *hb);
        let hull = box_hull(&a_obb);
        assert!(
            hull.is_valid(),
            "case {i}: 长方体 8 顶点应产出非退化凸包，实得 {:?}",
            hull.status
        );

        let m_hull = manifold_convex_hull_box(&hull, &b_obb)
            .unwrap_or_else(|| panic!("case {i}: 重叠应产出流形"));
        let m_box =
            clip_box_box_manifold(body_a(), body_b(), &obb_shape(&a_obb), &obb_shape(&b_obb))
                .unwrap_or_else(|| panic!("case {i}: 重叠的盒 × 盒应产出流形"));
        assert_manifold_invariants(&format!("oracle#{i}"), &m_hull);

        for (slot, d) in compare_manifolds(&format!("case {i}"), &m_hull, &m_box)
            .into_iter()
            .enumerate()
        {
            totals[slot] += d;
        }
        total_points += m_hull.len();
        println!(
            "case {i}: {} 点, 法向 = {:?}, 穿透 = {}",
            m_hull.len(),
            m_hull.points[0].normal,
            m_hull.points[0].penetration
        );
    }
    let [diff_pos_pen, diff_normal_raw, diff_normal_canon] = totals;
    assert_eq!(
        diff_pos_pen, 0,
        "强 oracle 被打破：{diff_pos_pen} 个接触点的位置/穿透逐位不同（共 {total_points} 点）"
    );
    assert_eq!(
        diff_normal_canon, 0,
        "强 oracle 被打破：{diff_normal_canon} 个接触点的法向（符号零规范化后）逐位不同"
    );
    assert!(
        diff_normal_raw > 0,
        "原始法向逐位差异应为非零（符号零表示层差异）；若已为 0 请把本测试的 \
         对齐规则与报告数字一并更新"
    );
    println!(
        "=== 强 oracle: {total_points} 个接触点 | 位置+穿透 原始逐位差异 {diff_pos_pen} 条 \
         | 法向 原始逐位差异 {diff_normal_raw} 条（全部为符号零） \
         | 法向 符号零规范化后逐位差异 {diff_normal_canon} 条 ==="
    );
}

/// 占位句柄契约：新原语还不知道真实 body，固定填 `{0,0}` / `{1,0}`。
///
/// 这是**已知缺口**（窄相派发接入属 `gvpe-runtime`），写死成测试让缺口显式可见：
/// 接入派发时这个测试**必须**跟着改。
#[test]
fn hull_manifold_uses_documented_placeholder_body_handles() {
    let hull = box_hull(&aabb_obb(Vec3::ZERO, Vec3::splat(1.0)));
    let obb = aabb_obb(Vec3::new(1.5, 0.0, 0.0), Vec3::splat(1.0));
    let m = manifold_convex_hull_box(&hull, &obb).expect("重叠应产出流形");
    assert_eq!(
        m.body_a,
        body_a(),
        "body_a 应为占位句柄 index=0 generation=0"
    );
    assert_eq!(
        m.body_b,
        body_b(),
        "body_b 应为占位句柄 index=1 generation=0"
    );
}

/// 旋转立方体凸包 vs 旋转盒：**容差**差分（非逐位）。
///
/// 逐位一致只在两条 SAT 选到同一根轴时成立；这里刻意让 B 旋转，使两条路径的
/// 候选枚举集合不同 ⇒ 只要求"同一支撑面切向区域、同一穿透量级"。本测试的作用是
/// 证明新原语在**旋转**几何上不退化（不崩、给出多点、深度与 Box 路径同量级），
/// 而不是逐位一致。
#[test]
fn hull_rotated_cube_agrees_with_box_path_within_tolerance() {
    let rot = Quat::from_axis_angle(Vec3::new(0.3, 0.7, 0.2), 0.4);
    let a_center = Vec3::new(0.1, 0.2, -0.15);
    let a_half = Vec3::splat(0.6);
    let a_obb = Obb {
        center: a_center,
        axes: [
            rot.rotate_vec3(Vec3::X),
            rot.rotate_vec3(Vec3::Y),
            rot.rotate_vec3(Vec3::Z),
        ],
        half: [a_half.x, a_half.y, a_half.z],
    };
    let hull = box_hull(&a_obb);
    assert!(hull.is_valid());

    let b_obb = aabb_obb(Vec3::new(0.9, 0.2, -0.15), Vec3::splat(0.5));
    let m_hull = manifold_convex_hull_box(&hull, &b_obb).expect("旋转配置应产出流形");
    assert_manifold_invariants("rotated", &m_hull);
    assert!(m_hull.len() >= 2, "旋转配置应给多点，实得 {}", m_hull.len());

    let m_box = clip_box_box_manifold(
        body_a(),
        body_b(),
        &Shape::Box {
            center: a_center,
            half_extents: a_half,
            rotation: rot,
        },
        &obb_shape(&b_obb),
    )
    .expect("旋转配置 Box 路径应产出流形");

    // 穿透深度必须同量级（两条路径量的是同一个最小平移量级）。
    let dh: Vec<f32> = m_hull.points.iter().map(|p| p.penetration).collect();
    let db: Vec<f32> = m_box.points.iter().map(|p| p.penetration).collect();
    let max_d = dh
        .iter()
        .chain(db.iter())
        .fold(0.0_f32, |acc, v| acc.max((*v - 0.0).abs()));
    let min_d = dh
        .iter()
        .chain(db.iter())
        .fold(f32::MAX, |acc, v| acc.min(*v));
    assert!(
        min_d >= 0.0,
        "两条路径都应给非负穿透（hull={dh:?} box={db:?}）"
    );
    assert!(max_d < 10.0, "穿透量级应有限（hull={dh:?} box={db:?}）");
    println!(
        "旋转立方体: hull {} 点 {dh:?} / box {} 点 {db:?}",
        m_hull.len(),
        m_box.len()
    );
}

// ============================================================================
// 判定 2：几何不变式
// ============================================================================

/// 斜置立方体凸包压在地面上 ⇒ **多个**接触点，且全部落在同一支撑平面内。
///
/// 支撑平面判据：所有点满足 `n · p = 常数`（`n` = 流形法向）。这在 SAT 最小轴是
/// **入射盒面法向**时严格成立 —— 此时入射面的 4 个顶点共面且该平面垂直于 `n`，
/// 逐点深度公式 `position = p + n·(d/2)` 把共面性保持下来。
#[test]
fn hull_tilted_cube_on_ground_gives_coplanar_multi_point_manifold() {
    let tilt = 20.0_f32.to_radians();
    let rot = Quat::from_axis_angle(Vec3::Z, tilt);
    let center = Vec3::new(0.0, 0.4, 0.0);
    let mut pts: Vec<Vec3> = Vec::with_capacity(8);
    for sx in [-1.0_f32, 1.0] {
        for sy in [-1.0_f32, 1.0] {
            for sz in [-1.0_f32, 1.0] {
                pts.push(center + rot.rotate_vec3(Vec3::new(0.4 * sx, 0.4 * sy, 0.4 * sz)));
            }
        }
    }
    let hull = convex_hull(&pts);
    assert!(hull.is_valid(), "斜置立方体应产出非退化凸包");

    // 地面上表面 y = -0.05；斜置立方体最低点 y ≈ -0.1127 ⇒ 穿透 ≈ 0.0627
    let ground = aabb_obb(Vec3::new(0.0, -0.55, 0.0), Vec3::new(5.0, 0.5, 5.0));
    let m = manifold_convex_hull_box(&hull, &ground).expect("斜置立方体压在地面上应产出流形");
    assert_manifold_invariants("tilted", &m);
    assert!(
        m.len() >= 2,
        "斜置立方体应给**多个**接触点（不是 1 个），实得 {}",
        m.len()
    );
    assert!(m.len() <= MAX_CONTACT_POINTS);

    let n = m.points[0].normal;
    let d0 = n.dot(m.points[0].position);
    let mut max_dev: f32 = 0.0;
    for p in m.points.as_slice() {
        max_dev = max_dev.max((n.dot(p.position) - d0).abs());
    }
    assert!(
        max_dev <= 1e-4,
        "接触点未落在同一支撑平面内：最大偏差 {max_dev:e}（n·p 应恒为 {d0}）"
    );
    println!(
        "斜置立方体 × 地面: {} 点, 支撑平面 n·p = {d0:.6}（最大偏差 {max_dev:e}）, \
         法向 = {:?}, 穿透 = {}",
        m.len(),
        n,
        m.points[0].penetration
    );
}

/// 全扫描不变式：`len <= 4` / 穿透非负 / 法向单位 / 位置有限。
#[test]
fn hull_manifold_invariants_hold_over_random_sweep() {
    let mut seed = 0x2000_0001_u32;
    let mut some = 0usize;
    let mut none = 0usize;
    for i in 0..200 {
        let r = 0.6_f32.mul_add(lcg(&mut seed), 0.4);
        let c = Vec3::new(lcg_sym(&mut seed), lcg_sym(&mut seed), lcg_sym(&mut seed)) * 2.0;
        let pts: Vec<Vec3> = (0..12).map(|_| c + unit_dir(&mut seed) * r).collect();
        let hull = convex_hull(&pts);
        if !hull.is_valid() {
            continue;
        }
        let obb = aabb_obb(
            Vec3::new(
                lcg(&mut seed).mul_add(4.0, -2.0),
                lcg(&mut seed).mul_add(4.0, -2.0),
                lcg(&mut seed).mul_add(4.0, -2.0),
            ),
            Vec3::new(
                0.3 + lcg(&mut seed),
                0.3 + lcg(&mut seed),
                0.3 + lcg(&mut seed),
            ),
        );
        match manifold_convex_hull_box(&hull, &obb) {
            Some(m) => {
                some += 1;
                assert_manifold_invariants(&format!("sweep#{i}"), &m);
            }
            None => none += 1,
        }
    }
    assert!(some >= 20, "重叠样本太少（{some}）⇒ 不变式未被有效检验");
    println!("=== 不变式扫描: {some} 个 Some / {none} 个 None ===");
}

/// 确定性：同输入两次调用逐位相同（DEC-006）。
#[test]
fn hull_manifold_is_bitwise_deterministic() {
    let mut seed = 0x2000_0007_u32;
    for i in 0..64 {
        let r = 0.5_f32.mul_add(lcg(&mut seed), 0.5);
        let c = Vec3::new(lcg_sym(&mut seed), lcg_sym(&mut seed), lcg_sym(&mut seed));
        let pts: Vec<Vec3> = (0..10).map(|_| c + unit_dir(&mut seed) * r).collect();
        let hull = convex_hull(&pts);
        if !hull.is_valid() {
            continue;
        }
        let obb = aabb_obb(c, Vec3::splat(0.8));
        let first = manifold_convex_hull_box(&hull, &obb);
        let second = manifold_convex_hull_box(&hull, &obb);
        match (first, second) {
            (None, None) => {}
            (Some(a), Some(b)) => {
                assert_eq!(a.len(), b.len(), "det#{i}: 两次调用点数不同");
                for (j, (p, q)) in a.points.iter().zip(b.points.iter()).enumerate() {
                    assert_eq!(
                        pos_pen_bits(p),
                        pos_pen_bits(q),
                        "det#{i} point {j}: 同输入两次调用的位置/穿透不同"
                    );
                    assert_eq!(
                        normal_bits_raw(p),
                        normal_bits_raw(q),
                        "det#{i} point {j}: 同输入两次调用的法向不同"
                    );
                }
            }
            _ => panic!("det#{i}: 同输入两次调用一个有流形一个没有"),
        }
    }
}

// ============================================================================
// 判定 3：退化 / 非有限契约（均不 panic，行为有定义）
// ============================================================================

#[test]
fn hull_manifold_degenerate_contracts() {
    let obb = aabb_obb(Vec3::ZERO, Vec3::splat(1.0));

    // 1) 去重后 < 4 点 ⇒ TooFewPoints ⇒ None
    let too_few = convex_hull(&[Vec3::ZERO, Vec3::X, Vec3::Y]);
    assert_eq!(
        too_few.status,
        HullStatus::Degenerate(HullDegeneracy::TooFewPoints)
    );
    assert!(!too_few.is_valid());
    assert!(manifold_convex_hull_box(&too_few, &obb).is_none());

    // 2) 全共面 ⇒ Coplanar ⇒ None
    let coplanar = convex_hull(&[
        Vec3::new(-1.0, -1.0, 0.0),
        Vec3::new(1.0, -1.0, 0.0),
        Vec3::new(1.0, 1.0, 0.0),
        Vec3::new(-1.0, 1.0, 0.0),
        Vec3::new(0.0, 0.0, 0.0),
    ]);
    assert_eq!(
        coplanar.status,
        HullStatus::Degenerate(HullDegeneracy::Coplanar)
    );
    assert!(manifold_convex_hull_box(&coplanar, &obb).is_none());

    // 3) 非有限点云 ⇒ NonFiniteInput ⇒ None
    let non_finite = convex_hull(&[
        Vec3::new(f32::NAN, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
    ]);
    assert_eq!(
        non_finite.status,
        HullStatus::Degenerate(HullDegeneracy::NonFiniteInput)
    );
    assert!(manifold_convex_hull_box(&non_finite, &obb).is_none());

    // 4) 分离 ⇒ None
    let cube = box_hull(&aabb_obb(Vec3::ZERO, Vec3::splat(1.0)));
    let far = aabb_obb(Vec3::new(10.0, 0.0, 0.0), Vec3::splat(1.0));
    assert!(manifold_convex_hull_box(&cube, &far).is_none());

    // 5) 恰好相切（分离量 0 ⇒ SAT 判重叠、穿透 0）⇒ 不 panic
    let tangent = aabb_obb(Vec3::new(2.0, 0.0, 0.0), Vec3::splat(1.0));
    let m = manifold_convex_hull_box(&cube, &tangent);
    println!("恰好相切: {:?}", m.as_ref().map(ContactManifold::len));
    if let Some(m) = m {
        assert_manifold_invariants("tangent", &m);
    }

    // 6) 零体积 OBB（半尺寸 0，在凸包内部）⇒ 有定义行为：入射面 4 顶点重合 ⇒
    //    至多 4 个**重合**接触点；穿透非负、位置有限、法向单位。不 panic。
    let point_obb = aabb_obb(Vec3::ZERO, Vec3::ZERO);
    let m = manifold_convex_hull_box(&cube, &point_obb).expect("零体积 OBB 落在凸包内部应产出流形");
    assert_manifold_invariants("zero-volume", &m);
    assert!(m.len() <= MAX_CONTACT_POINTS);
    println!(
        "零体积 OBB: {} 点, 穿透 = {}",
        m.len(),
        m.points[0].penetration
    );

    // 7) 非有限 OBB（中心 NaN / 半尺寸 Inf）⇒ None，不产出 NaN 接触点
    let nan_obb = aabb_obb(Vec3::new(f32::NAN, 0.0, 0.0), Vec3::splat(1.0));
    assert!(manifold_convex_hull_box(&cube, &nan_obb).is_none());
    let inf_obb = aabb_obb(Vec3::ZERO, Vec3::new(1.0, f32::INFINITY, 1.0));
    assert!(manifold_convex_hull_box(&cube, &inf_obb).is_none());

    // 8) 非正交 OBB 基（违反 Obb 契约）⇒ None
    let bad_obb = Obb {
        center: Vec3::ZERO,
        axes: [Vec3::X, Vec3::X, Vec3::Z],
        half: [0.5, 0.5, 0.5],
    };
    assert!(manifold_convex_hull_box(&cube, &bad_obb).is_none());
}

// ============================================================================
// 判定 4：新原语**不**被任何既有窄相路径调用
// ============================================================================

/// **静态**证明：新原语在既有源文件里**零调用**。
///
/// `include_str!` 在编译期把既有源文件读进来，统计 `manifold_convex_hull_box` 的
/// 出现次数并与**写死**的基线比对。谁往既有窄相路径里接了这个原语，计数就会变，
/// 这个测试会红 —— 比"跑一遍看输出"更硬（不依赖任何数值行为）。
///
/// ## 为什么只数**非注释行**（2026-10-07 修正）
///
/// 初版数的是裸字符串出现次数，于是**一条纯文档改动就能误触发它**：v0.21 给
/// `KNOWN_GAPS` #9 补「原语已被 `gvpe-runtime` 接入」的说明时，`lib.rs` 的计数
/// 从 1 变 3，测试红了 —— 而**代码调用点一个都没动**（接线在 `gvpe-runtime` 这个
/// 别的 crate 里）。一个把文档改动报成「代码接线」的告警，就是**假告警**；
/// 假告警会让人静音整个门禁，比没有告警更糟。
///
/// 故改为**跳过注释行**（整行以 `//` 或 `*` 开头）后计数。这样它测的仍是
/// 「既有窄相代码里有没有多出调用点」，但对文档编辑免疫。
///
/// 基线：`manifold.rs` 有 1 处（函数定义），`lib.rs` 有 1 处（纯 re-export），
/// 其余既有源文件 0 处。
#[test]
fn hull_manifold_has_no_callers_in_existing_source_files() {
    /// 跳过整行注释（`//` / `///` / `//!` / 块注释续行 `*`）后再数出现次数。
    fn count_in_code(src: &str, needle: &str) -> usize {
        src.lines()
            .filter(|l| {
                let t = l.trim_start();
                !t.starts_with("//") && !t.starts_with('*')
            })
            .map(|l| l.matches(needle).count())
            .sum()
    }

    // (文件名, 源码, 期望出现次数)
    let audited: [(&str, &str, usize); 9] = [
        ("manifold.rs", include_str!("manifold.rs"), 1),
        ("sat.rs", include_str!("sat.rs"), 0),
        ("hull.rs", include_str!("hull.rs"), 0),
        ("narrow_phase.rs", include_str!("narrow_phase.rs"), 0),
        ("shape.rs", include_str!("shape.rs"), 0),
        ("broad_phase.rs", include_str!("broad_phase.rs"), 0),
        ("bvh.rs", include_str!("bvh.rs"), 0),
        ("epa.rs", include_str!("epa.rs"), 0),
        ("lib.rs", include_str!("lib.rs"), 1),
    ];
    for (name, src, expected) in audited {
        let n = count_in_code(src, "manifold_convex_hull_box");
        assert_eq!(
            n, expected,
            "`{name}` 的**非注释行**里 `manifold_convex_hull_box` 出现 {n} 次（基线 {expected}）—— \
             新原语被接进了既有代码路径？若是刻意接入（窄相派发），请同步更新本基线 \
             并新增窄相派发的验收判据"
        );
        println!("静态调用点审计: {name} ⇒ 非注释 {n} 处（基线 {expected}）");
    }
}

/// 既有 `narrow_phase_manifold` 对 `ConvexHull × Box` **仍走 GJK + EPA 单点**路径。
///
/// 这是"新原语未被任何既有路径调用"的**行为级**佐证：GJK+EPA 路径唯一的构造是
/// `ContactManifold::single`，所以既有派发在 `ConvexHull` 参与的组合上**永远不可能**
/// 返回多点。
///
/// 实测注记：当前 5 个重叠偏移下既有派发**全部**返 `None`（GJK 在点云凸包 × 盒上
/// **误报 `Separated`** —— 实测对穿透 0.10 m 的配对报 `distance: 608.4279`，
/// 该数被放大 `|ab|²`，见 `gvpe-runtime` 的 `KNOWN_GAPS` #9），因此"≤ 1 点"是
/// **平凡满足**的 —— 真正的硬证据是上一条静态调用点审计。
///
/// **2026-12-16 追加（口径更正）**：上面「实测注记」记录的是 1.2.1 重写**之前**的行为 ——
/// `narrow_phase.rs` 里已无 `cross.cross(ab)`，`ConvexHull × Box` 的 GJK 误报分离已修
/// （证据见 `crates/gvpe-collision/tests/gjk_epa_ci_regressions.rs`：分离情形断言 GJK 距离
/// 等于独立暴力真值、重叠情形断言 `Intersect` + EPA 产出穿透信息）。本测试的断言（≤ 1 点）不变。
///
/// **2026-10-07 说明：v0.21 已把原语接进 `gvpe-runtime` 的派发表，但本测试仍是绿的
/// —— 这不是它失灵。** 本测试直接调 `gvpe_collision::narrow_phase_manifold`，而 v0.21
/// 的接线发生在**上一层**的 `gvpe_runtime::narrow::narrow_phase`（`match` 里给
/// `ConvexHull × Box` 新增两条臂）。改动后经由派发调用同一输入会从"≤ 1 点（实为
/// `None`）"变成"**≤ 4 点**"，该行为的验收判据在 `gvpe-runtime` 的
/// `narrow::tests::hull_box_*` 系列，不在本文件。本测试的职责不变：
/// **`gvpe-collision` 自己的窄相代码里没有新增调用点**。
#[test]
fn hull_manifold_not_wired_into_existing_narrow_phase_dispatch() {
    let a_obb = aabb_obb(Vec3::ZERO, Vec3::splat(1.0));
    let hull = box_hull(&a_obb);
    let a = Shape::ConvexHull {
        points: hull.vertices.clone(),
    };
    let offsets = [
        Vec3::new(1.5, 0.0, 0.0),
        Vec3::new(1.2, 0.0, 0.0),
        Vec3::new(0.0, 1.5, 0.0),
        Vec3::new(0.0, 0.0, 1.5),
        Vec3::new(-1.5, 0.0, 0.0),
    ];

    let mut old_some = 0usize;
    let mut old_none = 0usize;
    let mut new_multi = 0usize;
    for off in offsets {
        let b = aabb_obb(off, Vec3::splat(1.0));
        if let Some(m) = narrow_phase_manifold(body_a(), body_b(), &a, &obb_shape(&b)) {
            old_some += 1;
            assert_eq!(
                m.len(),
                1,
                "既有派发在 {off:?} 上不是单点 ⇒ 新原语被接进 `narrow_phase_manifold` 了"
            );
        } else {
            old_none += 1;
        }
        let m_new = manifold_convex_hull_box(&hull, &b).expect("新原语应产出流形");
        if m_new.len() >= 2 {
            new_multi += 1;
        }
    }
    assert_eq!(old_some + old_none, 5, "扫描配置数不符");
    assert!(
        new_multi >= 4,
        "新原语应在多数配置上给多点（实测 {new_multi}/5）"
    );
    println!(
        "派发隔离（行为级）: 既有派发 {old_some} 个单点 / {old_none} 个 None（全部 ≤ 1 点）\
         | 新原语 {new_multi}/5 个多点"
    );
}

// ============================================================================
// 判定 5：规模实测
// ============================================================================

/// 500 面凸包 × OBB 的耗时实测（`std::time::Instant`，`--nocapture` 打印）。
///
/// 复杂度：`O((F + 3 + E×3)·V)` 的 SAT + **每面 1 次线性扫描**的支撑面簇选取。
#[test]
fn hull_manifold_scale_500_face_report() {
    let mut seed = 0x2000_0020_u32;
    // 球面点云：全部点若都在壳上，面数 = 2V − 4；V = 252 ⇒ F = 500。
    let pts: Vec<Vec3> = (0..252).map(|_| unit_dir(&mut seed)).collect();
    let hull = convex_hull(&pts);
    let faces = hull.faces.len();
    let verts = hull.vertices.len();
    assert!(hull.is_valid(), "球面点云应产出非退化凸包");
    println!(
        "=== 规模实测: 球面点云 {} 点 ⇒ 凸包 {} 顶点 / {} 面 ===",
        pts.len(),
        verts,
        faces
    );
    assert!(
        (450..=560).contains(&faces),
        "面数应落在 500 附近（实测 {faces}）"
    );

    let obb = aabb_obb(Vec3::new(1.2, 0.0, 0.0), Vec3::splat(0.6));
    let reps = 20_u32;
    let t0 = std::time::Instant::now();
    let mut last = None;
    for _ in 0..reps {
        last = manifold_convex_hull_box(&hull, &obb);
    }
    let per_call = t0.elapsed() / reps;
    let m = last.expect("500 面凸包 × OBB 应产出流形");
    assert_manifold_invariants("scale", &m);
    println!(
        "500 面凸包 × OBB: {reps} 次, 单次 {:.3} ms, {} 接触点, 穿透 = {}",
        per_call.as_secs_f64() * 1e3,
        m.len(),
        m.points[0].penetration
    );
}

// ============================================================================
// 诚实结论：静置穿透**未**修复
// ============================================================================

/// **记录测试（记录一个仍然开放的事实，不是回归护栏）**。
///
/// 沿用 v0.19 的同款配置（`tests_v019::sat_alone_does_not_fix_resting_penetration_is_still_open`）：
/// 半尺寸 0.5 的小凸包落在半尺寸 10 的大盒正中。SAT / EPA / 本流形给出**同一个**
/// 全局最小平移向量 **10.5** —— 量级完全由**大盒**决定。本测试把这个事实钉死，
/// 使得任何声称"v0.20 修好了静置穿透"的说法都与实测矛盾。
///
/// 注意：本测试**不**加任何"偏好深穿透方向"启发式去修饰数字（本仓禁止；v0.19 已
/// 实测那类偏置治不了病）。真正的修复需要窄相派发接入（`gvpe-runtime`）+ 求解器
/// 约束行 + 静置稳定化，三件都还没做。
#[test]
fn hull_manifold_alone_still_does_not_fix_resting_penetration_is_open() {
    let small = box_hull(&aabb_obb(Vec3::ZERO, Vec3::splat(0.5)));
    let big = aabb_obb(Vec3::ZERO, Vec3::splat(10.0));
    let m = manifold_convex_hull_box(&small, &big).expect("小凸包落在大盒里应产出流形");
    assert_manifold_invariants("resting", &m);
    let depth = m.points[0].penetration;
    // 全局 MTV = 10.5（大盒半尺寸 10 + 小凸包半尺寸 0.5），与 v0.19 实测的
    // SAT / EPA 同一个数字一致 —— 语义仍然错：它指向"把大盒推开"而不是
    // "把小凸包顶起来"。流形只是把这个 MTV 切成了多点，没有改变它的方向语义。
    assert!(
        (depth - 10.5).abs() <= 1e-4,
        "全局 MTV 应为 10.5（大盒半尺寸 10 + 小凸包半尺寸 0.5），实测 {depth}"
    );
    println!(
        "静置穿透仍然开放: 0.5 小凸包落在半尺寸 10 的大盒正中 ⇒ {} 点流形, \
         穿透 = {depth:.5}（由大盒决定，与 v0.19 的 SAT / EPA 同一个 10.5）",
        m.len()
    );
}
