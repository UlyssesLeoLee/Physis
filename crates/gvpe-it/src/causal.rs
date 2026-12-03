//! 5D 因果实验台：同一场景 × 两组配置 → 逐帧逐体定位**首个分歧**。
//!
//! # 它回答什么问题
//!
//! 「把 X 改了会怎样？」——这是 5D 设计体系里因果实验（causal experiment）
//! 的核心问法。在本仓的历史里，这类问题一直被**散文**回答：
//! 「改 X 会更稳 / 更软 / 可能改变结果」这类说法没有可执行的观测手段。
//!
//! 本模块把这个问题变成**可执行的实验**：
//!
//! - 同一场景（body 规格完全相同），
//! - 两组 [`WorldConfig`]（只差一个旋钮），
//! - 跑同样帧数，**逐帧逐体**比较位姿与速度，
//! - 报告**首个分歧帧**、**首个分歧 body**、最大偏差。
//!
//! # 为什么要逐位比较而不是容差比较
//!
//! 本仓的确定性契约是**位级**的（见 `GVPE-DOC-08` / DEC-006 与
//! `crates/gvpe-runtime/tests/golden_island_fanout.rs` 的 `to_bits()` 断言）。
//! 因此本模块用 `to_bits()` 判定一致 —— 容差比较会把「浮点末位不同」
//! 判成一致，从而掩盖真正的分歧。
//!
//! # 例子
//!
//! ```no_run
//! use gvpe_it::causal::{compare, Scenario};
//! use gvpe_math::Vec3;
//! use gvpe_runtime::WorldConfig;
//!
//! let scenario = Scenario::new().with_sphere(Vec3::new(0.0, 5.0, 0.0), 0.5, 1.0);
//! let mut baseline = WorldConfig::default();
//! baseline.warm_start = true;
//! let mut variant = baseline;
//! variant.warm_start = false;
//! let report = compare(&scenario, baseline, variant, 1.0 / 60.0, 120).expect("实验失败");
//! assert!(report.bitwise_identical); // warm-start 在本架构下是 no-op
//! ```

use gvpe_math::{Quat, Vec3};
use gvpe_runtime::{BodyDesc, World, WorldConfig};

/// 一个可复现的场景：body 规格的有序列表。
///
/// 场景**只描述初值**（位置 / 形状 / 质量），不描述运动 —— 运动由
/// [`WorldConfig`] 与积分器决定。这样「同场景 × 不同配置」才是干净的
/// 对照实验。
#[derive(Debug, Clone, Default)]
pub struct Scenario {
    /// body 规格（按加入顺序 = body 索引顺序）。
    bodies: Vec<BodyDesc>,
}

impl Scenario {
    /// 空场景。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 追加一个球。
    #[must_use]
    pub fn with_sphere(mut self, position: Vec3, radius: f32, mass: f32) -> Self {
        self.bodies.push(BodyDesc::sphere(position, radius, mass));
        self
    }

    /// 追加一个立方体。
    #[must_use]
    pub fn with_cube(mut self, position: Vec3, half_extent: f32, mass: f32) -> Self {
        self.bodies
            .push(BodyDesc::cube(position, half_extent, mass));
        self
    }

    /// body 数量。
    #[must_use]
    pub const fn len(&self) -> usize {
        self.bodies.len()
    }

    /// 场景是否为空。
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.bodies.is_empty()
    }

    /// 用给定配置实例化一个 [`World`]。
    ///
    /// # 错误
    ///
    /// body 规格非法（负质量 / 非有限位置等）时返回 `Err`。
    pub fn build(&self, config: WorldConfig) -> Result<World, gvpe_runtime::RuntimeError> {
        let mut world = World::new(config);
        for desc in &self.bodies {
            world.add_body(desc.clone())?;
        }
        Ok(world)
    }
}

/// 逐位比较两个 `Vec3`。
///
/// `f32::to_bits()` 是**位级**比较 —— 它能区分 `0.0` 与 `-0.0`（数值相等、
/// 位不同），这是容差比较做不到的。
const fn vec3_bits_eq(a: Vec3, b: Vec3) -> bool {
    a.x.to_bits() == b.x.to_bits()
        && a.y.to_bits() == b.y.to_bits()
        && a.z.to_bits() == b.z.to_bits()
}

