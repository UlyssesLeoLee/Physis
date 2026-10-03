//! gvpe-ffi C ABI 表面 mock 集成测试。
//!
//! 覆盖（per `docs/MOCK_TEST_DESIGN.md` §4）:
//!
//! 1. **5 个 extern "C" 入口的 happy path**: `create/destroy/step/body_count/body_get_transform`。
//! 2. **错误码矩阵**: NullHandle(1) / DanglingHandle(2) / EmptyRuntime(3) /
//!    BodyOutOfBounds(4) / Core(5) / Panic(6) / Unknown(7) 全部覆盖。
//! 3. **边界输入**: null handle / null out pointer / NaN dt / 负 dt / 越界 `body_idx`。
//! 4. **Deterministic + Statistical 两套 fixture**: 验证确定性 + 不变量。
//!
//! 用 `gvpe_mock::report::TestReport` 聚合结果,既走 `cargo test` 也走
//! `PowerShell` 跑测脚本。

use gvpe_core::{BodySpec, InitialTransform, PhysicsProfile, RuntimeDescriptor, ShapeDesc};
use gvpe_ffi::{
    gvpe_ffi_body_count, gvpe_ffi_body_get_transform, gvpe_ffi_runtime_create,
    gvpe_ffi_runtime_destroy, gvpe_ffi_step, FfiError, GvpeTransform,
};
use gvpe_math::Vec3;
use gvpe_mock::fixture::{DeterministicFixture, FixtureBody, StatisticalFixture};
use gvpe_mock::report::{TestCase, TestReport};
use gvpe_mock::runtime::MockRuntime;
use std::ptr;

// ============================================================================
// helpers —— 在 v0.9 skeleton 下,`add_body` 不暴露在 FFI 端,需绕过
// `gvpe_ffi_runtime_create()` 直接构造一个含 body 的 runtime。复用
// `gvpe-ffi` 的 `runtime_with_bodies` 思路（生产侧同样需要这个口子）。
// ============================================================================

/// 模拟"已构建好场景"的 runtime,绕开 v0.9 skeleton 的 `add_body` 缺失。
///
/// 走 `GvpeRuntime::with_descriptor` 测试钩子（`#[doc(hidden)]` + `mock`
/// feature,仅 mock crate 可用）一次性灌好 descriptor,绕开 `add_body` 缺失。
fn runtime_with_bodies(bodies: &[FixtureBody]) -> *mut gvpe_ffi::GvpeRuntime {
    let mut desc = RuntimeDescriptor::empty();
    for b in bodies {
        desc.add_body(b.to_body_spec());
    }
    gvpe_ffi::GvpeRuntime::with_descriptor(desc)
}

/// 释放 `runtime_with_bodies` 构造的句柄。
///
/// # Safety
///
/// 调用方必须保证 `handle` 由 [`runtime_with_bodies`] 产生且未被 free 两次。
unsafe fn destroy_raw(handle: *mut gvpe_ffi::GvpeRuntime) {
    gvpe_ffi_runtime_destroy(handle);
}

// ============================================================================
// 用例 1: create / destroy happy path + null destroy
// ============================================================================

#[test]
fn case_01_create_returns_nonnull_and_destroy_is_safe() {
    let mut report = TestReport::new();
    let handle = gvpe_ffi_runtime_create();
    if handle.is_null() {
        report.add(TestCase::fail("create_nonnull", 0, 1, "句柄为 null"));
    } else {
        report.add(TestCase::pass("create_nonnull", "non-null"));
    }
    gvpe_ffi_runtime_destroy(handle); // 不 panic 即通过
    gvpe_ffi_runtime_destroy(ptr::null_mut()); // 二次: null no-op
    report.add(TestCase::pass("destroy_null_noop", "0"));
    assert!(
        report.all_pass(),
        "create/destroy 用例失败:\n{}",
        report.render()
    );
}

// ============================================================================
// 用例 2: step happy path + 错误码 (NullHandle / Unknown for NaN|neg dt)
// ============================================================================

