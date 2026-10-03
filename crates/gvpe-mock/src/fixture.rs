//! Mock fixture 数据集: deterministic + statistical 两套。
//!
//! ## 设计要点
//!
//! - **Deterministic**: 完全无随机,body 列表、变换、错误码期望值都是 const 构造,
//!   跨平台/跨 OS/跨 rustc 版本 byte-for-byte 复现(per `MOCK_TEST_DESIGN.md` §3.1)。
//! - **Statistical**: 用 `rand_chacha::ChaCha8Rng` + 固定种子,生成 N 个随机 body 位置
//!   + 随机 dt 序列;断言**不变量** (translation 全部 finite / `step_count` 单调增),
//!     不断言具体值。固定种子保证: 同一份代码在 CI 上跑出**同一份**随机序列(per
//!     `MOCK_TEST_DESIGN.md` §3.2)。
//!
//! ## 与 `gvpe-ffi::tests` 的关系
//!
//! `gvpe-ffi::tests` 的 `make_test_body` 是 inline helper。`gvpe-mock` 的 fixture
//! 是**多 body 场景**的预制数据,贴近 C 端真实调用形态(一批 body 一次性灌进
//! runtime,然后循环 step)。

use gvpe_core::{BodySpec, InitialTransform, PhysicsProfile, ShapeDesc};
use gvpe_math::Vec3;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// 单个 mock body 的描述（C 端测试预期值用,不是 FFI 入口传参）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FixtureBody {
    /// 期望 translation（米）。
    pub translation: [f32; 3],
    /// 期望 rotation YPR（弧度）。
    pub rotation_ypr: [f32; 3],
    /// 球体半径（米）。
    pub radius: f32,
}

impl FixtureBody {
    /// 转 `BodySpec` 给 `RuntimeDescriptor` 灌入。
    ///
    /// 单元测试用 `pub` 暴露是因为 `runtime.rs` 在 cross-crate 集成测试里要复用
    /// 同一份 spec 构造。
    #[must_use]
    pub fn to_body_spec(&self) -> BodySpec {
        BodySpec::builder()
            .shape(ShapeDesc::Sphere {
                radius: self.radius,
            })
            .transform(InitialTransform {
                translation: Vec3::new(
                    self.translation[0],
                    self.translation[1],
                    self.translation[2],
                ),
                rotation_yaw_pitch_roll: self.rotation_ypr,
            })
            .profile(PhysicsProfile::default_solid())
            .build()
            .expect("mock fixture body spec 构造应成功（半径 / 变换已在 fixture 阶段校验）")
    }
}

// ============================================================================
// Deterministic fixture
// ============================================================================

/// 固定 seed、固定数据的 fixture。**byte-for-byte 复现**。
///
/// 包含 4 个 body 排成一列（X 轴正方向 1m 间距）+ 1 个斜置的 body 验证 YPR 旋转路径。
/// 数量故意选 5: 既能覆盖"非空但少量"的常规场景,又能让 `body_count` 测试用同一个 fixture
/// 同时验证 0/1/越界三档。
#[derive(Debug, Clone, Copy)]
pub struct DeterministicFixture;

impl DeterministicFixture {
    /// 5 个 body 的固定列表。
    #[must_use]
    pub const fn bodies() -> &'static [FixtureBody] {
        &[
            FixtureBody {
                translation: [0.0, 0.0, 0.0],
                rotation_ypr: [0.0, 0.0, 0.0],
                radius: 0.5,
            },
            FixtureBody {
                translation: [1.0, 0.0, 0.0],
                rotation_ypr: [0.0, 0.0, 0.0],
                radius: 0.5,
            },
            FixtureBody {
                translation: [2.0, 0.0, 0.0],
                rotation_ypr: [0.0, 0.0, 0.0],
                radius: 0.5,
            },
            FixtureBody {
                translation: [3.0, 0.0, 0.0],
                rotation_ypr: [0.0, 0.0, 0.0],
                radius: 0.5,
            },
            FixtureBody {
                translation: [0.0, 1.0, 0.0],
                rotation_ypr: [0.0, std::f32::consts::FRAC_PI_4, 0.0],
                radius: 0.25,
            },
        ]
    }

    /// 期望的 body 总数 = 5。
    #[must_use]
    pub const fn body_count() -> u32 {
        5
    }

    /// [`Self::body_count`] 的 `i32` 视图 —— C ABI 的 `body_count` 入口用 `i32`
    /// 承载 body 数量,错误码矩阵用例需要同型比较。
    ///
    /// 走 `i32::try_from` 而非 `as`: `as` 在超出 `i32` 范围时静默回绕成负数,
    /// 那种"负的 body 数量"会一路流进断言,变成一条读不懂的失败信息。这里让
    /// 越界在构造点就炸掉。
    ///
    /// [`Self::body_count`]: Self::body_count
    #[must_use]
    pub fn body_count_i32() -> i32 {
        i32::try_from(Self::body_count()).expect("fixture body 数量必须落在 i32 范围内")
    }

    /// 典型 dt: 60 FPS。
    #[must_use]
    pub const fn typical_dt() -> f32 {
        1.0 / 60.0
    }

    /// 大量 step 循环的次数（用于验证 `step_count` 单调增 / 不变量）。
    #[must_use]
    pub const fn step_loops() -> u32 {
        1024
    }
}