/// 逐位比较两个 `Quat`。
const fn quat_bits_eq(a: Quat, b: Quat) -> bool {
    a.x.to_bits() == b.x.to_bits()
        && a.y.to_bits() == b.y.to_bits()
        && a.z.to_bits() == b.z.to_bits()
        && a.w.to_bits() == b.w.to_bits()
}

/// 一次运行的累计统计（跨全部帧）。
///
/// **为什么需要它**：因果实验台的断言是「两组配置是否逐位一致」。
/// 但「一致」有两种含义：
///
/// - 「配置确实起了作用，只是没改变结果」；
/// - 「这个场景里根本没有该配置能影响的机制」—— 例如 warm-start 只作用于
///   **接触行**，而场景里一个接触都没有，那么「开关开/关结果逐位相同」
///   是**恒真**的，与 warm-start 是否生效无关。
///
/// 第二种情况下实验台会给出「一致」的结论，但这个结论**证明不了任何事**。
/// 因此实验台必须把「场景里到底发生了什么」一起报出来，让断言能够
/// **先验证前提、再下结论**。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RunStats {
    /// 接触流形总数（跨全部帧、全部子步累加）。
    pub contact_manifolds: u32,
    /// warm-start 缓存命中总数（跨全部帧、全部子步累加）。
    pub warm_start_hits: u32,
}

/// 单个 body 在某一帧的状态快照。
#[derive(Debug, Clone, Copy)]
pub struct BodySnapshot {
    /// 位置。
    pub position: Vec3,
    /// 姿态。
    pub rotation: Quat,
    /// 线速度。
    pub linear_velocity: Vec3,
    /// 角速度。
    pub angular_velocity: Vec3,
}

/// 某一帧的全部 body 快照。
#[derive(Debug, Clone)]
pub struct FrameSnapshot {
    /// 各 body 的状态（按 body 索引）。
    pub bodies: Vec<BodySnapshot>,
}

/// 一次实验的结论。
#[derive(Debug, Clone, Default)]
pub struct DivergenceReport {
    /// 比较了多少帧。
    pub frames_compared: u32,
    /// 首个出现分歧的帧号（0 起）；`None` = 全程一致。
    pub first_divergent_frame: Option<u32>,
    /// 首个分歧帧里，最小索引的分歧 body；`None` = 全程一致。
    pub first_divergent_body: Option<u32>,
    /// 全程最大位置偏差（欧氏距离）。
    pub max_position_diff: f32,
    /// 全程最大线速度偏差。
    pub max_linear_velocity_diff: f32,
    /// 全程最大角速度偏差。
    pub max_angular_velocity_diff: f32,
    /// 是否**逐位完全一致**。
    pub bitwise_identical: bool,
    /// 基线运行的累计接触流形数（> 0 才说明场景里真的发生了接触）。
    pub baseline_contact_manifolds: u32,
    /// 基线运行的累计 warm-start 命中数（> 0 才说明 warm 缓存真的被用过）。
    pub baseline_warm_start_hits: u32,
    /// 对照运行的累计接触流形数。
    pub variant_contact_manifolds: u32,
    /// 对照运行的累计 warm-start 命中数。
    pub variant_warm_start_hits: u32,
    /// 分歧采样（最多若干条，用于人工查看分歧形态）。
    pub samples: Vec<DivergenceSample>,
}

impl DivergenceReport {
    /// 是否存在任何分歧。
    #[must_use]
    pub const fn diverged(&self) -> bool {
        !self.bitwise_identical
    }

    /// 人类可读的一行摘要。
    #[must_use]
    pub fn summary(&self) -> String {
        if self.bitwise_identical {
            return format!("逐位一致（{} 帧无分歧）", self.frames_compared);
        }
        format!(
            "首分歧：第 {} 帧 / body {}；最大位置偏差 {:.3e}，最大线速度偏差 {:.3e}",
            self.first_divergent_frame.unwrap_or(u32::MAX),
            self.first_divergent_body.unwrap_or(u32::MAX),
            self.max_position_diff,
            self.max_linear_velocity_diff
        )
    }
}

