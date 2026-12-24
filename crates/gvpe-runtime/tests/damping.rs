//! 阻尼能力（`gvpe-runtime` `KNOWN_GAPS` #13）的可执行锚点。
//!
//! ## 这条能力是什么
//!
//! 阻尼是**速度级**的衰减：按指数近似 `v *= 1 / (1 + k * dt)` 施加（与
//! `gvpe-dynamics` 的 `apply_damping`、`gvpe-ffi` 的
//! `GVPE_STEP_FLAG_APPLY_DAMPING` **同一套语义**）。
//!
//! 在本批之前，`gvpe-runtime` / `gvpe-solver` 这条**生产路径全仓没有任何阻尼
//! 参数** —— `BodyDesc` 无阻尼字段、`World::step` 不施加阻尼 ⇒ 理想摆会永远
//! 摆下去（`33_typical_game_scenarios.md` §2.4 的「最终静止」**不可达**）。
//! 那不是铰链能力的缺陷，是**缺一条阻尼能力** ⇒ 登记为 `KNOWN_GAPS` #13。
//!
//! ## 本文件钉住五件事
//!
//! 1. **零阻尼是逐位 no-op** —— 默认 `k = 0` ⇒ 既有全部数值（含 234 个逐位
//!    黄金常量）**不变**。本文件把「加阻尼能力前后逐位相同」钉成常量。
//! 2. **有阻尼时能量真的衰减** —— §2.4 的「最终静止」现在**可达**。
//! 3. **单变量对照** —— 同一场景、**只改阻尼系数** ⇒ 能量衰减只能归因于
//!    阻尼本身（而不是「换了配置」）。
//! 4. **施加时机** —— 带阻尼场景末帧速度的**逐位黄金** + 两端阻尼系数不同时
//!    的**枢轴相对速度** ⇒ 「阻尼必须在约束求解之前」这条决策**有闸门**
//!    （详见 `mixed_damping_keeps_the_joint_velocity_constraint` 的实测表）。
//! 5. **入口校验** —— 负的 / 非有限的阻尼系数**报错**，不得被静默丢弃。
//!
//! ## 为什么把阻尼放在**约束求解之前**
//!
//! 阻尼是速度级衰减，而约束求解器是在**当前速度**上算冲量的。若放在求解
//! **之后**，两端阻尼系数不同的关节体会在子步结束时留下残余相对速度（约束
//! 被阻尼破坏），要到下一子步才被补回来。放在求解**之前**，求解器看到的
//! 就是**阻尼后**的速度 ⇒ 子步结束时约束仍被满足。
//!
//! 本文件用「枢轴间隙」与「枢轴相对速度」把这条钉住：加了阻尼之后，铰链
//! **照样咬合**。

use gvpe_math::{Quat, Vec3};
use gvpe_runtime::{BodyDesc, JointSpec, RuntimeError, ShapeSpec, World, WorldConfig};

/// 摆场景配置（与 `l1_scenarios.rs` 的 §2.4 锚点**逐字同参**）。
fn pendulum_cfg() -> WorldConfig {
    WorldConfig {
        substeps: 4,
        iterations: 12,
        ..WorldConfig::default()
    }
}

/// 均质长方体（薄杆）的惯量对角（`m/3 · (b²+c², a²+c², a²+b²)`）。
///
/// `BodyDesc::cube` 只给**立方体**的惯量，而摆锤是**薄杆**（三轴半尺寸不等），
/// 惯量必须按长方体公式填 —— 否则摆的能量账会算错（周期也随之偏）。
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

/// 薄杆（长方体）描述；`damping` = `(线性, 角)` 阻尼系数（单位 `1/s`）。
fn rod(position: Vec3, half_extents: Vec3, mass: f32, damping: (f32, f32)) -> BodyDesc {
    BodyDesc {
        shape: ShapeSpec::box3(half_extents),
        position,
        rotation: Quat::IDENTITY,
        mass,
        inertia_diag: box_inertia(half_extents, mass),
        lin_vel: Vec3::ZERO,
        ang_vel: Vec3::ZERO,
        damping_linear: damping.0,
        damping_angular: damping.1,
    }
}

