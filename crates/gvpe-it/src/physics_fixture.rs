//! 第 2 阶段物理 fixture: `gvpe-dynamics` / `gvpe-collision` / `gvpe-solver` 三层场景数据。
//!
//! ## 与 [`crate::fixture`] 的关系
//!
//! - [`crate::fixture::IntegrationFixture`] —— 第 1 阶段: `math` / `core` / `ffi` 三层贯通,
//!   产出 `RuntimeDescriptor` + `GvpeTransform` 金标准值。
//! - 本模块 —— 第 2 阶段: **物理量**场景数据(重力 / 球对 / 接触链),不含任何
//!   `gvpe-ffi` 元素。两者共用 "builder → spec → scenario" 三段式:
//!   本模块的 spec 只描述**场景**,运行由 [`crate::physics_scenario`] 驱动。
//!
//! ## 设计要点
//!
//! - 全部数据**解析可预期**:自由落体有闭式解(见
//!   [`analytic_free_fall_drop`]),球对穿透深度有解析值 `(r_a + r_b - d)`。
//!   IT 断言的是"引擎输出 == 解析值",不是"上一次跑出来的数字"。
//! - 零随机:物理 IT 全部固定数据(ChaCha8 随机 fixture 只用于第 1 阶段
//!   `math`/`core`/`ffi` 数值 smoke,见 [`crate::fixture::IntegrationFixture::random_50`])。

use gvpe_collision::{BodyIndex, Shape};
use gvpe_core::BodyHandle;
use gvpe_math::{Aabb, Vec3};

/// 半隐式 Euler 自由落体 `n` 步后的竖直位移(闭式解)。
///
/// 推导(`gvpe-dynamics` `integrate_semi_implicit`,`gvpe-dynamics/src/step.rs`):
///
/// ```text
/// v_k     = k * g * dt
/// y_n     = y_0 + Σ_{k=1..n} (k * g * dt) * dt = y_0 + g * dt² * n(n+1) / 2
/// ```
///
/// `g` 取 `gravity_y` 分量(向下为负)。前提:线 / 角阻尼均为 0
/// (fixture 默认如此,见 [`FreeFallBuilder::damping`])。
#[must_use]
pub fn analytic_free_fall_drop(gravity_y: f32, n: u32, dt: f32) -> f32 {
    let steps = f64::from(n);
    let g = f64::from(gravity_y);
    let h = f64::from(dt);
    (g * h * h * steps * (steps + 1.0) / 2.0) as f32
}

/// 单个 body 的落体规格。
#[derive(Debug, Clone, PartialEq)]
pub struct FreeFallBodySpec {
    /// 初始位置(世界系)。
    pub position: Vec3,
    /// 质量(kg);`mass == 0` 的 body 按 static 处理。
    pub mass: f32,
    /// 主轴对齐惯性对角线 `[Ixx, Iyy, Izz]`。
    pub inertia_diag: [f32; 3],
}

/// 自由落体场景规格(纯数据,不含运行时)。
#[derive(Debug, Clone, PartialEq)]
pub struct FreeFallSpec {
    /// 全局重力(世界系)。
    pub gravity: Vec3,
    /// 线性阻尼系数(`0.0` = 无阻尼,此时自由落体有闭式解)。
    pub damping_linear: f32,
    /// 角阻尼系数。
    pub damping_angular: f32,
    /// body 列表(按 spawn 顺序)。
    pub bodies: Vec<FreeFallBodySpec>,
}

/// 自由落体 fixture builder。
#[derive(Debug, Clone)]
pub struct FreeFallBuilder {
    gravity: Vec3,
    body_count: u32,
    base_height: f32,
    spacing: f32,
    mass: f32,
    inertia_diag: [f32; 3],
    damping_linear: f32,
    damping_angular: f32,
}

impl FreeFallBuilder {
    /// 构造 builder:3 个等质量 body、零阻尼、沿 Y 轴等间距、默认重力 `(0, -9.81, 0)`。
    #[must_use]
    pub const fn new() -> Self {
        Self {
            gravity: Vec3::new(0.0, -9.81, 0.0),
            body_count: 3,
            base_height: 10.0,
            spacing: 2.0,
            mass: 1.0,
            inertia_diag: [1.0, 1.0, 1.0],
            damping_linear: 0.0,
            damping_angular: 0.0,
        }
    }

    /// 设置 body 数量。
    #[must_use]
    pub const fn body_count(mut self, n: u32) -> Self {
        self.body_count = n;
        self
    }

    /// 设置全局重力。
    #[must_use]
    pub const fn gravity(mut self, g: Vec3) -> Self {
        self.gravity = g;
        self
    }

    /// 设置所有 body 的质量。
    #[must_use]
    pub const fn mass(mut self, m: f32) -> Self {
        self.mass = m;
        self
    }

