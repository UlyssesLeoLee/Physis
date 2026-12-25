//! v0.15 `KNOWN_GAPS` #2（岛级并行）**按岛 fan-out** 的 golden 回归锚点。
//!
//! ## 这一批到底改了什么
//!
//! `World::substep` 里那唯一一次 `Solver::solve(&mut island_rows, &mut bodies)`
//! —— 整份扁平行序、一次调用 —— 被换成：
//!
//! ```text
//! resize_scratch 一次
//! for 每个桶（按岛号升序）：solve_rows(该桶的行)
//! integrate + tick_sleep 一次，在最后
//! ```
//!
//! **本批不引入线程**：`gvpe-scheduler` 的 `pool()` 返回具体
//! `SequentialPool`，其文档自述"不创建任何 OS 线程"。所以这一批买到的是
//! **保正确性的分解 + 将来上线程的接缝**，**没有任何加速**。
//!
//! ## 为什么是「逐位」而不是容差
//!
//! 本批次的全部内容 = 把「一行都不许变」这件事从"推理"变成"证据"。按岛
//! fan-out 会改动三件对数值敏感的事：
//!
//! 1. **行的扫描顺序**（从"输入行序"变成"按岛分组"）；
//! 2. **`iterations` 轮扫描的分组方式**（一轮扫全表 → 每岛各扫 `iterations` 轮）；
//! 3. **`sync_friction_bounds` 的 3 行一组识别范围**（它只能在**传进去的那段
//!    行切片内部**找 `[normal, t1, t2]` 三元组）。
//!
//! 任何一条走偏，都会表现为"某个 island 的结果漂了几个 ULP"，而容差断言
//! （哪怕 `1e-6`）恰好放行这种漂移 —— 真正的回归恰恰是这类**静默的**次序偏差。
//! 所以本文件把场景跑出来的每个 `f32` 的 **`to_bits()` 位模式**全部写死，
//! 比较时零容差，外加 `StepStats` 的全部计数器（`u32`，逐位相等）。
//!
//! ## 场景构成（缺一件就抓不到对应的那类回归）
//!
//! | 岛 | 稠密索引 | 内容 | 覆盖的回归类 |
//! |---|---|---|---|
//! | A | 0,1,2 | 静态地面 + 两层堆叠方块（顶层从 0.2 m 空隙落下） | 接触 / 堆叠 / **入睡**（下层方块第 4 帧就转 `Sleeping`） |
//! | B | 3,4 | 静平台 + 2 m/s 滑行球 | 接触 + **摩擦**（水平速率被拉低、球被摩擦力矩转起来；接触贯穿全部 480 帧） |
//! | C | 5,6 | 距离关节连的一对球（x≈60，初始长度 2.0 / 静止长度 1.5） | **关节行**（`bias != 0` 的非接触行） |
//! | D | 7 | 孤零零一颗自由落体（x≈-30） | **空桶**：这个岛一行都没有，fan-out 必须照样访问它 |
//!
//! 四个岛彼此 AABB 互不相交 → 4 个互不相连的岛（测试体里硬断言 `>= 3`）。
//!
//! ## 为什么这个场景的 `order_preserved` **恒为 `true`**
//!
//! 这是本文件能成立的前提，写在这里以免日后有人改场景时踩坑：
//!
//! - 接触流形被 [`canonicalize_manifolds`] 按 `BodyHandle::index` 全序排序，
//!   而槽位号 = 插入序，岛 A 的 body 稠密索引（0..2）**小于**岛 B（3,4），
//!   故接触行天然按岛分组；
//! - 关节行**追加在所有接触行之后**（`build_rows` 的既有约定），而岛 C 是
//!   唯一的关节岛 → 关节行落在最后一段，正好是最后一个桶。
//!
//! 于是每帧的分区都是"输入行序切成连续几段"，`order_preserved() == true`。
//! 这一条正是"fan-out 与串行逐位等价"的**充分条件**：桶内行是输入行序的
//! **连续切片**，故每段内部 `sync_friction_bounds` 看到的 `[normal, t1, t2]`
//! 布局与整表扫描看到的完全相同（详见 `world.rs` 里 `RowPartition` 的文档）。
//! 测试每帧都断言这一点 —— 它不是装饰，是本文件全部黄金常量的前提。
//!
//! ## 记录流程（顺序不可颠倒）
//!
//! 1. 先写本测试，此时生产代码**未改动**；
//! 2. 用 `--nocapture` 跑一次，把 `render_golden` 打出的字面量原样抄进这里；
//! 3. **再**动生产代码做按岛 fan-out；
//! 4. 重跑本测试：必须**一字不改**地通过。
//!
//! 若步骤 4 需要改任何一个常量 —— 那是 fan-out 破坏了数值行为，按失败上报，
//! **不许改数**。
//!
//! ## 2026-12-25 重录追认（批次 K）：μ 死旋钮修复 ⇒ 重录 **11** 项
//!
//! **上文那套「不许改数」的规矩，针对的是「fan-out 破坏了数值行为」** —— 本次
//! 重录**不属于**那一类：2026-12-25 修掉了一个**真实的用户可见缺陷**
//! （`WorldConfig::friction_mu` 此前**没有**接到求解器 ⇒ 用户改 μ **什么都不
//! 发生**），而本场景的 μ = **0.5**（**非**默认的 0.3）⇒ 修好后 μ **真的生效**
//! ⇒ 数值**必然**变。
//!
//! - **只重录常量块**，零容差逐位比较的闸门本身**一字未改**
//!   （`assert_bits_match` / `render_golden` / `render_golden_for_recording` /
//!   `island_fanout_golden_bits_are_bit_exact` 全部原样保留）。
//! - **归因取证（实测）**：把 μ 接线**临时退回**（求解器强制 μ = 0.3 =
//!   批次 K 之前的有效值）⇒ 本文件**一字不改**地**通过**（4 passed / 0 failed）
//!   ⇒ 旧常量被**逐位复现** ⇒ 本次 Δ **唯一**来自「求解器里的 μ 从 0.3 变成
//!   0.5」；还原接线 ⇒ 复现同一处不一致（位 **#32**）。⇒ 不是回归，是**修缺陷
//!   的预期后果**。
//! - **变化范围**：**123** 项里**只有 11 项**变了（下标 **32–37 / 52 / 57–58 /
//!   63–64**）⇒ 按本文件的位布局（每 body 13 位 = `lin_vel`3 + `ang_vel`3 +
//!   `position`3 + `rotation`4），它们**全部**落在**受摩擦影响的刚体**上：
//!   - 下标 **32–37** = **岛 A 的顶层方块**（body 2）的 `position` + `rotation`；
//!   - 下标 **52 / 57 / 58 / 63 / 64** = **岛 B 的滑行球**（body 4）的
//!     `lin_vel.x` + `ang_vel.z` + `position.x` + `rotation.z/w`。
//! - **没有旁溢**：**关节岛（C）、自由落体岛（D）、两块静态体与岛 A 的下层方块的
//!   读数逐位不变**（`joint_span_max = 2`、`joint_span_final = 1.500002`、
//!   `lone_fall = 318.08258`、`max_stack_travel = 0.20496416`、`last_stats`
//!   全部逐位一致）⇒ 变化**只沿着摩擦这条因果链**发生。
//! - 前置自证仍成立：`island_count = 4`、`order_preserved = 480/480`、
//!   `first_sleep = Some(4)`。
//! - 依据：仓库既有做法（`bc62bd4` 同为「合法行为变更 ⇒ 重录」）与
//!   `BUILD_VERIFICATION.md` §6.5.20.6。

