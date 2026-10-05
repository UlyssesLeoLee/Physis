//! 跨 crate 不变量断言 helper。
//!
//! ## 设计
//!
//! 集成测试中跨 crate 数据流(例如 `Vec3` → `GvpeTransform.translation`)的最常见失败
//! 模式是**单字段失配**——`assert_eq!` 出来不知道哪个字段有问题,debug 输出很啰嗦。
//! 本模块提供:
//!
//! - [`InvariantChecker::new`] —— 收集所有断言失败的 builder。
//! - `check_*` 系列方法 —— 各类型不变量断言,失败时**仅记录**不 panic。
//! - `assert_all_pass` / `report` —— 最后一次性检查 + 输出报告。
//!
//! 这样集成测试可以一次性把"哪个 crate / 哪个字段 / 哪条数据"问题聚合到一份报告里,
//! 避免"修了第一个字段又冒出第二个字段"的反复循环。
//!
//! ## 第 1 阶段 vs 第 2 阶段
//!
//! - 第 1 阶段(`math` / `core` / `ffi` 数据流):`check_vec3_approx_eq` /
//!   `check_quat_approx_eq` / `check_ffi_transform_approx_eq` / `check_body_count_eq` /
//!   `check_ffi_success`。
//! - 第 2 阶段(`dynamics` / `collision` / `solver` 物理量):
//!   `check_scalar_approx_eq` / `check_scalar_at_least` / `check_scalar_at_most` /
//!   `check_finite` / `check_unit_vector` / `check_monotonic_decreasing` /
//!   `check_monotonic_increasing`。

use gvpe_ffi::GvpeTransform;
use gvpe_math::{Quat, Vec3};

/// 一条不变量失败记录。
#[derive(Debug, Clone)]
pub struct InvariantFailure {
    /// 不变量名(用于定位,例如 `"translation_xyz_match"`)。
    pub name: String,
    /// 期望值(自由格式字符串)。
    pub expected: String,
    /// 实际值(自由格式字符串)。
    pub actual: String,
    /// ε 容差(若适用,否则 `None`)。
    pub epsilon: Option<f32>,
}

/// 单调性方向(内部枚举,供 [`InvariantChecker::check_monotonic`] 使用)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MonotonicDirection {
    /// 单调不增:后项不得大于前项(残差下降)。
    NonIncreasing,
    /// 单调不减:后项不得小于前项(速率上升)。
    NonDecreasing,
}

impl MonotonicDirection {
    /// 人类可读的方向描述(进失败报告)。
    const fn describe(self) -> &'static str {
        match self {
            Self::NonIncreasing => "monotonic non-increasing",
            Self::NonDecreasing => "monotonic non-decreasing",
        }
    }
}

/// 跨 crate 不变量检查器(builder 模式)。
#[derive(Debug, Default)]
pub struct InvariantChecker {
    failures: Vec<InvariantFailure>,
    pass_count: usize,
}

impl InvariantChecker {
    /// 新建空 checker。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 断言 `Vec3` 三字段 `ε`-equal(逐分量比较)。
    pub fn check_vec3_approx_eq(&mut self, name: &str, expected: Vec3, actual: Vec3, epsilon: f32) {
        let dx = (expected.x - actual.x).abs();
        let dy = (expected.y - actual.y).abs();
        let dz = (expected.z - actual.z).abs();
        if dx <= epsilon && dy <= epsilon && dz <= epsilon {
            self.pass_count += 1;
        } else {
            self.failures.push(InvariantFailure {
                name: name.to_string(),
                expected: format!("({}, {}, {})", expected.x, expected.y, expected.z),
                actual: format!("({}, {}, {})", actual.x, actual.y, actual.z),
                epsilon: Some(epsilon),
            });
        }
    }

    /// 断言 `Quat` 四字段 `ε`-equal(逐分量比较)。
    pub fn check_quat_approx_eq(&mut self, name: &str, expected: Quat, actual: Quat, epsilon: f32) {
        let dx = (expected.x - actual.x).abs();
        let dy = (expected.y - actual.y).abs();
        let dz = (expected.z - actual.z).abs();
        let dw = (expected.w - actual.w).abs();
        if dx <= epsilon && dy <= epsilon && dz <= epsilon && dw <= epsilon {
            self.pass_count += 1;
        } else {
            self.failures.push(InvariantFailure {
                name: name.to_string(),
                expected: format!(
                    "({}, {}, {}, {})",
                    expected.x, expected.y, expected.z, expected.w
                ),
                actual: format!("({}, {}, {}, {})", actual.x, actual.y, actual.z, actual.w),
                epsilon: Some(epsilon),
            });
        }
    }

