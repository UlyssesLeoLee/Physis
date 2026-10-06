//! 求解器核心：Sequential Impulse / PGS MVP。
//!
//! 依据 [`GVPE-DOC-07`] §6.1、§7.2、§9（`07_solver_design.md`）：
//! - 求解循环：warm-start 取上一帧的 `lambda` → 在物理岛内对所有行进行 N 次 GS 扫描
//!   → 每次扫描后投影冲量边界 → 积分。
//! - 摩擦 box 与接触 normal 共用同一 SI 循环（§6.3）。
//! - Sleeping 在 `solve` 末 tick（§6.4）。
//!
//! [`GVPE-DOC-07`]: ../../../docs/02_modules/07_solver_design.md

use crate::body::{BodySlab, RigidBody, SleepState};
use crate::constraint::ConstraintRow;
use crate::error::SolverError;
use crate::friction::FrictionConfig;
use crate::sleep::{tick_sleep, SleepConfig};
use gvpe_math::Vec3;

/// 求解器配置。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolverConfig {
    /// SI 迭代次数；默认 10。
    pub iterations: u32,
    /// 时间步长（秒）；用于 Baumgarte bias `beta * penetration / dt`。
    pub dt: f32,
    /// Baumgarte 系数（接触穿透位置修正的 0..1 比例）。
    pub bias_beta: f32,
    /// 睡眠配置。
    pub sleep: SleepConfig,
    /// 摩擦配置。
    pub friction: FrictionConfig,
}

impl Default for SolverConfig {
    fn default() -> Self {
        Self {
            iterations: 10,
            dt: 1.0 / 60.0,
            bias_beta: 0.2,
            sleep: SleepConfig::default(),
            friction: FrictionConfig::default(),
        }
    }
}

/// 物理岛（约束集合）。
///
/// 求解器迭代的对象。约束按行（`ConstraintRow`）存储；warm-starting 在 `solve` 调用间
/// 跨帧保留 `row.lambda`。
#[derive(Default, Debug)]
pub struct Island {
    /// 约束行（顺序存储；每行可能为 normal 行或 tangent 行）。
    pub rows: Vec<ConstraintRow>,
}

impl Island {
    /// 构造空岛。
    #[must_use]
    pub const fn new() -> Self {
        Self { rows: Vec::new() }
    }

    /// 预分配容量。
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            rows: Vec::with_capacity(capacity),
        }
    }

    /// 添加约束行。
    pub fn push(&mut self, row: ConstraintRow) {
        self.rows.push(row);
    }

    /// 当前约束行数。
    #[must_use]
    pub const fn len(&self) -> usize {
        self.rows.len()
    }

    /// 是否为空。
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// 帧末清零所有行的 `lambda`（用于关闭 warm-starting；一般不调用）。
    pub fn clear_warm_start(&mut self) {
        for row in &mut self.rows {
            row.lambda = 0.0;
        }
    }
}

/// 求解器：持有配置。
///
/// 求解入口 [`Solver::solve`] 流程（per `07_solver_design.md` §9）：
/// 1. 跳过 Sleeping / Static body。
/// 2. 迭代 `iterations` 次：对每行计算 `J * v + bias`，求 effective mass，
///    累加冲量到 `lambda`，并用 `lower/upper` 投影；同时把冲量累加到
///    `body_scratch[body.slot_index]`。这一段已经拆成独立的
///    [`Solver::solve_rows`]（接收行切片，为按岛调用预留接缝）。
/// 3. 积分（`x += v * dt`，`q += 0.5 * omega * q * dt`），并应用 scratch 冲量。
///    整世界阶段，由 [`Solver::solve`] 调用一次，不随行集拆分。
/// 4. tick sleeping。同样是整世界阶段，由 [`Solver::solve`] 调用一次。
#[derive(Debug)]
pub struct Solver {
    cfg: SolverConfig,
    /// 每 body 的线 / 角冲量 scratch（按 `slot_index` 索引）。
    /// 重用容量以避免每帧分配。
    scratch_lin: Vec<Vec3>,
    scratch_ang: Vec<Vec3>,
}