use std::fmt::Write as _;

use gvpe_math::Vec3;
use gvpe_runtime::{BodyDesc, JointSpec, StepStats, World, WorldConfig};
use gvpe_solver::SleepState;

// ───────── 场景常量（改动任何一个都会让 123 个黄金常量整体失效）─────────

/// 帧数。
///
/// 480 帧 = 8 秒，是"下层方块真的睡着"所需的时间量级（`src/tests.rs` 里
/// 单球静置用 400 帧、四盒堆叠用 600 帧；本场景 2 盒 + 1 球，480 帧足够，
/// 且留出余量让 `Sleeping` 状态在末态里稳定下来）。
const FRAMES: usize = 480;
/// 每帧子步数（`h = 1/240 s`）。
const SUBSTEPS: u32 = 4;
/// SI 迭代次数。
const ITERATIONS: u32 = 12;
/// 帧步长（秒）。
const FRAME_DT: f32 = 1.0 / 60.0;
/// 库仑摩擦系数 μ（调高到 0.5，让岛 B 的切向冲量明确非零）。
const MU: f32 = 0.5;

/// body 数量：地面 + 堆叠 2 + 滑动球 2 + 关节球 2 + 孤球 1。
const N_BODIES: usize = 8;
/// 每 body 钉住的 `to_bits()` 个数。
///
/// 依次为：`lin_vel`(3) + `ang_vel`(3) + `position`(3) + `rotation`(4)。
const BITS_PER_BODY: usize = 13;
/// 每 body 追加一个 `SleepState` 判别码（入睡这一路不能只靠位置间接证明）。
const SLEEP_CODES: usize = N_BODIES;
/// `StepStats` 计数器个数（11 个 `u32` 字段，逐位钉住）。
const N_STATS: usize = 11;
/// 黄金常量总项数 = 8 × 13 + 8 + 11 = **123**。
const TOTAL_BITS: usize = N_BODIES * BITS_PER_BODY + SLEEP_CODES + N_STATS;

