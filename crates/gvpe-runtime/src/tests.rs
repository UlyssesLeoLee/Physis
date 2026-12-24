//! `gvpe-runtime` 场景级测试。
//!
//! ## 断言的来源
//!
//! 本文件的每个容差都来自**实测**（v0.12 探针逐帧打印后的收敛值），不是
//! 拍脑袋的"合理值"。关键实测基准：
//!
//! | 场景 | 实测 | 理论 | 本文件用的容差 |
//! |---|---|---|---|
//! | 球落地静止高度 | `0.49912712` | `0.5` | `2e-3` |
//! | 4 盒堆叠静止高度 | `[0.49994, 1.49994, 2.49991, 3.49993]` | `[0.5, 1.5, 2.5, 3.5]` | `1e-3` |
//! | 入睡后抖动 | `max abs(vy) = 0.0`（逐位） | `0` | **精确 0** |
//! | 无重力对撞动能 | `max = 4.000000 = KE0` | `<= KE0`（完全非弹性） | `1e-5` |
//! | 无重力对撞动量 | `max abs(dP) = 0.0`（逐位） | `0` | **精确 0** |
//! | 自由落体 1 秒 | `y = 95.013245, v = -9.809996` | `y = 95.095, v = -9.81` | `0.1` / `1e-3` |
//!
//! 自由落体的 `y` 偏差 `8.2e-2` 是**半隐式 Euler 的固有截断误差**（不是
//! 实现缺陷）：一阶显式积分的位置误差是 `O(dt·a)` 量级，`dt = 1/60`、
//! `a = 9.81` 时约 `0.16`。`v` 偏差 `4e-6` 是 `float32` 的表示精度。

use super::{BodyDesc, RuntimeError, ShapeSpec, World, WorldConfig};
use gvpe_math::{Quat, Vec3};

/// 顶面恰在 `y = 0` 的静态地面。
///
/// **几何陷阱记录**：早先的探针把地面中心放在 `y = -0.5` 而半边长给到
/// `10`，顶面落在 `y = 9.5` —— 测试体从 `y = 0.6` 起步时已经嵌在地面内部，
/// 测到的是"深穿透弹射"而不是"落地"。中心必须取 `-half_extent`。
fn ground(half_extent: f32) -> BodyDesc {
    BodyDesc::cube(Vec3::new(0.0, -half_extent, 0.0), half_extent, 0.0)
}

/// 落地 / 堆叠测试用的稳定配置。
fn settled_cfg() -> WorldConfig {
    WorldConfig {
        substeps: 4,
        iterations: 12,
        ..WorldConfig::default()
    }
}

/// 逐位相等的浮点断言 —— **确定性契约专用**。
///
/// ## 为什么这里保留精确比较
///
/// 这类断言要抓的是「同一输入两次运行结果不一致」或「本该恒为 0 的量出现
/// 了数值」，**不是**「偏差超容差」。换成容差比较会同时放过两类回归：
///
/// 1. 真正的非确定性（步进顺序依赖、浮点累加次序依赖）；
/// 2. 「恰好等于 0」这个被精心构造出来的状态被噪声掩盖 —— 而
///    「入睡后速度是 1e-7 而不是 0」恰恰就是静置体**刚开始抖动**的早期
///    信号，一个 `1e-6` 的容差会把它放过去。
///
/// 判别式（与本仓 `float_cmp` 分类一致）：**改掉之后这条测试还能不能抓住
/// 结果漂移？想不清楚就别改。** 所以保留精确比较，并把
/// `clippy::float_cmp` 的 allow **收敛到本函数一处**，而不是在每个测试上
/// 撒 allow —— 后者会让「这条断言为什么特殊」这个信息散落到几十个函数上。
#[allow(clippy::float_cmp)]
fn assert_bit_eq(actual: f32, expected: f32, ctx: &str) {
    assert_eq!(actual, expected, "{ctx}");
}

// ───────────────────────── 自由落体 ─────────────────────────

#[test]
fn free_fall_matches_analytic_solution() {
    let mut w = World::new(WorldConfig::default());
    w.add_body(BodyDesc::sphere(Vec3::new(0.0, 100.0, 0.0), 0.5, 1.0))
        .unwrap();
    for _ in 0..60 {
        w.step(1.0 / 60.0).unwrap();
    }
    let (p, _) = w.transform(0).unwrap();
    let (v, _) = w.velocity(0).unwrap();

    // 半隐式 Euler 一秒：v = -g·t, y = y0 - 0.5·g·t²
    assert!(
        (v.y - -9.81).abs() < 1.0e-3,
        "1 秒后线速度应接近 -9.81，实测 {v:?}"
    );
    assert!(
        (p.y - 95.095).abs() < 0.1,
        "1 秒后位置应接近 95.095（一阶截断误差 ~0.08），实测 {}",
        p.y
    );
    // 自由落体全程无接触 —— 运动应严格在竖直方向。
    assert!(
        p.x == 0.0 && p.z == 0.0,
        "自由落体不应有水平位移，实测 {p:?}"
    );
}

#[test]
fn zero_dt_is_noop() {
    let mut w = World::new(WorldConfig::default());
    w.add_body(BodyDesc::sphere(Vec3::new(0.0, 5.0, 0.0), 0.5, 1.0))
        .unwrap();
    let before = w.transform(0).unwrap();
    let stats = w.step(0.0).unwrap();
    assert_eq!(w.transform(0).unwrap(), before, "dt = 0 不应改变状态");
    assert_eq!(stats.substeps, 0, "dt = 0 时不执行子步");
    assert_eq!(w.frame(), 0, "dt = 0 不计帧");
}

// ───────────────────────── 落地 / 静置 ─────────────────────────

#[test]
fn ball_rests_on_ground_at_analytic_height() {
    let mut w = World::new(settled_cfg());
    w.add_body(ground(10.0)).unwrap();
    let ball = w
        .add_body(BodyDesc::sphere(Vec3::new(0.0, 0.6, 0.0), 0.5, 1.0))
        .unwrap();
    for _ in 0..400 {
        w.step(1.0 / 60.0).unwrap();
    }
    let (p, _) = w.transform(ball).unwrap();
    // 理论静止高度 = 地面顶面 0 + 球半径 0.5；实测 0.49912712。
    assert!(
        (p.y - 0.5).abs() < 2.0e-3,
        "球应静止在 y ≈ 0.5（实测基准 0.49912712），实际 {}",
        p.y
    );
    assert_bit_eq(p.x, 0.0, "无水平外力，x 不应漂移");
    assert_bit_eq(p.z, 0.0, "无水平外力，z 不应漂移");
    assert_eq!(
        w.sleep_state(ball).unwrap(),
        gvpe_solver::SleepState::Sleeping,
        "静置物体应进入 Sleeping"
    );
}

#[test]
fn box_stack_converges_to_analytic_heights() {
    let mut w = World::new(WorldConfig {
        substeps: 8,
        iterations: 16,
        ..WorldConfig::default()
    });
    w.add_body(ground(10.0)).unwrap();
    let mut idx = Vec::new();
    for i in 0..4 {
        idx.push(
            w.add_body(BodyDesc::cube(
                Vec3::new(0.0, 0.5 + i as f32, 0.0),
                0.5,
                1.0,
            ))
            .unwrap(),
        );
    }
    for _ in 0..600 {
        w.step(1.0 / 120.0).unwrap();
    }
    // 理论静止高度 [0.5, 1.5, 2.5, 3.5]；实测
    // [0.4999413, 1.4999413, 2.4999127, 3.4999125]。
    for (k, &body) in idx.iter().enumerate() {
        let (p, _) = w.transform(body).unwrap();
        let expected = 0.5 + k as f32;
        assert!(
            (p.y - expected).abs() < 1.0e-3,
            "第 {k} 层应静止在 y ≈ {expected}，实际 {}",
            p.y
        );
        let (v, _) = w.velocity(body).unwrap();
        assert_bit_eq(
            v.y,
            0.0,
            &format!("第 {k} 层静置后竖直速度应逐位为 0，实际 {v:?}"),
        );
        assert_eq!(
            w.sleep_state(body).unwrap(),
            gvpe_solver::SleepState::Sleeping,
            "第 {k} 层应进入 Sleeping"
        );
    }
}

