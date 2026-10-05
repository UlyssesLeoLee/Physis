//! 测试报告聚合: 单元测试 / 集成测试结果 → 人类可读结构体 → `PowerShell` 脚本读取。
//!
//! ## 为什么需要独立 report 模块
//!
//! `cargo test` 本身的输出是文本流,PowerShell 解析 `-- --format=json` 输出可靠。
//! 但**报告层**（每个用例的"期望/实际/错误码"）需要 mock crate 自己拥有结构化表达,
//! 避免 `PowerShell` 去正则解析 `cargo` 输出。
//!
//! ## 形态
//!
//! - [`TestStatus`] enum: Pass / Fail / Error。
//! - [`TestReport`] struct: 一次跑测的所有用例 + 汇总计数。
//! - `add_case` / `summary` 方法: 内部 helper,集成测试和单元测试都可用。
//!
//! `PowerShell` 侧走 `cargo test --message-format=json` + 自定义 env var 拿这个
//! 结构体,不在 `PowerShell` 侧做正则解析（见 `scripts/run_mock_tests.ps1` §3）。

use std::fmt::{self, Write};

/// 单条 mock 用例的执行状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestStatus {
    /// 用例通过。
    Pass,
    /// 断言失败（值不等 / 错误码不匹配）。
    Fail,
    /// panic 或 `catch_unwind` 触发。
    Error,
}

impl fmt::Display for TestStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pass => write!(f, "PASS"),
            Self::Fail => write!(f, "FAIL"),
            Self::Error => write!(f, "ERROR"),
        }
    }
}

/// 单条用例的描述。
#[derive(Debug, Clone)]
pub struct TestCase {
    /// 用例名（与 `#[test]` 名一致,定位用）。
    pub name: String,
    /// 状态。
    pub status: TestStatus,
    /// 错误码断言的期望值（仅错误码矩阵用,正向用例写 `None`）。
    pub expected_error_code: Option<i32>,
    /// 实际值（错误码 / 翻译值等,自由格式字符串,给 `PowerShell` 报告用）。
    pub actual: String,
    /// 失败时的人类可读原因。
    pub message: Option<String>,
}

impl TestCase {
    /// 构造一个 PASS 用例。
    #[must_use]
    pub fn pass(name: impl Into<String>, actual: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            status: TestStatus::Pass,
            expected_error_code: None,
            actual: actual.into(),
            message: None,
        }
    }

    /// 构造一个错误码断言 PASS 用例。
    #[must_use]
    pub fn pass_error_code(name: impl Into<String>, expected: i32, actual: i32) -> Self {
        Self {
            name: name.into(),
            status: TestStatus::Pass,
            expected_error_code: Some(expected),
            actual: actual.to_string(),
            message: None,
        }
    }

    /// 构造一个 FAIL 用例。
    #[must_use]
    pub fn fail(
        name: impl Into<String>,
        expected: i32,
        actual: i32,
        message: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            status: TestStatus::Fail,
            expected_error_code: Some(expected),
            actual: actual.to_string(),
            message: Some(message.into()),
        }
    }
}

/// 一次跑测的聚合报告。
#[derive(Debug, Default, Clone)]
pub struct TestReport {
    /// 用例列表（顺序追加）。
    pub cases: Vec<TestCase>,
}

impl TestReport {
    /// 新建空报告。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 追加一条用例。
    pub fn add(&mut self, case: TestCase) {
        self.cases.push(case);
    }

    /// PASS 数。
    #[must_use]
    pub fn pass_count(&self) -> usize {
        self.cases
            .iter()
            .filter(|c| c.status == TestStatus::Pass)
            .count()
    }

    /// FAIL 数。
    #[must_use]
    pub fn fail_count(&self) -> usize {
        self.cases
            .iter()
            .filter(|c| c.status == TestStatus::Fail)
            .count()
    }

    /// ERROR 数。
    #[must_use]
    pub fn error_count(&self) -> usize {
        self.cases
            .iter()
            .filter(|c| c.status == TestStatus::Error)
            .count()
    }

    /// 用例总数。
    #[must_use]
    pub const fn total(&self) -> usize {
        self.cases.len()
    }

    /// 全 PASS?
    #[must_use]
    pub fn all_pass(&self) -> bool {
        self.fail_count() == 0 && self.error_count() == 0
    }

    /// 渲染成人类可读报告（PowerShell 跑测脚本 `tee` 出来贴 issue 用）。
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::new();
        out.push_str("=== gvpe-mock 测试报告 ===\n");
        for c in &self.cases {
            // 逐条 `write!` 进同一个 `String`，不经过 `format!` 的中间分配。
            // 写 `String` 不会失败（`fmt::Write for String` 只在 OOM 时 panic），
            // 故用 `let _ =` 显式丢弃 `fmt::Result`。
            let _ = writeln!(
                out,
                "[{status}] {name} (expected_err={exp:?}, actual={actual}){msg}",
                status = c.status,
                name = c.name,
                exp = c.expected_error_code,
                actual = c.actual,
                msg = c
                    .message
                    .as_deref()
                    .map_or(String::new(), |m| format!(" — {m}")),
            );
        }
        let _ = writeln!(
            out,
            "--- 汇总: 总数={} PASS={} FAIL={} ERROR={} ---",
            self.total(),
            self.pass_count(),
            self.fail_count(),
            self.error_count(),
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_report_all_pass() {
        let r = TestReport::new();
        assert!(r.all_pass());
        assert_eq!(r.total(), 0);
    }

    #[test]
    fn counts_track_status() {
        let mut r = TestReport::new();
        r.add(TestCase::pass("a", "0"));
        r.add(TestCase::pass_error_code("b", 1, 1));
        r.add(TestCase::fail("c", 4, 7, "out of bounds"));
        assert_eq!(r.pass_count(), 2);
        assert_eq!(r.fail_count(), 1);
        assert_eq!(r.error_count(), 0);
        assert!(!r.all_pass());
    }

    #[test]
    fn render_includes_all_cases() {
        let mut r = TestReport::new();
        r.add(TestCase::pass("a", "0"));
        r.add(TestCase::fail("b", 1, 2, "mismatch"));
        let s = r.render();
        assert!(s.contains("[PASS] a"));
        assert!(s.contains("[FAIL] b"));
        assert!(s.contains("mismatch"));
        assert!(s.contains("总数=2"));
    }
}
