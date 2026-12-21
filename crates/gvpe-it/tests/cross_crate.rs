//! 跨 crate 集成测试 (`case_it_01` ~ `case_it_06`)。
//!
//! 覆盖（per `docs/IT_TEST_DESIGN.md` §4）:
//!
//! 1. **math → core 数据流**: `Vec3` / `Quat` 装进 `BodySpec::initial_transform`。
//! 2. **core → ffi 数据流**: `RuntimeDescriptor` 灌进 FFI runtime,`get_transform`
//!    读回 `GvpeTransform`,与金标准值比对。
//! 3. **ffi 错误码透传**: `body_count` / `get_transform` 在跨 crate 调用下错误码契约。
//! 4. **数值不变量**: 50 body 随机 fixture 全部 translation finite / step 全部成功。
//! 5. **byte layout**: `GvpeTransform` 与 `gvpe_ffi_body_get_transform` 写入的字节序一致。
//! 6. **Round-trip 端到端**: descriptor 灌入 → step 推进 → 读回 → 比对金标准。

use gvpe_ffi::GvpeTransform;
use gvpe_it::fixture::{IntegrationFixture, SingleBodyGoldenValues};
use gvpe_it::invariant::InvariantChecker;
use gvpe_it::scenario::{quat_to_ffi_rotation, StepScenario};
use gvpe_math::{Quat, Vec3};

// ============================================================================
// case_it_01: math → core 数据流 (Vec3 / Quat 装进 BodySpec)
// ============================================================================

#[test]
fn case_it_01_math_to_core_data_flow() {
    let mut checker = InvariantChecker::new();

    // 数学侧构造 Vec3 / Quat
    let translation = Vec3::new(2.5, -1.5, 4.0);
    let rotation = Quat::from_euler_ypr(0.5, 0.0, 0.0);

    // 装进 BodySpec (core 侧)
    let desc = IntegrationFixture::builder()
        .body_count(1)
        .translation(translation)
        .rotation_ypr([0.5, 0.0, 0.0])
        .build_descriptor();
    let spec = desc.body(0).expect("idx=0 应存在");

    // 验证:core 侧读回的 translation == math 侧原始值
    checker.check_vec3_approx_eq(
        "math_to_core_translation",
        translation,
        spec.initial_transform.translation,
        1e-6,
    );

    // 验证:core 侧 rotation_ypr == 原始 YPR(此处 core 只存 YPR,Quat 由 FFI 端派生)
    let core_ypr = spec.initial_transform.rotation_yaw_pitch_roll;
    let diff: f32 = [0.5_f32, 0.0, 0.0]
        .iter()
        .zip(core_ypr.iter())
        .map(|(a, b)| (a - b).abs())
        .sum();
    if diff < 1e-6 {
        checker.add_pass(); // 手动 pass(YPR 数组比较无专用 helper)
    } else {
        eprintln!("YPR 失配: expected=[0.5,0,0] actual={core_ypr:?}");
    }

    // 验证:用 core 侧读回的 YPR 反解 Quat == math 侧原始 Quat(math → core → math 往返)
    let core_derived_quat = Quat::from_euler_ypr(core_ypr[0], core_ypr[1], core_ypr[2]);
    checker.check_quat_approx_eq(
        "math_to_core_quat_roundtrip",
        rotation,
        core_derived_quat,
        1e-6,
    );

    checker.assert_all_pass();
}

// ============================================================================
// case_it_02: core → ffi 数据流 (灌 descriptor → 读 transform → 比对金标准)
// ============================================================================

#[test]
fn case_it_02_core_to_ffi_data_flow() {
    let mut checker = InvariantChecker::new();
    let translation = Vec3::new(1.0, 2.0, 3.0);
    let desc = IntegrationFixture::builder()
        .body_count(1)
        .translation(translation)
        .rotation_ypr([0.0, 0.0, 0.0])
        .build_descriptor();

    // SAFETY: `desc` 是存活的 `RuntimeDescriptor` 借用,`from_descriptor` 只克隆它;
    // 返回的 `StepScenario` 独占 runtime,由本用例末尾的 `destroy()` 负责释放。
    let scenario = unsafe { StepScenario::from_descriptor(&desc) };
    checker.check_body_count_eq("body_count_one", 1, scenario.body_count() as u32);

    let actual = scenario.get_transform(0).expect("idx=0 应成功");
    let golden = IntegrationFixture::builder()
        .translation(translation)
        .rotation_ypr([0.0, 0.0, 0.0])
        .single_body_golden()
        .transform_ffi;
    checker.check_ffi_transform_approx_eq("ffi_readback_golden", &golden, &actual, 1e-5);

    scenario.destroy();
    checker.assert_all_pass();
}

