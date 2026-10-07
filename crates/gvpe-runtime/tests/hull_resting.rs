//! 凸包静置量具：**测量** `Shape::ConvexHull` 参与的接触到底有没有把体停在地面上。
//!
//! ## 这个文件是什么，不是什么
//!
//! **是**一把尺子。它把「凸包能不能停在盒地面上」这件事变成可复现、可逐位比较的
//! 数字，并给出三条场景的末态读数，供修复前后对比。
//!
//! **不是**修复。已知缺陷（凸包穿过地面）的修复在另一条车道上进行；本文件
//! **不碰任何生产代码**，也**不把当前缺陷钉成契约**。
//!
//! ## 为什么断言和 print 必须分开
//!
//! 一个只会 `println!` 数字、断言写得很松的测试，和没有测试是一回事。所以本文件
//! 把断言严格分成两类，且**不混**：
//!
//! - **A 类（修复前后都必须成立）**：跑满 240 帧不出现 `NaN` / `Inf`；同一场景
//!   连跑两次末态逐位相同；对照组（盒 x 盒）必须真的停在地面附近、且真的产出过
//!   接触流形。这些在**缺陷未修**时同样成立，所以它们量的是**量具本身的可信度**。
//! - **B 类（缺陷指标，只 print）**：凸包场景的末态 y / 全程最小 y。
//!   **断言一个已知缺陷等于把缺陷钉成契约** —— 修复那天测试反而会红，
//!   于是有人会去改断言而不是庆祝修复。故 B 类只负责把数字量出来交给调用方判断。
//!
//! ## 对照组为什么是这把尺子的可信度证明
//!
//! 场景 3 与场景 1 的几何**逐点相同**（同一组 8 个角点、同一个 30 度偏航、
//! 同一质量与惯量），唯一差别是碰撞形状：`Box3` 走既有 `clip_box_box_manifold`
//! 多点路径，`ConvexHull` 走 GJK + EPA 单点路径。
//!
//! 若对照组**也**停不住，那就说明**场景里有什么东西坏了**：要么是这把尺子
//! 自己坏了（世界配置错了、地面位置错了、场景本身退化），要么是引擎回归了
//! （窄相 / 约束行不再为盒 x 盒产出接触）。本断言**无法自己区分**这两者 ——
//! 已实测把 `narrow::narrow_phase` 改成恒返 `None` 就能让对照组掉到 -77.8
//! 而本条变红。所以它 red 的含义是「必须排查」，而不是「一定是量具坏了」：
//! 把结论钉死在断言消息里，会让真正的引擎回归被当成量具问题而放过。
//!
//! ## 帧数说明
//!
//! `FRAMES = 240` 帧 x `FRAME_DT = 1/60 s` = **4 秒**（不是 1 秒）。
//! 这与历史记录「4 秒后 y = -77.6」自洽：4 s 自由落体位移
//! `0.5 * 9.81 * 4^2 = 78.5 m`，与 -77.6 同量级 —— 即那个读数对应的是
//! **全程无接触约束的自由落体**。

use gvpe_collision::Shape as CollisionShape;
use gvpe_core::BodyHandle;
use gvpe_math::{Quat, Vec3};
use gvpe_runtime::{BodyDesc, ShapeSpec, StepStats, World, WorldConfig};
use gvpe_solver::SleepState;

// ---------- 场景常量 ----------

/// 帧数（240 帧 @ 60 Hz = 4 秒）。
const FRAMES: usize = 240;
/// 帧步长（秒）。
const FRAME_DT: f32 = 1.0 / 60.0;
/// 每帧子步数（`h = dt / 4`，与 `golden_island_fanout` 同配置）。
const SUBSTEPS: u32 = 4;
/// SI 迭代次数（与 `golden_island_fanout` 同配置）。
const ITERATIONS: u32 = 12;
/// 库仑摩擦系数 mu（与 `golden_island_fanout` 同配置，让切向冲量明确非零）。
const MU: f32 = 0.5;

/// 地面盒中心 y（顶面 `GROUND_CENTER_Y + GROUND_HALF = 0.0`）。
const GROUND_CENTER_Y: f32 = -10.0;
/// 地面盒半尺寸（远大于场景其余部分，保证不会掉出边缘）。
const GROUND_HALF: f32 = 10.0;

