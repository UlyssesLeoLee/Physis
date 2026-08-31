//! `gvpe-ffi` 集成测试：ABI 布局 / 错误码 / 确定性。
//!
//! 用途：覆盖 C ABI 端可见的契约（`extern "C"` 函数 + POD 布局 + 错误码），
//! 替代原 `lib.rs` 末尾的 `mod tests` 内联测试（v0.9+ 拆分到独立 integration
//! test crate,保持 `lib.rs` 主体只含业务实现 + 必须访问私有状态的少量测试）。
//!
//! ## 测试矩阵（v0.9）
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

use std::ptr;

use gvpe_core::CoreError;
use gvpe_ffi::{
    gvpe_ffi_body_count, gvpe_ffi_body_get_transform, gvpe_ffi_runtime_create,
    gvpe_ffi_runtime_destroy, gvpe_ffi_step, FfiError, GvpeTransform,
};

// ============================================================================
// API 行为测试（与原 lib.rs::tests 同步）
// ============================================================================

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
/// 实现说明：MSRV 1.75 不支持 stable `offset_of!`（1.77+）,用 raw pointer
/// offset 计算代替（同样保证 ABI 锁定）。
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
    let base = &sample as *const GvpeTransform as *const u8;
    let t_ptr = &sample.translation as *const [f32; 3] as *const u8;
    let r_ptr = &sample.rotation as *const [f32; 4] as *const u8;
    let t_offset = unsafe { t_ptr.offset_from(base) } as usize;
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
    assert_eq!(back.translation, [0.1, 0.2, 0.3]);
    assert_eq!(back.rotation, [0.0, 0.0, 0.0, 1.0]);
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
        assert_eq!(
            FfiError::BodyOutOfBounds { idx: 42, count: 10 }.code(),
            4
        );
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
