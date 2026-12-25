//! **摩擦链的守护测试**（批次 K）。
//!
//! ## 这条钉的是什么
//!
//! `WorldConfig::friction_mu` 此前**没有**接到求解器 —— `World::new` 构造
//! `SolverConfig` 时只带了 `iterations` / `bias_beta`，**没带 μ** ⇒ 求解器一直用
//! `FrictionConfig::default()` 的 **0.3** ⇒ 那个旋钮是**死的**。
//!
//! 实测（2026-12-25，批次 K 探针）：平地上带初速 `v₀ = 2 m/s` 的方块，
//! `μ ∈ {0.0, 0.3, 1.0}` 三档的 300 帧位移**逐位完全相同**
//! ⇒ 用户改 μ **什么都不发生**。
//!
//! ## 为什么用**方块**而不是球
//!
//! 球会**滚**：摩擦把滑动转成滚动后，末速度恒为 `(5/7)v₀` —— 与 μ **无关**
//! ⇒ 球只能测到「有没有摩擦」，测不到「μ 是多少」。
//! 方块**不会滚** ⇒ 有摩擦时它**完全停住**，停止距离 `v₀²/(2μg)` ∝ `1/μ`
//! ⇒ μ 的大小直接体现在位移上。
//!
//! ## 场景为什么是「平地上滑行」而不是「斜坡」
//!
//! 斜坡需要**旋转**地面，而 `gvpe-runtime` 的 `KNOWN_GAPS` **#10**
//! 「旋转体（yaw 后）场景求解器发散」是**开放**缺陷 ⇒ 斜坡场景会被那个缺陷污染
//! （实测：球直接穿坡坠落）。平地滑行**不涉及旋转** ⇒ 测的是摩擦本身。
//!
//! ## 两条踩过的坑（写下来免得下次再踩）
//!
//! 1. **球的自转轴不是 y**：球沿 +x 在地面上滚 ⇒ 自转轴是 **z**（`n × v`）
//!    ⇒ 读 `ang_vel.y` 恒为 **0**。⇒ 本文件读**角速度的模**（`Vec3::length()`），
//!    不假设轴向。
//! 2. **运行期改 μ 之前，方块必须还醒着**：被刹住的方块会**入睡**，
//!    而入睡体在生产路径上**不再参与求解** ⇒ 之后无论 μ 改成什么，
//!    它都**一动不动**（实测位移 **0 m**）⇒ 那条判据**测不出 μ 有没有变**。
//!    ⇒ 运行期改 μ 的用例**从 μ = 0 起步**（方块一路滑、**永不入睡**），
//!    再把 μ 改成 0.3 ⇒ 「刹住」这件事才是可观测的。

use gvpe_math::{Quat, Vec3};
use gvpe_runtime::{BodyDesc, ShapeSpec, World, WorldConfig};

/// 静态地面：顶面在 `y = 0`。
///
/// ⚠️ `BodyDesc::cube(position, half_extent, mass)` 的**第三参是质量**，
/// 不是朝向 —— 静态地面必须传 `0.0`（传 `10.0` 会得到一个**会掉走的**动力方块）。
fn ground() -> BodyDesc {
    BodyDesc::cube(Vec3::new(0.0, -20.0, 0.0), 20.0, 0.0)
}

/// 方块（`0.5 × 0.25 × 0.5` 半尺寸，质量 1 kg），初速 `v0` 沿 +x。
fn sliding_box(world: &mut World, v0: f32) -> u32 {
    world
        .add_body(BodyDesc {
            shape: ShapeSpec::box3(Vec3::new(0.5, 0.25, 0.5)),
            // 离地 1 mm ⇒ 第一帧就有穿透 ⇒ 接触组从一开始就成立
            position: Vec3::new(0.0, 0.251, 0.0),
            rotation: Quat::IDENTITY,
            mass: 1.0,
            inertia_diag: [1.0; 3],
            lin_vel: Vec3::new(v0, 0.0, 0.0),
            ang_vel: Vec3::ZERO,
            damping_linear: 0.0,
            damping_angular: 0.0,
        })
        .expect("方块")
}

/// 跑 `frames` 帧，返回方块的水平位移（米）。
fn slide_distance(mu: f32, v0: f32, frames: u32) -> f32 {
    let mut world = World::new(WorldConfig {
        substeps: 4,
        iterations: 12,
        friction_mu: mu,
        ..WorldConfig::default()
    });
    world.add_body(ground()).expect("地面");
    let body = sliding_box(&mut world, v0);
    let start = world.transform(body).expect("transform").0;
    for _ in 0..frames {
        world.step(1.0 / 60.0).expect("step");
    }
    let end = world.transform(body).expect("transform").0;
    (end.x - start.x).abs()
}