/// 被测体的半尺寸（三分量刻意不等，避免退化成立方体的对称特例）。
const HALF: Vec3 = Vec3::new(0.5, 0.4, 0.3);

/// 惯量按等效立方体半尺寸填。
///
/// **为什么单列一个常量**：惯量由 `BodyDesc::cube` 按 `half_extent` 推算，而被测体
/// 不是立方体。这里刻意让**凸包变体与盒对照变体调用同一个 `half_extent`**，
/// 于是两者的 `inertia_diag` **逐位相同** —— 对照组唯一的差别就是碰撞形状。
const INERTIA_HALF: f32 = 0.5;

/// 偏航角（弧度 = π/6 ≈ 30 度）。绕 y 轴，故不改变竖直方向的范围（`2 * HALF.y`）。
///
/// **为什么绕 y 而不是绕 x/z**：那会把竖直半高从 `0.4` 变成
/// `0.5*|sin30| + 0.3*|cos30| = 0.51`，让「起始离地间隙」随变体漂移，
/// 削弱对照组。绕 y 时两变体的竖直半高恒为 `0.4`，几何严格可比。
///
/// **用常量而非字面量**：`0.5235988` 与 `FRAC_PI_6` 的 f32 位模式**逐位相同**
/// （实测同为 `0x3F060A92`），故换用常量不改变任何本文件已记录的实测数字，
/// 同时消掉 `clippy::approx_constant`（`correctness` 级，默认 deny）。
const YAW_RAD: f32 = std::f32::consts::FRAC_PI_6;

/// 被测体质量（千克）。
const MASS: f32 = 1.0;

/// 凸包场景的起始高度（体中心 y）—— 底面离地 `0.75 - 0.4 = 0.35 m`，
/// 自由落体后**动态地**产生穿透。
///
/// **为什么不直接"贴地"起始**：直接以零穿透静止起始，接触穿透是**静态**的，
/// Baumgarte 逐点过冲会把整叠弹飞（`golden_island_fanout.rs` 第 292-296 行
/// 踩过同一个坑：初始穿透 0.01 m，第一帧被弹到 7.7 m/s）。让穿透自由落体
/// 动态产生，每子步位移 0.008 m，与既有球落体测试同量级。
const START_Y: f32 = 0.75;

/// 堆叠场景下层起始高度。
const STACK_LOW_Y: f32 = 0.55;
/// 堆叠场景上层起始高度（自 0.55 之上落下）。
const STACK_TOP_Y: f32 = 1.60;

/// 对照组「必须停在地面附近」的下界（米）。
///
/// 取 -1.0：对照组底面在 0 附近、竖直半高 0.4，静止后体心应在 +0.4 附近；
/// 若它掉下去（自由落体 4 s 约 -78），这条断言立刻红 —— 红在这里说明
/// **场景里有什么东西坏了**（量具退化**或**引擎回归，本断言不区分，见模块文档）。
const CONTROL_MIN_Y_FLOOR: f32 = -1.0;

/// 直探位姿的体中心 y —— **刻意取穿透位姿**（底面 `0.30 - 0.4 = -0.10 m`，
/// 即已穿透地面 0.10 m）。
///
/// **为什么不复用 [`START_Y`]**：起始高度下凸包底面离地 0.35 m，**两个形状都
/// 分离**，`narrow_phase_manifold` 对二者都返 `None`。那样的读数无法区分
/// 「凸包路径坏了」和「这里本来就没接触」，等于没测。必须喂穿透位姿，
/// 才问得出「穿透了却产不产得出流形」。
const PROBE_Y: f32 = 0.30;

// ---------- 体形状变体 ----------

/// 被测体的碰撞形状变体。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BodyKind {
    /// 8 角点凸包点云 -> GJK + EPA 单点路径。
    Hull,
    /// 同一组 8 角点所张成的 OBB -> `clip_box_box_manifold` 多点路径。
    ///
    /// 这是**对照组**：几何与 [`BodyKind::Hull`] 逐点相同，唯一差别是形状枚举。
    ControlBox,
}

