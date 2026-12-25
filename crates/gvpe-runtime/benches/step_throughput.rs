//! 帧步进吞吐基准（L1 性能基线）。
//!
//! ## 为什么有这个文件
//!
//! `39_release_checklist.md` §1.2 有一条门禁「`cargo bench` 与上 release 对比,
//! 无显著回归(阈值 < 5%)」, 但本仓库此前**没有任何 crate 声明 `[[bench]]`** ——
//! `cargo bench` 只会编译后报告「0 个基准」, 是一条**空门禁**。
//! 本文件是第一批真实基准, 让那条门禁有了被测对象。
//!
//! ## 测什么
//!
//! | 基准 | 对应场景 |
//! |---|---|
//! | `box_stack_10` | `33_typical_game_scenarios.md` §2.2 Box Stack 10（L1 核心） |
//! | `sphere_pile_{100,500,1000}` | `33_typical_game_scenarios.md` §2.3 Sphere Pile 500（L1 核心）与 §3.7 压力场景的前置量级 |
//! | `sleeping_step_cost` | `33_typical_game_scenarios.md` §2.5 Sleeping Validation —— 「入睡后 step 耗时下降」到底降了多少 |
//!
//! ## 口径
//!
//! - **用 release profile 编译**（`cargo bench` 的默认行为）。debug 构建的绝对
//!   数字没有参考价值, 只有同一构建下的**比值**有意义。
//! - 每项基准都跑「预热帧 + 计时帧」两段, 计时帧的**平均耗时**才是读数;
//!   单帧耗时会被调度抖动污染。
//! - **本文件不做断言**。基准的职责是产出可复现的读数; 「不得比上次慢 5%」
//!   这类门禁需要一份入库的基线快照, 那是独立决策（本基准第一次跑出的
//!   读数已记入 `BUILD_VERIFICATION.md` §6.5.7, 可作为首个基线）。
//! - **每行还打印 `rows/frame` 与 `manifolds/frame`（每帧平均约束行数 /
//!   接触流形数）—— 这两个是「与机器负载无关」的量**。它们只取决于场景本身,
//!   不受「机器上还有几个项目在编译」影响。
//!
//!   ## 为什么必须带这两个锚点
//!
//!   实测(2026-12-23):同一份构建,机器负载不同的两轮,`sphere_pile_1000` 的
//!   `min` 读数相差 **1.4 倍**(17.155 ms vs 24.279 ms)⇒ **wall-clock 读数
//!   单独用是不可比的**。2026-12-23 那次 A/B 复验正是靠「A/B 交替 + 取 min」
//!   才把结论从「回归 +33%」纠正成「持平或更快」(详见
//!   `BUILD_VERIFICATION.md` §6.5.13)。
//!
//!   有了 `rows/frame`,读者拿到一行读数就能立刻判断:「这次慢了,是因为
//!   约束行变多了(场景/物理状态变了),还是同样的工作量变慢了(求解器本身
//!   变贵了)」—— 前者不是回归。
//!
//! ## 为什么用 `harness = false`
//!
//! cargo 内置的 bench harness 只在 nightly 上支持 `#[bench]`; 本仓库的
//! 工具链钉死在 stable `1.98.1`。因此这里关掉默认 harness, 自己用
//! `std::time::Instant` 计时 —— **不引入任何新依赖**（不引入 criterion
//! 就不会动 `16_dependency_license.md` 矩阵, 也不会给 `cargo deny` 增加
//! 新的许可面）。

use std::time::Instant;

use gvpe_math::{Quat, Vec3};
use gvpe_runtime::{BodyDesc, ShapeSpec, World, WorldConfig};

/// 顶面恰在 `y = 0` 的静态地面。
fn ground(half_extent: f32) -> BodyDesc {
    BodyDesc::cube(Vec3::new(0.0, -half_extent, 0.0), half_extent, 0.0)
}

