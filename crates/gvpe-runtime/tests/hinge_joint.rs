//! 铰链关节（`JointKind::Hinge`）的能力锚点。
//!
//! ## 这个文件为什么存在
//!
//! `33_typical_game_scenarios.md` §2.4 Jointed Pendulum 需要的 `Hinge`
//! 关节，本批才第一次真正落地。此前**全仓没有任何测试跑过铰链**（连 `Fixed`
//! 关节也只有行构造回归、没被物理步进过）⇒ 铰链的角行是否真的按设计工作，
//! **从未被物理验证**。
//!
//! 本文件钉住铰链的**三条语义承诺**（逐条对应 `GVPE-DOC-18` §7.1 / §18.2）：
//!
//! 1. **锁住面外两个角自由度**（绕垂直于铰链轴的两轴的相对角速度 → 0）；
//! 2. **放开绕铰链轴的那一个角自由度**（相对角速度可以沿轴自由）；
//! 3. **枢轴点始终重合**（3 条点行的语义）。
//!
//! 另外钉住本批新增的一条引擎级语义：**关节相连的两个体不参与彼此碰撞**
//! （`gvpe-runtime` `KNOWN_GAPS` #12 的落地行为）。
//!
//! ## 断言的来源
//!
//! 全部来自**实测**（2026-12-22 探针逐帧读数），不是拍脑袋的「合理值」：
//! 实测面外自转 `ω_x = 3.0 rad/s` 在**第 1 帧**即被压到 `0.000000`；
//! 实测绕轴自转 `ω_z = 1.0 rad/s` 在 60 帧后仍为 `1.000000`（未被约束吃掉）。
//!
//! ## 变异对照查出来的一件事（2026-12-22）
//!
//! 本文件最初只有「面外锁定」一条断言，文档里写的是「本条就是那道回归闸门」。
//! **变异对照把这句写错了** —— 把 `gvpe-solver` 的 `sync_friction_bounds` 修复
//! 回退后，本文件**照样 6 passed / 0 failed**。
//! 根因：面外自转绕的是杆的长轴，**枢轴落在这根轴上、转起来不动** ⇒
//! 3 条点行的位置误差**恒为 0** ⇒ 旧判据根本不触发 ⇒ 场景**自掩蔽**。
//! ⇒ 补了
//! [`hinge_locks_out_of_plane_rotation_with_pivot_misalignment`]
//! （给枢轴 10 μm 级装配失配，逼旧判据触发）：变异态实测 `ω_x = 2.953646898`
//! ⇒ 它才是那道缺陷的黑盒闸门。

use gvpe_math::{Quat, Vec3};
use gvpe_runtime::{BodyDesc, JointSpec, ShapeSpec, World, WorldConfig};

/// 均质长方体（薄杆）的惯量对角（`m/3 · (b²+c², a²+c², a²+b²)`）。
// `suboptimal_flops` 会建议把 `mass * (b*b + c*c) / 3.0` 改成
// `c.mul_add(c, ...)` —— 但 `mul_add` 是**融合乘加**，舍入结果与本文件
// 记录的实测读数（惯量 ⇒ 角约束要消掉的角动量）**逐位不同**;改成 mul_add
// 就变成在比「融合 vs 非融合」，不是同一件事。故显式豁免
// （与 `crates/gvpe-runtime/tests/l1_scenarios.rs` 同口径）。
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

/// 零重力配置（测「铰链自己的语义」时不引入重力矩的干扰）。
fn zero_gravity_cfg() -> WorldConfig {
    WorldConfig {
        gravity: Vec3::ZERO,
        substeps: 4,
        iterations: 12,
        ..WorldConfig::default()
    }
}