/// 斜置长方体的 8 个角点（**局部空间**，尚未施加偏航）。
///
/// 顺序固定为 `x` / `y` / `z` 三重循环的 `+/-1`，与 `ShapeSpec::aabb` 里盒的取点
/// 惯例一致，保证两个变体由同一组点生成、逐位可比。
fn hull_points() -> Vec<Vec3> {
    let mut pts = Vec::with_capacity(8);
    for sx in [-1.0_f32, 1.0] {
        for sy in [-1.0_f32, 1.0] {
            for sz in [-1.0_f32, 1.0] {
                pts.push(Vec3::new(HALF.x * sx, HALF.y * sy, HALF.z * sz));
            }
        }
    }
    pts
}

/// 被测体的偏航四元数（绕 y 轴 [`YAW_RAD`]）。
fn yaw() -> Quat {
    Quat::from_axis_angle(Vec3::Y, YAW_RAD)
}

/// 静态地面盒（顶面恰好在 `y = 0`）。
fn ground() -> BodyDesc {
    BodyDesc::cube(Vec3::new(0.0, GROUND_CENTER_Y, 0.0), GROUND_HALF, 0.0)
}

/// 被测体描述（两个变体共用质量 / 惯量 / 偏航，只换 `shape`）。
fn probe_body(position: Vec3, kind: BodyKind) -> BodyDesc {
    // `BodyDesc::cube` 先按 `INERTIA_HALF` 填好惯量（两个变体逐位相同），
    // 随后只覆盖 `shape` 与 `rotation` 两个字段 —— 对照组的**唯一**差别就是形状。
    let mut desc = BodyDesc::cube(position, INERTIA_HALF, MASS);
    desc.rotation = yaw();
    desc.shape = match kind {
        BodyKind::Hull => ShapeSpec::ConvexHull {
            points: hull_points(),
        },
        BodyKind::ControlBox => ShapeSpec::Box3 { half_extents: HALF },
    };
    desc
}

// ---------- 场景 ----------

/// 一个场景：世界 + 被观测的动态体稠密索引。
#[derive(Debug)]
struct Scene {
    world: World,
    watched: Vec<u32>,
}

/// 本工装统一使用的世界配置。
///
/// 与 `golden_island_fanout` 逐字段同源（`substeps = 4` / `iterations = 12` /
/// `mu = 0.5`），使本工装的读数与仓库既有已验证配置同口径。
fn new_world() -> World {
    World::new(WorldConfig {
        substeps: SUBSTEPS,
        iterations: ITERATIONS,
        friction_mu: MU,
        ..WorldConfig::default()
    })
}

/// 场景 1：单个凸包从静止位置落到盒地面上。
fn scene_hull_ground() -> Scene {
    let mut world = new_world();
    world.add_body(ground()).expect("地面盒应合法");
    let hull = world
        .add_body(probe_body(Vec3::new(0.0, START_Y, 0.0), BodyKind::Hull))
        .expect("凸包应合法");
    Scene {
        world,
        watched: vec![hull],
    }
}

/// 场景 2：两个凸包堆叠在盒地面上。
fn scene_hull_stack() -> Scene {
    let mut world = new_world();
    world.add_body(ground()).expect("地面盒应合法");
    let low = world
        .add_body(probe_body(Vec3::new(0.0, STACK_LOW_Y, 0.0), BodyKind::Hull))
        .expect("下层凸包应合法");
    let top = world
        .add_body(probe_body(Vec3::new(0.0, STACK_TOP_Y, 0.0), BodyKind::Hull))
        .expect("上层凸包应合法");
    Scene {
        world,
        watched: vec![low, top],
    }
}

/// 场景 3（对照组）：几何与场景 1 完全相同，只把凸包换成盒。
fn scene_box_control() -> Scene {
    let mut world = new_world();
    world.add_body(ground()).expect("地面盒应合法");
    let b = world
        .add_body(probe_body(
            Vec3::new(0.0, START_Y, 0.0),
            BodyKind::ControlBox,
        ))
        .expect("盒应合法");
    Scene {
        world,
        watched: vec![b],
    }
}