impl Default for Solver {
    fn default() -> Self {
        Self::new(SolverConfig::default())
    }
}

impl Solver {
    /// 用配置构造求解器。
    #[must_use]
    pub const fn new(cfg: SolverConfig) -> Self {
        Self {
            cfg,
            scratch_lin: Vec::new(),
            scratch_ang: Vec::new(),
        }
    }

    /// 配置引用。
    #[must_use]
    pub const fn config(&self) -> &SolverConfig {
        &self.cfg
    }

    /// 覆盖时间步长。
    ///
    /// `dt` 被 [`Solver::integrate`] 用作位置推进步长，也参与
    /// `gvpe_constraint::ContactConfig` 侧的 Baumgarte 换算（那边由调用方
    /// 自行同步）。帧循环按 `dt / substeps` 分子步推进，所以同一个
    /// [`Solver`] 实例在一帧内要改 `iterations` 次以上 —— 本方法是为此
    /// 准备的窄改写入口，避免每子步重建求解器（那会丢掉冲量 scratch
    /// 容量，每帧重新分配）。
    ///
    /// 传入非有限或负值时按 `0.0` 处理（退化步长 = 不推进位置），不 panic。
    pub fn set_dt(&mut self, dt: f32) {
        self.cfg.dt = if dt.is_finite() && dt > 0.0 { dt } else { 0.0 };
    }

    /// 求解岛 + 积分 + sleep tick。
    ///
    /// 假设 `bodies` 包含所有参与约束的 body（`island.rows` 中引用的 body）。
    /// 约束行按存储顺序迭代；normal 行和 tangent 行不区分（统一 SI 循环）。
    ///
    /// 摩擦 box 同步：按约定，约束布局 = `[normal, t1, t2, normal, t1, t2, ...]`
    /// （每 3 行一接触组）。其它布局下跳过 box 更新（仅做静态上下界）。
    ///
    /// ## 三段结构（`KNOWN_GAPS` #2 的前置拆分）
    ///
    /// 本方法现在是三步薄壳，顺序与拆分前逐字一致：
    ///
    /// 1. [`Solver::resize_scratch`] —— 按 `slot_high_water()` 定冲量 scratch 尺寸。
    /// 2. [`Solver::solve_rows`] —— 全部行的 GS 扫描（`iterations` 轮）。
    /// 3. [`Solver::integrate`] + [`Solver::tick_sleep`] —— **整世界阶段，各调一次**。
    ///
    /// 为什么第 3 步必须留在 `solve` 而不能下沉进 `solve_rows`：按岛逐个调用
    /// `solve` 会让 `integrate` 跑 N 次（每个 body 被积分 N 次）、
    /// `flush_scratch` 每次清零整片 scratch（抹掉别岛的累积冲量）、
    /// `accumulated_force` 的无条件清零也会重复或漏掉。拆出 `solve_rows` 之后，
    /// 「行迭代」与「整世界阶段」在类型上就分开了，下一批把
    /// `solve_rows` 按岛调用时，`integrate` / `tick_sleep` 天然仍只跑一次。
    ///
    /// 本批次 `solve_rows` 收到的仍是**全部行**，不做任何按岛限制 ——
    /// 这一批只做结构准备，数值行为一个 bit 都不变
    /// （回归锚点见 `tests/golden_split_regression.rs`）。
    pub fn solve(&mut self, island: &mut Island, bodies: &mut BodySlab) -> Result<(), SolverError> {
        if bodies.is_empty() {
            return Ok(());
        }
        // scratch 按槽位上界定尺寸（理由见 `resize_scratch` 的文档）。
        self.resize_scratch(bodies);

        // GS 行迭代（全部行；按岛限制留给下一批）。
        self.solve_rows(&mut island.rows, bodies)?;

        // 积分活跃 body（应用 scratch + accumulated force）。
        self.integrate(bodies);

        // sleep tick。
        self.tick_sleep(bodies);

        Ok(())
    }