/// 静态的「锚」（铰链的安装座）：枢轴点在盒子正下方 `half_extent` 处。
fn mount(position: Vec3, half_extent: f32) -> BodyDesc {
    rod(position, Vec3::splat(half_extent), 0.0, (0.0, 0.0))
}

/// 单个动态薄杆的机械能（动能 + 重势能）。
///
/// 势能取 `m · g · y`（`g = 9.81`，重力沿 `-y`）⇒ 初始水平位姿时势能为 0。
#[allow(clippy::suboptimal_flops)]
fn rod_energy(position: Vec3, lin_vel: Vec3, ang_vel: Vec3, inertia: [f32; 3], mass: f32) -> f32 {
    let ke_lin = 0.5 * mass * lin_vel.length_squared();
    let ke_ang = 0.5
        * (inertia[0] * ang_vel.x * ang_vel.x
            + inertia[1] * ang_vel.y * ang_vel.y
            + inertia[2] * ang_vel.z * ang_vel.z);
    ke_lin + ke_ang + mass * 9.81 * position.y
}

/// 一遍摆场景的读数。
struct PendulumRun {
    /// 总能量 `|E(t)|` 的**峰值**（探针口径）。
    peak_energy: f32,
    /// 末帧的总能量。
    final_energy: f32,
    /// 最大枢轴间隙（铰链是否还咬合）。
    worst_pivot_gap: f32,
    /// 最大**枢轴相对速度**（铰链约束在**速度**上的残差；只取 XY 分量）。
    ///
    /// 铰链绕 Z 轴 ⇒ 约束的是枢轴处相对速度的 **XY 分量**（Z 分量是自由转动）。
    /// 这是「阻尼施加时机」的唯一可分辨观测量 —— 位置间隙对时机不敏感。
    worst_pivot_rel_vel: f32,
    /// 末帧第 1 段杆的线速度。
    seg1_lin_vel: Vec3,
    /// 末帧第 2 段杆的线速度 / 角速度。
    seg2_lin_vel: Vec3,
    seg2_ang_vel: Vec3,
}

/// 跑一遍 §2.4 的摆场景，返回能量账与末帧速度。
///
/// `damping` = `(线性阻尼, 角阻尼)`（单位 `1/s`）；`(0.0, 0.0)` = 无阻尼。
fn run_pendulum(damping: (f32, f32)) -> PendulumRun {
    run_pendulum_mixed(damping, damping)
}

/// 枢轴相对速度（铰链约束在**速度**上的残差；只取 XY 分量）。
///
/// 铰链绕 Z 轴 ⇒ 约束的是枢轴处相对速度的 **XY 分量**（Z 分量是自由转动）。
/// 这是「阻尼施加时机」的可分辨观测量 —— 位置间隙对时机不敏感。
fn pivot_relative_velocity(world: &World, a: u32, la: Vec3, b: u32, lb: Vec3) -> Vec3 {
    let (_, ra) = world.transform(a).expect("transform");
    let (_, rb) = world.transform(b).expect("transform");
    let (va, omega_a) = world.velocity(a).expect("velocity");
    let (vb, omega_b) = world.velocity(b).expect("velocity");
    let pivot_a = va + omega_a.cross(ra.rotate_vec3(la));
    let pivot_b = vb + omega_b.cross(rb.rotate_vec3(lb));
    let rel = pivot_a - pivot_b;
    Vec3::new(rel.x, rel.y, 0.0)
}