/// 造一个「静态锚 + 一根薄杆 + 一条铰链」的场景。
///
/// - 锚在 `(0, 0.2, 0)`，枢轴点 `(0, 0, 0)`；
/// - 杆水平伸在 `x ∈ [0, 1]`（薄杆半尺寸 `(0.5, 0.05, 0.05)`、质量 1）；
/// - 铰链轴 = **局部 Z**（⇒ 摆动平面 = XY 平面）。
///
/// `pivot_misalignment_z` = 杆端锚点在 **Z 向**的失配量（米）—— 模拟装配误差。
/// 取 `0.0` 即枢轴精确咬合。
///
/// 返回 `(world, 杆的稠密索引)`。
fn hinge_scene(cfg: WorldConfig, pivot_misalignment_z: f32) -> (World, u32) {
    let mut world = World::new(cfg);
    let anchor_idx = world
        .add_body(mount(Vec3::new(0.0, 0.2, 0.0), 0.1))
        .expect("锚");
    let seg_idx = world
        .add_body(rod(
            Vec3::new(0.5, 0.0, 0.0),
            Vec3::new(0.5, 0.05, 0.05),
            1.0,
        ))
        .expect("杆");
    let anchor = world.handle(anchor_idx).expect("锚句柄");
    let seg = world.handle(seg_idx).expect("杆句柄");
    world
        .add_joint(JointSpec::Hinge {
            body_a: anchor,
            body_b: seg,
            anchor_a: Vec3::new(0.0, -0.2, 0.0),
            anchor_b: Vec3::new(-0.5, 0.0, pivot_misalignment_z),
            axis: Vec3::Z,
            compliance: 0.0,
        })
        .expect("铰链");
    (world, seg_idx)
}

/// 铰链**锁住面外两个角自由度**：绕垂直于铰链轴（Z）的方向的自转必须被压到 0。
///
/// ## 这条钉的是什么
///
/// 铰链的**语义**：面外两个角自由度必须被锁住（绕轴那一个必须放开，
/// 见 [`hinge_frees_rotation_about_its_own_axis`]）。
///
/// ## ⚠️ 这条**不是** `sync_friction_bounds` 旧判据的回归闸门（变异对照实测）
///
/// 角行的 `bias` 恒为 0（只锁角速度、不修正角位置误差），而**角行恰好是
/// 「`bias == 0` 的行」** —— 求解器里有一处按「`bias != 0` + 后两行
/// `bias == 0`」识别**接触组**的启发式（`gvpe-solver` 的
/// `sync_friction_bounds`）。若不把关节行排除在外，两条角行会被刷上
/// `±μ·|λ|` 的边界 ⇒ 角约束从双边变成单边且量级只有摩擦 ⇒
/// **铰链锁不住面外**。
///
/// **但本场景对该缺陷是「自掩蔽」的**：绕杆长轴 X 自转时，**枢轴落在 X 轴上、
/// 转起来不动** ⇒ 3 条点行的位置误差**恒为 0** ⇒ 点行的 `bias` 恒为 0 ⇒
/// 旧判据**根本不触发**。
/// **变异对照实测(2026-12-22)**:把 `sync_friction_bounds` 的修复回退后,
/// 本条**照样绿**(`6 passed / 0 failed`)⇒ 它抓不住那条缺陷。
/// ⇒ 真正的黑盒闸门是
/// [`hinge_locks_out_of_plane_rotation_with_pivot_misalignment`]
/// （给枢轴一个微米级失配，逼旧判据触发），
/// 白盒闸门是 `gvpe-solver` 的 `friction_group_tests`。
///
/// 本条保留为**铰链语义本身**的锚点(它与修没修那条缺陷无关,一直是对的)。
#[test]
fn hinge_locks_out_of_plane_rotation() {
    let (mut world, seg_idx) = hinge_scene(zero_gravity_cfg(), 0.0);
    // 直接改初速：给一个**面外**自转（绕杆的长轴 X）。
    world
        .set_velocity(seg_idx, Vec3::ZERO, Vec3::new(3.0, 0.0, 0.0))
        .expect("注入面外自转");

    world.step(1.0 / 60.0).expect("step");
    let (_, w) = world.velocity(seg_idx).expect("velocity");
    assert!(
        w.x.abs() < 1.0e-3,
        "铰链必须锁住绕 X 的相对角速度，实测 ω_x = {}（应 ≈ 0）",
        w.x
    );
}