/// 一条分歧采样。
#[derive(Debug, Clone, Copy)]
pub struct DivergenceSample {
    /// 帧号。
    pub frame: u32,
    /// body 索引。
    pub body: u32,
    /// 位置偏差。
    pub position_diff: f32,
    /// 线速度偏差。
    pub linear_velocity_diff: f32,
}

/// 跑一个场景，返回逐帧快照。
///
/// # 错误
///
/// 场景规格非法，或 `step` 返回错误时返回 `Err`。
pub fn run(
    scenario: &Scenario,
    config: WorldConfig,
    dt: f32,
    frames: u32,
) -> Result<Vec<FrameSnapshot>, gvpe_runtime::RuntimeError> {
    run_with_stats(scenario, config, dt, frames).map(|(frames, _)| frames)
}

/// 跑一个场景，返回逐帧快照**与**累计统计。
///
/// 统计的作用见 [`RunStats`] 的说明：它让「两组配置结果一致」这个结论
/// **附带前提证据**（场景里到底有没有接触 / warm 缓存到底有没有命中）。
///
/// # 错误
///
/// 场景规格非法，或 `step` 返回错误时返回 `Err`。
pub fn run_with_stats(
    scenario: &Scenario,
    config: WorldConfig,
    dt: f32,
    frames: u32,
) -> Result<(Vec<FrameSnapshot>, RunStats), gvpe_runtime::RuntimeError> {
    let mut world = scenario.build(config)?;
    let mut out = Vec::with_capacity(frames as usize);
    let mut stats = RunStats::default();
    for _ in 0..frames {
        let step_stats = world.step(dt)?;
        stats.contact_manifolds = stats
            .contact_manifolds
            .saturating_add(step_stats.contact_manifolds);
        stats.warm_start_hits = stats
            .warm_start_hits
            .saturating_add(step_stats.warm_start_hits);
        out.push(snapshot(&world, scenario.len()));
    }
    Ok((out, stats))
}

/// 抓取一帧的全部 body 状态。
fn snapshot(world: &World, body_count: usize) -> FrameSnapshot {
    let mut bodies = Vec::with_capacity(body_count);
    for index in 0..body_count {
        let (position, rotation) = world
            .transform(index as u32)
            .unwrap_or((Vec3::ZERO, Quat::IDENTITY));
        let (linear_velocity, angular_velocity) = world
            .velocity(index as u32)
            .unwrap_or((Vec3::ZERO, Vec3::ZERO));
        bodies.push(BodySnapshot {
            position,
            rotation,
            linear_velocity,
            angular_velocity,
        });
    }
    FrameSnapshot { bodies }
}

