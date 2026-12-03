//! `gvpe-dynamics` 时间步进回归（**公开 API** 视角）。
//!
//! ## 为什么要有这一层
//!
//! crate 内只有 `src/tests.rs` 一个单元测试模块，与被测代码**同 crate**。
//! 真正会出事的回归是**公开面**回归：`pub use` 导出被改动、`pub fn` 签名被改动、
//! 公开结构体字段被改动 —— 这些都会让下游 crate（`gvpe-runtime` / `gvpe-solver` /
//! `gvpe-ffi`）编译失败或行为漂移，而 crate 内单元测试**照样全绿**。
//!
//! 本文件只经由 `gvpe_dynamics` 的**公开导出**调用，钉住下列不变量：
//!
//! - **半隐式 Euler 的位置-速度一致性**：`v_{n+1} = v_n + a·dt` 先于
//!   `x_{n+1} = x_n + v_{n+1}·dt`（用**更新后**的速度推进位置）；
//! - **显式 Euler 的对照口径**：`x_{n+1} = x_n + v_n·dt`（用**旧**速度），
//!   与半隐式在同一场景下产生**可区分**的结果；
//! - **`Rk4` 步进器的当前退化语义**：恒定力矩下 `k1 = k2 = k3 = k4` ⇒ 与半隐式
//!   Euler **逐位**相同（`crates/gvpe-dynamics/src/step.rs` 的 `integrate_rk4`
//!   注释明载）；
//! - **重力累加**：`F += m·g`（质量加权），static body 为 no-op；
//! - **静止体不被唤醒**：static body 的加力 / 加矩 / 积分全部无效，位置与速度不变；
//! - **累加器清理**：`step()` 末尾 `finalize` 把 `force` / `torque` 归零；
//! - **时间步长契约**：`dt <= 0` / `NaN` 被 `validate_dt` 与 `DynamicsWorld::step` 拒绝；
//! - **旋转积分**：多步之后四元数仍是单位长度；
//! - **world 生命周期**：`body_count` / `island_count` / `remove_body` / 陈旧句柄拒绝。
//!
//! ## crate 级 lint 允许说明
//!
//! 与 crate 根 `lib.rs` 对齐：
//! - `clippy::doc_markdown`：集成测试的模块级 doc 沿用 crate 内注释风格；
//! - `clippy::many_single_char_names`：物理夹具里的 `a` / `n` / `g` 是物理惯例；
//! - `clippy::missing_const_for_fn`：测试夹具不需要 `const fn`。

#![allow(clippy::doc_markdown)]
#![allow(clippy::many_single_char_names)]
#![allow(clippy::missing_const_for_fn)]
// suboptimal_flops 会建议把 `1.0 + k * dt` 改写成 `k.mul_add(dt, 1.0)` —— 但 mul_add 是
// **融合乘加**，舍入结果与被测实现 `apply_damping` 里的 `1.0 + k * dt` 不同；本测试要
// 镜像实现的算术，改成 mul_add 就变成在比"融合 vs 非融合"，不是同一件事。故显式豁免。
#![allow(clippy::suboptimal_flops)]
// float_cmp：`validate_dt` 的错误回显要求**逐位**等于传入的 dt（0.0 / -1.0 / INFINITY），
// 改成带误差容限的比较会把断言**削弱**。NaN 分支由 `v.is_nan()` 单独覆盖。
#![allow(clippy::float_cmp)]

use gvpe_core::PhysicsProfile;
use gvpe_dynamics::{
    apply_damping, apply_gravity, finalize, integrate, integrate_explicit, integrate_rk4,
    integrate_semi_implicit, predict, validate_dt, DynamicsError, DynamicsWorld, RigidBodyState,
    TimeStepper,
};
use gvpe_math::{Quat, Vec3};

// ============================================================================
// 夹具
// ============================================================================

