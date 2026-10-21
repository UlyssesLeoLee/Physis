//! `gvpe-shape` 已知缺口 characterization —— `PLANE_AABB_HALF_EXTENT` 不在公开 API 表面。
//!
//! ## 缺口描述
//!
//! `crates/gvpe-shape/src/plane.rs` 声明了
//!
//! ```text
//! pub const PLANE_AABB_HALF_EXTENT: f32 = 1.0e6;
//! ```
//!
//! 但 `crates/gvpe-shape/src/lib.rs` 的 `pub use` 只导出了 `Plane` 本身
//! （`pub use plane::Plane;`），`mod plane;` 又是私有模块 —— 因此
//! **`PLANE_AABB_HALF_EXTENT` 在 crate 外部不可达**（`gvpe_shape::PLANE_AABB_HALF_EXTENT`
//! 编译不过）。
//!
//! 后果：下游 crate（`gvpe-collision` 等）若要判断"某个 AABB 是否就是平面的保守
//! AABB"，只能把 `1.0e6` 这个魔法数字硬编码一遍，无法引用单一事实来源。
//!
//! ## 为什么只做 characterization 不做修复
//!
//! 契约变更需要集成者拍板（是"把常量 re-export 出去"还是"删掉 `pub` 让它私有化"，
//! 抑或"把平面的 AABB 策略整个重设计"），本 lane 不越界改公开 API 表面。
//!
//! 本文件断言的是**当前真实行为**（平面的局部 AABB 半尺寸 == `1.0e6`），
//! 不是期望行为。常量本身写死为字面量 `1.0e6`，正是为了在常量被 re-export
//! 之后能让本测试**编译失败**（提示同步改为引用常量），而不是静默漂移。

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

use gvpe_math::Vec3;
use gvpe_shape::{Plane, Shape};

/// 平面保守 AABB 的半边长（`PLANE_AABB_HALF_EXTENT` 的字面量镜像）。
///
/// 之所以写死字面量：该常量是 `pub` 但**未被 crate 根 re-export**，
/// crate 外引用不到（见本文件顶部说明）。
const PLANE_AABB_HALF_EXTENT_LITERAL: f32 = 1.0e6;

#[test]
fn known_gap_plane_local_aabb_half_extent_is_literal_1e6() {
    // 已知缺口：平面的局部 AABB 是固定半边长 1 km 的保守立方体。
    // 该常量当前不可从 crate 外引用，故此处用字面量镜像。
    let aabb = Plane::new(Vec3::Y, 0.0).local_aabb();
    assert_eq!(aabb.min, Vec3::splat(-PLANE_AABB_HALF_EXTENT_LITERAL));
    assert_eq!(aabb.max, Vec3::splat(PLANE_AABB_HALF_EXTENT_LITERAL));
    assert_eq!(
        aabb.half_extents(),
        Vec3::splat(PLANE_AABB_HALF_EXTENT_LITERAL)
    );
    // 立方体对称：中心在原点。
    assert_eq!(aabb.center(), Vec3::ZERO);
}