/// 静态的**竖直**墙板。
///
/// **不能用 `BodyDesc::cube`** —— 它的三个半尺寸相等，做不出「薄而高」的板
/// （`cube` 给的 1×1×1 方块在 y 方向只有 1 m 高，挡不住球）。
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

/// 四面墙 + 地面围出的容器（内部 `x, z ∈ [-6, 6]`，墙高到 `y = 6.05`）。
///
/// ## 为什么墙与墙、墙与地面之间必须**留缝**
///
/// 实测（2026-12-21）：两块静态盒**恰好相切**（零间隙、零穿透）时，
/// `World::step` 在第 0 帧返回 `Err(StepFailed(DegenerateJacobian))` ——
/// 整个场景跑不起来。根因：`gvpe-collision` 的宽相 AABB 判据是**包含式**的
/// （相切即算重叠）⇒ 产出候选对 ⇒ 窄相产出行；而 `gvpe-solver` 对
/// 「两端都静态」的行**刻意**不短路、照常报 `DegenerateJacobian`。
/// 详见 `gvpe-runtime` `KNOWN_GAPS` #11 与
/// `crates/gvpe-runtime/tests/l1_scenarios.rs` 的特征化测试。
///
/// 本容器因此处处留缝：角上 0.2 m、墙底 0.05 m —— 都小于球直径（0.5 m），
/// 球挤不过去。
///
/// **（2026-12-24 追认：这些缝现在**不再必需**）** —— 批次 H 关闭了
/// `gvpe-runtime` `KNOWN_GAPS` #11（运行时窄相跳过「两端都静态」的候选对）
/// ⇒ 静态盒**相切**与**互穿**都不再让整帧失败。上面那段「为什么必须留缝」
/// 是**当时的真实约束**，原文保留；本容器的几何**一个字没改**（留缝不影响
/// 物理：缝宽小于球径 ⇒ 球本来就挤不过去）⇒ **数值零变化**。
/// 另：上面引用的特征化测试已改名为
/// `static_bodies_touching_each_other_no_longer_abort_the_frame`
/// （**特征化测试翻转成守护测试**）。详见 `BUILD_VERIFICATION.md` §6.5.17。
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

/// 稳定配置:与 `gvpe-runtime` 的 `settled_cfg()` 同一口径。
fn cfg() -> WorldConfig {
    WorldConfig {
        substeps: 4,
        iterations: 12,
        ..WorldConfig::default()
    }
}

/// 单帧耗时统计（毫秒）。
#[derive(Clone, Copy, Debug)]
struct FrameCost {
    /// 最小值 —— 对外部干扰最不敏感的读数。
    min: f64,
    /// 中位数。
    median: f64,
    /// 算术平均。
    mean: f64,
    /// 计时窗口的帧数。
    frames: usize,
    /// 计时窗口内累计的**约束行数**。
    ///
    /// **这是与机器负载无关的量** —— 它只取决于场景本身（接触数 / 关节数）,
    /// 不受「机器上还有几个项目在编译」影响。**两个版本之间的帧耗时对比必须
    /// 配着它读**, 否则无法区分「求解器变慢了」与「这次机器忙」。
    rows: u64,
    /// 计时窗口内累计的**接触流形数**（约束行的来源）。
    manifolds: u64,
}

impl FrameCost {
    /// 按 min / median / mean 排版一行。
    fn row(&self) -> String {
        format!(
            "min {:>8.3} ms  median {:>8.3} ms  mean {:>8.3} ms   {:>7.1} Hz (median)",
            self.min,
            self.median,
            self.mean,
            1000.0 / self.median
        )
    }

    /// 每帧平均约束行数（**负载无关**的工作量锚点）。
    const fn rows_per_frame(&self) -> u64 {
        if self.frames == 0 {
            0
        } else {
            self.rows / self.frames as u64
        }
    }

    /// 每帧平均接触流形数（**负载无关**）。
    const fn manifolds_per_frame(&self) -> u64 {
        if self.frames == 0 {
            0
        } else {
            self.manifolds / self.frames as u64
        }
    }
}

