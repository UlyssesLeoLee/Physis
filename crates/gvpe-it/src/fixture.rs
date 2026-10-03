//! 跨 crate 共享 fixture: math + core + ffi 三层贯通。
//!
//! ## 设计要点
//!
//! - 一次构造同时产出 `Vec3` / `Quat` / `BodySpec` / `RuntimeDescriptor` /
//!   `GvpeTransform` 5 种跨 crate 类型的"金标准值",集成测试逐项断言一致性。
//! - 用 `ChaCha8` 固定种子 + 固定数据混合(deterministic + bounded 随机),既保证
//!   CI byte-for-byte 复现,又覆盖多种数值尺度(0 / 小数 / 接近 2π 边界)。
//! - 提供 builder 模式 (`IntegrationFixture::builder()`) 允许测试微调数据。

use gvpe_core::{BodySpec, InitialTransform, PhysicsProfile, RuntimeDescriptor, ShapeDesc};
use gvpe_ffi::GvpeTransform;
use gvpe_math::{Quat, Vec3};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// 跨 crate 集成 fixture: 一个 body 的"金标准"5 元组。
///
/// 五种类型的值在同一份 fixture 中**保证一致**(从同一组原始数据派生),
/// 集成测试用 `IntegrationFixture::single_body()` 拿到这种 5 元组。
///
/// 不实现 `Copy` / `PartialEq` —— `BodySpec` 既不 `Copy` 也不 `PartialEq`。
/// 比对时只对 `transform_ffi` / `translation_math` / `rotation_math` 三个
/// POD 字段做相等断言;`spec_core` 字段在测试里**不参与**相等比较(只参与
/// 字段访问 + 灌入 descriptor)。
#[derive(Debug, Clone)]
pub struct SingleBodyGoldenValues {
    /// `gvpe-math` `Vec3` 形式的 translation(米)。
    pub translation_math: Vec3,
    /// `gvpe-math` `Quat` 形式的 rotation。
    pub rotation_math: Quat,
    /// `gvpe-core` `BodySpec`(放进 `RuntimeDescriptor`)。
    pub spec_core: BodySpec,
    /// `gvpe-ffi` `GvpeTransform`(FFI 出口格式)。
    pub transform_ffi: GvpeTransform,
}

/// 跨 crate 集成 fixture builder。
#[derive(Debug)]
pub struct IntegrationFixtureBuilder {
    body_count: u32,
    translation: Vec3,
    rotation_ypr: [f32; 3],
    radius: f32,
}

impl IntegrationFixtureBuilder {
    /// 构造 builder,默认 1 body / 位置 (0,0,0) / 零旋转 / 半径 0.5。
    #[must_use]
    pub const fn new() -> Self {
        Self {
            body_count: 1,
            translation: Vec3::new(0.0, 0.0, 0.0),
            rotation_ypr: [0.0, 0.0, 0.0],
            radius: 0.5,
        }
    }

    /// 设置 body 总数。
    #[must_use]
    pub const fn body_count(mut self, n: u32) -> Self {
        self.body_count = n;
        self
    }

    /// 设置 translation。
    #[must_use]
    pub const fn translation(mut self, t: Vec3) -> Self {
        self.translation = t;
        self
    }

    /// 设置 rotation yaw/pitch/roll(弧度)。
    #[must_use]
    pub const fn rotation_ypr(mut self, ypr: [f32; 3]) -> Self {
        self.rotation_ypr = ypr;
        self
    }

    /// 设置球体半径(米)。
    #[must_use]
    pub const fn radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }

    /// 构建 `RuntimeDescriptor`(所有 body 用同一份 translation / rotation / radius)。
    #[must_use]
    pub fn build_descriptor(&self) -> RuntimeDescriptor {
        let mut desc = RuntimeDescriptor::empty();
        for _ in 0..self.body_count {
            let spec = BodySpec::builder()
                .shape(ShapeDesc::Sphere {
                    radius: self.radius,
                })
                .transform(InitialTransform {
                    translation: self.translation,
                    rotation_yaw_pitch_roll: self.rotation_ypr,
                })
                .profile(PhysicsProfile::default_solid())
                .build()
                .expect("fixture body spec 构造应成功(数据已 validate)");
            desc.add_body(spec);
        }
        desc
    }

    /// 派生单 body 的 5 元组金标准值。
    #[must_use]
    pub fn single_body_golden(&self) -> SingleBodyGoldenValues {
        let translation_math = self.translation;
        let rotation_math = Quat::from_euler_ypr(
            self.rotation_ypr[0],
            self.rotation_ypr[1],
            self.rotation_ypr[2],
        );
        let spec_core = BodySpec::builder()
            .shape(ShapeDesc::Sphere {
                radius: self.radius,
            })
            .transform(InitialTransform {
                translation: self.translation,
                rotation_yaw_pitch_roll: self.rotation_ypr,
            })
            .profile(PhysicsProfile::default_solid())
            .build()
            .expect("fixture body spec 构造应成功");
        // FFI 出口格式:translation 直接复制 Vec3,rotation 按 (x, y, z, w) 顺序。
        let transform_ffi = GvpeTransform {
            translation: [self.translation.x, self.translation.y, self.translation.z],
            rotation: [
                rotation_math.x,
                rotation_math.y,
                rotation_math.z,
                rotation_math.w,
            ],
        };
        SingleBodyGoldenValues {
            translation_math,
            rotation_math,
            spec_core,
            transform_ffi,
        }
    }
}

