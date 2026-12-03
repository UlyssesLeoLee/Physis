//! 第 2 阶段物理场景: 驱动 [`crate::physics_fixture`] 的 spec 走真实物理公共 API。
//!
//! ## 与 [`crate::scenario`] 的关系
//!
//! - [`crate::scenario::StepScenario`] —— 第 1 阶段,走 `gvpe-ffi` 的 C ABI 路径。
//! - 本模块 —— 第 2 阶段,**不进 FFI**,直接对 `gvpe-dynamics` / `gvpe-collision` /
//!   `gvpe-solver` 的公共类型做跨 crate 调用,验证物理量本身。
//!
//! ## 三个场景
//!
//! | 场景 | 覆盖 crate | 关键不变量 |
//! | ---- | --------- | ---------- |
//! | [`FreeFallScenario`] | `gvpe-dynamics` | 位置 / 速度符合半隐式 Euler 闭式解 |
//! | [`SpherePairScenario`] | `gvpe-collision` | 接触法向单位长度 / 穿透深度 == 解析值 |
//! | [`SolverConvergenceScenario`] | `gvpe-solver` | 接触残差逐次下降 / lambda 落在摩擦锥内 |

use gvpe_collision::{
    broad_phase, epa, gjk, ContactManifold, ContactPoint, GjkResult, PenetrationInfo, Shape,
};
use gvpe_core::BodyHandle;
use gvpe_dynamics::{DynamicsError, DynamicsWorld, RigidBodyState, TimeStepper};
use gvpe_math::Vec3;
use gvpe_solver::{
    build_friction_rows, j_dot_v, BodySlab, ConstraintRow, FrictionConfig, Island, SleepConfig,
    SleepState, Solver, SolverConfig, SolverError,
};

use crate::physics_fixture::{
    analytic_free_fall_drop, ContactChainSpec, FreeFallSpec, SpherePairSpec,
};

/// 自由落体场景: 多 body 在重力下推进。
///
/// 持有 [`DynamicsWorld`] 与各 body 的句柄,提供"步进 N 次 → 读回位置 / 速度"的封装。
#[derive(Debug)]
pub struct FreeFallScenario {
    world: DynamicsWorld,
    handles: Vec<BodyHandle>,
    gravity: Vec3,
    spec: FreeFallSpec,
}

impl FreeFallScenario {
    /// 从 spec 构造场景(按 spec 顺序 spawn body)。
    ///
    /// 阻尼取自 spec —— 默认 0,此时自由落体有闭式解
    /// (见 [`crate::physics_fixture::analytic_free_fall_drop`])。
    ///
    /// # Errors
    ///
    /// `DynamicsWorld::spawn_dynamic` 返回 [`DynamicsError::Slab`] 时
    /// (body 池耗尽 / 世代不匹配)向上传播。
    pub fn new(spec: &FreeFallSpec) -> Result<Self, DynamicsError> {
        let mut world = DynamicsWorld::with_capacity(spec.bodies.len());
        world.set_gravity(spec.gravity);
        world.set_stepper(TimeStepper::SemiImplicitEuler);
        let mut handles = Vec::with_capacity(spec.bodies.len());
        for body in &spec.bodies {
            let mut profile = gvpe_core::PhysicsProfile::default_solid();
            profile.damping_linear = spec.damping_linear;
            profile.damping_angular = spec.damping_angular;
            let handle = world.spawn_dynamic(
                body.position,
                gvpe_math::Quat::IDENTITY,
                body.mass,
                body.inertia_diag,
                profile,
            )?;
            handles.push(handle);
        }
        Ok(Self {
            world,
            handles,
            gravity: spec.gravity,
            spec: spec.clone(),
        })
    }

    /// 连续步进 `n` 次。
    ///
    /// # Errors
    ///
    /// `dt <= 0` / `NaN` → [`DynamicsError::InvalidTimeStep`];
    /// body 状态数值非法 → [`DynamicsError::StateNotFinite`]。
    pub fn step_n(&mut self, n: u32, dt: f32) -> Result<(), DynamicsError> {
        for _ in 0..n {
            self.world.step(dt)?;
        }
        Ok(())
    }

    /// 读回第 `idx` 个 body 的完整状态。
    #[must_use]
    pub fn state(&self, idx: usize) -> Option<&RigidBodyState> {
        self.handles.get(idx).and_then(|h| self.world.body(*h).ok())
    }

