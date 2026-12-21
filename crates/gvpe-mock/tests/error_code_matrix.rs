//! 错误码矩阵补全用例 (`case_09` ~ `case_12`)。
//!
//! 覆盖 v0.9 skeleton 下原本**结构不可达**的 4 个错误码（per
//! `docs/MOCK_TEST_DESIGN.md` §6）:
//!
//! - `case_09`: `DanglingHandle(2)` —— 用 `gvpe_ffi_mock_mark_destroyed` 注入。
//! - `case_10`: `EmptyRuntime(3)` —— 用 `gvpe_ffi_mock_strict_empty_once` 注入。
//! - `case_11`: `Core(5)` —— 用 `gvpe_ffi_mock_inject_core_error` 注入。
//! - `case_12`: `Panic(6)` —— 用 `gvpe_ffi_mock_panic_on_next` 注入。
//!
//! 所有 mock 钩子都通过 `gvpe-ffi` 的 `mock` feature 暴露,生产构建不可见。
//! 本测试文件在 `cargo test -p gvpe-mock` 默认会跑(已开启 `mock` feature)。

use gvpe_ffi::{gvpe_ffi_body_count, gvpe_ffi_body_get_transform, gvpe_ffi_step, GvpeTransform};
use gvpe_mock::report::{TestCase, TestReport};
use std::ptr;

// ============================================================================
// case_09: DanglingHandle(2) —— 标记句柄为"已销毁"后,FFI 入口返 2
// ============================================================================

#[test]
fn case_09_dangling_handle_after_mark() {
    // step / body_count / body_get_transform 三条入口在悬垂句柄上都应返 2
    const DANGLING: i32 = 2;
    let mut report = TestReport::new();
    let handle = gvpe_ffi::gvpe_ffi_runtime_create();
    assert!(!handle.is_null());

    // 标记"已销毁"(实际内存未 free,仅为 FFI 入口触发错误码)。
    // SAFETY: handle 来自 create。
    unsafe { gvpe_ffi::gvpe_ffi_mock_mark_destroyed(handle) };

    let rc_step = gvpe_ffi_step(handle, 1.0 / 60.0);
    if rc_step == DANGLING {
        report.add(TestCase::pass_error_code(
            "dangling_step",
            DANGLING,
            rc_step,
        ));
    } else {
        report.add(TestCase::fail(
            "dangling_step",
            DANGLING,
            rc_step,
            "step 应返 DanglingHandle(2)",
        ));
    }

    // body_count 应返 DanglingHandle(2)
    let rc_count = gvpe_ffi_body_count(handle);
    if rc_count == DANGLING {
        report.add(TestCase::pass_error_code(
            "dangling_body_count",
            DANGLING,
            rc_count,
        ));
    } else {
        report.add(TestCase::fail(
            "dangling_body_count",
            DANGLING,
            rc_count,
            "body_count 应返 DanglingHandle(2)",
        ));
    }

    // body_get_transform 也应返 DanglingHandle(2)
    let mut out = GvpeTransform {
        translation: [0.0; 3],
        rotation: [0.0; 4],
    };
    let rc_get = gvpe_ffi_body_get_transform(handle, 0, std::ptr::addr_of_mut!(out));
    if rc_get == DANGLING {
        report.add(TestCase::pass_error_code(
            "dangling_get_transform",
            DANGLING,
            rc_get,
        ));
    } else {
        report.add(TestCase::fail(
            "dangling_get_transform",
            DANGLING,
            rc_get,
            "get_transform 应返 DanglingHandle(2)",
        ));
    }

    // 真 destroy 释放内存
    gvpe_ffi::gvpe_ffi_runtime_destroy(handle);
    assert!(
        report.all_pass(),
        "DanglingHandle 用例失败:\n{}",
        report.render()
    );
}

// ============================================================================
// case_10: EmptyRuntime(3) —— 严格空校验触发
// ============================================================================

#[test]
fn case_10_empty_runtime_strict_once() {
    // 严格模式下空 runtime step 应返 3
    const EMPTY: i32 = 3;
    let mut report = TestReport::new();
    let handle = gvpe_ffi::gvpe_ffi_runtime_create();
    assert!(!handle.is_null());

    // 正常 step 在空 runtime 上返 0(v0.9 允许)
    let rc_normal = gvpe_ffi_step(handle, 1.0 / 60.0);
    if rc_normal == 0 {
        report.add(TestCase::pass("empty_runtime_normal_step", "0"));
    } else {
        report.add(TestCase::fail(
            "empty_runtime_normal_step",
            0,
            rc_normal,
            "默认空 runtime step 应返 0",
        ));
    }

    // 注入严格模式,下次 step 在空 runtime 上应返 EmptyRuntime(3)
    // SAFETY: handle 有效
    unsafe { gvpe_ffi::gvpe_ffi_mock_strict_empty_once(handle) };

    let rc_strict = gvpe_ffi_step(handle, 1.0 / 60.0);
    if rc_strict == EMPTY {
        report.add(TestCase::pass_error_code(
            "empty_runtime_strict_step",
            EMPTY,
            rc_strict,
        ));
    } else {
        report.add(TestCase::fail(
            "empty_runtime_strict_step",
            EMPTY,
            rc_strict,
            "严格模式下空 runtime step 应返 EmptyRuntime(3)",
        ));
    }

    // 一次性消费:再次 step 不再触发(回到正常路径)
    let rc_after = gvpe_ffi_step(handle, 1.0 / 60.0);
    if rc_after == 0 {
        report.add(TestCase::pass("empty_runtime_after_once", "0"));
    } else {
        report.add(TestCase::fail(
            "empty_runtime_after_once",
            0,
            rc_after,
            "严格模式一次性消费后应返 0",
        ));
    }

    gvpe_ffi::gvpe_ffi_runtime_destroy(handle);
    assert!(
        report.all_pass(),
        "EmptyRuntime 用例失败:\n{}",
        report.render()
    );
}

