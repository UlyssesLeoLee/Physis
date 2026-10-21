//! `gvpe-core` 回归 —— 句柄值语义 + 世代（generation）失效判定。
//!
//! 背景：`crates/gvpe-core/tests/integration_profile_runtime.rs` 已覆盖
//! `PhysicsProfile` / `BodySpecBuilder` / `RuntimeDescriptor` 的不变式。
//! 本文件补的是**句柄（handle）**侧的回归：数值语义、布局、陈旧句柄可区分性。
//!
//! 覆盖的不变量：
//! - `BodyHandle` / `ConstraintHandle` / `IslandHandle` 的 `INVALID` 判定与 `from_raw` 等价性。
//! - 句柄是 **POD 值类型**：`{index, generation}` 双字段独立编码，布局固定 8 / 4 字节。
//! - **世代（generation）语义**：同一 slot 在 free → 复用后产出**不同**的句柄；
//!   仅 `index` 相同而 `generation` 不同的句柄**不相等**（use-after-free 检测的基础）。
//! - `CoreError::HandleStale` / `CoreError::HandleInvalid` **携带**被判定的句柄。
//!
//! 注：`gvpe-memory::Slab` 的世代分配语义由该 crate 自己的测试覆盖
//! （`crates/gvpe-memory/src/tests.rs` + `tests/proptest_allocator.rs`）。
//! 本文件**不**引入 `gvpe-memory` 依赖 —— 加 dev-dependency 会改动 `Cargo.lock`
//! （本 lane 禁止修改 `Cargo.lock`），故两 crate 的跨 crate 互操作契约
//! （`BodyHandle` ↔ `SlabHandle` 同形）在本 lane 无法直接验证，留给集成者。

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

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use gvpe_core::{
    BodyHandle, BodySpec, ConstraintHandle, CoreError, DeterminismMode, InitialTransform,
    IslandHandle, PhysicsProfile, RuntimeDescriptor, ShapeDesc,
};

/// 计算值的 hash（用于验证 `Hash` / `Eq` 契约一致）。
fn hash_of<T: Hash>(v: &T) -> u64 {
    let mut hasher = DefaultHasher::new();
    v.hash(&mut hasher);
    hasher.finish()
}

/// 构造一个合法的 body spec。
fn body_spec(mass: f32) -> BodySpec {
    let profile = PhysicsProfile::from_mass(mass);
    let is_static = profile.is_static();
    BodySpec {
        shape: ShapeDesc::Sphere { radius: 0.5 },
        initial_transform: InitialTransform {
            translation: gvpe_math::Vec3::ZERO,
            rotation_yaw_pitch_roll: [0.0, 0.0, 0.0],
        },
        profile,
        is_static,
    }
}

// ============================================================================
// INVALID 判定
// ============================================================================

#[test]
fn body_handle_invalid_detection() {
    assert!(BodyHandle::INVALID.is_invalid());
    // INVALID == (index 0, generation 0)。
    assert_eq!(BodyHandle::INVALID, BodyHandle::new(0, 0));
    assert!(BodyHandle::new(0, 0).is_invalid());
    // 任何非零字段都使其"有效"。
    assert!(!BodyHandle::new(0, 1).is_invalid());
    assert!(!BodyHandle::new(1, 0).is_invalid());
    assert!(!BodyHandle::new(1, 1).is_invalid());
    // Default == INVALID。
    assert_eq!(BodyHandle::default(), BodyHandle::INVALID);
    assert!(BodyHandle::default().is_invalid());
}

#[test]
fn constraint_handle_invalid_detection() {
    assert!(ConstraintHandle::INVALID.is_invalid());
    assert_eq!(ConstraintHandle::INVALID, ConstraintHandle::new(0, 0));
    assert!(!ConstraintHandle::new(2, 0).is_invalid());
    assert_eq!(ConstraintHandle::default(), ConstraintHandle::INVALID);
}

#[test]
fn island_handle_invalid_detection() {
    assert!(IslandHandle::INVALID.is_invalid());
    assert_eq!(IslandHandle::INVALID, IslandHandle::new(0));
    assert!(!IslandHandle::new(1).is_invalid());
    assert_eq!(IslandHandle::default(), IslandHandle::INVALID);
}

// ============================================================================
// from_raw 等价性 + 布局
// ============================================================================

#[test]
fn handle_from_raw_is_equivalent_to_new() {
    for (i, g) in [(0u32, 0u32), (1, 0), (0, 1), (u32::MAX, u32::MAX), (7, 3)] {
        assert_eq!(BodyHandle::from_raw(i, g), BodyHandle::new(i, g));
        assert_eq!(
            ConstraintHandle::from_raw(i, g),
            ConstraintHandle::new(i, g)
        );
    }
    for i in [0u32, 1, 42, u32::MAX] {
        assert_eq!(IslandHandle::from_raw(i), IslandHandle::new(i));
    }
}

#[test]
fn handle_layout_is_fixed_pod() {
    assert_eq!(std::mem::size_of::<BodyHandle>(), 8);
    assert_eq!(std::mem::align_of::<BodyHandle>(), 4);
    assert_eq!(std::mem::size_of::<ConstraintHandle>(), 8);
    assert_eq!(std::mem::align_of::<ConstraintHandle>(), 4);
    assert_eq!(std::mem::size_of::<IslandHandle>(), 4);
    assert_eq!(std::mem::align_of::<IslandHandle>(), 4);
}

// ============================================================================
// 世代（generation）语义：slot 复用后句柄必须可区分
// ============================================================================