/// 数值断言：`|actual - expected| <= tol`。
fn assert_close(actual: f32, expected: f32, tol: f32, tag: &str) {
    assert!(
        (actual - expected).abs() <= tol,
        "{tag}: 实际 {actual}，期望 {expected}，容差 {tol}"
    );
}

/// 向量逐分量数值断言。
fn assert_vec_close(actual: Vec3, expected: Vec3, tol: f32, tag: &str) {
    assert_close(actual.x, expected.x, tol, &format!("{tag}.x"));
    assert_close(actual.y, expected.y, tol, &format!("{tag}.y"));
    assert_close(actual.z, expected.z, tol, &format!("{tag}.z"));
}

/// 无阻尼的 solid profile（`DynamicsWorld::step` 的默认路径带阻尼，会污染闭式解）。
fn undamped_profile(mass: f32) -> PhysicsProfile {
    let mut p = PhysicsProfile::from_mass(mass);
    p.damping_linear = 0.0;
    p.damping_angular = 0.0;
    p
}

/// 动态刚体（质量 `2`，惯量对角线全 `1`，零速度）。
fn dynamic_body() -> RigidBodyState {
    RigidBodyState::dynamic(
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::ZERO,
        Vec3::ZERO,
        2.0,
        [1.0, 1.0, 1.0],
    )
}

// ============================================================================
// 判定 1：半隐式 Euler 的位置-速度一致性
// ============================================================================

/// 半隐式 Euler 必须**先更新速度、再用新速度推进位置**。
///
/// 闭式：`a = F/m = 10/2 = 5`；`v = 0 + 5·dt`；`x = 0 + v·dt`。
#[test]
fn semi_implicit_euler_updates_velocity_before_position() {
    let mut body = dynamic_body();
    body.add_force(Vec3::new(10.0, 0.0, 0.0));
    let dt = 0.5;
    integrate_semi_implicit(&mut body, dt);
    assert_close(body.lin_vel.x, 2.5, 1e-5, "更新后的线速度");
    assert_close(body.position.x, 1.25, 1e-5, "用新速度推进的位置");
    assert_close(body.position.y, 0.0, 1e-6, "未受力方向的位置");
}

/// **差分对照**：显式 Euler 用**旧**速度推进位置，与半隐式结果**可区分**。
#[test]
fn explicit_euler_uses_pre_update_velocity_for_position() {
    let mut body = dynamic_body();
    body.add_force(Vec3::new(10.0, 0.0, 0.0));
    let dt = 0.5;
    integrate_explicit(&mut body, dt);
    assert_close(body.lin_vel.x, 2.5, 1e-5, "显式步进的线速度");
    assert_close(
        body.position.x,
        0.0,
        1e-6,
        "显式步进用旧速度推进位置（应为 0）",
    );
}

/// `integrate` 按 `TimeStepper` 派发，必须与对应专用积分器**逐位**一致。
#[test]
fn integrate_dispatch_matches_dedicated_integrators() {
    let dt = 0.25;

    let mut semi_a = dynamic_body();
    semi_a.add_force(Vec3::new(3.0, -2.0, 1.0));
    let mut semi_b = semi_a;
    integrate_semi_implicit(&mut semi_a, dt);
    integrate(&mut semi_b, dt, TimeStepper::SemiImplicitEuler);
    assert_eq!(
        semi_a.position.x.to_bits(),
        semi_b.position.x.to_bits(),
        "SemiImplicitEuler 派发结果应逐位相同"
    );
    assert_eq!(
        semi_a.lin_vel.y.to_bits(),
        semi_b.lin_vel.y.to_bits(),
        "SemiImplicitEuler 派发结果应逐位相同"
    );

    let mut exp_a = dynamic_body();
    exp_a.add_force(Vec3::new(3.0, -2.0, 1.0));
    let mut exp_b = exp_a;
    integrate_explicit(&mut exp_a, dt);
    integrate(&mut exp_b, dt, TimeStepper::ExplicitEuler);
    assert_eq!(
        exp_a.position.x.to_bits(),
        exp_b.position.x.to_bits(),
        "ExplicitEuler 派发结果应逐位相同"
    );
}