// ---------- 运行与采集 ----------

/// 一次运行的可观测结果。
#[derive(Debug)]
struct Report {
    /// 场景标签。
    label: &'static str,
    /// 被观测体数（不含静态地面）。
    watched: usize,
    /// 各被观测体的初始 y（米）。
    initial_y: Vec<f32>,
    /// 各被观测体的末态位置。
    final_pos: Vec<Vec3>,
    /// 全程观测到的**最低 y**（米）—— 穿地深度指标。
    min_y: f32,
    /// 末帧各被观测体线速度模的**最大值**（米/秒）。
    final_speed_max: f32,
    /// 全程宽相候选对数的**峰值**（跨子步累加）。
    ///
    /// **为什么必须区分它与 `max_contact_manifolds`**：末帧的
    /// `broad_phase_pairs` 在体已掉到地面下方很远时**必然**为 0（AABB 不再相交），
    /// 拿末帧读数说「宽相没筛出任何东西」是错的。全程峰值才回答
    /// 「宽相到底有没有把这一对送到窄相面前」。
    max_broad_phase_pairs: u32,
    /// 全程接触流形数的**峰值**（跨子步累加）。
    max_contact_manifolds: u32,
    /// 末帧接触流形数。
    last_contact_manifolds: u32,
    /// 末帧约束行数。
    last_constraint_rows: u32,
    /// 末帧各被观测体的睡眠状态。
    sleep_final: Vec<SleepState>,
    /// 末帧统计。
    last_stats: StepStats,
}

/// 跑满 [`FRAMES`] 帧并采集全部读数。
fn run(label: &'static str, scene: Scene) -> Report {
    let Scene { mut world, watched } = scene;

    let initial_y: Vec<f32> = watched
        .iter()
        .map(|&i| world.transform(i).expect("被观测体应在池中").0.y)
        .collect();

    let mut min_y = f32::INFINITY;
    let mut max_contact_manifolds = 0_u32;
    let mut max_broad_phase_pairs = 0_u32;
    let mut last_stats = StepStats::default();

    for _ in 0..FRAMES {
        last_stats = world.step(FRAME_DT).expect("步进不应失败");
        max_contact_manifolds = max_contact_manifolds.max(last_stats.contact_manifolds);
        max_broad_phase_pairs = max_broad_phase_pairs.max(last_stats.broad_phase_pairs);
        for &i in &watched {
            let (pos, _) = world.transform(i).expect("被观测体应在池中");
            min_y = min_y.min(pos.y);
        }
    }

    let final_pos: Vec<Vec3> = watched
        .iter()
        .map(|&i| world.transform(i).expect("被观测体应在池中").0)
        .collect();
    let final_speed_max = watched
        .iter()
        .map(|&i| world.velocity(i).expect("被观测体应在池中").0.length())
        .fold(0.0_f32, f32::max);
    let sleep_final = watched
        .iter()
        .map(|&i| world.sleep_state(i).expect("被观测体应在池中"))
        .collect();

    Report {
        label,
        watched: watched.len(),
        initial_y,
        final_pos,
        min_y,
        final_speed_max,
        max_broad_phase_pairs,
        max_contact_manifolds,
        last_contact_manifolds: last_stats.contact_manifolds,
        last_constraint_rows: last_stats.constraint_rows,
        sleep_final,
        last_stats,
    }
}

/// 末态的逐位指纹：每体 `lin_vel`(3) + `ang_vel`(3) + `position`(3) +
/// `rotation`(4) + 一个睡眠判别码 = 14 项。
///
/// 逐位比较用 `f32::to_bits`：容差断言会放行「漂了几个 ULP」的次序偏差，
/// 而那正是按岛 fan-out 一类改动引入的**静默**回归。
fn bits_of(world: &World, watched: &[u32]) -> Vec<u32> {
    let mut bits = Vec::with_capacity(watched.len() * 14);
    for &i in watched {
        let (pos, rot) = world.transform(i).expect("被观测体应在池中");
        let (lin, ang) = world.velocity(i).expect("被观测体应在池中");
        for v in [lin, ang, pos] {
            bits.push(v.x.to_bits());
            bits.push(v.y.to_bits());
            bits.push(v.z.to_bits());
        }
        bits.push(rot.x.to_bits());
        bits.push(rot.y.to_bits());
        bits.push(rot.z.to_bits());
        bits.push(rot.w.to_bits());
        let code = match world.sleep_state(i).expect("被观测体应在池中") {
            SleepState::Static => 0_u32,
            SleepState::Active => 1,
            SleepState::Sleeping => 2,
        };
        bits.push(code);
    }
    bits
}