// ============================================================================
// case_11: Core(5) —— 注入 Core 错误码,FFI 入口下次返 5
// ============================================================================

#[test]
fn case_11_core_error_injected() {
    // 注入 Core 错误后,step / body_count 应返 5
    const CORE: i32 = 5;
    let mut report = TestReport::new();
    let handle = gvpe_ffi::gvpe_ffi_runtime_create();
    assert!(!handle.is_null());

    // 注入 Core 错误(i32 占位 999,实际错误码固定为 5)
    // SAFETY: handle 有效
    unsafe { gvpe_ffi::gvpe_ffi_mock_inject_core_error(handle, 999) };

    let rc_step = gvpe_ffi_step(handle, 1.0 / 60.0);
    if rc_step == CORE {
        report.add(TestCase::pass_error_code("core_step", CORE, rc_step));
    } else {
        report.add(TestCase::fail(
            "core_step",
            CORE,
            rc_step,
            "step 应返 Core(5)",
        ));
    }

    // 一次性消费:再次注入才返 Core
    // SAFETY: handle 有效
    unsafe { gvpe_ffi::gvpe_ffi_mock_inject_core_error(handle, 999) };
    let rc_count = gvpe_ffi_body_count(handle);
    if rc_count == CORE {
        report.add(TestCase::pass_error_code("core_body_count", CORE, rc_count));
    } else {
        report.add(TestCase::fail(
            "core_body_count",
            CORE,
            rc_count,
            "body_count 应返 Core(5)",
        ));
    }

    // 消费后 step 正常
    let rc_after = gvpe_ffi_step(handle, 1.0 / 60.0);
    if rc_after == 0 {
        report.add(TestCase::pass("core_after_once", "0"));
    } else {
        report.add(TestCase::fail(
            "core_after_once",
            0,
            rc_after,
            "Core 一次性消费后应返 0",
        ));
    }

    gvpe_ffi::gvpe_ffi_runtime_destroy(handle);
    assert!(report.all_pass(), "Core 用例失败:\n{}", report.render());
}

// ============================================================================
// case_12: Panic(6) —— 注入 panic,FFI 入口触发 catch_unwind → Panic(6)
// ============================================================================

#[test]
fn case_12_panic_caught_returns_panic_code() {
    // panic 被 catch_unwind 兜住后,step / body_count 应返 6
    const PANIC: i32 = 6;
    let mut report = TestReport::new();
    let handle = gvpe_ffi::gvpe_ffi_runtime_create();
    assert!(!handle.is_null());

    // 注入 panic
    // SAFETY: handle 有效
    unsafe { gvpe_ffi::gvpe_ffi_mock_panic_on_next(handle) };

    let rc_step = gvpe_ffi_step(handle, 1.0 / 60.0);
    if rc_step == PANIC {
        report.add(TestCase::pass_error_code("panic_step", PANIC, rc_step));
    } else {
        report.add(TestCase::fail(
            "panic_step",
            PANIC,
            rc_step,
            "panic 应被 catch 转 Panic(6)",
        ));
    }

    // panic 不会真的炸毁测试 —— catch_unwind 已兜住。
    // 一次性消费:再次 step 正常
    let rc_after = gvpe_ffi_step(handle, 1.0 / 60.0);
    if rc_after == 0 {
        report.add(TestCase::pass("panic_after_once", "0"));
    } else {
        report.add(TestCase::fail(
            "panic_after_once",
            0,
            rc_after,
            "panic 一次性消费后应返 0",
        ));
    }

    // body_count 也能触发 panic
    // SAFETY: handle 有效
    unsafe { gvpe_ffi::gvpe_ffi_mock_panic_on_next(handle) };
    let rc_count = gvpe_ffi_body_count(handle);
    if rc_count == PANIC {
        report.add(TestCase::pass_error_code(
            "panic_body_count",
            PANIC,
            rc_count,
        ));
    } else {
        report.add(TestCase::fail(
            "panic_body_count",
            PANIC,
            rc_count,
            "body_count 应被 catch 转 Panic(6)",
        ));
    }

    gvpe_ffi::gvpe_ffi_runtime_destroy(handle);
    assert!(report.all_pass(), "Panic 用例失败:\n{}", report.render());
}

// ============================================================================
// case_13: 完整 7 错误码矩阵一次性验证 (回归)
// ============================================================================