    /// 断言 `GvpeTransform` 全 7 字段 `ε`-equal。
    pub fn check_ffi_transform_approx_eq(
        &mut self,
        name: &str,
        expected: &GvpeTransform,
        actual: &GvpeTransform,
        epsilon: f32,
    ) {
        let mut max_diff = 0.0_f32;
        for i in 0..3 {
            max_diff = max_diff.max((expected.translation[i] - actual.translation[i]).abs());
        }
        for i in 0..4 {
            max_diff = max_diff.max((expected.rotation[i] - actual.rotation[i]).abs());
        }
        if max_diff <= epsilon {
            self.pass_count += 1;
        } else {
            self.failures.push(InvariantFailure {
                name: name.to_string(),
                expected: format!("t={:?} r={:?}", expected.translation, expected.rotation),
                actual: format!("t={:?} r={:?}", actual.translation, actual.rotation),
                epsilon: Some(epsilon),
            });
        }
    }

    /// 断言 body 总数守恒(实际 == 期望)。
    pub fn check_body_count_eq(&mut self, name: &str, expected: u32, actual: u32) {
        if expected == actual {
            self.pass_count += 1;
        } else {
            self.failures.push(InvariantFailure {
                name: name.to_string(),
                expected: expected.to_string(),
                actual: actual.to_string(),
                epsilon: None,
            });
        }
    }

    /// 断言返回值 == 0(成功)。
    pub fn check_ffi_success(&mut self, name: &str, rc: i32) {
        if rc == 0 {
            self.pass_count += 1;
        } else {
            self.failures.push(InvariantFailure {
                name: name.to_string(),
                expected: "0".to_string(),
                actual: rc.to_string(),
                epsilon: None,
            });
        }
    }

    /// 断言标量 `ε`-equal。
    ///
    /// 第 2 阶段物理 IT 用它比对"引擎输出 == 解析闭式解"(自由落体位移 / 穿透深度)。
    pub fn check_scalar_approx_eq(&mut self, name: &str, expected: f32, actual: f32, epsilon: f32) {
        let diff = (expected - actual).abs();
        if diff <= epsilon {
            self.pass_count += 1;
        } else {
            self.failures.push(InvariantFailure {
                name: name.to_string(),
                expected: format!("{expected}"),
                actual: format!("{actual}"),
                epsilon: Some(epsilon),
            });
        }
    }

    /// 断言标量满足下界(`actual >= min`);用于"穿透深度非负"这类单边约束。
    pub fn check_scalar_at_least(&mut self, name: &str, min: f32, actual: f32) {
        if actual >= min {
            self.pass_count += 1;
        } else {
            self.failures.push(InvariantFailure {
                name: name.to_string(),
                expected: format!(">= {min}"),
                actual: format!("{actual}"),
                epsilon: None,
            });
        }
    }

    /// 断言标量满足上界(`actual <= max`);用于"摩擦冲量不超过库仑锥"这类单边约束。
    pub fn check_scalar_at_most(&mut self, name: &str, max: f32, actual: f32) {
        if actual <= max {
            self.pass_count += 1;
        } else {
            self.failures.push(InvariantFailure {
                name: name.to_string(),
                expected: format!("<= {max}"),
                actual: format!("{actual}"),
                epsilon: None,
            });
        }
    }

    /// 断言标量 finite(非 `NaN` / 非 `Inf`)。
    pub fn check_finite(&mut self, name: &str, actual: f32) {
        if actual.is_finite() {
            self.pass_count += 1;
        } else {
            self.failures.push(InvariantFailure {
                name: name.to_string(),
                expected: "finite".to_string(),
                actual: format!("{actual}"),
                epsilon: None,
            });
        }
    }