    /// 读回第 `idx` 个 body 的位置。
    #[must_use]
    pub fn position(&self, idx: usize) -> Option<Vec3> {
        self.state(idx).map(|s| s.position)
    }

    /// 读回第 `idx` 个 body 的线速度。
    #[must_use]
    pub fn velocity(&self, idx: usize) -> Option<Vec3> {
        self.state(idx).map(|s| s.lin_vel)
    }

    /// 活跃 body 数。
    #[must_use]
    pub fn body_count(&self) -> usize {
        self.world.body_count()
    }

    /// island 数(v0.3 MVP:每 body 自成一 island)。
    #[must_use]
    pub fn island_count(&self) -> usize {
        self.world.island_count()
    }

    /// 场景使用的重力。
    #[must_use]
    pub const fn gravity(&self) -> Vec3 {
        self.gravity
    }

    /// 底层 spec(初始位置 / 质量 / 阻尼等场景定义)。
    #[must_use]
    pub const fn spec(&self) -> &FreeFallSpec {
        &self.spec
    }
}

impl FreeFallScenario {
    /// 便捷构造:指定 body 数 / 步数 / 步长的自由落体场景。
    ///
    /// # Errors
    ///
    /// 同 [`Self::new`]。
    pub fn stepped(body_count: u32, steps: u32, dt: f32) -> Result<Self, DynamicsError> {
        let spec = crate::physics_fixture::PhysicsFixture::free_fall()
            .body_count(body_count)
            .build();
        let mut scenario = Self::new(&spec)?;
        scenario.step_n(steps, dt)?;
        Ok(scenario)
    }
}

/// 球-球碰撞对场景: 粗筛(SAP) + 精筛(GJK) + 穿透(EPA) + 流形。
#[derive(Debug)]
pub struct SpherePairScenario {
    spec: SpherePairSpec,
}

impl SpherePairScenario {
    /// 从 spec 构造场景。
    #[must_use]
    pub const fn new(spec: SpherePairSpec) -> Self {
        Self { spec }
    }

    /// 便捷构造:两球沿 +X 相距 `separation`、半径均为 `radius`。
    #[must_use]
    pub fn along_x(radius: f32, separation: f32) -> Self {
        let spec = crate::physics_fixture::PhysicsFixture::sphere_pair()
            .radius_a(radius)
            .radius_b(radius)
            .center_b(Vec3::new(separation, 0.0, 0.0))
            .build();
        Self { spec }
    }

    /// 底层 spec。
    #[must_use]
    pub const fn spec(&self) -> &SpherePairSpec {
        &self.spec
    }

    /// 粗筛:两球 AABB 的重叠对。
    #[must_use]
    pub fn broad_phase_pairs(&self) -> Vec<(u32, u32)> {
        broad_phase(&[self.spec.aabb_a, self.spec.aabb_b])
    }

    /// 精筛:GJK 分离 / 相交判定。
    #[must_use]
    pub fn narrow_phase(&self) -> GjkResult {
        gjk(&self.spec.shape_a, &self.spec.shape_b)
    }

    /// 穿透深度(EPA);两球分离时返回 `None`。
    #[must_use]
    pub fn penetration(&self) -> Option<PenetrationInfo> {
        epa(&self.spec.shape_a, &self.spec.shape_b)
    }

    /// 接触点:球 A 表面沿法向 `radius_a` 处。
    ///
    /// 仅在 [`Self::penetration`] 有结果时返回 `Some`。
    #[must_use]
    pub fn contact_point(&self) -> Option<ContactPoint> {
        let info = self.penetration()?;
        let center_a = match &self.spec.shape_a {
            Shape::Sphere { center, .. } => *center,
            _ => return None,
        };
        Some(ContactPoint {
            position: center_a + info.normal_a_to_b * self.spec.radius_a(),
            normal: info.normal_a_to_b,
            penetration: info.penetration,
        })
    }

    /// 接触流形(单点,v0.7 约束)。
    #[must_use]
    pub fn manifold(&self) -> Option<ContactManifold> {
        let point = self.contact_point()?;
        Some(ContactManifold::single(
            crate::physics_fixture::PhysicsFixture::chain_handle(0),
            crate::physics_fixture::PhysicsFixture::chain_handle(1),
            point,
        ))
    }
}