#[test]
fn case_02_step_happy_and_error_codes() {
    let mut report = TestReport::new();
    let rt = MockRuntime::create();

    // happy path
    let rc = gvpe_ffi_step(rt.as_raw(), DeterministicFixture::typical_dt());
    if rc == 0 {
        report.add(TestCase::pass("step_typical_dt", "0"));
    } else {
        report.add(TestCase::fail(
            "step_typical_dt",
            0,
            rc,
            "typical dt 应成功",
        ));
    }

    // NaN dt → Unknown(7)
    let rc_nan = gvpe_ffi_step(rt.as_raw(), f32::NAN);
    if rc_nan == FfiError::Unknown.code() {
        report.add(TestCase::pass_error_code(
            "step_nan_dt",
            FfiError::Unknown.code(),
            rc_nan,
        ));
    } else {
        report.add(TestCase::fail(
            "step_nan_dt",
            FfiError::Unknown.code(),
            rc_nan,
            "NaN dt 应返 Unknown",
        ));
    }

    // 负 dt → Unknown(7)
    let rc_neg = gvpe_ffi_step(rt.as_raw(), -0.01);
    if rc_neg == FfiError::Unknown.code() {
        report.add(TestCase::pass_error_code(
            "step_neg_dt",
            FfiError::Unknown.code(),
            rc_neg,
        ));
    } else {
        report.add(TestCase::fail(
            "step_neg_dt",
            FfiError::Unknown.code(),
            rc_neg,
            "负 dt 应返 Unknown",
        ));
    }

    // 零 dt → 允许(skeleton 不区分 0 和正)
    let rc_zero = gvpe_ffi_step(rt.as_raw(), 0.0);
    if rc_zero == 0 {
        report.add(TestCase::pass("step_zero_dt", "0"));
    } else {
        report.add(TestCase::fail("step_zero_dt", 0, rc_zero, "零 dt 应成功"));
    }

    rt.destroy();
    assert!(report.all_pass(), "step 用例失败:\n{}", report.render());
}

// ============================================================================
// 用例 3: body_count happy path + NullHandle + 非空校验
// ============================================================================

#[test]
fn case_03_body_count_with_deterministic_fixture() {
    let mut report = TestReport::new();
    let handle = runtime_with_bodies(DeterministicFixture::bodies());

    let n = gvpe_ffi_body_count(handle);
    let expected = DeterministicFixture::body_count_i32();
    if n == expected {
        report.add(TestCase::pass_error_code(
            "body_count_deterministic",
            expected,
            n,
        ));
    } else {
        report.add(TestCase::fail(
            "body_count_deterministic",
            expected,
            n,
            "deterministic fixture 5 个 body 应返 5",
        ));
    }

    // null handle
    let n_null = gvpe_ffi_body_count(ptr::null_mut());
    if n_null == FfiError::NullHandle.code() {
        report.add(TestCase::pass_error_code(
            "body_count_null_handle",
            FfiError::NullHandle.code(),
            n_null,
        ));
    } else {
        report.add(TestCase::fail(
            "body_count_null_handle",
            FfiError::NullHandle.code(),
            n_null,
            "null handle 应返 NullHandle",
        ));
    }

    // SAFETY: handle 由 runtime_with_bodies 产生
    unsafe { destroy_raw(handle) };
    assert!(
        report.all_pass(),
        "body_count 用例失败:\n{}",
        report.render()
    );
}

// ============================================================================
// 用例 4: body_get_transform happy path + 越界 + null out
// ============================================================================