/// 零容差逐位比较（确定性 A 类断言用）。
fn assert_bits_identical(a: &[u32], b: &[u32], what: &str) {
    assert_eq!(
        a.len(),
        b.len(),
        "{what}: 位宽不一致 —— 两次运行的场景规模不同，场景本身不可比"
    );
    if let Some((i, (x, y))) = a
        .iter()
        .zip(b.iter())
        .enumerate()
        .find(|(_, (x, y))| x != y)
        .map(|(i, (x, y))| (i, (*x, *y)))
    {
        panic!(
            "{what}: 末态位 #{i} 不一致（零容差逐位比较）—— \
             同场景连跑两次本应逐位相同。actual={x:#010x} expected={y:#010x}"
        );
    }
}

/// 跑满 [`FRAMES`] 帧后返回末态位指纹。
fn bits_after(scene: Scene) -> Vec<u32> {
    let Scene { mut world, watched } = scene;
    for _ in 0..FRAMES {
        world.step(FRAME_DT).expect("步进不应失败");
    }
    bits_of(&world, &watched)
}

/// 每帧位姿 / 速度全有限（A 类：跑满 240 帧不许出现 `NaN` / `Inf`）。
///
/// 逐帧查而非只在末帧查：发散守卫会把坏体回滚到上一步，末帧可能"看起来正常"
/// —— 只查末帧就会漏掉中途的发散。
fn assert_all_finite_every_frame(label: &str, scene: Scene) {
    let Scene { mut world, watched } = scene;
    for frame in 0..FRAMES {
        world.step(FRAME_DT).expect("步进不应失败");
        for &i in &watched {
            let (pos, rot) = world.transform(i).expect("被观测体应在池中");
            let (lin, ang) = world.velocity(i).expect("被观测体应在池中");
            // 四路分量分别查：四元数是 4 分量，不能塞进只查 3 分量的 Vec3 循环。
            let ok = pos.x.is_finite()
                && pos.y.is_finite()
                && pos.z.is_finite()
                && lin.x.is_finite()
                && lin.y.is_finite()
                && lin.z.is_finite()
                && ang.x.is_finite()
                && ang.y.is_finite()
                && ang.z.is_finite()
                && rot.x.is_finite()
                && rot.y.is_finite()
                && rot.z.is_finite()
                && rot.w.is_finite();
            assert!(
                ok,
                "[{label}] 帧 {frame} body {i} 存在非有限分量：pos={pos:?} rot={rot:?} \
                 lin={lin:?} ang={ang:?} —— A 类不变量（跑满 {FRAMES} 帧不许出现 \
                 NaN / Inf）被破坏"
            );
        }
    }
}

/// 末态位置三分量全有限。
fn assert_final_pos_finite(label: &str, r: &Report) {
    for (i, p) in r.final_pos.iter().enumerate() {
        assert!(
            p.x.is_finite() && p.y.is_finite() && p.z.is_finite(),
            "[{label}] 末态位置 body {i} 非有限：{p:?}"
        );
    }
}

/// 打印一个场景的完整读数表行。
fn print_row(r: &Report) {
    let final_ys = r
        .final_pos
        .iter()
        .map(|p| format!("{:.6}", p.y))
        .collect::<Vec<_>>()
        .join(" / ");
    let initial_ys = r
        .initial_y
        .iter()
        .map(|y| format!("{y:.4}"))
        .collect::<Vec<_>>()
        .join(" / ");
    let sleeps = r
        .sleep_final
        .iter()
        .map(|s| format!("{s:?}"))
        .collect::<Vec<_>>()
        .join(" / ");
    println!(
        "| {} | {} | {initial_ys} | {final_ys} | {:.6} | {:.6} | {} / {} / {} | {sleeps} |",
        r.label,
        r.watched,
        r.min_y,
        r.final_speed_max,
        r.max_broad_phase_pairs,
        r.max_contact_manifolds,
        r.last_constraint_rows,
    );
}