/// 抖动抑制：入睡后线速度必须**逐位**为 0。
///
/// 这条比"小于某个容差"强得多 —— 它能抓住任何让静置体重新获得微小速度的
/// 改动（warm-start 失效、摩擦 box 抖动、穿透修正过冲等）。实测 600 帧
/// 内 `max abs(vy) = 0.0`。
#[test]
fn sleeping_body_has_exactly_zero_jitter() {
    let mut w = World::new(settled_cfg());
    w.add_body(ground(10.0)).unwrap();
    let ball = w
        .add_body(BodyDesc::sphere(Vec3::new(0.0, 0.5, 0.0), 0.5, 1.0))
        .unwrap();
    let mut first_sleep = None;
    let mut worst = 0.0_f32;
    let mut settled_y = 0.0_f32;
    for i in 0..600 {
        w.step(1.0 / 60.0).unwrap();
        let asleep = w.sleep_state(ball).unwrap() == gvpe_solver::SleepState::Sleeping;
        if asleep && first_sleep.is_none() {
            first_sleep = Some(i);
            settled_y = w.transform(ball).unwrap().0.y;
        }
        if let Some(f) = first_sleep {
            if i > f {
                let (v, wv) = w.velocity(ball).unwrap();
                worst = worst.max(v.length()).max(wv.length());
                let y = w.transform(ball).unwrap().0.y;
                assert_bit_eq(y, settled_y, "入睡后位置不应再变化");
            }
        }
    }
    assert_eq!(first_sleep, Some(4), "起始即贴地的球应在第 4 帧入睡");
    assert_bit_eq(worst, 0.0, "入睡后速度必须逐位为 0");
}

// ───────────────────────── 碰撞守恒律 ─────────────────────────

/// 构造一个**零初始穿透**、无重力、等质量对向运动的球对。
fn head_on_pair() -> (World, u32, u32, f32, Vec3) {
    let mut w = World::new(WorldConfig {
        gravity: Vec3::ZERO,
        substeps: 4,
        iterations: 20,
        ..WorldConfig::default()
    });
    // 球心间距 3.0 > 直径 1.0，留出 1.0 m 的接近距离。
    let a = w
        .add_body(
            BodyDesc::sphere(Vec3::new(-1.5, 0.0, 0.0), 0.5, 1.0)
                .with_linear_velocity(Vec3::new(2.0, 0.0, 0.0)),
        )
        .unwrap();
    let b = w
        .add_body(
            BodyDesc::sphere(Vec3::new(1.5, 0.0, 0.0), 0.5, 1.0)
                .with_linear_velocity(Vec3::new(-2.0, 0.0, 0.0)),
        )
        .unwrap();
    let ke0 = w.total_kinetic_energy();
    let p0 = w.total_momentum();
    (w, a, b, ke0, p0)
}

/// 能量不增：完全非弹性碰撞的动能只能不增。
///
/// 实测 `max KE = 4.000000 = KE0`（接触瞬间严格守平），随后单调下降。
///
/// **这条断言曾经失败过**：SI 循环未把上一扫描的冲量刷回 body 速度时，
/// 20 次迭代等效于把冲量施加 20 次，动能从 4 J 涨到 26471 J。
/// 详见 `gvpe_solver::Solver::solve` 中 `flush_scratch` 的注释。
#[test]
fn collision_never_increases_kinetic_energy() {
    let (mut w, _a, _b, ke0, _p0) = head_on_pair();
    let mut max_ke = ke0;
    for _ in 0..120 {
        w.step(1.0 / 60.0).unwrap();
        max_ke = max_ke.max(w.total_kinetic_energy());
    }
    assert!(
        max_ke <= ke0 + 1.0e-5,
        "被动碰撞求解器不得增加动能：max = {max_ke}, KE0 = {ke0}"
    );
    let ke_final = w.total_kinetic_energy();
    assert!(
        ke_final < ke0,
        "完全非弹性碰撞后动能必须下降（无恢复系数），实际 {ke_final} vs {ke0}"
    );
}

/// 动量守恒：外力为零时总动量必须逐位不变。
///
/// 实测 `max |dP| = 0.0`（逐位）。冲量成对施加、浮点加减对称，故这里能
/// 断言精确 0 而不是容差。
#[test]
fn collision_conserves_momentum_bitwise() {
    let (mut w, _a, _b, _ke0, p0) = head_on_pair();
    for _ in 0..120 {
        w.step(1.0 / 60.0).unwrap();
        let drift = (w.total_momentum() - p0).length();
        assert_bit_eq(drift, 0.0, "总动量应逐位守恒");
    }
}

/// 等质量正碰后的结果：中心系速度为 0、无角速度、此后**不再相互接近**。
///
/// **关于"两球应当贴合"的说明**：本仓无恢复系数，碰撞是**完全非弹性**的，
/// 但 Baumgarte 位置修正会持续把残余穿透推开。实测碰撞后两球以各
/// 0.4 m/s 缓慢分离、间距涨到 2.18 —— 那是穿透修正的推离，不是"弹开"。
/// 因此这里断言的是**可保证的性质**（不再接近、无角速度、质心静止），
/// 而不是"停在接触距离"这种只有加了恢复系数才成立的性质。
#[test]
fn head_on_equal_mass_stops_approaching() {
    let (mut w, a, b, _ke0, _p0) = head_on_pair();
    let mut dists: Vec<f32> = Vec::new();
    for _ in 0..120 {
        w.step(1.0 / 60.0).unwrap();
        dists.push((w.transform(b).unwrap().0 - w.transform(a).unwrap().0).length());
    }
    // 最近接近帧：从那里起距离必须**单调不减**。
    //
    // 注意判据不能写成"一进接触（dist < 直径）就要求单调" —— 碰撞前那一帧
    // 仍在接近中（实测 1.0667 -> 1.0000），那样会误判。
    let closest = dists
        .iter()
        .enumerate()
        .min_by(|a, b| a.1.total_cmp(b.1))
        .map(|(i, _)| i)
        .expect("有采样点");
    assert!(closest > 0, "采样点不足以判定最近接近");
    for pair in dists[closest..].windows(2) {
        assert!(
            pair[1] >= pair[0] - 1.0e-6,
            "最近接近之后不得再相互接近：{} -> {}",
            pair[0],
            pair[1]
        );
    }
    assert!(
        dists[closest] <= 1.0 + 1.0e-6,
        "两球应真的接触上（最近距离 <= 直径），实测 {}",
        dists[closest]
    );

    let (va, wa) = w.velocity(a).unwrap();
    let (vb, wb) = w.velocity(b).unwrap();
    // 无恢复系数 → 中心系速度为 0
    let center_v = (va + vb) * 0.5;
    assert!(
        center_v.length() < 1.0e-3,
        "等质量正碰后质心速度应为 0，实测 {center_v:?}"
    );
    // 球心共线于 x 轴 → 法向沿 x，不应产生角速度
    assert!(
        wa.length() < 1.0e-6 && wb.length() < 1.0e-6,
        "正碰不应产生角速度，实测 {wa:?} / {wb:?}"
    );
    // 分离方向应沿 x，不得带出 y/z
    assert!(
        va.y.abs() < 1.0e-6 && va.z.abs() < 1.0e-6,
        "分离速度应沿 x，实测 {va:?}"
    );
}

// ───────────────────────── 确定性与索引 ─────────────────────────