// ============================================================================
// case_it_03: ffi 错误码透传 (跨 crate 错误处理路径)
// ============================================================================

#[test]
fn case_it_03_ffi_error_codes_through_crate_boundary() {
    let mut checker = InvariantChecker::new();
    let desc = IntegrationFixture::builder()
        .body_count(1)
        .build_descriptor();
    // SAFETY: `desc` 是存活的 `RuntimeDescriptor` 借用,`from_descriptor` 只克隆它;
    // 返回的 `StepScenario` 独占 runtime,由本用例末尾的 `destroy()` 负责释放。
    let scenario = unsafe { StepScenario::from_descriptor(&desc) };

    // happy path step
    checker.check_ffi_success("step_typical_dt", scenario.step(1.0 / 60.0));

    // body_count 正确
    checker.check_body_count_eq("body_count_one", 1, scenario.body_count() as u32);

    // 越界 idx → Err(BodyOutOfBounds = 4)
    let rc_oob = scenario.get_transform(99);
    if let Err(code) = rc_oob {
        if code == 4 {
            checker.add_pass();
        } else {
            panic!("越界应返 4 (BodyOutOfBounds), 实际={code}");
        }
    } else {
        panic!("越界 idx 应返 Err, 实际 Ok");
    }

    // NaN dt → Unknown (7)
    let rc_nan = scenario.step(f32::NAN);
    assert_eq!(rc_nan, 7, "NaN dt 应返 7 (Unknown), 实际={rc_nan}");

    scenario.destroy();
    checker.assert_all_pass();
}

// ============================================================================
// case_it_04: 50 body 随机 fixture 数值不变量
// ============================================================================

#[test]
fn case_it_04_random_50_body_invariants() {
    let mut checker = InvariantChecker::new();
    let desc = IntegrationFixture::random_50();
    checker.check_body_count_eq("random_50_count", 50, desc.body_count() as u32);

    // SAFETY: `desc` 是存活的 `RuntimeDescriptor` 借用,`from_descriptor` 只克隆它;
    // 返回的 `StepScenario` 独占 runtime,由本用例末尾的 `destroy()` 负责释放。
    let scenario = unsafe { StepScenario::from_descriptor(&desc) };

    // 50 次 step 全部成功
    for i in 0..50 {
        let rc = scenario.step(1.0 / 120.0);
        assert_eq!(rc, 0, "第 {i} 次 step 失败 rc={rc}");
    }
    for _ in 0..50 {
        checker.add_pass();
    }

    // 50 body translation 全部 finite
    for i in 0..50_u32 {
        let t = scenario
            .get_transform(i)
            .unwrap_or_else(|e| panic!("body {i} get_transform 失败 rc={e}"));
        for c in t.translation.iter().chain(t.rotation.iter()) {
            assert!(c.is_finite(), "body {i} 出现非 finite 值: {t:?}");
        }
    }
    for _ in 0..50 {
        checker.add_pass();
    }

    scenario.destroy();
    checker.assert_all_pass();
}

// ============================================================================
// case_it_05: byte layout 一致性 (GvpeTransform repr(C) 与 FFI 写入顺序)
// ============================================================================