    /// 设置最低 body 的初始高度(其余 body 逐个 +`spacing`)。
    #[must_use]
    pub const fn base_height(mut self, h: f32) -> Self {
        self.base_height = h;
        self
    }

    /// 设置相邻 body 的初始高度间距。
    #[must_use]
    pub const fn spacing(mut self, s: f32) -> Self {
        self.spacing = s;
        self
    }

    /// 设置线 / 角阻尼(默认 0 = 无阻尼,自由落体有闭式解)。
    #[must_use]
    pub const fn damping(mut self, linear: f32, angular: f32) -> Self {
        self.damping_linear = linear;
        self.damping_angular = angular;
        self
    }

    /// 构建 spec。
    #[must_use]
    pub fn build(self) -> FreeFallSpec {
        let bodies = (0..self.body_count)
            .map(|i| FreeFallBodySpec {
                // body 0 在最低处,逐个向上堆叠,便于断言"相对高度差保持不变"。
                position: Vec3::new(0.0, self.spacing.mul_add(i as f32, self.base_height), 0.0),
                mass: self.mass,
                inertia_diag: self.inertia_diag,
            })
            .collect();
        FreeFallSpec {
            gravity: self.gravity,
            damping_linear: self.damping_linear,
            damping_angular: self.damping_angular,
            bodies,
        }
    }
}

impl Default for FreeFallBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// 球-球碰撞对规格(纯数据)。
#[derive(Debug, Clone, PartialEq)]
pub struct SpherePairSpec {
    /// 球 A 形状(喂 `gvpe-collision` 的 `gjk` / `epa`)。
    pub shape_a: Shape,
    /// 球 B 形状。
    pub shape_b: Shape,
    /// 球 A 的 AABB(喂 `broad_phase`)。
    pub aabb_a: Aabb,
    /// 球 B 的 AABB。
    pub aabb_b: Aabb,
    /// 两球心距(米)。
    pub center_distance: f32,
    /// 解析穿透深度 `max(0, r_a + r_b - d)`。
    pub expected_penetration: f32,
}

impl SpherePairSpec {
    /// 球 A 半径(供接触点位置反推用)。
    #[must_use]
    pub const fn radius_a(&self) -> f32 {
        match &self.shape_a {
            Shape::Sphere { radius, .. } => *radius,
            _ => 0.0,
        }
    }

    /// 球 B 半径。
    #[must_use]
    pub const fn radius_b(&self) -> f32 {
        match &self.shape_b {
            Shape::Sphere { radius, .. } => *radius,
            _ => 0.0,
        }
    }
}

/// 球对 fixture builder。
#[derive(Debug, Clone)]
pub struct SpherePairBuilder {
    center_a: Vec3,
    radius_a: f32,
    center_b: Vec3,
    radius_b: f32,
}

impl SpherePairBuilder {
    /// 构造 builder:两球同半径 1.0,球心沿 +X 相距 1.5(→ 穿透 0.5)。
    #[must_use]
    pub const fn new() -> Self {
        Self {
            center_a: Vec3::ZERO,
            radius_a: 1.0,
            center_b: Vec3::new(1.5, 0.0, 0.0),
            radius_b: 1.0,
        }
    }

    /// 设置球 A 半径。
    #[must_use]
    pub const fn radius_a(mut self, r: f32) -> Self {
        self.radius_a = r;
        self
    }

    /// 设置球 B 半径。
    #[must_use]
    pub const fn radius_b(mut self, r: f32) -> Self {
        self.radius_b = r;
        self
    }

    /// 设置球心 B(球心 A 固定在原点)。
    #[must_use]
    pub const fn center_b(mut self, c: Vec3) -> Self {
        self.center_b = c;
        self
    }

    /// 设置球心 A(球心 B 不动)。
    #[must_use]
    pub const fn center_a(mut self, c: Vec3) -> Self {
        self.center_a = c;
        self
    }

    /// 构建 spec(同时算出 AABB 与解析穿透深度)。
    #[must_use]
    pub fn build(self) -> SpherePairSpec {
        let half_a = Vec3::splat(self.radius_a);
        let half_b = Vec3::splat(self.radius_b);
        let center_distance = (self.center_b - self.center_a).length();
        let expected_penetration = (self.radius_a + self.radius_b - center_distance).max(0.0);
        SpherePairSpec {
            shape_a: Shape::Sphere {
                center: self.center_a,
                radius: self.radius_a,
            },
            shape_b: Shape::Sphere {
                center: self.center_b,
                radius: self.radius_b,
            },
            aabb_a: Aabb::new(self.center_a - half_a, self.center_a + half_a),
            aabb_b: Aabb::new(self.center_b - half_b, self.center_b + half_b),
            center_distance,
            expected_penetration,
        }
    }
}

