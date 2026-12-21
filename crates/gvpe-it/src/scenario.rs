//! 端到端 step 场景: 真实公共 API 路径 (gvpe-core + gvpe-ffi),不走 mock 钩子。
//!
//! ## 设计
//!
//! - 用 `IntegrationFixture::builder().build_descriptor()` 构造 `RuntimeDescriptor`(gvpe-core)。
//! - 用 `gvpe-ffi` 的 `mock` feature 下的 `GvpeRuntime::with_descriptor` 把它灌进 runtime
//!   (绕开 v0.9 skeleton 缺失的 `gvpe_ffi_add_body` 入口)。
//! - 走 FFI 入口 `gvpe_ffi_step` / `gvpe_ffi_body_get_transform` 跨 crate 调用。
//! - 断言"金标准"数据在跨 crate 转换中无信息丢失(byte-equal 或 ε-equal)。
//!
//! ## 与 `gvpe-mock` 的区别
//!
//! - `gvpe-mock` 走 `extern "C"` 入口验证**契约**(错误码 / 边界)。
//! - `gvpe-it` 走**数据流**,验证 `gvpe-core::BodySpec` ↔ `gvpe-ffi::GvpeTransform` 数值一致。

use gvpe_core::RuntimeDescriptor;
use gvpe_ffi::{
    gvpe_ffi_body_count, gvpe_ffi_body_get_transform, gvpe_ffi_runtime_destroy, gvpe_ffi_step,
    GvpeRuntime, GvpeTransform,
};
use gvpe_math::Quat;

/// 单步 step 场景,封装"灌 descriptor → 步进 → 读回 transform"完整流程。
#[derive(Debug)]
pub struct StepScenario {
    /// 底层 runtime 句柄(`*mut GvpeRuntime`)。由 `with_descriptor` 注入。
    handle: *mut GvpeRuntime,
    /// 期望的 body 总数(用于断言 `body_count` 守恒)。
    expected_body_count: u32,
}

impl StepScenario {
    /// 从 `RuntimeDescriptor` 构造场景。
    ///
    /// # Safety
    ///
    /// 调用方负责 `StepScenario::drop` / `destroy` 释放 runtime。
    ///
    /// 另需保证 `desc` 在本次调用期间是存活的借用(函数内部只克隆它,不保留引用);
    /// 返回的 `StepScenario` 独占新建的 runtime 句柄,调用方须在结束时 `destroy()`。
    pub unsafe fn from_descriptor(desc: &RuntimeDescriptor) -> Self {
        let expected = desc.body_count() as u32;
        let handle = GvpeRuntime::with_descriptor(desc.clone());
        Self {
            handle,
            expected_body_count: expected,
        }
    }

    /// 跨 FFI 边界调 `step`。
    ///
    /// 返 `0` = 成功,非 0 = 错误码(per FFI 约定)。
    pub fn step(&self, dt: f32) -> i32 {
        gvpe_ffi_step(self.handle, dt)
    }

    /// 跨 FFI 边界调 `body_count`。
    pub fn body_count(&self) -> i32 {
        gvpe_ffi_body_count(self.handle)
    }

    /// 跨 FFI 边界读 `body_get_transform`。
    pub fn get_transform(&self, idx: u32) -> Result<GvpeTransform, i32> {
        let mut out = GvpeTransform {
            translation: [0.0; 3],
            rotation: [0.0; 4],
        };
        let rc = gvpe_ffi_body_get_transform(self.handle, idx, std::ptr::addr_of_mut!(out));
        if rc == 0 {
            Ok(out)
        } else {
            Err(rc)
        }
    }

    /// 期望 body 总数(构造时记下,用于断言)。
    #[must_use]
    pub const fn expected_body_count(&self) -> u32 {
        self.expected_body_count
    }

    /// 显式销毁,释放 runtime 内存。
    pub fn destroy(self) {
        gvpe_ffi_runtime_destroy(self.handle);
    }
}

/// 比较两个 `GvpeTransform` 是否数值一致(逐字段 ε-tolerance)。
///
/// `epsilon` 默认 `1e-5` —— 跨 crate float 转换 + quaternion 归一化的
/// 综合误差上界(v0.9 skeleton 不做物理推进,无累积误差)。
#[must_use]
pub fn transforms_approx_eq(a: &GvpeTransform, b: &GvpeTransform, epsilon: f32) -> bool {
    for i in 0..3 {
        if (a.translation[i] - b.translation[i]).abs() > epsilon {
            return false;
        }
    }
    for i in 0..4 {
        if (a.rotation[i] - b.rotation[i]).abs() > epsilon {
            return false;
        }
    }
    true
}