/// 铰链在**枢轴有微米级装配失配**时，**仍然**必须锁住面外两个角自由度。
///
/// ## 这条才是 `sync_friction_bounds` 旧判据的黑盒闸门
///
/// [`hinge_locks_out_of_plane_rotation`] 对那条缺陷是**自掩蔽**的
/// （详见它的文档注释）：绕杆长轴 X 自转时枢轴不动 ⇒ 点行的 `bias` 恒为 0
/// ⇒ 旧判据根本不触发 ⇒ 变异对照实测它**照样绿**。
///
/// 要触发旧判据，必须让**某一条点行的位置误差不为 0**。这里给杆端锚点的
/// 局部 Z 偏 **1e-5 m**（10 μm 级装配误差）⇒ 点行 Z 的 `bias != 0` ⇒
/// 旧判据在 `i = 点行 Z` 处命中 ⇒ **两条角行**被刷上 `±μ·|λ_点行Z|` 的边界。
///
/// ## 失配量是**扫出来**的，不是猜的
///
/// 2026-12-22 探针实测（`ω_x = 3.0` 注入、1 帧后读数）：
///
/// | 枢轴 Z 失配 | 修复后 `ω_x` | 修复前（变异对照）`ω_x` |
/// |---|---|---|
/// | `0` | `0.000000` | `0.000000`（**自掩蔽**，旧判据不触发） |
/// | `1e-6 m` | `0.000000` | `2.995364666` |
/// | **`1e-5 m`**（本条取用） | **`0.000000`** | **`2.953646898`** |
/// | `1e-4 m` | `0.000000` | `2.536485434` |
/// | `1e-3 m` | `0.000000` | `0.000000`（摩擦界已大到不构成约束） |
///
/// 取 `1e-5 m`：落在「旧判据触发」窗口 `[1e-6, 1e-4]` 的**中部**，两侧都有余量。
/// 窗口两端的机理：失配越小 ⇒ 点行 Z 需要的冲量 `λ` 越小 ⇒ 刷上去的摩擦界
/// `±μ·|λ|` 越小 ⇒ 角行被钳得越死；失配越大 ⇒ 摩擦界越大 ⇒ 角行反而还能
/// 拿到够用的冲量 ⇒ 缺陷被掩盖。
///
/// 断言阈值 `1e-3` 与实测读数差 **三个数量级**（`2.95` vs `0.000000`），
/// 是从上面这张实测表来的，不是拍脑袋的「合理值」。
#[test]
fn hinge_locks_out_of_plane_rotation_with_pivot_misalignment() {
    let (mut world, seg_idx) = hinge_scene(zero_gravity_cfg(), 1.0e-5);
    world
        .set_velocity(seg_idx, Vec3::ZERO, Vec3::new(3.0, 0.0, 0.0))
        .expect("注入面外自转");

    world.step(1.0 / 60.0).expect("step");
    let (_, w) = world.velocity(seg_idx).expect("velocity");
    assert!(
        w.x.abs() < 1.0e-3,
        "铰链在枢轴有 1e-5 m 失配时仍必须锁住绕 X 的相对角速度，实测 ω_x = {}（应 ≈ 0）",
        w.x
    );
}

/// 铰链**放开绕自身轴的那一个角自由度**：绕轴自转不该被约束吃掉。
///
/// 与 [`hinge_locks_out_of_plane_rotation`] 是一对**互为反向**的断言：
/// 只锁不放 ⇒ 铰链退化成固定关节；只放不锁 ⇒ 铰链退化成球窝。
///
/// ## 初值必须与铰链一致（否则测的是「初值纠正」而不是「自由度」）
///
/// 铰链的枢轴在杆的**自由端**（距质心 0.5 m）。若只给角速度 `ω_z = 1` 而不给
/// 线速度，**枢轴点本身在动**（`v_pivot = ω × r = (0, -0.5, 0)`）⇒ 枢轴点行
/// 会去纠正它 ⇒ 施加在枢轴上的冲量**对质心有力矩** ⇒ 自转被削。
/// **实测**：只给角速度时 60 帧后 `ω_z` 从 `1.0` 掉到 `0.25186738`
/// —— 而这**恰恰是角动量守恒的正确结果**（绕枢轴的角动量 `I_zz·ω_z + m·(r×v)_z`
/// 在冲量前后守恒，实测 `0.0842` 前后一致），**不是引擎的缺陷**。
///
/// 所以这里给的是**绕枢轴自转**的正确初态：`ω = (0,0,1)` 且
/// `v_cm = ω × (r_cm - r_pivot) = (0, 0.5, 0)` ⇒ 枢轴点速度为零、约束天然满足
/// ⇒ 60 帧后 `ω_z` 必须**原样保留**。
#[test]
fn hinge_frees_rotation_about_its_own_axis() {
    let (mut world, seg_idx) = hinge_scene(zero_gravity_cfg(), 0.0);
    world
        .set_velocity(seg_idx, Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.0, 0.0, 1.0))
        .expect("注入绕枢轴的自转");

    for _ in 0..60 {
        world.step(1.0 / 60.0).expect("step");
    }
    let (_, w) = world.velocity(seg_idx).expect("velocity");
    assert!(
        (w.z - 1.0).abs() < 1.0e-3,
        "绕铰链轴（Z）的自转必须保留，实测 ω_z = {}（应 ≈ 1.0）",
        w.z
    );
}

