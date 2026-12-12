//! **SAT 专路 vs GJK 兜底：随机形状对差分守护**（WBS 6.1.4）。
//!
//! ## 为什么要有这条
//!
//! 2026-12-03 的对抗审查发现：GJK 在「凸包 × 盒 重叠」上判**分离**、而 SAT 专路判
//! **重叠** —— 两条窄相路径结论相反。当时只有一个**固定参数**的差分用例
//! （`sat_convex_hull_box_matches_gjk_epa_on_overlapping_cube_and_box`）能抓住它。
//! 固定用例只能证明「这一对形状没分叉」，**证明不了**「换一对形状也不分叉」。
//!
//! 本文件用 proptest 在**随机点云凸包 × 随机旋转盒**上做差分：只要 SAT 与 GJK 对
//! 「是否重叠」给出不同结论，就判失败。2026-12-10 的 GJK 重写
//! （见 `5D_TUNING_REPORT.md` §12.2）正是为了让这条守护在全绿的同时成立。
//!
//! ## 判定口径（为什么要有边界带）
//!
//! 两条路径的数值容差不同（SAT 用 `SAT_EPS = 1e-6`，GJK 用 `EPS = 1e-6`）。
//! **恰好相切**（SAT 报出的分离距离 / 穿透深度都 ≈ 0）时，两边谁判重叠谁判分离都
//! 不算错 —— 那是容差带内的噪声，不是分叉。因此只对 `|margin| > 1e-3` 的样本断言。
//!
//! ## 不在本文件断言的东西
//!
//! **穿透深度与法向的数值一致性**仍由固定用例
//! `sat_convex_hull_box_matches_gjk_epa_on_overlapping_cube_and_box` 负责（那里有
//! 解析真值）。本文件只断言：① 是否重叠的**布尔结论**一致；② GJK 判重叠时 EPA 必须
//! 产出**有限、正深度、单位法向**的穿透信息。

#![allow(clippy::doc_markdown)]
#![allow(clippy::many_single_char_names)]

use gvpe_collision::{
    convex_hull, epa, gjk, sat_convex_hull_box, GjkResult, HullStatus, Obb, SatResult, Shape,
};
use gvpe_math::{Quat, Vec3};
use proptest::prelude::*;

/// `[-range, range]³` 内的随机向量。
fn vec3_strategy(range: f32) -> impl Strategy<Value = Vec3> {
    (-range..range, -range..range, -range..range).prop_map(|(x, y, z)| Vec3::new(x, y, z))
}

/// 随机旋转（轴归一化；零向量退化为 X 轴）。
fn rotation_strategy() -> impl Strategy<Value = Quat> {
    (
        vec3_strategy(1.0),
        -core::f32::consts::PI..core::f32::consts::PI,
    )
        .prop_map(|(axis, angle)| {
            let n = axis.normalize();
            let n = if n == Vec3::ZERO { Vec3::X } else { n };
            Quat::from_axis_angle(n, angle)
        })
}

/// 随机半尺寸（`[0.2, 1.0]³`，避免退化成零厚度）。
fn half_strategy() -> impl Strategy<Value = Vec3> {
    (0.2f32..1.0, 0.2f32..1.0, 0.2f32..1.0).prop_map(|(x, y, z)| Vec3::new(x, y, z))
}

/// SAT 结果的 `(margin, 法向)`：分离时取距离，重叠时取穿透深度。
const fn split_sat(r: SatResult) -> (f32, Vec3) {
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

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// 随机点云凸包 × 随机旋转盒：SAT 与 GJK 的「是否重叠」结论必须一致。
    #[test]
    fn sat_and_gjk_agree_on_random_convex_hull_box_pairs(
        cloud in prop::collection::vec(vec3_strategy(1.5), 8..=16),
        center in vec3_strategy(2.0),
        half in half_strategy(),
        rot in rotation_strategy(),
    ) {
        let hull = convex_hull(&cloud);
        // 退化点云（面结构不可用）不在本守护范围内 —— SAT 专路对它没有定义。
        if hull.status != HullStatus::Full {
            return Ok(());
        }

        let axes = [
            rot.rotate_vec3(Vec3::X),
            rot.rotate_vec3(Vec3::Y),
            rot.rotate_vec3(Vec3::Z),
        ];
        let obb = Obb {
            center,
            axes,
            half: [half.x, half.y, half.z],
        };
        let Some(sat) = sat_convex_hull_box(&hull, &obb) else {
            // SAT 专路不支持该组合（如退化壳）→ 不在本守护范围内。
            return Ok(());
        };

        let shape_a = Shape::ConvexHull { points: cloud.clone() };
        let shape_b = Shape::Box {
            center,
            half_extents: half,
            rotation: rot,
        };
        let gjk_result = gjk(&shape_a, &shape_b);

        let (margin, _sat_normal) = split_sat(sat);
        // 边界带：恰好相切时两条路径的结论差异属容差噪声，不算分叉。
        if margin.abs() < 1e-3 {
            return Ok(());
        }

        match (sat, gjk_result) {
            (SatResult::Separated { .. }, GjkResult::Separated { .. })
            | (SatResult::Overlapping { .. }, GjkResult::Intersect) => {}
            (sat, gjk_result) => {
                prop_assert!(
                    false,
                    "SAT 与 GJK 结论分叉：SAT = {sat:?}（margin = {margin}），GJK = {gjk_result:?}，\
                     点云 = {cloud:?}，center = {center:?}，half = {half:?}，rot = {rot:?}"
                );
            }
        }

        // GJK 判重叠时，EPA 必须给出有限 / 正深度 / 单位法向的穿透信息。
        if matches!(gjk_result, GjkResult::Intersect) {
            let info = epa(&shape_a, &shape_b)
                .ok_or_else(|| TestCaseError::fail("GJK 判重叠但 EPA 未产出穿透信息"))?;
            prop_assert!(
                info.penetration.is_finite() && info.penetration > 0.0,
                "EPA 穿透深度必须有限且为正，实测 {}",
                info.penetration
            );
            let n_len = info.normal_a_to_b.length();
            prop_assert!(
                (n_len - 1.0).abs() <= 1e-3,
                "EPA 法向必须为单位长度，实测 {n_len}"
            );
        }
    }
}