#[test]
fn case_it_05_byte_layout_consistency() {
    use std::mem;

    // 验证 GvpeTransform 内存布局:
    //   - 12 字节 translation (3 个 f32)
    //   - 紧接 16 字节 rotation (4 个 f32)
    //   - 总 28 字节 (4 字节对齐无 padding —— 12 + 16 = 28 已对齐到 4)
    assert_eq!(
        mem::size_of::<GvpeTransform>(),
        28,
        "GvpeTransform 应 = 28 字节 (3+4 f32)"
    );
    assert_eq!(
        mem::align_of::<GvpeTransform>(),
        4,
        "GvpeTransform 对齐 = 4"
    );

    // 验证 rotation 字段偏移 = 12(translation 后)
    // SAFETY: `GvpeTransform` 仅含 `f32` 数组字段,全零位模式是合法值
    // (translation = [0.0; 3],rotation = [0.0; 4]),故 `mem::zeroed` 安全。
    let t: GvpeTransform = unsafe { mem::zeroed() };
    let translation_ptr = t.translation.as_ptr() as usize;
    let rotation_ptr = t.rotation.as_ptr() as usize;
    let offset = rotation_ptr - translation_ptr;
    assert_eq!(offset, 12, "rotation 字段偏移 = 12 字节");

    // 验证:灌入一个非零 YPR,FFI 读回与 `quat_to_ffi_rotation` 派生的 rotation 数组字节一致
    let desc = IntegrationFixture::builder()
        .body_count(1)
        .rotation_ypr([0.5, 0.6, 0.7])
        .build_descriptor();
    // SAFETY: `desc` 是存活的 `RuntimeDescriptor` 借用,`from_descriptor` 只克隆它;
    // 返回的 `StepScenario` 独占 runtime,由本用例末尾的 `destroy()` 负责释放。
    let scenario = unsafe { StepScenario::from_descriptor(&desc) };

    let actual = scenario.get_transform(0).expect("idx=0 应成功");
    // FFI 端用 `Quat::from_euler_ypr(yaw, pitch, roll)` 派生 rotation,顺序为 (x, y, z, w)
    let expected_quat = Quat::from_euler_ypr(0.5, 0.6, 0.7);
    let expected_rotation = quat_to_ffi_rotation(expected_quat);
    for (i, &expected) in expected_rotation.iter().enumerate() {
        assert!(
            (actual.rotation[i] - expected).abs() < 1e-5,
            "rotation[{i}] 失配: ffi={} expected={expected}",
            actual.rotation[i]
        );
    }
    scenario.destroy();
}

// ============================================================================
// case_it_06: 端到端 round-trip (5 body 推进 + 读回全部一致)
// ============================================================================

#[test]
fn case_it_06_end_to_end_round_trip() {
    let mut checker = InvariantChecker::new();
    let desc = IntegrationFixture::builder()
        .body_count(5)
        .build_descriptor();
    // SAFETY: `desc` 是存活的 `RuntimeDescriptor` 借用,`from_descriptor` 只克隆它;
    // 返回的 `StepScenario` 独占 runtime,由本用例末尾的 `destroy()` 负责释放。
    let scenario = unsafe { StepScenario::from_descriptor(&desc) };
    checker.check_body_count_eq("round_trip_count", 5, scenario.body_count() as u32);

    // 跑 10 次 step
    for _ in 0..10 {
        checker.check_ffi_success("round_trip_step", scenario.step(1.0 / 60.0));
    }

    // 读回 5 body 全部 transform,应与各 body 的"零旋转 + (idx,0,0)"一致
    for i in 0..5_u32 {
        let actual = scenario
            .get_transform(i)
            .unwrap_or_else(|e| panic!("body {i} get_transform 失败 rc={e}"));
        // builder 默认所有 body 初始 translation 均为 (0,0,0)(不按 idx 偏移),
        // 因此 5 个 body 在同样重力下应落到同一 y。断言覆盖:
        // 全部有限 + 下落位移等于解析解 + x/z 不受重力影响。
        for c in &actual.translation {
            assert!(c.is_finite(), "body {i} translation 非 finite: {actual:?}");
        }
        // v0.10 起 `gvpe_ffi_step` 真做半隐式(symplectic)Euler 积分,不再是只递增
        // 计数器。10 步 @dt=1/60、重力 (0,-9.81,0) 的解析位移:
        //   y_N = g*dt^2 * (1+2+...+N) = -9.81/3600 * 55 = -0.149875
        // 故此处按该解析值精确断言(比"位置不变"更强的契约),x/z 仍为 0。
        let dt = 1.0_f32 / 60.0;
        let steps = 10.0_f32;
        let expected_y = -9.81 * dt * dt * steps * (steps + 1.0) / 2.0;
        assert!(
            (actual.translation[1] - expected_y).abs() < 1e-5,
            "body {} 下落位移失配: ffi={} expected={}",
            i,
            actual.translation[1],
            expected_y
        );
        for j in [0_usize, 2_usize] {
            assert!(
                actual.translation[j].abs() < 1e-6,
                "body {} translation[{}] 不应被重力改变: {}",
                i,
                j,
                actual.translation[j]
            );
        }
        checker.add_pass();
    }

    scenario.destroy();
    checker.assert_all_pass();
}

// ============================================================================
// case_it_07 (extra): 验证 gvpe-it lib 自身 fixture 输出符合约定
// ============================================================================