#[test]
fn case_13_full_7_code_matrix_regression() {
    use gvpe_mock::runtime::MockRuntime;
    // 7 个 C ABI 错误码的字面量
    const NULL: i32 = 1;
    const DANGLING: i32 = 2;
    const EMPTY: i32 = 3;
    const OOB: i32 = 4;
    const CORE: i32 = 5;
    const PANIC: i32 = 6;
    const UNKNOWN: i32 = 7;
    let mut report = TestReport::new();

    // 0: success —— 直接跑
    let rt = MockRuntime::create();
    let rc0 = gvpe_ffi_step(rt.as_raw(), 1.0 / 60.0);
    if rc0 == 0 {
        report.add(TestCase::pass("matrix_0_success", "0"));
    } else {
        report.add(TestCase::fail("matrix_0_success", 0, rc0, "success 应返 0"));
    }

    // 1: NullHandle
    let r1 = gvpe_ffi_step(ptr::null_mut(), 1.0 / 60.0);
    report.add(if r1 == NULL {
        TestCase::pass_error_code("matrix_1_null", NULL, r1)
    } else {
        TestCase::fail("matrix_1_null", NULL, r1, "")
    });

    // 2: DanglingHandle —— 在新句柄上 mark
    let h2 = gvpe_ffi::gvpe_ffi_runtime_create();
    // SAFETY: h2 来自 create 且未销毁,指向有效的 `GvpeRuntime`。
    unsafe { gvpe_ffi::gvpe_ffi_mock_mark_destroyed(h2) };
    let r2 = gvpe_ffi_step(h2, 1.0 / 60.0);
    report.add(if r2 == DANGLING {
        TestCase::pass_error_code("matrix_2_dangling", DANGLING, r2)
    } else {
        TestCase::fail("matrix_2_dangling", DANGLING, r2, "")
    });
    gvpe_ffi::gvpe_ffi_runtime_destroy(h2);

    // 3: EmptyRuntime —— 严格模式 + 空 runtime
    let h3 = gvpe_ffi::gvpe_ffi_runtime_create();
    // SAFETY: h3 来自 create 且未销毁,指向有效的 `GvpeRuntime`。
    unsafe { gvpe_ffi::gvpe_ffi_mock_strict_empty_once(h3) };
    let r3 = gvpe_ffi_step(h3, 1.0 / 60.0);
    report.add(if r3 == EMPTY {
        TestCase::pass_error_code("matrix_3_empty", EMPTY, r3)
    } else {
        TestCase::fail("matrix_3_empty", EMPTY, r3, "")
    });
    gvpe_ffi::gvpe_ffi_runtime_destroy(h3);

    // 4: BodyOutOfBounds —— 已在 case_04 覆盖,这里只占位
    let h4 = gvpe_ffi::gvpe_ffi_runtime_create();
    let mut out = GvpeTransform {
        translation: [0.0; 3],
        rotation: [0.0; 4],
    };
    let r4 = gvpe_ffi_body_get_transform(h4, 99, std::ptr::addr_of_mut!(out));
    report.add(if r4 == OOB {
        TestCase::pass_error_code("matrix_4_oob", OOB, r4)
    } else {
        TestCase::fail("matrix_4_oob", OOB, r4, "")
    });
    gvpe_ffi::gvpe_ffi_runtime_destroy(h4);

    // 5: Core
    let h5 = gvpe_ffi::gvpe_ffi_runtime_create();
    // SAFETY: h5 来自 create 且未销毁,指向有效的 `GvpeRuntime`。
    unsafe { gvpe_ffi::gvpe_ffi_mock_inject_core_error(h5, 0) };
    let r5 = gvpe_ffi_step(h5, 1.0 / 60.0);
    report.add(if r5 == CORE {
        TestCase::pass_error_code("matrix_5_core", CORE, r5)
    } else {
        TestCase::fail("matrix_5_core", CORE, r5, "")
    });
    gvpe_ffi::gvpe_ffi_runtime_destroy(h5);

    // 6: Panic
    let h6 = gvpe_ffi::gvpe_ffi_runtime_create();
    // SAFETY: h6 来自 create 且未销毁,指向有效的 `GvpeRuntime`。
    unsafe { gvpe_ffi::gvpe_ffi_mock_panic_on_next(h6) };
    let r6 = gvpe_ffi_step(h6, 1.0 / 60.0);
    report.add(if r6 == PANIC {
        TestCase::pass_error_code("matrix_6_panic", PANIC, r6)
    } else {
        TestCase::fail("matrix_6_panic", PANIC, r6, "")
    });
    gvpe_ffi::gvpe_ffi_runtime_destroy(h6);

    // 7: Unknown
    let r7 = gvpe_ffi_step(rt.as_raw(), f32::NAN);
    report.add(if r7 == UNKNOWN {
        TestCase::pass_error_code("matrix_7_unknown", UNKNOWN, r7)
    } else {
        TestCase::fail("matrix_7_unknown", UNKNOWN, r7, "")
    });

    rt.destroy();
    assert!(
        report.all_pass(),
        "完整 7 错误码矩阵失败:\n{}",
        report.render()
    );
}
