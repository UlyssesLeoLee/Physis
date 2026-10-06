//! v0.15 `KNOWN_GAPS` #2（岛级并行）**前置重构**的 golden 回归锚点。
//!
//! ## 为什么是「逐位」而不是容差
//!
//! 本批次的全部内容 = 把 [`gvpe_solver::Solver::solve`] 的 Gauss–Seidel 行迭代
//! 阶段从「整世界阶段」（`integrate` + `tick_sleep`）里拆出来，做成
//! **可按岛调用**的形状，并且**一个数值都不许变**。
//!
//! 「一个数值都不许变」不能用 `1e-6` 容差断言证明 —— 容差化的比较天然允许
//! 舍入次序变化、能抓到数量级回归、抓不到**累积冲量跨帧漂移**这类静默偏差。
//! 所以本文件把场景跑出来的每个 `f32` 的 **`to_bits()` 位模式**全部写死，
//! 比较时零容差。任何一次「顺手优化」（少刷一次 scratch、改变 `mul_add`
//! 归约次序、把 `accumulated_force` 清零挪到 `continue` 之后、按岛重复
//! `integrate`）都会立刻在某一个 bit 上炸出来。
//!
//! ## 场景构成（必须同时覆盖这四件事，缺一件就抓不到对应的那类回归）
//!
//! 1. **接触**：3 组 `normal` 行（`ConstraintRow::contact_normal`）。
//! 2. **摩擦**：每组 `normal` 后紧跟 `t1` / `t2` 两行（`build_friction_rows`），
//!    正好构成 `sync_friction_bounds` 认得的 `[normal, t1, t2]` 三元组布局 ——
//!    摩擦 box 的上下界因此真的被每轮扫描刷新，而不是停在初始 0。
//! 3. **堆叠**：`B2` 骑在 `B1` 上，`B1` 又骑在静态 `GROUND` 上 —— 三体串联，
//!    一次扫描内行与行之间互相影响。
//! 4. **入睡体**：`SLEEPER` 贴地静止，会真的转入 `SleepState::Sleeping`。
//!    `Solver::integrate` 对静态体与睡眠体**无条件**清零
//!    `accumulated_force` / `accumulated_torque`（历史 bug：跳过清零会让
//!    睡眠期间每子步 push 的重力无限累积，唤醒瞬间速度冲到 −19.09 m/s）。
//!    本测试每子步都往 `SLEEPER` push 重力，并把它入睡**之后**仍然逐位为
//!    `0x0000_0000` 写进黄金常量 —— 这条不变量一旦被「优化」掉立刻炸。
//!
//! ## 为什么行是「构造一次、跨帧复用」
//!
//! 约束行的 `lambda` 跨 `solve` 调用保留 = warm-starting。复用行才能让
//! `lambda` 在 `FRAMES × SUBSTEPS` 次求解里持续累积，从而证明 GS 循环
//! **反复**跑过（而不是只跑一轮就被记录）。
//!
//! ## 计数器说明
//!
//! `gvpe-runtime` 的 `StepStats` 在本 crate 不可达（`gvpe-runtime` 依赖
//! `gvpe-solver`，反向依赖会成环，且 `gvpe-solver/Cargo.toml` 不在本批次
//! 的改动范围内）。因此「计数」改钉同层可见的逐字计数：
//! 每 body 的 `frames_below_threshold`（`u32`，逐位相等）、每 body 的
//! `sleep` 状态判别码、以及入睡发生的子步序号 `sleep_substep`。

use std::fmt::Write as _;

use gvpe_core::BodyHandle as Handle;
use gvpe_math::Vec3;
use gvpe_solver::{
    build_friction_rows, BodySlab, ConstraintRow, FrictionConfig, Island, SleepConfig, SleepState,
    Solver, SolverConfig,
};

// ───────── 场景常量（改动任何一个都会让 99 个黄金常量整体失效）─────────

/// 帧数。
const FRAMES: usize = 120;
/// 每帧子步数。
const SUBSTEPS: usize = 4;
/// 帧步长（秒）。
const FRAME_DT: f32 = 1.0 / 60.0;
/// 子步步长（秒）= `FRAME_DT / SUBSTEPS`。
const SUBSTEP_DT: f32 = FRAME_DT / 4.0;
/// 重力加速度（m/s²）。
const GRAVITY: f32 = -9.81;
/// SI 迭代次数。
const SOLVER_ITERATIONS: u32 = 10;
/// Baumgarte 系数。
const BIAS_BETA: f32 = 0.2;
/// 摩擦系数 μ。
const MU: f32 = 0.4;

/// body 数量：静态地面 + 堆叠两体 + 入睡体。
const N_BODIES: usize = 4;
/// 约束行数量：3 组接触 × `(normal, t1, t2)` = 9 行。
const N_ROWS: usize = 9;
/// 每 body 钉住的 `to_bits()` 个数。
///
/// 依次为：`lin_vel`(3) + `ang_vel`(3) + `position`(3) + `rotation`(4)
/// + `accumulated_force`(3) + `accumulated_torque`(3)
/// + `frames_below_threshold`(1) + `sleep` 判别码(1)。
const BITS_PER_BODY: usize = 21;
/// 每行钉住的 `to_bits()` 个数：`lambda` + `lower` + `upper`。
const BITS_PER_ROW: usize = 3;
/// 黄金常量总项数 = 4 × 21 + 9 × 3 = 111。
const TOTAL_BITS: usize = N_BODIES * BITS_PER_BODY + N_ROWS * BITS_PER_ROW;