// 稠密索引（场景构造顺序 = 稠密序 = 槽位序）。
const GROUND: u32 = 0;
const STACK_LOW: u32 = 1;
const STACK_TOP: u32 = 2;
const PLATFORM: u32 = 3;
const SLIDER: u32 = 4;
const JOINT_A: u32 = 5;
const JOINT_B: u32 = 6;
const LONE: u32 = 7;

/// 关节两端的**初始**距离（米）。
const JOINT_INITIAL_SPAN: f32 = 2.0;
/// 距离关节的静止长度（米）—— 刻意短于初始距离，让关节行**一开始就被违反**。
const JOINT_REST_LENGTH: f32 = 1.5;

// ───────── 黄金常量 ─────────

/// 黄金位模式：8 body × 13 + 8 sleep 码 + 11 统计 = **123** 个 `u32`。
///
/// 布局（与 `render_golden` 的输出逐字对应，便于日后原样重录）：
/// ```text
/// [0..13)   body 0 GROUND    : lin_vel(3) ang_vel(3) position(3) rotation(4)
/// [13..26)  body 1 STACK_LOW : 同上
/// [26..39)  body 2 STACK_TOP : 同上
/// [39..52)  body 3 SLIDE_A   : 同上
/// [52..65)  body 4 SLIDE_B   : 同上
/// [65..78)  body 5 JOINT_A   : 同上
/// [78..91)  body 6 JOINT_B   : 同上
/// [91..104) body 7 LONE      : 同上
/// [104..112) 每 body 一个 sleep 判别码（0=Static 1=Active 2=Sleeping）
/// [112..123) StepStats 11 个计数器（substeps, broad_phase_pairs,
///            contact_manifolds, constraint_rows, island_count, largest_island,
///            guard_rollbacks, speed_clamps, warm_start_hits, joint_rows,
///            joints_skipped）
/// ```
///
/// **记录于**生产代码**未做任何改动**时（`dev` @ `f27ec00`，本分支起点）的一次
/// `cargo test -p gvpe-runtime --test golden_island_fanout -- --nocapture`
/// 运行 —— 也就是"整份扁平行序、一次 `Solver::solve`"的老路径。
const GOLDEN_BITS: [u32; TOTAL_BITS] = [
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0xc120_0000,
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
    0xb0e4_e666,
    0x3eff_92e5,
    0xaff7_bbc0,
    0xb009_3ebe,
    0x2d0b_3328,
    0x3006_2f42,
    0x3f80_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x384b_4c66,
    0x3fbf_c82c,
    0x3925_ad36,
    0x36dc_a3aa,
    0x372f_16c9,
    0xb61f_ee72,
    0x3f80_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x4220_0000,
    0xc120_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0x3f80_0000,
    0x3fb2_5d36,
    0xb623_4000,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0xc05f_3154,
    0x4228_bc8e,
    0x3ecc_5d31,
    0x0000_0000,
    0x0000_0000,
    0x0000_0000,
    0xbf74_634c,
    0x3e98_7447,
    0xbe07_9212,
    0xc29c_d96f,
    0x0000_0000,
    0x3dcc_cccd,
    0x0000_0000,
    0x3e4c_cccd,
    0x4276_c08b,
    0xc38e_e45b,
    0x0000_0000,
    0x3eb2_90ec,
    0xabdc_1e8c,
    0x3f32_90ec,
    0x3f20_3ee9,
    0x3e07_9212,
    0xc29e_12c7,
    0x0000_0000,
    0xbd4c_cccd,
    0x3dcc_cccd,
    0x0000_0000,
    0x4271_3f75,
    0xc38f_30c7,
    0x0000_0000,
    0xbe46_0aba,
    0x3ec6_0aba,
    0xac41_7686,
    0x3f66_d2db,
    0x3e4c_cccd,
    0xc29d_f61b,
    0x3dcc_cccd,
    0x3e99_999a,
    0x3e4c_cccd,
    0xbdcc_cccd,
    0xc1e3_3280,
    0xc392_8a92,
    0x3f4c_ce28,
    0x3f4c_b142,
    0x3f08_7666,
    0xbe88_765a,
    0x3d97_afc2,
    0x0000_0000,
    0x0000_0002,
    0x0000_0002,
    0x0000_0000,
    0x0000_0001,
    0x0000_0001,
    0x0000_0001,
    0x0000_0001,
    0x0000_0004,
    0x0000_000c,
    0x0000_000c,
    0x0000_0070,
    0x0000_0004,
    0x0000_0003,
    0x0000_0000,
    0x0000_0000,
    0x0000_0024,
    0x0000_0004,
    0x0000_0000,
];