#[test]
fn two_equivalent_worlds_step_bitwise_identically() {
    let build = || {
        let mut w = World::new(settled_cfg());
        w.add_body(ground(10.0)).unwrap();
        // 间距 0.9 > 直径 0.8 —— 不重叠，避免把"过约束簇被挤出"误读成非确定性。
        for i in 0..5 {
            let fi = i as f32;
            w.add_body(BodyDesc::sphere(
                Vec3::new(fi * 0.9, fi.mul_add(0.9, 1.0), 0.0),
                0.4,
                fi.mul_add(0.5, 1.0),
            ))
            .unwrap();
        }
        w
    };
    let mut w1 = build();
    let mut w2 = build();
    for _ in 0..180 {
        w1.step(1.0 / 60.0).unwrap();
        w2.step(1.0 / 60.0).unwrap();
    }
    for k in 0..w1.body_count() {
        assert_eq!(
            w1.transform(k).unwrap(),
            w2.transform(k).unwrap(),
            "body {k} 的位姿在两个等价世界上应逐位相同"
        );
        assert_eq!(w1.velocity(k).unwrap(), w2.velocity(k).unwrap());
    }
}

#[test]
fn remove_body_compresses_dense_index_in_order() {
    let mut w = World::new(settled_cfg());
    w.add_body(ground(5.0)).unwrap();
    for i in 0..4 {
        w.add_body(BodyDesc::sphere(
            Vec3::new(i as f32, 3.0 + i as f32, 0.0),
            0.3,
            1.0,
        ))
        .unwrap();
    }
    let before: Vec<f32> = (0..w.body_count())
        .map(|k| w.transform(k).unwrap().0.x)
        .collect();
    // 地面中心在 x = 0（`ground()` 只改 y），四个球在 x = 0..3。
    assert_eq!(before, vec![0.0, 0.0, 1.0, 2.0, 3.0]);

    // 删中间项（索引 2，x = 1.0）
    w.remove_body(2).unwrap();
    assert_eq!(w.body_count(), 4);
    let after: Vec<f32> = (0..w.body_count())
        .map(|k| w.transform(k).unwrap().0.x)
        .collect();
    // 保序压缩：后续元素前移一位，**不与末尾交换**
    assert_eq!(
        after,
        vec![0.0, 0.0, 2.0, 3.0],
        "删除后应保序压缩（调用方按索引持有引用，不能让引用静默改指向）"
    );

    // 新增应复用被删出的稠密索引
    let new_idx = w
        .add_body(BodyDesc::sphere(Vec3::new(9.0, 9.0, 0.0), 0.3, 1.0))
        .unwrap();
    assert_eq!(new_idx, 4, "新增应拿回 4 这个稠密索引");
    assert_eq!(w.body_count(), 5);
    for _ in 0..5 {
        w.step(1.0 / 60.0).unwrap();
    }
    assert!(
        w.transform(new_idx).unwrap().0.x.is_finite(),
        "删体后新体仍应正常步进（不能引用已 free 的 slab 槽位）"
    );
}

#[test]
fn static_body_never_moves_and_contributes_no_energy() {
    // 世界里**只有**静态体 —— 这样 `total_kinetic_energy() == 0` 才有意义
    // （早先的版本每帧都往世界里加一个动态球，断言自然失败）。
    let mut w = World::new(settled_cfg());
    let g = w.add_body(ground(10.0)).unwrap();
    let before = w.transform(g).unwrap();
    assert_bit_eq(w.mass(g).unwrap(), 0.0, "静态体质量应为 0");
    assert_bit_eq(w.total_kinetic_energy(), 0.0, "静态体不贡献动能");
    assert_eq!(w.total_momentum(), Vec3::ZERO);
    for _ in 0..300 {
        w.step(1.0 / 60.0).unwrap();
    }
    assert_eq!(w.transform(g).unwrap(), before, "静态体不应移动");
    assert_bit_eq(w.total_kinetic_energy(), 0.0, "静态体不贡献动能");
}

/// 纯静态体的世界不受重力影响（否则地面会自己掉下去）。
#[test]
fn gravity_does_not_move_static_bodies() {
    let mut w = World::new(settled_cfg());
    let g = w.add_body(ground(10.0)).unwrap();
    for _ in 0..300 {
        w.step(1.0 / 60.0).unwrap();
    }
    let (p, _) = w.transform(g).unwrap();
    assert_bit_eq(p.y, -10.0, "地面中心应仍在 y = -10");
}

// ───────────────────────── 护栏 ─────────────────────────

/// 大 `dt` 下不得出现 `NaN` / `Inf`。
///
/// **注意这条断言的边界**：大 `dt` 会**穿透**（本仓无 CCD，见 `KNOWN_GAPS`
/// #3）。所以这里只断言「不发散」，**不**断言「不穿透」—— 那需要先有 CCD。
#[test]
fn large_dt_stays_finite() {
    let mut w = World::new(WorldConfig {
        substeps: 1,
        iterations: 10,
        ..WorldConfig::default()
    });
    w.add_body(ground(10.0)).unwrap();
    let b = w
        .add_body(BodyDesc::sphere(Vec3::new(0.0, 2.0, 0.0), 0.5, 1.0))
        .unwrap();
    for i in 0..12 {
        let stats = w.step(0.5).unwrap();
        let (p, _) = w.transform(b).unwrap();
        let (v, _) = w.velocity(b).unwrap();
        assert!(
            p.x.is_finite() && p.y.is_finite() && p.z.is_finite(),
            "第 {i} 步位置发散：{p:?}"
        );
        assert!(
            v.x.is_finite() && v.y.is_finite() && v.z.is_finite(),
            "第 {i} 步速度发散：{v:?}"
        );
        assert_eq!(
            stats.guard_rollbacks, 0,
            "合法输入不应触发发散回滚（那是 NaN 输入的兜底）"
        );
    }
}

#[test]
fn speed_clamp_engages_when_configured() {
    let mut w = World::new(WorldConfig {
        substeps: 1,
        iterations: 10,
        max_speed: Some(50.0),
        ..WorldConfig::default()
    });
    w.add_body(ground(10.0)).unwrap();
    let b = w
        .add_body(
            BodyDesc::sphere(Vec3::new(0.0, 2.0, 0.0), 0.5, 1.0)
                .with_linear_velocity(Vec3::new(0.0, 500.0, 0.0)),
        )
        .unwrap();
    let mut clamps = 0;
    for _ in 0..30 {
        clamps += w.step(1.0 / 60.0).unwrap().speed_clamps as usize;
    }
    assert!(clamps > 0, "500 m/s 的初速应触发限速");
    let (v, _) = w.velocity(b).unwrap();
    assert!(
        v.length() <= 50.0,
        "限速后速度应 <= 50 m/s，实际 {}",
        v.length()
    );
}

#[test]
fn speed_clamp_is_off_by_default() {
    let mut w = World::new(WorldConfig {
        substeps: 1,
        ..WorldConfig::default()
    });
    assert_eq!(w.config().max_speed, None, "限速默认关闭（会静默改变动量）");
    w.add_body(ground(10.0)).unwrap();
    let b = w
        .add_body(
            BodyDesc::sphere(Vec3::new(0.0, 2.0, 0.0), 0.5, 1.0)
                .with_linear_velocity(Vec3::new(0.0, 500.0, 0.0)),
        )
        .unwrap();
    let mut clamps = 0;
    for _ in 0..10 {
        clamps += w.step(1.0 / 60.0).unwrap().speed_clamps as usize;
    }
    assert_eq!(clamps, 0, "默认配置不应限速");
    let (v, _) = w.velocity(b).unwrap();
    assert!(v.length() > 50.0, "默认配置下速度应保持超限");
}

// ───────────────────────── 退化输入 ─────────────────────────

#[test]
fn invalid_time_steps_are_rejected_without_panic() {
    let mut w = World::new(WorldConfig::default());
    w.add_body(BodyDesc::sphere(Vec3::ZERO, 0.5, 1.0)).unwrap();
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0, -1.0e-9] {
        let err = w.step(bad).unwrap_err();
        assert!(
            matches!(err, RuntimeError::InvalidTimeStep { .. }),
            "dt = {bad} 应返回 InvalidTimeStep，实际 {err:?}"
        );
    }
}