// 内部一致性契约用逐位比较而非容差：`SingleBodyGoldenValues` 的 `transform_ffi`
// 是由 `translation_math` / `rotation_math` 逐字段复制派生的（同一次
// `single_body_golden()` 调用内，全程无算术运算），因此两侧必须**逐位相同**。
// 断言还兼带守住 FFI 槽位次序（rotation[3] == w、rotation[0] == x）；容差化会放过
// "复制路径分叉但幅度小于容差"的派生回归，削弱判别力。
#[test]
#[allow(clippy::float_cmp)]
fn case_it_07_golden_values_self_consistency() {
    let golden: SingleBodyGoldenValues = IntegrationFixture::builder()
        .translation(Vec3::new(1.0, 2.0, 3.0))
        .rotation_ypr([0.5, 0.6, 0.7])
        .single_body_golden();

    // 内部一致性:transform_ffi.translation 应 == translation_math 字段
    assert_eq!(
        golden.transform_ffi.translation[0],
        golden.translation_math.x
    );
    assert_eq!(
        golden.transform_ffi.translation[1],
        golden.translation_math.y
    );
    assert_eq!(
        golden.transform_ffi.translation[2],
        golden.translation_math.z
    );

    // 内部一致性:transform_ffi.rotation 应 == rotation_math 字段(同序)
    assert_eq!(golden.transform_ffi.rotation[0], golden.rotation_math.x);
    assert_eq!(golden.transform_ffi.rotation[1], golden.rotation_math.y);
    assert_eq!(golden.transform_ffi.rotation[2], golden.rotation_math.z);
    assert_eq!(golden.transform_ffi.rotation[3], golden.rotation_math.w);
}

// ============================================================================
// case_it_08 (extra): 验证 random fixture 跨多次调用确定性
// ============================================================================

// 确定性契约用逐位比较而非容差：两次 `random_50()` 各自跑一遍同种子的 ChaCha8，
// 断言的是"同输入 → 同比特流"。任何 1 ULP 的偏差都意味着随机流或派生字节序变了，
// 容差化恰好会把这类回归放过；抖动幅度也无处可查，无实测依据可定容差。
#[test]
#[allow(clippy::float_cmp)]
fn case_it_08_random_50_deterministic_across_calls() {
    let mut checker = InvariantChecker::new();
    let d1 = IntegrationFixture::random_50();
    let d2 = IntegrationFixture::random_50();

    // 同一 seed → 同一 body[0] translation.x
    let t0_a = d1.body(0).unwrap().initial_transform.translation.x;
    let t0_b = d2.body(0).unwrap().initial_transform.translation.x;
    assert_eq!(t0_a, t0_b, "random_50 跨调用必须 deterministic");
    checker.add_pass();

    // 同一 seed → 同一 body[0] YPR
    let ypr_a = d1
        .body(0)
        .unwrap()
        .initial_transform
        .rotation_yaw_pitch_roll;
    let ypr_b = d2
        .body(0)
        .unwrap()
        .initial_transform
        .rotation_yaw_pitch_roll;
    for (i, (&a, &b)) in ypr_a.iter().zip(ypr_b.iter()).enumerate() {
        assert_eq!(a, b, "YPR[{i}] 失配");
    }
    checker.add_pass();

    checker.assert_all_pass();
}

// ============================================================================
// case_it_09 (extra): 跨 crate step + readback 后 body_count 守恒
// ============================================================================

#[test]
fn case_it_09_step_preserves_body_count() {
    let mut checker = InvariantChecker::new();
    let desc = IntegrationFixture::builder()
        .body_count(10)
        .build_descriptor();
    // SAFETY: `desc` 是存活的 `RuntimeDescriptor` 借用,`from_descriptor` 只克隆它;
    // 返回的 `StepScenario` 独占 runtime,由本用例末尾的 `destroy()` 负责释放。
    let scenario = unsafe { StepScenario::from_descriptor(&desc) };
    checker.check_body_count_eq("pre_step_count", 10, scenario.body_count() as u32);

    // 1000 次 step (逼近压力,但 v0.9 skeleton step 只递增计数器,无物理计算,很快)
    for _ in 0..1000 {
        checker.check_ffi_success("mass_step", scenario.step(1.0 / 60.0));
    }

    // step 不增删 body(per v0.9 skeleton 限制)
    checker.check_body_count_eq("post_step_count", 10, scenario.body_count() as u32);

    scenario.destroy();
    checker.assert_all_pass();
}