/// `Rk4` 步进器在恒定力矩下退化为半隐式 Euler（**逐位**相同）。
///
/// 依据：`crates/gvpe-dynamics/src/step.rs` 的 `integrate_rk4` 文档
/// （"MVP 阶段 Rk4 == SemiImplicitEuler（恒定力矩下 k1 = k2 = k3 = k4）"）。
#[test]
fn rk4_stepper_is_bitwise_identical_to_semi_implicit_for_constant_torque() {
    let dt = 0.125;
    let mut rk4 = dynamic_body();
    rk4.add_force(Vec3::new(3.0, -2.0, 1.0));
    rk4.add_torque(Vec3::new(0.5, 0.25, -0.75));
    let mut semi = rk4;
    integrate_rk4(&mut rk4, dt);
    integrate_semi_implicit(&mut semi, dt);
    assert_eq!(
        rk4.position.x.to_bits(),
        semi.position.x.to_bits(),
        "Rk4 与半隐式的位置应逐位相同"
    );
    assert_eq!(
        rk4.lin_vel.z.to_bits(),
        semi.lin_vel.z.to_bits(),
        "Rk4 与半隐式的线速度应逐位相同"
    );
    assert_eq!(
        rk4.ang_vel.x.to_bits(),
        semi.ang_vel.x.to_bits(),
        "Rk4 与半隐式的角速度应逐位相同"
    );
    assert_eq!(
        rk4.rotation.x.to_bits(),
        semi.rotation.x.to_bits(),
        "Rk4 与半隐式的旋转应逐位相同"
    );
}

/// `TimeStepper::is_symplectic` 的口径：只有半隐式 Euler 是辛的。
#[test]
fn time_stepper_reports_only_semi_implicit_as_symplectic() {
    assert!(TimeStepper::SemiImplicitEuler.is_symplectic());
    assert!(!TimeStepper::ExplicitEuler.is_symplectic());
    assert!(!TimeStepper::Rk4.is_symplectic());
    assert_eq!(TimeStepper::default(), TimeStepper::SemiImplicitEuler);
}

// ============================================================================
// 判定 2：重力累加与静止体
// ============================================================================

/// 重力必须按**质量加权**累加（`F += m·g`）。
#[test]
fn gravity_accumulates_mass_weighted_force() {
    let mut body = dynamic_body();
    apply_gravity(&mut body, Vec3::new(0.0, -9.81, 0.0));
    assert_close(body.force.y, -19.62, 1e-4, "m = 2 时的重力累加");
    assert_close(body.force.x, 0.0, 1e-6, "水平方向不应有重力");
    // 二次累加应叠加（不清零）。
    apply_gravity(&mut body, Vec3::new(0.0, -9.81, 0.0));
    assert_close(body.force.y, -39.24, 1e-4, "二次累加应叠加");
}

/// 静止体：加力 / 加矩 / 重力全部 no-op，积分后位置与速度不变。
#[test]
fn static_body_ignores_forces_and_never_moves() {
    let mut body = RigidBodyState::fixed(Vec3::new(1.0, 2.0, 3.0), Quat::IDENTITY);
    assert!(body.is_static(), "fixed 构造的 body 必须是 static");

    body.add_force(Vec3::new(100.0, 0.0, 0.0));
    body.add_torque(Vec3::new(0.0, 100.0, 0.0));
    apply_gravity(&mut body, Vec3::new(0.0, -9.81, 0.0));
    assert_vec_close(body.force, Vec3::ZERO, 0.0, "static body 的力累加器");
    assert_vec_close(body.torque, Vec3::ZERO, 0.0, "static body 的力矩累加器");

    integrate_semi_implicit(&mut body, 0.5);
    assert_vec_close(
        body.position,
        Vec3::new(1.0, 2.0, 3.0),
        0.0,
        "static body 的位置",
    );
    assert_vec_close(body.lin_vel, Vec3::ZERO, 0.0, "static body 的线速度");
    assert_vec_close(body.ang_vel, Vec3::ZERO, 0.0, "static body 的角速度");
}