/// 跨 crate 数据流断言: 从 `Quat` 推 `GvpeTransform.rotation` 字段。
///
/// FFI 端 `rotation[4]` 顺序约定为 `(x, y, z, w)`,与 `gvpe_ffi_body_get_transform`
/// 实现一致(`#[repr(C)] GvpeTransform.rotation: [f32; 4]` 顺序)。
#[must_use]
pub const fn quat_to_ffi_rotation(quat: Quat) -> [f32; 4] {
    [quat.x, quat.y, quat.z, quat.w]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::IntegrationFixture;

    #[test]
    fn scenario_step_advances_and_preserves_body_count() {
        let desc = IntegrationFixture::builder()
            .body_count(3)
            .build_descriptor();
        // SAFETY: `desc` 是存活的 `RuntimeDescriptor` 借用,`from_descriptor` 只克隆它;
        // 返回的 `StepScenario` 独占 runtime,由本用例末尾的 `destroy()` 负责释放。
        let scenario = unsafe { StepScenario::from_descriptor(&desc) };
        assert_eq!(scenario.body_count(), 3, "body_count 应 = 3");

        // 跑 5 次 step,每次 dt=1/60
        for _ in 0..5 {
            let rc = scenario.step(1.0 / 60.0);
            assert_eq!(rc, 0, "step 应成功");
        }

        // body_count 仍 = 3(step 不增删 body,v0.9 skeleton 限制)
        assert_eq!(scenario.body_count(), 3, "step 5 次后 body_count 仍 = 3");

        scenario.destroy();
    }

    #[test]
    fn scenario_get_transform_matches_golden() {
        use gvpe_math::Vec3;
        let desc = IntegrationFixture::builder()
            .body_count(1)
            .translation(Vec3::new(1.5, -2.5, 3.5))
            .rotation_ypr([0.1, 0.2, 0.3])
            .build_descriptor();
        // SAFETY: `desc` 是存活的 `RuntimeDescriptor` 借用,`from_descriptor` 只克隆它;
        // 返回的 `StepScenario` 独占 runtime,由本用例末尾的 `destroy()` 负责释放。
        let scenario = unsafe { StepScenario::from_descriptor(&desc) };

        let actual = scenario.get_transform(0).expect("idx=0 应成功");
        let golden = IntegrationFixture::builder()
            .translation(Vec3::new(1.5, -2.5, 3.5))
            .rotation_ypr([0.1, 0.2, 0.3])
            .single_body_golden()
            .transform_ffi;

        assert!(
            transforms_approx_eq(&actual, &golden, 1e-5),
            "FFI 读回的 transform 与金标准不一致\nactual={actual:?}\ngolden={golden:?}"
        );

        scenario.destroy();
    }

    #[test]
    fn scenario_out_of_bounds_returns_body_oob() {
        let desc = IntegrationFixture::builder()
            .body_count(1)
            .build_descriptor();
        // SAFETY: `desc` 是存活的 `RuntimeDescriptor` 借用,`from_descriptor` 只克隆它;
        // 返回的 `StepScenario` 独占 runtime,由本用例末尾的 `destroy()` 负责释放。
        let scenario = unsafe { StepScenario::from_descriptor(&desc) };
        let rc = scenario.get_transform(99);
        assert!(rc.is_err());
        assert_eq!(rc.unwrap_err(), 4, "越界 idx 应返 BodyOutOfBounds(4)");
        scenario.destroy();
    }

    // 槽位次序契约用逐位比较而非容差：`quat_to_ffi_rotation` 把 `Quat` 四个字段
    // 逐个搬进数组，全程无算术运算。断言的是 `r[i] == q.<分量>` 的逐位透传，
    // 容差化会放过"分量搬错槽位但幅度小于容差"的布局回归，削弱判别力。
    #[test]
    #[allow(clippy::float_cmp)]
    fn quat_to_ffi_rotation_preserves_xyzw_order() {
        let q = Quat::from_euler_ypr(0.5, 0.6, 0.7);
        let r = quat_to_ffi_rotation(q);
        assert_eq!(r[0], q.x);
        assert_eq!(r[1], q.y);
        assert_eq!(r[2], q.z);
        assert_eq!(r[3], q.w);
    }
}