    /// 按 `slot_high_water()` 把冲量 scratch 重新定尺寸并清零。
    ///
    /// 从 [`Solver::solve`] 原样搬出。**为什么按槽位上界而不是 `len`**：
    /// `slot_index` 由 `BodySlab` 的单调游标分配，删过 body 后 `slot_index`
    /// 可以 `>= len`；按 len 开会把这些 body 的冲量静默丢掉。
    fn resize_scratch(&mut self, bodies: &BodySlab) {
        let n_slots = bodies.slot_high_water();
        self.scratch_lin.clear();
        self.scratch_lin.resize(n_slots, Vec3::ZERO);
        self.scratch_ang.clear();
        self.scratch_ang.resize(n_slots, Vec3::ZERO);
    }

    /// GS 行迭代阶段：对 `rows` 跑 `iterations` 轮扫描。
    ///
    /// 这是 [`Solver::solve`] 里唯一「按行集」的那一段，从原循环原样搬出：
    /// 每轮先 [`Solver::flush_scratch`]（刷上一扫描的冲量）、
    /// 再 [`Solver::sync_friction_bounds`]（刷摩擦 box）、再逐行
    /// [`Solver::solve_row`]。
    ///
    /// ## 与整世界阶段的分工
    ///
    /// 本方法**只碰约束行 + 冲量 scratch**，不推进位置、不清
    /// `accumulated_force`、不 tick sleeping —— 那三件事属于
    /// [`Solver::integrate`] / [`Solver::tick_sleep`]，由调用方在
    /// **所有**行集跑完之后各调一次。因此按岛逐个调用本方法是安全的
    /// （前提是 `flush_scratch` 仍覆盖整片 slab；按岛收窄它属于下一批）。
    ///
    /// ## 提前返回的语义
    ///
    /// - `rows` 为空 → 直接 `Ok(())`，一个扫描都不跑（等价于原先
    ///   `if !island.is_empty()` 那一层 guard）。
    /// - 任一行 `solve_row` 报错 → 立刻向上传播，**不**跑剩余扫描。
    ///   原实现同样是在这里 `?` 出 `solve`、从而整个 `integrate` /
    ///   `tick_sleep` 都被跳过 —— 本方法保持了这一点。
    ///
    /// `iterations` 仍按 `max(1)` 兜底（配置为 0 时至少扫一轮）。
    fn solve_rows(
        &mut self,
        rows: &mut [ConstraintRow],
        bodies: &mut BodySlab,
    ) -> Result<(), SolverError> {
        if rows.is_empty() {
            return Ok(());
        }
        let iterations = self.cfg.iterations.max(1);

        for _ in 0..iterations {
            // 每次扫描前先把上一扫描累积的冲量刷进 body 速度。
            //
            // **为什么必须刷**：`solve_row` 用 `j_dot_v(row.jacobian, a, b)`
            // 读 body 的**当前**速度来算 `delta_lambda`，而冲量在扫描期间
            // 只累加进 scratch、并不立即改速度。不刷的话整个 `iterations`
            // 循环读到的都是同一份速度 —— 每轮都算出同一个 `delta_lambda`
            // 并累加，等价于「把本该施加 1 次的冲量施加了 iterations 次」。
            // 实测后果：20 次迭代的对撞从 ±2 m/s 被打到 ±58 m/s，动能从
            // 4 J 涨到 26471 J（完全非弹性碰撞本应 <= 4 J）。
            // 刷入后每次扫描看到的是**上一次扫描的解**（block
            // Gauss–Seidel），`iterations` 才真正起作用。
            self.flush_scratch(bodies);

            // 同步摩擦 box（按 normal→t1,t2 三元组）。
            self.sync_friction_bounds(rows);

            for row in rows.iter_mut() {
                self.solve_row(row, bodies)?;
            }
        }
        Ok(())
    }