/// 打印表头。
fn print_header() {
    println!(
        "| 场景 | 体数 | 初始 y | 末态 y | 全程 min y | 末速度模 | 宽相峰/流形峰/末行数 | 睡眠 |"
    );
    println!("|---|---|---|---|---|---|---|---|");
}

/// 打印管线逐级读数（区分宽相与窄相，见 [`Report::max_broad_phase_pairs`]）。
fn print_pipeline(label: &str, r: &Report) {
    println!(
        "[管线读数] {label} 全程峰值 宽相对={} 接触流形={}；末帧 流形={} 行数={} \
         守卫回滚={} 限速={}",
        r.max_broad_phase_pairs,
        r.max_contact_manifolds,
        r.last_contact_manifolds,
        r.last_constraint_rows,
        r.last_stats.guard_rollbacks,
        r.last_stats.speed_clamps
    );
}

// ---------- 窄相直探（机理取证，非管线读数） ----------

/// 直接问窄相：「这个凸包点云与地面盒，在**已穿透**的位姿下产出几个接触点？」
///
/// **为什么需要它**：`World` 未公开流形访问器（只有 `StepStats` 的**计数**），
/// 无法读到接触**点数**。本函数绕过帧循环、直接调
/// [`gvpe_collision::narrow_phase_manifold`]，用与管线**完全相同**的两个世界空间
/// 形状（同样经 `ShapeSpec::to_world` 投影）取点数。
///
/// **它不是管线读数**：帧循环里的配对次序 / 宽相筛出率不在此复现。返 `None`
/// 只说明「这一次窄相调用没产出流形」，不单独构成结论；真正的管线证据是
/// [`Report`] 里的 `max_broad_phase_pairs` / `max_contact_manifolds`。
fn probe_narrow_points() {
    let ground_shape = ShapeSpec::box3(Vec3::new(GROUND_HALF, GROUND_HALF, GROUND_HALF))
        .to_world(Vec3::new(0.0, GROUND_CENTER_Y, 0.0), Quat::IDENTITY)
        .expect("地面盒投影不应失败");
    let hull_shape = ShapeSpec::ConvexHull {
        points: hull_points(),
    }
    .to_world(Vec3::new(0.0, PROBE_Y, 0.0), yaw())
    .expect("凸包投影不应失败");
    let box_shape = ShapeSpec::Box3 { half_extents: HALF }
        .to_world(Vec3::new(0.0, PROBE_Y, 0.0), yaw())
        .expect("盒投影不应失败");

    let describe = |a: &CollisionShape, b: &CollisionShape| -> String {
        gvpe_collision::narrow_phase_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), a, b)
            .map_or_else(
                || "None (窄相未产出流形)".to_string(),
                |m| format!("Some({} 点)", m.len()),
            )
    };

    println!(
        "[窄相直探 @ 穿透位姿 y={PROBE_Y}] 地面盒 x 凸包 -> {}",
        describe(&ground_shape, &hull_shape)
    );
    println!(
        "[窄相直探 @ 穿透位姿 y={PROBE_Y}] 地面盒 x 盒   -> {}",
        describe(&ground_shape, &box_shape)
    );
}

// ---------- A 类断言：三个场景各自的不变量 ----------