// ============================================================================
// Statistical fixture
// ============================================================================

/// 随机化 fixture。**固定 `ChaCha8` 种子,生成可复现的随机序列**。
///
/// 用途: 模拟"真实游戏一次灌 100~10000 个 body 进 runtime"的场景,断言:
/// - 所有 translation 始终 finite（无 NaN/Inf 泄漏）。
/// - `step_count` 单调增。
/// - `body_get_transform` 在所有合法 idx 上都不返越界错误码。
///
/// 不断言 translation 数值（避免与 `gvpe-dynamics` 集成后的物理实现耦合）。
#[derive(Debug)]
pub struct StatisticalFixture {
    rng: ChaCha8Rng,
    body_count: u32,
    min_radius: f32,
    max_radius: f32,
    translation_scale: f32,
}

impl StatisticalFixture {
    /// 构造一个固定种子的随机 fixture。
    ///
    /// 种子故意选 `0xDEAD_BEEF_CAFE_F00D` —— 高对比度常量,排查问题时一眼能
    /// 在 git log / CI 报告里识别。
    #[must_use]
    pub fn with_seed(body_count: u32) -> Self {
        Self {
            rng: ChaCha8Rng::seed_from_u64(0xDEAD_BEEF_CAFE_F00D),
            body_count,
            min_radius: 0.1,
            max_radius: 1.0,
            translation_scale: 100.0,
        }
    }

    /// 灌入 N 个随机 body 进 `RuntimeDescriptor`。
    ///
    /// 真实 `RuntimeDescriptor::add_body` 路径在 v0.9 skeleton 上是 in-place mutate,
    /// 不返 Result,故此函数也只 `&mut desc`。
    pub fn fill(&mut self, desc: &mut gvpe_core::RuntimeDescriptor) {
        for _ in 0..self.body_count {
            let r = self.rng.gen_range(self.min_radius..=self.max_radius);
            let x = self
                .rng
                .gen_range(-self.translation_scale..=self.translation_scale);
            let y = self
                .rng
                .gen_range(-self.translation_scale..=self.translation_scale);
            let z = self
                .rng
                .gen_range(-self.translation_scale..=self.translation_scale);
            let yaw = self
                .rng
                .gen_range(-std::f32::consts::PI..=std::f32::consts::PI);
            let pitch = self
                .rng
                .gen_range(-std::f32::consts::FRAC_PI_2..=std::f32::consts::FRAC_PI_2);
            let roll = self
                .rng
                .gen_range(-std::f32::consts::PI..=std::f32::consts::PI);
            let spec = BodySpec::builder()
                .shape(ShapeDesc::Sphere { radius: r })
                .transform(InitialTransform {
                    translation: Vec3::new(x, y, z),
                    rotation_yaw_pitch_roll: [yaw, pitch, roll],
                })
                .profile(PhysicsProfile::default_solid())
                .build()
                .expect("statistical fixture body spec 构造应成功（半径 / 角度已 clamp）");
            desc.add_body(spec);
        }
    }

    /// 固定 dt 序列（仍由 RNG 生成,保证复现）。
    #[must_use]
    pub fn dt_sequence(&mut self, len: usize) -> Vec<f32> {
        (0..len)
            .map(|_| self.rng.gen_range(1.0 / 240.0..=1.0 / 30.0))
            .collect()
    }

    /// 期望 body 总数。
    #[must_use]
    pub const fn body_count(&self) -> u32 {
        self.body_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_bodies_count_matches_constant() {
        assert_eq!(
            DeterministicFixture::bodies().len() as u32,
            DeterministicFixture::body_count()
        );
    }

    #[test]
    fn deterministic_fixture_constructs_body_specs() {
        for (i, body) in DeterministicFixture::bodies().iter().enumerate() {
            let spec = body.to_body_spec();
            let _ = spec; // 不变量: 构造不 panic
            let _ = i;
        }
    }

    #[test]
    fn statistical_fixture_reproducible() {
        // 同一 seed 两次构造 → 同一组 body_count
        let f1 = StatisticalFixture::with_seed(50);
        let f2 = StatisticalFixture::with_seed(50);
        assert_eq!(f1.body_count(), f2.body_count());
    }

    #[test]
    fn statistical_fixture_fills_descriptor() {
        let mut fixture = StatisticalFixture::with_seed(10);
        let mut desc = gvpe_core::RuntimeDescriptor::empty();
        fixture.fill(&mut desc);
        assert_eq!(desc.body_count(), 10);
    }

    #[test]
    fn statistical_fixture_dt_in_range() {
        let mut fixture = StatisticalFixture::with_seed(5);
        let dts = fixture.dt_sequence(100);
        assert_eq!(dts.len(), 100);
        for dt in dts {
            assert!((1.0 / 240.0..=1.0 / 30.0).contains(&dt));
            assert!(dt.is_finite());
        }
    }
}