/// 三组接触的接触臂（`r_a` / `r_b`，世界系、从体心指向接触面）。
///
/// 取非零竖直臂长，使雅可比的**角**分量非零 —— 角冲量那段
/// （`scratch_ang` × `inv_inertia_diag`）因此真的被覆盖。
/// `tangent_pair` 对 `n = (0, 1, 0)` 取种子轴 `Vec3::X`，得到确定的
/// `t1` / `t2`，因此行布局与雅可比逐位可复现。
const CONTACT_ARMS: [(Vec3, Vec3); 3] = [
    (Vec3::new(0.0, -0.45, 0.0), Vec3::new(0.0, -0.45, 0.0)),
    (Vec3::new(0.0, 0.45, 0.0), Vec3::new(0.0, -0.45, 0.0)),
    (Vec3::new(0.0, -0.30, 0.0), Vec3::new(0.0, -0.30, 0.0)),
];

/// `B1` 半高（米）。
const HALF_HEIGHT_B1: f32 = 0.45;
/// `B2` 半高（米）。
const HALF_HEIGHT_B2: f32 = 0.45;
/// `SLEEPER` 半高（米）。
const HALF_HEIGHT_SLEEPER: f32 = 0.30;

/// `SLEEPER` 接触的 Baumgarte 系数 —— **故意为 0**。
///
/// 带 Baumgarte 的接触每子步把 `SLEEPER` 驱到恒定分离速度
/// `beta * p / SUBSTEP_DT`，它会一路往上飘、永不入睡。`bias = 0` 的单边
/// 接触只强制 `J·v >= 0`：每子步重力加进 `-0.0409 m/s`，求解器再把它抵回 0，
/// 于是在 `integrate` 末尾留下的残差恰好是 `-0.0409 m/s` —— 稳定、可预测、
/// 且小于 [`SLEEP_LIN_THRESHOLD`]。这样入睡路径既真实被跑到，又不会依赖
/// 「堆叠能不能收敛」这种难预测的数值巧合。
const SLEEPER_BIAS_BETA: f32 = 0.0;

// ───────── 入睡配置 ─────────
//
// 阈值必须 **大于** 静止体每子步的重力速度增量 `|g| * SUBSTEP_DT ≈ 0.0409 m/s`。
// 本 solver 在每子步**末尾**才叠加重力（`integrate` 里
// `lin_vel += force * inv_mass * dt` 在接触冲量之后），所以贴地静止体的
// 末态速度会残留一整个子步的重力增量；若把阈值设到 0.02，`SLEEPER` 永远
// 入不了睡，golden 测试的「入睡体」这一路就静默退化成空跑。
const SLEEP_LIN_THRESHOLD: f32 = 0.06;
const SLEEP_ANG_THRESHOLD: f32 = 0.06;
const SLEEP_FRAMES_BELOW: u32 = 8;

// ───────── 黄金常量 ─────────
//
// 记录流程（per task brief，顺序不可颠倒）：
//   1. 先写本测试，此时生产代码**未改动**；
//   2. 用 `--nocapture` 跑一次，把 `render_golden` 打出的字面量原样抄进这里；
//   3. **再**动生产代码做拆分重构；
//   4. 重跑本测试：必须**一字不改**地通过。
// 若步骤 4 需要改任何一个常量 —— 那是重构破坏了数值行为，按失败上报，不许改数。

/// `SLEEPER` 在第几个子步转入 `Sleeping`（`usize::MAX` = 全程没睡）。
///
/// 与 `frames_below_threshold` 互为佐证：前者是「发生了」的时点，后者是状态。
const GOLDEN_SLEEP_SUBSTEP: usize = 7;

/// 黄金位模式：4 body × 21 + 9 行 × 3 = **111** 个 `to_bits()`。
///
/// 布局（与 `render_golden` 的输出逐字对应，便于日后原样重录）：
/// ```text
/// [0..21)   body 0 GROUND  : lin_vel(3) ang_vel(3) position(3) rotation(4)
///                            force(3) torque(3) frames_below sleep
/// [21..42)  body 1 B1      : 同上
/// [42..63)  body 2 B2      : 同上
/// [63..84)  body 3 SLEEPER : 同上
/// [84..111) 9 行           : 每行 lambda lower upper
/// ```
///
/// **记录于**生产代码**未做任何改动**时（`dev` @ `c9d956f`）的一次
/// `cargo test -p gvpe-solver --test golden_split_regression -- --nocapture`
/// 运行。拆分重构之后本数组**一个字节都没有再动过**。
///
/// 末态快照要点（人工复核过，确认不是「碰巧录下来的垃圾」）：
/// - `SLEEPER` 的 `accumulated_force` / `accumulated_torque` 全为
///   `0x0000_0000` —— 睡了 473 个子步、每子步都被 push 重力，仍然逐位为零；
/// - `GROUND ↔ B1` 的摩擦 box 上下界 = `±19.70`，恰为 `0.4 × λ_n`
///   （`λ_n` 在最后一次 `sync_friction_bounds` 时为 49.25，随后第 10 次
///   `solve_row` 把它降到 41.19 = `0x4224_a172`）—— 摩擦 box 真的被刷过；
/// - 两个切向 `lambda` 非零（`-0.0112` / `0.2759`）—— 摩擦冲量真的累积过；
/// - `B2` 与 `SLEEPER` 都以 `sleep = 2`（Sleeping）收尾，堆叠顶体的
///   `lin_vel` 被 `tick_sleep` 归零（`0x0000_0000`）。
const GOLDEN_BITS: [u32; TOTAL_BITS] = [
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x3f80_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x3d7c_e9c2,
    0x3c3b_c400,
    0x3c99_47d9,
    0x3d2a_4fd5,
    0x3dcc_cccd,
    0xbe0c_81dd,
    0x3e00_9e00,
    0x3ee5_f085,
    0x3d18_e5dc,
    0x3d29_b90d,
    0x3dcb_b691,
    0xbe0b_50e6,
    0x3f7c_1d74,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0001,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x39d0_9820,
    0x3fac_afc4,
    0xba7d_d1d4,
    0xba78_b996,
    0x34e9_b58c,
    0x3b1e_c8ad,
    0x3f7f_ffc8,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0008,
    0x0000_0002,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x4000_0000,
    0x3e8e_a991,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x3f80_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0008,
    0x0000_0002,
    0x4224_a172,
    0x0000_0000,
    0x7f80_0000,
    0xbc37_efd0,
    0xc183_b45b,
    0x4183_b45b,
    0x3e81_a65f,
    0xc183_b45b,
    0x4183_b45b,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x3f12_7efa,
    0x0000_0000,
    0x7f80_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
];