// ───────── 场景 ─────────

/// 构造 4 个互不相连的岛（详见模块文档的表）。
fn scene() -> World {
    let mut w = World::new(WorldConfig {
        substeps: SUBSTEPS,
        iterations: ITERATIONS,
        friction_mu: MU,
        ..WorldConfig::default()
    });

    // ── 岛 A：静态地面（顶面 y = 0）+ 两层堆叠方块 ──
    // 下层方块**恰好贴地**（y = 0.5 = 半高），零穿透、零初速：它会一路收敛
    // 到 0.499168 并在第 4 帧入睡（`src/tests.rs` 的
    // `box_stack_converges_to_analytic_heights` 是同一套配置的既有证明）。
    w.add_body(BodyDesc::cube(Vec3::new(0.0, -10.0, 0.0), 10.0, 0.0))
        .unwrap();
    w.add_body(BodyDesc::cube(Vec3::new(0.0, 0.5, 0.0), 0.5, 1.0))
        .unwrap();
    // 顶层从 **0.2 m 的空隙上方**落下，而不是"一开始就轻微穿透"。
    //
    // 踩过的坑：先试的是"初始穿透 0.01 m"，结果 box-box 的 4 个接触点被
    // Baumgarte 逐点过冲（12 轮 GS 每点都看见别人的修正），第一帧就被弹到
    // 7.7 m/s，整叠炸飞、谁也睡不着。改成自由落体 0.2 m 让穿透**动态**
    // 产生（每子步 0.008 m，与 `src/tests.rs` 里球从 0.6 落到 0.5 是同一
    // 个量级），堆叠因此既真的被解、又能收敛到静置。
    w.add_body(BodyDesc::cube(Vec3::new(0.0, 1.7, 0.0), 0.5, 1.0))
        .unwrap();

    // ── 岛 B：静平台 + 一颗**滑动**的球（摩擦真的作用在切向冲量上）──
    // 初速 2.0 m/s、μ = 0.5。平台 20 m 宽（x∈[30,50]）、球从 x=31 出发：即使
    // 一路不减速（8 s × 2 m/s = 16 m）也仍在平台上，于是**接触与摩擦行在整个
    // 480 帧里始终存在**，而不是"只碰了两帧"。
    w.add_body(BodyDesc::cube(Vec3::new(40.0, -10.0, 0.0), 10.0, 0.0))
        .unwrap();
    w.add_body(
        BodyDesc::sphere(Vec3::new(31.0, 0.4, 0.0), 0.4, 1.0)
            .with_linear_velocity(Vec3::new(2.0, 0.0, 0.0))
            .with_angular_velocity(Vec3::new(0.0, 0.0, 0.3)),
    )
    .unwrap();

    // ── 岛 C：距离关节连的一对球（零接触，只有 1 行关节行）──
    let joint_a = w
        .add_body(
            BodyDesc::sphere(Vec3::new(60.0, 30.0, 0.0), 0.3, 0.8)
                .with_linear_velocity(Vec3::new(0.0, -0.5, 0.0))
                .with_angular_velocity(Vec3::new(0.1, 0.0, 0.2)),
        )
        .unwrap();
    let joint_b = w
        .add_body(
            BodyDesc::sphere(Vec3::new(62.0, 30.0, 0.0), 0.3, 0.8)
                .with_angular_velocity(Vec3::new(-0.05, 0.1, 0.0)),
        )
        .unwrap();
    w.add_joint(JointSpec::Distance {
        body_a: w.handle(joint_a).unwrap(),
        body_b: w.handle(joint_b).unwrap(),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        rest_length: JOINT_REST_LENGTH,
        compliance: 0.0,
    })
    .unwrap();

    // ── 岛 D：孤球（自由落体，**零约束行** → 空桶）──
    w.add_body(
        BodyDesc::sphere(Vec3::new(-30.0, 25.0, 0.0), 0.4, 1.0)
            .with_linear_velocity(Vec3::new(0.2, -0.5, 0.1))
            .with_angular_velocity(Vec3::new(0.3, 0.2, -0.1)),
    )
    .unwrap();

    // 静态体身份是场景的硬前提（`mass == 0` → `SleepState::Static`、
    // `integrate` 整段跳过），钉在这里而不是散在断言里。
    assert_eq!(w.mass(GROUND), Some(0.0), "地面必须是静态体");
    assert_eq!(w.mass(PLATFORM), Some(0.0), "平台必须是静态体");
    assert_eq!(w.body_count() as usize, N_BODIES, "body 数与黄金布局一致");

    w
}

// ───────── 运行 ─────────