#[test]
fn body_handle_distinguishes_generation_of_same_slot() {
    // use-after-free 检测的**全部**基础：同一 slot、不同 generation → 句柄不相等。
    let live = BodyHandle::new(3, 0);
    let after_free = BodyHandle::new(3, 1);
    assert_eq!(live.index, after_free.index);
    assert_ne!(live.generation, after_free.generation);
    assert_ne!(live, after_free);
}

#[test]
fn body_handle_equality_and_hash_are_consistent() {
    let a = BodyHandle::new(5, 2);
    let b = BodyHandle::new(5, 2);
    assert_eq!(a, b);
    assert_eq!(hash_of(&a), hash_of(&b));
    // 不同 index → 不同句柄。
    assert_ne!(a, BodyHandle::new(6, 2));
    // 不同 generation → 不同句柄。
    assert_ne!(a, BodyHandle::new(5, 3));
}

#[test]
fn body_handle_preserves_both_fields_exactly() {
    // 句柄是值类型：构造后两个字段逐位保持。
    for (i, g) in [
        (0u32, 0u32),
        (1, 0),
        (0, 1),
        (u32::MAX, 0),
        (0, u32::MAX),
        (u32::MAX, u32::MAX),
    ] {
        let h = BodyHandle::new(i, g);
        assert_eq!(h.index, i);
        assert_eq!(h.generation, g);
        // 复制后仍然相等。
        let copied = h;
        assert_eq!(copied, h);
    }
}

// ============================================================================
// CoreError 携带被判定的句柄
// ============================================================================

#[test]
fn core_error_handle_variants_carry_the_handle() {
    let stale = BodyHandle::new(4, 9);
    let err = CoreError::HandleStale(stale);
    let text = err.to_string();
    assert!(
        text.contains("BodyHandle"),
        "错误文本应含句柄类型名：{text}"
    );
    assert!(text.contains("generation: 9"), "错误文本应含世代号：{text}");
    assert!(text.contains("index: 4"), "错误文本应含 slot 索引：{text}");

    let invalid = BodyHandle::new(0, 0);
    let err = CoreError::HandleInvalid(invalid);
    let text = err.to_string();
    assert!(
        text.contains("BodyHandle"),
        "错误文本应含句柄类型名：{text}"
    );
    // 错误文本非空（避免空 Display 让上层日志失去信息）。
    assert!(!text.is_empty());
}

// ============================================================================
// RuntimeDescriptor 的具体行为
// ============================================================================

#[test]
fn runtime_descriptor_preserves_insertion_order_and_counts() {
    let mut d = RuntimeDescriptor::empty();
    assert!(d.validate().is_err(), "空描述符必须校验失败");

    d.add_body(body_spec(1.0)); // 动态
    d.add_body(body_spec(0.0)); // 静态
    d.add_body(body_spec(2.5)); // 动态

    assert_eq!(d.body_count(), 3);
    assert_eq!(d.static_body_count(), 1);
    assert_eq!(d.dynamic_body_count(), 2);
    assert!(d.validate().is_ok(), "合法描述符必须校验通过");

    // 插入顺序保持：第 0 个是动态、第 1 个是静态。
    let b0 = d.body(0).expect("索引 0 存在");
    assert!(!b0.is_static);
    assert!((b0.profile.mass - 1.0).abs() < 1e-6);
    let b1 = d.body(1).expect("索引 1 存在");
    assert!(b1.is_static);
    assert!((b1.profile.mass - 0.0).abs() < 1e-6);

    // 越界返回 None。
    assert!(d.body(3).is_none());
    assert!(d.body_mut(3).is_none());
}

#[test]
fn runtime_descriptor_body_mut_mutates_stored_spec() {
    let mut d = RuntimeDescriptor::with_capacity(4);
    d.add_body(body_spec(1.0));
    assert_eq!(d.body_count(), 1, "with_capacity 不影响 body 数量");

    let b = d.body_mut(0).expect("索引 0 存在");
    b.profile.mass = 7.5;
    b.is_static = false;
    assert!((d.body(0).expect("索引 0 存在").profile.mass - 7.5).abs() < 1e-6);
}

#[test]
fn runtime_descriptor_default_determinism_mode_is_best_effort() {
    let d = RuntimeDescriptor::empty();
    assert_eq!(d.determinism_mode, DeterminismMode::BestEffort);
    assert_eq!(DeterminismMode::default(), DeterminismMode::BestEffort);
    assert_eq!(d.thread_pool_size, None);
    // 默认重力为 (0, -9.81, 0)。
    assert!((d.gravity.x).abs() < 1e-6);
    assert!((d.gravity.y + 9.81).abs() < 1e-4);
    assert!((d.gravity.z).abs() < 1e-6);
}

// ============================================================================
// PhysicsProfile 构造边界
// ============================================================================

#[test]
fn physics_profile_from_mass_boundaries() {
    // 正质量 → 动态。
    let p = PhysicsProfile::from_mass(2.5);
    assert!((p.mass - 2.5).abs() < 1e-6);
    assert!(!p.is_static());
    // 零质量 → 静态。
    let p = PhysicsProfile::from_mass(0.0);
    assert!((p.mass).abs() < 1e-6);
    assert!(p.is_static());
    // 负质量 → **静默**映射到 static（文档明示），不报错。
    let p = PhysicsProfile::from_mass(-1.0);
    assert!((p.mass).abs() < 1e-6);
    assert!(p.is_static());
    // 静态 profile 的逆惯量为零向量（避免积分出 NaN）。
    assert_eq!(
        PhysicsProfile::default_static().inverse_inertia(),
        [0.0, 0.0, 0.0]
    );
}