#[test]
fn invalid_shapes_are_rejected_without_panic() {
    let mut w = World::new(WorldConfig::default());
    let bad_shapes = [
        ShapeSpec::sphere(0.0),
        ShapeSpec::sphere(-1.0),
        ShapeSpec::sphere(f32::NAN),
        ShapeSpec::box3(Vec3::new(0.0, 1.0, 1.0)),
        ShapeSpec::box3(Vec3::new(1.0, 1.0, f32::INFINITY)),
        ShapeSpec::ConvexHull { points: Vec::new() },
        ShapeSpec::ConvexHull {
            points: vec![Vec3::new(f32::NAN, 0.0, 0.0)],
        },
    ];
    for shape in bad_shapes {
        let desc = BodyDesc {
            shape: shape.clone(),
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            mass: 1.0,
            inertia_diag: [1.0; 3],
            lin_vel: Vec3::ZERO,
            ang_vel: Vec3::ZERO,
            damping_linear: 0.0,
            damping_angular: 0.0,
        };
        let err = w.add_body(desc).unwrap_err();
        assert!(
            matches!(err, RuntimeError::InvalidShape(_)),
            "形状 {shape:?} 应被拒绝，实际 {err:?}"
        );
    }
    assert_eq!(w.body_count(), 0, "被拒的形状不应进池");
}

#[test]
fn non_finite_state_is_rejected_at_the_api_boundary() {
    let mut w = World::new(WorldConfig::default());
    w.add_body(BodyDesc::sphere(Vec3::ZERO, 0.5, 1.0)).unwrap();

    // 发散守卫之所以在大多数情况下不会被触发，是因为上游 API 就把 NaN
    // 挡住了。这里锁住该前置条件（守卫本身的白盒测试见 `world.rs`）。
    assert!(matches!(
        w.set_transform(0, Vec3::new(f32::NAN, 0.0, 0.0), Quat::IDENTITY)
            .unwrap_err(),
        RuntimeError::InvalidShape(_)
    ));
    assert!(matches!(
        w.set_velocity(0, Vec3::new(0.0, f32::INFINITY, 0.0), Vec3::ZERO)
            .unwrap_err(),
        RuntimeError::InvalidShape(_)
    ));
    assert!(matches!(
        w.add_body(BodyDesc::sphere(Vec3::new(0.0, f32::NAN, 0.0), 0.5, 1.0))
            .unwrap_err(),
        RuntimeError::InvalidShape(_)
    ));
    assert!(matches!(
        w.add_body(BodyDesc::sphere(Vec3::ZERO, 0.5, f32::NAN)),
        Err(RuntimeError::InvalidShape(_))
    ));

    // 越界索引
    for (idx, r) in [(1_u32, w.remove_body(1)), (99, w.remove_body(99))] {
        assert!(
            matches!(r, Err(RuntimeError::BodyOutOfBounds { .. })),
            "越界索引 {idx} 应返回 BodyOutOfBounds"
        );
    }
}

#[test]
fn empty_world_step_is_noop() {
    let mut w = World::new(WorldConfig::default());
    assert!(w.is_empty());
    let stats = w.step(1.0 / 60.0).unwrap();
    assert_eq!(stats, super::StepStats::default());
    assert_eq!(w.frame(), 0, "空世界的 step 不应计帧");
}

#[test]
fn substeps_zero_is_treated_as_one() {
    let mut w = World::new(WorldConfig {
        substeps: 0,
        ..WorldConfig::default()
    });
    w.add_body(BodyDesc::sphere(Vec3::new(0.0, 100.0, 0.0), 0.5, 1.0))
        .unwrap();
    let stats = w.step(1.0 / 60.0).unwrap();
    assert_eq!(stats.substeps, 1, "substeps = 0 应按 1 处理");
}

#[test]
fn gravity_can_be_changed_at_runtime() {
    let mut w = World::new(WorldConfig {
        gravity: Vec3::ZERO,
        ..WorldConfig::default()
    });
    w.add_body(BodyDesc::sphere(Vec3::new(0.0, 10.0, 0.0), 0.5, 1.0))
        .unwrap();
    for _ in 0..60 {
        w.step(1.0 / 60.0).unwrap();
    }
    let (p, _) = w.transform(0).unwrap();
    assert_bit_eq(p.y, 10.0, "零重力下不应下落");
    assert_bit_eq(w.total_momentum().y, 0.0, "零重力下动量应逐位为 0");

    w.set_gravity(Vec3::new(0.0, -9.81, 0.0));
    for _ in 0..60 {
        w.step(1.0 / 60.0).unwrap();
    }
    let (p, _) = w.transform(0).unwrap();
    assert!(p.y < 9.0, "改重力后应开始下落，实际 {}", p.y);
}

// ───────────────────────── 统计口径 ─────────────────────────

#[test]
fn step_stats_report_contact_pipeline_activity() {
    let mut w = World::new(settled_cfg());
    w.add_body(ground(10.0)).unwrap();
    for i in 0..3 {
        w.add_body(BodyDesc::cube(
            Vec3::new(0.0, 0.5 + i as f32, 0.0),
            0.5,
            1.0,
        ))
        .unwrap();
    }
    let mut saw_contacts = false;
    let mut saw_warm_start = false;
    let mut saw_single_island = false;
    for _ in 0..200 {
        let s = w.step(1.0 / 60.0).unwrap();
        assert_eq!(s.substeps, 4);
        if s.constraint_rows > 0 {
            saw_contacts = true;
            assert!(s.contact_manifolds > 0, "有约束行必有流形");
            assert!(s.broad_phase_pairs > 0, "有流形必有宽相候选对");
            // 每接触点 3 行（normal + t1 + t2），故行数必为接触点数的 3 倍。
            assert_eq!(s.constraint_rows % 3, 0, "行布局恒为 3 行一组");
        }
        if s.warm_start_hits > 0 {
            saw_warm_start = true;
        }
        if s.island_count == 1 && s.largest_island == 4 {
            saw_single_island = true;
        }
    }
    assert!(saw_contacts, "堆叠场景应产出约束行");
    assert!(saw_warm_start, "多帧接触应命中 warm-start 缓存");
    assert!(saw_single_island, "3 盒 + 地面应合并成 1 个物理岛");
}

#[test]
fn warm_start_can_be_disabled() {
    let build = || {
        let mut w = World::new(WorldConfig {
            substeps: 4,
            iterations: 12,
            warm_start: false,
            ..WorldConfig::default()
        });
        w.add_body(ground(10.0)).unwrap();
        w.add_body(BodyDesc::sphere(Vec3::new(0.0, 0.5, 0.0), 0.5, 1.0))
            .unwrap();
        w
    };
    let mut w = build();
    let mut hits = 0;
    for _ in 0..120 {
        hits += w.step(1.0 / 60.0).unwrap().warm_start_hits as usize;
    }
    assert_eq!(hits, 0, "关闭 warm-start 后不应有缓存命中");
    let (p, _) = w.transform(1).unwrap();
    assert!((p.y - 0.5).abs() < 2.0e-3, "冷启动也应能静止，实际 {}", p.y);
}

/// 铺平 `Vec3` 的三个分量位模式。
fn vec3_bits(v: Vec3) -> [u32; 3] {
    [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()]
}

/// 铺平 `Quat` 的四个分量位模式。
fn quat_bits(q: Quat) -> [u32; 4] {
    [q.x.to_bits(), q.y.to_bits(), q.z.to_bits(), q.w.to_bits()]
}

