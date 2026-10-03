//! 示例 1：半隐式（symplectic）Euler 自由落体。
//!
//! 演示当前**可直接使用**的 Rust 侧 API：
//! - `gvpe_math`：自研向量 / 四元数（PROHIBIT-02 约束下无 glam / nalgebra）
//! - `gvpe_dynamics`：刚体状态 + 4 阶段 step 的 predict / integrate / finalize
//!
//! 每个 step 的调用顺序与 `gvpe-dynamics` 的契约一致：
//! `predict`（把 `mass * gravity` 累加进 `force`）→
//! `integrate_semi_implicit`（读 `force` 更新速度与位置）→
//! `finalize`（清零力累加器）。`predict` **不**清零 `force`，`finalize` 才清零
//! —— 顺序颠倒会导致重力被重复累加。
//!
//! ## 数值行为（实测，非估计）
//!
//! 恒定加速度 `a` 下，`N` 步后的位置闭式解是 `x_N = a·dt²·N(N+1)/2`
//! （比解析解 `-½at²` 多出半个步长的 `a·dt/2`，即一阶 `O(dt)` 偏差 ——
//! 半隐式 Euler 的位置精度是**一阶**，速度精度是二阶）。
//!
//! 本例 `a = -9.81`、`dt = 1/60`、`N = 60`：
//! - 半隐式闭式解 `x_60 = -4.9867`
//! - 解析解 `-0.5 * 9.81 * 1² = -4.905`
//! - 差值 `-0.0818` 恰为 `a·dt/2 = -9.81/120`
//!
//! 需要二阶位置精度时改用 `integrate_rk4`（本仓 v0.3 恒定力矩下退化为半隐式，
//! 见 `gvpe_dynamics::integrate_rk4` 的函数级注释）或减小 `dt`。

use gvpe_dynamics::{RigidBodyState, finalize, integrate_semi_implicit, predict, validate_dt};
use gvpe_math::{Quat, Vec3};

const GRAVITY: Vec3 = Vec3::new(0.0, -9.81, 0.0);
const DT: f32 = 1.0 / 60.0;
const STEPS: u32 = 60;

fn main() {
    // `validate_dt` 是本 crate 的入口参数校验：非有限值 / 非正 dt 返 Err。
    let dt = validate_dt(DT).expect("DT 必须是有限正数");

    // 质量 1 kg、惯量对角线 1 kg·m²（单位立方体近似），初速 0、原点释放。
    let mut body = RigidBodyState::dynamic(
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::ZERO,
        Vec3::ZERO,
        1.0,
        [1.0, 1.0, 1.0],
    );

    println!("step |      t |      y |  vel_y");
    println!("-----+--------+--------+--------");
    println!("   0 | {t:6.4} | {y:6.3} | {vy:6.3}", t = 0.0, y = body.position.y, vy = body.lin_vel.y);

    for step in 1..=STEPS {
        predict(&mut body, GRAVITY, dt);
        integrate_semi_implicit(&mut body, dt);
        finalize(&mut body);

        if step % 10 == 0 {
            println!(
                "{step:4} | {t:6.4} | {y:6.3} | {vy:6.3}",
                t = step as f32 * dt,
                y = body.position.y,
                vy = body.lin_vel.y
            );
        }
    }

    // 自检 1：命中半隐式 Euler 的闭式解 a·dt²·N(N+1)/2。
    let n = STEPS as f32;
    let expected = GRAVITY.y * dt * dt * n * (n + 1.0) * 0.5;
    let actual = body.position.y;
    assert!(
        (actual - expected).abs() < 1e-3,
        "半隐式闭式解应为 {expected}，实得 {actual}"
    );

    // 自检 2：与解析解的差恰为半个步长的重力（a·dt/2）。
    let analytic = -0.5 * 9.81 * (n * dt) * (n * dt);
    let half_step_offset = GRAVITY.y * dt * 0.5;
    assert!(
        ((actual - analytic) - half_step_offset).abs() < 1e-3,
        "偏差应为半个步长 {half_step_offset}，实得 {}",
        actual - analytic
    );

    // `validate` 检查状态不变式（旋转单位化、力非 NaN、inv_mass 合法等）。
    body.validate().expect("body 状态应满足不变式");

    println!();
    println!("OK: t=1s y = {actual:.4}（半隐式闭式解 {expected:.4}）");
    println!("    解析解 {analytic:.4}，差 {half_step:.4} = a*dt/2", half_step = actual - analytic);
}