/// 比较同场景下两组配置的运行结果。
///
/// 逐帧逐体做**位级**比较，报告首个分歧位置。
///
/// # 错误
///
/// 场景规格非法，或任一分支 `step` 返回错误时返回 `Err`。
pub fn compare(
    scenario: &Scenario,
    baseline: WorldConfig,
    variant: WorldConfig,
    dt: f32,
    frames: u32,
) -> Result<DivergenceReport, gvpe_runtime::RuntimeError> {
    let (baseline_frames, baseline_stats) = run_with_stats(scenario, baseline, dt, frames)?;
    let (variant_frames, variant_stats) = run_with_stats(scenario, variant, dt, frames)?;

    let mut report = DivergenceReport {
        frames_compared: frames,
        bitwise_identical: true,
        baseline_contact_manifolds: baseline_stats.contact_manifolds,
        baseline_warm_start_hits: baseline_stats.warm_start_hits,
        variant_contact_manifolds: variant_stats.contact_manifolds,
        variant_warm_start_hits: variant_stats.warm_start_hits,
        ..DivergenceReport::default()
    };

    for (frame, (base, var)) in baseline_frames
        .iter()
        .zip(variant_frames.iter())
        .enumerate()
    {
        let frame_no = frame as u32;
        for (body, (b, v)) in base.bodies.iter().zip(var.bodies.iter()).enumerate() {
            let body_no = body as u32;
            let position_diff = b.position.distance(v.position);
            let velocity_diff = b.linear_velocity.distance(v.linear_velocity);
            let angular_diff = b.angular_velocity.distance(v.angular_velocity);
            let same = vec3_bits_eq(b.position, v.position)
                && quat_bits_eq(b.rotation, v.rotation)
                && vec3_bits_eq(b.linear_velocity, v.linear_velocity)
                && vec3_bits_eq(b.angular_velocity, v.angular_velocity);
            if same {
                continue;
            }
            report.bitwise_identical = false;
            if report.first_divergent_frame.is_none() {
                report.first_divergent_frame = Some(frame_no);
                report.first_divergent_body = Some(body_no);
            }
            report.max_position_diff = report.max_position_diff.max(position_diff);
            report.max_linear_velocity_diff = report.max_linear_velocity_diff.max(velocity_diff);
            report.max_angular_velocity_diff = report.max_angular_velocity_diff.max(angular_diff);
            if report.samples.len() < 8 {
                report.samples.push(DivergenceSample {
                    frame: frame_no,
                    body: body_no,
                    position_diff,
                    linear_velocity_diff: velocity_diff,
                });
            }
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn falling_scenario() -> Scenario {
        Scenario::new().with_sphere(Vec3::new(0.0, 10.0, 0.0), 0.5, 1.0)
    }

    /// **有接触**的场景：静态地面 + 3 层球堆叠。
    ///
    /// # 为什么需要它
    ///
    /// warm-start 在运行时只作用于**接触行** —— `gvpe-runtime/src/world.rs` 的
    /// `build_rows` 把 warm 缓存喂给 `ContactConstraint::build_with_warm_start`，
    /// 而关节行走的是冷启动路径。
    ///
    /// 因此在**没有接触**的场景里（例如单球自由落体），
    /// 「`warm_start` 开 / 关的结果逐位相同」是**恒真**的：它与 warm-start
    /// 是否生效**无关**，因而证明不了任何事。
    ///
    /// 运行时自己的守卫测试（`gvpe-runtime/src/tests.rs` 的
    /// `warm_start_toggle_does_not_change_results`）对这一点有明确记载：
    /// 「3 球堆叠：接触持续存在 ⇒ 缓存必然命中，否则本测试证明不了任何事」。
    /// 本场景与它同构。
    fn stacked_scenario() -> Scenario {
        // 地面：顶面恰在 y = 0 —— 中心必须取 -half_extent，否则测试体会嵌在
        // 地面内部，测到的是「深穿透弹射」而不是「落地」（见运行时同款注释）。
        Scenario::new()
            .with_cube(Vec3::new(0.0, -10.0, 0.0), 10.0, 0.0)
            .with_sphere(Vec3::new(0.0, 0.44, 0.0), 0.45, 1.0)
            .with_sphere(Vec3::new(0.0, 0.88, 0.0), 0.45, 1.0)
            .with_sphere(Vec3::new(0.0, 1.32, 0.0), 0.45, 1.0)
    }

    #[test]
    fn identical_configs_diverge_nowhere() {
        let scenario = falling_scenario();
        let report = compare(
            &scenario,
            WorldConfig::default(),
            WorldConfig::default(),
            1.0 / 60.0,
            30,
        )
        .expect("实验失败");
        assert!(report.bitwise_identical, "同配置必须逐位一致");
        assert!(!report.diverged());
        assert_eq!(report.first_divergent_frame, None);
    }

    #[test]
    fn warm_start_toggle_is_a_no_op_in_this_architecture() {
        // 这条测试把 `WorldConfig::warm_start` 的文档断言**实测**一遍：
        // 文档说它不改变任何求解结果，这里用因果实验台验证「逐位相同」。
        // 若将来 warm-start 真的开始生效，本测试会红 —— 那正是需要重新
        // 走一次拍板的信号。
        //
        // **前提必须先验证**：场景里要真的发生接触、warm 缓存要真的命中过。
        // 否则「逐位相同」是恒真的 —— 证明不了任何事。
        // （实测事故 2026-12-03：本条曾用「单球自由落体」场景，warm-start
        //  只作用于接触行 ⇒ 该场景零接触 ⇒ 断言恒真、绊线形同虚设。）
        let scenario = stacked_scenario();
        let baseline = WorldConfig {
            warm_start: true,
            ..WorldConfig::default()
        };
        let variant = WorldConfig {
            warm_start: false,
            ..WorldConfig::default()
        };
        let report = compare(&scenario, baseline, variant, 1.0 / 60.0, 240).expect("实验失败");
        assert!(
            report.baseline_contact_manifolds > 0,
            "场景必须真的发生接触，否则本实验是恒真的：{report:?}"
        );
        assert!(
            report.baseline_warm_start_hits > 0,
            "warm 缓存必须真的命中过，否则本实验证明不了任何事：{report:?}"
        );
        assert_eq!(
            report.variant_warm_start_hits, 0,
            "关掉 warm_start 后不该有任何缓存命中：{report:?}"
        );
        assert!(
            report.bitwise_identical,
            "warm_start 开关在当前架构下不应改变结果，实测分歧：{}",
            report.summary()
        );
    }

    /// **阴性对照**：同一套量具在**有接触**的场景里必须能报出分歧 ——
    /// 否则上一条（warm-start 逐位一致）就没有对照，分歧能力本身没被验证。
    #[test]
    fn lab_detects_divergence_in_a_contact_bearing_scenario() {
        let scenario = stacked_scenario();
        let baseline = WorldConfig {
            max_speed: None,
            ..WorldConfig::default()
        };
        let variant = WorldConfig {
            max_speed: Some(1.0),
            ..WorldConfig::default()
        };
        let report = compare(&scenario, baseline, variant, 1.0 / 60.0, 120).expect("实验失败");
        assert!(
            report.baseline_contact_manifolds > 0,
            "对照实验的场景同样必须真的发生接触：{report:?}"
        );
        assert!(
            report.diverged(),
            "有接触的场景里改变限速必须被实验台检出：{}",
            report.summary()
        );
        assert!(report.first_divergent_frame.is_some());
    }

    #[test]
    fn substeps_change_locates_first_divergence() {
        // 加大子步数会改变数值路径 —— 因果实验台应能**定位**首个分歧，
        // 而不是只给出「有差异」。
        let scenario = falling_scenario();
        let baseline = WorldConfig {
            substeps: 1,
            ..WorldConfig::default()
        };
        let variant = WorldConfig {
            substeps: 2,
            ..WorldConfig::default()
        };
        let report = compare(&scenario, baseline, variant, 1.0 / 60.0, 60).expect("实验失败");
        assert!(report.diverged(), "子步数变化应导致数值分歧");
        let frame = report.first_divergent_frame.expect("应报告首个分歧帧");
        assert!(frame < 60, "首个分歧应出现在比较窗口内，实际 {frame}");
        assert!(report.max_position_diff > 0.0);
    }

    #[test]
    fn max_speed_clamp_changes_result() {
        // 限速会静默改变动量 —— 文档这么写，因果实验台把它量化出来。
        let scenario = falling_scenario();
        let baseline = WorldConfig {
            max_speed: None,
            ..WorldConfig::default()
        };
        let variant = WorldConfig {
            max_speed: Some(1.0),
            ..WorldConfig::default()
        };
        let report = compare(&scenario, baseline, variant, 1.0 / 60.0, 120).expect("实验失败");
        assert!(report.diverged(), "限速应改变结果");
    }

    #[test]
    fn report_summary_is_readable() {
        let scenario = falling_scenario();
        let report = compare(
            &scenario,
            WorldConfig::default(),
            WorldConfig::default(),
            1.0 / 60.0,
            10,
        )
        .expect("实验失败");
        assert!(report.summary().contains("逐位一致"));
    }
}