/// 铰链的**枢轴点必须始终重合**（3 条点行的语义）。
///
/// 实测：180 帧后最大间隙 `1.48e-3 m`（Baumgarte 位置修正下的稳态残差）。
#[test]
fn hinge_pivot_stays_coincident() {
    let (mut world, seg_idx) = hinge_scene(
        WorldConfig {
            substeps: 4,
            iterations: 12,
            ..WorldConfig::default()
        },
        0.0,
    );
    let mut worst = 0.0_f32;
    for _ in 0..180 {
        world.step(1.0 / 60.0).expect("step");
        let (p_anchor, r_anchor) = world.transform(0).expect("锚");
        let (p_seg, r_seg) = world.transform(seg_idx).expect("杆");
        let wa = p_anchor + r_anchor.rotate_vec3(Vec3::new(0.0, -0.2, 0.0));
        let wb = p_seg + r_seg.rotate_vec3(Vec3::new(-0.5, 0.0, 0.0));
        let gap = (wa - wb).length();
        if gap > worst {
            worst = gap;
        }
    }
    assert!(
        worst <= 1.0e-2,
        "铰链枢轴必须咬合，实测最大间隙 {worst} m（应 ≤ 1e-2）"
    );
}

/// **关节相连的两个体不参与彼此碰撞**（本批新增的引擎语义）。
///
/// 两个由铰链相连的 box **端对端相接**（共享一个面）时，一相对转动就必然
/// 互相穿模；而「接触禁止穿透」与「关节要求锚点重合」在枢轴处是**互相矛盾**
/// 的两条约束 ⇒ 求解器在两者之间来回拉扯 ⇒ 场景发散。
///
/// 实测（2026-12-22）：过滤前该场景第 1 帧就把枢轴拉开 `1.76e-1 m`、
/// 3 帧内发散到 `5.24e11 m`；过滤后 `contact_manifolds = 0`、枢轴稳定咬合。
#[test]
fn joint_connected_bodies_do_not_generate_contacts() {
    let mut world = World::new(WorldConfig {
        substeps: 4,
        iterations: 12,
        ..WorldConfig::default()
    });
    // 两段薄杆**正好相接**于 x = 1（共享一个面）。
    let seg1_idx = world
        .add_body(rod(
            Vec3::new(0.5, 0.0, 0.0),
            Vec3::new(0.5, 0.05, 0.05),
            1.0,
        ))
        .expect("第 1 段");
    let seg2_idx = world
        .add_body(rod(
            Vec3::new(1.5, 0.0, 0.0),
            Vec3::new(0.5, 0.05, 0.05),
            1.0,
        ))
        .expect("第 2 段");
    let seg1 = world.handle(seg1_idx).expect("第 1 段句柄");
    let seg2 = world.handle(seg2_idx).expect("第 2 段句柄");
    world
        .add_joint(JointSpec::Hinge {
            body_a: seg1,
            body_b: seg2,
            anchor_a: Vec3::new(0.5, 0.0, 0.0),
            anchor_b: Vec3::new(-0.5, 0.0, 0.0),
            axis: Vec3::Z,
            compliance: 0.0,
        })
        .expect("铰链");

    let mut last = None;
    for _ in 0..30 {
        last = Some(world.step(1.0 / 60.0).expect("step"));
    }
    let stats = last.expect("至少跑过一帧");
    assert_eq!(
        stats.contact_manifolds, 0,
        "关节相连的两个体不应产接触流形（实测 {}）—— 窄相的关节过滤没生效？",
        stats.contact_manifolds
    );
}