/// **绊线测试**：钉住「warm-start 开关在本架构下不改变任何结果」。
///
/// 这不是对现状的背书，而是**绊线**。2026-10-06 拍板把 warm-start **降级为
/// 统计**（见 `gvpe-solver` `KNOWN_GAPS` 的拍板记录）：旋钮与
/// `warm_start_hits` 计数都保留，但明确标注不改变结果。所以「开关无效」现在
/// 是**被明确接受的现状**，而非待修缺陷。
///
/// 但正因为它是现状，就更要有这条测试守着：一旦它开始失败，说明 warm-start
/// **真的参与求解了** —— 此时「降级为统计」这个拍板的**前提消失**，必须重新走
/// 一次「移除 / 改求解器形态」的拍板，**而不是把断言改回去**。
///
/// 对照既有两条测试的盲区：本文件原有的 `warm_start_*` 测试一条只查
/// `warm_start_hits > 0`（查没查）、一条只查关闭后 `== 0`（关没关），
/// **没有一条**断言它改变了结果 —— warm-start 的 no-op 因此长期未被发现。
/// 本条补的正是「被测的量」而非「量具的读数」。
#[test]
fn warm_start_toggle_does_not_change_results() {
    let build = |warm_start: bool| {
        let mut w = World::new(WorldConfig {
            substeps: 4,
            iterations: 12,
            warm_start,
            ..WorldConfig::default()
        });
        w.add_body(ground(10.0)).unwrap();
        // 3 球堆叠：接触持续存在 ⇒ 缓存必然命中，否则本测试证明不了任何事。
        // 半径 0.45，逐个下沉 0.01 ⇒ 每层有 0.01 的初始穿透，保证接触必然生成。
        // 用显式常量而非 `y0 + k * i`：后者的 `mul_add` 会被 clippy 挑出，而改成
        // `mul_add` 会引入 FMA 的单次舍入，白白改变物理场景。
        for y in [0.44_f32, 0.88, 1.32] {
            w.add_body(BodyDesc::sphere(Vec3::new(0.0, y, 0.0), 0.45, 1.0))
                .unwrap();
        }
        w
    };

    let mut on = build(true);
    let mut off = build(false);
    let mut hits_on = 0_u32;

    for _ in 0..240 {
        let a = on.step(1.0 / 60.0).unwrap();
        let b = off.step(1.0 / 60.0).unwrap();
        // 计数器也必须逐位相同：开关只该影响 warm_start_hits 本身。
        assert_eq!(a.substeps, b.substeps);
        assert_eq!(a.broad_phase_pairs, b.broad_phase_pairs);
        assert_eq!(a.contact_manifolds, b.contact_manifolds);
        assert_eq!(a.constraint_rows, b.constraint_rows);
        assert_eq!(a.island_count, b.island_count);
        assert_eq!(a.largest_island, b.largest_island);
        // 注意：`warm_start_hits` **不**在此列 —— 它恰恰就是这个开关要改变的东西
        // （开时 6 / 关时 0）。曾经把它也断言成相等，量具自身就错了。
        hits_on += a.warm_start_hits;
    }

    // 前置断言：缓存真的命中过，否则「结果相同」可能只是因为两边都没缓存。
    assert!(hits_on > 0, "warm-start 缓存应有命中，否则该测试是空的");

    let n = on.body_count();
    assert_eq!(n, off.body_count());
    for i in 0..n {
        let (pa, qa) = on.transform(i).unwrap();
        let (pb, qb) = off.transform(i).unwrap();
        assert_eq!(vec3_bits(pa), vec3_bits(pb), "body {i} position");
        assert_eq!(quat_bits(qa), quat_bits(qb), "body {i} rotation");
        let (va, wa) = on.velocity(i).unwrap();
        let (vb, wb) = off.velocity(i).unwrap();
        assert_eq!(vec3_bits(va), vec3_bits(vb), "body {i} lin_vel");
        assert_eq!(vec3_bits(wa), vec3_bits(wb), "body {i} ang_vel");
    }
}

#[test]
fn set_velocity_wakes_a_sleeping_body() {
    let mut w = World::new(settled_cfg());
    w.add_body(ground(10.0)).unwrap();
    let ball = w
        .add_body(BodyDesc::sphere(Vec3::new(0.0, 0.5, 0.0), 0.5, 1.0))
        .unwrap();
    for _ in 0..120 {
        w.step(1.0 / 60.0).unwrap();
    }
    assert_eq!(
        w.sleep_state(ball).unwrap(),
        gvpe_solver::SleepState::Sleeping
    );

    w.set_velocity(ball, Vec3::new(0.0, 3.0, 0.0), Vec3::ZERO)
        .unwrap();
    assert_eq!(
        w.sleep_state(ball).unwrap(),
        gvpe_solver::SleepState::Active,
        "注入速度必须唤醒 —— 否则 Solver::integrate 会整段跳过它，注入永远不生效"
    );
    for _ in 0..30 {
        w.step(1.0 / 60.0).unwrap();
    }
    let (p, _) = w.transform(ball).unwrap();
    assert!(p.y > 0.5, "被踢起后应上升，实际 {}", p.y);
}

#[test]
fn teleport_refreshes_the_guard_rollback_point() {
    let mut w = World::new(settled_cfg());
    w.add_body(ground(10.0)).unwrap();
    let ball = w
        .add_body(BodyDesc::sphere(Vec3::new(0.0, 0.5, 0.0), 0.5, 1.0))
        .unwrap();
    for _ in 0..120 {
        w.step(1.0 / 60.0).unwrap();
    }
    w.set_transform(ball, Vec3::new(0.0, 20.0, 0.0), Quat::IDENTITY)
        .unwrap();
    // teleport 是显式意图：位姿应**逐位**保留，不被随后的护栏回滚撤销。
    assert_eq!(
        w.transform(ball).unwrap().0,
        Vec3::new(0.0, 20.0, 0.0),
        "teleport 应立即生效"
    );

    for _ in 0..10 {
        w.step(1.0 / 60.0).unwrap();
    }
    let (p, _) = w.transform(ball).unwrap();
    // 10 帧 × 1/60 s 的自由落体位移 = 0.5 · 9.81 · (1/6)² ≈ 0.136 m
    let expected_drop = 0.5 * 9.81 * (10.0_f32 / 60.0).powi(2);
    let actual_drop = 20.0 - p.y;
    assert!(
        (actual_drop - expected_drop).abs() < 0.05,
        "teleport 后应按自由落体下落约 {expected_drop:.4} m，实测 {actual_drop:.4} m"
    );
}

/// 睡眠期间的累计外力不得累积。
///
/// **回归测试**：修复前 `Solver::integrate` 用 `continue` 跳过睡眠体，
/// 连带跳过了 `accumulated_force` 的清零，于是重力在睡眠期间无限叠加；
/// 唤醒瞬间一次性施加。实测一个入睡 100 帧的球被 teleport 到空中后，
/// 第一帧速度是 −19.09 m/s（应为 −0.16 m/s）。
#[test]
fn force_does_not_accumulate_while_sleeping() {
    let mut w = World::new(settled_cfg());
    w.add_body(ground(10.0)).unwrap();
    let ball = w
        .add_body(BodyDesc::sphere(Vec3::new(0.0, 0.5, 0.0), 0.5, 1.0))
        .unwrap();
    // 睡很久：越多帧，修复前的误差越大。
    for _ in 0..600 {
        w.step(1.0 / 60.0).unwrap();
    }
    assert_eq!(
        w.sleep_state(ball).unwrap(),
        gvpe_solver::SleepState::Sleeping,
        "前置条件：球应已入睡"
    );
    let slept_velocity = w.velocity(ball).unwrap().0;
    assert_eq!(slept_velocity, Vec3::ZERO, "入睡时速度应为 0");

    // teleport 到空中 → 被 `wake_unsupported` 唤醒。
    w.set_transform(ball, Vec3::new(0.0, 20.0, 0.0), Quat::IDENTITY)
        .unwrap();
    w.step(1.0 / 60.0).unwrap();
    let (v, _) = w.velocity(ball).unwrap();
    // 期望值 = 9.81 × 3/240，而不是 × 4/240：`wake_unsupported` 跑在**每个子步
    // 的 solve 之后**，所以第 1 个子步已经积分完（那时它还在睡），真正参与
    // 积分的只有子步 2/3/4。
    let expected = -9.81 * 3.0 / 240.0;
    assert!(
        (v.y - expected).abs() < 1.0e-4,
        "唤醒后第一帧应只加 3 个子步的重力增量（≈ {expected} m/s），实测 {}",
        v.y
    );
}

// ───────────────────────── 形状规格 ─────────────────────────