    /// 断言向量为有限值且长度 ≈ 1(单位向量);用于接触法向 / 四元数。
    pub fn check_unit_vector(&mut self, name: &str, v: Vec3, epsilon: f32) {
        let finite = v.x.is_finite() && v.y.is_finite() && v.z.is_finite();
        let len = v.length();
        if finite && (len - 1.0).abs() <= epsilon {
            self.pass_count += 1;
        } else {
            self.failures.push(InvariantFailure {
                name: name.to_string(),
                expected: format!("unit vector (|v| = 1 ± {epsilon})"),
                actual: format!("({}, {}, {}) |v|={}", v.x, v.y, v.z, len),
                epsilon: Some(epsilon),
            });
        }
    }

    /// 断言 `f32` 序列**单调不增**(允许相等;用于求解器残差逐次下降)。
    ///
    /// `first > last` 时按降幅比例记一条失败,便于报告直接给出"降了多少"。
    pub fn check_monotonic_decreasing(&mut self, name: &str, series: &[f32]) {
        self.check_monotonic(name, series, MonotonicDirection::NonIncreasing);
    }

    /// 断言 `f32` 序列**单调不减**(允许相等;用于自由落体速率逐次增大)。
    pub fn check_monotonic_increasing(&mut self, name: &str, series: &[f32]) {
        self.check_monotonic(name, series, MonotonicDirection::NonDecreasing);
    }

    /// 单调性断言的统一实现。
    fn check_monotonic(&mut self, name: &str, series: &[f32], direction: MonotonicDirection) {
        let mut violations = 0_usize;
        for w in series.windows(2) {
            let rises = w[1] > w[0];
            if (direction == MonotonicDirection::NonIncreasing && rises)
                || (direction == MonotonicDirection::NonDecreasing && w[1] < w[0])
            {
                violations += 1;
            }
        }
        let first = series.first().copied().unwrap_or(0.0);
        let last = series.last().copied().unwrap_or(0.0);
        let ordered = match direction {
            MonotonicDirection::NonIncreasing => first >= last,
            MonotonicDirection::NonDecreasing => first <= last,
        };
        if violations == 0 && ordered {
            self.pass_count += 1;
        } else {
            self.failures.push(InvariantFailure {
                name: name.to_string(),
                expected: direction.describe().to_string(),
                actual: format!(
                    "{violations} 个逆序点;first={first} last={last} len={}",
                    series.len()
                ),
                epsilon: None,
            });
        }
    }

    /// 断言全部 PASS,失败时输出报告并 panic。
    pub fn assert_all_pass(&self) {
        assert!(
            self.failures.is_empty(),
            "不变量检查失败 ({} PASS, {} FAIL):\n{}",
            self.pass_count,
            self.failures.len(),
            self.render(),
        );
    }

    /// 渲染失败报告(给 `PowerShell` 跑测脚本 / CI 用)。
    #[must_use]
    pub fn render(&self) -> String {
        use std::fmt::Write as _;

        let mut out = String::new();
        for f in &self.failures {
            let eps = f.epsilon.map_or(String::new(), |e| format!(" (ε={e})"));
            let _ = writeln!(
                out,
                "  [{}] expected={} actual={}{}",
                f.name, f.expected, f.actual, eps
            );
        }
        out
    }

    /// PASS 数。
    #[must_use]
    pub const fn pass_count(&self) -> usize {
        self.pass_count
    }

    /// 手动 PASS 计数(用于"无专用 helper 的"断言路径)。
    pub const fn add_pass(&mut self) {
        self.pass_count += 1;
    }