/// **正向对照**：**没有**关节相连的一对体**照常**产接触流形。
///
/// 没有这一条，上一条有可能因为「窄相根本没跑」而恒绿。
///
/// ## 为什么查的是**第 0 帧**而不是最后一帧（2026-12-23 更正）
///
/// 这条测的是**静态性质**：「窄相的关节过滤没有误杀无关体」。但原实现查的是
/// **第 30 帧**的 `contact_manifolds` —— 那是**动态**性质（这一对体还能重叠多久），
/// 于是它悄悄变成了「接触求解有多快把两体推开」的度量。
///
/// 求解器形态改成逐行 Gauss–Seidel 之后，接触求解更干脆：两体在 30 帧内被
/// 推开、**不再重叠** ⇒ 第 30 帧本就不该有流形 ⇒ 断言失败（实测 0）。
/// **这不是回归**：过滤器该放行的体，第 0 帧照样放行了。
///
/// 两体初始就重叠 `0.1 m`（`x ∈ [0,1]` 与 `x ∈ [0.9,1.9]`）⇒ **第 0 帧必有
/// 流形**，这才是「过滤器没误杀」的直接证据。末帧仍单独记录，供诊断对照。
#[test]
fn unconnected_touching_bodies_still_collide() {
    let mut world = World::new(WorldConfig {
        substeps: 4,
        iterations: 12,
        ..WorldConfig::default()
    });
    world
        .add_body(rod(
            Vec3::new(0.5, 0.0, 0.0),
            Vec3::new(0.5, 0.05, 0.05),
            1.0,
        ))
        .expect("第 1 段");
    world
        .add_body(rod(
            Vec3::new(1.4, 0.0, 0.0),
            Vec3::new(0.5, 0.05, 0.05),
            1.0,
        ))
        .expect("第 2 段");

    let first = world.step(1.0 / 60.0).expect("step");
    let mut last = first;
    for _ in 0..29 {
        last = world.step(1.0 / 60.0).expect("step");
    }
    assert!(
        first.contact_manifolds > 0,
        "没有关节相连的一对重叠体必须照常产接触流形（第 0 帧实测 {}）—— \
         窄相的关节过滤误杀了无关体？",
        first.contact_manifolds
    );
    println!(
        "PROBE unconnected touching: first_manifolds={} last_manifolds={}",
        first.contact_manifolds, last.contact_manifolds
    );
}

/// 删掉关节 ⇒ 那一对体**恢复**互相碰撞（过滤的生命周期）。
#[test]
fn removing_the_joint_restores_the_collision() {
    let mut world = World::new(WorldConfig {
        substeps: 4,
        iterations: 12,
        ..WorldConfig::default()
    });
    let seg1_idx = world
        .add_body(rod(
            Vec3::new(0.5, 0.0, 0.0),
            Vec3::new(0.5, 0.05, 0.05),
            1.0,
        ))
        .expect("第 1 段");
    let seg2_idx = world
        .add_body(rod(
            Vec3::new(1.5, 0.0, 0.0),
            Vec3::new(0.5, 0.05, 0.05),
            1.0,
        ))
        .expect("第 2 段");
    let seg1 = world.handle(seg1_idx).expect("第 1 段句柄");
    let seg2 = world.handle(seg2_idx).expect("第 2 段句柄");
    let joint_id = world
        .add_joint(JointSpec::Hinge {
            body_a: seg1,
            body_b: seg2,
            anchor_a: Vec3::new(0.5, 0.0, 0.0),
            anchor_b: Vec3::new(-0.5, 0.0, 0.0),
            axis: Vec3::Z,
            compliance: 0.0,
        })
        .expect("铰链");

    for _ in 0..5 {
        world.step(1.0 / 60.0).expect("step");
    }
    let with_joint = world.step(1.0 / 60.0).expect("step");
    assert_eq!(with_joint.contact_manifolds, 0, "有铰链时不该产接触流形");

    world.remove_joint(joint_id).expect("删铰链");
    let without_joint = world.step(1.0 / 60.0).expect("step");
    assert!(
        without_joint.contact_manifolds > 0,
        "删掉铰链后这一对体必须恢复碰撞（实测 {}）—— 相连体对表没同步？",
        without_joint.contact_manifolds
    );
}