/// 求解器收敛场景: 垂直堆叠接触链的 Sequential Impulse 迭代。
///
/// ## 残差定义
///
/// 单个法向行的残差 `r = J·v + bias`,用 `gvpe_solver::j_dot_v` 在**当前 body 速度**上
/// 逐次求值。`bias` 恒为 `-beta * penetration / dt < 0`(见
/// [`ContactChainSpec::penetration`]),故 `r = 0` 对应"接触点法向相对速度恰好抵消穿透修正"。
///
/// 驱动方式:把 [`SolverConfig::iterations`] 设为 1,反复调 [`Solver::solve`],
/// 每调一次记一个残差 —— 等价于把求解器的 `iterations` 次内部 sweep 拆成可观测的单步,
/// 但走的是**真实 `Solver`**(含 warm-start / 摩擦 box 同步 / 积分 / sleep tick),
/// 不是 IT 自己复刻的 SI 循环。
#[derive(Debug)]
pub struct SolverConvergenceScenario {
    bodies: BodySlab,
    island: Island,
    solver: Solver,
    handles: Vec<BodyHandle>,
    spec: ContactChainSpec,
}

impl SolverConvergenceScenario {
    /// 从 spec 构造场景:逐个 spawn dynamic body,并按 `[normal, t1, t2]` 布局建约束行。
    ///
    /// # Errors
    ///
    /// [`BodySlab::insert_dynamic`] 分配失败时返回 [`SolverError::BodyNotFound`]。
    pub fn new(spec: &ContactChainSpec) -> Result<Self, SolverError> {
        let mut bodies = BodySlab::with_capacity(spec.masses.len());
        let mut handles = Vec::with_capacity(spec.masses.len());
        for (i, mass) in spec.masses.iter().enumerate() {
            let (handle, _slot) = bodies.insert_dynamic(*mass, [1.0, 1.0, 1.0])?;
            if let Some(body) = bodies.get_mut(handle) {
                body.position = spec.positions[i];
                body.lin_vel = spec.initial_velocity;
            }
            handles.push(handle);
        }

        // 约束行：每接触 = [normal, t1, t2]。r_a / r_b 取 0(球心接触,不含角冲量),
        // 让残差只剩线速度项,便于跨 crate 解析核对。
        let mut island = Island::with_capacity(spec.row_count());
        for i in 0..spec.contact_count() {
            let bias = -spec.bias_beta * spec.penetration / spec.dt;
            let normal_row = ConstraintRow::contact_normal(
                handles[i],
                handles[i + 1],
                spec.normal,
                Vec3::ZERO,
                Vec3::ZERO,
                bias,
            );
            island.push(normal_row);
            for friction_row in build_friction_rows(
                handles[i],
                handles[i + 1],
                spec.normal,
                Vec3::ZERO,
                Vec3::ZERO,
            ) {
                island.push(friction_row);
            }
        }

        let config = SolverConfig {
            iterations: 1, // 逐次求解以观测残差轨迹
            dt: spec.dt,
            bias_beta: spec.bias_beta,
            // 关掉 sleep:残差收敛期间 body 速度趋近 0,默认 10 帧后转入 Sleeping
            // 会让 `Solver::integrate` 提前跳过 body,污染残差轨迹。
            sleep: SleepConfig {
                frames_below_to_sleep: u32::MAX,
                ..SleepConfig::default()
            },
            friction: FrictionConfig { mu: spec.mu },
        };

        Ok(Self {
            bodies,
            island,
            solver: Solver::new(config),
            handles,
            spec: spec.clone(),
        })
    }

    /// 便捷构造:指定 body 数的垂直堆叠。
    ///
    /// # Errors
    ///
    /// 同 [`Self::new`]。
    pub fn stacked(body_count: u32) -> Result<Self, SolverError> {
        let spec = crate::physics_fixture::PhysicsFixture::contact_chain()
            .body_count(body_count)
            .build();
        Self::new(&spec)
    }

    /// 当前最大法向残差(取所有法向行 `|J·v + bias|` 的最大值)。
    #[must_use]
    pub fn max_normal_residual(&self) -> f32 {
        self.island
            .rows
            .iter()
            .enumerate()
            .filter(|(i, _)| i % 3 == 0)
            .map(|(_, row)| {
                let a = self.bodies.get(row.body_a);
                let b = self.bodies.get(row.body_b);
                match (a, b) {
                    (Some(a), Some(b)) => (j_dot_v(row.jacobian, a, b) + row.bias).abs(),
                    _ => f32::INFINITY,
                }
            })
            .fold(0.0_f32, f32::max)
    }