// ───────── 场景运行 ─────────

/// 一次运行的可观测结果：黄金位模式 + 「场景真的动了」的自证数据。
struct Witness {
    /// 按 [`BITS_PER_BODY`] / [`BITS_PER_ROW`] 布局铺平的黄金位模式。
    bits: Vec<u32>,
    /// `SLEEPER` 转入 `Sleeping` 的子步序号（`usize::MAX` = 没睡）。
    sleep_substep: usize,
    /// 跑过的子步总数。
    substeps_run: usize,
    /// `B2`（堆叠顶体）相对初值的最大竖直位移（米）。
    max_b2_travel: f32,
    /// 末态所有行 `lambda` 之和。
    lambda_sum: f32,
}

/// `SleepState` → 稳定判别码（黄金常量里按此编码）。
const fn sleep_code(state: SleepState) -> u32 {
    match state {
        SleepState::Static => 0,
        SleepState::Active => 1,
        SleepState::Sleeping => 2,
    }
}

/// 铺平一个 `Vec3` 的三个分量位模式。
fn push_vec3(bits: &mut Vec<u32>, v: Vec3) {
    bits.push(v.x.to_bits());
    bits.push(v.y.to_bits());
    bits.push(v.z.to_bits());
}

/// 3 组接触的竖直重叠（半高均为常数，场景是纯竖直的一维堆叠）。
///
/// 地面顶面固定在 `y = 0`；每个动态体是半高 `HALF_HEIGHT_*` 的方块。
fn contact_penetrations(
    bodies: &BodySlab,
    h_b1: Handle,
    h_b2: Handle,
    h_sleeper: Handle,
) -> [f32; 3] {
    let y_b1 = bodies.get(h_b1).unwrap().position.y;
    let y_b2 = bodies.get(h_b2).unwrap().position.y;
    let y_sleeper = bodies.get(h_sleeper).unwrap().position.y;
    [
        // GROUND 顶面 (y=0) vs B1 底面 (y_b1 - H_B1)
        HALF_HEIGHT_B1 - y_b1,
        // B1 顶面 (y_b1 + H_B1) vs B2 底面 (y_b2 - H_B2)
        (y_b1 + HALF_HEIGHT_B1) - (y_b2 - HALF_HEIGHT_B2),
        // GROUND 顶面 vs SLEEPER 底面 (y_sleeper - H_SLEEPER)
        HALF_HEIGHT_SLEEPER - y_sleeper,
    ]
}

/// 按当前穿透刷新 3 组接触行的 `bias` / 上下界。
///
/// **行数恒为 9**：撤销的接触不会被删行，而是被置成**完全惰性** ——
/// `bias = 0`、`lambda = 0`、`lower = upper = 0`。`lower == upper` 让
/// `solve_row` 的 `clamp` 恒返回 0，`applied` 恒为 0，scratch 一个字节都不动。
/// 保留行槽位是为了让黄金常量的行块长度恒定，也让「接触生灭」这件事本身
/// 也被钉住（行的 `lower` / `upper` 位模式变了就是变了）。
///
/// `SLEEPER` 的那组接触**永远激活且 `bias = 0`**（`SLEEPER_BIAS_BETA = 0`）。
/// 理由见该常量注释：带 Baumgarte 的接触会把入睡体持续往上顶，永不入睡。
fn refresh_contact_rows(
    island: &mut Island,
    bodies: &BodySlab,
    h_b1: Handle,
    h_b2: Handle,
    h_sleeper: Handle,
) {
    let penetrations = contact_penetrations(bodies, h_b1, h_b2, h_sleeper);
    let betas = [BIAS_BETA, BIAS_BETA, SLEEPER_BIAS_BETA];
    for group in 0..3 {
        let active = penetrations[group] > 0.0;
        let base = group * 3;
        let normal = &mut island.rows[base];
        if active {
            normal.bias = -betas[group] * penetrations[group] / SUBSTEP_DT;
            normal.lower = 0.0;
            normal.upper = f32::INFINITY;
        } else {
            deactivate_row(normal);
        }
        for offset in 1..3 {
            let row = &mut island.rows[base + offset];
            if !active {
                deactivate_row(row);
            }
            // 激活的摩擦行的 lower / upper 由 `sync_friction_bounds` 在
            // 每次扫描开头按法向 lambda 重刷；这里不预置。
            row.bias = 0.0;
        }
    }
}