/// **`friction_mu` 真的生效** —— 守护测试。
///
/// 物理口径（`v₀ = 2 m/s`、`g = 9.81`）：
///
/// | μ | 理论停止距离 `v₀²/(2μg)` |
/// |---|---|
/// | 0 | 永不停 ⇒ 5 秒滑 `v₀·T = 10 m` |
/// | 0.3 | **0.68 m** |
/// | 1.0 | **0.20 m** |
///
/// 判据用**物理推出来的量**而不是抄来的数字（抄来的数字会随求解器细节漂移）：
/// 「μ = 0 一路滑到底」+「μ 越大停得越近」+「μ = 1.0 时几乎没滑」。
#[test]
fn friction_mu_actually_changes_the_simulation() {
    let d0 = slide_distance(0.0, 2.0, 300);
    let d03 = slide_distance(0.3, 2.0, 300);
    let d1 = slide_distance(1.0, 2.0, 300);

    assert!(
        d0 > 8.0,
        "μ = 0 时方块不该被减速（5 秒应滑 ≈ 10 m），实测位移 {d0} m —— \
         摩擦是不是没接进求解器？"
    );
    assert!(
        d1 < 1.0,
        "μ = 1.0 时方块几乎不该滑动（理论停止距离 ≈ 0.20 m），实测位移 {d1} m"
    );
    assert!(
        d03 < d0 * 0.2,
        "μ = 0.3 时的位移应远小于 μ = 0 的 {d0} m（理论 ≈ 0.68 m），实测 {d03} m"
    );
    assert!(
        d1 < d03,
        "μ 越大停得越近：μ=1.0 的位移 {d1} m 应小于 μ=0.3 的 {d03} m"
    );
}

/// **运行期改 μ 也要生效** —— 守护测试。
///
/// [`gvpe_runtime::World::config_mut`] 允许调用方逐帧改配置 ⇒ μ 的改动必须在
/// **下一次** [`gvpe_runtime::World::step`] 就推进求解器，而不是只在构造时生效一次。
///
/// **为什么从 μ = 0 起步**(见文件头的「踩过的坑」第 2 条)：被刹住的方块会**入睡**,
/// 而入睡体在生产路径上**不再参与求解** ⇒ 若从 μ = 0.3 起步,方块在改 μ 之前
/// 就已经睡着 ⇒ 之后无论 μ 改成什么它都一动不动 ⇒ 那条判据**测不出任何东西**
/// (实测:那种写法下测得「改 μ 后位移 0 m」,红绿不分)。
///
/// ⇒ 本条从 **μ = 0** 起步:方块一路滑行、**永不入睡** ⇒ 运行期改成 0.3 之后
/// 「被刹住」这件事才是**可观测**的。
#[test]
fn friction_mu_takes_effect_when_changed_mid_run() {
    let mut world = World::new(WorldConfig {
        substeps: 4,
        iterations: 12,
        friction_mu: 0.0,
        ..WorldConfig::default()
    });
    world.add_body(ground()).expect("地面");
    let body = sliding_box(&mut world, 2.0);
    let start = world.transform(body).expect("transform").0;

    // 前 60 帧：μ = 0 ⇒ 一路滑（1 秒 ≈ 2.0 m），且**不会入睡**。
    for _ in 0..60 {
        world.step(1.0 / 60.0).expect("step");
    }
    let after_slide = world.transform(body).expect("transform").0;
    let slid = (after_slide.x - start.x).abs();
    assert!(
        slid > 1.9,
        "μ = 0 时方块应一路滑（60 帧 ≈ 2.0 m），实测 {slid} m"
    );

    // 运行期把 μ 改成 0.3 ⇒ 之后必须被刹住（理论停止距离 v₀²/(2μg) = 0.68 m）。
    world.config_mut().friction_mu = 0.3;
    for _ in 0..300 {
        world.step(1.0 / 60.0).expect("step");
    }
    let end = world.transform(body).expect("transform").0;
    let braking = (end.x - after_slide.x).abs();
    let v = world.velocity(body).expect("velocity").0.x;

    assert!(
        braking < 1.0,
        "运行期把 μ 改成 0.3 之后方块应被刹住（理论停止距离 ≈ 0.68 m），实测 {braking} m —— \
         μ 是不是只在构造时接了一次？"
    );
    assert!(
        v.abs() < 0.05,
        "运行期改 μ 之后末速应接近 0（方块已停住），实测 {v} m/s"
    );
}

