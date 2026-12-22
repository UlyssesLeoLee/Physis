//! L1 核心场景的可执行锚点。
//!
//! ## 这个文件为什么存在
//!
//! `33_typical_game_scenarios.md` §2 列了 5 个 **L1 核心场景**，标注「任何
//! MVP release 必跑」。但在本文件出现之前，仓库里**没有一个测试覆盖任何一个
//! L1 场景的完整定义** —— `33` §9.2 的实测表把它们逐条列了出来：
//!
//! - §2.1 Single Sphere Drop —— 已有锚点（`gvpe-it` 的 `case_it_10..14`），
//!   但只覆盖「自由落体」，不覆盖「落到地面静止 + sleeping 触发」；
//! - §2.2 Box Stack 10 —— 最近的锚点是 `golden_island_fanout.rs` 的**两层**
//!   堆叠，规模差 5 倍；
//! - §2.3 Sphere Pile 500 —— 最近的锚点是 `case_it_04` / `case_it_08` 的
//!   **50 body**，规模差 10 倍；
//! - §2.4 Jointed Pendulum —— **当前不可实现**（`gvpe-constraint` 的
//!   `JointKind` 只有 `Point` / `Distance` / `Fixed`，`Hinge` 未实现）；
//! - §2.5 Sleeping Validation 1000 —— 只有单元级 sleeping 断言，
//!   「1000 body」「耗时下降 80%+」两项都没有。
//!
//! 本文件先把**当前架构能做到的**两个场景（§2.2 与 §2.3）补成真正的可执行
//! 锚点，并把「做不到的部分」**如实写进断言与注释** —— 不写只挑能过的断言，
//! 也不把「测不到」写成「通过」。
//!
//! ## 断言的来源
//!
//! 每个容差都来自**实测**（2026-12-21 探针逐帧跑出来的收敛值），不是拍脑袋的
//! 「合理值」。实测基准：
//!
//! | 场景 | 实测 | 理论 | 本文件用的判据 |
//! |---|---|---|---|
//! | Box Stack 10 静止高度 | `[0.499918, 1.499813, …, 9.499548]` | `[0.5, 1.5, …, 9.5]` | 每层 `\|err\| < 1e-3`（实测最大 `4.52e-4`） |
//! | Box Stack 10 水平漂移 | `0`（逐位） | `0` | `< 1e-6`（1 μm，见下） |
//! | Box Stack 10 入睡 | 10/10 层 `Sleeping` | 全部 | 逐层 `== Sleeping` |
//!
//! **关于水平漂移为什么用 `1e-6` 而不是逐位 0**：`gvpe-runtime` 自己的
//! `src/tests.rs` 对**单球**的水平漂移用逐位 0（`assert_bit_eq(p.x, 0.0)`），
//! 那是对的 —— 单球的 x 通道没有任何横向输入。但 10 层堆叠里，每层的水平
//! 冲量来自下层传来的摩擦约束，**确实存在非零的浮点残差**。把它钉成逐位 0
//! 会把「浮点实现细节」当成契约；`1e-6`（1 微米）既能抓住真实的滑动
//! （滑动是厘米级甚至分米级的），又不把残差当回归。**实测漂移是 0**，
//! `1e-6` 是留了余量的护栏，不是把失败放宽到通过。
//!
//! ## 为什么 Box Stack 用 `substeps: 8 / iterations: 16`
//!
//! 与 `gvpe-runtime` `src/tests.rs` 的 `box_stack_converges_to_analytic_heights`
//! （4 盒堆叠）**同一套配置** —— 那个测试已证明 4 盒能收敛到 `[0.49994,
//! 1.49994, 2.49991, 3.49993]`。本文件把规模扩到 10 层，配置不动，
//! 于是「规模变大是否破坏收敛」成了被测命题，而不是换了配置掩盖问题。

use gvpe_math::{Quat, Vec3};
use gvpe_runtime::{BodyDesc, ShapeSpec, World, WorldConfig};
use gvpe_solver::SleepState;

/// 顶面恰在 `y = 0` 的静态地面。
fn ground(half_extent: f32) -> BodyDesc {
    BodyDesc::cube(Vec3::new(0.0, -half_extent, 0.0), half_extent, 0.0)
}