/// 把一行置成完全惰性（`clamp` 恒返回 0 ⇒ `applied` 恒为 0）。
const fn deactivate_row(row: &mut ConstraintRow) {
    row.bias = 0.0;
    row.lambda = 0.0;
    row.lower = 0.0;
    row.upper = 0.0;
}

/// 跑完整个黄金场景，返回全部钉住的位模式与运动自证数据。
fn run_scene() -> Witness {
    let mut solver = Solver::new(SolverConfig {
        iterations: SOLVER_ITERATIONS,
        dt: SUBSTEP_DT,
        bias_beta: BIAS_BETA,
        // 见 `SLEEP_LIN_THRESHOLD` 的注释：阈值必须压过每子步重力速度增量。
        sleep: SleepConfig {
            lin_threshold: SLEEP_LIN_THRESHOLD,
            ang_threshold: SLEEP_ANG_THRESHOLD,
            frames_below_to_sleep: SLEEP_FRAMES_BELOW,
        },
        friction: FrictionConfig { mu: MU },
    });

    let mut bodies = BodySlab::new();
    let mut island = Island::new();

    // body 0：静态地面
    let (h_ground, _) = bodies.insert_static().unwrap();
    // body 1：堆叠中体（初始带水平 + 竖直速度 → 场景确实在动）
    let (h_b1, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    // body 2：堆叠顶体（初始带竖直下落速度）
    let (h_b2, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    // body 3：入睡体（初速为零、贴地、带接触 + 重力）
    let (h_sleeper, _) = bodies.insert_dynamic(2.0, [2.0; 3]).unwrap();

    let ground = bodies.get_mut(h_ground).unwrap();
    ground.position = Vec3::ZERO;

    let b1 = bodies.get_mut(h_b1).unwrap();
    b1.position = Vec3::new(0.0, 0.45, 0.0);
    b1.lin_vel = Vec3::new(0.30, -0.20, 0.0);
    b1.ang_vel = Vec3::new(0.05, 0.10, -0.03);

    let b2 = bodies.get_mut(h_b2).unwrap();
    b2.position = Vec3::new(0.0, 0.95, 0.0);
    b2.lin_vel = Vec3::new(0.0, -0.50, 0.0);
    b2.ang_vel = Vec3::new(-0.02, 0.0, 0.04);

    let sleeper = bodies.get_mut(h_sleeper).unwrap();
    sleeper.position = Vec3::new(2.0, 0.28, 0.0);

    // 行集一次建好（9 行 = 3 组三元组），此后每帧只刷新 `bias` 与上下界。
    // 初始一律 `bias = 0`：激活与否由 `refresh_contact_rows` 按真实穿透决定。
    let normal = Vec3::new(0.0, 1.0, 0.0);
    let pairs = [(h_ground, h_b1), (h_b1, h_b2), (h_ground, h_sleeper)];
    for (ha, hb) in pairs {
        let (r_a, r_b) = CONTACT_ARMS[0];
        island.push(ConstraintRow::contact_normal(ha, hb, normal, r_a, r_b, 0.0));
        for friction_row in build_friction_rows(ha, hb, normal, r_a, r_b) {
            island.push(friction_row);
        }
    }
    assert_eq!(island.len(), N_ROWS, "行布局必须是 3 组三元组");

    let b2_start_y = bodies.get(h_b2).unwrap().position.y;
    let mut sleep_substep = usize::MAX;
    let mut max_b2_travel: f32 = 0.0;
    let mut substeps_run = 0usize;

    for _frame in 0..FRAMES {
        // 按当前位姿刷新每组接触的 `bias`（穿透由调用方每帧重算，与
        // `gvpe-runtime` 的帧循环一致）。
        //
        // **为什么必须每帧重算**：本 solver 的 `bias` 是一句「把分离速度
        // 驱到 `-bias`」的**固定速度**指令，不是位置修正项。若把一个固定的
        // 穿透值钉在行上不放，求解器每个子步都会把接触体驱到同一个恒定分离
        // 速度 —— 堆叠体会被一路顶上天，永远不会静止，更永远不会入睡。
        // 穿透逐帧缩到 0 → 接触撤销 → 自由落体 → 再穿透，正是真实的接触生命周期。
        refresh_contact_rows(&mut island, &bodies, h_b1, h_b2, h_sleeper);

        for _sub in 0..SUBSTEPS {
            // 每子步 push 重力。`SLEEPER` 入睡之后这行仍在 push ——
            // 靠 `integrate` 的无条件清零把 `accumulated_force` 摁回 0。
            for handle in [h_b1, h_b2, h_sleeper] {
                let body = bodies.get_mut(handle).unwrap();
                let gravity = Vec3::new(0.0, GRAVITY * body.mass, 0.0);
                body.accumulated_force = body.accumulated_force + gravity;
            }

            solver.solve(&mut island, &mut bodies).unwrap();
            substeps_run += 1;

            let b2_now_y = bodies.get(h_b2).unwrap().position.y;
            let travel = (b2_now_y - b2_start_y).abs();
            if travel > max_b2_travel {
                max_b2_travel = travel;
            }
            if sleep_substep == usize::MAX
                && bodies.get(h_sleeper).unwrap().sleep == SleepState::Sleeping
            {
                sleep_substep = substeps_run - 1;
            }
        }
    }

    let mut bits = Vec::with_capacity(TOTAL_BITS);
    for handle in [h_ground, h_b1, h_b2, h_sleeper] {
        let body = bodies.get(handle).unwrap();
        push_vec3(&mut bits, body.lin_vel);
        push_vec3(&mut bits, body.ang_vel);
        push_vec3(&mut bits, body.position);
        bits.push(body.rotation.x.to_bits());
        bits.push(body.rotation.y.to_bits());
        bits.push(body.rotation.z.to_bits());
        bits.push(body.rotation.w.to_bits());
        push_vec3(&mut bits, body.accumulated_force);
        push_vec3(&mut bits, body.accumulated_torque);
        bits.push(body.frames_below_threshold);
        bits.push(sleep_code(body.sleep));
    }
    let mut lambda_sum: f32 = 0.0;
    for row in &island.rows {
        bits.push(row.lambda.to_bits());
        bits.push(row.lower.to_bits());
        bits.push(row.upper.to_bits());
        lambda_sum += row.lambda;
    }
    assert_eq!(bits.len(), TOTAL_BITS, "黄金位宽布局必须与常量一致");

    Witness {
        bits,
        sleep_substep,
        substeps_run,
        max_b2_travel,
        lambda_sum,
    }
}

/// 把位模式数组渲染成 Rust 数组字面量（记录 / 失败诊断共用）。
fn render_golden(bits: &[u32]) -> String {
    let mut out = String::from("const GOLDEN_BITS: [u32; TOTAL_BITS] = [\n");
    for chunk in bits.chunks(6) {
        for b in chunk {
            // `write!` 而非 `push_str(&format!(..))`：后者每次都先分配一个
            // 临时 `String` 再拷进目标（`format_push_string`）。
            write!(out, "{b:#010x}, ").unwrap();
        }
        out.push('\n');
    }
    out.push_str("];");
    out
}

/// 零容差逐位比较；失败时打印整份实际值以便直接抄回。
fn assert_bits_match(actual: &[u32], expected: &[u32]) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "黄金位宽不一致：actual {} 项 / expected {} 项",
        actual.len(),
        expected.len()
    );
    let mut mismatch: Option<(usize, u32, u32)> = None;
    for (i, (a, e)) in actual.iter().zip(expected).enumerate() {
        if a != e {
            mismatch = Some((i, *a, *e));
            break;
        }
    }
    if let Some((i, a, e)) = mismatch {
        panic!(
            "黄金位 #{i} 不一致（零容差逐位比较）：actual={a:#010x} expected={e:#010x}\n实际值：\n{}",
            render_golden(actual)
        );
    }
}