#[test]
fn convex_hull_geometry_is_accepted() {
    let mut w = World::new(WorldConfig {
        substeps: 2,
        ..WorldConfig::default()
    });
    let hull = ShapeSpec::ConvexHull {
        points: vec![
            Vec3::new(-0.4, -0.4, -0.4),
            Vec3::new(0.4, -0.4, -0.4),
            Vec3::new(0.4, 0.4, -0.4),
            Vec3::new(-0.4, 0.4, -0.4),
            Vec3::new(-0.4, -0.4, 0.4),
            Vec3::new(0.4, -0.4, 0.4),
            Vec3::new(0.4, 0.4, 0.4),
            Vec3::new(-0.4, 0.4, 0.4),
        ],
    };
    let idx = w
        .add_body(BodyDesc {
            shape: hull.clone(),
            position: Vec3::new(0.0, 5.0, 0.0),
            rotation: Quat::IDENTITY,
            mass: 1.0,
            inertia_diag: [0.1, 0.1, 0.1],
            lin_vel: Vec3::ZERO,
            ang_vel: Vec3::ZERO,
            damping_linear: 0.0,
            damping_angular: 0.0,
        })
        .unwrap();
    assert_eq!(w.shape_spec(idx).unwrap(), &hull);
    // **已知限制**：凸包参与的接触仍走 GJK + EPA，而该路径的接触法向实测
    // 不可靠（见 `crate::narrow` 的模块文档），故这里只断言"自由落体正常"，
    // 不断言"停在地面上"—— 那条断言会是一个编造的承诺。
    for _ in 0..30 {
        w.step(1.0 / 60.0).unwrap();
    }
    let (p, _) = w.transform(idx).unwrap();
    assert!(p.y < 5.0 && p.y.is_finite(), "凸包应正常下落，实际 {}", p.y);
}

// ───────────────────────── 关节（v0.14） ─────────────────────────
//
// 断言来源：`probe_joint_behavior` / `probe_point_joint_and_islands` 逐帧打印后的
// 实测值（rustc 1.98.1，substeps=4 / iterations=12）：
//
// | 场景 | 实测 | 理论 | 本节容差 |
// |---|---|---|---|
// 距离关节 200 帧后 `|p_b - p_a|` | `1.000472`（全程 `1.0000`–`1.0014`） | `1.0` | `2e-3` |
// 距离关节：静态锚点位移 | `0.000000000` | `0` | **精确 0** |
// 零接触点关节的岛 | `islands=1, largest=2` | 同岛 | 精确相等 |
// 点关节行数 | `12`（4 子步 × 3 点行） | `substeps × 3` | 精确相等 |

use gvpe_constraint::JointSpec;

/// 便捷构造：距离关节规格。
fn distance_joint(world: &World, a: u32, b: u32, rest: f32) -> JointSpec {
    JointSpec::Distance {
        body_a: world.handle(a).expect("body a 句柄"),
        body_b: world.handle(b).expect("body b 句柄"),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        rest_length: rest,
        compliance: 0.0,
    }
}

#[test]
fn distance_joint_holds_rest_length_and_leaves_static_anchor_untouched() {
    let mut w = World::new(WorldConfig {
        substeps: 4,
        iterations: 12,
        ..WorldConfig::default()
    });
    let anchor = w.add_body(BodyDesc::sphere(Vec3::ZERO, 0.2, 0.0)).unwrap();
    let bob = w
        .add_body(BodyDesc::sphere(Vec3::new(1.0, 0.0, 0.0), 0.2, 1.0))
        .unwrap();
    w.add_joint(distance_joint(&w, anchor, bob, 1.0)).unwrap();

    for _ in 0..200 {
        w.step(1.0 / 60.0).unwrap();
    }
    let (pa, _) = w.transform(anchor).unwrap();
    let (pb, _) = w.transform(bob).unwrap();
    let dist = (pb - pa).length();
    assert!(
        (dist - 1.0).abs() < 2.0e-3,
        "距离关节应把间距钉在静止长度 1.0（实测 {dist}）"
    );
    // 静态体被约束拉动的量必须是**精确 0**：它 `inv_mass == 0`，任何非零
    // 位移都说明关节行错误地作用到了静态体上。
    assert_bit_eq((pa - Vec3::ZERO).length(), 0.0, "静态锚点不应被关节拉动");
    // 摆锤不该停在原点 —— 断言它真的被重力带着走，而不是"什么都没发生"。
    assert!(pb.y < -0.1, "摆锤应荡到锚点下方（实测 y = {}）", pb.y);
}

#[test]
fn jointed_bodies_without_any_contact_still_share_one_island() {
    // 这是关节接入**物理岛**的核心断言：两个相距 2 m、零接触的体，靠关节
    // 连成一体。若关节边没进 union-find，它们会被算成两个独立岛。
    let mut w = World::new(WorldConfig {
        substeps: 4,
        iterations: 12,
        ..WorldConfig::default()
    });
    let a = w
        .add_body(BodyDesc::sphere(Vec3::new(0.0, 5.0, 0.0), 0.2, 1.0))
        .unwrap();
    let b = w
        .add_body(BodyDesc::sphere(Vec3::new(0.0, 7.0, 0.0), 0.2, 1.0))
        .unwrap();
    w.add_joint(JointSpec::Point {
        body_a: w.handle(a).unwrap(),
        body_b: w.handle(b).unwrap(),
        anchor_a: Vec3::new(0.0, 0.5, 0.0),
        anchor_b: Vec3::new(0.0, -0.5, 0.0),
        compliance: 0.0,
    })
    .unwrap();

    let s = w.step(1.0 / 60.0).unwrap();
    assert_eq!(s.contact_manifolds, 0, "本场景刻意零接触");
    assert_eq!(s.island_count, 1, "关节相连的两体必须同岛");
    assert_eq!(s.largest_island, 2, "最大岛应含 2 个体");
    // 球窝关节 = 3 条点行 / 子步。
    assert_eq!(s.joint_rows, 12, "4 子步 × 3 点行 = 12 行");
    assert_eq!(s.joints_skipped, 0, "非退化关节不应被丢弃");
}

#[test]
fn chain_of_joints_unions_all_bodies_into_one_island() {
    // 3 体 2 关节串成链：检验 union-find 的**传递性**（不是只看单条边）。
    let mut w = World::new(WorldConfig {
        substeps: 2,
        ..WorldConfig::default()
    });
    let ids: Vec<u32> = [0.0_f32, 6.0, 12.0]
        .iter()
        .map(|y| {
            w.add_body(BodyDesc::sphere(Vec3::new(0.0, *y, 0.0), 0.2, 1.0))
                .unwrap()
        })
        .collect();
    w.add_joint(distance_joint(&w, ids[0], ids[1], 6.0))
        .unwrap();
    w.add_joint(distance_joint(&w, ids[1], ids[2], 6.0))
        .unwrap();
    let s = w.step(1.0 / 60.0).unwrap();
    assert_eq!(s.island_count, 1, "3 体链应合成 1 个岛");
    assert_eq!(s.largest_island, 3, "最大岛应含 3 个体");
}

#[test]
fn island_stats_survive_slot_reuse_after_remove_body() {
    // 回归测试：曾经**真的错**过。`BodySlab::slot_index` 来自只增不减的分配
    // 游标，删体后会大于稠密体数；而 `Islands` 的 `body_count` 是稠密数，
    // `normalize_edges` 会把 `端点 >= body_count` 的边静默丢弃。修之前这里
    // 报 `islands=2, largest=1`（两个重叠的球被算成两个独立岛）。
    let mut w = World::new(WorldConfig {
        substeps: 1,
        gravity: Vec3::ZERO,
        ..WorldConfig::default()
    });
    let a = w
        .add_body(BodyDesc::sphere(Vec3::new(0.0, 0.0, 0.0), 0.5, 1.0))
        .unwrap();
    // 远处占一个槽位后立刻删掉，制造 `slot_index = 2` 存活 / `body_count = 2`
    // 的错位。
    let mid = w
        .add_body(BodyDesc::sphere(Vec3::new(0.0, 50.0, 0.0), 0.5, 1.0))
        .unwrap();
    let b = w
        .add_body(BodyDesc::sphere(Vec3::new(0.9, 0.0, 0.0), 0.5, 1.0))
        .unwrap();
    w.remove_body(mid).unwrap();
    assert_eq!(w.body_count(), 2);

    let s = w.step(1.0 / 60.0).unwrap();
    assert_eq!(s.contact_manifolds, 1, "两球重叠必须产出接触流形");
    assert_eq!(s.island_count, 1, "重叠的两球必须同岛");
    assert_eq!(s.largest_island, 2, "最大岛应含 2 个体");
    let _ = (a, b);
}

