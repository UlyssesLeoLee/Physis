//! `gvpe-solver`：GVPE 约束求解器。
//!
//! 依据 [`GVPE-DOC-07`]（`docs/02_modules/07_solver_design.md`）：
//! - **MVP 第一世代**：Sequential Impulse / PGS（自研）。
//! - 统一行格式 [`ConstraintRow`]：所有约束（接触、摩擦、未来关节）展开为该格式。
//! - Warm-starting：上一帧 `lambda` 作本帧初值（`lambda` 跨帧保留）。
//! - 摩擦：Coulomb 摩擦锥 → box 近似（`FrictionConfig` + [`crate::friction::update_friction_bounds`]）。
//! - Sleeping：连续 N 帧速度低于阈值 → [`crate::body::SleepState::Sleeping`]。
//!
//! [`GVPE-DOC-07`]: ../../../docs/02_modules/07_solver_design.md
//!
//! ## MVP 显式不做
//!
//! - XPBD（post-MVP；`ConstraintRow.compliance` 字段已预留）。
//! - 关节（除验证 `ConstraintRow` 抽象的最小关节外）。
//! - 连续碰撞检测（CCD，per §6.5）。
//!
//! ## `KNOWN_GAPS`
//!
//! | # | 缺口 | 状态 | 实测证据 |
//! |---|---|---|---|
//! | 1 | **warm-start 语义二职混用**：`row.lambda` 同时是「本子步的累加冲量」与「下子步的暖启动初值」 | **开放**（根因已定位，2026-10-06） | 静止球稳态 `lambda = 3.759294`，理论值约 `0.326`（`m*(g*h+|bias|)`），**11.5×**；且与 `iterations ∈ {1,2,4,8,12}` **完全无关** ⇒ 是收敛值而非按迭代过冲 |
//! | 2 | **睡眠体行 λ 无界累积** | **开放**（根因已定位，修法已实证） | `flush_scratch` 不对睡眠体施加冲量 ⇒ `jv` 冻结 ⇒ `delta_lambda` 每轮相同 ⇒ 每子步推高 `iterations × |bias|`。实测每帧固定 **+1.95**，120 帧到 **192.95**（理论 `m*g*h ≈ 0.16`，约 **1180×**） |
//! | 3 | **摩擦 box 与法向 λ 不同步** | **开放**（修 #1 时暴露） | `sync_friction_bounds` 在每轮 sweep **开头**按当时的 `lambda_n` 刷 box；若 `lambda_n` 在本轮内掉到 0，box 仍留旧值。实测出现过「法向 λ = 0 而摩擦界 = ±0.18」——**无法向冲量却有摩擦冲量，违反库仑锥** |
//!
//! ### #1 的根因（已实测确认，勿重走）
//!
//! 标准 warm-start 由**两件事**组成，两件都要做：
//!
//! 1. 把上一子步的冲量设为 `row.lambda` 的**初值** —— 本仓做了；
//! 2. 把这份冲量**施加**到 body 速度上 —— 本仓**从来没做**。
//!
//! 只做 1 不做 2 时，`solve_row` 的残差 `jv + bias` 里不含那份冲量的贡献，
//! 收敛条件解出
//!
//! ```text
//! k * (lambda - lambda_prev) = -bias - jv_0   ⇒   lambda = lambda_prev + |bias| / k
//! ```
//!
//! 即 **λ 每子步棘轮式爬升、永不收敛到常数**。
//!
//! **已试过并撤回的修法**（2026-10-06）：在迭代循环前把 `row.lambda` 累加进
//! scratch，由第一次 `flush_scratch` 施加到 body 速度。残差方程推得自洽，且
//! `golden_split_regression` 的 `lambda_sum` 从 `> 1.0` 掉到 **0.08175**
//! （约 12× 缩减，数据强力支持根因判断）—— **但它让 `gvpe-it` 两条物理不变量
//! 由绿转红**：
//!
//! - `case_it_26_friction_impulse_within_coulomb_cone`：`stacked(2)` 逐次求解的
//!   λ 是 `0 → 0.6 → 0 → 0 → …`（第 1 次完美收敛、残差 1.2 → 0），而摩擦界仍是
//!   `±0.18` ⇒ 正是缺口 #3，且**违反库仑锥**；
//! - `case_it_23_contact_residual_decreases_monotonically`：残差序列出现 1 个逆序点。
//!
//! 那不是「测试过时」——无法向冲量却有摩擦冲量是**真物理问题**。修法已撤回，
//! 撤回理由写进了 [`Solver::solve_rows`] 的注释。
//!
//! ### 为什么这不是「再打一个补丁」能解决的
//!
//! `row.lambda` 的两个语义互相污染，才依次表现为 #2 的无界累积与 #1 的棘轮
//! 爬升：#2 修掉「睡眠体行照涨」，#1 修掉「暖初值不参与残差」，但两者都是在
//! **同一个字段**上打补丁。正解是把这个二职**拆开**——累加器只管本子步，暖初值
//! 由调用方以独立通道传入，且要同时解决 #3 的 box 同步。属独立的设计批次。
//!
//! ### 复现方式
//!
//! ```text
//! 1 kg 球（半径 0.5）静置于 y=0.5 的静态地面上，dt=1/60、bias_beta=0.2、
//! iterations=12。跑 ~40 帧后读约束行的 lambda：稳态 3.759294。
//! 把 iterations 改成 1/2/4/8/12，稳态值不变（故与迭代数无关）。
//! ```
//!
//! 配套的两个下游缺口见 `gvpe-runtime` 的 `KNOWN_GAPS` #7（求解结果未写回
//! `self.rows`，warm-start 在生产里是 no-op）与 `gvpe-constraint` 的 #10
//! （关节行 warm-start 未接 runtime）。

//!
//! ## 求解流程
//!
//! ```text
//! warm-start (use previous lambda)
//!   → N × GS sweep over rows within island
//!   → project impulse bounds each sweep
//!   → integrate (apply accumulated impulse, force/torque, then position/rotation)
//!   → tick sleeping
//! ```
//!
//! ## 模块
//!
//! - [`body`]：刚体状态 [`RigidBody`] + 池 [`BodySlab`] + sleep 状态 [`SleepState`]。
//! - [`constraint`]：单行 [`ConstraintRow`]。
//! - [`solver`]：求解器主入口 [`Solver`] + [`Island`] + [`SolverConfig`]。
//! - [`friction`]：Coulomb box 近似。
//! - [`sleep`]：sleeping 状态机 + [`SleepConfig`]。
//! - [`error`]：求解器错误 [`SolverError`]。

#![deny(unsafe_op_in_unsafe_fn, missing_debug_implementations, missing_docs)]
#![warn(non_ascii_idents)]

mod body;
mod constraint;
mod error;
mod friction;
mod sleep;
mod solver;

pub use body::{BodySlab, RigidBody, SleepState};
pub use constraint::ConstraintRow;
pub use error::SolverError;
pub use friction::{
    build_friction_rows, friction_bounds, tangent_pair, update_friction_bounds, FrictionConfig,
};
pub use sleep::{force_sleep, tick_sleep, wake_up, SleepConfig};
pub use solver::{effective_mass, j_dot_v, Island, Solver, SolverConfig};

#[cfg(test)]
mod tests;
