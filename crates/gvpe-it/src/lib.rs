//! `gvpe-it`: 集成测试 (Integration Test) 工程。
//!
//! 设计目标（per `docs/IT_TEST_DESIGN.md`）:
//!
//! 1. **跨 crate 数据流一致性**: `gvpe-math` (Vec3/Quat/Transform) →
//!    `gvpe-core` (BodySpec/RuntimeDescriptor) → `gvpe-ffi` (GvpeTransform/C ABI 出口)。
//!    验证 3 crate 之间的类型转换 / 字段布局 / 数值精度。
//! 2. **集成路径端到端**: 走真实公共 API（不走 `gvpe_ffi_runtime_create` + manual descriptor 注入），
//!    构造 `RuntimeDescriptor` → 透传 FFI → 读回数据,确认跨 crate 边界无信息丢失。
//! 3. **不变量**: `body_count` 守恒 / `get_transform` 返回值与初始 spec 一致 /
//!    `Quat::from_euler_ypr` 与 FFI 端 `rotation[4]` 字节序一致。
//!
//! ## 第 2 阶段: 物理 crate 集成（v0.10 / T7）
//!
//! 覆盖面从 `math` / `core` / `ffi` 扩到 `dynamics` / `collision` / `solver`:
//!
//! - [`physics_fixture`] —— 物理场景**数据** spec（自由落体 / 球对 / 接触链），
//!   全部带解析闭式解或解析参考值。
//! - [`physics_scenario`] —— 驱动上述 spec 走**真实物理公共 API**的运行时封装
//!   （不进 FFI）。
//! - 多 body 自由落体位置 / 速度符合半隐式 Euler 闭式解；球-球接触法向单位长度、
//!   穿透深度等于解析值；求解器接触残差逐次下降、累积冲量落在库仑摩擦锥内。
//!
//! ## 与 `gvpe-mock` 的关系
//!
//! - `gvpe-mock` 测 **C ABI 表面契约**（错误码矩阵 / 边界输入 / 5 入口行为）。
//! - `gvpe-it`   测 **crate 间集成正确性**（数据流 / 类型转换 / 不变量）。
//!
//! 两者**互补不重叠**。`gvpe-it` 也开启 `gvpe-ffi/mock` feature 以便用 `with_descriptor` 钩子。
//!
//! ## 公开 API
//!
//! 第 1 阶段（`math` + `core` + `ffi` 数据流）:
//!
//! - [`fixture::IntegrationFixture`] —— 跨 crate 共享 fixture (math + core + ffi 三层贯通)。
//! - [`scenario::StepScenario`] —— 单步 step + 跨 crate 数据校验的场景封装。
//! - [`invariant::InvariantChecker`] —— 不变量断言 helper。
//!
//! 第 2 阶段（`dynamics` + `collision` + `solver` 物理量）:
//!
//! - [`physics_fixture::PhysicsFixture`] —— 物理场景 builder 门面。
//! - [`physics_scenario::FreeFallScenario`] —— 多 body 自由落体。
//! - [`physics_scenario::SpherePairScenario`] —— 球-球碰撞对。
//! - [`physics_scenario::SolverConvergenceScenario`] —— 求解器迭代收敛。
//! - [`invariant::InvariantChecker`] —— 同一 helper（物理断言见 `check_scalar_*` 等）。

#![deny(unsafe_op_in_unsafe_fn, missing_debug_implementations, missing_docs)]
#![warn(non_ascii_idents)]

pub mod causal;
pub mod fixture;
pub mod invariant;
pub mod physics_fixture;
pub mod physics_scenario;
pub mod scenario;