/// 场景 1（凸包静置）：A 类不变量。
///
/// B 类（末态 y / min y = 穿地深度）**只 print**，不断言 —— 见模块文档。
///
/// `narrow_phase_manifold` returns `None` for two very different reasons, and the
/// fix lane needs to know which one fires:
///   1. GJK wrongly reports `Separated` for an overlapping hull (detection
///      failure), or
///   2. GJK reports `Intersect` but EPA bails out (deep-penetration failure).
///
/// Both collapse to the same `None`, so the pipeline reading cannot tell them apart.
///
/// **判决（v0.21）**：是第 1 类 —— GJK 报 `Separated { distance: 608.4279 }`，
/// 对两个实际穿透 0.10 m 的形状（任两点最大可达约 25 m，故该数不可能是距离）。
/// 距离被放大 `|ab|²` 的根因见 `gvpe-runtime` 的 `KNOWN_GAPS` #9。
///
/// **本测试仍然有效但已不代表管线**：它直接调 `gvpe_collision::narrow_phase_manifold`，
/// 绕过了 `gvpe_runtime::narrow::narrow_phase` 的派发表。v0.21 起
/// `ConvexHull × Box` 在**管线里**已改走解析 SAT、不再经过 GJK；此处保留是为了
/// 给仍未接入的 `ConvexHull × Sphere` / `ConvexHull × ConvexHull` 两条组合留证据。
///
/// **B class for the hull (print only)**: asserting "hull produces no contact" would
/// pin the known defect as a contract and turn the test red on the day it is fixed.
/// Only the control half is asserted (A class), because that path is expected to work.
#[test]
fn narrow_phase_failure_mode_split_for_hull() {
    let ground_shape = ShapeSpec::box3(Vec3::new(GROUND_HALF, GROUND_HALF, GROUND_HALF))
        .to_world(Vec3::new(0.0, GROUND_CENTER_Y, 0.0), Quat::IDENTITY)
        .expect("ground box projection should not fail");
    let hull_shape = ShapeSpec::ConvexHull {
        points: hull_points(),
    }
    .to_world(Vec3::new(0.0, PROBE_Y, 0.0), yaw())
    .expect("hull projection should not fail");
    let box_shape = ShapeSpec::Box3 { half_extents: HALF }
        .to_world(Vec3::new(0.0, PROBE_Y, 0.0), yaw())
        .expect("box projection should not fail");

    let ha = BodyHandle::new(0, 0);
    let hb = BodyHandle::new(1, 0);

    // B class: print only. Tells the fix lane which stage drops the hull.
    println!(
        "[GJK/EPA split @ y={PROBE_Y}] ground x HULL gjk = {:?}",
        gvpe_collision::gjk(&ground_shape, &hull_shape)
    );
    println!(
        "[GJK/EPA split @ y={PROBE_Y}] ground x HULL epa = {:?}",
        gvpe_collision::epa(&ground_shape, &hull_shape)
    );
    println!(
        "[GJK/EPA split @ y={PROBE_Y}] ground x BOX  gjk = {:?}",
        gvpe_collision::gjk(&ground_shape, &box_shape)
    );

    // A class: the control pair must resolve to a manifold through the SAME entry
    // point (`narrow_phase_manifold`). If this fails the gauge itself is broken.
    let control = gvpe_collision::narrow_phase_manifold(ha, hb, &ground_shape, &box_shape)
        .expect("control box x box must produce a manifold at a penetrating pose");
    assert!(
        !control.is_empty() && control.len() <= 4,
        "[A class] control manifold should hold 1..=4 points, got {}",
        control.len()
    );
    println!(
        "[GJK/EPA split @ y={PROBE_Y}] ground x BOX  manifold = Some({} points)",
        control.len()
    );
}

#[test]
fn hull_on_ground_stays_finite_and_is_deterministic() {
    probe_narrow_points();

    let first = run("场景1 凸包静置", scene_hull_ground());
    print_header();
    print_row(&first);

    // -- A1：末态位置全有限 --
    assert_final_pos_finite("场景1", &first);
    assert!(
        first.final_speed_max.is_finite(),
        "[场景1] 末速度模非有限：{}",
        first.final_speed_max
    );

    // -- A2：逐帧全有限（含中途发散） --
    assert_all_finite_every_frame("场景1", scene_hull_ground());

    // -- A3：确定性 —— 同场景连跑两次末态逐位相同 --
    let bits_a = bits_after(scene_hull_ground());
    let bits_b = bits_after(scene_hull_ground());
    assert_bits_identical(&bits_a, &bits_b, "场景1 凸包静置");

    // -- B 类：只 print，不断言 --
    println!(
        "[B 类·缺陷指标] 场景1 末态 y = {:.6}，全程 min y = {:.6} \
         （4 s 自由落体参考位移约 78.5 m）",
        first.final_pos[0].y, first.min_y
    );
    print_pipeline("场景1", &first);
}