/// 自由落体的**离散闭式解**：半隐式 Euler 在恒定重力下
/// `y_N = ½·g·dt²·N·(N+1)`（注意比连续解多一个 `N+1` 因子）。
///
/// # 关于累加器清理
///
/// `apply_gravity` 是**累加**语义（`F += m·g`），清零是 `finalize` 的职责 ——
/// `DynamicsWorld::step` 的主循环就是 `predict → integrate → finalize → validate`。
/// 因此每步必须 `finalize`，否则重力会**逐步累加**，速度变成三角数
/// `g·dt·N(N+1)/2` 而不是 `g·dt·N`。
///
/// （实测事故 2026-12-03：本用例原先漏了 `finalize`，N = 100 时实测
///  `-495.4049`，恰好等于 `5050 · (g·dt)`（`5050 = 100·101/2`），
///  与期望值 `-9.81` 相差 **50.5 倍 = (N+1)/2** —— 这个比值正是
///  「三角数累加」的指纹，与步长 / 步数约定无关。）
#[test]
fn free_fall_matches_discrete_semi_implicit_closed_form() {
    let dt = 0.01_f32;
    let steps = 100_usize;
    let g = -9.81_f32;
    let mut body = dynamic_body();
    for _ in 0..steps {
        apply_gravity(&mut body, Vec3::new(0.0, g, 0.0));
        integrate_semi_implicit(&mut body, dt);
        // 清零力 / 力矩累加器（与 `DynamicsWorld::step` 的主循环同序）。
        finalize(&mut body);
    }
    let n = steps as f32;
    let expected_v = g * dt * n;
    let expected_y = 0.5 * g * dt * dt * n * (n + 1.0);
    assert_close(body.lin_vel.y, expected_v, 1e-3, "第 N 步的线速度");
    assert_close(body.position.y, expected_y, 1e-3, "第 N 步的下落高度");
}

// ============================================================================
// 判定 3：阻尼
// ============================================================================

/// 阻尼按指数近似衰减：`v *= 1 / (1 + k·dt)`；`k = 0` 时是恒等变换。
#[test]
fn damping_uses_exponential_decay_approximation() {
    let profile = PhysicsProfile::default_solid();
    let mut body = dynamic_body();
    body.lin_vel = Vec3::new(10.0, 0.0, 0.0);
    body.ang_vel = Vec3::new(0.0, 4.0, 0.0);
    let dt = 1.0_f32;
    let k = profile.damping_linear;
    apply_damping(&mut body, &profile, dt);
    assert_close(body.lin_vel.x, 10.0 / (1.0 + k * dt), 1e-5, "线性阻尼衰减");
    let ka = profile.damping_angular;
    assert_close(body.ang_vel.y, 4.0 / (1.0 + ka * dt), 1e-5, "角阻尼衰减");
}

/// 零阻尼必须是恒等变换（速度逐位不变）。
#[test]
fn zero_damping_is_identity() {
    let mut profile = PhysicsProfile::default_solid();
    profile.damping_linear = 0.0;
    profile.damping_angular = 0.0;
    let mut body = dynamic_body();
    body.lin_vel = Vec3::new(1.0, 2.0, 3.0);
    body.ang_vel = Vec3::new(4.0, 5.0, 6.0);
    apply_damping(&mut body, &profile, 1.0);
    assert_vec_close(body.lin_vel, Vec3::new(1.0, 2.0, 3.0), 0.0, "零阻尼线速度");
    assert_vec_close(body.ang_vel, Vec3::new(4.0, 5.0, 6.0), 0.0, "零阻尼角速度");
}

