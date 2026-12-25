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
//! - §2.4 Jointed Pendulum —— **本批部分兑现**：`Hinge` 关节已落地
//!   （`gvpe_constraint::JointKind::Hinge`），「摆动符合单摆物理」有正锚点
//!   （见本文件末尾 `l1_jointed_pendulum_swings_in_a_plane`）；但 `33` §2.4
//!   写明的**「2 段 box」构型**撞上**多关节链的条件稳定性**（既有缺陷，
//!   已登记，见 `gvpe-runtime` `KNOWN_GAPS` #14）⇒ 等质量那一档以
//!   **特征化测试**（`#[ignore]`）钉住当前行为；而「**最终静止**」缺的是
//!   **阻尼能力**（`gvpe-runtime` / `gvpe-solver` 这条路径全仓无阻尼参数，
//!   `KNOWN_GAPS` #13）—— 理想摆永远摆下去**本身是正确的物理**；
//!
//!   **（2026-12-23 追认，上文原文保留，事实以本块为准）**：上面说的「多关节链的
//!   条件稳定性」这条缺陷**已关闭** —— 根因是 `gvpe-solver` 的**求解器形态**
//!   （行内循环原先是**块 Jacobi** ⇒ 同轮所有行看到同一份速度），已改为逐行
//!   flush 的**真 Gauss–Seidel**。⇒ 上文「等质量那一档以**特征化测试**
//!   （`#[ignore]`）钉住当前行为」的说法**已过期**：那条特征化测试
//!   `l1_jointed_pendulum_equal_mass_chain_diverges` 已**翻转**成守护测试
//!   `l1_jointed_pendulum_equal_mass_chain_stays_stable`（进入**正常**测试
//!   集合，不再出现在 `--ignored` 里）。**「质量比窗口」消失了**
//!   （`m2 / m1` 8 档全部不再发散）。而「**最终静止**」仍缺**阻尼能力**
//!   （`KNOWN_GAPS` #13）—— **那一条没有变化**。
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
use gvpe_runtime::{BodyDesc, JointSpec, ShapeSpec, World, WorldConfig};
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
        damping_linear: 0.0,
        damping_angular: 0.0,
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
///
/// **（2026-12-24 追认：这些缝现在**不再必需**）** —— 批次 H 关闭了
/// `KNOWN_GAPS` #11（窄相跳过「两端都静态」的候选对）⇒ 静态盒**相切**与
/// **互穿**都不再让整帧失败。上面那段「为什么必须留缝」是**当时的真实
/// 约束**，原文保留；本容器的几何**一个字没改**（留缝不影响物理：缝宽小于
/// 球径 ⇒ 球本来就挤不过去）⇒ **数值零变化**。
/// 另：上面引用的特征化测试已改名为
/// `static_bodies_touching_each_other_no_longer_abort_the_frame`
/// （特征化测试翻转成守护测试时改名，仓内先例见同文件的链测试）。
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
///
/// **（2026-12-23 追认）水平漂移不再是逐位 0**：求解器形态改成真实的
/// Gauss–Seidel 之后，落定瞬态里出现了**微米级**漂移（实测顶层 `7.5608e-5` m、
/// 底层 `2.9068e-6` m，随层高单调增长，**入睡后逐位冻结**）。机理与修法见
/// 本文件 `DRIFT_TOL` 的注释。**「10 层全部入睡」与「高度误差」两条未变**
/// （实测 10/10 `Sleeping`、高度误差 `-7.6e-5`（底层）→ `-3.4e-4`（顶层））。
#[test]
fn l1_box_stack_10_is_stable_for_five_seconds() {
    const LAYERS: u32 = 10;
    const FRAMES: usize = 600; // 600 × (1/120) s = 5 s
    const DT: f32 = 1.0 / 120.0;
    const HALF_EXTENT: f32 = 0.5;
    /// 每层静止高度的最大允许误差（实测最大 4.52e-4 m）。
    const Y_TOL: f32 = 1.0e-3;
    /// 水平漂移上限。
    ///
    /// **实测（2026-12-23，真实 Gauss–Seidel 修复后）**：10 层里最大的是**顶层**
    /// `7.5608e-5` m（底层 `2.9068e-6` m），**随层高单调增长** —— 与「高度误差
    /// 逐层累积」同源（信息逐层向上传递）。
    ///
    /// **这不是滑动**：漂移在**落定瞬态**期间一次性产生，**入睡后逐位冻结**
    /// —— 实测第 100 / 200 / 300 / 400 / 500 / 600 帧的 `x`、`z` **逐位相同**。
    ///
    /// **为什么修前是逐位 0、修后不是**：修前的行内循环是**块 Jacobi** ——
    /// 摩擦行按**法向行之前**的速度求解 ⇒ 看不见法向冲量造成的那点微小角速度
    /// ⇒ 切向冲量恒为 0 ⇒ 漂移逐位为 0。真 Gauss–Seidel 下摩擦行会看到它
    /// （这是**正确**的物理：接触点穿透深度不同 ⇒ 法向冲量不对称 ⇒ 产生微小
    /// 力矩 ⇒ 摩擦据此给出微小切向冲量）。**代价是微米级的落定残余，不是滑动。**
    ///
    /// 阈值取 **3.0e-4**（实测最大值的 **4.0×** 余量），仍比「厘米级滑动」
    /// 小 **33×** —— 这条断言的用途是抓住**滑动**，不是抓住微米级数值残余。
    const DRIFT_TOL: f32 = 3.0e-4;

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
    build_pile_with(count, 0.0, 0.0, pile_cfg())
}

