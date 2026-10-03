//! `gvpe-mock`: Physis C ABI 表面 mock 测试工程。
//!
//! 设计目标（per `docs/MOCK_TEST_DESIGN.md`）:
//!
//! 1. **覆盖 C ABI 全表面**: 5 个 `extern "C"` `入口（create/destroy/step/body_count`/
//!    `body_get_transform）每个都有正向路径` + 至少 1 条异常路径。
//! 2. **错误码矩阵**: 验证 `FfiError::code()` 与 C 端 `i32` 返回值的一致性。
//! 3. **边界输入**: null 句柄 / null 输出指针 / NaN dt / 负 dt / 越界 `body_idx` /
//!    double-free 防御。
//! 4. **两套 fixture**: `DeterministicFixture`（固定 seed,byte-for-byte 复现） +
//!    `StatisticalFixture`（小颗粒 `SmallRng` 种子,仅断言不变量）。
//!
//! ## 与 `gvpe-ffi::tests` 的差异
//!
//! `gvpe-ffi` 内嵌 `mod tests` 覆盖单入口 smoke test。`gvpe-mock` 是**对外的
//! 演示 + 验收工程**: 跑在独立的 crate、独立的 `PowerShell` 脚本下,失败时
//! 输出**错误码 + 入口名 + 期望值/实际值** 的人类可读报告,不污染主仓 CI。
//!
//! ## 公开 API
//!
//! - [`fixture::DeterministicFixture`] —— 固定 seed 的 fixture。
//! - [`fixture::StatisticalFixture`] —— 随机化 + 固定 seed 的 fixture。
//! - [`runtime::MockRuntime`] —— 跨 FFI 边界的 runtime handle 包装(管理 destroy 生命周期)。
//! - [`report::TestReport`] / [`report::TestStatus`] —— 测试报告聚合。

#![deny(unsafe_op_in_unsafe_fn, missing_debug_implementations, missing_docs)]
#![warn(non_ascii_idents)]

pub mod fixture;
pub mod report;
pub mod runtime;

// ============================================================================
// 重新导出,方便 tests/ 集成测试 + PowerShell 报告脚本使用
// ============================================================================

pub use fixture::{DeterministicFixture, FixtureBody, StatisticalFixture};
pub use report::{TestReport, TestStatus};
pub use runtime::MockRuntime;