/// 计时 `frames` 帧的单帧耗时统计。
///
/// **为什么同时给 min / median / mean,而不是只给平均**:
/// 实测同一构建**连续两次**跑 `sphere_pile_500`,读数相差 **1.5 倍**
/// (20.702 ms vs 31.412 ms,同一几何、同一构建)—— 差异来自机器上的其它负载,不是代码。
/// 这直接说明 `39_release_checklist.md` §1.2 那条「与上 release 对比,
/// 阈值 < 5%」的回归门禁,若以 **wall-clock 平均值** 为准,在这台机器上
/// **不可达**。`min` 是延迟基准里抗干扰最稳的读数(单帧最坏情况被外部
/// 干扰拉高时,最小值不动),`median` 是次选,故三者并陈。
fn frame_cost(world: &mut World, frames: usize, dt: f32) -> FrameCost {
    let mut samples = Vec::with_capacity(frames);
    let mut rows = 0u64;
    let mut manifolds = 0u64;
    for _ in 0..frames {
        let t0 = Instant::now();
        let stats = world.step(dt).expect("step 不应失败");
        // 计时在 `step` 返回后立刻取 —— 下面的统计累加**在计时区之外**,
        // 不会污染耗时读数。
        samples.push(t0.elapsed().as_secs_f64() * 1000.0);
        rows += u64::from(stats.constraint_rows);
        manifolds += u64::from(stats.contact_manifolds);
    }
    samples.sort_by(f64::total_cmp);
    let min = samples[0];
    let median = samples[samples.len() / 2];
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    FrameCost {
        min,
        median,
        mean,
        frames,
        rows,
        manifolds,
    }
}

/// 打印一行基准读数。
fn report(name: &str, bodies: usize, cost: &FrameCost) {
    println!(
        "{name:<20} bodies={bodies:<6} {}  rows/frame={:<7} manifolds/frame={}",
        cost.row(),
        cost.rows_per_frame(),
        cost.manifolds_per_frame()
    );
}

/// 垂直堆叠 `layers` 个 box（每层 1 个），底层贴地。
fn build_stack(layers: usize) -> World {
    let mut world = World::new(cfg());
    world.add_body(ground(10.0)).expect("地面");
    for layer in 0..layers {
        world
            .add_body(BodyDesc::cube(
                Vec3::new(0.0, 0.5 + layer as f32, 0.0),
                0.5,
                1.0,
            ))
            .expect("box");
    }
    world
}

/// `count` 个球按**无初始重叠**的晶格 + 微抖动布在容器里。
fn build_pile(count: usize) -> World {
    const SP: f32 = 0.56; // 球半径 0.25 ⇒ 直径 0.5，留 0.06 间隙
    const NX: usize = 10;
    const NZ: usize = 10;
    const JITTER: f32 = 0.02;

    let mut world = World::new(cfg());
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
    for i in 0..count {
        let col = i % NX;
        let row = (i / NX) % NZ;
        let layer = i / (NX * NZ);
        // 三次抖动**各自**取一次随机数 —— 调用顺序（x、z、y）与
        // `tests/l1_scenarios.rs` 的 `build_pile` 一致，两处布点必须相同。
        let jitter_x = (next() - 0.5) * 2.0 * JITTER;
        let jitter_z = (next() - 0.5) * 2.0 * JITTER;
        let jitter_y = (next() - 0.5) * 2.0 * JITTER;
        // 拆成独立语句（而非 `a * b + c` 的连写）：clippy 的 `suboptimal_flops`
        // 会要求改写成 `mul_add`，而 `mul_add` 的舍入与 `a * b + c` **不同** ——
        // 改写会让 `33` §9.6 里记录的实测读数失效。拆开后浮点运算的
        // **顺序与结果逐位不变**。
        let base_x = (col as f32) - 4.5;
        let px = base_x * SP;
        let px = px + jitter_x;
        let base_z = (row as f32) - 4.5;
        let pz = base_z * SP;
        let pz = pz + jitter_z;
        let layer_offset = (layer as f32) * SP;
        let base_y = 0.25 + layer_offset;
        let py = base_y + jitter_y;
        world
            .add_body(BodyDesc::sphere(Vec3::new(px, py, pz), 0.25, 1.0))
            .expect("sphere");
    }
    world
}