/// 跑一遍 §2.4 的摆场景，但**两段杆的阻尼可以不同**。
///
/// `damp1` = 第 1 段杆的 `(线性, 角)`；`damp2` = 第 2 段杆的 `(线性, 角)`。
fn run_pendulum_mixed(damp1: (f32, f32), damp2: (f32, f32)) -> PendulumRun {
    const DT: f32 = 1.0 / 60.0;
    const FRAMES: usize = 600; // 600 × (1/60) s = 10 s
    const MASS1: f32 = 1.0;
    const MASS2: f32 = 0.5;
    const HALF: Vec3 = Vec3::new(0.5, 0.05, 0.05);

    let mut world = World::new(pendulum_cfg());

    let anchor_idx = world
        .add_body(mount(Vec3::new(0.0, 0.2, 0.0), 0.1))
        .expect("锚");
    let seg1_idx = world
        .add_body(rod(Vec3::new(0.5, 0.0, 0.0), HALF, MASS1, damp1))
        .expect("第 1 段");
    let seg2_idx = world
        .add_body(rod(Vec3::new(1.5, 0.0, 0.0), HALF, MASS2, damp2))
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
    let segments = [(seg1_idx, MASS1), (seg2_idx, MASS2)];
    let inertia1 = box_inertia(HALF, MASS1);
    let inertia2 = box_inertia(HALF, MASS2);

    let mut worst_pivot_gap: f32 = 0.0;
    let mut worst_pivot_rel_vel: f32 = 0.0;
    let mut peak_energy: f32 = 0.0;
    let mut final_energy: f32 = 0.0;

    for _ in 0..FRAMES {
        world.step(DT).expect("step");
        for (a, la, b, lb) in pivots {
            let (pa, ra) = world.transform(a).expect("transform");
            let (pb, rb) = world.transform(b).expect("transform");
            let wa = pa + ra.rotate_vec3(la);
            let wb = pb + rb.rotate_vec3(lb);
            let gap = (wa - wb).length();
            if gap > worst_pivot_gap {
                worst_pivot_gap = gap;
            }
            // 枢轴相对速度（铰链约束在速度上的残差）：只取 XY 分量。
            let rel_len = pivot_relative_velocity(&world, a, la, b, lb).length();
            if rel_len > worst_pivot_rel_vel {
                worst_pivot_rel_vel = rel_len;
            }
        }
        let mut energy = 0.0;
        for &(body, mass) in &segments {
            let (p, _) = world.transform(body).expect("transform");
            let (v, w) = world.velocity(body).expect("velocity");
            let inertia_i = if mass == MASS1 { inertia1 } else { inertia2 };
            energy += rod_energy(p, v, w, inertia_i, mass);
        }
        if energy.abs() > peak_energy {
            peak_energy = energy.abs();
        }
        final_energy = energy;
    }

    let (seg1_lin_vel, _) = world.velocity(seg1_idx).expect("velocity");
    let (seg2_lin_vel, seg2_ang_vel) = world.velocity(seg2_idx).expect("velocity");
    PendulumRun {
        peak_energy,
        final_energy,
        worst_pivot_gap,
        worst_pivot_rel_vel,
        seg1_lin_vel,
        seg2_lin_vel,
        seg2_ang_vel,
    }
}