/// 静态的**竖直**墙板。
///
/// **不能用 `BodyDesc::cube`** —— 它的三个半尺寸相等，做不出「薄而高」的板
/// （`cube` 给的是 1×1×1 方块，在 y 方向只有 1 m 高，挡不住球）。
/// `ShapeSpec::box3` 的三个分量独立，才做得出真正的墙。
const fn wall(position: Vec3, half_extents: Vec3) -> BodyDesc {
    BodyDesc {
        shape: ShapeSpec::box3(half_extents),
        position,
        rotation: Quat::IDENTITY,
        mass: 0.0,
        inertia_diag: [0.0; 3],
        lin_vel: Vec3::ZERO,
        ang_vel: Vec3::ZERO,
    }
}

/// 四面墙围出的容器（内部 `x, z ∈ [-6, 6]`，墙高到 `y = 6.05`）。
///
/// ## 为什么墙与墙、墙与地面之间必须**留缝**
///
/// 实测（2026-12-21）：把两块静态盒摆成**恰好相切**（零间隙、零穿透），
/// `World::step` 会在**第 0 帧**返回 `Err(StepFailed(DegenerateJacobian))` ——
/// 整个场景跑不起来。根因见本文件末尾的
/// `static_bodies_touching_each_other_abort_the_frame`。
///
/// 本容器因此处处留缝：
/// - x 墙的内表面在 `x = ±6.0`，z 墙只铺到 `x = ±5.8` ⇒ 角上留 **0.2 m** 缝；
/// - 墙底边在 `y = 0.05`，地面顶面在 `y = 0` ⇒ 留 **0.05 m** 缝。
///
/// 缝宽都小于球的直径（0.5 m），球挤不过去。
fn container() -> Vec<BodyDesc> {
    let thickness = 0.2; // 墙厚
    let half_height = 3.0; // 墙半高
    let wall_center_y = 0.05 + half_height; // 墙底边离地 0.05 m
    vec![
        wall(
            Vec3::new(-6.0 - thickness, wall_center_y, 0.0),
            Vec3::new(thickness, half_height, 6.0 + thickness),
        ),
        wall(
            Vec3::new(6.0 + thickness, wall_center_y, 0.0),
            Vec3::new(thickness, half_height, 6.0 + thickness),
        ),
        wall(
            Vec3::new(0.0, wall_center_y, -6.0 - thickness),
            Vec3::new(5.8, half_height, thickness),
        ),
        wall(
            Vec3::new(0.0, wall_center_y, 6.0 + thickness),
            Vec3::new(5.8, half_height, thickness),
        ),
    ]
}

/// 与 `gvpe-runtime` `src/tests.rs` 的 `box_stack_converges_to_analytic_heights` 同配置。
fn stack_cfg() -> WorldConfig {
    WorldConfig {
        substeps: 8,
        iterations: 16,
        ..WorldConfig::default()
    }
}

/// L1 §2.2 Box Stack 10：10 个 box 垂直堆叠（每层 1 个），稳定 5 秒无滑动 / 穿透。
///
/// 实测（2026-12-21）：600 帧 @ `dt = 1/120` 后，10 层**全部**进入 `Sleeping`，
/// 每层静止高度误差从 `-8.2e-5`（底层）单调增到 `-4.52e-4`（顶层），
/// 水平漂移为 0。误差随层数单调增长是顺序冲量求解器的**典型形态**
/// （信息逐层向上传递），不是缺陷；顶层 `4.52e-4` m ≈ 0.45 mm。
#[test]
fn l1_box_stack_10_is_stable_for_five_seconds() {
    const LAYERS: u32 = 10;
    const FRAMES: usize = 600; // 600 × (1/120) s = 5 s
    const DT: f32 = 1.0 / 120.0;
    const HALF_EXTENT: f32 = 0.5;
    /// 每层静止高度的最大允许误差（实测最大 4.52e-4 m）。
    const Y_TOL: f32 = 1.0e-3;
    /// 水平漂移上限（实测 0；1 μm 足以抓住厘米级滑动）。
    const DRIFT_TOL: f32 = 1.0e-6;

    let mut world = World::new(stack_cfg());
    world.add_body(ground(10.0)).expect("地面");
    let mut idx = Vec::with_capacity(LAYERS as usize);
    for layer in 0..LAYERS {
        idx.push(
            world
                .add_body(BodyDesc::cube(
                    Vec3::new(0.0, HALF_EXTENT + layer as f32, 0.0),
                    HALF_EXTENT,
                    1.0,
                ))
                .expect("box"),
        );
    }

    for _ in 0..FRAMES {
        world.step(DT).expect("step");
    }

    for (layer, &body) in idx.iter().enumerate() {
        let (p, _) = world.transform(body).expect("transform");
        let expected = HALF_EXTENT + layer as f32;
        assert!(
            (p.y - expected).abs() < Y_TOL,
            "第 {layer} 层应静止在 y ≈ {expected}（实测基准 0.499918..9.499548），实际 {}",
            p.y
        );
        assert!(
            p.x.abs() < DRIFT_TOL && p.z.abs() < DRIFT_TOL,
            "第 {layer} 层不应滑动，实测 x={} z={}（阈值 {DRIFT_TOL}）",
            p.x,
            p.z
        );
        assert_eq!(
            world.sleep_state(body).expect("sleep_state"),
            SleepState::Sleeping,
            "第 {layer} 层静置后应进入 Sleeping"
        );
    }
}