/// **承载着的接触确实拿到了摩擦界** —— 守护测试。
///
/// ## 这条钉的是什么
///
/// `gvpe-solver` `KNOWN_GAPS` #4「零穿透的承载接触拿不到摩擦边界」的**反面**：
/// 那条缺口的**代码机制**是真的（`sync_friction_bounds` 认接触组要求法向行
/// `|bias| > EPSILON`，而 `bias = -bias_beta · penetration / dt` ⇒ 零穿透即
/// `bias == 0` ⇒ 该接触组不被识别 ⇒ 摩擦行保持**零宽度**边界），
/// 但它的**前提**「**承载着的**接触也可能零穿透」在实测中**不可达**：
///
/// | 实测（2026-12-25，批次 K 探针） | 读数 |
/// |---|---|
/// | 静止球压在平地上，稳态穿透 | **8.3240867e-4 m** ≫ 识别阈值 **2.484e-9 m** |
/// | §2.3 的 500 球堆，300 帧 × 4 子步 | 接触点累计 **636513** 个、**漏判 0 个（0.00%）**、穿透**精确为 0** 的 **0** 个 |
/// | `bias_beta ∈ {0.0, 0.05, 0.2}` 三档，静止球 80 个接触点 | 每档**漏判 1 个**，且那 1 个是**接触刚创建的那一个子步**（彼时法向 λ 尚未累积 ⇒ 摩擦界即使被识别也是 0 ⇒ 无害） |
///
/// ⇒ 所以**真正该被守住的不变量**不是「零穿透接触组拿不到摩擦界」，
/// 而是「**承载着的**接触拿得到摩擦界」—— 本条用**黑盒**方式钉它：
///
/// * 球带初速 `v₀ = 2 m/s`、**不自转**地滑过平地 ⇒ 摩擦必须把它**转成滚动**
///   （末速降到 `(5/7)v₀ ≈ 1.4286 m/s`，同时**开始自转**）；
/// * 若承载接触拿不到摩擦界（零宽度界 ⇒ 摩擦冲量恒 0），球会**一直滑下去**
///   （末速保持 **2.0 m/s**、角速度保持 **0**）。
///
/// ⇒ `μ = 0` 那条是**对照组**：它必须**保持** `v₀ = 2.0 m/s`、零自转
/// （`μ · λ_n = 0` ⇒ 摩擦界宽度为 0 ⇒ 零摩擦）—— 这同时证明
/// 「摩擦真的由 μ 控制」，而不只是「有个恒定的摩擦」。
///
/// ⚠️ **读角速度的模，不读 `ang_vel.y`**：球沿 +x 滚 ⇒ 自转轴是 **z**
/// （`n × v`）⇒ `ang_vel.y` 恒为 **0**，读它会把「有摩擦」误判成「没摩擦」。
#[test]
fn a_load_bearing_contact_receives_friction_bounds() {
    /// 跑一颗带初速 `v0`、**不自转**的球，返回 `(末速, 末角速度的模)`。
    fn roll_out(mu: f32, v0: f32, frames: u32) -> (f32, f32) {
        let mut world = World::new(WorldConfig {
            substeps: 4,
            iterations: 12,
            friction_mu: mu,
            ..WorldConfig::default()
        });
        world.add_body(ground()).expect("地面");
        let ball = world
            .add_body(
                BodyDesc::sphere(Vec3::new(0.0, 0.5, 0.0), 0.5, 1.0)
                    .with_linear_velocity(Vec3::new(v0, 0.0, 0.0)),
            )
            .expect("球");
        for _ in 0..frames {
            world.step(1.0 / 60.0).expect("step");
        }
        let (v, w) = world.velocity(ball).expect("velocity");
        (v.x, w.length())
    }

    // 对照组：μ = 0 ⇒ 零摩擦 ⇒ 速度保持、自转恒 0。
    let (v0_final, w0_final) = roll_out(0.0, 2.0, 300);
    assert!(
        (v0_final - 2.0).abs() < 1.0e-4,
        "μ = 0 时球不该被减速（5 秒应滑 10 m），实测末速 {v0_final} m/s"
    );
    assert!(
        w0_final < 1.0e-6,
        "μ = 0 时球不该被力矩带动，实测末角速度 {w0_final} rad/s"
    );

    // 主体：μ = 0.3（默认）⇒ 摩擦把滑动转成滚动 ⇒ 末速降到 (5/7)v₀ ≈ 1.4286。
    let (v_final, w_final) = roll_out(0.3, 2.0, 300);
    assert!(
        v_final < 1.6,
        "承载接触必须拿到摩擦界：球带初速滑行应被摩擦转成滚动（末速 ≈ 1.4286 m/s），\
         实测末速 {v_final} m/s —— 是不是承载接触的摩擦界是零宽度？"
    );
    assert!(
        w_final > 0.5,
        "摩擦必须同时给球力矩（滑动 → 滚动）：实测末角速度 {w_final} rad/s \
         （滚动态理论值 ≈ (5/7)v₀/r = 2.857 rad/s）"
    );
}