/// **零阻尼是逐位 no-op** —— 「加阻尼能力前后既有数值逐位相同」这条契约。
///
/// 实测（`dev` @ 批次 G，600 帧，§2.4 同参场景）末帧速度的位模式：
///
/// | 量 | 位模式 |
///---|---|
/// | `seg1` 线速度 `x` | `0x3e001519` |
/// | `seg1` 线速度 `y` | `0x3f860eef` |
/// | `seg2` 线速度 `x` | `0x3e386ac0` |
/// | `seg2` 线速度 `y` | `0x3fda906f` |
/// | `seg2` 角速度 `z` | `0xbf496bd2` |
///
/// **这些常量是「加阻尼能力之后」采的** —— 因为默认阻尼 `k = 0` ⇒ 该步是
/// 逐位 no-op ⇒ 它们**同时也是「加阻尼能力之前」的值**。同一事实的另一个
/// 证据是 234 个逐位黄金常量（`golden_island_fanout` 123 + `golden_split_regression`
/// 111）**一个字节都没改**却全部通过。
///
/// **谁会让它变红**：把默认阻尼改成非零、或者把阻尼阶段挪到求解之后
/// （两者都会改末帧速度）⇒ 这条断言就是那道闸门。
#[test]
fn zero_damping_keeps_the_scene_bit_exact() {
    let run = run_pendulum((0.0, 0.0));

    assert_eq!(
        run.seg1_lin_vel.x.to_bits(),
        0x3e00_1519,
        "seg1 线速度 x 的位模式变了（默认阻尼必须是无阻尼的逐位 no-op）"
    );
    assert_eq!(run.seg1_lin_vel.y.to_bits(), 0x3f86_0eef);
    assert_eq!(run.seg1_lin_vel.z.to_bits(), 0x0000_0000);
    assert_eq!(run.seg2_lin_vel.x.to_bits(), 0x3e38_6ac0);
    assert_eq!(run.seg2_lin_vel.y.to_bits(), 0x3fda_906f);
    assert_eq!(run.seg2_lin_vel.z.to_bits(), 0x0000_0000);
    assert_eq!(run.seg2_ang_vel.x.to_bits(), 0x0000_0000);
    assert_eq!(run.seg2_ang_vel.y.to_bits(), 0x0000_0000);
    assert_eq!(run.seg2_ang_vel.z.to_bits(), 0xbf49_6bd2);
}

/// **「最终静止」现在可达** —— §2.4 的后半句。
///
/// **单变量对照**：同一场景、**只改阻尼系数**。
///
/// 实测（600 帧 = 10 s）：
///
/// | 阻尼 `k` | 末帧 `\|v₂\|` | 末帧 `\|ω₂\|` | 末帧总能量 |
/// |---|---|---|---|
/// | `0.0`（无阻尼） | `1.717004` m/s | `0.78680146` rad/s | `-0.0916` J（能量守恒，`\|E\|` 峰值 `0.1793` J） |
/// | `2.0` | `0.00073444` m/s | `0.00032725` rad/s | `-12.274922` J（= 落到最低点的势能，动能耗尽） |
///
/// 无阻尼那一路**能量守恒**（`E` 在 `-0.092 … +0.179` J 之间周期性振荡）⇒
/// 摆锤一直在摆；加阻尼那一路能量**单调耗散**到最低点的势能 ⇒ 摆**停在最低点**。
///
/// 判据取自实测（`|v₂|` 实测 `7.34e-4`，阈值 `2e-3` ⇒ 余量 2.7 倍；
/// `|ω₂|` 实测 `3.27e-4`，阈值 `2e-3` ⇒ 余量 6.1 倍）。
#[test]
fn damped_pendulum_settles_to_rest() {
    const K: f32 = 2.0;
    const SETTLED_SPEED: f32 = 2.0e-3;

    let damped = run_pendulum((K, K));
    let control = run_pendulum((0.0, 0.0));

    // ① 加了阻尼 ⇒ 摆停下来（线速度与角速度都趋零）。
    let v2 = damped.seg2_lin_vel.length();
    let w2 = damped.seg2_ang_vel.length();
    assert!(
        v2 <= SETTLED_SPEED,
        "加阻尼后摆锤仍以 {v2} m/s 运动（应 ≤ {SETTLED_SPEED}）—— 「最终静止」不可达"
    );
    assert!(
        w2 <= SETTLED_SPEED,
        "加阻尼后摆锤仍以 {w2} rad/s 自转（应 ≤ {SETTLED_SPEED}）"
    );

    // ② **对照组**：同一场景不加阻尼 ⇒ 摆锤 10 秒后仍在高速摆动。
    //    （单变量对照 ⇒ 差异只能归因于阻尼本身）
    let control_v2 = control.seg2_lin_vel.length();
    assert!(
        control_v2 >= 1.0,
        "对照组前提失效：无阻尼时末帧速度只有 {control_v2} m/s（实测 1.717）⇒ \
         本测试分不出「阻尼起了作用」还是「场景本来就不动」"
    );
    assert!(
        v2 <= control_v2 * 0.01,
        "加阻尼后末帧速度 {v2} 应 ≤ 对照组的 1%（实测对照组 {control_v2}）"
    );

    // ③ 能量账：加阻尼那一路**耗散**到最低点的势能（动能被吃掉），
    //    无阻尼那一路**守恒**（能量在 0 附近振荡）。
    assert!(
        damped.final_energy < -12.0,
        "加阻尼后末帧总能量 {} J 应 < -12 J（摆落到最低点、动能被阻尼耗尽）",
        damped.final_energy
    );
    assert!(
        control.peak_energy <= 0.2,
        "对照组前提失效：无阻尼时能量不该守恒（实测峰值 {} J）",
        control.peak_energy
    );
}