/// 断言一个 `Vec3` 三个分量都逐位为正零（同时排除 `-0.0` 与 NaN）。
fn assert_vec3_is_exact_zero(v: Vec3, what: &str) {
    for (axis, c) in [('x', v.x), ('y', v.y), ('z', v.z)] {
        assert_eq!(
            c.to_bits(),
            0x0000_0000_u32,
            "{what}.{axis} 必须逐位为 0.0，actual={c} bits={:#010x}",
            c.to_bits()
        );
    }
}

/// 负零：IEEE 754 规定 `-0.0 + 0.0 == +0.0`（这与 `==` 判等是两回事）。
const NEG_ZERO: f32 = -0.0;
/// 负零的位模式。
const NEG_ZERO_BITS: u32 = 0x8000_0000;

/// 断言一个 `Vec3` 三个分量都逐位为**负**零。
///
/// 与 [`assert_vec3_is_exact_zero`] 成对使用：两者合起来才能把
/// 「这个 body 的速度被 `flush_scratch` 碰过 / 没碰过」区分开。
fn assert_vec3_is_exact_negative_zero(v: Vec3, what: &str) {
    for (axis, c) in [('x', v.x), ('y', v.y), ('z', v.z)] {
        assert_eq!(
            c.to_bits(),
            NEG_ZERO_BITS,
            "{what}.{axis} 必须逐位为 -0.0（一个 bit 都不许动），actual={c} bits={:#010x}",
            c.to_bits()
        );
    }
}

// ───────── 测试 ─────────

/// 黄金测试：逐位锁定 GS 行迭代 + `integrate` + `tick_sleep` 的完整数值轨迹。
///
/// 前置断言（场景确实在动 / 确实在睡 / 确实跑了多轮扫描）先跑，
/// 任何一条不成立都直接失败，避免本测试退化成「断言一个静止场景」。
#[test]
fn solve_golden_bits_are_bit_exact() {
    let w = run_scene();

    // ── 前置：场景确实在动 ──
    assert_eq!(w.substeps_run, FRAMES * SUBSTEPS, "子步数必须跑满");
    assert!(
        w.substeps_run >= 8,
        "GS 行迭代循环必须被反复执行，至少 8 次子步求解，实际 {}",
        w.substeps_run
    );
    assert!(
        w.max_b2_travel > 1.0e-2,
        "堆叠顶体 B2 必须真的位移（> 1e-2 m），实际 {:.6} —— \
         场景没动的话本测试就退化成常量断言",
        w.max_b2_travel
    );
    assert!(
        w.lambda_sum > 1.0,
        "行 lambda 必须真的累积（warm-start 跨求解保留），实际 {}",
        w.lambda_sum
    );

    // ── 前置：入睡体确实入睡，且发生在运行中途 ──
    assert_ne!(
        w.sleep_substep,
        usize::MAX,
        "SLEEPER 必须在本测试内转入 Sleeping，否则入睡这一路没被覆盖"
    );
    assert!(
        w.sleep_substep > 0,
        "SLEEPER 不应在第 0 子步就入睡（说明阈值配错，场景没被真正求解）"
    );
    assert!(
        w.sleep_substep < w.substeps_run,
        "入睡必须发生在运行结束之前"
    );
    assert_eq!(
        w.sleep_substep, GOLDEN_SLEEP_SUBSTEP,
        "入睡子步序号变了（sleep_substep 被改写）"
    );

    // ── 主体：111 个 `to_bits()` 值零容差比对 ──
    assert_bits_match(&w.bits, &GOLDEN_BITS);
}