    /// 把 scratch 里累积的冲量刷进 body 速度，然后清零 scratch。
    ///
    /// 缩放约定与 [`Solver::integrate`] 一致：线冲量乘 `inv_mass`，角冲量按
    /// `inv_inertia_diag` 逐轴缩放（主轴对齐世界轴的 MVP 假设）。
    ///
    /// 跳过静态体与睡眠体 —— 二者的速度不该被接触冲量改变
    /// （`integrate` 同样跳过它们）。
    fn flush_scratch(&mut self, bodies: &mut BodySlab) {
        if self.scratch_lin.is_empty() {
            return;
        }
        for body in bodies.iter_mut() {
            if body.is_static() || body.sleep == SleepState::Sleeping {
                continue;
            }
            let idx = body.slot_index as usize;
            if idx >= self.scratch_lin.len() {
                continue;
            }
            let dlin = self.scratch_lin[idx];
            let dang = self.scratch_ang[idx];
            body.lin_vel = body.lin_vel + dlin * body.inv_mass;
            body.ang_vel = body.ang_vel
                + Vec3::new(
                    dang.x * body.inv_inertia_diag[0],
                    dang.y * body.inv_inertia_diag[1],
                    dang.z * body.inv_inertia_diag[2],
                );
        }
        self.scratch_lin.fill(Vec3::ZERO);
        self.scratch_ang.fill(Vec3::ZERO);
    }

    /// 同步摩擦 box 上下界（每 3 行一接触组：normal/t1/t2）。
    ///
    /// Heuristic：normal 行的 `bias > 0`（穿透修正），
    /// 摩擦行 `bias == 0`。本函数找到该模式后调用 [`update_friction_bounds`]。
    ///
    /// 接收 `&mut [ConstraintRow]` 而不是 `&mut Island`：摩擦 box 是
    /// 「行集」层面的概念，不该跟 `Island` 这个容器绑死 —— 拆出
    /// [`Solver::solve_rows`] 后调用方传进来的就是一个行切片。
    fn sync_friction_bounds(&self, rows: &mut [ConstraintRow]) {
        let cfg_fric = &self.cfg.friction;
        let mut i = 0;
        while i + 2 < rows.len() {
            let normal_has_bias = rows[i].bias.abs() > f32::EPSILON;
            let t1_zero_bias = rows[i + 1].bias.abs() <= f32::EPSILON;
            let t2_zero_bias = rows[i + 2].bias.abs() <= f32::EPSILON;
            if normal_has_bias && t1_zero_bias && t2_zero_bias {
                let normal_lambda = rows[i].lambda;
                let max_friction = cfg_fric.mu * normal_lambda.abs();
                rows[i + 1].lower = -max_friction;
                rows[i + 1].upper = max_friction;
                rows[i + 2].lower = -max_friction;
                rows[i + 2].upper = max_friction;
                i += 3;
            } else {
                i += 1;
            }
        }
    }