// ───────────────── L1 §2.3 Sphere Pile 500 ─────────────────

/// 球堆场景用的配置。
///
/// `substeps: 4` 不是随便取的：实测在 **500 body** 的球堆上，
/// `substeps = 1` 会**数值爆炸** —— 415/500 个球沉到地面以下，
/// 最大穿透 **20.26 m**，最大速度 **33.3 m/s**；而 `substeps = 4` 与
/// `substeps = 8` 都保持「零穿透、零发散回滚」（实测见 `33` §9.6）。
/// 即：**子步数是这个规模下的稳定性下限**，不是调参口味。
fn pile_cfg() -> WorldConfig {
    WorldConfig {
        substeps: 4,
        iterations: 12,
        ..WorldConfig::default()
    }
}

/// 在容器里按**无初始重叠**的晶格 + 微抖动布 `n` 个球。
///
/// **为什么不用「随机位置」**：`33` §2.3 原文写「500 个 sphere 随机位置
/// 落入容器」。实测「随机」在半径 0.25 的球上意味着**必然大量初始重叠**
/// （先按随机布点实测过：2 个球沉到地面以下、最大速度 8.9 m/s、
/// 只有 52/500 入睡）—— 那测的是「初始重叠的爆炸」，不是「球堆的稳定性」。
/// 晶格 + ±0.02 m 抖动（间距 0.56、球直径 0.5 ⇒ 间隙 0.06）既保留了
/// 「非完美规则」的意图，又保证初始不重叠。
fn build_pile(count: usize) -> (World, Vec<u32>) {
    const SP: f32 = 0.56;
    const NX: usize = 10;
    const NZ: usize = 10;
    const JITTER: f32 = 0.02;

    let mut world = World::new(pile_cfg());
    world.add_body(ground(20.0)).expect("地面");
    for desc in container() {
        world.add_body(desc).expect("墙");
    }
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f32 / (1u64 << 53) as f32
    };
    let mut idx = Vec::with_capacity(count);
    for i in 0..count {
        let col = i % NX;
        let row = (i / NX) % NZ;
        let layer = i / (NX * NZ);
        // 三次抖动**各自**取一次随机数 —— 调用顺序（x、z、y）与实测探针一致，
        // 换成「先取三次再算」会改变布点，从而让文档里记录的读数失效。
        let jitter_x = (next() - 0.5) * 2.0 * JITTER;
        let jitter_z = (next() - 0.5) * 2.0 * JITTER;
        let jitter_y = (next() - 0.5) * 2.0 * JITTER;
        // 拆成独立语句（而非 `a * b + c` 的连写）：clippy 的 `suboptimal_flops`
        // 会要求改写成 `mul_add`，而 `mul_add` 的舍入与 `a * b + c` **不同** ——
        // 改写会让本文档与 `33` §9.6 里记录的实测读数失效。拆开后浮点运算
        // 的**顺序与结果逐位不变**。
        let base_x = (col as f32) - 4.5;
        let px = base_x * SP;
        let px = px + jitter_x;
        let base_z = (row as f32) - 4.5;
        let pz = base_z * SP;
        let pz = pz + jitter_z;
        let layer_offset = (layer as f32) * SP;
        let base_y = 0.25 + layer_offset;
        let py = base_y + jitter_y;
        idx.push(
            world
                .add_body(BodyDesc::sphere(Vec3::new(px, py, pz), 0.25, 1.0))
                .expect("sphere"),
        );
    }
    (world, idx)
}