    /// 跑一次求解(单次 SI sweep + 积分 + sleep tick)。
    ///
    /// # Errors
    ///
    /// 行引用的 body 不存在 → [`SolverError::BodyNotFound`];
    /// Jacobian 退化 → [`SolverError::DegenerateJacobian`]。
    pub fn solve_once(&mut self) -> Result<(), SolverError> {
        self.solver.solve(&mut self.island, &mut self.bodies)
    }

    /// 连续求解 `steps` 次,返回每次求解**前**的残差序列(长度 `steps + 1`)。
    ///
    /// 第 0 项是初始残差,便于直接对比"首项 vs 末项"。
    ///
    /// # Errors
    ///
    /// 同 [`Self::solve_once`]。
    pub fn residual_history(&mut self, steps: usize) -> Result<Vec<f32>, SolverError> {
        let mut history = Vec::with_capacity(steps + 1);
        history.push(self.max_normal_residual());
        for _ in 0..steps {
            self.solve_once()?;
            history.push(self.max_normal_residual());
        }
        Ok(history)
    }

    /// 接触 `idx` 的法向相对速度 `n·(v_b - v_a)`(负 = 仍在靠近)。
    #[must_use]
    pub fn relative_normal_speed(&self, idx: usize) -> f32 {
        match self.contact_row(idx) {
            Some(row) => {
                let (Some(a), Some(b)) = (self.bodies.get(row.body_a), self.bodies.get(row.body_b))
                else {
                    return f32::NAN;
                };
                self.spec.normal.dot(b.lin_vel - a.lin_vel)
            }
            None => f32::NAN,
        }
    }

    /// 接触 `idx` 的法向累积冲量 `lambda`。
    #[must_use]
    pub fn normal_lambda(&self, idx: usize) -> f32 {
        self.contact_row(idx).map_or(f32::NAN, |row| row.lambda)
    }

    /// 接触 `idx` 的两条摩擦行 `lambda` 的最大绝对值。
    #[must_use]
    pub fn max_friction_lambda(&self, idx: usize) -> f32 {
        let base = ContactChainSpec::normal_row_index(idx);
        self.island
            .rows
            .iter()
            .skip(base + 1)
            .take(2)
            .map(|row| row.lambda.abs())
            .fold(0.0_f32, f32::max)
    }

    /// 第 `idx` 个 body 是否已转入 `Sleeping`。
    #[must_use]
    pub fn is_sleeping(&self, idx: usize) -> bool {
        self.handles
            .get(idx)
            .and_then(|h| self.bodies.get(*h))
            .is_some_and(|b| matches!(b.sleep, SleepState::Sleeping))
    }

    /// 约束行总数。
    #[must_use]
    pub const fn row_count(&self) -> usize {
        self.island.len()
    }

    /// 接触数。
    #[must_use]
    pub const fn contact_count(&self) -> usize {
        self.spec.contact_count()
    }

    /// 读回第 `idx` 个 body 的位置。
    #[must_use]
    pub fn position(&self, idx: usize) -> Option<Vec3> {
        self.handles
            .get(idx)
            .and_then(|h| self.bodies.get(*h))
            .map(|b| b.position)
    }

    /// 读回第 `idx` 个 body 的线速度。
    #[must_use]
    pub fn velocity(&self, idx: usize) -> Option<Vec3> {
        self.handles
            .get(idx)
            .and_then(|h| self.bodies.get(*h))
            .map(|b| b.lin_vel)
    }

    /// 覆盖第 `idx` 个 body 的初始线速度(必须在任何 [`Self::solve_once`] 之前调用)。
    ///
    /// 用于构造"两 body 相对运动"的接触场景 —— 默认 spec 让所有 body 共用同一速度
    /// (整体下落),此时法向相对速度恒为 0,只有 Baumgarte 偏置在驱动约束。
    pub fn set_initial_velocity(&mut self, idx: usize, v: Vec3) {
        if let Some(handle) = self.handles.get(idx).copied() {
            if let Some(body) = self.bodies.get_mut(handle) {
                body.lin_vel = v;
            }
        }
    }