// ============================================================================
// 判定 4：累加器生命周期与时间步长契约
// ============================================================================

/// `finalize` 把 `force` / `torque` 归零。
#[test]
fn finalize_clears_force_and_torque_accumulators() {
    let mut body = dynamic_body();
    body.add_force(Vec3::new(1.0, 2.0, 3.0));
    body.add_torque(Vec3::new(4.0, 5.0, 6.0));
    finalize(&mut body);
    assert_vec_close(body.force, Vec3::ZERO, 0.0, "finalize 后的力累加器");
    assert_vec_close(body.torque, Vec3::ZERO, 0.0, "finalize 后的力矩累加器");
}

/// `validate_dt` 只接受正的有限步长。
#[test]
fn validate_dt_rejects_non_positive_and_non_finite_steps() {
    assert_close(
        validate_dt(0.016).expect("正的有限 dt 必须被接受"),
        0.016,
        1e-9,
        "合法 dt 的回传值",
    );
    for bad in [0.0_f32, -1.0_f32, f32::NAN, f32::INFINITY] {
        match validate_dt(bad) {
            Err(DynamicsError::InvalidTimeStep(v)) => {
                assert!(
                    v.is_nan() || v == bad || v.is_infinite(),
                    "错误里回传的 dt 应与输入一致：{v}"
                );
            }
            Ok(v) => panic!("dt = {bad} 必须被拒绝，却返回 Ok({v})"),
            Err(other) => panic!("dt = {bad} 的错误类型应为 InvalidTimeStep，实测 {other:?}"),
        }
    }
}

/// `predict` 只施加重力，不移动位置 / 旋转。
#[test]
fn predict_applies_gravity_without_moving_the_body() {
    let mut body = dynamic_body();
    body.add_force(Vec3::new(1.0, 0.0, 0.0));
    let before = body.position;
    predict(&mut body, Vec3::new(0.0, -9.81, 0.0), 0.016);
    assert_vec_close(body.position, before, 0.0, "predict 后的位置");
    // 用户力保留（不清零），重力叠加在其上。
    assert_close(body.force.x, 1.0, 1e-6, "predict 后的水平力");
    assert_close(body.force.y, -19.62, 1e-4, "predict 后的重力");
}

// ============================================================================
// 判定 5：旋转积分与状态不变式
// ============================================================================

/// 多步角速度积分之后，四元数仍必须是单位长度。
#[test]
fn rotation_stays_unit_length_after_many_integrations() {
    let mut body = dynamic_body();
    body.add_torque(Vec3::new(0.0, 0.0, 1.0));
    let dt = 0.01_f32;
    for _ in 0..500 {
        integrate_semi_implicit(&mut body, dt);
    }
    let len = body.rotation.length();
    assert!(
        (len - 1.0).abs() <= 1e-3,
        "500 步后四元数长度 {len} 偏离单位长度"
    );
    assert!(body.validate().is_ok(), "积分后状态必须自洽");
}

/// `RigidBodyState::dynamic` 把旋转归一化。
#[test]
fn dynamic_body_normalizes_rotation_on_construction() {
    let q = Quat::new(0.0, 0.0, 0.0, 2.0);
    let body = RigidBodyState::dynamic(Vec3::ZERO, q, Vec3::ZERO, Vec3::ZERO, 1.0, [1.0, 1.0, 1.0]);
    assert_close(body.rotation.length(), 1.0, 1e-6, "归一化后的四元数长度");
    assert_close(body.inv_mass, 1.0, 1e-6, "inv_mass = 1/m");
}

/// 非法质量 / 惯量必须 panic（契约明示）。
#[test]
#[should_panic(expected = "dynamic body mass")]
fn dynamic_body_rejects_non_positive_mass() {
    let _ = RigidBodyState::dynamic(
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::ZERO,
        Vec3::ZERO,
        0.0,
        [1.0, 1.0, 1.0],
    );
}