/// **阻尼不得破坏关节约束** —— 阻尼是**求解前**施加的，求解器看到的是
/// 阻尼后的速度 ⇒ 子步结束时铰链仍咬合。
///
/// 实测（`k = 2.0`，600 帧）：最大枢轴间隙 `9.6955e-4 m`（无阻尼时
/// `2.1796e-3 m`）⇒ 加了阻尼反而**更紧**（摆停下来后不再拉扯枢轴）。
///
/// 阈值取自实测：`1e-2 m`（与 `l1_scenarios.rs` 的 §2.4 锚点同档），
/// 实测余量 10 倍。
#[test]
fn damping_keeps_the_hinge_constraint_satisfied() {
    const K: f32 = 2.0;
    let damped = run_pendulum((K, K));
    assert!(
        damped.worst_pivot_gap <= 1.0e-2,
        "加阻尼后铰链枢轴脱开：最大间隙 {} m（应 ≤ 1e-2）",
        damped.worst_pivot_gap
    );
}

/// **带阻尼场景的末帧速度逐位黄金** —— 「阻尼施加时机」这条决策的**闸门**。
///
/// **为什么需要它**:在 §2.4 同参场景上,把阻尼从「约束求解**之前**」挪到
/// **之后**,现有三条断言**全部照样绿** —— 因为:
/// - **位置口径**(枢轴间隙)在两种时机下**逐位相同**;
/// - **能量口径**(末帧 `E`)在两种时机下也**逐位相同**;
/// - **末帧速度**虽然**逐位不同**,却**没有任何一条断言钉它**。
///
/// ⇒ 「时机」这条决策一度**只有物理论证、没有闸门**。本条把它钉上。
///
/// 实测（600 帧，`k = 2.0`）末帧第 2 段杆的速度位模式：
///
/// | 实现 | `seg2` 线速度 `x` | `seg2` 线速度 `y` | `seg2` 角速度 `z` |
/// |---|---|---|---|
/// | **本实现**（求解前阻尼） | `0xba408735` | `0xb633c000` | `0xb9ab9275` |
/// | 变异 D1（阻尼在**积分后**） | `0xba3eefe0` | `0xb63243b4` | `0xb9aa2776` |
/// | 变异 D2（阻尼在**求解后、积分前**） | `0xba40a85f` | `0xb6bde000` | `0xb9a9d281` |
///
/// ⇒ **两个变体都立刻变红** ⇒ 这道闸门真的在守「时机」。
#[test]
fn damped_case_final_velocity_is_bit_exact() {
    let run = run_pendulum((2.0, 2.0));

    assert_eq!(
        run.seg2_lin_vel.x.to_bits(),
        0xba40_8735,
        "seg2 线速度 x 的位模式变了（阻尼的施加时机或衰减语义被改动）"
    );
    assert_eq!(run.seg2_lin_vel.y.to_bits(), 0xb633_c000);
    assert_eq!(run.seg2_lin_vel.z.to_bits(), 0x0000_0000);
    assert_eq!(run.seg2_ang_vel.x.to_bits(), 0x0000_0000);
    assert_eq!(run.seg2_ang_vel.y.to_bits(), 0x0000_0000);
    assert_eq!(
        run.seg2_ang_vel.z.to_bits(),
        0xb9ab_9275,
        "seg2 角速度 z 的位模式变了（阻尼的施加时机或衰减语义被改动）"
    );
}