impl Default for SpherePairBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// 接触链规格(求解器场景):`bodies.len() - 1` 个接触,每接触 3 行约束。
#[derive(Debug, Clone, PartialEq)]
pub struct ContactChainSpec {
    /// 接触法向(A → B,单位长度);所有接触共用同一法向(垂直堆叠)。
    pub normal: Vec3,
    /// 每个 body 的质量(kg)。
    pub masses: Vec<f32>,
    /// 每个 body 的初始位置(沿法向等间距堆叠)。
    pub positions: Vec<Vec3>,
    /// 初始速度(世界系);全部 body 共用,制造"整体下落"接触场景。
    pub initial_velocity: Vec3,
    /// 每个接触的穿透深度(米);必须 `> 0.0`,否则 `bias == 0`,
    /// `Solver` 的摩擦 box 同步启发式(`normal.bias != 0` 且后两行 `bias == 0`)
    /// 会跳过该接触组(见 `gvpe-solver/src/solver.rs` `sync_friction_bounds`)。
    pub penetration: f32,
    /// 时间步长(秒)。
    pub dt: f32,
    /// Baumgarte 系数。
    pub bias_beta: f32,
    /// 库仑摩擦系数。
    pub mu: f32,
}

impl ContactChainSpec {
    /// 接触数 = body 数 - 1。
    #[must_use]
    pub const fn contact_count(&self) -> usize {
        self.masses.len().saturating_sub(1)
    }

    /// 约束行总数 = 接触数 × 3(每接触 `[normal, t1, t2]`)。
    #[must_use]
    pub const fn row_count(&self) -> usize {
        self.contact_count() * 3
    }

    /// 接触 `idx` 的法向行在 `Island.rows` 中的下标。
    ///
    /// 布局由 `Solver::sync_friction_bounds` 的 `[normal, t1, t2]` 三元组约定决定
    /// (`gvpe-solver/src/solver.rs`),改动布局必须同步改这里。
    #[must_use]
    pub const fn normal_row_index(idx: usize) -> usize {
        idx * 3
    }
}

/// 接触链 fixture builder。
#[derive(Debug, Clone)]
pub struct ContactChainBuilder {
    body_count: u32,
    spacing: f32,
    mass: f32,
    approach_speed: f32,
    penetration: f32,
    dt: f32,
    bias_beta: f32,
    mu: f32,
}

impl ContactChainBuilder {
    /// 构造 builder:3 body 垂直堆叠、沿 -Y 法向以 1 m/s 下落、穿透 0.1 m。
    #[must_use]
    pub fn new() -> Self {
        Self {
            body_count: 3,
            spacing: 0.5,
            mass: 1.0,
            approach_speed: 1.0,
            penetration: 0.1,
            dt: 1.0 / 60.0,
            bias_beta: 0.2,
            mu: 0.3,
        }
    }

    /// 设置 body 数(2 = 单接触球对,3 = 两接触堆叠)。
    #[must_use]
    pub const fn body_count(mut self, n: u32) -> Self {
        self.body_count = n;
        self
    }

    /// 设置相邻 body 沿法向的间距。
    #[must_use]
    pub const fn spacing(mut self, s: f32) -> Self {
        self.spacing = s;
        self
    }

    /// 设置所有 body 的质量。
    #[must_use]
    pub const fn mass(mut self, m: f32) -> Self {
        self.mass = m;
        self
    }

    /// 设置初始下落速度大小(方向 = `-normal`)。
    #[must_use]
    pub const fn approach_speed(mut self, v: f32) -> Self {
        self.approach_speed = v;
        self
    }

    /// 设置每个接触的穿透深度(必须 `> 0.0`,见 [`ContactChainSpec::penetration`])。
    #[must_use]
    pub const fn penetration(mut self, p: f32) -> Self {
        self.penetration = p;
        self
    }

    /// 设置时间步长。
    #[must_use]
    pub const fn dt(mut self, d: f32) -> Self {
        self.dt = d;
        self
    }

    /// 设置 Baumgarte 系数。
    #[must_use]
    pub const fn bias_beta(mut self, b: f32) -> Self {
        self.bias_beta = b;
        self
    }

    /// 设置摩擦系数。
    #[must_use]
    pub const fn mu(mut self, m: f32) -> Self {
        self.mu = m;
        self
    }

    /// 构建 spec:法向固定为 `(0, -1, 0)`(垂直堆叠),body 沿 `-normal` 等间距排列。
    #[must_use]
    pub fn build(self) -> ContactChainSpec {
        let normal = Vec3::new(0.0, -1.0, 0.0);
        let masses = vec![self.mass; self.body_count as usize];
        // body 0 最高,逐个沿 -normal 下降 spacing。
        let positions = (0..self.body_count)
            .map(|i| normal * -(self.spacing * (i as f32)))
            .collect();
        ContactChainSpec {
            normal,
            masses,
            positions,
            initial_velocity: normal * self.approach_speed,
            penetration: self.penetration,
            dt: self.dt,
            bias_beta: self.bias_beta,
            mu: self.mu,
        }
    }
}