    /// 单行 SI step。
    ///
    /// 不修改 body 速度；将 `lambda * J` 累加到 scratch，在 [`Solver::integrate`]
    /// 阶段统一应用（避免借用冲突）。
    fn solve_row(&mut self, row: &mut ConstraintRow, bodies: &BodySlab) -> Result<(), SolverError> {
        let a = bodies.get(row.body_a).ok_or(SolverError::BodyNotFound {
            index: row.body_a.index,
            generation: row.body_a.generation,
        })?;
        let b = bodies.get(row.body_b).ok_or(SolverError::BodyNotFound {
            index: row.body_b.index,
            generation: row.body_b.generation,
        })?;

        // J * v：12 维 J 点积 body 速度。
        let jv = j_dot_v(row.jacobian, a, b);

        // Effective mass K = J * M^{-1} * J^T。
        let k = effective_mass(row.jacobian, a, b);
        if k <= 0.0 || !k.is_finite() {
            return Err(SolverError::DegenerateJacobian);
        }
        let inv_k = 1.0 / k;

        // SI 步。
        let delta_lambda = -inv_k * (jv + row.bias);
        let new_lambda = (row.lambda + delta_lambda).clamp(row.lower, row.upper);
        let applied = new_lambda - row.lambda;
        row.lambda = new_lambda;

        // 把冲量记入 scratch（按 slot_index 索引）。
        // 安全：slot_index < n_bodies 来自 BodySlab 的构造。
        let sa = a.slot_index as usize;
        let sb = b.slot_index as usize;
        // a_impulse = +applied * J_a (因 J_a 形如 [-n, ..., +n])
        // b_impulse = -applied * J_b（用对称：J_b = -J_a_lin / 同样的 J_b_ang）
        // 实际公式：v_a += applied * J_a_lin / m_a, w_a += applied * I_a^-1 * J_a_ang
        //         v_b += applied * J_b_lin / m_b, w_b += applied * I_b^-1 * J_b_ang
        //         （其中 J_a_lin = -J_b_lin，对称）
        // 这里累加到 scratch，最后 integrate 阶段乘 inv_mass / inv_inertia。
        if sa < self.scratch_lin.len() {
            self.scratch_lin[sa] = self.scratch_lin[sa]
                + Vec3::new(
                    row.jacobian[0] * applied,
                    row.jacobian[1] * applied,
                    row.jacobian[2] * applied,
                );
            self.scratch_ang[sa] = self.scratch_ang[sa]
                + Vec3::new(
                    row.jacobian[3] * applied,
                    row.jacobian[4] * applied,
                    row.jacobian[5] * applied,
                );
        }
        if sb < self.scratch_lin.len() {
            self.scratch_lin[sb] = self.scratch_lin[sb]
                + Vec3::new(
                    row.jacobian[6] * applied,
                    row.jacobian[7] * applied,
                    row.jacobian[8] * applied,
                );
            self.scratch_ang[sb] = self.scratch_ang[sb]
                + Vec3::new(
                    row.jacobian[9] * applied,
                    row.jacobian[10] * applied,
                    row.jacobian[11] * applied,
                );
        }
        Ok(())
    }

    /// 积分活跃 body。
    fn integrate(&self, bodies: &mut BodySlab) {
        let dt = self.cfg.dt;
        // 先把所有 scratch 复制到 local 数组再 iterate mut bodies（避免借用冲突）。
        let lin: Vec<Vec3> = self.scratch_lin.clone();
        let ang: Vec<Vec3> = self.scratch_ang.clone();
        for body in bodies.iter_mut() {
            // 累计外力是**逐步**状态（`RigidBody::accumulated_force` 的文档：
            // "积分前由调用方 push，积分后清零"），因此**无论本 body 是否被
            // 积分都必须清零**。
            //
            // **踩过的坑**：原先把清零放在积分之后、用 `continue` 跳过静态体
            // 与睡眠体。后果是睡眠期间调用方每子步 push 的重力会不断叠加而
            // 永不清理，等到某帧该体被唤醒，`accumulated_force` 一次性施加：
            // 实测一个静置入睡的球被 teleport 到空中后，第一帧速度就是
            // −19.09 m/s（≈ 100 帧 × 4 子步 × 9.81 × 1/240），而不是自由落体
            // 该有的 −0.16 m/s。
            let force = body.accumulated_force;
            let torque = body.accumulated_torque;
            body.accumulated_force = Vec3::ZERO;
            body.accumulated_torque = Vec3::ZERO;

            if body.is_static() {
                continue;
            }
            if body.sleep == SleepState::Sleeping {
                continue;
            }
            let idx = body.slot_index as usize;
            // 应用 scratch 冲量（按 inv_mass / inv_inertia 缩放）。
            if idx < lin.len() {
                let dlin = lin[idx];
                let dang = ang[idx];
                body.lin_vel = body.lin_vel + dlin * body.inv_mass;
                // 角冲量在世界系 → 用 inv_inertia（假设 body 主轴 = 世界轴）。
                body.ang_vel = body.ang_vel
                    + Vec3::new(
                        dang.x * body.inv_inertia_diag[0],
                        dang.y * body.inv_inertia_diag[1],
                        dang.z * body.inv_inertia_diag[2],
                    );
            }
            // 应用 accumulated force（半隐式 Euler 速度更新）。
            body.lin_vel = body.lin_vel + force * (body.inv_mass * dt);
            // 力矩在 world 系：MVP 假设 inv_inertia 在 world 系（body 主轴对齐世界轴），
            // 直接乘即可。
            body.ang_vel = body.ang_vel
                + Vec3::new(
                    torque.x * body.inv_inertia_diag[0] * dt,
                    torque.y * body.inv_inertia_diag[1] * dt,
                    torque.z * body.inv_inertia_diag[2] * dt,
                );

            // 位置 / 旋转积分。
            body.position = body.position + body.lin_vel * dt;
            let half_dt = 0.5 * dt;
            let omega_quat = gvpe_math::Quat::new(
                body.ang_vel.x * half_dt,
                body.ang_vel.y * half_dt,
                body.ang_vel.z * half_dt,
                0.0,
            );
            let dq = omega_quat.mul(body.rotation);
            body.rotation = gvpe_math::Quat::new(
                body.rotation.x + dq.x,
                body.rotation.y + dq.y,
                body.rotation.z + dq.z,
                body.rotation.w + dq.w,
            )
            .normalize();
        }
    }