/// 一次运行的可观测结果。
struct Witness {
    /// 按上面布局铺平的黄金位模式。
    bits: Vec<u32>,
    /// 跑过的帧数。
    frames_run: usize,
    /// 全程观测到的最小岛数（必须 `>= 3`）。
    min_island_count: u32,
    /// `order_preserved()` 为真的帧数（必须 `== frames_run`，见模块文档）。
    order_preserved_frames: usize,
    /// 是否每一帧都至少有一个**空桶**（岛 D 保证）。
    saw_empty_bucket_every_frame: bool,
    /// 下层方块首次进入 `Sleeping` 的帧号（`None` = 全程没睡）。
    first_sleep_frame: Option<usize>,
    /// 堆叠顶体相对初值的最大竖直位移（米）。
    max_stack_travel: f32,
    /// 关节两端的最大距离（米）—— 证明关节行真的在把 2.0 拉向 1.5。
    joint_span_max: f32,
    /// 关节两端在末态的距离（米）。
    joint_span_final: f32,
    /// 滑行球的最大水平速率（米/秒）—— 初速 2.0，摩擦会把它刹下来。
    slider_speed_max: f32,
    /// 滑行球在末帧的水平速率（米/秒）—— 与峰值之差即摩擦的净减速。
    slider_speed_final: f32,
    /// 滑行球的最大角速率（rad/s）—— 摩擦力矩把它**转起来**了，
    /// 这是"切向冲量真的被施加"的第二个独立证据。
    slider_spin_max: f32,
    /// 孤球（LONE）的自由落体距离（米）—— 证明"无约束行的岛"真的在积分。
    lone_fall: f32,
    /// 末帧的 `StepStats`。
    last_stats: StepStats,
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

/// 跑完整场景，采集黄金位模式与全部"场景真的在动"的自证数据。
fn run_scene() -> Witness {
    let mut w = scene();
    let start_top = w.transform(STACK_TOP).unwrap().0;
    let start_lone = w.transform(LONE).unwrap().0;
    let mut bits: Vec<u32> = Vec::with_capacity(TOTAL_BITS);

    let mut min_island_count = u32::MAX;
    let mut order_preserved_frames = 0usize;
    let mut saw_empty_bucket_every_frame = true;
    let mut first_sleep_frame = None;
    let mut max_stack_travel: f32 = 0.0;
    // 关节的**初始**跨度也要计入峰值：环只在每帧步进**之后**采样，而关节在
    // 第一帧内就完成了大部分收缩（2.0 → 1.70）。漏掉初始值的话"最大跨度"
    // 会低于初值，前置断言就变成在断言一个从未发生过的状态。
    let (ja, _) = w.transform(JOINT_A).unwrap();
    let (jb, _) = w.transform(JOINT_B).unwrap();
    let mut joint_span_max: f32 = (jb - ja).length();
    let mut slider_speed_max: f32 = 0.0;
    let mut slider_speed_final: f32 = 0.0;
    let mut slider_spin_max: f32 = 0.0;
    let mut last_stats = StepStats::default();

    for frame in 0..FRAMES {
        last_stats = w.step(FRAME_DT).unwrap();
        min_island_count = min_island_count.min(last_stats.island_count);

        // 分区查询是只读的（`src/tests.rs` 的
        // `querying_the_partition_does_not_change_simulation_results` 已钉住），
        // 这里每帧查一次只为记录 fan-out 的前提条件。
        let partition = w
            .partition_rows_by_island()
            .expect("每帧步进后索引域自洽，分区必须成功");
        if partition.order_preserved() {
            order_preserved_frames += 1;
        }
        if !partition.buckets().iter().any(|b| b.rows.is_empty()) {
            saw_empty_bucket_every_frame = false;
        }

        if first_sleep_frame.is_none() && w.sleep_state(STACK_LOW).unwrap() == SleepState::Sleeping
        {
            first_sleep_frame = Some(frame);
        }

        let top = w.transform(STACK_TOP).unwrap().0;
        max_stack_travel = max_stack_travel.max((top.y - start_top.y).abs());
        let (pa, _) = w.transform(JOINT_A).unwrap();
        let (pb, _) = w.transform(JOINT_B).unwrap();
        joint_span_max = joint_span_max.max((pb - pa).length());
        let (v, av) = w.velocity(SLIDER).unwrap();
        let horizontal = Vec3::new(v.x, 0.0, v.z).length();
        slider_speed_max = slider_speed_max.max(horizontal);
        slider_speed_final = horizontal;
        slider_spin_max = slider_spin_max.max(av.length());
    }

    for i in 0..N_BODIES as u32 {
        let (lin, ang) = w.velocity(i).unwrap();
        let (pos, rot) = w.transform(i).unwrap();
        push_vec3(&mut bits, lin);
        push_vec3(&mut bits, ang);
        push_vec3(&mut bits, pos);
        bits.push(rot.x.to_bits());
        bits.push(rot.y.to_bits());
        bits.push(rot.z.to_bits());
        bits.push(rot.w.to_bits());
    }
    for i in 0..N_BODIES as u32 {
        bits.push(sleep_code(w.sleep_state(i).unwrap()));
    }
    for counter in [
        last_stats.substeps,
        last_stats.broad_phase_pairs,
        last_stats.contact_manifolds,
        last_stats.constraint_rows,
        last_stats.island_count,
        last_stats.largest_island,
        last_stats.guard_rollbacks,
        last_stats.speed_clamps,
        last_stats.warm_start_hits,
        last_stats.joint_rows,
        last_stats.joints_skipped,
    ] {
        bits.push(counter);
    }
    assert_eq!(bits.len(), TOTAL_BITS, "黄金位宽布局必须与常量一致");

    let (pa, _) = w.transform(JOINT_A).unwrap();
    let (pb, _) = w.transform(JOINT_B).unwrap();
    let lone_y = w.transform(LONE).unwrap().0.y;

    Witness {
        bits,
        frames_run: FRAMES,
        min_island_count,
        order_preserved_frames,
        saw_empty_bucket_every_frame,
        first_sleep_frame,
        max_stack_travel,
        joint_span_max,
        joint_span_final: (pb - pa).length(),
        slider_speed_max,
        slider_speed_final,
        slider_spin_max,
        lone_fall: (lone_y - start_lone.y).abs(),
        last_stats,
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
    if let Some((i, a, e)) = actual
        .iter()
        .zip(expected)
        .enumerate()
        .find(|(_, (a, e))| a != e)
        .map(|(i, (a, e))| (i, *a, *e))
    {
        panic!(
            "黄金位 #{i} 不一致（零容差逐位比较）：actual={a:#010x} expected={e:#010x}\n实际值：\n{}",
            render_golden(actual)
        );
    }
}

/// 黄金测试：逐位锁定"按岛 fan-out"这一批的完整数值结果。
///
/// **前置断言全部先跑**：任何一条不成立都直接失败，避免本测试退化成
/// 「断言一个静止 / 单岛场景」—— 那正是它最需要防的失效模式。
#[test]
fn island_fanout_golden_bits_are_bit_exact() {
    let w = run_scene();

    // ── 前置 1：帧数跑满 ──
    assert_eq!(w.frames_run, FRAMES, "帧数必须跑满");
    assert_eq!(w.last_stats.substeps, SUBSTEPS, "末帧子步数");

    // ── 前置 2：场景真的给出 >= 3 个互不相连的岛 ──
    // 单岛场景会让下面每一条断言都在"1 个桶也成立"的退化前提下通过。
    assert!(
        w.min_island_count >= 3,
        "本测试的前提是全程 >= 3 个互不相连的岛，实测最小 {} —— 场景退化会让 \
         整个 fan-out 断言变成空断言",
        w.min_island_count
    );
    assert_eq!(
        w.last_stats.island_count, 4,
        "场景固定为 4 个岛（堆叠 / 滑行 / 关节 / 孤球）；分裂成更多说明某个簇断了"
    );

    // ── 前置 3：每帧行序都已按岛分组（= fan-out 与串行逐位等价的充分条件）──
    assert_eq!(
        w.order_preserved_frames, FRAMES,
        "本场景每帧都必须 order_preserved == true，否则 3 行一组的摩擦 box \
         识别范围会与串行整表扫描不同，位级等价的前提消失"
    );
    // ── 前置 4：每帧都存在空桶（孤球岛），fan-out 必须照样访问它 ──
    assert!(
        w.saw_empty_bucket_every_frame,
        "每帧都应至少有一个零行的桶（孤球岛），否则空桶这一路没被覆盖"
    );
    // ── 前置 4b：整场运行**一次都没有**退回过整份扁平行序 ──
    // 这条是"退回是响的、不是静默兜底"的前半段：正常帧该计数器恒为 0。
    // 另一半（退回时会 +1，且结果仍位级正确）见 `world.rs` 内部测试
    // `stale_island_map_falls_back_to_the_flat_row_set_and_is_counted`。
    assert_eq!(
        w.last_stats.partition_fallbacks, 0,
        "480 帧 × 4 子步的按岛 fan-out 一次都不该退回整份行序（管线里分区不可达失败）"
    );

    // ── 前置 5：入睡体真的入睡，且发生在运行中途 ──
    let sleep_frame = w
        .first_sleep_frame
        .expect("下层方块必须在本测试内转入 Sleeping，否则入睡这一路没被覆盖");
    assert!(
        sleep_frame > 0,
        "不应在第 0 帧就入睡（说明场景没被真正求解）"
    );
    assert!(sleep_frame < FRAMES, "入睡必须发生在运行结束之前");

    // ── 前置 6：堆叠真的被解（顶体位移远超容差）──
    assert!(
        w.max_stack_travel > 1.0e-2,
        "堆叠顶体必须真的位移（> 1e-2 m），实测 {:.6} —— 场景没动的话本测试 \
         就退化成常量断言",
        w.max_stack_travel
    );

    // ── 前置 7：关节行真的在工作（把 2.0 拉向 1.5）──
    assert!(
        w.joint_span_max >= JOINT_INITIAL_SPAN - 1.0e-3,
        "关节两端的最大距离应至少等于初始距离 {JOINT_INITIAL_SPAN}，实测 {}",
        w.joint_span_max
    );
    assert!(
        w.joint_span_final < JOINT_INITIAL_SPAN - 1.0e-2,
        "末态关节长度应已被拉短到明显小于 {}，实测 {} —— 关节行没被求解",
        JOINT_INITIAL_SPAN,
        w.joint_span_final
    );

    // ── 前置 8：摩擦真的作用在滑行球上（减速 + 力矩自旋）──
    assert!(
        w.slider_speed_max > 1.9,
        "滑行球的水平速率峰值应接近初速 2.0，实测 {} —— 摩擦这一路没被覆盖",
        w.slider_speed_max
    );
    assert!(
        w.slider_speed_max - w.slider_speed_final > 0.3,
        "摩擦必须把水平速率从 {} 拉低到 {}（净减速 > 0.3 m/s）",
        w.slider_speed_max,
        w.slider_speed_final
    );
    assert!(
        w.slider_spin_max > 1.0,
        "摩擦力矩应把滑行球转起来（|ω| > 1 rad/s），实测 {} —— 切向冲量可能恒为 0",
        w.slider_spin_max
    );

    // ── 前置 9：孤球确实在自由落体（零约束行的岛不能被整世界阶段漏掉）──
    assert!(
        w.lone_fall > 100.0,
        "孤球（零约束行的岛）应自由落体 > 100 m，实测 {} —— 整世界积分阶段 \
         要是没跑，这个岛就会被漏掉",
        w.lone_fall
    );

    // ── 主体：123 个 `to_bits()` 值零容差比对 ──
    assert_bits_match(&w.bits, &GOLDEN_BITS);
}

/// fan-out 的**实际访问序列**：每个桶都被访问恰好一次，且严格按岛号升序。
///
/// ## 为什么不能只断言末态
///
/// 各岛互不相干，求解结果与"谁先谁后"无关 —— 所以一个把桶顺序反过来
/// 执行的 fan-out 会给出**完全相同**的末态。只比末态的重排序 bug 因此能
/// 藏住。本测试断言的是 `bucket_rows_iter_mut` **实际吐出来的顺序**本身。
///
/// ## 这和生产循环是什么关系（如实说明）
///
/// 这不是对生产循环的直接观测，而是**结构性**的等价：`World::substep` 唯一
/// 的求解入口 `solve_partitioned` 里那唯一的 `for` 循环直接
/// `for .. in self.partition.bucket_rows_iter_mut()`，中间没有重排、没有按
/// 下标跳跃、没有 `skip` / `filter`。因此遍历序**就是**生产访问序。
/// 换句话说：全仓只有这一个消费点遍历桶顺序，本测试钉住它，钉住的就等于
/// 生产顺序。
#[test]
fn fan_out_traversal_visits_every_bucket_once_in_ascending_island_order() {
    let mut w = scene();
    let stats = w.step(FRAME_DT).unwrap();
    assert!(
        stats.island_count >= 3,
        "前提：>= 3 个岛，实测 {}",
        stats.island_count
    );
    let mut partition = w.partition_rows_by_island().expect("分区应成功");

    // ── 实际访问序列 ──
    let mut visits: Vec<(u32, usize)> = Vec::new();
    for (island, rows) in partition.bucket_rows_iter_mut() {
        visits.push((island.index(), rows.len()));
    }

    // 每个桶恰好被访问一次：访问次数 == 桶数 == 岛数（含无行的空岛）。
    assert_eq!(
        visits.len(),
        partition.buckets().len(),
        "每个桶都应被访问恰好一次（访问 {} 次 / 共 {} 个桶）",
        visits.len(),
        partition.buckets().len()
    );
    assert_eq!(
        partition.buckets().len(),
        stats.island_count as usize,
        "桶数必须等于 StepStats 报的岛数，否则 fan-out 会漏掉某个岛"
    );

    // 顺序：严格升序，且下标即岛号（构造期 `validate` 保证桶下标 == 岛号）。
    for (k, (island, _)) in visits.iter().enumerate() {
        assert_eq!(
            *island, k as u32,
            "第 {k} 次访问的岛号必须是 {k}（升序、连续、无跳号）"
        );
    }
    assert!(
        visits.windows(2).all(|pair| pair[0].0 < pair[1].0),
        "访问序列必须严格升序：{:?}",
        visits.iter().map(|(i, _)| *i).collect::<Vec<_>>()
    );

    // 交出来的行切片长度必须与只读视图一致（没有漏行 / 重复行）。
    for (k, (_, len)) in visits.iter().enumerate() {
        assert_eq!(
            *len,
            partition.buckets()[k].rows.len(),
            "第 {k} 次访问拿到的行数须与 `buckets()[{k}]` 一致"
        );
    }
    let visited_rows: usize = visits.iter().map(|(_, len)| len).sum();
    assert_eq!(
        visited_rows,
        partition.row_count(),
        "访问到的行数之和必须等于分区覆盖的行数（每行恰被访问一次）"
    );
    assert!(visited_rows > 0, "场景必须有约束行，否则本测试是空断言");
    assert!(
        visits.iter().any(|(_, len)| *len == 0),
        "必须至少访问一个空桶（孤球岛）：空桶这一路也要被覆盖"
    );
}

/// 交出来的确实是**可变**行切片，且可变范围不越界到 `source` / `island`。
///
/// 写进切片的内容能在只读视图里看到 —— 这证明拿到的不是 `&` 而是 `&mut`。
/// 反过来，桶的**归属**信息（`source`）在遍历前后必须一字不动：可变切片是
/// 定长的，既不能增删行、也够不到 `source`，所以"每行恰一分桶 / 桶内严格
/// 升序"这两条不变量在可变访问之后依然成立。
#[test]
fn mutable_bucket_rows_do_not_disturb_partition_membership() {
    let mut w = scene();
    w.step(FRAME_DT).unwrap();
    let mut partition = w.partition_rows_by_island().expect("分区应成功");
    let before: Vec<Vec<u32>> = partition
        .buckets()
        .iter()
        .map(|b| b.source.clone())
        .collect();
    let islands_before: Vec<u32> = partition
        .buckets()
        .iter()
        .map(|b| b.island.index())
        .collect();
    let row_count_before = partition.row_count();
    let order_before = partition.order_preserved();

    // 通过交出的可变切片改写行的 `lambda`（求解器唯一会动的三个字段之一）。
    let mut touched = 0usize;
    for (_island, rows) in partition.bucket_rows_iter_mut() {
        for row in rows.iter_mut() {
            row.lambda += 1.0;
            touched += 1;
        }
    }

    // 写入可见 → 真的是 `&mut`。
    let lambdas: Vec<f32> = partition
        .buckets()
        .iter()
        .flat_map(|b| b.rows.iter().map(|r| r.lambda))
        .collect();
    assert_eq!(lambdas.len(), touched, "应改写到分区里的每一行");
    assert!(
        lambdas.iter().all(|l| *l >= 1.0),
        "写入必须落在桶的行上（末态 lambda 全部 >= 1.0），实测 {lambdas:?}"
    );

    // 归属信息一字不动。
    let after: Vec<Vec<u32>> = partition
        .buckets()
        .iter()
        .map(|b| b.source.clone())
        .collect();
    assert_eq!(
        after, before,
        "`source`（桶内归属 / 升序凭证）不得被可变访问改动"
    );
    assert_eq!(
        partition
            .buckets()
            .iter()
            .map(|b| b.island.index())
            .collect::<Vec<_>>(),
        islands_before,
        "`island`（桶号）不得被可变访问改动"
    );
    assert_eq!(
        partition.row_count(),
        row_count_before,
        "可变访问不得增删行（P1 恰一归属）"
    );
    assert_eq!(
        partition.order_preserved(),
        order_before,
        "`order_preserved` 陈述的是归属关系，可变访问不应改变它"
    );
}

/// 记录辅助：把实际位模式打到 stdout（`-- --nocapture`）。
///
/// 只在需要重录常量时手工调用，不参与断言 —— 它存在的意义是"重录"这条
/// 路径本身也被钉住，而不是每次跑测试都刷 123 行噪声。
#[test]
fn render_golden_for_recording() {
    let w = run_scene();
    println!("{}", render_golden(&w.bits));
    println!(
        "// 前置自证：island_count={} order_preserved={}/{} first_sleep={:?}",
        w.min_island_count, w.order_preserved_frames, w.frames_run, w.first_sleep_frame
    );
    println!(
        "// max_stack_travel={} joint_span_max={} joint_span_final={} lone_fall={}",
        w.max_stack_travel, w.joint_span_max, w.joint_span_final, w.lone_fall
    );
    println!(
        "// slider_speed: max={} final={} spin_max={}",
        w.slider_speed_max, w.slider_speed_final, w.slider_spin_max
    );
    println!("// last_stats={:?}", w.last_stats);
}