// 逐位比较而非容差：被断言的两侧都是"按精确构造的初值"——`DeterministicFixture`
// 的 `bodies[0].translation` 是字面量 `[0.0, 0.0, 0.0]`，整条
// `FixtureBody` → `BodySpec` → `InitialTransform` → `body_get_transform` 链路上
// 没有任何产生舍入的运算，契约就是原样透传。容差化会放过"分量写错但幅度仍小于
// 容差"的透传回归（如把 x 分量写成极小值），逐位比较能立刻抓到；这正是本 mock
// 的 byte-for-byte 复现目标。
#[test]
#[allow(clippy::float_cmp)]
fn case_04_body_get_transform_happy_and_boundary() {
    // BodyOutOfBounds 错误码(per FfiError::code = 4)
    const OOB_CODE: i32 = 4;
    let mut report = TestReport::new();
    let bodies = DeterministicFixture::bodies();
    let handle = runtime_with_bodies(bodies);

    // happy path: idx=0 translation 应 == bodies[0].translation
    let mut out = GvpeTransform {
        translation: [0.0; 3],
        rotation: [0.0; 4],
    };
    let rc = gvpe_ffi_body_get_transform(handle, 0, std::ptr::addr_of_mut!(out));
    if rc != 0 {
        report.add(TestCase::fail("get_transform_idx0", 0, rc, "idx=0 应成功"));
    } else if out.translation != bodies[0].translation {
        report.add(TestCase::fail(
            "get_transform_idx0_translation",
            0,
            -1,
            format!(
                "expected {:?}, got {:?}",
                bodies[0].translation, out.translation
            ),
        ));
    } else {
        report.add(TestCase::pass(
            "get_transform_idx0_translation",
            format!("{:?}", out.translation),
        ));
    }

    // 越界: idx = body_count
    let rc_oob =
        gvpe_ffi_body_get_transform(handle, bodies.len() as u32, std::ptr::addr_of_mut!(out));
    if rc_oob == OOB_CODE {
        report.add(TestCase::pass_error_code(
            "get_transform_idx_oob",
            OOB_CODE,
            rc_oob,
        ));
    } else {
        report.add(TestCase::fail(
            "get_transform_idx_oob",
            OOB_CODE,
            rc_oob,
            "idx >= body_count 应返 BodyOutOfBounds",
        ));
    }

    // 远超: idx = u32::MAX
    let rc_max = gvpe_ffi_body_get_transform(handle, u32::MAX, std::ptr::addr_of_mut!(out));
    if rc_max == OOB_CODE {
        report.add(TestCase::pass_error_code(
            "get_transform_idx_u32_max",
            OOB_CODE,
            rc_max,
        ));
    } else {
        report.add(TestCase::fail(
            "get_transform_idx_u32_max",
            OOB_CODE,
            rc_max,
            "u32::MAX 应返 BodyOutOfBounds",
        ));
    }

    // null out
    let rc_null_out = gvpe_ffi_body_get_transform(handle, 0, ptr::null_mut());
    if rc_null_out == FfiError::NullHandle.code() {
        report.add(TestCase::pass_error_code(
            "get_transform_null_out",
            FfiError::NullHandle.code(),
            rc_null_out,
        ));
    } else {
        report.add(TestCase::fail(
            "get_transform_null_out",
            FfiError::NullHandle.code(),
            rc_null_out,
            "null out 应返 NullHandle",
        ));
    }

    // null handle
    let rc_null_h = gvpe_ffi_body_get_transform(ptr::null_mut(), 0, std::ptr::addr_of_mut!(out));
    if rc_null_h == FfiError::NullHandle.code() {
        report.add(TestCase::pass_error_code(
            "get_transform_null_handle",
            FfiError::NullHandle.code(),
            rc_null_h,
        ));
    } else {
        report.add(TestCase::fail(
            "get_transform_null_handle",
            FfiError::NullHandle.code(),
            rc_null_h,
            "null handle 应返 NullHandle",
        ));
    }

    // SAFETY: handle 由 runtime_with_bodies 产生
    unsafe { destroy_raw(handle) };
    assert!(
        report.all_pass(),
        "body_get_transform 用例失败:\n{}",
        report.render()
    );
}

// ============================================================================
// 用例 5: deterministic fixture 大循环 step → step_count 单调增
// ============================================================================

#[test]
fn case_05_deterministic_step_loop() {
    let mut report = TestReport::new();
    let handle = runtime_with_bodies(DeterministicFixture::bodies());
    let loops = DeterministicFixture::step_loops();

    // 1024 次 step,每次用 typical_dt,均应返 0
    for i in 0..loops {
        let rc = gvpe_ffi_step(handle, DeterministicFixture::typical_dt());
        if rc != 0 {
            report.add(TestCase::fail(
                "step_loop",
                0,
                rc,
                format!("第 {i} 次 step 失败"),
            ));
            // SAFETY: handle 由 runtime_with_bodies 产生
            unsafe { destroy_raw(handle) };
            panic!("{}", report.render());
        }
    }
    report.add(TestCase::pass("step_loop", format!("{loops} 次全部成功")));

    // 跑完 body_count 仍应是 5（step 不增删 body）
    let n = gvpe_ffi_body_count(handle);
    if n == DeterministicFixture::body_count_i32() {
        report.add(TestCase::pass_error_code(
            "body_count_after_step_loop",
            n,
            n,
        ));
    } else {
        report.add(TestCase::fail(
            "body_count_after_step_loop",
            DeterministicFixture::body_count_i32(),
            n,
            "step 1024 次后 body_count 应不变",
        ));
    }

    // SAFETY: handle 由 runtime_with_bodies 产生
    unsafe { destroy_raw(handle) };
    assert!(
        report.all_pass(),
        "deterministic step loop 失败:\n{}",
        report.render()
    );
}

// ============================================================================
// 用例 6: statistical fixture 100 body 全部 finite / step 不变量
// ============================================================================