/// 与 [`build_pile`] 完全相同,但给每个球加上**线性 / 角阻尼**(单位 `1/s`),
/// 并允许换用别的 [`WorldConfig`]。
///
/// **`k = 0` ⇒ 逐位 no-op** —— `Solver::apply_damping` 的守卫是 `k > 0.0`
/// ⇒ 零阻尼**根本不进那个分支** ⇒ 与 [`build_pile`] 的结果**逐位相同**
/// (这条性质被 `crates/gvpe-runtime/tests/damping.rs` 的「零阻尼逐位恒等」
/// 白盒测试独立钉住)。
fn build_pile_with(count: usize, linear: f32, angular: f32, cfg: WorldConfig) -> (World, Vec<u32>) {
    const SP: f32 = 0.56;
    const NX: usize = 10;
    const NZ: usize = 10;
    const JITTER: f32 = 0.02;

    let mut world = World::new(cfg);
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
                .add_body(
                    BodyDesc::sphere(Vec3::new(px, py, pz), 0.25, 1.0)
                        .with_damping(linear, angular),
                )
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
///
/// **2026-12-24 追认（批次 I）**：上面那句「忽略原因见 `33` §9.6」指向的旧归因是
/// 「这条缺的是**阻尼**」。该归因**已被实测证伪**：阻尼能力落地后
/// （`gvpe-runtime` `KNOWN_GAPS` #13 关闭），对**同一场景**做阻尼系数单变量扫描
/// ⇒ 3 秒末入睡数**最多只到 127/500**（`k = 64`），离 500/500 差得很远
/// ⇒ **阻尼不是解药**；真阻因在**接触求解器侧的残余抖动**（能量在第 90 帧触底
/// 后回升）。本条的 `#[ignore]` **继续保留**（期望仍是「3 秒后全部入睡」），
/// 但它的**缺口归因已更正** ⇒ 详见 `33` §9.10 与 `BUILD_VERIFICATION.md` §6.5.18。
#[test]
#[ignore = "33 §2.3 要求「稳定 3 秒」；实测 3 秒末仅 66/500 入睡（能力缺口，见 33 §9.6；2026-12-24 追认：旧归因「缺的是阻尼」已被实测证伪，真阻因见 33 §9.10）"]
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

// ───────── §2.3 的阻尼生效性:守护测试 + 特征化测试 ─────────

/// **阻尼在球堆上确实生效** —— 守护测试（guard test）。
///
/// ## 这条钉的是什么
///
/// 单一变量 = **球的 `damping_linear` / `damping_angular`**(其余一律不动:
/// 同一场景、同一 [`WorldConfig`]、同一帧数)。
///
/// | 量(3 秒末 / 180 帧) | `k = 0` | `k = 64` | 变化 |
/// |---|---|---|---|
/// | 最大残余速度 | **2.4817834** m/s | **0.10086746** m/s | **降 24.6×** |
/// | 速度平方和 `Σ|v|²` | **175.859431** | **0.690461** | **降 255×** |
/// | 入睡体数 | 66 / 500 | 127 / 500 | +61 |
///
/// ## 为什么它**不是**「§2.3 达标」的证明
///
/// **实测:`k = 64` 仍然只到 127/500**,离 500/500 差得很远 ⇒ **阻尼不是 §2.3
/// 「稳定 3 秒」的解药**。这一点由下面的**特征化测试**
/// (`l1_sphere_pile_500_damping_alone_does_not_reach_stable_three_seconds`)
/// 单独钉住;本条只钉**正向**的那一半:**阻尼确实接进了生产路径,且在这个
/// 规模与这个场景确实起作用**。
///
/// ## 变异对照(硬要求:闸门必须被证明能变红)
///
/// 撤掉 `gvpe-runtime` 里 `World::substep` 对 `Solver::apply_damping` 的调用
/// ⇒ 本条的「`k = 64` 必须显著快于 `k = 0`」立刻变红 ⇒ 这道闸门真的在守
/// 「阻尼接进了生产路径」,而不是在测一个恒真的东西。
#[test]
fn l1_sphere_pile_500_damping_reduces_residual_velocity() {
    const N: usize = 500;
    const DT: f32 = 1.0 / 60.0;
    const FRAMES: usize = 180;

    // 单一变量:阻尼系数。
    let (mut world0, idx0) = build_pile_with(N, 0.0, 0.0, pile_cfg());
    let (mut world64, idx64) = build_pile_with(N, 64.0, 64.0, pile_cfg());

    for _ in 0..FRAMES {
        world0.step(DT).expect("step");
        world64.step(DT).expect("step");
    }

    let mut v0 = 0.0f32;
    for &b in &idx0 {
        let (v, _) = world0.velocity(b).expect("velocity");
        let s = v.length();
        if s > v0 {
            v0 = s;
        }
    }
    let mut v64 = 0.0f32;
    for &b in &idx64 {
        let (v, _) = world64.velocity(b).expect("velocity");
        let s = v.length();
        if s > v64 {
            v64 = s;
        }
    }

    assert!(
        v64 * 5.0 < v0,
        "加了阻尼(k=64)后最大残余速度应显著低于无阻尼 —— 实测 v64={v64} vs v0={v0} \
         ⇒ 阻尼没有接进生产路径?"
    );
    assert!(
        v64 < 0.2,
        "实测 v64 = {v64}(基线 0.10086746)—— 阻尼的效果比基线差得多"
    );
}

/// **§2.3「稳定 3 秒」在阻尼下仍不可达** —— 特征化测试（characterization
/// test，`#[ignore]`）。
///
/// ## 它钉住的是**「阻尼不是解药」**这个事实
///
/// 「§2.3 的缺口是阻尼」是仓库里**反复出现**的旧口径（`BUILD_VERIFICATION.md`
/// §6.5.12.6、`33` §9.6、`39_release_checklist.md` §1.2）。批次 G 把阻尼接进
/// 生产路径之后，这个假设就**必须被实测检验** —— 检验结果是**否定的**。
///
/// 实测（2026-12-24，`substeps = 4` / `iterations = 12` / 500 body / 晶格 +
/// 微抖动 / 带墙容器、180 帧 = 3 s、`dt = 1/60`）：
///
/// | 阻尼 `k`（`1/s`） | 3 s 末入睡 | 最大残余速度 |
/// |---|---|---|
/// | 0（默认） | 66 / 500 | 2.4817834 m/s |
/// | 1 | 71 / 500 | 1.4261125 m/s |
/// | 16 | 103 / 500 | 0.6539278 m/s |
/// | 32 | 109 / 500 | 0.33876964 m/s |
/// | **64** | **127 / 500** | **0.10086746 m/s** |
///
/// ⇒ **阻尼确实在耗散**（最大残余速度降 24.6×），但**离 500/500 差得很远**。
///
/// ## 更硬的一条证据：能量**触底后回升**
///
/// 把时间尺度拉到 600 帧（10 s）、`k = 64`：
///
/// | 帧 | 90 | 180 | 270 | 420 | 600 |
/// |---|---|---|---|---|---|
/// | `Σ|v|²` | **0.153** | 0.690 | 2.128 | **3.498** | 2.308 |
/// | 最大速度 | 0.060 | 0.101 | 0.172 | 0.196 | 0.201 |
///
/// ⇒ `Σ|v|²` 在第 90 帧**触底**（0.153）后**回升**到 3.498（**23×**），
/// 最大速度也触底后回升并稳在 **0.20 m/s** ⇒ **求解器在持续注入能量**，
/// 阻尼的耗散被抵消 ⇒ 真阻因是**接触求解器的残余抖动**，**不是耗散不足**。
///
/// ## 本条的两条断言
///
/// ① 入睡体数 **≤ 200**（实测 127/500）—— 钉住「阻尼不足以收敛」；
/// ② `Σ|v|²` 在第 90 帧触底后**回升到 2 倍以上**（实测 0.153 → 0.690，4.5×）
/// —— 钉住「求解器在注入能量」。
///
/// ## 缺陷修好后本条要翻转
///
/// 若接触求解器的抖动被修掉（能量不再回升、球堆真正收敛），本条会**变红**
/// ⇒ 那时按仓内先例把它**翻转**成守护测试并改名。
#[test]
#[ignore = "钉住「阻尼不是 §2.3『稳定 3 秒』的解药」这一当前事实；理想行为见 KNOWN_GAPS #15"]
fn l1_sphere_pile_500_damping_alone_does_not_reach_stable_three_seconds() {
    const N: usize = 500;
    const DT: f32 = 1.0 / 60.0;
    const K: f32 = 64.0;

    let (mut world, idx) = build_pile_with(N, K, K, pile_cfg());
    let mut sum_v2_at_90 = 0.0f64;
    let mut sum_v2_at_180 = 0.0f64;
    for frame in 1..=180usize {
        world.step(DT).expect("step");
        if frame != 90 && frame != 180 {
            continue;
        }
        let mut sum_v2 = 0.0f64;
        for &b in &idx {
            let (v, _) = world.velocity(b).expect("velocity");
            let s = v.length();
            // 刻意拆成两条独立语句:合写成 `sum_v2 += a * a` 会触发 clippy 的
            // `suboptimal_flops`(它建议改用 `mul_add` = 融合乘加)**改变舍入**)
            // ⇒ 会让 §9.10.3 / §9.10.4 记录的那些逐位读数失效。
            // 拆开后与合写**逐位等价**:`a * a` 仍是先算完再与 `sum_v2` 相加。
            let sq = f64::from(s) * f64::from(s);
            sum_v2 += sq;
        }
        if frame == 90 {
            sum_v2_at_90 = sum_v2;
        } else {
            sum_v2_at_180 = sum_v2;
        }
    }
    let asleep = idx
        .iter()
        .filter(|&&b| world.is_sleeping(b).unwrap_or(false))
        .count();
    assert!(
        asleep <= 200,
        "k={K} 时 3 秒末入睡数应仍远低于 500（实测 127/500）—— 若球堆真的收敛了，\
         说明「阻尼不是解药」这条结论被推翻 ⇒ 请翻转本测试并同步更新 \
         `gvpe-runtime` `KNOWN_GAPS` #15 与 `33` §9.10"
    );
    assert!(
        sum_v2_at_180 > sum_v2_at_90 * 2.0,
        "能量应在第 90 帧触底后回落，实测 frame90={sum_v2_at_90} frame180={sum_v2_at_180} \
         —— 求解器不再注入能量了？"
    );
}

// ───────── §2.3 的能量账:总能量单调下降(守护)+ 摊开到墙边(特征化) ─────────

/// **球堆的总能量（动能 + 势能）单调下降** —— 守护测试。
///
/// ## 这条钉的是什么
///
/// 「求解器在 §2.3 球堆上**持续注入能量**」这个说法（批次 I 写进 `33` §9.10
/// 与 `gvpe-runtime` `KNOWN_GAPS` #15）**已被实测证伪**。
///
/// 批次 I 只看了**动能** `Σ|v|²`：它在第 90 帧触底 0.153 后**回升**到第 420
/// 帧的 3.498 ⇒ 当时据此判定「求解器在注入能量」。本条把**势能**也算进来 ——
/// 球堆的重心在重力下**持续下降**（`pe` 单调降），势能释放的那部分**正好**
/// 补上了动能 ⇒ **总能量单调下降**。
///
/// 实测（2026-12-25，`k = 64`、`substeps = 4` / `iterations = 12`）：
///
/// | 帧 | 30 | 90 | 180 | 300 | 420 | 600 |
/// |---|---|---|---|---|---|---|
/// | `ke` | 5.657 | **0.077** | 0.345 | 1.135 | **1.749** | 1.154 |
/// | `pe` | 6382.833 | 6110.360 | 6057.285 | 5815.026 | 5417.183 | 4823.405 |
/// | **总能量** | **6388.490** | **6110.437** | **6057.630** | **5816.161** | **5418.932** | **4824.559** |
///
/// ⇒ 总能量从 6388.490 **单调降到 4824.559** ⇒ **没有能量注入**。
/// ⇒ 动能的「触底后回升」是**势能 → 动能**的转移（球堆还在压实），
/// **不是**求解器在造能量。
///
/// ## 为什么这条必须钉住
///
/// 「动能回升」与「能量注入」是两件**完全不同**的事。只测动能 ⇒ 下一个批次
/// 还会得出「求解器在注入能量」的错误结论 —— 批次 I 就这样错过了一轮。
/// ⇒ 本条把**两个观测量放在同一条测试里**(`总能量单调下降` + `动能确实回升`)，
/// 两件事不会再被混为一谈。
#[test]
fn l1_sphere_pile_500_total_energy_never_increases() {
    const N: usize = 500;
    const DT: f32 = 1.0 / 60.0;
    const G: f32 = 9.81;
    const K: f32 = 64.0;

    let cfg = WorldConfig {
        substeps: 4,
        iterations: 12,
        ..WorldConfig::default()
    };
    let (mut world, idx) = build_pile_with(N, K, K, cfg);

    let mut prev_total = f64::INFINITY;
    let mut ke_at_90 = 0.0f64;
    let mut ke_at_300 = 0.0f64;
    for frame in 1..=300usize {
        world.step(DT).expect("step");
        if !matches!(frame, 30 | 90 | 180 | 300) {
            continue;
        }
        let mut ke = 0.0f64;
        let mut pe = 0.0f64;
        for &b in &idx {
            let (v, _) = world.velocity(b).expect("velocity");
            let (p, _) = world.transform(b).expect("transform");
            let s = v.length();
            // 刻意拆成两条独立语句：`ke += a * b` 会触发 clippy `suboptimal_flops`，
            // 而它建议的 `mul_add`（融合乘加）**会改变舍入** ⇒ 让本文档记录的
            // 逐位读数失效 ⇒ 不用 `mul_add`，只把乘法结果落到临时变量再累加。
            let half_sq = 0.5 * f64::from(s) * f64::from(s);
            ke += half_sq;
            let g_y = f64::from(G) * f64::from(p.y);
            pe += g_y;
        }
        let total = ke + pe;
        assert!(
            total < prev_total,
            "第 {frame} 帧的总能量(动能+势能)不该高于上一个采样点：实测 {total} vs {prev_total} \
             —— 求解器真的在注入能量了？（**动能单独回升是势能释放，不是注入**）"
        );
        prev_total = total;
        if frame == 90 {
            ke_at_90 = ke;
        }
        if frame == 300 {
            ke_at_300 = ke;
        }
    }

    // 动能**确实**在触底后回升 —— 这正是批次 I 误判成「能量注入」的那个现象。
    // 把它和上面的「总能量单调下降」钉在**同一条**测试里 ⇒ 两件事不会再被混谈。
    assert!(
        ke_at_300 > ke_at_90 * 2.0,
        "动能应在第 90 帧触底后回升（实测 ke90={ke_at_90} ke300={ke_at_300}）—— \
         若它不再回升，说明球堆的压实过程变了，本条的读数需重新采集"
    );
}

/// **球堆会摊开到容器墙边** —— 特征化测试（characterization test，`#[ignore]`）。
///
/// ## 它钉住的是「§2.3 为什么达不到」的那条**几何**事实
///
/// 球堆不是「不收敛」，而是**沉降 / 铺开的过程本身就要好几秒**：实测它的
/// **水平跨度**从 5.31 m 一路涨到 **11.50 m**（= 容器内宽，撞墙为止），
/// 而「3 秒末 500 个球全部入睡」要求 500 个球都低于 0.01 m/s 达 10 帧。
///
/// 实测（2026-12-25，**无阻尼**，`substeps = 4` / `iterations = 12`）：
///
/// | 帧 | 30 | 90 | 180 | 300 | 600 |
/// |---|---|---|---|---|---|
/// | 水平跨度 `span_x` (m) | 5.3114 | 9.0373 | **11.5001** | 11.5003 | 11.5000 |
/// | 平均高度 `y_avg` (m) | 1.2198 | 0.6641 | 0.4508 | 0.4156 | 0.4092 |
/// | 入睡数 | 66 | 66 | 66 | 66 | 91 |
///
/// ⇒ 摊开在第 180~300 帧之间**撞墙完成** ⇒ **「3 秒稳定」与「摊开尚未完成」
/// 直接冲突**。⇒ 这是 §2.3 不可达的**几何**原因,不是数值原因。
///
/// ## ⚠️ 批次 I 曾把这个现象误判成「求解器在持续注入能量」
///
/// 那是**只看动能**得出的结论;加上势能后总能量是**单调下降**的
/// ⇒ 见同文件的 `l1_sphere_pile_500_total_energy_never_increases`。
///
/// ## 缺陷修好后本条要翻转
///
/// 若「3 秒稳定」真的达成(球堆在 3 秒内就摊开并静止),本条会**变红**
/// ⇒ 那时按仓内先例把它**翻转**成守护测试并改名。
#[test]
#[ignore = "钉住「球堆摊开到撞墙要到第 180~300 帧」这一当前事实；理想行为见 KNOWN_GAPS #15"]
fn l1_sphere_pile_500_spreads_until_it_hits_the_container_walls() {
    const N: usize = 500;
    const DT: f32 = 1.0 / 60.0;

    let cfg = WorldConfig {
        substeps: 4,
        iterations: 12,
        ..WorldConfig::default()
    };
    let (mut world, idx) = build_pile_with(N, 0.0, 0.0, cfg);

    let mut span_x_at_30 = 0.0f32;
    let mut span_x_at_300 = 0.0f32;
    for frame in 1..=300usize {
        world.step(DT).expect("step");
        if !matches!(frame, 30 | 300) {
            continue;
        }
        let mut min_x = f32::MAX;
        let mut max_x = f32::MIN;
        for &b in &idx {
            let (p, _) = world.transform(b).expect("transform");
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
        }
        let span = max_x - min_x;
        if frame == 30 {
            span_x_at_30 = span;
        } else {
            span_x_at_300 = span;
        }
    }

    assert!(
        span_x_at_30 < 5.5,
        "第 30 帧时球堆还没摊开（实测水平跨度 {span_x_at_30} m）—— \
         初始布点变了？本条的读数需重新采集"
    );
    assert!(
        span_x_at_300 > 11.0,
        "第 300 帧时球堆应已摊开到撞墙（实测水平跨度 {span_x_at_300} m）—— \
         球堆不再摊开了？「§2.3 不可达是几何原因」这条判断需要重新核实"
    );
}

// ───────── 静态体相接 ⇒ 整帧失败的守护测试 ─────────

/// **两个静态体恰好相接 ⇒ 帧循环**照常**跑得起来**（守护测试）。
///
/// ## 这条曾经是「特征化测试」，现在翻转成「守护测试」
///
/// 它最初断言的是**当前的缺陷行为**（「相切的静态体让整帧失败」），因此带
/// `#[ignore]`。缺陷修好后本条翻转：断言「**不再**整帧失败」—— 修法一旦被
/// 回退，本条立刻变红。
///
/// ## 现象（实测，2026-12-21，修复**前**）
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
/// ## 修法（2026-12-24 落地，关闭 `KNOWN_GAPS` #11）
///
/// **在运行时窄相就不为「两端都静态」的候选对产生流形**
/// （`World::narrow_phase` ⇒ `World::both_static`，与 `joint_linked` 同款）。
///
/// **为什么该在运行时而不是求解器**:静态体不可动 ⇒ 两者的接触约束**永远
/// 无法被满足** ⇒ 这条约束**没有物理意义**（行业标准:主流引擎同样不把两个
/// 都不可动的体放进碰撞对）。而「两块静态盒恰好相切」是**正常搭景手法**
/// ——「地面由两块方砖拼成」「容器由四块板拼成」「L 形墙用两块拼」都会产生
/// 静态-静态接触 ⇒ 让它们整帧 `Err` 是不能接受的。
///
/// **原登记的三条修法（2026-12-21 的原文口径）** —— (a) 宽相判据改**严格**
/// 不等号(会改 pair 集合 ⇒ 改行序 ⇒ 需重录 123 个逐位黄金常量);(b) 窄相丢弃
/// 静态-静态流形(与 `gvpe-solver` 的刻意设计**直接冲突**);(c) `add_body` 期
/// 前置校验(静态体是**逐对**关系,单体校验查不出来)⇒ 三条**都没走**;
/// 本批走的是**第四条**(运行时窄相跳过该对):**既有数值不用重录**、
/// **求解器的 API 语义一字未动** ⇒ 拍板的**前提不复存在**(裁定原文保留在
/// `BUILD_VERIFICATION.md` §6.5.7.5,**最终确认权仍在发布负责人**)。
///
/// **求解器侧一个字没动** —— 它的「静态+静态 ⇒ 报错」设计原样保留（低层
/// 组件无法知道调用方的意图；是**运行时**决定「这种对不需要接触」）。
///
/// **数值零变化**:黄金场景（`golden_island_fanout` / `golden_split_regression`）
/// 的两个静态体相距 20 m ⇒ 本条过滤**不产生任何接触行** ⇒ 234 个逐位黄金
/// 常量**一个字节都没改**（实测全绿）。
///
/// ## 变异对照
///
/// 删掉窄相里的 `both_static` 过滤 ⇒ 本条实测**立刻变红**（帧又失败）⇒
/// 这道闸门真的在守这个修复。
#[test]
fn static_bodies_touching_each_other_no_longer_abort_the_frame() {
    let mut world = World::new(pile_cfg());
    // 两块静态盒：x 方向刚好相切于 x = 0。
    world
        .add_body(wall(Vec3::new(-5.0, 3.0, 0.0), Vec3::new(5.0, 3.0, 1.0)))
        .expect("左板");
    world
        .add_body(wall(Vec3::new(5.0, 3.0, 0.0), Vec3::new(5.0, 3.0, 1.0)))
        .expect("右板");
    // 修复前：第 0 帧就 `Err(StepFailed(DegenerateJacobian))`。
    // 修复后：整帧正常跑完。
    for _ in 0..180 {
        world
            .step(1.0 / 60.0)
            .expect("相切的静态体不应再让整帧失败");
    }
}

/// **两个静态体互相穿透**同样不再让整帧失败（`KNOWN_GAPS` #11 的另一半）。
///
/// **为什么这一条也要钉**:修法是「静态-静态对不产生接触」⇒ 它对**相切**与
/// **互穿**一视同仁。而「用两块互相重叠的静态盒拼 L 形墙 / 拼地面」同样是
/// 正常搭景手法 ⇒ 若修法只放过「零穿透」那种，多半已经把这条场景堵死了。
///
/// **代价（如实登记）**:静态体**互相穿透**这个「场景搭错了」的信号，从
/// 「整帧 `Err`」变成了「安静地被忽略」。取舍理由:① 互穿静态体在物理上同样
/// 不可能靠求解器解决（两个都不可动）;② 报错消息「约束 Jacobian 退化」
/// 并不指向真正的成因;③ 行业标准引擎同样静默忽略。
#[test]
fn overlapping_static_bodies_no_longer_abort_the_frame() {
    let mut world = World::new(pile_cfg());
    // 左板 x∈[-10, 0]、右板 x∈[-4, 6] ⇒ **互穿 4 m**（x∈[-4, 0]）。
    //
    // ⚠️ 首版把右板放在 x = 9 ⇒ 它与左板**相隔 4 m**（不接触）⇒ 那条测试
    // 根本没测到「互穿」⇒ 删掉过滤后它照样绿。**几何必须自己算一遍。**
    world
        .add_body(wall(Vec3::new(-5.0, 3.0, 0.0), Vec3::new(5.0, 3.0, 1.0)))
        .expect("左板");
    world
        .add_body(wall(Vec3::new(1.0, 3.0, 0.0), Vec3::new(5.0, 3.0, 1.0)))
        .expect("右板");
    for _ in 0..180 {
        world
            .step(1.0 / 60.0)
            .expect("互穿的静态体不应再让整帧失败");
    }
}

/// **过滤是「逐对」的**:场景里**同时**存在静态-静态对与静态-动态对时,
/// **静态-动态那一对照常产生接触**。
///
/// 这条钉的是「过滤的作用域」:若把过滤写错成「**这个场景**里凡有静态体
/// 参与就都不产生接触」,球会穿过地面 ⇒ 本条立刻变红。
///
/// **与下一条的区别**:本条的场景**含**静态-静态对（两块相切的墙）⇒ 删掉
/// 过滤后本条也会变红（但**原因不同**:是帧因静态-静态对而失败,不是球没
/// 接地）。纯「反面钉子」是下一条。
///
/// 实测：半径 0.5 的球从 `y = 0.6` 落到 `y ≈ 0.5`（静态地面顶面在 `y = 0`），
/// 与 `src/tests.rs` 的 `box_stack_converges_to_analytic_heights` 同量级。
#[test]
fn static_dynamic_contacts_still_work_while_static_pairs_are_filtered() {
    let mut world = World::new(pile_cfg());
    // 静态地面（顶面 y = 0）。
    world.add_body(ground(10.0)).expect("地面");
    // 两块相切的静态墙（它们之间的接触必须被跳过，但不能影响别的接触）。
    //
    // **墙放在 z = 5**:墙的 z 范围是 `[4, 6]`,而球在 z = 0 ⇒ 球不会嵌进墙里
    // （首版把球放在 x = 0,正好是两块墙的**接缝**,球被两墙夹住弹飞到
    // `y = 4.34` —— 是**场景搭错**,不是过滤过头）。
    // 墙底边在 y = 0 = 地面顶面 ⇒ 场景里同时存在三类对:
    // 「墙-墙相切」「墙-地相切」「球-地接触」。
    world
        .add_body(wall(Vec3::new(-5.0, 3.0, 5.0), Vec3::new(5.0, 3.0, 1.0)))
        .expect("左板");
    world
        .add_body(wall(Vec3::new(5.0, 3.0, 5.0), Vec3::new(5.0, 3.0, 1.0)))
        .expect("右板");
    // 一颗球落在静态地面上。
    let ball = world
        .add_body(BodyDesc::sphere(Vec3::new(0.0, 0.6, 0.0), 0.5, 1.0))
        .expect("球");

    for _ in 0..180 {
        world.step(1.0 / 60.0).expect("不应失败");
    }
    let (p, _) = world.transform(ball).expect("transform");
    assert!(
        (p.y - 0.5).abs() <= 2.0e-3,
        "球应静置在地面顶面上（实测 y ≈ 0.5），实际 y = {} —— 静态-动态的接触被误过滤了？",
        p.y
    );
}

/// **纯「反面钉子」**:场景里**只有**静态-动态接触时,过滤**一个字都不能碰**。
///
/// 这条与上一条的区别:本条的场景**不含任何静态-静态对**（只有一块静态地面
/// 与一颗动态球）⇒ 删掉窄相里的 `both_static` 过滤后,本条**仍然绿**
/// （实测:变异对照时本条未出现在失败列表里）⇒ 它钉的不是「修复在不在」,
/// 而是「**过滤没有过头**」。
///
/// **谁会让它变红**:把过滤写错成「凡有静态体参与的候选对都跳过」⇒ 球穿过
/// 地面、一直往下掉 ⇒ 本条立刻变红。
#[test]
fn static_dynamic_contacts_are_not_filtered() {
    let mut world = World::new(pile_cfg());
    world.add_body(ground(10.0)).expect("地面");
    let ball = world
        .add_body(BodyDesc::sphere(Vec3::new(0.0, 0.6, 0.0), 0.5, 1.0))
        .expect("球");

    for _ in 0..180 {
        world.step(1.0 / 60.0).expect("不应失败");
    }
    let (p, _) = world.transform(ball).expect("transform");
    assert!(
        (p.y - 0.5).abs() <= 2.0e-3,
        "球应静置在地面顶面上（实测 y ≈ 0.5），实际 y = {} —— 静态-动态的接触被误过滤了？",
        p.y
    );
}

/// 同一场景**留出 0.2 m 间隙**后应当正常 —— 这是上面那条缺陷的**可用绕法**。
///
/// 实测：间隙 0.2 m 时 180 帧全部正常，退出码 0。
///
/// **（2026-12-24 追认：这条缝现在**不再必需**）** —— 批次 H 关闭了
/// `KNOWN_GAPS` #11（运行时窄相跳过「两端都静态」的候选对）⇒ 静态盒**相切**
/// 与**互穿**都不再让整帧失败。上面那句「这是上面那条缺陷的**可用绕法**」
/// 是**当时的真实定位**，原文保留；**本条仍然有效、仍然在跑**（它钉的是
/// 「留缝的场景照常正常」），但它**不再**是跑通该场景的**必需条件**。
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

// ───────── §2.4 Jointed Pendulum：铰链关节的可执行锚点 ─────────

/// 均质长方体（薄杆）的惯量对角（`m/3 · (b²+c², a²+c², a²+b²)`）。
///
/// `BodyDesc::cube` 只给**立方体**的惯量，而摆锤是**薄杆**（三轴半尺寸不等），
/// 惯量必须按长方体公式填 —— 否则摆的能量账会算错（周期也随之偏）。
// `suboptimal_flops` 会建议把 `mass * (b*b + c*c) / 3.0` 改成
// `c.mul_add(c, ...)` —— 但 `mul_add` 是**融合乘加**，舍入结果与本文件
// 记录的实测读数（惯量 ⇒ 摆的周期 ⇒ 能量漂移 `0.17195375`）**逐位不同**;
// 改成 mul_add 就变成在比「融合 vs 非融合」，不是同一件事。故显式豁免
// （与 `crates/gvpe-dynamics/tests/timestepper_regression.rs` 同口径）。
#[allow(clippy::suboptimal_flops)]
fn box_inertia(half_extents: Vec3, mass: f32) -> [f32; 3] {
    if mass <= 0.0 {
        return [0.0; 3];
    }
    let (a, b, c) = (half_extents.x, half_extents.y, half_extents.z);
    [
        mass * (b * b + c * c) / 3.0,
        mass * (a * a + c * c) / 3.0,
        mass * (a * a + b * b) / 3.0,
    ]
}

/// 薄杆（长方体）描述。
fn rod(position: Vec3, half_extents: Vec3, mass: f32) -> BodyDesc {
    BodyDesc {
        shape: ShapeSpec::box3(half_extents),
        position,
        rotation: Quat::IDENTITY,
        mass,
        inertia_diag: box_inertia(half_extents, mass),
        lin_vel: Vec3::ZERO,
        ang_vel: Vec3::ZERO,
        damping_linear: 0.0,
        damping_angular: 0.0,
    }
}

/// 静态的「锚」（铰链的安装座）：枢轴点在盒子正下方 `half_extent` 处。
fn mount(position: Vec3, half_extent: f32) -> BodyDesc {
    rod(position, Vec3::splat(half_extent), 0.0)
}

/// 单个动态薄杆的机械能（动能 + 重势能）。
///
/// 势能取 `m · g · y`（`g = 9.81`，重力沿 `-y`）⇒ 初始水平位姿时势能为 0。
/// **能量账是「摆动符合单摆物理」的可执行判据**：无阻尼的理想摆动总能量应当
/// 守恒，求解器的数值耗散与 Baumgarte 位置修正是唯一的偏差来源。
// `suboptimal_flops` 同 `box_inertia` 的理由：能量漂移的实测读数
// （`0.17195375`）依赖这里的算术**逐位不变**，故不改写成 `mul_add`。
#[allow(clippy::suboptimal_flops)]
fn rod_energy(position: Vec3, lin_vel: Vec3, ang_vel: Vec3, inertia: [f32; 3], mass: f32) -> f32 {
    let ke_lin = 0.5 * mass * lin_vel.length_squared();
    let ke_ang = 0.5
        * (inertia[0] * ang_vel.x * ang_vel.x
            + inertia[1] * ang_vel.y * ang_vel.y
            + inertia[2] * ang_vel.z * ang_vel.z);
    ke_lin + ke_ang + mass * 9.81 * position.y
}

/// L1 §2.4 Jointed Pendulum —— 铰链关节（`JointKind::Hinge`）的可执行锚点。
///
/// ## 场景（`33_typical_game_scenarios.md` §2.4）
///
/// 「2 段 box 用 hinge joint 连接，从水平位置释放」+「3 body（2 段 + 锚）」
/// +「摆动符合单摆物理」。
///
/// ## 几何
///
/// - **锚**（静态盒，半尺寸 0.1）挂在 `(0, 0.2, 0)`，枢轴点在其正下方
///   `(0, 0, 0)`；
/// - **第 1 段**（薄杆，半尺寸 `(0.5, 0.05, 0.05)`，质量 `1.0`）水平伸在
///   `x ∈ [0, 1]`；
/// - **第 2 段**（同几何，质量 `0.5`）水平伸在 `x ∈ [1, 2]`；
/// - **两个铰链**：锚↔第 1 段（枢轴 `(0,0,0)`）、第 1 段↔第 2 段（枢轴
///   `(1,0,0)`），铰链轴都是**局部 Z** ⇒ 摆动平面 = **XY 平面**。
///
/// **没有地面**：摆锤要荡到 `y ≈ -1.5`，放地面会把它挡住。
///
/// ## 为什么第 2 段的质量取 `0.5`（实测依据，不是拍脑袋）
///
/// 「多关节链」在当前求解器下**只是条件稳定**（既有缺陷，见 `gvpe-runtime`
/// `KNOWN_GAPS` #14）：末段与首段的质量比落在稳定窗口内才不发散。
///
/// **（2026-12-23 追认）**：上面这两行是**修前**读数 —— 缺陷
/// （`gvpe-runtime` `KNOWN_GAPS` #14）**已关闭**，根因是求解器形态
/// （行内循环原先是**块 Jacobi** ⇒ 同轮所有行看到同一份速度），已改为逐行
/// flush 的**真 Gauss–Seidel**；修后 `m2 / m1` **8 档全部不再发散**
/// ⇒ **「稳定窗口」这个概念本身不存在了**（修后实测表见下方追认块）。
/// **实测（`substeps = 4` / `iterations = 12`，600 帧）**：
///
/// | `m2 / m1` | 结果 | 最大枢轴间隙 | 能量漂移 |
/// |---|---|---|---|
/// | `0.05` | 发散 | `1.12e0` m | `4162 J` |
/// | `0.10` | 发散 | `7.10e-1` m | `545 J` |
/// | `0.15` | 发散 | `4.90e-1` m | `76.8 J` |
/// | `0.20` | 发散 | `7.57e-1` m | `350 J` |
/// | `0.25` | 发散 | `3.45e-1` m | `210 J` |
/// | **`0.30`** | **稳定** | `3.11e-3` m | `0.196 J` |
/// | **`0.50`** | **稳定** | `2.19e-3` m | `0.177 J` |
/// | `1.00`（等质量） | 发散 | `1.09e-2` m | — |
///
/// 本锚点取 **`m2 / m1 = 0.5`**（2:1 的质量比在真实摆里也是常见设计），
/// 落在稳定窗口**中部**、两侧都还有余量。等质量那一档（`33` 字面读法最自然的
/// 那一档）由 [`l1_jointed_pendulum_equal_mass_chain_stays_stable`] 守护测试
/// 钉住。**这不是把判据放宽到通过**：断言阈值来自实测（见上表），
/// 而缺陷本身**登记在案**、并有独立的守护测试守着。
///
/// **（2026-12-23 追认）**：`m2 / m1 = 0.5` 这个**取值未变**，但**理由变了**
/// —— 不再是「落在稳定窗口中部、两侧有余量」（修后已无窗口可言），而是
/// 「2:1 是真实摆的常见设计，修后同样稳定」；「缺陷本身**登记在案**」这句
/// 也**已过期**（#14 **已关闭**），现在**没有任何质量比会发散**。
///
/// **（2026-12-23 追认）「质量比窗口」这件事本身已经不存在了** —— 缺陷
/// （`gvpe-runtime` `KNOWN_GAPS` #14）关闭后，**全部质量比都不再发散**。
/// 下面这张表是**修后**的实测（600 帧，同一场景，`m2 / m1` 逐档扫）：
///
/// | `m2 / m1` | 修前 | 修后发散帧 | 修后最大枢轴间隙 | 修后能量漂移（有符号） |
/// |---|---|---|---|---|
/// | `0.05` | 发散（`1.12e0` m） | **无** | `5.86e-3` m | `-3.144` J |
/// | `0.10` | 发散（`7.10e-1` m） | **无** | `3.19e-3` m | `-1.302` J |
/// | `0.15` | 发散（`4.90e-1` m） | **无** | `5.07e-3` m | `-2.738` J |
/// | `0.20` | 发散（`7.57e-1` m） | **无** | `5.14e-3` m | `-1.881` J |
/// | `0.25` | 发散（`3.45e-1` m） | **无** | `4.60e-3` m | `-3.542` J |
/// | `0.30` | 稳定（`3.11e-3` m） | **无** | `3.10e-3` m | `-0.191` J |
/// | **`0.50`** | 稳定（`2.19e-3` m） | **无** | `2.18e-3` m | `-0.174` J |
/// | `1.00`（等质量） | 发散（`1.09e-2` m） | **无** | `4.32e-3` m | `-0.684` J |
///
/// 能量漂移的**符号一律为负** ⇒ 是**耗散**（数值软约束吃掉的能量）、
/// **不是注入** —— 与修前「单帧注入 +15.75 J」的形态完全不同。
///
/// 本锚点的口径**未改**（仍是 `m2 / m1 = 0.5`，断言阈值也仍然成立）。
/// 但「因为窗口窄才只能取 0.5」这个**理由已经过时** —— 现在取 0.5 只是
/// 「2:1 的质量比在真实摆里常见」，不再是因为别的档会炸。
///
/// ## 「最终静止」为什么不在断言里
///
/// `33` §2.4 写「摆动符合单摆物理；最终静止」。**后半句当前不可达**：
/// `gvpe-runtime` / `gvpe-solver` 这条生产路径**全仓没有任何阻尼参数**
/// （`BodyDesc` 无阻尼字段、`World::step` 不施加阻尼；`gvpe-dynamics` 的
/// `apply_damping` 与 FFI 的 `GVPE_STEP_FLAG_APPLY_DAMPING` 走的是**另一条**
/// 积分路径，不经过关节求解器）⇒ 理想摆会永远摆下去。**这本身是正确的物理**，
/// 缺的是阻尼能力而不是铰链能力，已登记为独立缺口（`KNOWN_GAPS` #13）。
///
/// **（2026-12-23 追认，上文原文保留，事实以本块为准）**：上面说的「不可达」是
/// **修前**的状态 —— 阻尼能力已接进生产路径（`gvpe-runtime` `KNOWN_GAPS` #13
/// **已关闭**）：`BodyDesc` 新增 `damping_linear` / `damping_angular`（单位
/// `1/s`，**默认 `0.0`**），`World::substep` 在**约束求解之前**按
/// `v *= 1/(1+k·dt)` 施加 ⇒ **「最终静止」现在可达**（实测见
/// `crates/gvpe-runtime/tests/damping.rs`）。
///
/// **本文件这条锚点的口径不变**：它仍然是**无阻尼的对照组** —— 断言「摆动
/// 符合单摆物理」（理想摆能量守恒）。「最终静止」由那个新文件里的**带阻尼**
/// 场景单独断言（同一场景、**只改阻尼系数**的单变量对照）⇒ 两条合起来才是
/// §2.4 的完整兑现。
#[test]
// `too_many_lines` 豁免：本条是 §2.4 的**单一场景锚点**，体量来自「构造 →
// 逐帧测量 → 逐条断言」这条**直线流程**（测量循环里每个量都要现场取样，
// 拆成辅助函数反而让「哪个读数对应哪条断言」对不上号）。
#[allow(clippy::too_many_lines)]
fn l1_jointed_pendulum_swings_in_a_plane() {
    const DT: f32 = 1.0 / 60.0;
    const FRAMES: usize = 600; // 600 × (1/60) s = 10 s
    const MASS1: f32 = 1.0;
    const MASS2: f32 = 0.5;
    const HALF: Vec3 = Vec3::new(0.5, 0.05, 0.05);

    let mut world = World::new(pile_cfg());

    // 3 body：锚（静态）+ 两段薄杆。
    // `add_body` 返回**稠密索引**（u32），而关节要的是 `BodyHandle`
    // ⇒ 用 `world.handle(稠密索引)` 换（句柄带 generation 校验，更安全）。
    let anchor_idx = world
        .add_body(mount(Vec3::new(0.0, 0.2, 0.0), 0.1))
        .expect("锚");
    let seg1_idx = world
        .add_body(rod(Vec3::new(0.5, 0.0, 0.0), HALF, MASS1))
        .expect("第 1 段");
    let seg2_idx = world
        .add_body(rod(Vec3::new(1.5, 0.0, 0.0), HALF, MASS2))
        .expect("第 2 段");
    let anchor = world.handle(anchor_idx).expect("锚句柄");
    let seg1 = world.handle(seg1_idx).expect("第 1 段句柄");
    let seg2 = world.handle(seg2_idx).expect("第 2 段句柄");

    // 铰链 1：锚 ↔ 第 1 段，枢轴 (0, 0, 0)，轴 = 局部 Z。
    world
        .add_joint(JointSpec::Hinge {
            body_a: anchor,
            body_b: seg1,
            anchor_a: Vec3::new(0.0, -0.2, 0.0),
            anchor_b: Vec3::new(-0.5, 0.0, 0.0),
            axis: Vec3::Z,
            compliance: 0.0,
        })
        .expect("铰链 1");
    // 铰链 2：第 1 段 ↔ 第 2 段，枢轴 (1, 0, 0)，轴 = 局部 Z。
    world
        .add_joint(JointSpec::Hinge {
            body_a: seg1,
            body_b: seg2,
            anchor_a: Vec3::new(0.5, 0.0, 0.0),
            anchor_b: Vec3::new(-0.5, 0.0, 0.0),
            axis: Vec3::Z,
            compliance: 0.0,
        })
        .expect("铰链 2");

    // 两个铰链各自的「本地锚点 → 世界点」映射（用来量枢轴是否还咬合）。
    // 这里用**稠密索引**（`transform` 的入参类型），句柄只在 `add_joint` 处用。
    let pivots = [
        (
            anchor_idx,
            Vec3::new(0.0, -0.2, 0.0),
            seg1_idx,
            Vec3::new(-0.5, 0.0, 0.0),
        ),
        (
            seg1_idx,
            Vec3::new(0.5, 0.0, 0.0),
            seg2_idx,
            Vec3::new(-0.5, 0.0, 0.0),
        ),
    ];
    let segments = [(seg1_idx, MASS1), (seg2_idx, MASS2)];
    let inertia = box_inertia(HALF, MASS1);
    let inertia2 = box_inertia(HALF, MASS2);

    let mut worst_pivot_gap: f32 = 0.0;
    let mut worst_out_of_plane: f32 = 0.0;
    let mut worst_out_of_plane_spin: f32 = 0.0;
    let mut lowest = f32::INFINITY;
    let mut worst_energy_drift: f32 = 0.0;
    let mut energy0 = 0.0_f32;
    let mut last_stats = None;

    for frame in 0..FRAMES {
        last_stats = Some(world.step(DT).expect("step"));
        for (a, la, b, lb) in pivots {
            let (pa, ra) = world.transform(a).expect("transform");
            let (pb, rb) = world.transform(b).expect("transform");
            let wa = pa + ra.rotate_vec3(la);
            let wb = pb + rb.rotate_vec3(lb);
            let gap = (wa - wb).length();
            if gap > worst_pivot_gap {
                worst_pivot_gap = gap;
            }
        }
        // 能量账：两段杆的动能 + 势能之和（锚是静态体，不参与）。
        let mut energy = 0.0;
        for &(body, mass) in &segments {
            let (p, _) = world.transform(body).expect("transform");
            let (v, w) = world.velocity(body).expect("velocity");
            let inertia_i = if mass == MASS1 { inertia } else { inertia2 };
            energy += rod_energy(p, v, w, inertia_i, mass);
            let off = p.z.abs();
            if off > worst_out_of_plane {
                worst_out_of_plane = off;
            }
            if p.y < lowest {
                lowest = p.y;
            }
        }
        // 面外自转（绕杆长轴 X）必须被铰链压住 —— 铰链只放开「绕轴 Z」那一个。
        let (_, w1) = world.velocity(seg1_idx).expect("velocity");
        if w1.x.abs() > worst_out_of_plane_spin {
            worst_out_of_plane_spin = w1.x.abs();
        }
        if frame == 0 {
            energy0 = energy;
        }
        // 漂移 = |E(t) - E(0)|（初始为静止水平释放 ⇒ E(0) ≈ 0）。
        let drift = (energy - energy0).abs();
        if drift > worst_energy_drift {
            worst_energy_drift = drift;
        }
    }
    let stats = last_stats.expect("至少跑过一帧");

    println!(
        "PROBE worst_pivot_gap={worst_pivot_gap} worst_out_of_plane={worst_out_of_plane} \
         worst_oop_spin={worst_out_of_plane_spin} lowest_y={lowest} \
         worst_energy_drift={worst_energy_drift} rows={} joints={} manifolds={} rb={} clamp={}",
        stats.constraint_rows,
        stats.joint_rows,
        stats.contact_manifolds,
        stats.guard_rollbacks,
        stats.speed_clamps,
    );

    // ① 铰链必须咬合：两个铰链的枢轴点始终重合（实测 2.19e-3 m）。
    assert!(
        worst_pivot_gap <= 1.0e-2,
        "铰链枢轴脱开：最大间隙 {worst_pivot_gap} m（应 ≤ 1e-2）"
    );
    // ② 摆动必须留在 XY 平面内（实测 0.0 —— 全程没有面外激励）。
    //
    // **这条是「场景不变量」而不是「铰链能力的证明」**：本场景没有任何面外
    // 激励，位置自然留在平面内。**铰链锁住面外两个角自由度的真正判据**在
    // `crates/gvpe-runtime/tests/hinge_joint.rs` 的
    // `hinge_locks_out_of_plane_rotation`（注入面外自转并要求它被压到 0）。
    assert!(
        worst_out_of_plane <= 1.0e-4,
        "摆动跑出 XY 平面：最大面外偏移 {worst_out_of_plane} m（应 ≤ 1e-4）"
    );
    // ③ 面外角速度必须保持为 0（铰链锁住面外两个角自由度的场景内不变量）。
    assert!(
        worst_out_of_plane_spin <= 1.0e-3,
        "铰链没锁住面外角自由度：残余 ω_x = {worst_out_of_plane_spin} rad/s（应 ≤ 1e-3）"
    );
    // ④ 必须在重力作用下真的荡下去（实测最低点 y = -1.5026）。
    assert!(
        lowest <= -1.0,
        "摆锤没有荡下去：最低点 y = {lowest}（从水平释放应 ≤ -1.0）"
    );
    // ⑤ 能量守恒（无阻尼的理想摆不应凭空获得能量；实测漂移 0.177 J）。
    assert!(
        worst_energy_drift <= 0.5,
        "总能量漂移过大：{worst_energy_drift} J（应 ≤ 0.5 J）"
    );
    // ⑥ 数值健康。
    assert_eq!(stats.guard_rollbacks, 0, "发散守卫不应回滚任何体");
    assert_eq!(stats.speed_clamps, 0, "限速不应触发");
    for body in [anchor_idx, seg1_idx, seg2_idx] {
        let (p, _) = world.transform(body).expect("transform");
        let (v, w) = world.velocity(body).expect("velocity");
        assert!(
            p.x.is_finite() && p.y.is_finite() && p.z.is_finite(),
            "位姿出现 NaN / Inf：p = {p:?}"
        );
        assert!(
            v.x.is_finite() && v.y.is_finite() && v.z.is_finite(),
            "线速度出现 NaN / Inf：v = {v:?}"
        );
        assert!(
            w.x.is_finite() && w.y.is_finite() && w.z.is_finite(),
            "角速度出现 NaN / Inf：w = {w:?}"
        );
    }
}

/// **等质量**双段链**保持稳定** —— 守护测试（guard test）。
///
/// ## 这条曾经是「特征化测试」，现在翻转成「守护测试」
///
/// 它最初断言的是**当前的缺陷行为**（「等质量双段链会发散」），因此带
/// `#[ignore]`（仓里同类先例：`static_bodies_touching_each_other_abort_the_frame`、
/// `tests/known_gap_rotated_body_instability.rs`）。缺陷修好后本条翻转：
/// 断言「等质量链**不再**发散」—— 修法一旦被回退，本条立刻变红。
///
/// **（2026-12-24 追认：上面引用的那条先例已改名）** —— 批次 H 关闭了
/// `KNOWN_GAPS` #11（运行时窄相跳过「两端都静态」的候选对）⇒ 那条特征化
/// 测试已**翻转**成守护测试并改名为
/// `static_bodies_touching_each_other_no_longer_abort_the_frame`
/// （**不再带 `#[ignore]`**）。上面那句「仓里同类先例：…」是**当时的真实
/// 状态**，原文保留。**本条自身**（等质量链）的翻转与改名不受影响。
///
/// ## 根因与修法（2026-12-22 实测定位、落地）
///
/// 根因**不在关节**，而在 `gvpe-solver` 的**求解器形态**：`solve_rows` 的行内
/// 循环原先是**块 Jacobi** —— 一行解出来的冲量只累加进 scratch、**当轮不改
/// 速度** ⇒ 同一轮迭代里**所有行看到同一份速度**。这与求解器与 `gvpe-runtime`
/// 文档声称的「按行序做 Gauss–Seidel 扫描」**不符**。
///
/// 链场景是它的最短触发路径：中间体同时被两组关节行耦合，同轮里两组修正按
/// 同一份（过时的）速度各算各的 ⇒ 互相打架 ⇒ 振荡发散。
///
/// **修法**：行内逐行 flush（`Solver::flush_row_bodies`）⇒ 冲量立刻落到速度上
/// ⇒ 真正逐行顺序的 Gauss–Seidel。
///
/// ## 变异对照
///
/// 删掉 `solve_rows` 行内循环里的 `flush_row_bodies` 调用 ⇒ 本条实测
/// `worst_pivot_gap` 越过 `1e-2 m` ⇒ **变红**。
///
/// ## 实测（`substeps = 4` / `iterations = 12`，180 帧）
///
/// 修前：第 **21** 帧枢轴间隙越过 `1e-2 m` 并继续发散（180 帧末
/// `worst_pivot_gap = 1.39e19 m`、`lowest_y = -1.36e11 m`）。
/// 修后：见本测试的 `PROBE` 输出。
#[test]
// `too_many_lines` 豁免：本条是「等质量链**必须**稳定」的**单一守护场景**,
// 体量来自「构造 → 逐帧测量 → 逐条断言」这条**直线流程**(与同文件 §2.4 锚点
// `l1_jointed_pendulum_swings_in_a_plane` 同口径);拆成辅助函数反而让
// 「哪个读数对应哪条断言」对不上号。
#[allow(clippy::too_many_lines)]
fn l1_jointed_pendulum_equal_mass_chain_stays_stable() {
    const DT: f32 = 1.0 / 60.0;
    const HALF: Vec3 = Vec3::new(0.5, 0.05, 0.05);
    const FRAMES: usize = 180;

    let mut world = World::new(pile_cfg());
    let anchor_idx = world
        .add_body(mount(Vec3::new(0.0, 0.2, 0.0), 0.1))
        .expect("锚");
    let seg1_idx = world
        .add_body(rod(Vec3::new(0.5, 0.0, 0.0), HALF, 1.0))
        .expect("第 1 段");
    let seg2_idx = world
        .add_body(rod(Vec3::new(1.5, 0.0, 0.0), HALF, 1.0))
        .expect("第 2 段");
    let anchor = world.handle(anchor_idx).expect("锚句柄");
    let seg1 = world.handle(seg1_idx).expect("第 1 段句柄");
    let seg2 = world.handle(seg2_idx).expect("第 2 段句柄");
    world
        .add_joint(JointSpec::Hinge {
            body_a: anchor,
            body_b: seg1,
            anchor_a: Vec3::new(0.0, -0.2, 0.0),
            anchor_b: Vec3::new(-0.5, 0.0, 0.0),
            axis: Vec3::Z,
            compliance: 0.0,
        })
        .expect("铰链 1");
    world
        .add_joint(JointSpec::Hinge {
            body_a: seg1,
            body_b: seg2,
            anchor_a: Vec3::new(0.5, 0.0, 0.0),
            anchor_b: Vec3::new(-0.5, 0.0, 0.0),
            axis: Vec3::Z,
            compliance: 0.0,
        })
        .expect("铰链 2");

    let pivots = [
        (
            anchor_idx,
            Vec3::new(0.0, -0.2, 0.0),
            seg1_idx,
            Vec3::new(-0.5, 0.0, 0.0),
        ),
        (
            seg1_idx,
            Vec3::new(0.5, 0.0, 0.0),
            seg2_idx,
            Vec3::new(-0.5, 0.0, 0.0),
        ),
    ];

    let mut worst_pivot_gap: f32 = 0.0;
    let mut blew_at: Option<usize> = None;
    let mut lowest = 0.0_f32;
    for frame in 0..FRAMES {
        world.step(DT).expect("step");
        for (a, la, b, lb) in pivots {
            let (pa, ra) = world.transform(a).expect("transform");
            let (pb, rb) = world.transform(b).expect("transform");
            let gap = ((pa + ra.rotate_vec3(la)) - (pb + rb.rotate_vec3(lb))).length();
            if gap > worst_pivot_gap {
                worst_pivot_gap = gap;
            }
        }
        for body in [seg1_idx, seg2_idx] {
            let (p, _) = world.transform(body).expect("transform");
            if p.y < lowest {
                lowest = p.y;
            }
        }
        if worst_pivot_gap > 1.0e-2 {
            blew_at = Some(frame);
            break;
        }
    }
    println!(
        "PROBE equal-mass chain blew_at={blew_at:?} worst_gap={worst_pivot_gap} lowest_y={lowest}"
    );

    // ① 等质量链不得发散 —— 这是本条守护的核心。
    assert!(
        blew_at.is_none(),
        "等质量双段链又发散了：第 {blew_at:?} 帧枢轴间隙越过 1e-2 m \
         （最大 {worst_pivot_gap} m）—— 求解器形态回退成行内块 Jacobi 了？\
         见 `gvpe-runtime` KNOWN_GAPS #14"
    );
    // ② 枢轴必须咬合（间隙上限沿用「发散」判据 1e-2 m，不另造阈值）。
    assert!(
        worst_pivot_gap <= 1.0e-2,
        "铰链枢轴脱开：最大间隙 {worst_pivot_gap} m（应 ≤ 1e-2）"
    );
    // ③ 摆锤必须真的荡下去（修前发散时 lowest_y 是 -1.36e11，稳定后应是物理量级）。
    assert!(
        lowest <= -1.0,
        "摆锤没有荡下去：最低点 y = {lowest}（从水平释放应 ≤ -1.0）"
    );
    // ④ 数值健康。
    for body in [anchor_idx, seg1_idx, seg2_idx] {
        let (p, _) = world.transform(body).expect("transform");
        let (v, w) = world.velocity(body).expect("velocity");
        assert!(
            p.x.is_finite() && p.y.is_finite() && p.z.is_finite(),
            "位姿出现 NaN / Inf：p = {p:?}"
        );
        assert!(
            v.x.is_finite() && v.y.is_finite() && v.z.is_finite(),
            "线速度出现 NaN / Inf：v = {v:?}"
        );
        assert!(
            w.x.is_finite() && w.y.is_finite() && w.z.is_finite(),
            "角速度出现 NaN / Inf：w = {w:?}"
        );
    }
}