/// **两端阻尼系数不同时，子步结束时铰链的速度约束仍被满足**。
///
/// 这是「阻尼必须施加在约束求解**之前**」那条论证的**可执行形式**。
///
/// **为什么必须用「相对速度」而不是「位置间隙」**:实测(600 帧,
/// `d1 = (0,0)` / `d2 = (5,5)`):
///
/// | 实现 | 最大枢轴**间隙**(位置口径) | 最大枢轴**相对速度**(速度口径,XY) |
/// |---|---|---|
/// | **本实现**（求解前阻尼） | `0.00096067024` | **`0.020928219`** |
/// | 变异 D1（阻尼在**积分后**） | `0.00096067024`（**逐位相同**） | **`0.053793713`** |
/// | 变异 D2（阻尼在**求解后、积分前**） | `0.0011324368` | `0.020928220`（几乎相同） |
///
/// ⇒ **位置间隙抓不到 D1**（逐位相同），**相对速度抓不到 D2**（几乎相同），
/// **两者合起来才覆盖得住**；再加上一条
/// [`damped_case_final_velocity_is_bit_exact`] 的逐位黄金 ⇒ 两种时机错误
/// **都**被抓住。
///
/// 阈值取自实测：正确实现 `0.020928219`，变异 D1 `0.053793713`
/// ⇒ 阈值 `0.035` 落在两者之间（正确实现余量 1.67×，D1 超出 1.54×）。
#[test]
fn mixed_damping_keeps_the_joint_velocity_constraint() {
    const MAX_REL_VEL: f32 = 0.035;

    let run = run_pendulum_mixed((0.0, 0.0), (5.0, 5.0));
    assert!(
        run.worst_pivot_rel_vel <= MAX_REL_VEL,
        "两端阻尼系数不同时，子步结束时铰链枢轴的相对速度达到 {} m/s（应 ≤ {MAX_REL_VEL}）\
         —— 阻尼被施加在了约束求解之后（实测：本实现 0.020928219，变异 D1 0.053793713）",
        run.worst_pivot_rel_vel
    );
}

/// **入口校验**:负的 / 非有限的阻尼系数必须**报错**，不得被静默丢弃。
///
/// 求解器侧的守卫是 `k > 0.0` ⇒ 负阻尼会被**当成无阻尼**（"用户以为加了
/// 阻尼、实际没加"）。静默丢弃的代价远高于报错 ⇒ `World::add_body` 拒绝。
#[test]
fn add_body_rejects_invalid_damping_coefficients() {
    let mut world = World::new(pendulum_cfg());

    let cases = [
        (-1.0_f32, 0.0_f32, "负线性阻尼", "线性阻尼系数非有限或为负"),
        (0.0_f32, -1.0_f32, "负角阻尼", "角阻尼系数非有限或为负"),
        (f32::NAN, 0.0, "NaN 线性阻尼", "线性阻尼系数非有限或为负"),
        (0.0, f32::INFINITY, "Inf 角阻尼", "角阻尼系数非有限或为负"),
    ];
    for (linear, angular, label, expected) in cases {
        let desc = BodyDesc {
            damping_linear: linear,
            damping_angular: angular,
            ..BodyDesc::sphere(Vec3::ZERO, 0.5, 1.0)
        };
        assert_eq!(
            world.add_body(desc).unwrap_err(),
            RuntimeError::InvalidShape(expected),
            "{label} 必须被拒绝（静默丢弃 = 用户以为阻尼已设上）"
        );
    }

    // 拒绝是**原子**的：世界里一个 body 都不该留下。
    assert_eq!(world.body_count(), 0, "被拒绝的 body 不应留下残留");
}