impl Default for ContactChainBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// 物理 fixture 工厂门面(与 [`crate::fixture::IntegrationFixture`] 同风格)。
#[derive(Debug)]
pub struct PhysicsFixture;

impl PhysicsFixture {
    /// 自由落体场景 builder。
    #[must_use]
    pub const fn free_fall() -> FreeFallBuilder {
        FreeFallBuilder::new()
    }

    /// 球-球碰撞对 builder。
    #[must_use]
    pub const fn sphere_pair() -> SpherePairBuilder {
        SpherePairBuilder::new()
    }

    /// 接触链(求解器场景)builder。
    #[must_use]
    pub fn contact_chain() -> ContactChainBuilder {
        ContactChainBuilder::new()
    }

    /// 接触 `idx` 对应的 body 句柄(0 / 1 / 2 / ...)。
    ///
    /// 纯索引派生,不涉及 `gvpe-memory` 世代,故可用 `BodyHandle::from_raw`。
    #[must_use]
    pub const fn chain_handle(idx: usize) -> BodyHandle {
        BodyHandle::from_raw(idx as u32, 0)
    }

    /// 球对 broad phase 用的 body 索引(A / B)。
    #[must_use]
    pub const fn pair_indices() -> (BodyIndex, BodyIndex) {
        (0, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analytic_drop_matches_closed_form() {
        // 1 秒 / 60 步 / g = -9.81
        // drop = -9.81 * (1/3600) * (60*61/2) = -9.81 * 1830 / 3600
        let drop = analytic_free_fall_drop(-9.81, 60, 1.0 / 60.0);
        assert!((drop - (-4.986_75)).abs() < 1e-4, "drop = {drop}");
        // 单步应等于 g·dt²
        assert!((analytic_free_fall_drop(-9.81, 1, 1.0 / 60.0) + 9.81 / 3600.0).abs() < 1e-8);
        // 0 步 → 0
        assert!((analytic_free_fall_drop(-9.81, 0, 1.0 / 60.0)).abs() < 1e-8);
    }

    #[test]
    fn free_fall_builder_stacks_bodies_vertically() {
        let spec = PhysicsFixture::free_fall().body_count(3).build();
        assert_eq!(spec.bodies.len(), 3);
        // 默认 base_height = 10, spacing = 2
        assert!((spec.bodies[0].position.y - 10.0).abs() < 1e-6);
        assert!((spec.bodies[1].position.y - 12.0).abs() < 1e-6);
        assert!((spec.bodies[2].position.y - 14.0).abs() < 1e-6);
        // 零阻尼是闭式解的前提
        assert!((spec.damping_linear).abs() < 1e-8);
        assert!((spec.damping_angular).abs() < 1e-8);
    }

    #[test]
    fn sphere_pair_spec_computes_analytic_penetration() {
        // r=1 两球心距 1.5 → 穿透 0.5
        let spec = PhysicsFixture::sphere_pair().build();
        assert!((spec.center_distance - 1.5).abs() < 1e-6);
        assert!((spec.expected_penetration - 0.5).abs() < 1e-6);
        assert!((spec.radius_a() - 1.0).abs() < 1e-6);
        assert!((spec.radius_b() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn sphere_pair_spec_clamps_penetration_at_zero() {
        // r=1 两球心距 5 → 分离 → 穿透夹到 0
        let spec = PhysicsFixture::sphere_pair()
            .radius_a(1.0)
            .radius_b(1.0)
            .center_b(Vec3::new(5.0, 0.0, 0.0))
            .build();
        assert!((spec.center_distance - 5.0).abs() < 1e-6);
        assert!((spec.expected_penetration - 0.0).abs() < 1e-6);
    }

    #[test]
    fn contact_chain_layout_is_normal_then_two_tangents() {
        let spec = PhysicsFixture::contact_chain().body_count(3).build();
        assert_eq!(spec.contact_count(), 2);
        assert_eq!(spec.row_count(), 6);
        // 行布局 [normal, t1, t2] × 2
        assert_eq!(ContactChainSpec::normal_row_index(0), 0);
        assert_eq!(ContactChainSpec::normal_row_index(1), 3);
        // 法向单位长度且指向 -Y
        assert!((spec.normal.length() - 1.0).abs() < 1e-6);
        assert!((spec.normal.y + 1.0).abs() < 1e-6);
    }

    #[test]
    fn contact_chain_single_body_has_no_contact() {
        let spec = PhysicsFixture::contact_chain().body_count(1).build();
        assert_eq!(spec.contact_count(), 0);
        assert_eq!(spec.row_count(), 0);
    }
}
