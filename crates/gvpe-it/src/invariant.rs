//! 跨 crate 不变量断言 helper。
//!
//! ## 设计
//!
//! 集成测试中跨 crate 数据流(例如 `Vec3` → `GvpeTransform.translation`)的最常见失败
//! 模式是**单字段失配**——assert_eq! 出来不知道哪个字段有问题,debug 输出很啰嗦。
//! 本模块提供:
//!
//! - [`InvariantChecker::new`] —— 收集所有断言失败的 builder。
//! - `check_*` 系列方法 —— 各类型不变量断言,失败时**仅记录**不 panic。
//! - `assert_all_pass` / `report` —— 最后一次性检查 + 输出报告。
//!
//! 这样集成测试可以一次性把"哪个 crate / 哪个字段 / 哪条数据"问题聚合到一份报告里,
//! 避免"修了第一个字段又冒出第二个字段"的反复循环。

use gvpe_ffi::GvpeTransform;
use gvpe_math::{Quat, Vec3};

/// 一条不变量失败记录。
#[derive(Debug, Clone)]
pub struct InvariantFailure {
    /// 不变量名(用于定位,例如 "translation_xyz_match")。
    pub name: String,
    /// 期望值(自由格式字符串)。
    pub expected: String,
    /// 实际值(自由格式字符串)。
    pub actual: String,
    /// ε 容差(若适用,否则 `None`)。
    pub epsilon: Option<f32>,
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

    /// 断言全部 PASS,失败时输出报告并 panic。
    pub fn assert_all_pass(&self) {
        if !self.failures.is_empty() {
            panic!(
                "不变量检查失败 ({} PASS, {} FAIL):\n{}",
                self.pass_count,
                self.failures.len(),
                self.render(),
            );
        }
    }

    /// 渲染失败报告(给 PowerShell 跑测脚本 / CI 用)。
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::new();
        for f in &self.failures {
            out.push_str(&format!(
                "  [{name}] expected={exp} actual={act}{eps}\n",
                name = f.name,
                exp = f.expected,
                act = f.actual,
                eps = f.epsilon.map_or(String::new(), |e| format!(" (ε={})", e)),
            ));
        }
        out
    }

    /// PASS 数。
    #[must_use]
    pub const fn pass_count(&self) -> usize {
        self.pass_count
    }

    /// 手动 PASS 计数(用于"无专用 helper 的"断言路径)。
    pub fn add_pass(&mut self) {
        self.pass_count += 1;
    }

    /// 失败数。
    #[must_use]
    pub const fn fail_count(&self) -> usize {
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
}