/// L1 §2.2 Box Stack 10：堆叠收敛后的单帧耗时。
fn box_stack_10() {
    let mut world = build_stack(10);
    // 预热:让堆叠收敛到静置（`33` §2.2 要求「稳定 5 秒无滑动 / 穿透」）。
    for _ in 0..600 {
        world.step(1.0 / 120.0).expect("step");
    }
    let cost = frame_cost(&mut world, 120, 1.0 / 120.0);
    report("box_stack_10", 10, &cost);
}

/// L1 §2.3 Sphere Pile：不同规模下的单帧耗时。
fn sphere_pile(count: usize) {
    let mut world = build_pile(count);
    // 预热:落定。
    for _ in 0..180 {
        world.step(1.0 / 60.0).expect("step");
    }
    let cost = frame_cost(&mut world, 60, 1.0 / 60.0);
    report(&format!("sphere_pile_{count}"), count, &cost);
}

/// L1 §2.5 Sleeping Validation：「入睡后 step 耗时下降」的**实测**幅度。
///
/// 这个基准是 `33` §2.5「step 耗时下降 80%+」那条期望的证据来源 ——
/// 数字由本基准产出，不是断言。
///
/// **口径要点**：必须**同一个世界**前后对比才有意义。醒着的那一段与睡着的那
/// 一段之间，场景本身也在变（球堆得更密 ⇒ 接触更多 ⇒ 更慢），若用两个不同的
/// 世界对比，差值里混进了「场景变密」的影响，结论会失真。
fn sleeping_step_cost() {
    const COUNT: usize = 500;
    let mut world = build_pile(COUNT);
    // 阶段一：落定但未入睡 —— 计时。
    for _ in 0..180 {
        world.step(1.0 / 60.0).expect("step");
    }
    let awake = frame_cost(&mut world, 60, 1.0 / 60.0);
    let asleep_before = (0..COUNT)
        .filter(|&i| world.is_sleeping(i as u32).unwrap_or(false))
        .count();

    // 阶段二：继续跑到尽可能多的体入睡 —— 再计时。
    let mut asleep_after = asleep_before;
    for _ in 0..600 {
        world.step(1.0 / 60.0).expect("step");
        asleep_after = (0..COUNT)
            .filter(|&i| world.is_sleeping(i as u32).unwrap_or(false))
            .count();
        if asleep_after >= asleep_before && asleep_after == COUNT {
            break;
        }
    }
    let asleep = frame_cost(&mut world, 60, 1.0 / 60.0);
    let drop = (1.0 - asleep.median / awake.median) * 100.0;

    report("  醒着(500)", COUNT, &awake);
    report("  入睡后(500)", COUNT, &asleep);
    println!(
        "  入睡体数 {asleep_before} → {asleep_after} / {COUNT}；单帧耗时(中位数)下降 **{drop:.1}%**\
         （33 §2.5 的期望是「80%+」）"
    );
    println!(
        "  说明：睡眠只跳过**积分**（`Solver::integrate` 整段跳过 Sleeping 体），\
         宽相 / 窄相 / 建行 / 求解仍**全量执行** —— 故下降幅度天然有限，\
         详见 33 §9.6"
    );
}

fn main() {
    println!("GVPE 帧步进吞吐基准（release profile）");
    println!("-------------------------------------");
    box_stack_10();
    sphere_pile(100);
    sphere_pile(500);
    sphere_pile(1000);
    sleeping_step_cost();
    println!("-------------------------------------");
    println!("说明：这些是**读数**，不是断言；回归基线见 BUILD_VERIFICATION.md §6.5.7");
}
