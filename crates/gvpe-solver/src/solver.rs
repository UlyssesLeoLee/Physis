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
use gvpe_core::BodyHandle;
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

/// `flush_scratch` 的一个去重成员：body 句柄 + 它的冲量 scratch 槽位。
#[derive(Clone, Copy, Debug)]
struct FlushMember {
    /// Body 句柄（带 generation —— `bodies.get_mut` 顺带做一次代次校验）。
    handle: BodyHandle,
    /// `RigidBody::slot_index`，即冲量 scratch 的下标。
    slot: usize,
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
    /// [`Solver::flush_scratch`] 本次要刷的成员（去重后；行里出现过的 body）。
    /// 跨调用复用容量：`iterations × 行数` 次 flush 都不重新分配。
    flush_members: Vec<FlushMember>,
    /// `flush_members` 的槽位去重标记（按 `slot_index` 索引）。
    ///
    /// 每次 flush **结束**时随槽位清零一起复位（见 [`Solver::flush_scratch`]），
    /// 所以这里只需要保证「上一趟 flush 结束时全为 `false`」——由那里的
    /// `debug_assert!` 兜底，而不是每趟整体清零。
    flush_seen: Vec<bool>,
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
            flush_members: Vec::new(),
            flush_seen: Vec::new(),
        }
    }

    /// 配置引用。
    #[must_use]
    pub const fn config(&self) -> &SolverConfig {
        &self.cfg
    }

    /// 覆盖时间步长。
    ///
    /// `dt` 被 [`Solver::integrate_and_sleep`] 的积分阶段用作位置推进步长，
    /// 也参与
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

    /// 覆盖库仑摩擦系数 μ。
    ///
    /// ## 为什么需要这个入口
    ///
    /// 摩擦界由 [`Solver::sync_friction_bounds`] 按 `μ · |λ_n|` 计算 ⇒
    /// **μ 是摩擦强度的唯一入口**。上层（`gvpe-runtime` 的
    /// `WorldConfig::friction_mu`）的 μ 必须能走到这里，否则那个旋钮是**死的**。
    ///
    /// 传入非有限或负值时按 `0.0` 处理（零宽度摩擦行 = 无摩擦），与
    /// `gvpe-constraint` 侧对 `mu` 的净化口径**同款**。
    pub fn set_friction_mu(&mut self, mu: f32) {
        self.cfg.friction.mu = if mu.is_finite() && mu > 0.0 { mu } else { 0.0 };
    }

    /// 求解岛 + 积分 + sleep tick。
    ///
    /// 假设 `bodies` 包含所有参与约束的 body（`island.rows` 中引用的 body）。
    /// 约束行按存储顺序迭代；normal 行和 tangent 行不区分（统一 SI 循环）。
    ///
    /// 摩擦 box 同步：按约定，约束布局 = `[normal, t1, t2, normal, t1, t2, ...]`
    /// （每 3 行一接触组）。其它布局下跳过 box 更新（仅做静态上下界）。
    ///
    /// ## 三段结构（`KNOWN_GAPS` #2 的按岛 fan-out 接缝）
    ///
    /// 本方法现在是三步薄壳，顺序与拆分前逐字一致：
    ///
    /// 1. [`Solver::resize_scratch`] —— 按 `slot_high_water()` 定冲量 scratch 尺寸。
    /// 2. [`Solver::solve_rows`] —— 全部行的 GS 扫描（`iterations` 轮）。
    /// 3. [`Solver::integrate_and_sleep`] —— **整世界阶段，一次**（内部
    ///    `integrate` + `tick_sleep`）。
    ///
    /// 为什么第 3 步必须整段留在最后：按岛逐个调用 `solve` 会让 `integrate`
    /// 跑 N 次（每个 body 被积分 N 次），而 `accumulated_force` 的无条件清零会
    /// 在**第一次** `integrate` 就把本子步的外力吃掉，后面 N-1 次无外力可施。
    /// `flush_scratch` 已按行集成员收窄（见其文档），不再是这条理由。拆出
    /// `solve_rows` 之后，「行迭代」与「整世界阶段」在类型上就分开了：调用方
    /// 可以把第 2 步按岛跑 N 遍，而第 1 / 3 步仍然各只跑一次。
    ///
    /// 真正按岛 fan-out 的调用方是 `gvpe-runtime` 的 `World::substep`
    /// （`gvpe-runtime` 侧可见），它走的是同样这三步、只是第 2 步按岛切块。
    /// 本方法保持"整份行序一次"的行为，供不需要分块的调用方使用。
    ///
    /// **（2026-12-23 追认：阻尼阶段，上面那份「三段结构」清单原文保留）**：
    /// 那份清单描述的是**加阻尼之前**的顺序。本方法现在在
    /// [`Solver::solve_rows`] **之前**多了一步 [`Solver::apply_damping`]
    /// —— 阻尼必须在**求解之前**施加（求解器看到的是阻尼后的速度 ⇒ 子步结束
    /// 时约束仍被满足），故实际是**四步**：
    /// `resize_scratch` → `apply_damping` → `solve_rows` → `integrate_and_sleep`。
    /// 阻尼系数默认 `0.0` ⇒ 该步是**逐位 no-op** ⇒ 既有数值**不变**。
    pub fn solve(&mut self, island: &mut Island, bodies: &mut BodySlab) -> Result<(), SolverError> {
        if bodies.is_empty() {
            return Ok(());
        }
        // 三个阶段依次各调一次 —— 与拆分前的顺序逐字一致，见本方法文档
        // 「三段结构」一节。
        self.resize_scratch(bodies);
        // 阻尼在**求解之前**施加（见 `apply_damping` 的文档）：求解器看到的是
        // 阻尼后的速度 ⇒ 子步结束时约束仍被满足。`k == 0` 时是逐位 no-op。
        self.apply_damping(bodies);
        self.solve_rows(&mut island.rows, bodies)?;
        self.integrate_and_sleep(bodies);
        Ok(())
    }

    /// 按 `slot_high_water()` 把冲量 scratch 重新定尺寸并清零。
    ///
    /// 从 [`Solver::solve`] 原样搬出。**为什么按槽位上界而不是 `len`**：
    /// `slot_index` 由 `BodySlab` 的单调游标分配，删过 body 后 `slot_index`
    /// 可以 `>= len`；按 len 开会把这些 body 的冲量静默丢掉。
    ///
    /// ## 为什么现在它是 `pub`
    ///
    /// 按岛 fan-out 的调用方（`gvpe-runtime`）需要"整份行集扫 N 轮"这件事
    /// 只做**一次**：先按整片 `BodySlab` 定好 scratch 尺寸，再把行集切成一块块
    /// 逐块调 [`Solver::solve_rows`]。尺寸若按每块各定一次，`clear` + `resize`
    /// 会把**前一块**累积的冲量清成 0 —— 那正是 `KNOWN_GAPS` #2 那条
    /// "别岛的冲量被抹掉"的坑。
    pub fn resize_scratch(&mut self, bodies: &BodySlab) {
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
    /// [`Solver::integrate_and_sleep`]，由调用方在**所有**行集跑完之后调
    /// 一次。因此按岛逐个调用本方法是安全的：[`Solver::flush_scratch`] 已按
    /// `rows` 的成员收窄，既不会施加别岛的冲量、也不会清掉别岛累积的冲量。
    ///
    /// ## 前置条件（按岛 fan-out 的调用方必须遵守）
    ///
    /// 1. **先调一次 [`Solver::resize_scratch`]**（覆盖整片 `BodySlab` 的
    ///    槽位上界）。否则第一次 flush 会因 scratch 为空而直接返回，本行集
    ///    解出来的冲量无处累积。
    /// 2. **`rows` 必须只属于一个岛**。跨岛混在一段里会让
    ///    [`Solver::sync_friction_bounds`] 的 3 行一组识别跨过岛边界。
    /// 3. **全部行集跑完之后调一次 [`Solver::integrate_and_sleep`]**。
    ///
    /// 违反第 1 条的表现是"冲量被静默丢弃"；违反第 2 条会改变摩擦 box 的
    /// 上下界；违反第 3 条则每个 body 只被积分一次（而不是每行集一次）。
    ///
    /// ## 提前返回的语义
    ///
    /// - `rows` 为空 → 直接 `Ok(())`，一个扫描都不跑（等价于原先
    ///   `if !island.is_empty()` 那一层 guard）。**空岛因此是安全的**：
    ///   `gvpe-runtime` 的 fan-out 会照样访问每个桶，空桶即空跑一趟。
    /// - 任一行 `solve_row` 报错 → 立刻向上传播，**不**跑剩余扫描。
    ///   原实现同样是在这里 `?` 出 `solve`、从而整个 `integrate` /
    ///   `tick_sleep` 都被跳过 —— 本方法保持了这一点。
    ///
    /// `iterations` 仍按 `max(1)` 兜底（配置为 0 时至少扫一轮）。
    pub fn solve_rows(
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
            self.flush_scratch(bodies, rows);

            // 同步摩擦 box（按 normal→t1,t2 三元组）。
            self.sync_friction_bounds(rows);

            for row in rows.iter_mut() {
                // 逐行 flush：把本行两个 body 的待施加冲量**立刻**落到速度上，
                // 下一行因此看到的是「已含本行冲量」的速度 —— 真 Gauss–Seidel。
                self.flush_row_bodies(bodies, row);
                self.solve_row(row, bodies)?;
            }
        }
        Ok(())
    }

    /// 把 `rows` 的**成员 body** 在 scratch 里累积的冲量刷进速度，然后清掉这些槽位。
    ///
    /// 缩放约定与 [`Solver::integrate`] 一致：线冲量乘 `inv_mass`，角冲量按
    /// `inv_inertia_diag` 逐轴缩放（主轴对齐世界轴的 MVP 假设）。
    ///
    /// 跳过静态体与睡眠体 —— 二者的速度不该被接触冲量改变
    /// （`integrate` 同样跳过它们）。注意**跳过的是「施加」不是「清零」**：
    /// 静态体 / 睡眠体照样是行成员，`solve_row` 照样往它们的槽位累加，
    /// 所以它们的槽位仍必须清零，否则残冲量会跨 `iterations` 越滚越大。
    ///
    /// ## 成员集 = 行里出现过的 body（`KNOWN_GAPS` #2 第 3 步）
    ///
    /// 本方法只碰 `rows` 里 `body_a` / `body_b` 出现过的 body。原先它遍历
    /// **整片 slab**、并 `fill(ZERO)` **整个** scratch 数组，因此按岛逐个调用
    /// [`Solver::solve_rows`] 是破坏性的：岛 B 的第一次 flush 会把岛 A 已累积的
    /// 冲量抹成 0，而 A 的行还没被解完 —— 那份冲量就此丢失。
    ///
    /// 成员集从**行**推导而不是遍历 slab：`ConstraintRow` 自带 `BodyHandle`，
    /// `bodies.get_mut(handle)` 顺带做一次 generation 校验（比按 `slot_index`
    /// 直接下标更严格），也就不必给 `BodySlab` 加槽位下标的访问器。
    ///
    /// ## 「只清用掉的槽位」与整片 `fill(ZERO)` 逐位等价（全行集时）
    ///
    /// [`Solver::solve_row`] 只会往 `row.body_a` / `row.body_b` 的槽位累加，
    /// 而 [`Solver::resize_scratch`] 每次 `solve` 都把整片 scratch 清零。
    /// 因此**任何时刻非成员槽位必为 `Vec3::ZERO`**，对已经是零的槽位再
    /// `fill(ZERO)` 一个位都不会变 —— 收窄清零范围对「全行集」是可证明的逐位
    /// 等价，而不是「大概没关系」。
    ///
    /// ## 一处真实、但被 `integrate` 掩盖的位差：`-0.0`
    ///
    /// 收窄之后，**没有任何行引用**的动态清醒 body 不再执行
    /// `lin_vel + ZERO * inv_mass`。对绝大多数取值这是 no-op，对 `-0.0` 不是：
    /// IEEE 754 规定 `-0.0 + 0.0 == +0.0`，旧实现会把这种 body 的 `-0.0`
    /// 分量悄悄翻成正零，收窄后则原样保留。
    ///
    /// 这条差异在 `Solver::solve` 的可观测输出上**不可见**，因为
    /// [`Solver::integrate`] 对每个清醒动态 body 还会再做一次**逐位相同**的
    /// `lin_vel + ZERO * inv_mass`（它读到的 scratch 本来就是零）—— 两次翻转
    /// 的结果一致。`tests/golden_split_regression.rs` 抓不到它还有第二个原因：
    /// 那 4 个 body 全部出现在 9 行里，场景里**根本不存在无行 body**。
    /// 两侧锚点：白盒见本文件末尾 `flush_scratch` 的单元测试，
    /// 黑盒见该文件 `row_less_negative_zero_body_is_normalized_by_integrate`。
    fn flush_scratch(&mut self, bodies: &mut BodySlab, rows: &[ConstraintRow]) {
        if self.scratch_lin.is_empty() {
            return;
        }
        self.collect_flush_members(bodies, rows);
        for member in &self.flush_members {
            let slot = member.slot;
            if slot >= self.scratch_lin.len() {
                continue;
            }
            if let Some(body) = bodies.get_mut(member.handle) {
                if !body.is_static() && body.sleep != SleepState::Sleeping {
                    let dlin = self.scratch_lin[slot];
                    let dang = self.scratch_ang[slot];
                    body.lin_vel = body.lin_vel + dlin * body.inv_mass;
                    body.ang_vel = body.ang_vel
                        + Vec3::new(
                            dang.x * body.inv_inertia_diag[0],
                            dang.y * body.inv_inertia_diag[1],
                            dang.z * body.inv_inertia_diag[2],
                        );
                }
            }
            // 只清本成员用掉的槽位 —— 「清零」与「施加」必须分开：静态体 /
            // 睡眠体不施加，但它们的槽位被 `solve_row` 写过，仍属用掉的槽位。
            // 非成员槽位恒为 `Vec3::ZERO`（`resize_scratch` + 上面的论证），
            // 所以不 clear 它们与旧的整片 `fill(ZERO)` 逐位等价。
            self.scratch_lin[slot] = Vec3::ZERO;
            self.scratch_ang[slot] = Vec3::ZERO;
            // 标记复位，供下一趟 `collect_flush_members` 使用。
            self.flush_seen[slot] = false;
        }
    }

    /// 把**本行两个 body**在 scratch 里待施加的冲量刷进速度，然后清零这两个槽位。
    ///
    /// ## 为什么需要它（2026-12-23 实测查出）
    ///
    /// [`Solver::solve_rows`] 的行内循环原先是**块 Jacobi**：一行解出来的冲量
    /// 只累加进 scratch、**当轮不改速度** ⇒ 同一轮迭代里**所有行看到同一份
    /// 速度**。这与本 crate 的模块文档（"对所有行进行 N 次 GS 扫描"）、
    /// [`Solver::solve_rows`] 自己的文档（"对 `rows` 跑 `iterations` 轮扫描"）
    /// 以及 `gvpe-runtime` 的模块文档（"求解器按行序做 Gauss–Seidel 扫描
    /// （行序即语义）"）**声称的口径不符**。
    ///
    /// **实测后果**（`gvpe-runtime` `KNOWN_GAPS` #14「多关节链（3+ 体）失稳」）：
    /// 等质量双段链在第 **21** 帧发散 —— 间隙从 1.2e-3 逐帧 ×5~10 指数增长到
    /// 1.1e-1，单帧能量注入 **+15.75 J**，角速度每帧近乎翻号（周期 ≈ 2 帧的
    /// 振荡发散）。而发散守卫（`guard_rollbacks`）与限速（`speed_clamps`）
    /// 全程为 **0** ⇒ 能量由**求解器自身**注入，不是守卫的副作用。
    ///
    /// **（2026-12-23 追认）**：#14 已于本日**关闭**（`gvpe-runtime`
    /// `KNOWN_GAPS` 标记为已关闭）—— 根因就是上面描述的**块 Jacobi** 形态；
    /// 修法与实测见 `BUILD_VERIFICATION.md` §6.5.11。
    ///
    /// 逐行 flush 把本行的冲量**立刻**落到速度上 ⇒ 下一行看到的是「已含本行
    /// 冲量」的速度 ⇒ 真正逐行顺序的 Gauss–Seidel。同一场景改用逐行 flush
    /// 后：**600 帧不发散**，最坏总能量漂移 `+0.082 J`（**无注入**）、
    /// 最大枢轴间隙 `4.3e-3 m`、守卫与限速全程 **0**。
    ///
    /// ## 为什么只刷本行的两个 body（而不是整轮刷全部成员）
    ///
    /// 一行的 `J·v` 与 `J·M⁻¹·Jᵀ` **只用** `body_a` / `body_b` 两个体的速度
    /// ⇒ 别的 body 的待施加冲量对本行的计算没有任何影响 ⇒ 逐行只刷两个槽位
    /// 即可，语义与「整轮 flush 全部成员」**逐位等价**（同样的加法、同样的
    /// 顺序），代价从 O(行数) 降到 O(1)。
    ///
    /// ## 与 [`Solver::flush_scratch`] 的分工
    ///
    /// `flush_scratch` 仍在本方法**每轮迭代开头**跑一次：它负责把上一轮累积的
    /// 冲量一次性施加并统一复位成员标记（也让「没有任何行引用的 body」保持
    /// `-0.0` 的既有处理口径）。逐行 flush 是**在它之后**补的「行内顺序」，
    /// 两者不冲突、语义可叠加。
    fn flush_row_bodies(&mut self, bodies: &mut BodySlab, row: &ConstraintRow) {
        for handle in [row.body_a, row.body_b] {
            let Some(body) = bodies.get_mut(handle) else {
                // 失效句柄由 `solve_row` 报 `BodyNotFound`（它在本方法之后调用，
                // 且仍会做代次校验）⇒ 这里静默跳过，不重复报错。
                continue;
            };
            let slot = body.slot_index as usize;
            if slot >= self.scratch_lin.len() {
                continue;
            }
            if !body.is_static() && body.sleep != SleepState::Sleeping {
                let dlin = self.scratch_lin[slot];
                let dang = self.scratch_ang[slot];
                body.lin_vel = body.lin_vel + dlin * body.inv_mass;
                body.ang_vel = body.ang_vel
                    + Vec3::new(
                        dang.x * body.inv_inertia_diag[0],
                        dang.y * body.inv_inertia_diag[1],
                        dang.z * body.inv_inertia_diag[2],
                    );
            }
            // 清零与施加分开：静态体 / 睡眠体不施加，但它们的槽位被
            // `solve_row` 写过，仍必须清掉（口径同 `flush_scratch`）。
            self.scratch_lin[slot] = Vec3::ZERO;
            self.scratch_ang[slot] = Vec3::ZERO;
        }
    }

    /// 从 `rows` 推导出本次 flush 的成员集合（去重，复用 `flush_members` 容量）。
    ///
    /// **成员集为什么就是行里出现过的 body**：`Solver::solve_row` 只往
    /// `row.body_a` / `row.body_b` 对应的两个槽位累加冲量，所以「本次扫描内
    /// 可能非零的槽位」⊆「行里出现过的槽位」。反过来不成立，而且不需要成立 ——
    /// 没有任何行引用的 body，其槽位恒为 `Vec3::ZERO`，刷不刷都一样。
    ///
    /// **去重是必需的，不是优化**：同一个 body 通常出现在很多行里（每组接触
    /// 就是 `normal` / `t1` / `t2` 三行，外加多组接触共享同一 body）。不去重
    /// 就会在一次 flush 里把同一个 body 的冲量施加 N 次 —— 表现为「冲量随行数
    /// 线性放大」的静默错误，比漏刷更难定位。
    ///
    /// 去重按**槽位**而不是按句柄：`BodySlab` 的 `slot_index` 来自单调游标，
    /// 任一时刻在用 body 的槽位两两不同（见 `BodySlab::next_slot` 的文档），
    /// 所以「同槽位」等价于「同 body」；而重复施加的判据本来就是槽位。
    fn collect_flush_members(&mut self, bodies: &BodySlab, rows: &[ConstraintRow]) {
        self.flush_members.clear();
        let n_slots = self.scratch_lin.len();
        if self.flush_seen.len() < n_slots {
            self.flush_seen.resize(n_slots, false);
        }
        // 标记的复位由 `flush_scratch` 收尾负责，且那个函数没有任何提前返回
        // 路径（`solve_row` 的 `?` 发生在一次**已完成**的 flush 之后）。若日后
        // 有人在 `flush_scratch` 中间提前 `return`，这个断言会立刻炸，
        // 而不是让残留的 `true` 静默跳过一个成员一整趟。
        debug_assert!(
            self.flush_seen[..n_slots].iter().all(|seen| !seen),
            "flush 去重标记必须在上一趟 flush 结束时全部复位"
        );
        for row in rows {
            for handle in [row.body_a, row.body_b] {
                // 句柄代次校验在这里顺带做了：失效句柄 `get` 返回 `None`，
                // 不会被当成成员。`solve_row` 会把同样的问题报成
                // `SolverError::BodyNotFound`，本方法不重复报错。
                let Some(body) = bodies.get(handle) else {
                    continue;
                };
                let slot = body.slot_index as usize;
                if slot >= n_slots || self.flush_seen[slot] {
                    continue;
                }
                self.flush_seen[slot] = true;
                self.flush_members.push(FlushMember { handle, slot });
            }
        }
    }

    /// 同步摩擦 box 上下界（每 3 行一接触组：normal/t1/t2）。
    ///
    /// Heuristic：**接触法向行** + 后两行 `bias == 0` ⇒ 认定为一个接触组，
    /// 调用 [`update_friction_bounds`]。**「接触法向行」必须显式判定** ——
    /// 见下面的「为什么不能只看 bias」。
    ///
    /// ## 为什么不能只看 bias（2026-12-22 实测查出）
    ///
    /// 原判据只有「`rows[i].bias != 0` 且后两行 `bias == 0`」，**不检查这三行
    /// 是不是同一个接触组**。而**关节行恰好符合这个模式**：
    ///
    /// - **铰链**的行序是 `[点行 X, 点行 Y, 点行 Z, 角行 u, 角行 v]`，**角行的
    ///   `bias` 恒为 `0`**（角行只锁角速度、不修正角位置误差）。于是扫描到
    ///   `i = 点行 Z` 时（它有位置误差 ⇒ `bias != 0`），后两行（两条角行）
    ///   `bias == 0` ⇒ **被误判成摩擦行**，被刷上 `±μ·|λ_点行Z|` 的边界。
    /// - 后果：铰链的角约束从**双边**（`[-inf, +inf]`，可拉可推、量级不限）
    ///   被偷偷改成**一侧、量级只有摩擦**（`±μ·|λ|`）。`λ_点行Z` 在面内摆动
    ///   时接近 0 ⇒ 两条角行几乎**完全失效** ⇒ 铰链根本锁不住面外两个角自由度
    ///   —— 也就是铰链的全部意义。
    /// - 同理，**点关节链**的行序 `[关节 A 的 3 条点行, 关节 B 的 3 条点行]`
    ///   里，只要某条点行的位置误差**恰好为 0**（`bias == 0`），后面两条点行
    ///   就会被误判成摩擦行并被钳制 —— 这条误判在链场景里**同样存在**。
    ///   **但它不是链失稳的成因**（2026-12-22 实测）：修完本条之后，
    ///   等质量双段链**仍然**在第 **21** 帧发散（`#[ignore]` 的特征化测试
    ///   `l1_jointed_pendulum_equal_mass_chain_diverges` 的读数未变）
    ///   ⇒ 链失稳另有成因，见 `gvpe-runtime` `KNOWN_GAPS` #14。
    ///   **（2026-12-23 追认）**：那条特征化测试已**翻转**成守护测试
    ///   `l1_jointed_pendulum_equal_mass_chain_stays_stable`（链不再发散）；
    ///   链失稳的**真正成因**是本文件的**求解器形态** —— 行内循环原先是
    ///   **块 Jacobi**（冲量当轮不改速度 ⇒ 同轮所有行看到同一份速度），
    ///   已改成逐行 flush 的**真 Gauss–Seidel**（`Solver::flush_row_bodies`）。
    ///
    /// **判据补强**：接触法向行是**单边**的（`lower = 0`、`upper = +inf`，
    /// 见 [`ConstraintRow::contact_normal`]），而**关节行是双边的**
    /// （`lower = -inf`、`upper = +inf`）。加上这一条 ⇒ 关节行**永远**不会被
    /// 误判成接触法向行，接触组的识别口径保持不变（接触法向行本来就满足
    /// `lower = 0` / `upper = +inf`）⇒ **不改变任何接触场景的既有数值**。
    ///
    /// 接收 `&mut [ConstraintRow]` 而不是 `&mut Island`：摩擦 box 是
    /// 「行集」层面的概念，不该跟 `Island` 这个容器绑死 —— 拆出
    /// [`Solver::solve_rows`] 后调用方传进来的就是一个行切片。
    fn sync_friction_bounds(&self, rows: &mut [ConstraintRow]) {
        let cfg_fric = &self.cfg.friction;
        let mut i = 0;
        while i + 2 < rows.len() {
            // **只认「接触法向行」**：单边（`lower = 0` / `upper = +inf`）是接触
            // 法向行的专属形状 —— 关节行一律双边（`lower = -inf` / `upper = +inf`）。
            let is_contact_normal = rows[i].lower == 0.0 && rows[i].upper == f32::INFINITY;
            let normal_has_bias = rows[i].bias.abs() > f32::EPSILON;
            let t1_zero_bias = rows[i + 1].bias.abs() <= f32::EPSILON;
            let t2_zero_bias = rows[i + 2].bias.abs() <= f32::EPSILON;
            if is_contact_normal && normal_has_bias && t1_zero_bias && t2_zero_bias {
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

        // ── 惰性行短路（`KNOWN_GAPS` #2）──────────────────────────────────
        //
        // 一行的两端都「不活跃」（静态或已入睡）时，这一行无事可做：不求解、
        // 不动 `lambda`、不动 scratch。
        //
        // ## 为什么必须有这一步
        //
        // [`Solver::flush_scratch`] 对静态 / 睡眠成员**只清零、不施加**冲量。
        // 于是这类行的两个 body 在整轮 `iterations` 里速度**冻结** ⇒ `jv` 恒定
        // ⇒ `delta_lambda = -inv_k * (jv + row.bias)` 每轮**逐位相同**，而
        // `solve_row` 每轮都把它加进 `row.lambda`。`lambda` 因此每子步被推高
        // `iterations × |residual| / k`，**线性无界**。
        //
        // 行切片跨 `solve` 调用持久（= 本仓的 warm-start 载体），所以这个增长
        // 会**逐帧复合**。实测静止方块（1 kg，压在静态地面上，`dt = 1/60`、
        // `iterations = 12`）每帧固定 +1.88，120 帧后 `lambda` 达 **222.59**，
        // 而真实支撑冲量约 `m·g·h = 0.16` —— 约 **1360×**。这些冲量永远不会被
        // 施加（flush 不给睡眠体施加、integrate 也跳过它），但它一旦在某处
        // 被读作 warm-start 初值就会作为虚假冲量释放。
        //
        // ## 为什么判据是「两端都不活跃」而不是「有端睡眠」
        //
        // 睡眠体压**活跃**体（例如被踢的球撞上睡着的方块）时这一行**必须**求解：
        // 活跃侧要感受反作用，冲量要进活跃侧的 scratch。`flush_scratch` 只丢弃
        // 睡眠侧那一份，不影响活跃侧 —— 与短路判据一致。
        //
        // ## 为什么两个都静态的行不走这里
        //
        // 那样的行 `effective_mass == 0`，下面会返回
        // [`SolverError::DegenerateJacobian`]。短路判据必须把它放过去，否则会把
        // 一个真实错误悄悄吞成成功。
        //
        // ## 放在两个 body 查表**之后**
        //
        // 失效句柄仍要照常报 [`SolverError::BodyNotFound`]（`row_error_aborts_before_...`
        // 钉着这条），不能被短路当成「不活跃」吞掉。
        let a_dormant = a.is_static() || a.sleep == SleepState::Sleeping;
        let b_dormant = b.is_static() || b.sleep == SleepState::Sleeping;
        if a_dormant && b_dormant && !(a.is_static() && b.is_static()) {
            // `lambda` 冻结在当前值（即 warm-start 带来的上一子步冲量），而不是清零：
            // 唤醒之后那才是这次求解该用的初值。
            return Ok(());
        }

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

    /// 施加阻尼：按指数近似 `1 / (1 + k * dt)` 衰减线速度与角速度。
    ///
    /// `k` 取自每个 body 自己的 [`RigidBody::damping_linear`] /
    /// [`RigidBody::damping_angular`]（单位 `1/s`）。
    ///
    /// ## 与仓库其余两条阻尼路径是**同一套语义**
    ///
    /// `gvpe-dynamics` 的 `apply_damping` 与 `gvpe-ffi` 的
    /// `GVPE_STEP_FLAG_APPLY_DAMPING` 都用 `v *= 1 / (1 + k * dt)` 这个指数
    /// 近似。本方法沿用**同一公式** ⇒ 三条路径对同一个 `k` 给出的结果一致。
    ///
    /// ## 为什么必须**在约束求解之前**调用
    ///
    /// 阻尼是**速度级**的衰减，而约束求解器是在**当前速度**上算冲量的。若把
    /// 阻尼放在求解**之后**，两端阻尼系数不同的关节体会在子步结束时留下残余
    /// 相对速度（约束被阻尼破坏），要到下一子步才被补回来；放在求解**之前**，
    /// 求解器看到的就是**阻尼后**的速度 ⇒ 子步结束时约束仍被满足。
    ///
    /// `gvpe-runtime` 的 `World::substep` 因此在 `apply_gravity` 之后、
    /// `build_rows` 之前调本方法；[`Solver::solve`] 同样在 `solve_rows` 之前
    /// 调它 ⇒ 「整份行序一次」与「按岛 fan-out」两条路径的阻尼行为一致。
    ///
    /// ## 零阻尼是**逐位 no-op**
    ///
    /// `k == 0.0` 时本方法**一个字节都不碰**（连乘法都不做）⇒ 既有全部数值
    /// —— 包括 234 个逐位黄金常量 —— **不变**。这是「默认无阻尼」这条设计的
    /// 全部依据。
    ///
    /// ## 跳过谁
    ///
    /// - **静态体**：`inv_mass == 0`，速度恒为 0，阻尼无意义。
    /// - **入睡体**：`sleep == Sleeping` 的 body 在 [`Solver::integrate`] 里
    ///   本就不被积分（位置 / 速度不变）⇒ 在这里改它的速度只会造出一个
    ///   「无人积分、却被改写」的状态。
    ///
    /// `dt` 取自 [`Solver::cfg`] 的 `dt`（由 [`Solver::set_dt`] 设置）；
    /// `dt <= 0.0` 时本方法是 no-op。
    pub fn apply_damping(&self, bodies: &mut BodySlab) {
        let dt = self.cfg.dt;
        if dt <= 0.0 {
            return;
        }
        for body in bodies.iter_mut() {
            if body.is_static() || body.sleep == SleepState::Sleeping {
                continue;
            }
            let k = body.damping_linear;
            if k > 0.0 {
                let decay = 1.0 / k.mul_add(dt, 1.0);
                body.lin_vel = body.lin_vel * decay;
            }
            let ka = body.damping_angular;
            if ka > 0.0 {
                let decay = 1.0 / ka.mul_add(dt, 1.0);
                body.ang_vel = body.ang_vel * decay;
            }
        }
    }

    /// 整世界阶段：积分活跃 body（应用 scratch 冲量 + `accumulated_force`），
    /// 然后 tick sleeping。**两者各只应调用一次。**
    ///
    /// ## 为什么把 `integrate` + `tick_sleep` 捆成一个 `pub` 方法
    ///
    /// 这两段都是**整世界**语义，与行集无关：按岛逐个调用会让每个 body 被
    /// 积分 N 次，而 `accumulated_force` 的无条件清零会在**第一次** `integrate`
    /// 就把本子步的外力吃掉，后面 N-1 次无外力可施。所以它们**不能**下沉进
    /// [`Solver::solve_rows`]。
    ///
    /// 捆成一个方法而不是各自 `pub`，是为了让"只能整体调一次"这件事在
    /// **类型上**更明显：外部能看到的最小整世界单元就是"积分 + sleep"，
    /// 调用方无法只调其中一半。`Solver::solve` 自身也走这个入口，因此三段结构
    /// 只有**一处**实现。
    ///
    /// # Panics
    ///
    /// 无。本方法不索引任何可能越界的下标之外的东西（与 `integrate` /
    /// `tick_sleep` 一样：scratch 越界由 `idx < lin.len()` 守卫）。
    pub fn integrate_and_sleep(&self, bodies: &mut BodySlab) {
        // 积分活跃 body（应用 scratch + accumulated force）。
        self.integrate(bodies);
        // sleep tick。
        self.tick_sleep(bodies);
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

// ───────── 成员集收窄（`flush_scratch`）的白盒单元测试 ─────────
//
// 这些测试要直接调私有方法、直接读私有 scratch 字段，因此必须住在 `solver`
// 模块**内部** —— `src/tests.rs` 是 `solver` 的兄弟模块，够不着这些私有项。
// 黑盒侧的对应锚点在 `tests/golden_split_regression.rs`。

#[cfg(test)]
mod flush_scope_tests {
    use super::*;

    /// 负零：IEEE 754 规定 `-0.0 + 0.0 == +0.0`（这与 `==` 判等是两回事）。
    const NEG_ZERO: f32 = -0.0;
    /// 负零的位模式。
    const NEG_ZERO_BITS: u32 = 0x8000_0000;
    /// 正零的位模式。
    const POS_ZERO_BITS: u32 = 0x0000_0000;
    /// 竖直向上的接触法向。
    const UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);

    /// `iterations = 1` 的求解器。
    ///
    /// 一次扫描 = 「flush（上一次的结果）+ 解所有行」，因此
    /// `solve_rows` 返回时 scratch 里留下的正是**这次**解出的冲量 ——
    /// 「累积冲量能不能活过下一次 flush」可以直接从字段上看出来。
    fn one_sweep_solver() -> Solver {
        Solver::new(SolverConfig {
            iterations: 1,
            ..SolverConfig::default()
        })
    }

    /// 穿透 0.5 m、带 Baumgarte 的接触行（取值沿用 `src/tests.rs` 同款）。
    fn penetrating_contact(a: BodyHandle, b: BodyHandle, dt: f32) -> ConstraintRow {
        ConstraintRow::contact_normal(a, b, UP, Vec3::ZERO, Vec3::ZERO, -0.2 * 0.5 / dt)
    }

    /// 一次 flush 只清「行成员」的槽位：别岛累积的冲量必须活下来。
    ///
    /// 这是本批次的交付点。旧实现收尾是 `scratch_lin.fill(Vec3::ZERO)`，
    /// 岛 B 的**第一次** flush 就会抹掉岛 A 的全部累积冲量，而 A 的行可能
    /// 还没解完 —— 那份冲量就此丢失。所以「`solve_rows` 按岛逐个调用」在旧
    /// 实现下是破坏性的。
    #[test]
    fn flush_scratch_keeps_scratch_of_bodies_outside_the_row_set() {
        let mut solver = one_sweep_solver();
        let dt = solver.config().dt;
        let mut bodies = BodySlab::new();
        let (h_ground, _) = bodies.insert_static().unwrap();
        let (h_a, slot_a) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
        let (h_b, slot_b) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
        let (slot_a, slot_b) = (slot_a as usize, slot_b as usize);

        let mut rows_a = vec![penetrating_contact(h_ground, h_a, dt)];
        let mut rows_b = vec![penetrating_contact(h_ground, h_b, dt)];

        solver.resize_scratch(&bodies);

        // 岛 A 解一轮：冲量留在 A 的槽位里。
        solver.solve_rows(&mut rows_a, &mut bodies).unwrap();
        let a_after_its_own_sweep = solver.scratch_lin[slot_a];
        assert_ne!(
            a_after_its_own_sweep.y.to_bits(),
            POS_ZERO_BITS,
            "前提失效：岛 A 必须真的累积了法向冲量，否则本测试区分不出两种清零范围"
        );

        // 岛 B 解一轮：它的 flush 只许碰 GROUND 与 B。
        solver.solve_rows(&mut rows_b, &mut bodies).unwrap();

        let a_after_b = solver.scratch_lin[slot_a];
        assert_eq!(
            a_after_b.y.to_bits(),
            a_after_its_own_sweep.y.to_bits(),
            "岛 B 的 flush 抹掉了岛 A 的累积冲量（实测 {}，期望保持 {}）—— \
             按岛逐个调用 solve_rows 仍是破坏性的",
            a_after_b.y,
            a_after_its_own_sweep.y
        );
        assert_ne!(
            solver.scratch_lin[slot_b].y.to_bits(),
            POS_ZERO_BITS,
            "前提失效：岛 B 必须也累积了法向冲量"
        );

        // 整世界阶段：两岛的冲量都得被施加（数据没在 flush 里被丢掉）。
        solver.integrate(&mut bodies);
        assert!(
            bodies.get(h_a).unwrap().lin_vel.y > 0.0,
            "岛 A 的冲量必须活到 integrate，实测 v_y={}",
            bodies.get(h_a).unwrap().lin_vel.y
        );
        assert!(
            bodies.get(h_b).unwrap().lin_vel.y > 0.0,
            "岛 B 的冲量必须活到 integrate，实测 v_y={}",
            bodies.get(h_b).unwrap().lin_vel.y
        );
    }

    /// 去重：同一 body 出现在很多行里，一次 flush 只施加**一次**冲量。
    ///
    /// 每组接触就是 `normal` / `t1` / `t2` 三行，多组接触还会共享 body，
    /// 所以「同一 body 出现 N 次」是常态。不去重就会把冲量施加 N 次 ——
    /// 表现为「冲量随行数线性放大」的静默错误，比漏刷更难定位。
    #[test]
    fn member_set_is_deduplicated_so_impulse_is_applied_once() {
        let mut solver = one_sweep_solver();
        let dt = solver.config().dt;
        let mut bodies = BodySlab::new();
        let (h_ground, slot_ground) = bodies.insert_static().unwrap();
        let (h_dyn, slot_dyn) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
        let (slot_ground, slot_dyn) = (slot_ground as usize, slot_dyn as usize);

        // 同一个 body 对出现 4 次。
        let rows: Vec<ConstraintRow> = (0..4)
            .map(|_| penetrating_contact(h_ground, h_dyn, dt))
            .collect();

        solver.resize_scratch(&bodies);
        let impulse = Vec3::new(0.0, 1.0, 0.0);
        solver.scratch_lin[slot_dyn] = impulse;
        solver.scratch_ang[slot_dyn] = Vec3::new(0.0, 0.0, 1.0);
        solver.scratch_lin[slot_ground] = impulse;

        solver.flush_scratch(&mut bodies, &rows);

        // 恰好一次：`inv_mass = 1`，所以 v_y 正好是 1.0；施加 4 次会是 4.0。
        assert_eq!(
            bodies.get(h_dyn).unwrap().lin_vel.y.to_bits(),
            1.0f32.to_bits(),
            "动态体必须被恰好施加一次冲量，实测 v_y={}（施加多次会线性放大）",
            bodies.get(h_dyn).unwrap().lin_vel.y
        );
        assert_eq!(
            bodies.get(h_dyn).unwrap().ang_vel.z.to_bits(),
            1.0f32.to_bits(),
            "角冲量同样必须被恰好施加一次"
        );
        // 静态体不施加，但它的槽位被写过，仍属「用掉的槽位」→ 必须清零。
        assert_eq!(
            solver.scratch_lin[slot_ground].y.to_bits(),
            POS_ZERO_BITS,
            "静态体槽位必须被清零"
        );
        assert_eq!(
            solver.scratch_lin[slot_dyn].y.to_bits(),
            POS_ZERO_BITS,
            "动态体槽位必须被清零"
        );
    }

    /// 静态体 / 睡眠体：不施加冲量，但它们的槽位仍必须清零。
    ///
    /// 「清零」与「施加」是两件事：`solve_row` 照样往静态体 / 睡眠体的槽位
    /// 累加（雅可比的两半都算），所以若把清零跟 `continue` 绑在一起，这些
    /// 槽位会跨 `iterations` 越滚越大，直到该体被唤醒时一次性施加一大坨 ——
    /// 与 `sleeping_body_accumulated_force_stays_bit_zero_...` 守着的历史 bug
    /// 同构。
    #[test]
    fn flush_scratch_zeroes_static_and_sleeping_member_slots_without_applying() {
        let mut solver = one_sweep_solver();
        let dt = solver.config().dt;
        let mut bodies = BodySlab::new();
        let (h_ground, slot_ground) = bodies.insert_static().unwrap();
        let (h_sleeper, slot_sleeper) = bodies.insert_dynamic(2.0, [2.0; 3]).unwrap();
        let (slot_ground, slot_sleeper) = (slot_ground as usize, slot_sleeper as usize);
        bodies.get_mut(h_sleeper).unwrap().sleep = SleepState::Sleeping;

        let rows = [penetrating_contact(h_ground, h_sleeper, dt)];
        solver.resize_scratch(&bodies);

        let impulse = Vec3::new(0.0, 5.0, 0.0);
        solver.scratch_lin[slot_ground] = impulse;
        solver.scratch_ang[slot_ground] = impulse;
        solver.scratch_lin[slot_sleeper] = impulse;
        solver.scratch_ang[slot_sleeper] = impulse;

        solver.flush_scratch(&mut bodies, &rows);

        // 速度一个 bit 都没动。
        let ground = bodies.get(h_ground).unwrap();
        assert_eq!(
            ground.lin_vel.y.to_bits(),
            POS_ZERO_BITS,
            "静态体速度不得被 flush 改动"
        );
        assert_eq!(
            ground.ang_vel.z.to_bits(),
            POS_ZERO_BITS,
            "静态体角速度不得被 flush 改动"
        );
        let sleeper = bodies.get(h_sleeper).unwrap();
        assert_eq!(
            sleeper.lin_vel.y.to_bits(),
            POS_ZERO_BITS,
            "睡眠体速度不得被 flush 改动"
        );
        assert_eq!(
            sleeper.ang_vel.z.to_bits(),
            POS_ZERO_BITS,
            "睡眠体角速度不得被 flush 改动"
        );

        // 但两个槽位都必须已清零。
        for (label, slot) in [("静态体", slot_ground), ("睡眠体", slot_sleeper)] {
            assert_eq!(
                solver.scratch_lin[slot].y.to_bits(),
                POS_ZERO_BITS,
                "{label} 的线冲量槽位必须清零，实测 {}",
                solver.scratch_lin[slot].y
            );
            assert_eq!(
                solver.scratch_ang[slot].z.to_bits(),
                POS_ZERO_BITS,
                "{label} 的角冲量槽位必须清零，实测 {}",
                solver.scratch_ang[slot].z
            );
        }
    }

    /// 无行 body 的 `-0.0` 速度分量：收窄后**原样保留**。
    ///
    /// 旧实现遍历整片 slab，于是这种 body 也会执行
    /// `lin_vel + ZERO * inv_mass`；而 IEEE 754 规定 `-0.0 + 0.0 == +0.0`，
    /// 所以旧实现会把它的 `-0.0` 分量悄悄翻成**正**零。收窄到行成员之后
    /// 这条加法不再发生，`-0.0` 原样留下。
    ///
    /// 这条差异在 `Solver::solve` 的输出上被 `Solver::integrate` 掩盖
    /// （它对每个清醒动态体再做一次逐位相同的加法），但它在本方法这一层是
    /// 真实存在的位差，必须被钉住 —— 否则日后有人把
    /// `integrate` 里的加法「顺手优化」掉，差异就会浮出水面。
    #[test]
    fn flush_scratch_leaves_row_less_body_bit_untouched_including_negative_zero() {
        let mut solver = one_sweep_solver();
        let dt = solver.config().dt;
        let mut bodies = BodySlab::new();
        let (h_ground, _) = bodies.insert_static().unwrap();
        let (h_member, slot_member) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
        let (h_rowless, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
        let slot_member = slot_member as usize;

        bodies.get_mut(h_rowless).unwrap().lin_vel = Vec3::new(NEG_ZERO, NEG_ZERO, NEG_ZERO);
        bodies.get_mut(h_rowless).unwrap().ang_vel = Vec3::new(NEG_ZERO, NEG_ZERO, NEG_ZERO);

        // 行集只认 GROUND 与 h_member；h_rowless 不出现在任何一行里。
        let rows = [penetrating_contact(h_ground, h_member, dt)];
        solver.resize_scratch(&bodies);
        solver.scratch_lin[slot_member] = Vec3::new(0.0, 2.0, 0.0);
        solver.scratch_ang[slot_member] = Vec3::new(0.0, 0.0, 3.0);

        solver.flush_scratch(&mut bodies, &rows);

        // 先证明本测试不是空跑：行成员确实被施加了冲量。
        assert_eq!(
            bodies.get(h_member).unwrap().lin_vel.y.to_bits(),
            2.0f32.to_bits(),
            "行成员必须被施加冲量"
        );
        assert_eq!(
            bodies.get(h_member).unwrap().ang_vel.z.to_bits(),
            3.0f32.to_bits(),
            "行成员的角冲量必须被施加"
        );

        // 无行 body：六个分量逐位保持 `-0.0`。
        let rowless = bodies.get(h_rowless).unwrap();
        for (axis, c) in [
            ('x', rowless.lin_vel.x),
            ('y', rowless.lin_vel.y),
            ('z', rowless.lin_vel.z),
            ('x', rowless.ang_vel.x),
            ('y', rowless.ang_vel.y),
            ('z', rowless.ang_vel.z),
        ] {
            assert_eq!(
                c.to_bits(),
                NEG_ZERO_BITS,
                "无行 body 的速度分量 {axis} 必须逐位保持 -0.0（{NEG_ZERO_BITS:#010x}），\
                 实测 {:#010x} —— 被谁翻成正零了？",
                c.to_bits()
            );
        }

        // 差异的机制：旧实现（整片遍历）执行的是 `lin_vel + dlin * inv_mass`。
        // 拆成两步分别断言，让「零冲量乘质量倒数」与「负零加正零」两件事
        // 各自可读（也顺手避开 `clippy::suboptimal_flops` 对嵌套乘加的建议 ——
        // 这里要断言的正是**没有**发生 FMA 重排的那一步）。
        let scaled = Vec3::ZERO.x * 1.0f32;
        assert_eq!(scaled.to_bits(), POS_ZERO_BITS, "零冲量乘质量倒数仍是正零");
        assert_eq!(
            (NEG_ZERO + scaled).to_bits(),
            POS_ZERO_BITS,
            "IEEE 754: -0.0 + 0.0 == +0.0 —— 这就是旧实现会翻转符号的那一步"
        );
    }

    /// **行内必须是 Gauss–Seidel，不是块 Jacobi** —— 后一行必须看到前一行
    /// 已经施加的冲量。
    ///
    /// ## 场景（构造得能把两种形态的差别放大到「一眼可分」）
    ///
    /// 静态地面 + 1 个动态体（质量 1），**两行**都作用在同一对体上、都沿
    /// 世界 Y 轴、都带 `bias = -1.0`。两行都改成**双边**（`lower = -inf` /
    /// `upper = +inf`），避免接触组识别与摩擦界干扰本测试。
    ///
    /// 本对的 effective mass `k = 1`（地面 `inv_mass = 0`、动态体 `inv_mass = 1`、
    /// 力臂为 0 ⇒ 无角项），故每行的 SI 步是 `delta = -(jv + bias)`。
    ///
    /// | 形态 | 第 1 行 | 第 2 行 | 末速 `v_y` |
    /// |---|---|---|---|
    /// | **块 Jacobi**（冲量当轮不改速度） | `jv = 0` ⇒ `delta = +1` | `jv` 仍是 `0` ⇒ `delta = +1` | **2.0** |
    /// | **Gauss–Seidel**（逐行 flush） | `jv = 0` ⇒ `delta = +1`，**立刻生效** `v_y = 1` | `jv = 1` ⇒ `delta = -(1 - 1) = 0` | **1.0** |
    ///
    /// ## 为什么这条是「求解器形态」的最小可证形式
    ///
    /// `gvpe-runtime` `KNOWN_GAPS` #14「多关节链（3+ 体）失稳」的根因就是行内
    /// 块 Jacobi：链上「中间体被两组关节行耦合」，同一轮里所有行看到同一份
    /// 速度 ⇒ 各自的修正互相打架 ⇒ 振荡发散（实测第 21 帧发散、单帧能量注入
    /// +15.75 J）。本测试**不依赖链场景**就能把形态钉死，因此它是更早、
    /// 更便宜的一道闸门。
    ///
    /// **变异对照**：删掉 `solve_rows` 行内循环里的 `flush_row_bodies` 调用
    /// ⇒ 本测试实测 `v_y = 2.0` ⇒ **变红**。
    #[test]
    fn later_row_sees_impulse_applied_by_earlier_row() {
        let mut solver = one_sweep_solver();
        let mut bodies = BodySlab::new();
        let (h_ground, _) = bodies.insert_static().unwrap();
        let (h_dyn, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();

        // 两条同轴、同 bias 的双边行（bias = -1.0 ⇒ 把动态体往上推）。
        let mut rows: Vec<ConstraintRow> = (0..2)
            .map(|_| {
                let mut row = ConstraintRow::contact_normal(
                    h_ground,
                    h_dyn,
                    UP,
                    Vec3::ZERO,
                    Vec3::ZERO,
                    -1.0,
                );
                row.lower = f32::NEG_INFINITY;
                row.upper = f32::INFINITY;
                row
            })
            .collect();

        solver.resize_scratch(&bodies);
        solver.solve_rows(&mut rows, &mut bodies).unwrap();
        solver.integrate(&mut bodies);

        let v_y = bodies.get(h_dyn).unwrap().lin_vel.y;
        assert_eq!(
            v_y.to_bits(),
            1.0f32.to_bits(),
            "行内必须是 Gauss–Seidel：第 2 行必须看到第 1 行已施加的冲量，\
             实测 v_y = {v_y}（块 Jacobi 会给 2.0 —— 两行各自按同一份 jv = 0 \
             求修正，冲量翻倍）"
        );
    }
}

// ============================================================================
// `sync_friction_bounds` 的「接触组识别」（2026-12-22）
// ============================================================================

/// 这组测试要直接调私有的 `sync_friction_bounds` 并直接读行的 `lower` / `upper`，
/// 因此必须住在 `solver` 模块**内部**（`src/tests.rs` 是兄弟模块，够不着）。
///
/// 黑盒侧的对应锚点在 `crates/gvpe-runtime/tests/hinge_joint.rs`
/// （铰链面外锁定）与 `crates/gvpe-runtime/tests/l1_scenarios.rs`（§2.4 摆）。
#[cfg(test)]
mod friction_group_tests {
    use super::*;

    /// 关节行：**双边**（`lower = -inf` / `upper = +inf`）。
    ///
    /// 这是 `gvpe-constraint` 里全部关节行（点行 / 距离行 / 角行）的形状。
    fn joint_row(a: BodyHandle, b: BodyHandle, bias: f32) -> ConstraintRow {
        let mut row = ConstraintRow::contact_normal(a, b, Vec3::Z, Vec3::ZERO, Vec3::ZERO, bias);
        row.lower = f32::NEG_INFINITY;
        row.upper = f32::INFINITY;
        row
    }

    /// 接触法向行：**单边**（`lower = 0` / `upper = +inf`）。
    fn contact_normal_row(a: BodyHandle, b: BodyHandle, bias: f32, lambda: f32) -> ConstraintRow {
        let mut row = ConstraintRow::contact_normal(a, b, Vec3::Z, Vec3::ZERO, Vec3::ZERO, bias);
        row.lambda = lambda;
        row
    }

    /// 关节行**永远**不得被当成「接触法向行 + 两条摩擦行」。
    ///
    /// 铰链的行序是 `[点行 X, 点行 Y, 点行 Z, 角行 u, 角行 v]`，而**角行的
    /// `bias` 恒为 `0`**（角行只锁角速度、不修正角位置误差）。旧判据只看
    /// bias ⇒ 扫描到「点行 Z（`bias != 0`）」时把后面两条角行认成摩擦行，
    /// 刷上 `±μ·|λ|` 的边界 ⇒ **铰链的面外角约束从双边被改成单边且量级只有
    /// 摩擦** ⇒ 铰链锁不住面外（它存在的全部意义都没了）。
    #[test]
    // 逐位比较是确定性契约：这里断言的就是「行边界**精确**是 ±inf」——
    // 相等性本身就是契约（被刷成摩擦界就意味着它不再是 ±inf），不是数值近似。
    #[allow(clippy::float_cmp)]
    fn joint_rows_are_never_treated_as_a_contact_group() {
        let solver = Solver::new(SolverConfig::default());
        let a = BodyHandle::new(0, 0);
        let b = BodyHandle::new(1, 0);
        // 行序模拟铰链的尾巴：`[点行 Z(有位置误差), 角行 u, 角行 v]`。
        let mut rows = vec![
            joint_row(a, b, 1.0),
            joint_row(a, b, 0.0),
            joint_row(a, b, 0.0),
        ];
        rows[0].lambda = 0.25;

        solver.sync_friction_bounds(&mut rows);

        for (i, row) in rows.iter().enumerate().skip(1) {
            assert_eq!(
                row.lower,
                f32::NEG_INFINITY,
                "关节行 {i} 的下界必须保持双边（-inf），实测 {} —— 它被误判成摩擦行了？",
                row.lower
            );
            assert_eq!(
                row.upper,
                f32::INFINITY,
                "关节行 {i} 的上界必须保持双边（+inf），实测 {} —— 它被误判成摩擦行了？",
                row.upper
            );
        }
    }

    /// 正向对照：**真正的接触组仍要刷上摩擦界**（修法不得改掉既有接触行为）。
    #[test]
    fn contact_group_still_gets_friction_bounds() {
        let mu = 0.5;
        let solver = Solver::new(SolverConfig {
            friction: FrictionConfig { mu },
            ..SolverConfig::default()
        });
        let a = BodyHandle::new(0, 0);
        let b = BodyHandle::new(1, 0);
        let mut rows = vec![
            contact_normal_row(a, b, 1.0, 0.4),
            joint_row(a, b, 0.0),
            joint_row(a, b, 0.0),
        ];
        // 把后两行改成「摩擦行的初始形状」（有限边界），让断言只反映
        // 「是否被刷上 ±μ·|λ|」这一个变量。
        rows[1].lower = 0.0;
        rows[1].upper = 0.0;
        rows[2].lower = 0.0;
        rows[2].upper = 0.0;

        solver.sync_friction_bounds(&mut rows);

        let expect = mu * 0.4;
        for (i, row) in rows.iter().enumerate().skip(1) {
            assert!(
                (row.lower + expect).abs() < 1.0e-6 && (row.upper - expect).abs() < 1.0e-6,
                "摩擦行 {i} 应被刷上 ±μ·|λ| = ±{expect}，实测 [{}, {}]",
                row.lower,
                row.upper
            );
        }
    }

    /// **零穿透的承载接触拿不到摩擦边界** —— 特征化测试（characterization）。
    ///
    /// ## 机制
    ///
    /// [`Solver::sync_friction_bounds`] 的接触组识别口径是「接触法向行
    /// **且** `|bias| > EPSILON` **且** 后两行 `bias == 0`」。而接触法向行的
    /// `bias` 来自 `-bias_beta · penetration / dt` ⇒ **零穿透 ⇒ `bias == 0`**
    /// ⇒ **该接触组不被识别** ⇒ 两条摩擦行保持
    /// [`crate::friction::build_friction_rows`] 给的**零宽度**边界
    /// （`lower = upper = 0`）⇒ **摩擦冲量恒为 0** ⇒ 该接触**完全没有摩擦**。
    ///
    /// ## 为什么它是**独立的**真缺陷
    ///
    /// **承载着的接触也可能零穿透**(法向 λ 不为 0、但 `penetration` 恰为 0)
    /// ⇒ 那时摩擦本该生效、却不生效。实测(2026-12-25,`33` §9.10.9):在
    /// `33` §2.3 的 500 球球堆上临时去掉这条判据 ⇒ 读数会变(`Σ|v|²` 第 300 帧
    /// 35.9126 → 35.9218)但 `friction_mu` 仍**逐位无影响** ⇒ 摩擦失效
    /// **不是**球堆不收敛的唯一原因,却是一条**独立的**真缺陷
    /// (登记为 `gvpe-solver` `KNOWN_GAPS` #4)。
    ///
    /// ## 本条钉住**当前行为**
    ///
    /// 它是**特征化测试**(`#[ignore]`):修好之后本条会**变红** ⇒ 那时按仓内
    /// 先例把它**翻转**成守护测试并改名。
    ///
    /// **2026-12-25 追认（批次 K）**：本条钉的**代码事实**（零穿透 ⇒ 接触组不被识别 ⇒
    /// 摩擦行零宽度）**仍然成立**，但它所依赖的**前提**（「**承载着的**接触也可能零穿透」）
    /// **已被实测证伪** —— 静止球稳态穿透 **8.3240867e-4 m**（识别阈值 **2.484e-9 m**）；
    /// `33` §2.3 的 500 球堆 300 帧 × 4 子步累计 **636513** 个接触点、**漏判 0 个**、
    /// 穿透**精确为 0** 的 **0** 个；`bias_beta ∈ {0.0, 0.05, 0.2}` 三档各 80 个接触点
    /// 每档只**漏判 1 个**，且那 1 个是**接触刚创建、λ 尚未累积**的瞬态 ⇒ 无害。
    /// ⇒ `gvpe-solver` `KNOWN_GAPS` **#4** 已按「**前提被证伪**」**关闭**。
    /// ⇒ 本条因此从「钉一个用户可见缺陷」变成「钉一个**潜伏机制**」：它一旦变红，
    /// 说明有人改了接触组的识别口径（那是**好**事），应按仓内先例翻转成守护测试并改名。
    #[test]
    #[ignore = "钉住「零穿透的接触组拿不到摩擦边界」这一当前事实；理想行为见 gvpe-solver KNOWN_GAPS #4"]
    // 逐位比较是确定性契约：这里断言的就是「边界**精确**是 0」——
    // 被刷上摩擦界就意味着它不再是 0，不是数值近似。
    #[allow(clippy::float_cmp)]
    fn zero_penetration_contact_groups_get_no_friction_bounds() {
        let mu = 0.5;
        let solver = Solver::new(SolverConfig {
            friction: FrictionConfig { mu },
            ..SolverConfig::default()
        });
        let a = BodyHandle::new(0, 0);
        let b = BodyHandle::new(1, 0);
        // 法向行：**零穿透** ⇒ bias == 0,但**承载着**(λ_n = 0.4 > 0)。
        let mut rows = vec![
            contact_normal_row(a, b, 0.0, 0.4),
            joint_row(a, b, 0.0),
            joint_row(a, b, 0.0),
        ];
        rows[1].lower = 0.0;
        rows[1].upper = 0.0;
        rows[2].lower = 0.0;
        rows[2].upper = 0.0;

        solver.sync_friction_bounds(&mut rows);

        // 当前行为:零穿透 ⇒ 不被识别 ⇒ 摩擦行仍是**零宽度**(摩擦冲量恒为 0)。
        // 注意 `λ_n = 0.4` 是**承载着的** ⇒ 摩擦本该拿到 ±μ·|λ_n| = ±0.2。
        for (i, row) in rows.iter().enumerate().skip(1) {
            assert_eq!(
                row.lower, 0.0,
                "摩擦行 {i} 的下界当前应当仍是 0（零穿透接触组不被识别），实测 {}",
                row.lower
            );
            assert_eq!(
                row.upper, 0.0,
                "摩擦行 {i} 的上界当前应当仍是 0（零穿透接触组不被识别），实测 {}",
                row.upper
            );
        }
    }
}

/// 阻尼阶段的白盒测试（`KNOWN_GAPS` #13 的能力面）。
///
/// 钉住三件事：**语义**（衰减因子是 `1/(1+k·dt)`）、**零阻尼逐位 no-op**
/// （「默认无阻尼 ⇒ 既有数值不变」这条设计的全部依据）、**跳过谁**
/// （静态体 / 入睡体）。
#[cfg(test)]
mod damping_tests {
    use super::*;

    /// `dt` 显式给定的求解器（`dt` 是阻尼公式里唯一的因子）。
    fn solver_with_dt(dt: f32) -> Solver {
        let mut solver = Solver::new(SolverConfig::default());
        solver.set_dt(dt);
        solver
    }

    /// 造一个动体并写死初速度 / 初角速度。
    fn dynamic_with_velocity(bodies: &mut BodySlab, v: Vec3, w: Vec3) -> BodyHandle {
        let (h, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
        let body = bodies.get_mut(h).unwrap();
        body.lin_vel = v;
        body.ang_vel = w;
        h
    }

    /// 阻尼按指数近似 `1 / (1 + k * dt)` 衰减线速度与角速度。
    ///
    /// 断言用的是**独立写出来的闭式** `v0 / (1 + k * dt)`（不是把实现抄一遍）
    /// ⇒ 它钉的是**语义**，不是「实现恰好等于自己」。
    ///
    /// **为什么显式 `allow(clippy::suboptimal_flops)`**:clippy 会把
    /// `1.0 + 0.5 * DT` 判成「该用 `mul_add`」—— 而实现用的**正是**
    /// `k.mul_add(dt, 1.0)`。若照 clippy 的建议改写,这条断言就变成
    /// **「实现等于它自己」** ⇒ 钉不到任何东西。**闭式必须与实现写法不同**,
    /// 这正是本测试的意义所在。
    #[test]
    #[allow(clippy::suboptimal_flops)]
    fn apply_damping_decays_linear_and_angular_velocity() {
        const DT: f32 = 1.0 / 60.0;
        let solver = solver_with_dt(DT);
        let mut bodies = BodySlab::new();
        let h = dynamic_with_velocity(
            &mut bodies,
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::new(0.0, 4.0, 0.0),
        );
        bodies.get_mut(h).unwrap().set_damping(0.5, 2.0);

        solver.apply_damping(&mut bodies);

        let body = bodies.get(h).unwrap();
        let expect_v = 10.0 / (1.0 + 0.5 * DT);
        let expect_w = 4.0 / (1.0 + 2.0 * DT);
        assert!(
            (body.lin_vel.x - expect_v).abs() <= 1.0e-6 * expect_v,
            "线性阻尼衰减不对：实测 {}，期望 {}",
            body.lin_vel.x,
            expect_v
        );
        assert!(
            (body.ang_vel.y - expect_w).abs() <= 1.0e-6 * expect_w,
            "角阻尼衰减不对：实测 {}，期望 {}",
            body.ang_vel.y,
            expect_w
        );
        // 阻尼是**各向同性的标量缩放** ⇒ 未参与的分量必须逐位不变。
        assert_eq!(body.lin_vel.y.to_bits(), 0.0f32.to_bits());
        assert_eq!(body.lin_vel.z.to_bits(), 0.0f32.to_bits());
        assert_eq!(body.ang_vel.x.to_bits(), 0.0f32.to_bits());
        assert_eq!(body.ang_vel.z.to_bits(), 0.0f32.to_bits());
    }

    /// 零阻尼是**逐位 no-op** —— 「默认无阻尼 ⇒ 既有数值不变」这条设计的
    /// 全部依据就在这一条断言上。
    #[test]
    fn zero_damping_is_bit_exact_noop() {
        const DT: f32 = 1.0 / 60.0;
        let solver = solver_with_dt(DT);
        let mut bodies = BodySlab::new();
        let h = dynamic_with_velocity(
            &mut bodies,
            Vec3::new(10.0, -3.5, 0.25),
            Vec3::new(0.0, 4.0, -1.5),
        );
        let before = bodies.get(h).unwrap().clone();

        solver.apply_damping(&mut bodies);

        let after = bodies.get(h).unwrap();
        assert_eq!(after.lin_vel.x.to_bits(), before.lin_vel.x.to_bits());
        assert_eq!(after.lin_vel.y.to_bits(), before.lin_vel.y.to_bits());
        assert_eq!(after.lin_vel.z.to_bits(), before.lin_vel.z.to_bits());
        assert_eq!(after.ang_vel.x.to_bits(), before.ang_vel.x.to_bits());
        assert_eq!(after.ang_vel.y.to_bits(), before.ang_vel.y.to_bits());
        assert_eq!(after.ang_vel.z.to_bits(), before.ang_vel.z.to_bits());
    }

    /// 静态体与入睡体**不受阻尼影响**。
    ///
    /// - 静态体：`inv_mass == 0`，速度恒 0（这里人为写一个非零速度，验证它
    ///   **不被**改写）。
    /// - 入睡体：`sleep == Sleeping` 的 body 在 `Solver::integrate` 里本就不被
    ///   积分 ⇒ 在这里改它的速度只会造出一个「无人积分、却被改写」的状态。
    #[test]
    fn static_and_sleeping_bodies_are_skipped() {
        const DT: f32 = 1.0 / 60.0;
        let solver = solver_with_dt(DT);
        let mut bodies = BodySlab::new();
        let (h_static, _) = bodies.insert_static().unwrap();
        let h_sleep = dynamic_with_velocity(&mut bodies, Vec3::new(5.0, 0.0, 0.0), Vec3::ZERO);
        {
            let body = bodies.get_mut(h_static).unwrap();
            body.lin_vel = Vec3::new(7.0, 0.0, 0.0);
            body.set_damping(1.0, 1.0);
        }
        {
            let body = bodies.get_mut(h_sleep).unwrap();
            body.sleep = SleepState::Sleeping;
            body.set_damping(1.0, 1.0);
        }

        solver.apply_damping(&mut bodies);

        assert_eq!(
            bodies.get(h_static).unwrap().lin_vel.x.to_bits(),
            7.0f32.to_bits(),
            "静态体不该被阻尼改写"
        );
        assert_eq!(
            bodies.get(h_sleep).unwrap().lin_vel.x.to_bits(),
            5.0f32.to_bits(),
            "入睡体不该被阻尼改写（它在 integrate 里本就不被积分）"
        );
    }

    /// 负阻尼按「无阻尼」处理（不外推、也不产生负的能量）。
    #[test]
    fn negative_damping_is_treated_as_no_damping() {
        const DT: f32 = 1.0 / 60.0;
        let solver = solver_with_dt(DT);
        let mut bodies = BodySlab::new();
        let h = dynamic_with_velocity(&mut bodies, Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO);
        bodies.get_mut(h).unwrap().set_damping(-1.0, -1.0);

        solver.apply_damping(&mut bodies);

        assert_eq!(
            bodies.get(h).unwrap().lin_vel.x.to_bits(),
            10.0f32.to_bits(),
            "负阻尼系数不该被当成有效阻尼"
        );
    }
}