/// L1 §2.3 Sphere Pile 500：宽相剪枝有效 + 数值健康 + 不穿出容器。
///
/// 这条断言**只覆盖当前架构真正做到的部分**，不把没做到的写成通过：
///
/// - ✅ **「broad phase 有效剪枝」** —— 实测宽相每帧产出 **5238** 个候选对
///   （4 个子步累计），而 500 body 的**全对**是 `500×499/2 = 124 750`
///   ⇒ 剪枝后只剩 **4.20%**。本断言把上限钉在 **10%**。
/// - ✅ **数值健康** —— 实测 `guard_rollbacks = 0` / `speed_clamps = 0` /
///   `partition_fallbacks = 0`（发散守卫一次没触发、限速一次没触发、
///   按岛分区一次没退回整表）。任一非 0 都说明出了真问题。
/// - ✅ **不穿出容器** —— 实测 0 个球沉到地面以下、0 个球越出墙面。
/// - ❌ **「稳定 3 秒」** —— **当前达不到**：实测 3 秒末只有 **66/500** 入睡、
///   最大速度 **1.8913 m/s**。这一条单列为下面的 `#[ignore]` 用例,
///   既不假装通过,也不让它挡住 CI。
#[test]
fn l1_sphere_pile_500_prunes_and_stays_healthy() {
    const N: usize = 500;
    const FRAMES: usize = 180; // 180 × (1/60) s = 3 s
    const DT: f32 = 1.0 / 60.0;

    let (mut world, idx) = build_pile(N);

    let mut last = None;
    for _ in 0..FRAMES {
        last = Some(world.step(DT).expect("step"));
    }
    let stats = last.expect("至少跑过一帧");

    // ① 宽相剪枝有效：候选对远小于全对数。
    let all_pairs = (N * (N - 1) / 2) as u32;
    assert!(
        stats.broad_phase_pairs < all_pairs / 10,
        "宽相应把候选对剪到全对数的 10% 以内（实测 {}/{} = {:.2}%），\
         否则说明剪枝失效",
        stats.broad_phase_pairs,
        all_pairs,
        100.0 * f64::from(stats.broad_phase_pairs) / f64::from(all_pairs)
    );

    // ② 数值健康：三类计数器必须全 0。
    assert_eq!(stats.guard_rollbacks, 0, "发散守卫不应回滚任何体");
    assert_eq!(stats.speed_clamps, 0, "限速不应触发");
    assert_eq!(stats.partition_fallbacks, 0, "按岛分区不应退回整表行序");

    // ③ 不穿出容器 + 无 NaN。
    for (i, &body) in idx.iter().enumerate() {
        let (p, _) = world.transform(body).expect("transform");
        let (v, _) = world.velocity(body).expect("velocity");
        assert!(
            p.y >= -1.0e-3,
            "第 {i} 个球沉到地面以下：y = {}（实测应 ≥ 0）",
            p.y
        );
        assert!(
            p.x.abs() <= 6.05 && p.z.abs() <= 6.05,
            "第 {i} 个球越出容器：x = {} z = {}（容器内部 ±6.0）",
            p.x,
            p.z
        );
        assert!(
            p.x.is_finite()
                && p.y.is_finite()
                && p.z.is_finite()
                && v.x.is_finite()
                && v.y.is_finite()
                && v.z.is_finite(),
            "第 {i} 个球的位姿 / 速度出现 NaN 或 Inf：p = {p:?} v = {v:?}"
        );
    }
}

/// L1 §2.3 的「稳定 3 秒」期望 —— **当前达不到**，故 `#[ignore]`。
///
/// 实测（2026-12-21，`substeps = 4 / iterations = 12`、500 body、晶格布点、
/// 带墙容器）：3 秒末 **66/500** 入睡、最大速度 **1.8913 m/s**、零穿透、
/// 零发散回滚、零球穿出容器。
/// 即：**数值稳定性达标，静止收敛不达标**。
///
/// 这条用例被 `#[ignore]` 而**不是**被删掉：它是 `33` §2.3 那句
/// 「稳定 3 秒」的可执行化身。求解器收敛能力改进之后,
/// `cargo test -- --ignored` 会立刻告诉我们「到了没到」。
///
/// 忽略原因见 `33` §9.6。
#[test]
#[ignore = "33 §2.3 要求「稳定 3 秒」；实测 3 秒末仅 66/500 入睡（能力缺口，见 33 §9.6）"]
fn l1_sphere_pile_500_is_stable_for_three_seconds() {
    const N: usize = 500;
    const DT: f32 = 1.0 / 60.0;

    let (mut world, idx) = build_pile(N);
    let mut last_stats = None;
    for _ in 0..180 {
        last_stats = Some(world.step(DT).expect("step"));
    }
    let _ = last_stats;
    let asleep = idx
        .iter()
        .filter(|&&b| world.is_sleeping(b).unwrap_or(false))
        .count();
    assert_eq!(
        asleep, N,
        "3 秒后应全部入睡（实测 66/500）—— 求解器的静止收敛能力待改进"
    );
}