    /// 失败数。
    #[must_use]
    // 必须是**非** const：`failures` 是 `Vec`，其 `len()` 到 Rust 1.87 才在 const
    // 上下文可用，高于本仓声明的 MSRV 1.75。写成 `const fn` 会让 crate 在 1.75 上
    // 直接编译失败（`clippy::incompatible_msrv` 为 deny 级）。`pass_count` 读的是
    // `usize` 字段，const 安全，故仍保留 `const`。
    // —— 以上为一次已发生的真实修复的记录，原文保留，不回溯改写。
    // 补充当前状况（2026-10-06）：MSRV 已迁到 1.98.1（≥ 1.87），
    // 上文「`Vec::len()` 在 const 上下文不可用」的前提已不成立 ——
    // 本地实测 rustc 1.98.1 (48a229cea 2026-09-01) 下 `const fn` 内
    // `Vec::len()` 编译通过，`fail_count` 现已可 const 化。
    // 本批只改注释：非 const 签名与 `#[allow]` 属性均未动，
    // 是否恢复 `const` 留待单独的代码改动决定。
    #[allow(clippy::missing_const_for_fn)]
    pub fn fail_count(&self) -> usize {
        self.failures.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_checker_passes() {
        let c = InvariantChecker::new();
        assert_eq!(c.pass_count(), 0);
        assert_eq!(c.fail_count(), 0);
    }

    #[test]
    fn vec3_close_enough_passes() {
        let mut c = InvariantChecker::new();
        c.check_vec3_approx_eq(
            "v",
            Vec3::new(1.0, 2.0, 3.0),
            Vec3::new(1.0001, 2.0, 3.0),
            1e-3,
        );
        assert_eq!(c.pass_count(), 1);
        assert_eq!(c.fail_count(), 0);
    }

    #[test]
    fn vec3_too_far_records_failure() {
        let mut c = InvariantChecker::new();
        c.check_vec3_approx_eq(
            "v",
            Vec3::new(1.0, 2.0, 3.0),
            Vec3::new(1.0, 2.0, 4.0),
            1e-3,
        );
        assert_eq!(c.fail_count(), 1);
        let s = c.render();
        assert!(s.contains("expected=(1, 2, 3)"));
        assert!(s.contains("actual=(1, 2, 4)"));
    }

    #[test]
    #[should_panic(expected = "不变量检查失败")]
    fn assert_all_pass_panics_on_failure() {
        let mut c = InvariantChecker::new();
        c.check_body_count_eq("count", 5, 7);
        c.assert_all_pass();
    }

    #[test]
    fn scalar_helpers_record_correct_pass_and_fail() {
        let mut c = InvariantChecker::new();
        c.check_scalar_approx_eq("close", 1.0, 1.0001, 1e-3);
        c.check_scalar_at_least("nonneg", 0.0, 0.5);
        c.check_scalar_at_most("bounded", 1.0, 0.5);
        c.check_finite("finite", 3.5);
        assert_eq!(c.pass_count(), 4);
        assert_eq!(c.fail_count(), 0);

        let mut bad = InvariantChecker::new();
        bad.check_scalar_approx_eq("far", 1.0, 1.5, 1e-3);
        bad.check_scalar_at_least("negative", 0.0, -0.5);
        bad.check_scalar_at_most("over", 1.0, 1.5);
        bad.check_finite("nan", f32::NAN);
        assert_eq!(bad.pass_count(), 0);
        assert_eq!(bad.fail_count(), 4);
    }

    #[test]
    fn unit_vector_check_accepts_unit_and_rejects_non_unit() {
        let mut c = InvariantChecker::new();
        c.check_unit_vector("unit_x", Vec3::X, 1e-3);
        // 0.6 / 0.8 构成单位向量
        c.check_unit_vector("unit_pythagorean", Vec3::new(0.0, 0.6, 0.8), 1e-3);
        assert_eq!(c.pass_count(), 2);
        c.check_unit_vector("not_unit", Vec3::splat(2.0), 1e-3);
        c.check_unit_vector("nan", Vec3::new(f32::NAN, 0.0, 0.0), 1e-3);
        assert_eq!(c.fail_count(), 2);
    }

    #[test]
    fn monotonic_check_detects_direction_violations() {
        let mut c = InvariantChecker::new();
        // 残差：单调不增 → pass
        c.check_monotonic_decreasing("decreasing", &[3.0, 2.0, 1.0, 1.0, 0.5]);
        // 速率：单调不减 → pass
        c.check_monotonic_increasing("increasing", &[0.0, 0.16, 0.33, 0.49, 0.65]);
        assert_eq!(c.pass_count(), 2);
        // 残差序列出现上升点 → fail
        c.check_monotonic_decreasing("bump", &[3.0, 2.0, 2.5, 1.0]);
        // 速率序列出现下降点 → fail
        c.check_monotonic_increasing("dip", &[1.0, 2.0, 1.5, 3.0]);
        assert_eq!(c.fail_count(), 2);
        let report = c.render();
        assert!(report.contains("[bump]"));
        assert!(report.contains("1 个逆序点"));
        assert!(report.contains("monotonic non-decreasing"));
    }
}
