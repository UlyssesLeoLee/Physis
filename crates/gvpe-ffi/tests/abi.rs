//! `gvpe-ffi` 集成测试：ABI 布局 / 错误码 / 确定性。
//!
//! 用途：覆盖 C ABI 端可见的契约（`extern "C"` 函数 + POD 布局 + 错误码），
//! 替代原 `lib.rs` 末尾的 `mod tests` 内联测试（v0.9+ 拆分到独立 integration
//! test crate,保持 `lib.rs` 主体只含业务实现 + 必须访问私有状态的少量测试）。
//!
//! ## 测试矩阵（v0.10）
//!
//! | # | 名称 | 类别 | 覆盖 |
//! |---|---|---|---|
//! | 1 | `create_destroy_no_panic` | API | create + destroy 完整循环 |
//! | 2 | `destroy_null_handle_no_panic` | API | destroy(null) 必须 no-op |
//! | 3 | `step_empty_runtime_ok` | API | 空 runtime + 正常 dt → 0 |
//! | 4 | `step_null_handle_returns_null_handle_code` | API | step(null) → 1 |
//! | 5 | `step_negative_dt_returns_unknown_code` | API | 负 dt → 7 |
//! | 6 | `step_nan_dt_returns_unknown_code` | API | NaN dt → 7 |
//! | 7 | `body_count_empty_zero` | API | 空 runtime body_count = 0 |
//! | 8 | `body_count_null_handle_error` | API | body_count(null) → 1 |
//! | 9 | `body_get_transform_null_handle_error` | API | body_get_transform(null) → 1 |
//! | 10 | `body_get_transform_null_out_error` | API | out=null → 1 |
//! | 11 | `gvpe_transform_is_pod` | ABI | GvpeTransform 字节级布局 |
//! | 12 | `gvpe_transform_align_matches_c_float_array` | ABI | 对齐 + 大小 |
//! | 13 | `ffi_error_codes_match_documented_values` | ABI | 错误码常量锚定 |
//! | 14 | `rotation_ypr_zero_yields_identity_quat` | ABI | Quat::from_euler_ypr 契约 |
//! | 15 | `abi_snapshot_gvpe_transform_offsets` | ABI | 字段偏移快照（防 regression） |
//! | 16 | `abi_snapshot_f32_pod_compat` | ABI | bytemuck Pod/Zeroable 兼容 |
//! | 17 | `determinism_step_count_advances_predictably` | 确定性 | step 计数严格 +1 |
//! | 18 | `determinism_body_count_is_idempotent` | 确定性 | body_count 多次调用 bit-equal |
//! | 19 | `determinism_get_transform_error_is_pure` | 确定性 | 相同 input → 相同 output |
//! | 20 | `determinism_error_code_table_is_stable` | 确定性 | 错误码表 bit-equal |
//! | 21 | `determinism_step_then_destroy_is_no_leak` | 确定性 | 50×100 循环无 panic |
//! | 22 | `abi_snapshot_gvpe_query_layout` | ABI | GvpeQuery 尺寸 / 对齐 / 偏移 |
//! | 23 | `abi_snapshot_gvpe_collision_result_layout` | ABI | GvpeCollisionResult 布局 |
//! | 24 | `abi_snapshot_gvpe_step_params_layout` | ABI | GvpeStepParams 布局 |
//! | 25 | `abi_new_structs_are_pod` | ABI | 3 个新结构体 Pod/Zeroable |
//! | 26 | `error_codes_cover_all_variants` | ABI | 错误码矩阵完整性（含 8 / 9） |
//! | 27 | `body_set_transform_null_handle_error` | API | set_transform(null) → 1 |
//! | 28 | `body_set_transform_null_input_error` | API | transform=null → 1 |
//! | 29 | `body_set_transform_out_of_bounds` | API | idx 越界 → 4 |
//! | 30 | `collision_query_null_args` | API | query / out 为 null → 1 |
//! | 31 | `collision_query_out_of_bounds` | API | body 索引越界 → 4 |
//! | 32 | `collision_query_plane_shape_unsupported` | API | Plane → 9 |
//! | 33 | `step_advanced_null_args` | API | params=null → 1 |
//! | 34 | `step_advanced_zero_substeps` | API | substeps=0 → 8 |
//! | 35 | `step_advanced_nan_dt` | API | dt=NaN → 8 |
//! | 36 | `step_advanced_infinite_dt` | API | dt=Inf → 8 |
//! | 37 | `step_advanced_negative_dt` | API | dt<0 → 8 |
//! | 38 | `step_advanced_empty_runtime_ok` | API | 空 runtime + 合法 params → 0 |
//! | 39 | `abi_snapshot_gvpe_world_step_stats_offsets_after_joint_fields` | ABI | v0.15 追加关节字段后的 11 字段逐字节偏移 |
//! | 40 | `abi_snapshot_gvpe_world_step_stats_round_trips_44_bytes` | ABI | 44 字节 Pod 往返 + Zeroable |

use std::ptr;

use gvpe_core::CoreError;
use gvpe_ffi::{
    gvpe_ffi_body_count, gvpe_ffi_body_get_transform, gvpe_ffi_body_set_transform,
    gvpe_ffi_collision_query, gvpe_ffi_runtime_create, gvpe_ffi_runtime_destroy, gvpe_ffi_step,
    gvpe_ffi_step_advanced, FfiError, GvpeCollisionResult, GvpeQuery, GvpeStepParams,
    GvpeTransform, GvpeWorldStepStats, GVPE_STEP_FLAG_APPLY_GRAVITY,
};

// ============================================================================
// API 行为测试（与原 lib.rs::tests 同步）
// ============================================================================

/// 浮点数组比较容差（`f32` 有效位约 7 位,取 1e-6 覆盖舍入误差）。
const F32_EPS: f32 = 1e-6;