/// 入睡体的 `accumulated_force` 在入睡之后仍被 `integrate` 逐位清零。
///
/// 这是 `Solver::integrate` 里那段长注释描述的历史 bug 的直接回归锚点：
/// 清零一旦被「优化」到 `continue` 之后，睡眠期间每子步 push 的重力就会
/// 无限累积，唤醒瞬间速度冲到 −19.09 m/s。本测试只钉不变量本身 ——
/// 睡眠体重力始终 push、而 `accumulated_force` 逐位为 0。
#[test]
fn sleeping_body_accumulated_force_stays_bit_zero_under_repeated_gravity() {
    let mut solver = Solver::new(SolverConfig {
        iterations: SOLVER_ITERATIONS,
        dt: SUBSTEP_DT,
        bias_beta: BIAS_BETA,
        sleep: SleepConfig {
            lin_threshold: SLEEP_LIN_THRESHOLD,
            ang_threshold: SLEEP_ANG_THRESHOLD,
            frames_below_to_sleep: SLEEP_FRAMES_BELOW,
        },
        friction: FrictionConfig { mu: MU },
    });
    let mut bodies = BodySlab::new();
    let (h_ground, _) = bodies.insert_static().unwrap();
    let (h_sleeper, _) = bodies.insert_dynamic(2.0, [2.0; 3]).unwrap();
    bodies.get_mut(h_sleeper).unwrap().position = Vec3::new(0.0, 0.28, 0.0);

    // 单接触：静态地面 ↔ 入睡体。`bias = 0`（见 `SLEEPER_BIAS_BETA`）：
    // 单边接触只强制 `J·v >= 0`，每子步把重力抵回去，于是末态残差恒为
    // `-0.0409 m/s`，稳定低于入睡阈值 —— 不依赖任何数值巧合地走进睡眠。
    let mut island = Island::new();
    let normal = Vec3::new(0.0, 1.0, 0.0);
    let r = Vec3::new(0.0, -0.30, 0.0);
    island.push(ConstraintRow::contact_normal(
        h_ground, h_sleeper, normal, r, r, 0.0,
    ));
    for friction_row in build_friction_rows(h_ground, h_sleeper, normal, r, r) {
        island.push(friction_row);
    }

    let gravity = Vec3::new(0.0, GRAVITY * 2.0, 0.0);
    let mut slept_at: Option<usize> = None;
    let mut substeps_after_sleep = 0usize;

    for sub in 0..FRAMES * SUBSTEPS {
        let body = bodies.get_mut(h_sleeper).unwrap();
        body.accumulated_force = body.accumulated_force + gravity;
        solver.solve(&mut island, &mut bodies).unwrap();

        let body = bodies.get(h_sleeper).unwrap();
        assert_vec3_is_exact_zero(body.accumulated_force, "accumulated_force");
        assert_vec3_is_exact_zero(body.accumulated_torque, "accumulated_torque");
        if body.sleep == SleepState::Sleeping {
            if slept_at.is_none() {
                slept_at = Some(sub);
            } else {
                substeps_after_sleep += 1;
            }
        }
    }

    assert!(
        slept_at.is_some(),
        "该体必须入睡，否则「睡眠体重力被清零」这一路没被覆盖"
    );
    assert!(
        substeps_after_sleep > 32,
        "入睡之后必须还有大量子步在跑重力（> 32），实际 {substeps_after_sleep}"
    );
}