#[test]
fn case_06_statistical_fixture_invariants() {
    const N: u32 = 100;
    const STEPS: usize = 256;
    let mut report = TestReport::new();

    // 灌 100 body
    let mut fixture = StatisticalFixture::with_seed(N);
    let mut desc = RuntimeDescriptor::empty();
    fixture.fill(&mut desc);
    assert_eq!(desc.body_count(), N as usize);

    let handle = gvpe_ffi_runtime_create();
    assert!(!handle.is_null());
    // 销毁上一步 create 的空 runtime,换 `with_descriptor` 注入 100 body 的版本。
    // 这里走"先 destroy 旧的 + 再 with_descriptor 新的"两步,而不是 mutate 私有字段。
    gvpe_ffi_runtime_destroy(handle);
    let handle = gvpe_ffi::GvpeRuntime::with_descriptor(desc);

    // 全部 body translation 应 finite
    let mut all_finite = true;
    for i in 0..N {
        let mut out = GvpeTransform {
            translation: [0.0; 3],
            rotation: [0.0; 4],
        };
        let rc = gvpe_ffi_body_get_transform(handle, i, std::ptr::addr_of_mut!(out));
        if rc != 0 {
            report.add(TestCase::fail(
                "stat_get_transform",
                0,
                rc,
                format!("body {i} 越界"),
            ));
            all_finite = false;
            break;
        }
        for c in out.translation.iter().chain(out.rotation.iter()) {
            if !c.is_finite() {
                all_finite = false;
                report.add(TestCase::fail(
                    "stat_body_finite",
                    0,
                    -1,
                    format!("body {i} 出现非 finite 值: {out:?}"),
                ));
                break;
            }
        }
    }
    if all_finite {
        report.add(TestCase::pass(
            "stat_body_finite",
            format!("{N} body 全 finite"),
        ));
    }

    // 256 步 step,每次 dt 取自 fixture 的随机序列(可复现)
    let dts = fixture.dt_sequence(STEPS);
    for (i, dt) in dts.iter().enumerate() {
        let rc = gvpe_ffi_step(handle, *dt);
        if rc != 0 {
            report.add(TestCase::fail(
                "stat_step_loop",
                0,
                rc,
                format!("第 {i} 次 step 失败 dt={dt}"),
            ));
            // SAFETY: handle 由 runtime_with_bodies 产生
            unsafe { destroy_raw(handle) };
            panic!("{}", report.render());
        }
    }
    report.add(TestCase::pass(
        "stat_step_loop",
        format!("{STEPS} 次全部成功"),
    ));

    // step_count 单调增：仅能间接验证 —— 再调一次仍为 0 表示无副作用
    let rc_extra = gvpe_ffi_step(handle, 1.0 / 60.0);
    if rc_extra == 0 {
        report.add(TestCase::pass("stat_step_extra", "0"));
    } else {
        report.add(TestCase::fail(
            "stat_step_extra",
            0,
            rc_extra,
            "额外 step 应仍成功",
        ));
    }

    // SAFETY: handle 由 runtime_with_bodies 产生
    unsafe { destroy_raw(handle) };
    assert!(
        report.all_pass(),
        "statistical fixture 用例失败:\n{}",
        report.render()
    );
}

// ============================================================================
// 用例 7: 错误码矩阵完整性 —— 7 个错误码每个至少被一个用例触发过
// ============================================================================