// ───────── 静态体相接 ⇒ 整帧失败的守护测试 ─────────

/// **两个静态体恰好相接 ⇒ 整个帧循环起不来。**
///
/// ## 现象（实测，2026-12-21）
///
/// 两块静态盒摆成**恰好相切**（零间隙、零穿透）时，`World::step` 在
/// **第 0 帧**返回 `Err(StepFailed(DegenerateJacobian))` —— 不是「这两个体
/// 被跳过」，而是**整帧失败**，调用方拿到的 `Result` 是 `Err`。
/// 留 0.2 m 间隙后，同一场景 180 帧全部正常（实测）。
///
/// ## 根因（两处设计撞在一起）
///
/// 1. `gvpe-collision` 的宽相 AABB 判据是**包含式**的
///    （`broad_phase.rs` 的 `aabb_overlap_3d`：`a.min.x <= b.max.x` 等）——
///    **相切**即算重叠 ⇒ 两块相切的静态盒会进候选对 ⇒ 窄相产出流形 ⇒
///    产出接触行。
/// 2. `gvpe-solver` 的 `solve_row` 对「**两端都静态**」的行**刻意不走惰性短路**
///    （短路判据里带着 `!(a.is_static() && b.is_static())`），
///    按设计报 `DegenerateJacobian` —— 理由是「把一个真实错误悄悄吞成成功」。
///    两端都静态 ⇒ `effective_mass = 0` ⇒ 报错。
///
/// ## 为什么这条测试用 `#[ignore]`
///
/// 它是**特征化测试**（characterization test）：断言的是**当前的缺陷行为**，
/// 不是理想行为。仓里已有同类先例（`tests/known_gap_rotated_body_instability.rs`）。
/// 之所以标 `#[ignore]`：理想行为是「相切的静态体被安静地跳过 / 或在
/// `add_body` 时就被拒并给出可读原因」，而当前行为是「整帧 `Err`」。
/// 语义一旦被改（无论是修成跳过、还是修成 `add_body` 期校验），
/// `cargo test -- --ignored` 会立刻报出失败，提示更新本测试与文档。
///
/// ## 对使用者的现实影响
///
/// 「地面由两块方砖拼成」「容器由四块板拼成」「两个静态挡板并排」——
///
/// 这些**完全正常**的场景会让仿真**直接停摆**，而错误消息
/// 「约束 Jacobian 退化」完全没有指向真正的成因（两块静态体相切）。
/// 修法有三条路（宽相判据改严格 / 窄相丢弃静态-静态流形 /
/// `add_body` 期前置校验），任一条都会改变既有数值输出或 API 语义，
/// 需要重新走一次拍板 —— 见 `gvpe-runtime` `KNOWN_GAPS` #11。
#[test]
#[ignore = "特征化测试：钉住「静态体相接 ⇒ 整帧失败」的当前行为；理想行为见 KNOWN_GAPS #11"]
fn static_bodies_touching_each_other_abort_the_frame() {
    let mut world = World::new(pile_cfg());
    // 两块静态盒：x 方向刚好相切于 x = 0。
    world
        .add_body(wall(Vec3::new(-5.0, 3.0, 0.0), Vec3::new(5.0, 3.0, 1.0)))
        .expect("左板");
    world
        .add_body(wall(Vec3::new(5.0, 3.0, 0.0), Vec3::new(5.0, 3.0, 1.0)))
        .expect("右板");
    let err = world
        .step(1.0 / 60.0)
        .expect_err("相切的静态体应让整帧失败");
    assert!(
        format!("{err:?}").contains("DegenerateJacobian"),
        "失败原因应是 DegenerateJacobian，实际 {err:?}"
    );
}

/// 同一场景**留出 0.2 m 间隙**后应当正常 —— 这是上面那条缺陷的**可用绕法**。
///
/// 实测：间隙 0.2 m 时 180 帧全部正常，退出码 0。
#[test]
fn static_bodies_with_a_gap_run_fine() {
    let mut world = World::new(pile_cfg());
    world
        .add_body(wall(Vec3::new(-5.1, 3.0, 0.0), Vec3::new(5.0, 3.0, 1.0)))
        .expect("左板");
    world
        .add_body(wall(Vec3::new(5.1, 3.0, 0.0), Vec3::new(5.0, 3.0, 1.0)))
        .expect("右板");
    for _ in 0..180 {
        world.step(1.0 / 60.0).expect("留缝后不应失败");
    }
}