#[test]
fn joint_row_order_is_independent_of_add_order() {
    // 确定性契约（DEC-006）：行序即语义，故「加关节的先后」不得影响结果。
    // 两次构造的 `World` 逐位比对。
    let build = |reverse: bool| {
        let mut w = World::new(WorldConfig {
            substeps: 4,
            iterations: 12,
            ..WorldConfig::default()
        });
        let base = w.add_body(BodyDesc::sphere(Vec3::ZERO, 0.2, 0.0)).unwrap();
        let p1 = w
            .add_body(BodyDesc::sphere(Vec3::new(1.0, 0.0, 0.0), 0.2, 1.0))
            .unwrap();
        let p2 = w
            .add_body(BodyDesc::sphere(Vec3::new(-1.0, 0.0, 0.0), 0.2, 1.0))
            .unwrap();
        let a = distance_joint(&w, base, p1, 1.0);
        let b = distance_joint(&w, base, p2, 1.0);
        if reverse {
            w.add_joint(b).unwrap();
            w.add_joint(a).unwrap();
        } else {
            w.add_joint(a).unwrap();
            w.add_joint(b).unwrap();
        }
        for _ in 0..120 {
            w.step(1.0 / 60.0).unwrap();
        }
        // 逐位比对位姿与速度：位级相同而非"近似相同"是这条契约的判据。
        [p1, p2].map(|i| {
            let (pos, rot) = w.transform(i).unwrap();
            let (lin, ang) = w.velocity(i).unwrap();
            (i, pos, rot, lin, ang)
        })
    };
    let forward = build(false);
    let backward = build(true);
    for (a, b) in forward.iter().zip(backward.iter()) {
        assert_eq!(a.0, b.0);
        assert_eq!(a.1, b.1, "body {} 的位置必须逐位一致", a.0);
        assert_eq!(a.2, b.2, "body {} 的旋转必须逐位一致", a.0);
        assert_eq!(a.3, b.3, "body {} 的线速度必须逐位一致", a.0);
        assert_eq!(a.4, b.4, "body {} 的角速度必须逐位一致", a.0);
    }
}

#[test]
fn add_joint_rejects_self_loop_dead_handle_and_non_finite_anchor() {
    let mut w = World::new(WorldConfig::default());
    let body_a = w.add_body(BodyDesc::sphere(Vec3::ZERO, 0.2, 1.0)).unwrap();
    let body_b = w
        .add_body(BodyDesc::sphere(Vec3::new(1.0, 0.0, 0.0), 0.2, 1.0))
        .unwrap();
    let ha = w.handle(body_a).unwrap();
    let hb = w.handle(body_b).unwrap();
    assert_ne!(ha, hb, "两个不同 body 的句柄必须不同");

    // 自环
    assert!(matches!(
        w.add_joint(distance_joint(&w, body_a, body_a, 1.0)),
        Err(RuntimeError::InvalidJoint(_))
    ));
    // 已被删掉的 body 的**旧句柄**（槽位仍存在、代际已变）
    let dead = w.handle(body_b).unwrap();
    w.remove_body(body_b).unwrap();
    let fresh = w
        .add_body(BodyDesc::sphere(Vec3::new(2.0, 0.0, 0.0), 0.2, 1.0))
        .unwrap();
    let fresh_h = w.handle(fresh).unwrap();
    assert_ne!(
        (dead.index, dead.generation),
        (fresh_h.index, fresh_h.generation),
        "槽位复用后代的际必须不同，否则句柄校验形同虚设"
    );
    assert!(matches!(
        w.add_joint(JointSpec::Distance {
            body_a: ha,
            body_b: dead,
            anchor_a: Vec3::ZERO,
            anchor_b: Vec3::ZERO,
            rest_length: 1.0,
            compliance: 0.0,
        }),
        Err(RuntimeError::JointBodyNotFound { .. })
    ));
    // 非有限锚点
    assert!(matches!(
        w.add_joint(JointSpec::Point {
            body_a: ha,
            body_b: fresh_h,
            anchor_a: Vec3::new(f32::NAN, 0.0, 0.0),
            anchor_b: Vec3::ZERO,
            compliance: 0.0,
        }),
        Err(RuntimeError::InvalidJoint(_))
    ));
    // 非有限静止长度
    assert!(matches!(
        w.add_joint(JointSpec::Distance {
            body_a: ha,
            body_b: fresh_h,
            anchor_a: Vec3::ZERO,
            anchor_b: Vec3::ZERO,
            rest_length: f32::INFINITY,
            compliance: 0.0,
        }),
        Err(RuntimeError::InvalidJoint(_))
    ));
    assert_eq!(w.joint_count(), 0, "被拒绝的关节一律不得入列");
}

#[test]
fn duplicate_joint_is_rejected_and_removal_does_not_reuse_ids() {
    let mut w = World::new(WorldConfig::default());
    let body_a = w.add_body(BodyDesc::sphere(Vec3::ZERO, 0.2, 1.0)).unwrap();
    let body_b = w
        .add_body(BodyDesc::sphere(Vec3::new(1.0, 0.0, 0.0), 0.2, 1.0))
        .unwrap();
    let first = w
        .add_joint(distance_joint(&w, body_a, body_b, 1.0))
        .unwrap();
    assert!(
        matches!(
            w.add_joint(distance_joint(&w, body_a, body_b, 1.0)),
            Err(RuntimeError::InvalidJoint(_))
        ),
        "内容完全相同的重复关节应被拒绝（否则同一约束被施加两次刚度）"
    );
    assert_eq!(w.joint_count(), 1);

    w.remove_joint(first).unwrap();
    assert_eq!(w.joint_count(), 0);
    assert!(matches!(
        w.remove_joint(first),
        Err(RuntimeError::JointNotFound { .. })
    ));
    // id 绝不复用：新建的关节拿到的必须是新 id，不能是刚删掉的那个。
    let second = w
        .add_joint(distance_joint(&w, body_a, body_b, 2.0))
        .unwrap();
    assert_ne!(second, first, "关节 id 绝不复用");
    assert!(w.joint(second).is_some());
    assert!(w.joint(first).is_none());
}

#[test]
fn removing_a_body_invalidates_the_joints_that_referenced_it() {
    let mut w = World::new(WorldConfig {
        substeps: 2,
        ..WorldConfig::default()
    });
    let body_a = w.add_body(BodyDesc::sphere(Vec3::ZERO, 0.2, 1.0)).unwrap();
    let body_b = w
        .add_body(BodyDesc::sphere(Vec3::new(1.0, 0.0, 0.0), 0.2, 1.0))
        .unwrap();
    let body_c = w
        .add_body(BodyDesc::sphere(Vec3::new(0.0, 1.0, 0.0), 0.2, 1.0))
        .unwrap();
    let ab = w
        .add_joint(distance_joint(&w, body_a, body_b, 1.0))
        .unwrap();
    w.add_joint(distance_joint(&w, body_a, body_c, 1.0))
        .unwrap();
    assert_eq!(w.joint_count(), 2);

    w.remove_body(body_b).unwrap();
    assert_eq!(w.joint_count(), 1, "删体必须连带作废引用它的关节");
    assert!(w.joint(ab).is_none());
    // 剩下的关节仍要正常工作。
    let stats = w.step(1.0 / 60.0).unwrap();
    assert_eq!(stats.joints_skipped, 0, "不应有死句柄残留到求解阶段");
    assert_eq!(w.joint_count(), 1);
}