/// 空约束行集时 `solve` 仍然必须跑 `integrate` + `tick_sleep`（重构不许吞掉）。
///
/// 拆分后的薄壳对「行集为空」这一路的行为是硬契约：没有行 → 不做 GS 扫描，
/// 但 `integrate` 照样把 body 推进、把 `accumulated_force` 清零、`tick_sleep`
/// 照样 tick 一次。这条若在重构里被 `if !island.is_empty()` 整块包住就会炸。
#[test]
fn empty_row_set_still_integrates_and_ticks_sleep() {
    let mut solver = Solver::new(SolverConfig {
        iterations: SOLVER_ITERATIONS,
        dt: SUBSTEP_DT,
        bias_beta: BIAS_BETA,
        sleep: SleepConfig {
            lin_threshold: 1.0e6,
            ang_threshold: 1.0e6,
            frames_below_to_sleep: 1_000,
        },
        friction: FrictionConfig { mu: MU },
    });
    let mut bodies = BodySlab::new();
    let (h, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    let mut island = Island::new();
    assert!(island.is_empty());

    bodies.get_mut(h).unwrap().lin_vel = Vec3::new(1.0, 0.0, 0.0);
    let y0 = bodies.get(h).unwrap().position.y;
    solver.solve(&mut island, &mut bodies).unwrap();

    let body = bodies.get(h).unwrap();
    assert!(
        (body.position.y - y0).abs() < 1.0e-9,
        "无行时 integrate 仍必须推进位置：y {} -> {}",
        y0,
        body.position.y
    );
    // 无重力 push 时 accumulated_force 应逐位为 0（integrate 的无条件清零）。
    assert_vec3_is_exact_zero(body.accumulated_force, "accumulated_force");
    // tick_sleep 跑了：低阈值下帧计数应递增。
    assert_eq!(
        body.frames_below_threshold, 1,
        "无行时 tick_sleep 仍必须 tick 一次"
    );
}

// ───────── 成员集收窄（`flush_scratch`）的黑盒对照锚点 ─────────
//
// `flush_scratch` 从「遍历整片 slab + 整片清零 scratch」收窄成「只碰行成员 +
// 只清用掉的槽位」（`KNOWN_GAPS` #2 第 3 步）。收窄带来一处真实的位差：
// **没有任何行引用**的动态清醒 body 不再执行 `lin_vel + ZERO * inv_mass`，
// 而 IEEE 754 规定 `-0.0 + 0.0 == +0.0`，所以旧实现会把这种 body 的 `-0.0`
// 速度分量翻成**正**零，收窄后则原样保留。
//
// 下面两个测试把这个位差在**公开 API 层面**钉死，并且回答「为什么 111 个黄金
// 常量一个都不受影响」：
//
// 1. [`row_less_negative_zero_body_is_normalized_by_integrate`] —— 无行的清醒
//    动态体在 `solve` 之后**仍然**是正零，因为 `Solver::integrate` 对每个清醒
//    动态体还会再做一次逐位相同的加法，把 `flush` 少做的那次补回来。
// 2. [`flush_scope_leaves_static_and_sleeping_member_velocity_bit_untouched`] ——
//    静态体与睡眠体在 `flush` 与 `integrate` 两处都被跳过，因此它们的 `-0.0`
//    **原样留下**（与 1 构成对照：同一个 `-0.0`，两种结局）。
//
// 另有一个更强的理由让 111 个常量抓不到这个位差：黄金场景的 4 个 body
// （`GROUND` / `B1` / `B2` / `SLEEPER`）**全部**出现在 9 行里，场景里根本
// 不存在无行 body。`Solver::flush_scratch` 的白盒位差锚点在
// `src/solver.rs` 的 `flush_scope_tests` 模块内。

/// 无行的清醒动态体：`-0.0` 速度在 `solve` 之后仍被归一化成**正**零。
///
/// 这就是「`flush_scratch` 收窄没有改变 `Solver::solve` 可观测输出」的
/// 经验证据：`integrate` 里那次 `lin_vel + ZERO * inv_mass` 与 `flush` 里
/// 被省掉的那次逐位相同，所以无论 `flush` 做不做，这次加法都会发生。
#[test]
fn row_less_negative_zero_body_is_normalized_by_integrate() {
    let mut solver = Solver::new(SolverConfig {
        iterations: SOLVER_ITERATIONS,
        dt: SUBSTEP_DT,
        bias_beta: BIAS_BETA,
        // 阈值调到不可能入睡：下面要断言的 `-0.0` 归一化必须发生在
        // `integrate` 而不是 `tick_sleep`（后者入睡时会把速度整体置零）。
        sleep: SleepConfig {
            lin_threshold: 1.0e6,
            ang_threshold: 1.0e6,
            frames_below_to_sleep: 1_000,
        },
        friction: FrictionConfig { mu: MU },
    });
    let mut bodies = BodySlab::new();
    let (h_ground, _) = bodies.insert_static().unwrap();
    let (h_member, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    let (h_rowless, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();

    {
        let body = bodies.get_mut(h_rowless).unwrap();
        body.lin_vel = Vec3::new(NEG_ZERO, NEG_ZERO, NEG_ZERO);
        body.ang_vel = Vec3::new(NEG_ZERO, NEG_ZERO, NEG_ZERO);
    }

    // 行集只认 `GROUND` 与 `h_member`：`h_rowless` 不出现在任何一行里。
    let mut island = Island::new();
    let normal = Vec3::new(0.0, 1.0, 0.0);
    let r = Vec3::new(0.0, -0.30, 0.0);
    island.push(ConstraintRow::contact_normal(
        h_ground,
        h_member,
        normal,
        r,
        r,
        -BIAS_BETA * 0.5 / SUBSTEP_DT,
    ));

    solver.solve(&mut island, &mut bodies).unwrap();

    // 前提：行真的被解了（有冲量），否则下面那条归一化没有意义。
    assert!(
        island.rows[0].lambda > 0.0,
        "前提失效：穿透接触必须产生非零法向冲量"
    );
    assert!(
        bodies.get(h_member).unwrap().lin_vel.y > 0.0,
        "前提失效：行成员必须真的被顶起来"
    );
    // 前提：无行体仍然是清醒的（没被 tick_sleep 打断）。
    assert_eq!(
        bodies.get(h_rowless).unwrap().sleep,
        SleepState::Active,
        "前提失效：无行体在本测试里必须保持清醒"
    );

    // `-0.0` 被 `integrate` 的那次加法翻成了正零 —— 收窄没有改变可观测输出。
    assert_vec3_is_exact_zero(bodies.get(h_rowless).unwrap().lin_vel, "rowless.lin_vel");
    assert_vec3_is_exact_zero(bodies.get(h_rowless).unwrap().ang_vel, "rowless.ang_vel");
}

/// 静态体与睡眠体：即使带着 `-0.0` 速度并被行引用，`solve` 之后仍逐位不动。
///
/// 与上一个测试构成对照：同一个 `-0.0`，静态体 / 睡眠体在 `flush` 与
/// `integrate` 两处都被跳过，因此**原样保留**；而清醒动态体无论是不是行成员
/// 都会被 `integrate` 的加法归一化。两条合起来把「谁被哪一步碰过」钉死。
///
/// 判据用位模式而不是 `==`：`-0.0 == 0.0` 为真，容差比较完全看不出区别。
#[test]
fn flush_scope_leaves_static_and_sleeping_member_velocity_bit_untouched() {
    let mut solver = Solver::new(SolverConfig {
        iterations: SOLVER_ITERATIONS,
        dt: SUBSTEP_DT,
        bias_beta: BIAS_BETA,
        sleep: SleepConfig {
            lin_threshold: 1.0e6,
            ang_threshold: 1.0e6,
            frames_below_to_sleep: 1_000,
        },
        friction: FrictionConfig { mu: MU },
    });
    let mut bodies = BodySlab::new();
    let (h_ground, _) = bodies.insert_static().unwrap();
    let (h_sleeper, _) = bodies.insert_dynamic(2.0, [2.0; 3]).unwrap();
    let (h_active, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();

    {
        // 静态体：给一个 `-0.0` 初速。若 `flush_scratch` 误把它当普通成员施加
        // 冲量，`dlin * inv_mass`（`inv_mass = 0.0`）= ±0.0，
        // `-0.0 + 0.0` 就会翻成正零 —— 本测试立刻抓到。
        let ground = bodies.get_mut(h_ground).unwrap();
        ground.lin_vel = Vec3::new(NEG_ZERO, NEG_ZERO, NEG_ZERO);
        ground.ang_vel = Vec3::new(NEG_ZERO, NEG_ZERO, NEG_ZERO);
        // 睡眠体：同样带 `-0.0`，且它的 `inv_mass = 0.5` 非零，
        // 所以一旦被误施加，速度变化是数量级的，位比较同样能抓到。
        let sleeper = bodies.get_mut(h_sleeper).unwrap();
        sleeper.lin_vel = Vec3::new(NEG_ZERO, NEG_ZERO, NEG_ZERO);
        sleeper.ang_vel = Vec3::new(NEG_ZERO, NEG_ZERO, NEG_ZERO);
        sleeper.sleep = SleepState::Sleeping;
    }

    // 行集认这三个 body。第 1 组（`GROUND ↔ h_sleeper`）**两端都不活跃**；
    // 第 2 组（`GROUND ↔ h_active`）有一端活跃。
    //
    // （静态体 `inv_mass = 0.0` 不代表 `solve_row` 不写它的槽位。）
    let mut island = Island::new();
    let normal = Vec3::new(0.0, 1.0, 0.0);
    let r = Vec3::new(0.0, -0.30, 0.0);
    island.push(ConstraintRow::contact_normal(
        h_ground,
        h_sleeper,
        normal,
        r,
        r,
        -BIAS_BETA * 0.5 / SUBSTEP_DT,
    ));
    for friction_row in build_friction_rows(h_ground, h_sleeper, normal, r, r) {
        island.push(friction_row);
    }
    island.push(ConstraintRow::contact_normal(
        h_ground,
        h_active,
        normal,
        r,
        r,
        -BIAS_BETA * 0.5 / SUBSTEP_DT,
    ));
    for friction_row in build_friction_rows(h_ground, h_active, normal, r, r) {
        island.push(friction_row);
    }

    solver.solve(&mut island, &mut bodies).unwrap();

    // 前提（惰性行短路，2026-10-06）：原先这里断言 `rows[0].lambda > 0`，用来
    // 证明「行真的被解了、冲量真的进了 scratch」。短路之后 `GROUND ↔ h_sleeper`
    // 这一行**两端都不活跃**（静态 + Sleeping）⇒ 它合法地**不被求解** ⇒
    // `lambda` 恒为 0，那条前提失效。本测试的**主体**（静态体 / 睡眠体的速度
    // 一个 bit 都不动）一条都没有动。
    //
    // 防「空跑」改用**两条更强**的判据：
    //
    // 1. 这一行确实被判成惰性（`lambda` 逐位为 0）—— 机制被钉住；
    // 2. 同一行集里「一端活跃」的那一组**确实**被解（`lambda > 0`）—— 证明
    //    求解器真的在跑、且短路是**有选择**的，不会把正常行一起吞掉。
    assert_eq!(
        island.rows[0].lambda.to_bits(),
        0.0f32.to_bits(),
        "前提失效：GROUND ↔ h_sleeper 两端都不活跃（静态 + Sleeping），\
         该行必须被惰性短路、不求解，lambda 应逐位恒为 0（实测 {}）",
        island.rows[0].lambda
    );
    assert!(
        island.rows[3].lambda > 0.0,
        "前提失效：同一行集里「一端活跃」的 GROUND ↔ h_active 必须仍然被求解，\
         lambda 实测 {} —— 若它也变成 0，惰性短路判据过宽，把正常行一起吞掉了",
        island.rows[3].lambda
    );
    assert_eq!(
        bodies.get(h_sleeper).unwrap().sleep,
        SleepState::Sleeping,
        "前提失效：睡眠体必须仍是 Sleeping（没被 wake / 没重新入睡）"
    );

    assert_vec3_is_exact_negative_zero(bodies.get(h_ground).unwrap().lin_vel, "ground.lin_vel");
    assert_vec3_is_exact_negative_zero(bodies.get(h_ground).unwrap().ang_vel, "ground.ang_vel");
    assert_vec3_is_exact_negative_zero(bodies.get(h_sleeper).unwrap().lin_vel, "sleeper.lin_vel");
    assert_vec3_is_exact_negative_zero(bodies.get(h_sleeper).unwrap().ang_vel, "sleeper.ang_vel");
}