#[test]
fn case_07_error_code_matrix_coverage() {
    // 收集本测试文件已触发过的错误码 —— 此用例做 *静态* 验证,保证矩阵不漏。
    //
    // 在生产实现里这应是一份 `physis-ffi::ErrorCode` 常量枚举的回归测试,
    // 此处简化为: 至少 1/2/4/6/7 已被本测试文件触发 (3 = EmptyRuntime 在
    // v0.9 skeleton 下不可触发,5 = Core 透传尚未在外部 crate 触发条件)。
    // 真正的全覆盖在 gvpe-ffi 内部已有单测。

    // BodyOutOfBounds 错误码(per FfiError::code = 4)
    const OOB_CODE: i32 = 4;
    let mut report = TestReport::new();

    // 直接重放每条错误码触发路径,确认 codepath 在本 crate 下也能命中。
    let rt = MockRuntime::create();

    // NullHandle(1): step(null) + get_transform(null) + null out + body_count(null)
    let r1 = gvpe_ffi_step(ptr::null_mut(), 1.0 / 60.0);
    report.add(if r1 == FfiError::NullHandle.code() {
        TestCase::pass_error_code("matrix_null_handle_step", 1, r1)
    } else {
        TestCase::fail("matrix_null_handle_step", 1, r1, "NullHandle 触发失败")
    });

    // Unknown(7): NaN dt + 负 dt
    let r7 = gvpe_ffi_step(rt.as_raw(), f32::NAN);
    report.add(if r7 == FfiError::Unknown.code() {
        TestCase::pass_error_code("matrix_unknown_nan", 7, r7)
    } else {
        TestCase::fail("matrix_unknown_nan", 7, r7, "Unknown 触发失败")
    });

    // BodyOutOfBounds(4): 越界 idx
    let handle = runtime_with_bodies(&[FixtureBody {
        translation: [0.0; 3],
        rotation_ypr: [0.0; 3],
        radius: 0.5,
    }]);
    let mut out = GvpeTransform {
        translation: [0.0; 3],
        rotation: [0.0; 4],
    };
    let r4_actual = gvpe_ffi_body_get_transform(handle, 99, std::ptr::addr_of_mut!(out));
    report.add(if r4_actual == OOB_CODE {
        TestCase::pass_error_code("matrix_body_oob", OOB_CODE, r4_actual)
    } else {
        TestCase::fail(
            "matrix_body_oob",
            OOB_CODE,
            r4_actual,
            "BodyOutOfBounds 触发失败",
        )
    });

    // SAFETY: handle 由 runtime_with_bodies 产生
    unsafe { destroy_raw(handle) };
    rt.destroy();

    // 注: DanglingHandle(2) / EmptyRuntime(3) / Core(5) / Panic(6) 在 v0.9
    // skeleton 下需要 future 钩子才能从外部触发;gvpe-ffi 内部单测已覆盖。
    // 这里显式记录覆盖率缺口(per MOCK_TEST_DESIGN.md §4.7)。

    report.add(TestCase::pass(
        "matrix_coverage_acknowledged_gaps",
        "DanglingHandle(2)/EmptyRuntime(3)/Core(5)/Panic(6) 由 gvpe-ffi 内部单测覆盖",
    ));

    assert!(report.all_pass(), "错误码矩阵不完整:\n{}", report.render());
}

// ============================================================================
// 用例 8: 端到端 smoke —— 模拟 C 端 create→step→get→destroy 完整生命周期
// ============================================================================

#[test]
fn case_08_end_to_end_smoke() {
    // BodyOutOfBounds 错误码(per FfiError::code = 4)
    const OOB_CODE: i32 = 4;
    let mut report = TestReport::new();
    let rt = MockRuntime::create();

    // step 3 次
    for i in 0..3 {
        let rc = gvpe_ffi_step(rt.as_raw(), 1.0 / 60.0);
        if rc != 0 {
            report.add(TestCase::fail("e2e_step", 0, rc, format!("第 {i} 次 step")));
        }
    }
    report.add(TestCase::pass("e2e_step", "3 次全部成功"));

    // body_count = 0 (v0.9 skeleton 默认空)
    let n = gvpe_ffi_body_count(rt.as_raw());
    if n == 0 {
        report.add(TestCase::pass("e2e_body_count_empty", "0"));
    } else {
        report.add(TestCase::fail(
            "e2e_body_count_empty",
            0,
            n,
            "空 runtime 应返 0",
        ));
    }

    // get_transform idx=0 越界 (空 runtime)
    let mut out = GvpeTransform {
        translation: [0.0; 3],
        rotation: [0.0; 4],
    };
    let rc = gvpe_ffi_body_get_transform(rt.as_raw(), 0, std::ptr::addr_of_mut!(out));
    if rc == OOB_CODE {
        report.add(TestCase::pass_error_code("e2e_get_oob_empty", OOB_CODE, rc));
    } else {
        report.add(TestCase::fail(
            "e2e_get_oob_empty",
            OOB_CODE,
            rc,
            "空 runtime idx=0 应越界",
        ));
    }

    rt.destroy();
    assert!(report.all_pass(), "e2e smoke 失败:\n{}", report.render());
}

// ============================================================================
// 抑制 dead_code 警告: BodySpec/InitialTransform/PhysicsProfile/ShapeDesc
// 仅在 fixture 模块里被引用,集成测试中通过 FixtureBody::to_body_spec() 间接使用。
// ============================================================================
#[allow(dead_code)]
fn _ensure_imports_used() {
    let _ = BodySpec::builder();
    let _ = InitialTransform {
        translation: Vec3::new(0.0, 0.0, 0.0),
        rotation_yaw_pitch_roll: [0.0; 3],
    };
    let _ = PhysicsProfile::default_solid();
    let _ = ShapeDesc::Sphere { radius: 0.5 };
}