/// 场景 2（凸包堆叠）：A 类不变量。
#[test]
fn hull_stack_stays_finite_and_is_deterministic() {
    let first = run("场景2 凸包堆叠", scene_hull_stack());
    print_header();
    print_row(&first);

    assert_final_pos_finite("场景2", &first);
    assert_all_finite_every_frame("场景2", scene_hull_stack());

    let bits_a = bits_after(scene_hull_stack());
    let bits_b = bits_after(scene_hull_stack());
    assert_bits_identical(&bits_a, &bits_b, "场景2 凸包堆叠");

    println!(
        "[B 类·缺陷指标] 场景2 末态 y = [{:.6}, {:.6}]，全程 min y = {:.6}",
        first.final_pos[0].y, first.final_pos[1].y, first.min_y
    );
    print_pipeline("场景2", &first);
}

/// 场景 3（盒 x 盒对照组）：A 类不变量 —— **这把尺子能不能信，就看这条**。
///
/// 该场景走既有 `clip_box_box_manifold` 路径，**实测应当能静置**。
/// 它若也停不住，说明场景里出了坏（量具退化或引擎回归），本测试不预设哪一种。
#[test]
fn box_control_rests_so_the_gauge_has_resolution() {
    let r = run("场景3 盒x盒对照", scene_box_control());
    print_header();
    print_row(&r);

    // -- A4：对照组必须停在地面附近（量具有分辨力的证明）--
    // 失败信息的措辞刻意**不**断言"是量具坏了"：本断言只能证明
    // "场景里确实有什么东西坏了"，**无法自己区分**是量具退化（世界配置 /
    // 地面位置 / 场景构造）还是引擎回归（窄相 / 约束行 / 求解）。
    // 实测两种都能触发它：改坏 `narrow::narrow_phase` 让它恒返 `None`，
    // 对照组立刻掉到 -77.8 而本条变红。故这里只陈述"必须排查"，
    // 把定性留给排查者 —— 把结论钉死在消息里会让真正的引擎回归被误读成
    // "又是量具的问题"，从而放过缺陷。
    assert!(
        r.min_y > CONTROL_MIN_Y_FLOOR,
        "[场景3] 对照组全程 min y = {:.6} <= {CONTROL_MIN_Y_FLOOR}。\
         盒 x 盒 走既有 clip_box_box_manifold 路径，本应静置 —— 它掉下去说明\
         **场景里有什么东西坏了**。排查二选一：\
         (a) 量具退化：本文件的世界配置 / 地面位置 / 被测体几何被改动；\
         (b) 引擎回归：窄相或约束行不再为盒 x 盒产出接触\
         （已实测：让 `narrow::narrow_phase` 恒返 `None` 即可复现本条失败）。\
         本断言不预设是哪一种。",
        r.min_y
    );

    // -- A5：对照组必须真的产出过接触流形 --
    // 没有这条，「对照组停住了」可能是因为它**根本没碰到地面**（例如起始位置
    // 就悬空、或体被剔除），那样的对照组毫无分辨力。
    assert!(
        r.max_contact_manifolds > 0,
        "[场景3] 对照组全程接触流形数峰值为 0 —— 它一次都没碰到地面，\
         「对照组停住」因此不构成「量具有分辨力」的证明"
    );

    // -- A6：对照组末态全有限 --
    assert_final_pos_finite("场景3", &r);

    // -- A7：对照组确定性 --
    let bits_a = bits_after(scene_box_control());
    let bits_b = bits_after(scene_box_control());
    assert_bits_identical(&bits_a, &bits_b, "场景3 盒x盒对照");

    println!(
        "[A 类·对照组] 盒 x 盒 全程 min y = {:.6}（> {:.1}），末速度模 = {:.6}，\
         接触流形峰值 = {} —— 量具具备分辨力",
        r.min_y, CONTROL_MIN_Y_FLOOR, r.final_speed_max, r.max_contact_manifolds
    );
    print_pipeline("场景3", &r);
}