// ───────────── 约束行按岛分区（`KNOWN_GAPS` #2 的 fan-out 单元） ─────────────
//
// 分区的忠实性断言（不丢 / 不重 / 逐位 / 端点同岛）需要拿**输入行序**做对照，
// 而 `World::rows` 是私有缓冲，故那部分放在 `world.rs` 的白盒测试模块里。
// 本节只用**公开 API** 验证调用方唯一拿得到的交叉校验：分区的桶序 / 桶数必须
// 与 `StepStats::island_count` 报出的岛统计对得上 —— 求解阶段的按岛 fan-out
// 就是靠这条把"调度单元"和"岛"对齐的。
//
// 注意（v0.15）：求解**已经**按岛 fan-out（串行），`KNOWN_GAPS` #2 仍开放
// （缺的是线程）。本节因此钉的是"分区与岛统计一致"这条不变式，而"fan-out
// 不改数值"由 `tests/golden_island_fanout.rs` 的 123 个 `to_bits()` 负责。

/// 3 簇互不相连：簇 0 / 簇 1 靠接触相连，簇 2 零接触、靠距离关节相连。
fn three_cluster_world() -> World {
    let mut w = World::new(WorldConfig {
        substeps: 1,
        gravity: Vec3::ZERO,
        ..WorldConfig::default()
    });
    w.add_body(BodyDesc::sphere(Vec3::ZERO, 0.5, 1.0)).unwrap();
    w.add_body(BodyDesc::sphere(Vec3::new(0.9, 0.0, 0.0), 0.5, 1.0))
        .unwrap();
    w.add_body(BodyDesc::sphere(Vec3::new(20.0, 0.0, 0.0), 0.5, 1.0))
        .unwrap();
    w.add_body(BodyDesc::sphere(Vec3::new(20.9, 0.0, 0.0), 0.5, 1.0))
        .unwrap();
    let c0 = w
        .add_body(BodyDesc::sphere(Vec3::new(40.0, 0.0, 0.0), 0.2, 1.0))
        .unwrap();
    let c1 = w
        .add_body(BodyDesc::sphere(Vec3::new(42.0, 0.0, 0.0), 0.2, 1.0))
        .unwrap();
    // 静止长度 = 当前间距，初始位姿下即被满足 → 场景不会因关节而移动。
    w.add_joint(JointSpec::Distance {
        body_a: w.handle(c0).unwrap(),
        body_b: w.handle(c1).unwrap(),
        anchor_a: Vec3::ZERO,
        anchor_b: Vec3::ZERO,
        rest_length: 2.0,
        compliance: 0.0,
    })
    .unwrap();
    w
}

#[test]
fn row_partition_buckets_line_up_with_reported_island_stats() {
    let mut w = three_cluster_world();
    let s = w.step(1.0 / 60.0).unwrap();

    // 硬前置：场景必须真的给出 >= 3 个互不相连的岛，否则下面的桶断言全在
    // "1 个岛也成立"的退化前提下通过，等于什么都没验。
    assert!(
        s.island_count >= 3,
        "3 簇应给出 >= 3 个互不相连的岛，实测 {}",
        s.island_count
    );
    assert_eq!(s.island_count, 3, "3 簇应各成一岛");
    assert_eq!(s.contact_manifolds, 2, "簇 0 / 簇 1 各一处接触");
    assert_eq!(s.joint_rows, 1, "簇 2 的距离关节产出 1 行");
    assert_eq!(s.joints_skipped, 0, "非退化关节不该被跳过");
    assert_eq!(s.constraint_rows, 7, "2 接触 × 3 行 + 1 关节行 = 7");

    let p = w.partition_rows_by_island().expect("分区应成功");
    assert_eq!(
        p.buckets().len(),
        s.island_count as usize,
        "桶数必须等于 StepStats 报的岛数"
    );
    for (k, bucket) in p.buckets().iter().enumerate() {
        assert_eq!(
            bucket.island.index() as usize,
            k,
            "桶序必须与岛号升序一致（确定性契约 DEC-006）"
        );
    }
    // 逐岛行数：接触组 3 行（法向 + 2 摩擦），关节组 1 行。
    assert_eq!(p.buckets()[0].rows.len(), 3, "岛 0 = 簇 0 的接触组");
    assert_eq!(p.buckets()[1].rows.len(), 3, "岛 1 = 簇 1 的接触组");
    assert_eq!(p.buckets()[2].rows.len(), 1, "岛 2 = 簇 2 的距离关节行");
    assert_eq!(p.row_count(), 7, "分区覆盖的行数须等于本步约束行数");
    assert_eq!(
        p.bucket(p.buckets()[2].island).map(|b| b.rows.len()),
        Some(1),
        "按岛号取桶应与按下标取桶一致"
    );
}

#[test]
fn row_partition_is_deterministic_across_repeated_calls() {
    // 同一个 `World` 连查两次必须逐字段相等 —— 分区是 `gvpe-scheduler`
    // fan-out 的输入，不可重复调用就漂移的话，岛内行序契约无从谈起。
    let mut w = three_cluster_world();
    w.step(1.0 / 60.0).unwrap();
    let first = w.partition_rows_by_island().expect("首次分区");
    let second = w.partition_rows_by_island().expect("二次分区");
    assert_eq!(first, second, "同一 World 的分区必须是纯函数");
}

#[test]
fn querying_the_partition_does_not_change_simulation_results() {
    // 方法文档里那句「调用本方法不改变模拟结果」必须被验证，而不是只写在注释
    // 里 —— 本仓吃过"看起来接上了、其实没接"的亏。做法：两个**独立构造**的等价
    // `World` 跑同样的帧序列，其中一个每帧都查一次分区，逐位比对全部位姿 / 速度。
    //
    // 用逐位比较（`==` 而非容差）而不是容差：这里要抓的是"分区查询意外改了求解
    // 状态"，任何非零偏差都是回归，不该被容差吸收。
    let run = |query_partition: bool| {
        let mut w = three_cluster_world();
        let start: Vec<Vec3> = (0..w.body_count())
            .map(|i| w.transform(i).unwrap().0)
            .collect();
        for _ in 0..30 {
            w.step(1.0 / 60.0).unwrap();
            if query_partition {
                // 刻意忽略返回值：本测试只关心"调用有没有副作用"。
                let _ = w.partition_rows_by_island();
            }
        }
        let end: Vec<Vec3> = (0..w.body_count())
            .map(|i| w.transform(i).unwrap().0)
            .collect();
        // 顺带守住本测试的前提：场景必须真的动过。两簇接触球初始是重叠的，
        // Baumgarte 会把它们推开；若哪天它们静止了，这个比对就退化成"比一串
        // 恒定值"，变成空断言。故把"动过"作为硬前置写进测试体。
        assert!(
            start.iter().zip(&end).any(|(a, b)| a != b),
            "前置条件：场景必须真的运动，否则逐位比对是空断言"
        );
        (0..w.body_count())
            .map(|i| (w.transform(i).unwrap(), w.velocity(i).unwrap()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        run(true),
        run(false),
        "查询分区不得改变模拟结果（它是只读查询，且不在求解路径上）"
    );
}

#[test]
fn row_partition_rejects_a_stale_island_map_after_body_removal() {
    // 公开 API 侧的行为契约：增删体后**未步进**就查分区必须报错（而不是拿
    // 上一帧的岛映射硬算）。白盒侧在 `world.rs` 里断言了具体错误变体。
    let mut w = three_cluster_world();
    w.step(1.0 / 60.0).unwrap();
    assert!(
        w.partition_rows_by_island().is_ok(),
        "步进后索引域自洽，分区应成功"
    );

    w.remove_body(0).unwrap();
    assert_eq!(w.body_count(), 5, "稠密体数已减 1");
    assert!(
        w.partition_rows_by_island().is_err(),
        "岛映射与 body 集不同步时必须报错"
    );

    w.step(1.0 / 60.0).unwrap();
    assert!(
        w.partition_rows_by_island().is_ok(),
        "再步进一次后应恢复自洽"
    );
}