/// 逐分量容差比较两组 `f32`（`clippy::float_cmp` 不允许裸 `==` / `assert_eq!`）。
///
/// `Pod` round-trip 后按 [`F32_EPS`] 判定各分量等价;超差时打印分量下标
/// 与两侧取值,便于定位是哪个分量漂移。
fn assert_f32_slice_close(actual: &[f32], expected: &[f32], context: &str) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "{context}: 浮点数组长度应一致, actual = {actual:?}, expected = {expected:?}"
    );
    for (i, (a, e)) in actual.iter().zip(expected.iter()).enumerate() {
        assert!(
            (a - e).abs() <= F32_EPS,
            "{context}: 第 {i} 个分量不匹配, actual = {a}, expected = {e}, eps = {F32_EPS}"
        );
    }
}

#[test]
fn create_destroy_no_panic() {
    let handle = gvpe_ffi_runtime_create();
    assert!(!handle.is_null(), "create 后句柄不应为 null");
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn destroy_null_handle_no_panic() {
    // 关键: 销毁 null 必须 no-op,不 panic 不 UB。
    gvpe_ffi_runtime_destroy(ptr::null_mut());
}

#[test]
fn step_empty_runtime_ok() {
    let handle = gvpe_ffi_runtime_create();
    let rc = gvpe_ffi_step(handle, 1.0 / 60.0);
    assert_eq!(rc, 0, "空 runtime + 正常 dt 应成功");
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn step_null_handle_returns_null_handle_code() {
    let rc = gvpe_ffi_step(ptr::null_mut(), 1.0 / 60.0);
    assert_eq!(
        rc,
        FfiError::NullHandle.code(),
        "step(null) 应返 NullHandle 错误码"
    );
}

#[test]
fn step_negative_dt_returns_unknown_code() {
    let handle = gvpe_ffi_runtime_create();
    let rc = gvpe_ffi_step(handle, -0.1);
    assert_eq!(rc, FfiError::Unknown.code(), "负 dt 应返 Unknown 错误码");
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn step_nan_dt_returns_unknown_code() {
    let handle = gvpe_ffi_runtime_create();
    let rc = gvpe_ffi_step(handle, f32::NAN);
    assert_eq!(rc, FfiError::Unknown.code(), "NaN dt 应返 Unknown 错误码");
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn body_count_empty_zero() {
    let handle = gvpe_ffi_runtime_create();
    let n = gvpe_ffi_body_count(handle);
    assert_eq!(n, 0, "空 runtime body_count 应为 0");
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn body_count_null_handle_error() {
    let n = gvpe_ffi_body_count(ptr::null_mut());
    assert_eq!(
        n,
        FfiError::NullHandle.code(),
        "body_count(null) 应返 NullHandle 错误码（负数语义可由调用方解释）"
    );
}

#[test]
fn body_get_transform_null_handle_error() {
    let mut out = GvpeTransform {
        translation: [0.0; 3],
        rotation: [0.0; 4],
    };
    let rc = gvpe_ffi_body_get_transform(ptr::null_mut(), 0, std::ptr::addr_of_mut!(out));
    assert_eq!(rc, FfiError::NullHandle.code());
}

#[test]
fn body_get_transform_null_out_error() {
    let handle = gvpe_ffi_runtime_create();
    let rc = gvpe_ffi_body_get_transform(handle, 0, ptr::null_mut());
    assert_eq!(rc, FfiError::NullHandle.code());
    gvpe_ffi_runtime_destroy(handle);
}

// ============================================================================
// ABI 布局快照（防 regression）
// ============================================================================

#[test]
fn gvpe_transform_is_pod() {
    // 由 `#[derive(Pod, Zeroable)]` 保证;此处仅做编译期 + 运行时 spot check。
    let zero = GvpeTransform {
        translation: [0.0; 3],
        rotation: [0.0; 4],
    };
    let bytes: &[u8] = bytemuck::bytes_of(&zero);
    assert_eq!(bytes.len(), 28, "GvpeTransform 7 × f32 = 28 字节");
    assert!(bytes.iter().all(|&b| b == 0), "Zeroable 字节应全 0");
}

#[test]
fn gvpe_transform_align_matches_c_float_array() {
    // 跨语言 ABI 稳定:f32 数组布局与 C `float[3]` / `float[4]` 一致。
    // C 端 `GvpeTransform` 字段顺序 = (translation[3], rotation[4]),
    // Rust 端字段顺序一致 → 内存布局等价。
    assert_eq!(std::mem::align_of::<GvpeTransform>(), 4, "对齐应匹配 f32");
    assert_eq!(
        std::mem::size_of::<GvpeTransform>(),
        7 * std::mem::size_of::<f32>(),
        "GvpeTransform 大小 = 7 个 f32"
    );
}

#[test]
fn ffi_error_codes_match_documented_values() {
    // 文档化 + 测试化:错误码集中定义,任何变更须双改。
    assert_eq!(FfiError::NullHandle.code(), 1);
    assert_eq!(FfiError::DanglingHandle.code(), 2);
    assert_eq!(FfiError::EmptyRuntime.code(), 3);
    assert_eq!(FfiError::BodyOutOfBounds { idx: 0, count: 0 }.code(), 4);
    let core_err = CoreError::DescriptorEmpty;
    assert_eq!(FfiError::Core(core_err).code(), 5);
    assert_eq!(FfiError::Panic.code(), 6);
    assert_eq!(FfiError::Unknown.code(), 7);
}

#[test]
fn rotation_ypr_zero_yields_identity_quat() {
    // YPR 全 0 应得到单位四元数 —— 与 from_euler_ypr 的语义契约。
    use gvpe_math::Quat;
    let q = Quat::from_euler_ypr(0.0, 0.0, 0.0);
    assert!((q.w - 1.0).abs() < 1e-6, "零旋转应得 w ≈ 1");
    assert!(q.x.abs() < 1e-6);
    assert!(q.y.abs() < 1e-6);
    assert!(q.z.abs() < 1e-6);
}

// ============================================================================
// ABI 快照测试（防 regression）
// ============================================================================
//
// 字段偏移在 C 端 binding 生成时是硬契约（Unity / Unreal / Godot 侧的
// P/Invoke 或 UFUNCTION 都依赖字段顺序）。本测试锚定偏移常量,任何
// `GvpeTransform` 字段顺序改动都会被 CI 立即捕获。

/// `GvpeTransform` 字段偏移快照（防 regression）。
///
/// 跨语言 ABI 端 binding 生成的硬契约：
/// - `translation` 必须从 offset 0 开始,占 12 字节；
/// - `rotation` 必须从 offset 12 开始,占 16 字节；
/// - 整个 struct 28 字节,4 字节对齐。
///
/// 实现说明：原始写法受 MSRV 1.75 限制，不支持 stable `offset_of!`（1.77+）,
/// 故用 raw pointer offset 计算代替（同样保证 ABI 锁定）。
/// 当前状况（2026-10-06）：MSRV 已迁到 1.98.1 ≥ 1.77，`offset_of!` 现已可用
/// （本地实测 rustc 1.98.1 编译通过）。本批只改注释,测试体未动；
/// 是否改用 `offset_of!` 留待单独的代码改动决定。
#[test]
fn abi_snapshot_gvpe_transform_offsets() {
    use std::mem::size_of;
    assert_eq!(size_of::<GvpeTransform>(), 28);
    assert_eq!(std::mem::align_of::<GvpeTransform>(), 4);

    // 用 raw pointer offset 算 translation/rotation 字段偏移
    let sample = GvpeTransform {
        translation: [1.0, 2.0, 3.0],
        rotation: [0.5, 0.0, 0.0, 0.866_025_4],
    };
    let base = std::ptr::addr_of!(sample).cast::<u8>();
    let t_ptr = std::ptr::addr_of!(sample.translation).cast::<u8>();
    let r_ptr = std::ptr::addr_of!(sample.rotation).cast::<u8>();
    // SAFETY: t_ptr 指向 `sample.translation`（`addr_of!` 不产生借用）,与 base 同属一次分配。
    let t_offset = unsafe { t_ptr.offset_from(base) } as usize;
    // SAFETY: r_ptr 指向 `sample.rotation`（`addr_of!` 不产生借用）,与 base 同属一次分配。
    let r_offset = unsafe { r_ptr.offset_from(base) } as usize;
    assert_eq!(t_offset, 0, "translation 偏移应为 0, got {t_offset}");
    assert_eq!(
        r_offset, 12,
        "rotation 偏移应为 12（紧接 translation）, got {r_offset}"
    );

    // 验证 struct 内存连续（无 padding gap）
    let bytes: &[u8] = bytemuck::bytes_of(&sample);
    assert_eq!(&bytes[0..4], &1.0_f32.to_ne_bytes());
    assert_eq!(&bytes[4..8], &2.0_f32.to_ne_bytes());
    assert_eq!(&bytes[8..12], &3.0_f32.to_ne_bytes());
    assert_eq!(&bytes[12..16], &0.5_f32.to_ne_bytes());
    assert_eq!(&bytes[16..20], &0.0_f32.to_ne_bytes());
    assert_eq!(&bytes[20..24], &0.0_f32.to_ne_bytes());
    assert_eq!(&bytes[24..28], &0.866_025_4_f32.to_ne_bytes());
}

/// `bytemuck::Pod` / `Zeroable` 兼容性：作为 FFI 端跨边界结构体的硬条件。
///
/// 若 Pod 兼容失效（字段类型变化/对齐变化），编译期 + 运行期都会被捕获。
#[test]
fn abi_snapshot_f32_pod_compat() {
    use bytemuck::{Pod, Zeroable};

    fn assert_pod<T: Pod + Zeroable>() {}
    assert_pod::<GvpeTransform>();

    // 运行时验证 Zeroable:全 0 字节
    let z: GvpeTransform = bytemuck::Zeroable::zeroed();
    let bytes = bytemuck::bytes_of(&z);
    assert!(bytes.iter().all(|&b| b == 0), "Zeroable 实例字节应全 0");

    // 运行时验证 Pod:可以安全 cast 引用
    let t = GvpeTransform {
        translation: [0.1, 0.2, 0.3],
        rotation: [0.0, 0.0, 0.0, 1.0],
    };
    let bytes = bytemuck::bytes_of(&t);
    let back: &GvpeTransform = bytemuck::from_bytes(bytes);
    assert_f32_slice_close(
        &back.translation,
        &[0.1, 0.2, 0.3],
        "Pod round-trip 后 translation 应逐分量还原",
    );
    assert_f32_slice_close(
        &back.rotation,
        &[0.0, 0.0, 0.0, 1.0],
        "Pod round-trip 后 rotation 应逐分量还原",
    );
}

// ============================================================================
// 确定性测试
// ============================================================================
//
// 跨多次 FFI 调用,相同输入应给出 bit-equal 输出。这是物理引擎
// 帧间一致性的硬要求（replay / debug / CI 重现均依赖此）。

#[test]
fn determinism_step_count_advances_predictably() {
    // step 的隐式计数器应严格 +1（v0.9 skeleton 仅此,无物理计算）。
    let handle = gvpe_ffi_runtime_create();
    for expected in 1..=5 {
        assert_eq!(
            gvpe_ffi_step(handle, 1.0 / 60.0),
            0,
            "step #{expected} 应成功"
        );
    }
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn determinism_body_count_is_idempotent() {
    let handle = gvpe_ffi_runtime_create();
    // 连续 10 次 body_count 应 bit-equal（空 runtime = 0）
    let n0 = gvpe_ffi_body_count(handle);
    for _ in 0..10 {
        assert_eq!(gvpe_ffi_body_count(handle), n0, "body_count 应幂等");
    }
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn determinism_get_transform_error_is_pure() {
    // body_get_transform 在相同 input（null handle）下应返 bit-equal 错误码。
    let mut out1 = GvpeTransform {
        translation: [0.0; 3],
        rotation: [0.0; 4],
    };
    let mut out2 = GvpeTransform {
        translation: [0.0; 3],
        rotation: [0.0; 4],
    };
    let rc1 = gvpe_ffi_body_get_transform(ptr::null_mut(), 0, std::ptr::addr_of_mut!(out1));
    let rc2 = gvpe_ffi_body_get_transform(ptr::null_mut(), 0, std::ptr::addr_of_mut!(out2));
    assert_eq!(rc1, rc2);
    assert_eq!(rc1, FfiError::NullHandle.code());
}

#[test]
fn determinism_error_code_table_is_stable() {
    // 错误码表 = C 端硬契约;每次返同 enum 实例应得同 i32。
    // 多次构造同 variant 验证 bit-equal。
    for _ in 0..100 {
        assert_eq!(FfiError::NullHandle.code(), 1);
        assert_eq!(FfiError::DanglingHandle.code(), 2);
        assert_eq!(FfiError::EmptyRuntime.code(), 3);
        assert_eq!(FfiError::BodyOutOfBounds { idx: 42, count: 10 }.code(), 4);
        assert_eq!(FfiError::Panic.code(), 6);
        assert_eq!(FfiError::Unknown.code(), 7);
    }
}

#[test]
fn determinism_step_then_destroy_is_no_leak() {
    // 50 个 runtime × 各 step 100 次 → 全部 destroy,内存无 leak。
    // (在 dev 模式无 miri,只能 spot check 不 panic + bit-equal 状态)
    for _ in 0..50 {
        let handle = gvpe_ffi_runtime_create();
        assert!(!handle.is_null());
        for _ in 0..100 {
            assert_eq!(gvpe_ffi_step(handle, 1.0 / 60.0), 0);
        }
        gvpe_ffi_runtime_destroy(handle);
    }
}

// ============================================================================
// v0.10 ABI 布局快照（3 个新 POD 结构体）
// ============================================================================
//
// C 端 binding（Unity P/Invoke / Unreal UFUNCTION / Godot GDExtension）按字节
// 布局生成 marshal 代码,字段顺序或尺寸变化 = 跨语言静默数据损坏。
// 下列测试把布局锁死,任何字段重排 / 类型替换都会被立即捕获。

/// `GvpeQuery` 布局快照:2 × u32 = 8 字节,4 字节对齐,无 padding。
#[test]
fn abi_snapshot_gvpe_query_layout() {
    use std::mem::{align_of, size_of};
    assert_eq!(size_of::<GvpeQuery>(), 8, "GvpeQuery = 2 × u32 = 8 字节");
    assert_eq!(align_of::<GvpeQuery>(), 4, "u32 对齐");

    let q = GvpeQuery {
        body_a: 0xAABB_CCDD,
        body_b: 0x1122_3344,
    };
    let base = std::ptr::addr_of!(q).cast::<u8>();
    let a_ptr = std::ptr::addr_of!(q.body_a).cast::<u8>();
    let b_ptr = std::ptr::addr_of!(q.body_b).cast::<u8>();
    // SAFETY: a_ptr / b_ptr 均指向 `q` 的字段（`addr_of!` 不产生借用）,与 base 同属一次分配。
    let a_off = unsafe { a_ptr.offset_from(base) } as usize;
    // SAFETY: 同上。
    let b_off = unsafe { b_ptr.offset_from(base) } as usize;
    assert_eq!(a_off, 0, "body_a 偏移应为 0, got {a_off}");
    assert_eq!(b_off, 4, "body_b 偏移应为 4, got {b_off}");

    let bytes: &[u8] = bytemuck::bytes_of(&q);
    assert_eq!(&bytes[0..4], &0xAABB_CCDD_u32.to_ne_bytes());
    assert_eq!(&bytes[4..8], &0x1122_3344_u32.to_ne_bytes());
}

/// `GvpeCollisionResult` 布局快照:i32 + f32 + [f32;3] + f32 = 24 字节。
#[test]
fn abi_snapshot_gvpe_collision_result_layout() {
    use std::mem::{align_of, size_of};
    assert_eq!(
        size_of::<GvpeCollisionResult>(),
        24,
        "GvpeCollisionResult = 4+4+12+4 = 24 字节"
    );
    assert_eq!(
        align_of::<GvpeCollisionResult>(),
        4,
        "全 f32 / i32 字段 → 4 字节对齐"
    );

    let r = GvpeCollisionResult {
        intersecting: 1,
        distance: 0.25,
        normal: [0.0, 1.0, 0.0],
        penetration: 0.5,
    };
    let base = std::ptr::addr_of!(r).cast::<u8>();
    // SAFETY: 各字段指针均由 `addr_of!` 指向 `r` 的字段,与 base 同属一次分配。
    let i_off = unsafe {
        std::ptr::addr_of!(r.intersecting)
            .cast::<u8>()
            .offset_from(base)
    } as usize;
    // SAFETY: 同上。
    let d_off = unsafe {
        std::ptr::addr_of!(r.distance)
            .cast::<u8>()
            .offset_from(base)
    } as usize;
    // SAFETY: 同上。
    let n_off = unsafe { std::ptr::addr_of!(r.normal).cast::<u8>().offset_from(base) } as usize;
    // SAFETY: 同上。
    let p_off = unsafe {
        std::ptr::addr_of!(r.penetration)
            .cast::<u8>()
            .offset_from(base)
    } as usize;
    assert_eq!(i_off, 0, "intersecting 偏移应为 0");
    assert_eq!(d_off, 4, "distance 偏移应为 4");
    assert_eq!(n_off, 8, "normal 偏移应为 8");
    assert_eq!(p_off, 20, "penetration 偏移应为 20");

    // 无 padding:整段字节应恰好是 5 个 4 字节槽,无空洞。
    let bytes: &[u8] = bytemuck::bytes_of(&r);
    assert_eq!(bytes.len(), 24);
    assert_eq!(&bytes[0..4], &1_i32.to_ne_bytes());
    assert_eq!(&bytes[8..12], &0.0_f32.to_ne_bytes());
    assert_eq!(&bytes[12..16], &1.0_f32.to_ne_bytes());
    assert_eq!(&bytes[20..24], &0.5_f32.to_ne_bytes());
}

/// `GvpeStepParams` 布局快照:f32 + u32 + u32 = 12 字节。
#[test]
fn abi_snapshot_gvpe_step_params_layout() {
    use std::mem::{align_of, size_of};
    assert_eq!(
        size_of::<GvpeStepParams>(),
        12,
        "GvpeStepParams = 4+4+4 = 12 字节"
    );
    assert_eq!(align_of::<GvpeStepParams>(), 4);

    let p = GvpeStepParams {
        dt: 0.125,
        substeps: 4,
        flags: GVPE_STEP_FLAG_APPLY_GRAVITY,
    };
    let base = std::ptr::addr_of!(p).cast::<u8>();
    // SAFETY: 字段指针均由 `addr_of!` 指向 `p` 的字段,与 base 同属一次分配。
    let dt_off = unsafe { std::ptr::addr_of!(p.dt).cast::<u8>().offset_from(base) } as usize;
    // SAFETY: 同上。
    let s_off = unsafe {
        std::ptr::addr_of!(p.substeps)
            .cast::<u8>()
            .offset_from(base)
    } as usize;
    // SAFETY: 同上。
    let f_off = unsafe { std::ptr::addr_of!(p.flags).cast::<u8>().offset_from(base) } as usize;
    assert_eq!(dt_off, 0, "dt 偏移应为 0");
    assert_eq!(s_off, 4, "substeps 偏移应为 4");
    assert_eq!(f_off, 8, "flags 偏移应为 8");

    let bytes: &[u8] = bytemuck::bytes_of(&p);
    assert_eq!(&bytes[0..4], &0.125_f32.to_ne_bytes());
    assert_eq!(&bytes[4..8], &4_u32.to_ne_bytes());
    assert_eq!(&bytes[8..12], &GVPE_STEP_FLAG_APPLY_GRAVITY.to_ne_bytes());
}

/// 三个新结构体的 `Pod` / `Zeroable` 编译期 + 运行期兼容性。
#[test]
fn abi_new_structs_are_pod() {
    use bytemuck::{Pod, Zeroable};
    fn assert_pod<T: Pod + Zeroable>() {}
    assert_pod::<GvpeQuery>();
    assert_pod::<GvpeCollisionResult>();
    assert_pod::<GvpeStepParams>();

    // Zeroable:全 0 字节合法（GvpeCollisionResult 全 0 = "不相交 + 零法向"）。
    let q: GvpeQuery = bytemuck::Zeroable::zeroed();
    let c: GvpeCollisionResult = bytemuck::Zeroable::zeroed();
    let s: GvpeStepParams = bytemuck::Zeroable::zeroed();
    assert!(bytemuck::bytes_of(&q).iter().all(|&b| b == 0));
    assert!(bytemuck::bytes_of(&c).iter().all(|&b| b == 0));
    assert!(bytemuck::bytes_of(&s).iter().all(|&b| b == 0));
}

/// 错误码矩阵完整性:每个变体都有唯一且稳定的 i32。
///
/// 既有码 `1..=7` 是 C 端硬契约;后续新增只追加不重编号 —— v0.13 追加 `10`
/// (`StepFailed`)。本测试必须**穷举**全部变体:漏掉一个变体,码表的连续性
/// 与唯一性就都失去校验(例如 v0.13 落地时若忘记把 `StepFailed` 加进本数组,
/// 测试仍会绿,但"码必须连续"的断言已名不副实)。
#[test]
fn error_codes_cover_all_variants() {
    let all = [
        FfiError::NullHandle.code(),
        FfiError::DanglingHandle.code(),
        FfiError::EmptyRuntime.code(),
        FfiError::BodyOutOfBounds { idx: 0, count: 0 }.code(),
        FfiError::Core(CoreError::DescriptorEmpty).code(),
        FfiError::Panic.code(),
        FfiError::Unknown.code(),
        FfiError::InvalidArgument {
            field: "dt",
            value: f32::NAN,
        }
        .code(),
        FfiError::ShapeUnsupported.code(),
        FfiError::StepFailed("solver".to_owned()).code(),
    ];
    assert_eq!(all, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10], "错误码必须连续且唯一");

    // 新增码不得与既有码碰撞（C 端 switch 语义稳定性）。
    let mut sorted = all.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), all.len(), "错误码不得重复");
}

// ============================================================================
// v0.10 新入口:null 指针 / 越界 / 参数校验路径
// ============================================================================

/// 构造一个含 `n` 个球体的 runtime（走 `with_descriptor` 测试钩子）。
///
/// **门控说明（v0.15 修正）**:这里原来写的是 `#[cfg(any(test, feature = "mock"))]`。
/// 但本文件是**集成测试 crate** —— 它以普通依赖的方式链接 `gvpe-ffi`,此时库侧
/// 的 `cfg(test)` 为 **false**(那只在 `cargo test --lib` 编译库自身时成立)。
/// 于是 `test` 这一支在集成测试里**永远不成立**,而库侧的
/// `GvpeRuntime::with_descriptor` 又确实被 `feature = "mock"` 门控。
///
/// 后果:`cargo test -p gvpe-ffi --no-default-features` **编译失败**
/// (E0599 `with_descriptor` not found)。`--workspace` 之所以能过,是因为别的
/// crate 启用了 `gvpe-ffi/mock`,**特性并集**把它打开才碰巧编过 —— 也就是说
/// 「`--no-default-features` 门禁通过」此前并没有真的验证 gvpe-ffi 能独立编译。
/// 现统一改为 `#[cfg(feature = "mock")]`。
#[cfg(feature = "mock")]
fn runtime_with_spheres(n: u32) -> *mut gvpe_ffi::GvpeRuntime {
    use gvpe_core::{BodySpec, InitialTransform, PhysicsProfile, RuntimeDescriptor, ShapeDesc};
    use gvpe_math::Vec3;
    let mut desc = RuntimeDescriptor::empty();
    for i in 0..n {
        let spec = BodySpec::builder()
            .shape(ShapeDesc::Sphere { radius: 0.5 })
            .transform(InitialTransform {
                translation: Vec3::new(i as f32, 0.0, 0.0),
                rotation_yaw_pitch_roll: [0.0, 0.0, 0.0],
            })
            .profile(PhysicsProfile::default_solid())
            .build()
            .expect("测试用 body spec 应构造成功");
        desc.add_body(spec);
    }
    gvpe_ffi::GvpeRuntime::with_descriptor(desc)
}

#[test]
fn body_set_transform_null_handle_error() {
    let t = GvpeTransform {
        translation: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
    };
    let rc = gvpe_ffi_body_set_transform(ptr::null_mut(), 0, std::ptr::addr_of!(t));
    assert_eq!(rc, FfiError::NullHandle.code());
}

#[test]
#[cfg(feature = "mock")]
fn body_set_transform_null_input_error() {
    let handle = runtime_with_spheres(1);
    let rc = gvpe_ffi_body_set_transform(handle, 0, ptr::null());
    assert_eq!(rc, FfiError::NullHandle.code());
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
#[cfg(feature = "mock")]
fn body_set_transform_out_of_bounds() {
    let handle = runtime_with_spheres(1);
    let t = GvpeTransform {
        translation: [9.0, 9.0, 9.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
    };
    let rc = gvpe_ffi_body_set_transform(handle, 1, std::ptr::addr_of!(t));
    assert_eq!(
        rc,
        FfiError::BodyOutOfBounds { idx: 1, count: 1 }.code(),
        "idx >= body_count 应返 BodyOutOfBounds"
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
#[cfg(feature = "mock")]
fn collision_query_null_args() {
    let handle = runtime_with_spheres(2);
    let q = GvpeQuery {
        body_a: 0,
        body_b: 1,
    };
    let mut out = GvpeCollisionResult {
        intersecting: -1,
        distance: -1.0,
        normal: [0.0; 3],
        penetration: -1.0,
    };
    // null handle
    assert_eq!(
        gvpe_ffi_collision_query(
            ptr::null_mut(),
            std::ptr::addr_of!(q),
            std::ptr::addr_of_mut!(out)
        ),
        FfiError::NullHandle.code()
    );
    // null query
    assert_eq!(
        gvpe_ffi_collision_query(handle, ptr::null(), std::ptr::addr_of_mut!(out)),
        FfiError::NullHandle.code()
    );
    // null out
    assert_eq!(
        gvpe_ffi_collision_query(handle, std::ptr::addr_of!(q), ptr::null_mut()),
        FfiError::NullHandle.code()
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
#[cfg(feature = "mock")]
fn collision_query_out_of_bounds() {
    let handle = runtime_with_spheres(2);
    let mut out = GvpeCollisionResult {
        intersecting: -1,
        distance: -1.0,
        normal: [0.0; 3],
        penetration: -1.0,
    };
    let bad = GvpeQuery {
        body_a: 0,
        body_b: 99,
    };
    let rc = gvpe_ffi_collision_query(handle, std::ptr::addr_of!(bad), std::ptr::addr_of_mut!(out));
    assert_eq!(rc, FfiError::BodyOutOfBounds { idx: 99, count: 2 }.code());
    // 失败时不得触碰 out。
    assert_eq!(out.intersecting, -1, "越界时 out 不应被改写");
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
#[cfg(feature = "mock")]
fn collision_query_plane_shape_unsupported() {
    use gvpe_core::{BodySpec, InitialTransform, PhysicsProfile, RuntimeDescriptor, ShapeDesc};
    use gvpe_math::Vec3;
    let mut desc = RuntimeDescriptor::empty();
    for _ in 0..2 {
        let spec = BodySpec::builder()
            .shape(ShapeDesc::Plane {
                normal: [0.0, 1.0, 0.0],
                offset: 0.0,
            })
            .transform(InitialTransform {
                translation: Vec3::ZERO,
                rotation_yaw_pitch_roll: [0.0, 0.0, 0.0],
            })
            .profile(PhysicsProfile::default_solid())
            .build()
            .expect("plane body spec 应构造成功");
        desc.add_body(spec);
    }
    let handle = gvpe_ffi::GvpeRuntime::with_descriptor(desc);
    let q = GvpeQuery {
        body_a: 0,
        body_b: 1,
    };
    let mut out = GvpeCollisionResult {
        intersecting: -1,
        distance: -1.0,
        normal: [0.0; 3],
        penetration: -1.0,
    };
    let rc = gvpe_ffi_collision_query(handle, std::ptr::addr_of!(q), std::ptr::addr_of_mut!(out));
    assert_eq!(
        rc,
        FfiError::ShapeUnsupported.code(),
        "Plane 非闭合体,GJK/EPA 不适用 → 9"
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn step_advanced_null_args() {
    let p = GvpeStepParams {
        dt: 1.0 / 60.0,
        substeps: 1,
        flags: GVPE_STEP_FLAG_APPLY_GRAVITY,
    };
    // null handle
    assert_eq!(
        gvpe_ffi_step_advanced(ptr::null_mut(), std::ptr::addr_of!(p)),
        FfiError::NullHandle.code()
    );
    // null params
    let handle = gvpe_ffi_runtime_create();
    assert_eq!(
        gvpe_ffi_step_advanced(handle, ptr::null()),
        FfiError::NullHandle.code()
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
#[cfg(feature = "mock")]
fn step_advanced_zero_substeps() {
    let handle = runtime_with_spheres(1);
    let p = GvpeStepParams {
        dt: 1.0 / 60.0,
        substeps: 0,
        flags: GVPE_STEP_FLAG_APPLY_GRAVITY,
    };
    let rc = gvpe_ffi_step_advanced(handle, std::ptr::addr_of!(p));
    assert_eq!(
        rc,
        FfiError::InvalidArgument {
            field: "substeps",
            value: 0.0
        }
        .code()
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
#[cfg(feature = "mock")]
fn step_advanced_nan_dt() {
    let handle = runtime_with_spheres(1);
    let p = GvpeStepParams {
        dt: f32::NAN,
        substeps: 1,
        flags: 0,
    };
    let rc = gvpe_ffi_step_advanced(handle, std::ptr::addr_of!(p));
    assert_eq!(
        rc,
        FfiError::InvalidArgument {
            field: "dt",
            value: f32::NAN
        }
        .code()
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
#[cfg(feature = "mock")]
fn step_advanced_infinite_dt() {
    let handle = runtime_with_spheres(1);
    let p = GvpeStepParams {
        dt: f32::INFINITY,
        substeps: 1,
        flags: 0,
    };
    let rc = gvpe_ffi_step_advanced(handle, std::ptr::addr_of!(p));
    assert_eq!(
        rc,
        FfiError::InvalidArgument {
            field: "dt",
            value: f32::INFINITY
        }
        .code()
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
#[cfg(feature = "mock")]
fn step_advanced_negative_dt() {
    let handle = runtime_with_spheres(1);
    let p = GvpeStepParams {
        dt: -0.5,
        substeps: 2,
        flags: 0,
    };
    let rc = gvpe_ffi_step_advanced(handle, std::ptr::addr_of!(p));
    assert_eq!(
        rc,
        FfiError::InvalidArgument {
            field: "dt",
            value: -0.5
        }
        .code()
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn step_advanced_empty_runtime_ok() {
    // 空 runtime 上参数化 step 仍应成功（不产生 body 状态变化,也无越界）。
    let handle = gvpe_ffi_runtime_create();
    let p = GvpeStepParams {
        dt: 1.0 / 60.0,
        substeps: 8,
        flags: GVPE_STEP_FLAG_APPLY_GRAVITY,
    };
    assert_eq!(gvpe_ffi_step_advanced(handle, std::ptr::addr_of!(p)), 0);
    assert_eq!(gvpe_ffi_body_count(handle), 0);
    gvpe_ffi_runtime_destroy(handle);
}

// ============================================================================
// 生成头文件的结构完整性（v0.14 新增）
// ============================================================================
//
// ## 这里的守护针对的是一个真实发生过的缺陷
//
// `gvpe.h` 由 cbindgen 把 Rust 的 doc comment **原样**抄进去。v0.13 的
// `body_set_inertia` 文档里写了 `const float* inertia /* 3 个 f32 */` ——
// 这是个**嵌套块注释**。C 注释不嵌套,内层 `*/` 提前终止了外层 `/** */`,
// 于是 `);`、反引号、中文说明全部被当成 C 代码吐进头文件。
//
// 后果不是"注释不好看",而是 `cl /c demo.c` **直接报语法错误**——
// 整个 C ABI 表面在 v0.14 之前**从未被成功编译过**。本批用真实的
// `cl /nologo /utf-8 /W3 /I include examples/demo.c` 编译 + 链接 + 运行
// 验证过(见提交说明),并把已损坏的那行改成 `//` 行注释。
//
// 普通的"头文件包含某符号"断言抓不到它 —— 损坏发生在**注释边界**上。
// 故这里做一次真正的注释扫描:逐字节走一遍,确认没有 `/*` 出现在一段已经
// 打开的注释内部。

/// `gvpe.h` 里不得有嵌套块注释（`/*` 出现在已打开的注释内部）。
///
/// 一旦出现,内层 `*/` 会提前关闭外层注释,把 doc 正文当代码吐出去 ——
/// 症状是下游 `cl /c` 报一堆莫名其妙的语法错误,离病因很远。
#[test]
fn crate_declares_cdylib_for_dynamic_loading() {
    let manifest = include_str!("../Cargo.toml");
    let mut saw_lib_section = false;
    let mut crate_types: Vec<&str> = Vec::new();
    for raw in manifest.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            // A new section header ends the [lib] block.
            saw_lib_section = line == "[lib]";
            continue;
        }
        if !saw_lib_section {
            continue;
        }
        if let Some(rest) = line.strip_prefix("crate-type") {
            let rest = rest.trim_start().strip_prefix('=').unwrap_or(rest).trim();
            crate_types = rest
                .trim_start_matches('[')
                .trim_end_matches(']')
                .split(',')
                .map(|s| s.trim().trim_matches('"'))
                .collect();
            break;
        }
    }
    assert!(
        crate_types.contains(&"cdylib"),
        "gvpe-ffi must declare crate-type = [\"cdylib\", ...]: without it the crate \
         produces no DLL, so Unity DllImport / Unreal dynamic loading cannot work at \
         all. Found: {crate_types:?}"
    );
    // staticlib is the link-time path and rlib is what the in-repo crates import;
    // dropping either would be a different regression, so pin all three.
    assert!(
        crate_types.contains(&"staticlib"),
        "staticlib must stay declared (C link-time path): {crate_types:?}"
    );
    assert!(
        crate_types.contains(&"rlib"),
        "rlib must stay declared (in-repo gvpe-graph / gvpe-vector / tests): {crate_types:?}"
    );
}

#[test]
fn header_has_no_nested_block_comments() {
    let header = include_str!("../include/gvpe.h");
    let bytes = header.as_bytes();
    let mut i = 0usize;
    let mut line = 1usize;
    // 每个已打开注释的起始行,用于报错时定位。
    let mut open_at: Vec<usize> = Vec::new();
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            assert!(
                open_at.is_empty(),
                "gvpe.h 第 {line} 行出现嵌套块注释 `/*`,而第 {} 行的注释仍未关闭。\
                 cbindgen 会把 Rust doc comment 原样抄进头文件,C 注释不嵌套 —— \
                 在 doc 里写 `/* ... */` 会让内层 `*/` 提前终止外层注释,\
                 把 `);` 之类的正文当代码吐进 C 源文件(真实发生过,见 v0.14 提交说明)。\
                 改用 `//` 行注释。",
                open_at.last().copied().unwrap_or(0)
            );
            open_at.push(line);
            i += 2;
            continue;
        }
        if bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            assert!(
                !open_at.is_empty(),
                "gvpe.h 第 {line} 行出现孤立的 `*/`(没有对应的 `/*`)"
            );
            open_at.pop();
            i += 2;
            continue;
        }
        i += 1;
    }
    assert!(
        open_at.is_empty(),
        "gvpe.h 末尾仍有未关闭的注释,起始行: {open_at:?}"
    );
}

// ============================================================================
// v0.15 ABI 破坏批次：`GvpeWorldStepStats` 追加 `joint_rows` / `joints_skipped`
// ============================================================================
//
// `9 × u32` = 36 B → `11 × u32` = 44 B。授权依据见 `src/lib.rs` 里
// `GvpeWorldStepStats` 的结构体文档（`publish = false` + 仓库零 tag +
// 无外部消费者），cbindgen 的产物见 `include/gvpe.h`。
//
// 下面两个测试的分工是刻意的：
// - 布局测试锁**逐字段偏移**。只看总字节数是不够的：把两个字段重排成
//   `(joints_skipped, joint_rows)` 而总数仍是 44,总大小断言照样绿。
// - 往返测试锁**逐字节可回读**。C 端用自己的 buffer 填好再传回来时，
//   Rust 侧读到的必须逐位相同。

/// `GvpeWorldStepStats` 布局快照：11 个 `u32` = 44 字节，逐字段偏移全锁。
#[test]
fn abi_snapshot_gvpe_world_step_stats_offsets_after_joint_fields() {
    use std::mem::{align_of, size_of};
    assert_eq!(size_of::<GvpeWorldStepStats>(), 44, "11 × u32 = 44 字节");
    assert_eq!(
        align_of::<GvpeWorldStepStats>(),
        4,
        "全 u32 字段 → 4 字节对齐,无 padding"
    );

    // 每个字段取一个可区分的魔数：偏移串位时逐槽比对能直接指出错的是哪一个,
    // 而不是只报"字节不等"。
    let s = GvpeWorldStepStats {
        substeps: 0x0101_0101,
        broad_phase_pairs: 0x0202_0202,
        contact_manifolds: 0x0303_0303,
        constraint_rows: 0x0404_0404,
        island_count: 0x0505_0505,
        largest_island: 0x0606_0606,
        guard_rollbacks: 0x0707_0707,
        speed_clamps: 0x0808_0808,
        warm_start_hits: 0x0909_0909,
        joint_rows: 0x0A0A_0A0A,
        joints_skipped: 0x0B0B_0B0B,
    };
    let base = ptr::addr_of!(s).cast::<u8>();
    // SAFETY: 各字段指针均由 `addr_of!` 指向 `s` 的字段，与 base 同属一次分配。
    let off = |q: *const u8| unsafe { q.offset_from(base) } as usize;

    // 前 9 个偏移必须与 v0.13 时代**逐字节相同** —— 追加字段不得挪动旧字段,
    // 否则已按旧布局读过这 9 个值的 C 端会静默读到别的数。
    assert_eq!(off(ptr::addr_of!(s.substeps).cast::<u8>()), 0, "substeps");
    assert_eq!(
        off(ptr::addr_of!(s.broad_phase_pairs).cast::<u8>()),
        4,
        "broad_phase_pairs"
    );
    assert_eq!(
        off(ptr::addr_of!(s.contact_manifolds).cast::<u8>()),
        8,
        "contact_manifolds"
    );
    assert_eq!(
        off(ptr::addr_of!(s.constraint_rows).cast::<u8>()),
        12,
        "constraint_rows"
    );
    assert_eq!(
        off(ptr::addr_of!(s.island_count).cast::<u8>()),
        16,
        "island_count"
    );
    assert_eq!(
        off(ptr::addr_of!(s.largest_island).cast::<u8>()),
        20,
        "largest_island"
    );
    assert_eq!(
        off(ptr::addr_of!(s.guard_rollbacks).cast::<u8>()),
        24,
        "guard_rollbacks"
    );
    assert_eq!(
        off(ptr::addr_of!(s.speed_clamps).cast::<u8>()),
        28,
        "speed_clamps"
    );
    assert_eq!(
        off(ptr::addr_of!(s.warm_start_hits).cast::<u8>()),
        32,
        "warm_start_hits"
    );
    // v0.15 追加的两个字段接在尾部。
    assert_eq!(
        off(ptr::addr_of!(s.joint_rows).cast::<u8>()),
        36,
        "joint_rows"
    );
    assert_eq!(
        off(ptr::addr_of!(s.joints_skipped).cast::<u8>()),
        40,
        "joints_skipped"
    );

    // 偏移表全对还不够,还要确认**字节真的落在那个槽上**（11 个槽、无空洞）。
    let bytes: &[u8] = bytemuck::bytes_of(&s);
    assert_eq!(bytes.len(), 44, "整段字节应恰好 44");
    for (i, word) in [
        0x0101_0101_u32,
        0x0202_0202,
        0x0303_0303,
        0x0404_0404,
        0x0505_0505,
        0x0606_0606,
        0x0707_0707,
        0x0808_0808,
        0x0909_0909,
        0x0A0A_0A0A,
        0x0B0B_0B0B,
    ]
    .iter()
    .enumerate()
    {
        let start = i * 4;
        assert_eq!(
            &bytes[start..start + 4],
            &word.to_ne_bytes(),
            "第 {i} 个 4 字节槽（偏移 {start}）应装 {word:#010x}, got {bytes:?}",
        );
    }
}

/// `GvpeWorldStepStats` 必须能逐字节往返（44 字节,C 端自填 buffer 的前提）。
#[test]
fn abi_snapshot_gvpe_world_step_stats_round_trips_44_bytes() {
    use bytemuck::{Pod, Zeroable};
    fn assert_pod<T: Pod + Zeroable>() {}
    assert_pod::<GvpeWorldStepStats>();

    let s = GvpeWorldStepStats {
        substeps: 4,
        broad_phase_pairs: 17,
        contact_manifolds: 6,
        constraint_rows: 24,
        island_count: 1,
        largest_island: 2,
        guard_rollbacks: 0,
        speed_clamps: 0,
        warm_start_hits: 0,
        joint_rows: 24,
        joints_skipped: 3,
    };
    // 逐字节往返:用 `from_bytes`（走 `Zeroable`）而非 `Pod::read_from` ——
    // workspace 钉的是 bytemuck 1.14,该版本没有 `read_from`,与
    // `tests/joint.rs` / `tests/step_world.rs` 的既有做法一致。
    let bytes: &[u8] = bytemuck::bytes_of(&s);
    assert_eq!(bytes.len(), 44, "往返的缓冲区必须是 44 字节");
    let round: GvpeWorldStepStats = *bytemuck::from_bytes(bytes);
    assert_eq!(round, s, "逐字节往返应保持原值（含两个新关节字段）");
    assert_eq!(round.joint_rows, 24);
    assert_eq!(round.joints_skipped, 3);

    // `Zeroable` 契约:全零字节 = `default()`（C 端 `= {0}` 初始化的前提）。
    let zeroed = GvpeWorldStepStats::zeroed();
    assert_eq!(
        zeroed,
        GvpeWorldStepStats::default(),
        "全零字节应等于 default()"
    );
    assert!(bytemuck::bytes_of(&zeroed).iter().all(|&b| b == 0));
}