    /// Tick sleep for all bodies.
    fn tick_sleep(&self, bodies: &mut BodySlab) {
        let cfg = &self.cfg.sleep;
        for body in bodies.iter_mut() {
            tick_sleep(body, cfg);
        }
    }
}

// ───────── 辅助函数（独立，测试可单独覆盖）─────────

/// `J · v`：12 维 Jacobian 点积两 body 的速度。
#[inline]
#[must_use]
pub fn j_dot_v(j: [f32; 12], a: &RigidBody, b: &RigidBody) -> f32 {
    // J = [J_a_lin(3), J_a_ang(3), J_b_lin(3), J_b_ang(3)]
    // v = [v_a_lin(3), w_a(3), v_b_lin(3), w_b(3)]
    //
    // 逐级 `mul_add`（每步单次舍入）—— 与 `gvpe_math::Vec3::dot` 同惯例，消除
    // `clippy::suboptimal_flops`。本函数在 SI 热路径上每约束行每迭代调用一次，
    // 累加顺序不变，故只减少舍入次数、不改变求和次序带来的数值偏差方向。
    let mut s = 0.0;
    s += j[0].mul_add(a.lin_vel.x, j[1].mul_add(a.lin_vel.y, j[2] * a.lin_vel.z));
    s += j[3].mul_add(a.ang_vel.x, j[4].mul_add(a.ang_vel.y, j[5] * a.ang_vel.z));
    s += j[6].mul_add(b.lin_vel.x, j[7].mul_add(b.lin_vel.y, j[8] * b.lin_vel.z));
    s += j[9].mul_add(b.ang_vel.x, j[10].mul_add(b.ang_vel.y, j[11] * b.ang_vel.z));
    s
}

/// Effective mass: `K = J · M⁻¹ · Jᵀ`。
#[inline]
#[must_use]
pub fn effective_mass(j: [f32; 12], a: &RigidBody, b: &RigidBody) -> f32 {
    // 逐级 `mul_add`（每步单次舍入）—— 同 `j_dot_v`：SI 每行每迭代调用一次，
    // 平方项与惯性缩放的累加顺序保持不变，只把两次舍入压成一次。
    let a_lin_sq = j[0].mul_add(j[0], j[1].mul_add(j[1], j[2] * j[2]));
    let b_lin_sq = j[6].mul_add(j[6], j[7].mul_add(j[7], j[8] * j[8]));
    let a_ang_term = j[3].mul_add(
        j[3] * a.inv_inertia_diag[0],
        j[4].mul_add(
            j[4] * a.inv_inertia_diag[1],
            j[5] * j[5] * a.inv_inertia_diag[2],
        ),
    );
    let b_ang_term = j[9].mul_add(
        j[9] * b.inv_inertia_diag[0],
        j[10].mul_add(
            j[10] * b.inv_inertia_diag[1],
            j[11] * j[11] * b.inv_inertia_diag[2],
        ),
    );
    a.inv_mass.mul_add(
        a_lin_sq,
        b.inv_mass.mul_add(b_lin_sq, a_ang_term + b_ang_term),
    )
}