impl Default for IntegrationFixtureBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// 跨 crate 集成 fixture 的"工厂门面"。
#[derive(Debug)]
pub struct IntegrationFixture;

impl IntegrationFixture {
    /// 新建 builder。
    #[must_use]
    pub const fn builder() -> IntegrationFixtureBuilder {
        IntegrationFixtureBuilder::new()
    }

    /// 50 个 body 随机 fixture(ChaCha8 固定种子),用于"压一压"集成路径。
    #[must_use]
    pub fn random_50() -> RuntimeDescriptor {
        let mut rng = ChaCha8Rng::seed_from_u64(0xCAFE_BABE_DEAD_BEEF);
        let mut desc = RuntimeDescriptor::empty();
        for _ in 0..50 {
            let r = rng.gen_range(0.1..=1.0);
            let x = rng.gen_range(-50.0..=50.0);
            let y = rng.gen_range(-50.0..=50.0);
            let z = rng.gen_range(-50.0..=50.0);
            let yaw = rng.gen_range(-std::f32::consts::PI..=std::f32::consts::PI);
            let pitch = rng.gen_range(-std::f32::consts::FRAC_PI_2..=std::f32::consts::FRAC_PI_2);
            let roll = rng.gen_range(-std::f32::consts::PI..=std::f32::consts::PI);
            let spec = BodySpec::builder()
                .shape(ShapeDesc::Sphere { radius: r })
                .transform(InitialTransform {
                    translation: Vec3::new(x, y, z),
                    rotation_yaw_pitch_roll: [yaw, pitch, roll],
                })
                .profile(PhysicsProfile::default_solid())
                .build()
                .expect("random fixture body spec 构造应成功(半径 / 角度已 clamp)");
            desc.add_body(spec);
        }
        desc
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 默认路径的初值用逐位比较而非容差：`translation` 由 `Vec3::new(0.0, 0.0, 0.0)`
    // 逐字段复制而来，`rotation` 取 `Quat::from_euler_ypr(0.0, 0.0, 0.0)`，其 sin/cos 在
    // 角度恰为 0 时给出精确的 0.0 / 1.0 —— 两者都不经过任何产生舍入的运算。断言 203/204
    // 的目的是守住 FFI 槽位次序（`rotation[3]` 必须是 w、`rotation[0]` 必须是 x）；
    // 容差化会放过"槽位写错但幅度小于容差"的布局回归，反而削弱判别力。
    #[test]
    #[allow(clippy::float_cmp)]
    fn builder_default_is_one_body_at_origin() {
        let golden = IntegrationFixture::builder().single_body_golden();
        assert_eq!(golden.translation_math, Vec3::new(0.0, 0.0, 0.0));
        assert_eq!(golden.rotation_math, Quat::IDENTITY);
        assert_eq!(golden.transform_ffi.translation, [0.0, 0.0, 0.0]);
        // IDENTITY quat 是 (0,0,0,1), 显式比较
        assert_eq!(golden.transform_ffi.rotation[3], 1.0);
        assert_eq!(golden.transform_ffi.rotation[0], 0.0);
    }

    #[test]
    fn builder_custom_values_propagate() {
        let golden = IntegrationFixture::builder()
            .translation(Vec3::new(1.5, -2.5, 3.5))
            .rotation_ypr([0.1, 0.2, 0.3])
            .radius(0.75)
            .single_body_golden();
        assert_eq!(golden.translation_math, Vec3::new(1.5, -2.5, 3.5));
        // rotation_math 应与 Quat::from_euler_ypr(0.1, 0.2, 0.3) 一致
        let expected_quat = Quat::from_euler_ypr(0.1, 0.2, 0.3);
        let diff = (golden.rotation_math.x - expected_quat.x).abs()
            + (golden.rotation_math.y - expected_quat.y).abs()
            + (golden.rotation_math.z - expected_quat.z).abs()
            + (golden.rotation_math.w - expected_quat.w).abs();
        assert!(
            diff < 1e-6,
            "rotation_math 应与 Quat::from_euler_ypr 一致, diff={diff}"
        );
    }

    // 确定性契约用逐位比较而非容差：两次 `random_50()` 各自跑一遍同种子的 ChaCha8，
    // 断言的是"同输入 → 同比特流"。任何 1 ULP 的偏差都意味着随机流或派生的字节序变了，
    // 容差化恰好会把这类回归放过。抖动幅度也无处可查，无实测依据可定容差。
    #[test]
    #[allow(clippy::float_cmp)]
    fn random_50_is_deterministic() {
        let d1 = IntegrationFixture::random_50();
        let d2 = IntegrationFixture::random_50();
        assert_eq!(d1.body_count(), 50);
        assert_eq!(d2.body_count(), 50);
        // 同一 seed → body[0] 一致
        assert_eq!(
            d1.body(0).unwrap().initial_transform.translation.x,
            d2.body(0).unwrap().initial_transform.translation.x
        );
    }

    #[test]
    fn builder_descriptor_body_count_matches() {
        let desc = IntegrationFixture::builder()
            .body_count(7)
            .build_descriptor();
        assert_eq!(desc.body_count(), 7);
    }
}