/// 非法惯量必须 panic（契约明示）。
#[test]
#[should_panic(expected = "dynamic body")]
fn dynamic_body_rejects_non_positive_inertia() {
    let _ = RigidBodyState::dynamic(
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::ZERO,
        Vec3::ZERO,
        1.0,
        [1.0, 0.0, 1.0],
    );
}

// ============================================================================
// 判定 6：DynamicsWorld 生命周期与主循环
// ============================================================================

/// `DynamicsWorld` 的 body / island 计数与移除语义。
#[test]
fn world_tracks_body_and_island_counts_and_removal() {
    let mut world = DynamicsWorld::new();
    assert_eq!(world.body_count(), 0);
    assert_eq!(world.island_count(), 0);

    let a = world
        .spawn_dynamic(
            Vec3::ZERO,
            Quat::IDENTITY,
            1.0,
            [1.0, 1.0, 1.0],
            undamped_profile(1.0),
        )
        .expect("动态 body 应生成成功");
    let b = world
        .spawn_fixed(Vec3::new(0.0, 5.0, 0.0), Quat::IDENTITY)
        .expect("静态 body 应生成成功");
    assert_eq!(world.body_count(), 2);
    assert_eq!(world.island_count(), 2, "MVP 每个 body 自成一个 island");

    world.remove_body(a).expect("移除应成功");
    assert_eq!(world.body_count(), 1);
    assert_eq!(
        world.island_count(),
        2,
        "island 列表不回收，但 body 少了一个"
    );
    world.remove_body(b).expect("移除应成功");
    assert_eq!(world.body_count(), 0);
}

/// 陈旧句柄（use-after-free）必须被拒绝而不是 panic。
#[test]
fn stale_body_handle_is_rejected_after_removal() {
    let mut world = DynamicsWorld::new();
    let h = world
        .spawn_dynamic(
            Vec3::ZERO,
            Quat::IDENTITY,
            1.0,
            [1.0, 1.0, 1.0],
            undamped_profile(1.0),
        )
        .expect("动态 body 应生成成功");
    world.remove_body(h).expect("移除应成功");
    match world.body(h) {
        Err(DynamicsError::HandleStale(_)) => {}
        Ok(_) => panic!("已释放的句柄必须被拒绝"),
        Err(other) => panic!("错误类型应为 HandleStale，实测 {other:?}"),
    }
}

/// `step` 拒绝非法时间步长。
#[test]
fn world_step_rejects_invalid_time_step() {
    let mut world = DynamicsWorld::new();
    for bad in [0.0_f32, -0.5_f32, f32::NAN] {
        match world.step(bad) {
            Err(DynamicsError::InvalidTimeStep(_)) => {}
            Ok(()) => panic!("dt = {bad} 必须被拒绝"),
            Err(other) => panic!("错误类型应为 InvalidTimeStep，实测 {other:?}"),
        }
    }
}

/// `step` 末尾清零力 / 力矩累加器。
#[test]
fn world_step_clears_force_accumulators() {
    let mut world = DynamicsWorld::new();
    let h = world
        .spawn_dynamic(
            Vec3::ZERO,
            Quat::IDENTITY,
            1.0,
            [1.0, 1.0, 1.0],
            undamped_profile(1.0),
        )
        .expect("动态 body 应生成成功");
    {
        let body = world.body_mut(h).expect("body 应存在");
        body.add_force(Vec3::new(1.0, 0.0, 0.0));
        body.add_torque(Vec3::new(0.0, 1.0, 0.0));
    }
    world.step(0.01).expect("step 应成功");
    let body = world.body(h).expect("body 应存在");
    assert_vec_close(body.force, Vec3::ZERO, 0.0, "step 后的力累加器");
    assert_vec_close(body.torque, Vec3::ZERO, 0.0, "step 后的力矩累加器");
}