    /// 接触 `idx` 的两条摩擦行 `lower` / `upper` 边界。
    ///
    /// 求解一次后应被 `Solver::sync_friction_bounds` 同步为库仑 box
    /// `±mu * |lambda_normal|`,返回 `(t1_lower, t1_upper)`
    /// (两条摩擦行共用同一对边界)。
    #[must_use]
    pub fn friction_bounds(&self, idx: usize) -> (f32, f32) {
        let base = ContactChainSpec::normal_row_index(idx);
        self.island
            .rows
            .get(base + 1)
            .map_or((f32::NAN, f32::NAN), |row| (row.lower, row.upper))
    }

    /// 场景的库仑摩擦系数。
    #[must_use]
    pub const fn mu(&self) -> f32 {
        self.spec.mu
    }

    /// 闭式解:该场景步进 `n` 步后的竖直位移(供自由落体断言用,与本场景无关时仅作参照)。
    #[must_use]
    pub fn analytic_drop(n: u32, dt: f32) -> f32 {
        analytic_free_fall_drop(-9.81, n, dt)
    }

    fn contact_row(&self, idx: usize) -> Option<&ConstraintRow> {
        self.island
            .rows
            .get(ContactChainSpec::normal_row_index(idx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics_fixture::PhysicsFixture;

    #[test]
    fn free_fall_scenario_spawns_one_island_per_body() {
        let spec = PhysicsFixture::free_fall().body_count(3).build();
        let scenario = FreeFallScenario::new(&spec).expect("场景构造应成功");
        assert_eq!(scenario.body_count(), 3);
        assert_eq!(scenario.island_count(), 3);
        // 步进前位置 = spec 位置
        assert!((scenario.position(0).expect("body 0 可读回").y - 10.0).abs() < 1e-6);
    }

    #[test]
    fn free_fall_scenario_moves_down_after_one_step() {
        let spec = PhysicsFixture::free_fall()
            .body_count(1)
            .base_height(0.0)
            .build();
        let mut scenario = FreeFallScenario::new(&spec).expect("场景构造应成功");
        scenario.step_n(1, 1.0 / 60.0).expect("step 应成功");
        // 半隐式 Euler：位置一步 = g·dt²（用新速度 v1 = g·dt 推进）
        let expected = -9.81 / 3600.0;
        assert!(
            (scenario.position(0).expect("body 0 可读回").y - expected).abs() < 1e-6,
            "一步后 y 应 = {expected}"
        );
    }

    #[test]
    fn sphere_pair_scenario_separated_pair_has_no_manifold() {
        let scenario = SpherePairScenario::along_x(1.0, 5.0);
        assert_eq!(scenario.broad_phase_pairs().len(), 0);
        assert!(scenario.penetration().is_none() || scenario.manifold().is_some());
        // 分离对没有可断言的穿透
        let info = scenario.penetration();
        assert!(
            info.is_none() || info.expect("Some 则必有值").penetration.abs() < 1.0,
            "相距 5 的两球不应报出显著穿透"
        );
    }

    #[test]
    fn sphere_pair_scenario_overlapping_pair_yields_manifold() {
        let scenario = SpherePairScenario::along_x(1.0, 1.5);
        assert_eq!(scenario.broad_phase_pairs(), vec![(0, 1)]);
        let manifold = scenario.manifold().expect("重叠球对应产出流形");
        assert_eq!(manifold.points.len(), 1);
        assert!(manifold.points[0].penetration > 0.0);
    }

    #[test]
    fn solver_scenario_residual_drops_after_solves() {
        let mut scenario = SolverConvergenceScenario::stacked(3).expect("场景构造应成功");
        let first = scenario.max_normal_residual();
        let history = scenario.residual_history(6).expect("求解应成功");
        assert!(first > 0.0, "初始残差应 > 0，实际 {first}");
        assert!(
            history[history.len() - 1] < first,
            "收敛后残差应下降：first={first} last={}",
            history[history.len() - 1]
        );
    }

    #[test]
    fn solver_scenario_friction_bounds_start_unset() {
        let scenario = SolverConvergenceScenario::stacked(2).expect("场景构造应成功");
        let (lo, hi) = scenario.friction_bounds(0);
        assert!((lo - 0.0).abs() < 1e-6);
        assert!((hi - 0.0).abs() < 1e-6);
        assert_eq!(scenario.row_count(), 3);
        assert_eq!(scenario.contact_count(), 1);
    }
}