/// `step` 的单步结果必须与手工的 `predict + integrate` 口径一致。
#[test]
fn world_step_matches_manual_predict_and_integrate() {
    let dt = 0.01_f32;
    let gravity = Vec3::new(0.0, -9.81, 0.0);

    let mut world = DynamicsWorld::new();
    world.set_gravity(gravity);
    let h = world
        .spawn_dynamic(
            Vec3::ZERO,
            Quat::IDENTITY,
            1.0,
            [1.0, 1.0, 1.0],
            undamped_profile(1.0),
        )
        .expect("动态 body 应生成成功");
    world.step(dt).expect("step 应成功");
    let stepped = *world.body(h).expect("body 应存在");

    let mut manual = RigidBodyState::dynamic(
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::ZERO,
        Vec3::ZERO,
        1.0,
        [1.0, 1.0, 1.0],
    );
    predict(&mut manual, gravity, dt);
    integrate_semi_implicit(&mut manual, dt);
    finalize(&mut manual);

    assert_eq!(
        stepped.position.y.to_bits(),
        manual.position.y.to_bits(),
        "world.step 的位置应与手工口径逐位相同"
    );
    assert_eq!(
        stepped.lin_vel.y.to_bits(),
        manual.lin_vel.y.to_bits(),
        "world.step 的线速度应与手工口径逐位相同"
    );
}

/// world 里的静态 body 在 `step` 之后**不得**移动。
#[test]
fn world_step_leaves_static_body_untouched() {
    let mut world = DynamicsWorld::new();
    let g = world
        .spawn_fixed(Vec3::new(0.0, 10.0, 0.0), Quat::IDENTITY)
        .expect("静态 body 应生成成功");
    for _ in 0..100 {
        world.step(0.01).expect("step 应成功");
    }
    let body = world.body(g).expect("body 应存在");
    assert_vec_close(
        body.position,
        Vec3::new(0.0, 10.0, 0.0),
        0.0,
        "静态 body 的位置",
    );
    assert_vec_close(body.lin_vel, Vec3::ZERO, 0.0, "静态 body 的线速度");
}

/// `world` 的重力 / 步进器读写器必须往返一致。
#[test]
fn world_gravity_and_stepper_accessors_round_trip() {
    let mut world = DynamicsWorld::new();
    let g = Vec3::new(1.0, -2.0, 3.0);
    world.set_gravity(g);
    assert_eq!(world.gravity(), g);
    world.set_stepper(TimeStepper::ExplicitEuler);
    assert_eq!(world.stepper(), TimeStepper::ExplicitEuler);
    assert_eq!(world.stepper(), TimeStepper::ExplicitEuler);
}

/// `body_island` / `island_bodies` 的一致性：每个活跃 body 必属于一个 island。
#[test]
fn world_island_membership_is_consistent() {
    let mut world = DynamicsWorld::new();
    let h = world
        .spawn_dynamic(
            Vec3::ZERO,
            Quat::IDENTITY,
            1.0,
            [1.0, 1.0, 1.0],
            undamped_profile(1.0),
        )
        .expect("动态 body 应生成成功");
    let island = world.body_island(h).expect("body 应属于某个 island");
    let members = world.island_bodies(island).expect("island 应存在").to_vec();
    assert_eq!(members.len(), 1, "MVP 每个 island 只有一个 body");
    assert_eq!(members[0], h, "island 成员应是该 body");
}

/// `island_bodies` 对越界 island 句柄必须报错而不是 panic。
#[test]
fn world_rejects_out_of_range_island_handle() {
    let world = DynamicsWorld::new();
    let bad = gvpe_core::IslandHandle::new(999);
    match world.island_bodies(bad) {
        Err(DynamicsError::IslandInvalid(h)) => assert_eq!(h, bad),
        Ok(_) => panic!("越界 island 句柄必须被拒绝"),
        Err(other) => panic!("错误类型应为 IslandInvalid，实测 {other:?}"),
    }
}
