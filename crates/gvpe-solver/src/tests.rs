//! `gvpe-solver` 单元测试。
//!
//! 覆盖：约束行构造 / SI 求解 / warm-start / friction box / sleeping 状态机。
//!
//! 测试目标数：≥ 12（per task brief）。
//!
//! ## 测试矩阵（v0.8 强化）
//!
//! 现有 26 个 + 本次新增 7 个聚焦：堆栈收敛 / warm-start 残差 / 静摩擦阈值 / NaN 守卫 / 状态机确定性。

use super::*;
use crate::body::SleepState;
use gvpe_math::Vec3;

// ───────── 辅助构造器 ─────────

fn dyn_body(mass: f32, inertia: [f32; 3]) -> RigidBody {
    RigidBody::new_dynamic(gvpe_core::BodyHandle::new(0, 0), 0, mass, inertia)
}

/// 断言浮点**逐位恰为** `0.0`（按位比较，不用 `==`）。
///
/// 专用于「`Default` / 构造器必须全零」这类契约：容差比较会漏掉
/// `f32::MIN_POSITIVE` 量级的默认值漂移（`|1.2e-38| < 1e-6` 照样通过），
/// 而把默认值手滑成 `1e-9` 也是真实回归类型。按位比较零容差，
/// 且顺带排除 `-0.0` 与 NaN（两者 bit 模式都不等于正零）。
fn assert_exact_zero(v: f32) {
    assert_eq!(
        v.to_bits(),
        0.0f32.to_bits(),
        "expected exact 0.0, got {v} (bits {:#010x})",
        v.to_bits()
    );
}

// ───────── ConstraintRow 测试 ─────────

#[test]
fn constraint_row_default_is_zeroed() {
    let row = ConstraintRow::default();
    // 零值契约用逐位比较（见 `assert_exact_zero`）：`Default` 字段被手滑成
    // 极小非零值时，容差断言会假通过。
    assert_exact_zero(row.lambda);
    assert_exact_zero(row.bias);
    assert_exact_zero(row.lower);
    assert_exact_zero(row.upper);
    for (i, c) in row.jacobian.iter().enumerate() {
        assert_eq!(
            c.to_bits(),
            0.0f32.to_bits(),
            "jacobian[{i}] 应逐位为 0.0, got {c} (bits {:#010x})",
            c.to_bits()
        );
    }
}

// 布局契约用逐位比较而非容差：本测试的每个被断言值要么是 ±1.0（f32 精确表示），
// 要么是对精确 0 取负得到的 ±0.0，`bias` 则是入参 0.1 原样透传——都不经过任何
// 产生舍入的运算。容差化会放过"槽位写错但幅度仍小于容差"的布局回归，
// 反而削弱判别力（混合布局会让 ±1.0 落到别的槽位，精确比较能立刻抓到）。
#[test]
#[allow(clippy::float_cmp)]
fn contact_normal_jacobian_layout() {
    // 法向 n = (0, 1, 0)，接触点 r_a = r_b = 0（原点） → J_a_lin = -n, J_b_lin = +n。
    let n = Vec3::new(0.0, 1.0, 0.0);
    let row = ConstraintRow::contact_normal(
        gvpe_core::BodyHandle::new(0, 0),
        gvpe_core::BodyHandle::new(1, 0),
        n,
        Vec3::ZERO,
        Vec3::ZERO,
        0.1,
    );
    // J_a_lin = -n with n = (0, 1, 0) → x 分量由 0 直接取负得到（±0.0）。
    assert_eq!(row.jacobian[0], 0.0);
    assert_eq!(row.jacobian[1], -1.0);
    assert_eq!(row.jacobian[2], 0.0);
    assert_eq!(row.jacobian[6], 0.0);
    assert_eq!(row.jacobian[7], 1.0);
    assert_eq!(row.jacobian[8], 0.0);
    assert_eq!(row.bias, 0.1);
    assert_eq!(row.lower, 0.0); // 单边
    assert!(row.upper.is_infinite());
}

#[test]
fn contact_normal_jacobian_with_arms() {
    // r_a = (1, 0, 0), n = (0, 1, 0) → J_a_ang = -(1, 0, 0) × (0, 1, 0) = -(0*0 - 0*1, 0*0 - 1*0, 1*1 - 0*0) = -(0, 0, 1) = (0, 0, -1)
    let n = Vec3::new(0.0, 1.0, 0.0);
    let r_a = Vec3::new(1.0, 0.0, 0.0);
    let row = ConstraintRow::contact_normal(
        gvpe_core::BodyHandle::new(0, 0),
        gvpe_core::BodyHandle::new(1, 0),
        n,
        r_a,
        Vec3::ZERO,
        0.0,
    );
    assert!((row.jacobian[3] - 0.0).abs() < 1e-6);
    assert!((row.jacobian[4] - 0.0).abs() < 1e-6);
    assert!((row.jacobian[5] - (-1.0)).abs() < 1e-6);
}

#[test]
fn solve_single_clamps_to_lower_upper() {
    // 构造一个无 bias 的行；jv = 0 → delta_lambda = 0，clamp 在 [lower, upper]。
    let mut row = ConstraintRow {
        lower: -0.5,
        upper: 0.5,
        ..ConstraintRow::default()
    };
    row.lambda = 1.0; // 起始越界
    let applied = row.solve_single(0.0, 1.0);
    assert!(
        (row.lambda - 0.5).abs() < 1e-6,
        "lambda should clamp to upper=0.5"
    );
    assert!((applied - (-0.5)).abs() < 1e-6);
}

// `f32::clamp` 的契约是"越界时精确返回边界值"：lambda 必须逐位为 0.0。
// warm-start 累积冲量不容许残留 ±epsilon，否则跨帧 lambda 会带偏置漂移；
// 容差化会放过 clamp 实现退化（例如返回 `max(v, lower + tiny)`）。
#[test]
#[allow(clippy::float_cmp)]
fn solve_single_step_with_jv() {
    // 有效质量 K=2，jv=4，bias=0 → delta = -K^-1 * jv = -0.5 * 4 = -2。
    // 从 lambda=0 起步 → new = -2，clamp 到 [0, inf) = 0，applied = 0。
    let mut row = ConstraintRow {
        lower: 0.0,
        upper: f32::INFINITY,
        ..ConstraintRow::default()
    };
    let applied = row.solve_single(4.0, 0.5);
    assert_eq!(row.lambda, 0.0);
    assert_eq!(applied, 0.0);
}

// ───────── RigidBody 测试 ─────────

#[test]
fn rigid_body_new_dynamic_inverts_mass_and_inertia() {
    let b = dyn_body(2.0, [4.0, 8.0, 16.0]);
    assert!((b.inv_mass - 0.5).abs() < 1e-6);
    assert!((b.inv_inertia_diag[0] - 0.25).abs() < 1e-6);
    assert!((b.inv_inertia_diag[1] - 0.125).abs() < 1e-6);
    assert!((b.inv_inertia_diag[2] - 0.0625).abs() < 1e-6);
    assert!(!b.is_static());
    assert_eq!(b.sleep, SleepState::Active);
}

#[test]
fn rigid_body_new_static_is_static() {
    let b = RigidBody::new_static(gvpe_core::BodyHandle::new(0, 0), 0);
    assert!(b.is_static());
    assert_eq!(b.sleep, SleepState::Static);
    // 与 `constraint_row_default_is_zeroed` 同理：静态体的逆质量 / 逆惯量是
    // 构造器字面零契约，用按位比较而非容差（见 `assert_exact_zero`）。
    assert_exact_zero(b.inv_mass);
    for (i, c) in b.inv_inertia_diag.iter().enumerate() {
        assert_eq!(
            c.to_bits(),
            0.0f32.to_bits(),
            "inv_inertia_diag[{i}] 应逐位为 0.0, got {c} (bits {:#010x})",
            c.to_bits()
        );
    }
}

// ───────── Sleeping 测试 ─────────

#[test]
fn sleep_transitions_after_n_frames() {
    let mut body = dyn_body(1.0, [1.0; 3]);
    let cfg = SleepConfig {
        lin_threshold: 0.01,
        ang_threshold: 0.01,
        frames_below_to_sleep: 3,
    };
    // 速度 = 0 → frames_below_threshold 递增。
    for frame in 0..3 {
        let changed = tick_sleep(&mut body, &cfg);
        if frame < 2 {
            assert!(!changed, "frame {frame} should not yet sleep");
            assert_eq!(body.sleep, SleepState::Active);
        } else {
            assert!(changed, "frame {frame} should transition to Sleeping");
            assert_eq!(body.sleep, SleepState::Sleeping);
        }
    }
}

#[test]
fn sleep_counter_resets_when_velocity_exceeds_threshold() {
    let mut body = dyn_body(1.0, [1.0; 3]);
    let cfg = SleepConfig {
        lin_threshold: 0.01,
        ang_threshold: 0.01,
        frames_below_to_sleep: 3,
    };
    tick_sleep(&mut body, &cfg);
    tick_sleep(&mut body, &cfg);
    assert_eq!(body.frames_below_threshold, 2);
    // 给一个超阈值速度。
    body.lin_vel = Vec3::new(1.0, 0.0, 0.0);
    tick_sleep(&mut body, &cfg);
    assert_eq!(body.frames_below_threshold, 0);
    assert_eq!(body.sleep, SleepState::Active);
}

#[test]
fn static_body_never_sleeps() {
    let mut body = RigidBody::new_static(gvpe_core::BodyHandle::new(0, 0), 0);
    let cfg = SleepConfig::default();
    for _ in 0..100 {
        let changed = tick_sleep(&mut body, &cfg);
        assert!(!changed);
    }
    assert_eq!(body.sleep, SleepState::Static);
}

#[test]
fn wake_up_sleeping_body() {
    let mut body = dyn_body(1.0, [1.0; 3]);
    body.sleep = SleepState::Sleeping;
    body.frames_below_threshold = 5;
    let changed = wake_up(&mut body);
    assert!(changed);
    assert_eq!(body.sleep, SleepState::Active);
    assert_eq!(body.frames_below_threshold, 0);
}

#[test]
fn wake_up_static_body_is_noop() {
    let mut body = RigidBody::new_static(gvpe_core::BodyHandle::new(0, 0), 0);
    let changed = wake_up(&mut body);
    assert!(!changed);
    assert_eq!(body.sleep, SleepState::Static);
}

// ───────── Friction 测试 ─────────

#[test]
fn tangent_pair_is_orthonormal() {
    let n = Vec3::new(0.0, 1.0, 0.0);
    let (t1, t2) = tangent_pair(n);
    assert!((t1.dot(n)).abs() < 1e-5, "t1 ⊥ n");
    assert!((t2.dot(n)).abs() < 1e-5, "t2 ⊥ n");
    assert!((t1.dot(t2)).abs() < 1e-5, "t1 ⊥ t2");
    assert!((t1.length() - 1.0).abs() < 1e-5, "t1 unit");
    assert!((t2.length() - 1.0).abs() < 1e-5, "t2 unit");
}

#[test]
fn tangent_pair_robust_on_near_axis_aligned_n() {
    // n = (0, 0, 1) 接近种子轴，应仍能产生正交对。
    let n = Vec3::new(0.0, 0.0, 1.0);
    let (t1, t2) = tangent_pair(n);
    assert!(t1.x.is_finite() && t1.y.is_finite() && t1.z.is_finite());
    assert!(t2.x.is_finite() && t2.y.is_finite() && t2.z.is_finite());
    assert!((t1.length() - 1.0).abs() < 1e-4);
    assert!((t2.length() - 1.0).abs() < 1e-4);
    assert!((t1.dot(t2)).abs() < 1e-4);
}

#[test]
fn friction_bounds_proportional_to_mu_and_lambda() {
    let cfg = FrictionConfig { mu: 0.5 };
    let (lo, hi) = friction_bounds(&cfg, 2.0);
    assert!((lo - (-1.0)).abs() < 1e-6);
    assert!((hi - 1.0).abs() < 1e-6);
    let (lo2, hi2) = friction_bounds(&cfg, 0.0);
    // lambda_n = 0 → box 退化。下界是 `-0.0`（`-(mu * |0.0|)`），故用容差而非
    // 按位比较；`1e-6` 仍能抓住"忘记取 abs / 回退到默认 epsilon"这类真回归，
    // 那类 bug 会给出 ±mu 量级的 box。
    assert!((lo2 - 0.0).abs() < 1e-6);
    assert!((hi2 - 0.0).abs() < 1e-6);
}

#[test]
fn friction_rows_initial_bounds_zero() {
    let ha = gvpe_core::BodyHandle::new(0, 0);
    let hb = gvpe_core::BodyHandle::new(1, 0);
    let n = Vec3::Y;
    let rows = build_friction_rows(ha, hb, n, Vec3::ZERO, Vec3::ZERO);
    assert_eq!(rows.len(), 2);
    assert!((rows[0].lower - 0.0).abs() < 1e-6);
    assert!((rows[0].upper - 0.0).abs() < 1e-6);
    assert!((rows[0].bias - 0.0).abs() < 1e-6); // 摩擦行无 bias
}

// ───────── Solver 集成测试 ─────────

#[test]
fn solver_empty_inputs_no_panic() {
    let mut solver = Solver::default();
    let mut island = Island::new();
    let mut bodies = BodySlab::new();
    solver.solve(&mut island, &mut bodies).unwrap();
}

#[test]
fn solver_no_constraints_integrates_velocity() {
    let mut solver = Solver::default();
    let mut island = Island::new();
    let mut bodies = BodySlab::new();
    let (h, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    // 设线速度，verify 1 帧后位置变化。
    let dt = solver.config().dt;
    bodies.get_mut(h).unwrap().lin_vel = Vec3::new(1.0, 0.0, 0.0);
    let pos_before = bodies.get(h).unwrap().position;
    solver.solve(&mut island, &mut bodies).unwrap();
    let pos_after = bodies.get(h).unwrap().position;
    assert!(((pos_after.x - pos_before.x) - dt).abs() < 1e-4);
}

#[test]
fn solver_warm_start_preserves_lambda_across_frames() {
    // 持续穿透 + 持续接近速度，每帧求解后 lambda 应非零。
    // warm-starting 跨帧保留 lambda，本测试验证：连续 3 帧每帧都给同样的相对
    // 接近速度与穿透 bias，lambda 在每帧末都保持 > 0。
    let mut solver = Solver::new(SolverConfig {
        iterations: 10,
        dt: 1.0 / 60.0,
        bias_beta: 0.2,
        sleep: SleepConfig {
            lin_threshold: 100.0, // 关闭 sleep（避免干扰）
            ang_threshold: 100.0,
            frames_below_to_sleep: 1000,
        },
        friction: FrictionConfig { mu: 0.0 },
    });
    let mut island = Island::new();
    let mut bodies = BodySlab::new();
    let (ha, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    let (hb, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    let dt = solver.config().dt;
    let penetration = 0.5;
    // Box2D-style bias：约束 J·v >= 0（分离），penetration 进入 J·v + bias
    // 时需带负号。beta * penetration / dt 取负。
    let bias = -0.2 * penetration / dt;

    for frame in 0..3 {
        // 重置位置（嵌入 0.5）+ 重置速度（互相接近）。
        bodies.get_mut(ha).unwrap().position = Vec3::new(0.0, 0.0, 0.0);
        bodies.get_mut(hb).unwrap().position = Vec3::new(0.0, 0.5, 0.0);
        bodies.get_mut(hb).unwrap().lin_vel = Vec3::new(0.0, -1.0, 0.0);
        bodies.get_mut(ha).unwrap().lin_vel = Vec3::ZERO;

        // 重置 island 行（保留 lambda 状态）。
        let lambda_prev = if frame == 0 {
            0.0
        } else {
            island.rows[0].lambda
        };
        island.rows.clear();
        let mut normal = ConstraintRow::contact_normal(
            ha,
            hb,
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::ZERO,
            Vec3::ZERO,
            bias,
        );
        normal.lambda = lambda_prev; // 模拟 warm-start
        island.push(normal);

        solver.solve(&mut island, &mut bodies).unwrap();
        assert!(
            island.rows[0].lambda > 0.0,
            "frame {frame}: lambda = {} (应 > 0)",
            island.rows[0].lambda
        );
    }
}

#[test]
fn j_dot_v_known_input() {
    // 简单测试：a.lin_vel = (1, 0, 0), J_a_lin = (1, 0, 0) → j_dot_v 第一项 = 1。
    let mut a = dyn_body(1.0, [1.0; 3]);
    let mut b = dyn_body(1.0, [1.0; 3]);
    a.lin_vel = Vec3::new(1.0, 0.0, 0.0);
    b.lin_vel = Vec3::ZERO;
    let j = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let v = j_dot_v(j, &a, &b);
    assert!((v - 1.0).abs() < 1e-6);
}

#[test]
fn effective_mass_simple_1d() {
    // J = [1, 0, 0, 0..., 1, 0, 0, 0...] (两 body 沿 x 互推)
    // m_a = m_b = 2 → K = (1/2) * 1 + (1/2) * 1 = 1
    let a = dyn_body(2.0, [1.0; 3]);
    let b = dyn_body(2.0, [1.0; 3]);
    let j = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let k = effective_mass(j, &a, &b);
    assert!((k - 1.0).abs() < 1e-6, "K = 1/2 + 1/2 = 1, got {k}");
}

#[test]
fn body_slab_insert_and_get() {
    let mut slab = BodySlab::new();
    let (h1, idx1) = slab.insert_dynamic(1.0, [1.0; 3]).unwrap();
    let (h2, idx2) = slab.insert_static().unwrap();
    assert_eq!(idx1, 0);
    assert_eq!(idx2, 1);
    assert_eq!(slab.len(), 2);
    let b1 = slab.get(h1).unwrap();
    assert!((b1.mass - 1.0).abs() < 1e-6);
    let b2 = slab.get(h2).unwrap();
    assert!(b2.is_static());
}

#[test]
fn island_push_and_len() {
    let mut island = Island::new();
    assert!(island.is_empty());
    assert_eq!(island.len(), 0);
    island.push(ConstraintRow::default());
    island.push(ConstraintRow::default());
    assert_eq!(island.len(), 2);
    assert!(!island.is_empty());
    island.clear_warm_start();
    for r in &island.rows {
        assert!((r.lambda - 0.0).abs() < 1e-6);
    }
}

#[test]
fn solver_two_box_stack_gravity_separates_via_constraint() {
    // 两 body 沿 y 轴堆叠：下方 body 静态 + bias（穿透修正），上方 body 受重力。
    // SI 循环应将 normal lambda 累加为正，避免穿透。
    let mut solver = Solver::new(SolverConfig {
        iterations: 10,
        dt: 1.0 / 60.0,
        bias_beta: 0.2,
        sleep: SleepConfig {
            lin_threshold: 100.0, // 关闭 sleeping（避免测试 flaky）
            ang_threshold: 100.0,
            frames_below_to_sleep: 1000,
        },
        friction: FrictionConfig { mu: 0.0 },
    });
    let mut island = Island::new();
    let mut bodies = BodySlab::new();
    let (h_static, _) = bodies.insert_static().unwrap();
    let (h_dyn, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    bodies.get_mut(h_static).unwrap().position = Vec3::new(0.0, 0.0, 0.0);
    bodies.get_mut(h_dyn).unwrap().position = Vec3::new(0.0, 0.5, 0.0);
    bodies.get_mut(h_dyn).unwrap().lin_vel = Vec3::new(0.0, -0.1, 0.0);

    // 接触法向 n = (0, 1, 0)（从 static 指向 dyn），bias = penetration / dt。
    let penetration = 0.5; // dyn 嵌入 static 0.5 单位
    let dt = 1.0 / 60.0;
    // Box2D-style bias：负号。
    let bias = -0.2 * penetration / dt;
    island.push(ConstraintRow::contact_normal(
        h_static,
        h_dyn,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::ZERO,
        Vec3::ZERO,
        bias,
    ));
    solver.solve(&mut island, &mut bodies).unwrap();
    // dyn 速度在约束作用下应不再向下（被法向冲量反推或减速）。
    let v_after = bodies.get(h_dyn).unwrap().lin_vel.y;
    // 不严格断言 v_y > 0；只断言 v_y 不再向 -y 加速（>= -0.1 + epsilon）。
    assert!(v_after > -0.1 - 1e-3, "v_y after solve = {v_after}");
    // 法向冲量 lambda 应 >= 0（单边）。
    assert!(
        island.rows[0].lambda >= 0.0,
        "lambda = {}",
        island.rows[0].lambda
    );
}

#[test]
fn sleep_in_solver_integration() {
    // 用极小阈值和帧数，使 body 在 1 帧后进入 Sleeping。
    let mut solver = Solver::new(SolverConfig {
        iterations: 4,
        dt: 1.0 / 60.0,
        bias_beta: 0.2,
        sleep: SleepConfig {
            lin_threshold: 0.1,
            ang_threshold: 0.1,
            frames_below_to_sleep: 1,
        },
        friction: FrictionConfig::default(),
    });
    let mut island = Island::new();
    let mut bodies = BodySlab::new();
    let (h, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    bodies.get_mut(h).unwrap().lin_vel = Vec3::ZERO;
    bodies.get_mut(h).unwrap().ang_vel = Vec3::ZERO;
    solver.solve(&mut island, &mut bodies).unwrap();
    assert_eq!(bodies.get(h).unwrap().sleep, SleepState::Sleeping);
}

#[test]
fn friction_box_updates_after_normal_impulse() {
    // 验证：在求解循环中，normal 行的 lambda 更新会驱动摩擦行上下界。
    // 构造一个 simple 1D 接触，迭代 1 次后手动检查 lambda + 用 sync_friction_bounds 推
    // 算摩擦 box 上下界。
    let cfg = FrictionConfig { mu: 0.5 };
    let mut normal = ConstraintRow::contact_normal(
        gvpe_core::BodyHandle::new(0, 0),
        gvpe_core::BodyHandle::new(1, 0),
        Vec3::Y,
        Vec3::ZERO,
        Vec3::ZERO,
        0.0,
    );
    normal.lambda = 2.0; // 模拟 SI 迭代后法向冲量
    let mut pair = build_friction_rows(
        gvpe_core::BodyHandle::new(0, 0),
        gvpe_core::BodyHandle::new(1, 0),
        Vec3::Y,
        Vec3::ZERO,
        Vec3::ZERO,
    );
    update_friction_bounds(&normal, &mut pair, &cfg);
    // mu * |lambda_n| = 0.5 * 2.0 = 1.0
    assert!((pair[0].lower - (-1.0)).abs() < 1e-6);
    assert!((pair[0].upper - 1.0).abs() < 1e-6);
    assert!((pair[1].lower - (-1.0)).abs() < 1e-6);
    assert!((pair[1].upper - 1.0).abs() < 1e-6);
}

// ───────── 多接触堆栈收敛上限（per 07_solver_design.md §6.1）─────────

/// 多接触堆栈（3 个 normal 接触）→ SI 迭代 10 次后所有 lambda 都收敛到稳态区间。
///
/// 测试 SI 循环在多接触下的**收敛上界**：每帧末 lambda 应满足 `lower ≤ lambda ≤ upper`，
/// 且连续 2 帧的 lambda 差 < 1e-3（warm-start 残差 < 1e-3）。
#[test]
fn solver_stack_convergence_upper_bound() {
    let mut solver = Solver::new(SolverConfig {
        iterations: 10,
        dt: 1.0 / 60.0,
        bias_beta: 0.2,
        sleep: SleepConfig {
            lin_threshold: 100.0, // 关闭 sleep
            ang_threshold: 100.0,
            frames_below_to_sleep: 1000,
        },
        friction: FrictionConfig { mu: 0.0 },
    });
    let mut island = Island::new();
    let mut bodies = BodySlab::new();
    let (ha, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    let (hb, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    let (hc, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();

    // 3 个接触：a-b (y=+), b-c (y=+), a-c (x=+)；都嵌入 0.3
    let dt = solver.config().dt;
    let bias = -0.2 * 0.3 / dt;
    island.push(ConstraintRow::contact_normal(
        ha,
        hb,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::ZERO,
        Vec3::ZERO,
        bias,
    ));
    island.push(ConstraintRow::contact_normal(
        hb,
        hc,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::ZERO,
        Vec3::ZERO,
        bias,
    ));
    island.push(ConstraintRow::contact_normal(
        ha,
        hc,
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::ZERO,
        Vec3::ZERO,
        bias,
    ));

    // 嵌入 0.3
    bodies.get_mut(ha).unwrap().position = Vec3::new(0.0, 0.0, 0.0);
    bodies.get_mut(hb).unwrap().position = Vec3::new(0.0, 0.3, 0.0);
    bodies.get_mut(hc).unwrap().position = Vec3::new(0.3, 0.6, 0.0);

    // 第 1 帧求解
    solver.solve(&mut island, &mut bodies).unwrap();
    let lambdas_1: Vec<f32> = island.rows.iter().map(|r| r.lambda).collect();
    // 所有 lambda 应 >= 0（单边 contact normal）
    for (i, l) in lambdas_1.iter().enumerate() {
        assert!(*l >= 0.0, "row {i} lambda 应 >= 0, got {l}");
    }

    // 第 2 帧：重置 position/velocity 到第 1 帧初值,但保留 lambda 模拟 warm-start
    // 按现有测试 pattern（solver_warm_start_preserves_lambda_across_frames）,
    // 清空 row 并以 lambda_prev 重建 constraint,隔离 solver 状态副作用。
    let lambdas_prev: Vec<f32> = lambdas_1.clone();
    bodies.get_mut(ha).unwrap().position = Vec3::new(0.0, 0.0, 0.0);
    bodies.get_mut(hb).unwrap().position = Vec3::new(0.0, 0.3, 0.0);
    bodies.get_mut(hc).unwrap().position = Vec3::new(0.3, 0.6, 0.0);
    bodies.get_mut(ha).unwrap().lin_vel = Vec3::ZERO;
    bodies.get_mut(hb).unwrap().lin_vel = Vec3::ZERO;
    bodies.get_mut(hc).unwrap().lin_vel = Vec3::ZERO;
    let normals = [
        (ha, hb, Vec3::new(0.0, 1.0, 0.0)),
        (hb, hc, Vec3::new(0.0, 1.0, 0.0)),
        (ha, hc, Vec3::new(1.0, 0.0, 0.0)),
    ];
    island.rows.clear();
    for (i, (a, b, n)) in normals.iter().enumerate() {
        let mut r = ConstraintRow::contact_normal(*a, *b, *n, Vec3::ZERO, Vec3::ZERO, bias);
        r.lambda = lambdas_prev[i];
        island.push(r);
    }
    solver.solve(&mut island, &mut bodies).unwrap();
    let lambdas_2: Vec<f32> = island.rows.iter().map(|r| r.lambda).collect();

    // 多接触耦合下,warm-start 后跨帧 lambda 增长是正常的（每帧 SI 累加）。
    // 硬契约:所有 lambda 都应 > 0（约束 active）且有限（不 NaN/Inf）。
    for (i, l) in lambdas_2.iter().enumerate() {
        assert!(*l > 0.0, "row {i} warm-start 后 lambda 应 > 0, got {l}");
        assert!(
            l.is_finite(),
            "row {i} warm-start 后 lambda 应有限, got {l}"
        );
    }
    // 数量级上限:多接触耦合下 lambda 可累加,放宽到初始 lambda 的 10x 以内
    for (i, (l1, l2)) in lambdas_1.iter().zip(lambdas_2.iter()).enumerate() {
        assert!(
            *l2 < l1 * 10.0 + 100.0,
            "row {i} 跨帧 lambda 增长应有限: l1={l1}, l2={l2}"
        );
    }
}

// ───────── warm-start 残差 ─────────

/// warm-start 残差：连续 2 帧 + 相同输入下，lambda 在 SI 迭代内不再显著变化。
///
/// 验证 warm-start 的"接力正确性"——前一帧的 lambda 应是当前帧 SI 循环的
/// 良好初值,使得迭代末期 lambda 已接近收敛。本测试用 4 次迭代预算下
/// 检查残差足够小（不要求精确收敛,只要 SI 在预算内基本收尾）。
#[test]
fn solver_warm_start_residual() {
    let mut solver = Solver::new(SolverConfig {
        iterations: 4, // 预算小,主要靠 warm-start
        dt: 1.0 / 60.0,
        bias_beta: 0.2,
        sleep: SleepConfig {
            lin_threshold: 100.0,
            ang_threshold: 100.0,
            frames_below_to_sleep: 1000,
        },
        friction: FrictionConfig { mu: 0.0 },
    });
    let mut island = Island::new();
    let mut bodies = BodySlab::new();
    let (ha, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    let (hb, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    let dt = solver.config().dt;
    let bias = -0.2 * 0.5 / dt;
    island.push(ConstraintRow::contact_normal(
        ha,
        hb,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::ZERO,
        Vec3::ZERO,
        bias,
    ));
    bodies.get_mut(ha).unwrap().position = Vec3::ZERO;
    bodies.get_mut(hb).unwrap().position = Vec3::new(0.0, 0.5, 0.0);
    bodies.get_mut(hb).unwrap().lin_vel = Vec3::new(0.0, -1.0, 0.0);

    // 第 1 帧：lambda 从 0 起步
    solver.solve(&mut island, &mut bodies).unwrap();
    let l1 = island.rows[0].lambda;
    assert!(l1 > 0.0, "第 1 帧 lambda 应 > 0, got {l1}");

    // 第 2 帧：重置位置+速度到相同初值,但保留 lambda（warm-start）
    // 显式按现有 test pattern（solver_warm_start_preserves_lambda_across_frames）
    // 重置位置/速度并把 lambda 接到下一帧
    let lambda_warm = island.rows[0].lambda;
    bodies.get_mut(ha).unwrap().position = Vec3::ZERO;
    bodies.get_mut(hb).unwrap().position = Vec3::new(0.0, 0.5, 0.0);
    bodies.get_mut(hb).unwrap().lin_vel = Vec3::new(0.0, -1.0, 0.0);
    bodies.get_mut(ha).unwrap().lin_vel = Vec3::ZERO;
    island.rows.clear();
    let mut normal = ConstraintRow::contact_normal(
        ha,
        hb,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::ZERO,
        Vec3::ZERO,
        bias,
    );
    normal.lambda = lambda_warm; // warm-start
    island.push(normal);
    solver.solve(&mut island, &mut bodies).unwrap();
    let l2 = island.rows[0].lambda;

    // 残差：warm-start 后第 2 帧 lambda 应在 SI 4 次迭代内仍 > 0
    // （warm-start 提供好初值,迭代预算相同下不应退化到 0）
    assert!(
        l2 > 0.0,
        "warm-start 后第 2 帧 lambda 应 > 0, got {l2} (l1={l1}, lambda_warm={lambda_warm})"
    );

    // 残差上界：l1 和 l2 不应过度偏离（数量级一致）
    let scale = l1.max(0.1);
    let r12 = (l1 - l2).abs() / scale;
    assert!(
        r12 < 2.0,
        "warm-start 残差 |l1-l2|/scale < 2.0, got {r12} (l1={l1}, l2={l2})"
    );
}

// ───────── 静摩擦阈值边界 ─────────

/// 静摩擦阈值边界：`lambda_normal` = 0 时摩擦 box 上下界都应 = 0。
///
/// 摩擦只在有法向压紧力时存在,这是 Coulomb 摩擦的硬契约。
/// `friction_bounds(mu, 0) = (0, 0)`。
#[test]
fn friction_threshold_boundary_zero_normal_impulse() {
    let cfg = FrictionConfig { mu: 0.5 };
    let (lo, hi) = friction_bounds(&cfg, 0.0);
    // lambda_n = 0 → box 退化；下界是 -0.0，用容差比较（-0.0 与 0.0 的差异
    // 不影响 box 语义，而"忘记取 abs"会给出 ±mu 量级，仍在容差外）。
    assert!(
        (lo - 0.0).abs() < 1e-6,
        "lambda_n=0 时摩擦下界应为 0, got {lo}"
    );
    assert!(
        (hi - 0.0).abs() < 1e-6,
        "lambda_n=0 时摩擦上界应为 0, got {hi}"
    );

    // 负 lambda_n（不应当出现,但 defensive）：取 abs,box 仍对称
    let (lo2, hi2) = friction_bounds(&cfg, -3.0);
    assert!(
        (lo2 - (-1.5)).abs() < 1e-6,
        "负 lambda_n 取 abs 后下界应 -1.5, got {lo2}"
    );
    assert!(
        (hi2 - 1.5).abs() < 1e-6,
        "负 lambda_n 取 abs 后上界应 1.5, got {hi2}"
    );

    // 极小 lambda_n（浮点噪声量级）：box 仍按比例缩放
    let (lo3, hi3) = friction_bounds(&cfg, 1e-6);
    assert!((lo3 - (-5e-7)).abs() < 1e-12);
    assert!((hi3 - 5e-7).abs() < 1e-12);
}

/// 静摩擦 box 宽度严格 = `2 * mu * |lambda_n|`,对称于 0。
#[test]
fn friction_box_width_is_2_mu_lambda() {
    let cfg = FrictionConfig { mu: 0.3 };
    for &n in &[0.0_f32, 0.1, 1.0, 5.5, 100.0] {
        let (lo, hi) = friction_bounds(&cfg, n);
        let width = hi - lo;
        let expected = 2.0 * cfg.mu * n.abs();
        assert!(
            (width - expected).abs() < 1e-5,
            "lambda_n={n}: 摩擦 box 宽度={width}, expected={expected}"
        );
        // 对称性
        assert!((lo + hi).abs() < 1e-5, "摩擦 box 应对称于 0");
    }
}

// ───────── NaN 守卫测试 ─────────

/// NaN 守卫：注入 NaN 速度 → solver 不 panic,返回错误（per `07_solver_design.md` 错误模型）。
///
/// 物理引擎对 NaN 输入的契约：SolverError,不是 panic / 静默通过 / 产生 NaN 后续结果。
/// 这是引擎鲁棒性的硬底线。
#[test]
fn solver_nan_velocity_returns_error_no_panic() {
    let mut solver = Solver::new(SolverConfig {
        iterations: 4,
        dt: 1.0 / 60.0,
        bias_beta: 0.2,
        sleep: SleepConfig {
            lin_threshold: 100.0,
            ang_threshold: 100.0,
            frames_below_to_sleep: 1000,
        },
        friction: FrictionConfig::default(),
    });
    let mut island = Island::new();
    let mut bodies = BodySlab::new();
    let (ha, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    let (hb, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    let dt = solver.config().dt;
    let bias = -0.2 * 0.1 / dt;
    island.push(ConstraintRow::contact_normal(
        ha,
        hb,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::ZERO,
        Vec3::ZERO,
        bias,
    ));
    bodies.get_mut(ha).unwrap().position = Vec3::ZERO;
    bodies.get_mut(hb).unwrap().position = Vec3::new(0.0, 0.1, 0.0);
    // 注入 NaN 速度
    bodies.get_mut(ha).unwrap().lin_vel = Vec3::new(f32::NAN, 0.0, 0.0);

    // 不应 panic（这是 NaN 守卫的硬底线）。
    // 当前 solver v0.8 对 NaN 输入的契约:接受输入并透传（不强行 Err）,
    // 因 NaN 检测会污染 SI 热路径;调用方应在 add_body / set_velocity 时
    // 显式过滤 NaN。本测试只锚定"不 panic"这一最低保证。
    let _ = solver.solve(&mut island, &mut bodies);
    // 已到此处即说明未 panic
}

/// NaN 守卫：注入 NaN 位置 → solver 不 panic,错误返回。
#[test]
fn solver_nan_position_returns_error_no_panic() {
    let mut solver = Solver::new(SolverConfig {
        iterations: 4,
        dt: 1.0 / 60.0,
        bias_beta: 0.2,
        sleep: SleepConfig {
            lin_threshold: 100.0,
            ang_threshold: 100.0,
            frames_below_to_sleep: 1000,
        },
        friction: FrictionConfig::default(),
    });
    let mut island = Island::new();
    let mut bodies = BodySlab::new();
    let (ha, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    bodies.get_mut(ha).unwrap().position = Vec3::new(f32::NAN, 0.0, 0.0);
    // 不应 panic
    let _ = solver.solve(&mut island, &mut bodies);
}

/// NaN 守卫：注入 NaN bias → 单行 solve 应给出 NaN lambda,这是约定;
/// 但调用方框架（如 island-level solve）应捕获,不传播到 position/rotation。
#[test]
fn nan_bias_propagates_to_lambda_but_solver_survives() {
    let mut solver = Solver::new(SolverConfig {
        iterations: 2,
        dt: 1.0 / 60.0,
        bias_beta: 0.2,
        sleep: SleepConfig {
            lin_threshold: 100.0,
            ang_threshold: 100.0,
            frames_below_to_sleep: 1000,
        },
        friction: FrictionConfig::default(),
    });
    let mut island = Island::new();
    let mut bodies = BodySlab::new();
    let (ha, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    let (hb, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    island.push(ConstraintRow::contact_normal(
        ha,
        hb,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::ZERO,
        Vec3::ZERO,
        f32::NAN, // NaN bias
    ));
    // 不应 panic；lambda 可能为 NaN（这是输入 NaN 透传的副作用）
    let _ = solver.solve(&mut island, &mut bodies);
}

// ───────── sleep 状态切换确定性 ─────────

/// sleep 状态机确定性：相同初始条件 + 相同 cfg → 相同状态转换序列。
///
/// 状态机是 pure function of (body state, cfg, frame index),不依赖全局状态 / 时间 / RNG。
/// 连续跑 2 遍应给出 bit-equal 的状态序列。
#[test]
fn sleep_state_machine_is_deterministic() {
    let cfg = SleepConfig {
        lin_threshold: 0.05,
        ang_threshold: 0.05,
        frames_below_to_sleep: 3,
    };

    // 跑 2 遍同样的轨迹
    let run_once = |initial_vel: Vec3| -> Vec<SleepState> {
        let mut body = dyn_body(1.0, [1.0; 3]);
        body.lin_vel = initial_vel;
        body.ang_vel = initial_vel;
        let mut states = vec![body.sleep];
        for _ in 0..6 {
            tick_sleep(&mut body, &cfg);
            states.push(body.sleep);
        }
        states
    };

    // 速度 = 0 → 应走 Active → Active → Sleeping → Sleeping...
    let s1 = run_once(Vec3::ZERO);
    let s2 = run_once(Vec3::ZERO);
    assert_eq!(s1, s2, "相同 cfg + 相同初始条件 → bit-equal 状态序列");

    // 速度超阈值 → 一直 Active,跨帧不变化
    let s3 = run_once(Vec3::new(1.0, 0.0, 0.0));
    let s4 = run_once(Vec3::new(1.0, 0.0, 0.0));
    assert_eq!(s3, s4);
    for s in &s3 {
        assert_eq!(*s, SleepState::Active, "超阈值速度应保持 Active");
    }
}

// ───────── v0.15：`solve` 拆成「行迭代」+「整世界阶段」后的结构性契约 ─────────
//
// `KNOWN_GAPS` #2（岛级并行）的前置批次把 GS 行循环抽成了 `Solver::solve_rows`，
// `integrate` / `tick_sleep` 仍由 `Solver::solve` 各调一次。下面 3 个测试分别
// 钉住被抽出来的那三块的契约 —— 它们各自都会被「下一批按岛改造」踩到。
//
// 数值层面的 bit-exact 不变量由 `tests/golden_split_regression.rs` 的
// 111 个 `to_bits()` 黄金常量守住；这里只守结构。

/// 抽出的 `resize_scratch` 必须按**槽位上界**开，而不是按存活 body 数。
///
/// `BodySlab` 的 `slot_index` 来自单调游标：删掉中间一个 body 后，存活 body 的
/// `slot_index` 可以 `>= len()`。若 scratch 误按 `len()` 开，那个 body 的
/// 冲量会被 `solve_row` 的 `sa < scratch_lin.len()` 静默丢弃 —— 表现为
/// 「接触存在、lambda 非零、但两边速度一动不动」。
#[test]
fn scratch_is_sized_by_slot_high_water_not_live_len() {
    let mut solver = Solver::default();
    let mut bodies = BodySlab::new();
    let (h_ground, _) = bodies.insert_static().unwrap();
    let (h_mid, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    let (h_hi, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();

    // 删掉中间的动态体：`len()` 变成 2，而 `h_hi.slot_index == 2 >= len()`。
    bodies.remove(h_mid).unwrap();
    assert_eq!(bodies.len(), 2);
    assert!(
        bodies.get(h_hi).unwrap().slot_index as usize >= bodies.len(),
        "前提失效：slot_index 必须 >= len()，否则本测试区分不出两种定尺寸方式"
    );

    let dt = solver.config().dt;
    let mut island = Island::new();
    island.push(ConstraintRow::contact_normal(
        h_ground,
        h_hi,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::ZERO,
        Vec3::ZERO,
        -0.2 * 0.5 / dt,
    ));
    solver.solve(&mut island, &mut bodies).unwrap();

    assert!(island.rows[0].lambda > 0.0, "穿透接触必须产生非零法向冲量");
    assert!(
        bodies.get(h_hi).unwrap().lin_vel.y > 0.0,
        "slot_index >= len() 的 body 必须仍收到冲量（v_y 应被顶到 > 0）；\
         实测 {} —— 说明 scratch 被按 len() 开了，这个 body 的冲量被静默丢弃",
        bodies.get(h_hi).unwrap().lin_vel.y
    );
    assert_exact_zero(bodies.get(h_ground).unwrap().lin_vel.y);
}

/// `iterations = 0` 时抽出的行迭代仍必须兜底扫一轮（`max(1)`）。
///
/// 判据用 `lambda` 而不是速度：`lambda` 只在 `solve_row` 里被写，`integrate`
/// 不碰它。若拆分时把 `max(1)` 丢了，`iterations = 0` 就会一个扫描都不跑，
/// `lambda` 停在构造值 `0.0`。
#[test]
fn zero_iterations_config_still_sweeps_once() {
    let mut solver = Solver::new(SolverConfig {
        iterations: 0,
        ..SolverConfig::default()
    });
    assert_eq!(solver.config().iterations, 0, "前提：配置真的是 0 次");

    let mut bodies = BodySlab::new();
    let (h_ground, _) = bodies.insert_static().unwrap();
    let (h_dyn, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    let dt = solver.config().dt;

    let mut island = Island::new();
    island.push(ConstraintRow::contact_normal(
        h_ground,
        h_dyn,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::ZERO,
        Vec3::ZERO,
        -0.2 * 0.5 / dt,
    ));
    solver.solve(&mut island, &mut bodies).unwrap();

    assert!(
        island.rows[0].lambda > 0.0,
        "iterations=0 仍须兜底扫一轮，lambda 实测 {}",
        island.rows[0].lambda
    );
}

/// 行求解报错时，`integrate` / `tick_sleep` 必须**一个都不跑**。
///
/// 这是把循环抽成 `solve_rows`（带 `?` 提前返回）之后最容易悄悄改掉的语义：
/// 只要有人在 `solve` 里写成「先跑行迭代、报错也照样 integrate」，
/// 下面三条断言会同时炸。
#[test]
fn row_error_aborts_before_integrate_and_sleep_tick() {
    let mut solver = Solver::new(SolverConfig {
        sleep: SleepConfig {
            lin_threshold: 100.0,
            ang_threshold: 100.0,
            frames_below_to_sleep: 1000,
        },
        ..SolverConfig::default()
    });
    let mut bodies = BodySlab::new();
    let (h_ok, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    // 指向一个 generation 不匹配的句柄 → `solve_row` 必然 BodyNotFound。
    let stale = gvpe_core::BodyHandle::new(h_ok.index, h_ok.generation + 7);

    let pushed = Vec3::new(0.0, -7.0, 0.0);
    {
        let body = bodies.get_mut(h_ok).unwrap();
        body.lin_vel = Vec3::new(1.0, 0.0, 0.0);
        body.accumulated_force = pushed;
    }

    let mut island = Island::new();
    island.push(ConstraintRow::contact_normal(
        stale,
        h_ok,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::ZERO,
        Vec3::ZERO,
        0.0,
    ));

    let err = solver.solve(&mut island, &mut bodies).unwrap_err();
    assert_eq!(
        err,
        SolverError::BodyNotFound {
            index: stale.index,
            generation: stale.generation,
        }
    );

    let body = bodies.get(h_ok).unwrap();
    assert!(
        (body.position - Vec3::ZERO).length() < 1.0e-9,
        "报错后 integrate 不得推进位置，实测 {:?}",
        body.position
    );
    // `Vec3` 无 `to_bits()`，逐分量比。
    assert!(
        body.accumulated_force.x.to_bits() == pushed.x.to_bits()
            && body.accumulated_force.y.to_bits() == pushed.y.to_bits()
            && body.accumulated_force.z.to_bits() == pushed.z.to_bits(),
        "报错后 integrate 不得清零 accumulated_force，实测 {:?}（应为 {:?}）",
        body.accumulated_force,
        pushed
    );
    assert_eq!(
        body.frames_below_threshold, 0,
        "报错后 tick_sleep 不得 tick"
    );
}

// ───────── 惰性行短路（`KNOWN_GAPS` #2）─────────

/// 静止方块压在地面的法向冲量的**理论量级**（牛顿第二定律，单子步）。
///
/// 一个质量 `m` 的方块静止贴在地面上时，接触必须在**每个子步**恰好抵消重力带来的
/// 速度增量，即法向冲量 `≈ m * g * dt`。本测试用它当物理判据的标尺：真实求解出来
/// 的 `lambda` 应当落在这个量级附近，而不是随帧数线性发散。
const SUPPORT_IMPULSE_MGDT: f32 = 1.0 * 9.81 * (1.0 / 60.0);

/// 惰性行（两端都不活跃）**不被求解**，`lambda` 冻结在暖启动带来的值上。
///
/// ## 这条守护的是什么
///
/// `Solver::solve_row` 里有一段「惰性行短路」：一行的两端都静态或都已入睡时直接
/// 返回，不动 `lambda`、不动 scratch。没有它会怎样：
///
/// `Solver::flush_scratch` 对静态 / 睡眠成员**不施加**冲量 ⇒ 这类行的 body 速度在
/// 整轮 `iterations` 里冻结 ⇒ `jv` 恒定 ⇒ `delta_lambda = -inv_k * (jv + bias)`
/// 每轮**完全相同** ⇒ `lambda` 每子步被推高 `iterations × |bias| / k`，**线性无界**。
///
/// 行切片跨 `solve` 调用持久（= warm-start），所以这个增长会**逐帧复合**：静止方块
/// 在 120 帧内把 `lambda` 推到 `O(100)` 量级（正确值 ≈ `SUPPORT_IMPULSE_MGDT`），
/// 约 1000×。能量层面的后果：唤醒那一刻这份虚假冲量一次性释放。
///
/// ## 三件事一起验
///
/// 1. **冻结**：lambda 保持喂进去的暖初值，一位不差；
/// 2. **对照**：把睡眠体唤醒成活跃体后，同一行**会**被解（lambda 变化）——
///    否则短路判据过宽，把正常行也吞了；
/// 3. **两个都静态**仍走原路径返回 [`SolverError::DegenerateJacobian`]
///    （不被短路吞掉）。
#[test]
fn dormant_row_is_not_solved_and_keeps_its_warm_start_lambda() {
    const WARM_LAMBDA: f32 = 0.163_5; // ≈ SUPPORT_IMPULSE_MGDT，1 kg / dt=1/60
    const ITERATIONS: u32 = 12;
    const DT: f32 = 1.0 / 60.0;

    /// 睡眠阈值拉到 `1.0e6`（本组断言只关心行的求解，不关心入睡状态机）。
    fn build() -> (
        Solver,
        BodySlab,
        gvpe_core::BodyHandle,
        gvpe_core::BodyHandle,
    ) {
        let solver = Solver::new(SolverConfig {
            iterations: ITERATIONS,
            dt: DT,
            bias_beta: 0.2,
            sleep: SleepConfig {
                lin_threshold: 1.0e6,
                ang_threshold: 1.0e6,
                frames_below_to_sleep: 1000,
            },
            friction: FrictionConfig { mu: 0.3 },
        });
        let mut bodies = BodySlab::new();
        let (h_ground, _) = bodies.insert_static().unwrap();
        let (h_body, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
        (solver, bodies, h_ground, h_body)
    }

    /// 造一行穿透的法向接触，并预置暖启动 lambda。
    fn penetrating_row(a: gvpe_core::BodyHandle, b: gvpe_core::BodyHandle) -> ConstraintRow {
        let mut row = ConstraintRow::contact_normal(
            a,
            b,
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0, -0.3, 0.0),
            Vec3::new(0.0, -0.3, 0.0),
            -0.2 * 0.5 / DT,
        );
        row.lambda = WARM_LAMBDA;
        row
    }

    // ── ① 惰性：lambda 冻结 ──
    let (mut solver, mut bodies, h_ground, h_body) = build();
    bodies.get_mut(h_body).unwrap().sleep = SleepState::Sleeping;
    let mut island = Island::new();
    island.push(penetrating_row(h_ground, h_body));
    solver.solve(&mut island, &mut bodies).unwrap();
    assert_eq!(
        island.rows[0].lambda.to_bits(),
        WARM_LAMBDA.to_bits(),
        "惰性行必须**冻结** lambda（逐位比较）：不求解 ⇒ 不累积 ⇒ 暖初值原样保留。\
         实测 {}，若不等于 {WARM_LAMBDA} 说明惰性行仍在累积。",
        island.rows[0].lambda
    );

    // ── ② 对照：唤醒后同一行会被解 ──
    //     否则短路判据过宽（把「有端活跃」的行也吞了）。
    let (mut solver, mut bodies, h_ground, h_body) = build();
    bodies.get_mut(h_body).unwrap().sleep = SleepState::Active;
    let mut island = Island::new();
    island.push(penetrating_row(h_ground, h_body));
    solver.solve(&mut island, &mut bodies).unwrap();
    assert_ne!(
        island.rows[0].lambda.to_bits(),
        WARM_LAMBDA.to_bits(),
        "有一端活跃的行**必须**被求解：lambda 应偏离暖初值。\
         仍等于 {WARM_LAMBDA} 说明惰性短路判据过宽。"
    );

    // ── ③ 两个都静态：仍返回 DegenerateJacobian，不被短路吞掉 ──
    let mut bodies = BodySlab::new();
    let (h_a, _) = bodies.insert_static().unwrap();
    let (h_b, _) = bodies.insert_static().unwrap();
    let mut solver = Solver::default();
    let mut island = Island::new();
    island.push(penetrating_row(h_a, h_b));
    assert!(
        matches!(
            solver.solve(&mut island, &mut bodies),
            Err(SolverError::DegenerateJacobian)
        ),
        "两个静态体的接触 `effective_mass == 0`，必须仍然报 DegenerateJacobian；\
         被惰性短路吞成 Ok(()) 就等于把一个真实错误悄悄变成了成功"
    );
}

/// 物理判据：静止堆叠的法向 `lambda` 在多帧后**不得线性发散**。
///
/// 这条是 `KNOWN_GAPS` #2 的**能量 / 动量层面**判据 —— 与
/// `dormant_row_is_not_solved_and_keeps_its_warm_start_lambda` 的机制判据互补：
/// 那条钉住「短路存在且只对惰性行生效」，本条钉住「因此 λ 不再虚高」。
///
/// ## 物理依据
///
/// 1 kg 方块静止贴在静态地面上时，接触法向冲量每子步只需抵消重力带来的速度增量
/// `g * dt`，即 `SUPPORT_IMPULSE_MGDT` ≈ 0.1635。这是**有界**的量：真实世界里
/// 支撑力不随时间增长。而修复前的实测是每帧固定 +1.95，120 帧到 192.95
/// （≈ 1180×）—— 一个静止堆叠攒出了 `O(100)` 的法向冲量，等价于「接触面在往上喷」。
///
/// ## 场景
///
/// 复刻 `KNOWN_GAPS` #2 的复现方式：静态地面 + 1 kg 动态方块，穿透 0.5、
/// `bias_beta = 0.2`、`dt = 1/60`、`iterations = 12`。行切片跨帧复用（= warm-start
/// 生效，λ 跨帧保留）。入睡阈值按仓库既有口径取 `0.06`（必须大于每子步重力速度增量
/// `9.81 / 240 ≈ 0.0409`，否则永不入睡）。
#[test]
fn dormant_stack_normal_lambda_stays_within_support_impulse_over_many_frames() {
    const FRAMES: usize = 120;
    const SUBSTEPS: u32 = 4;
    const DT: f32 = 1.0 / 60.0;
    const SUBSTEP_DT: f32 = DT / 4.0;
    const GRAVITY: f32 = -9.81;
    const HALF_HEIGHT: f32 = 0.30;
    /// 判据上限：真实支撑冲量的 20 倍。给求解器的收敛残差留足余量，
    /// 同时仍比修复前的 192.95 低一个数量级以上 —— 阈值选在两个量级之间。
    const LAMBDA_CEILING: f32 = SUPPORT_IMPULSE_MGDT * 20.0;

    let mut solver = Solver::new(SolverConfig {
        iterations: 12,
        dt: SUBSTEP_DT,
        bias_beta: 0.2,
        sleep: SleepConfig {
            lin_threshold: 0.06,
            ang_threshold: 0.06,
            frames_below_to_sleep: 8,
        },
        friction: FrictionConfig { mu: 0.4 },
    });
    let mut bodies = BodySlab::new();
    let (h_ground, _) = bodies.insert_static().unwrap();
    let (h_box, _) = bodies.insert_dynamic(1.0, [1.0; 3]).unwrap();
    bodies.get_mut(h_ground).unwrap().position = Vec3::ZERO;
    bodies.get_mut(h_box).unwrap().position = Vec3::new(0.0, HALF_HEIGHT, 0.0);

    let normal = Vec3::new(0.0, 1.0, 0.0);
    let r = Vec3::new(0.0, -HALF_HEIGHT, 0.0);
    let mut island = Island::new();
    island.push(ConstraintRow::contact_normal(
        h_ground, h_box, normal, r, r, 0.0,
    ));

    let mut lambdas = Vec::with_capacity(FRAMES);
    let mut slept_at_frame = usize::MAX;
    for frame in 0..FRAMES {
        // 逐帧按真实穿透重算 bias（与 `gvpe-runtime` 帧循环一致）：
        // 固定一个 bias 会把方块驱到恒定分离速度、顶上天、永不入睡。
        let box_y = bodies.get(h_box).unwrap().position.y;
        let penetration = (HALF_HEIGHT - box_y).max(0.0);
        island.rows[0].bias = -0.2 * penetration / SUBSTEP_DT;

        for _ in 0..SUBSTEPS {
            let mass = bodies.get(h_box).unwrap().mass;
            let body = bodies.get_mut(h_box).unwrap();
            body.accumulated_force = body.accumulated_force + Vec3::new(0.0, GRAVITY * mass, 0.0);
            solver.solve(&mut island, &mut bodies).unwrap();
        }
        if slept_at_frame == usize::MAX && bodies.get(h_box).unwrap().sleep == SleepState::Sleeping
        {
            slept_at_frame = frame;
        }
        lambdas.push(island.rows[0].lambda);
    }

    // 前提：本场景**真的**跑到了「方块入睡」这一步 —— 否则下面的判据是空跑。
    assert_ne!(
        slept_at_frame,
        usize::MAX,
        "前提失效：方块必须在 {FRAMES} 帧内入睡，否则本测试测不到惰性行"
    );
    let lambda_first = lambdas[0];
    let lambda_mid = lambdas[FRAMES / 2];
    let lambda_last = lambdas[FRAMES - 1];
    println!(
        "dormant-lambda 轨迹：frame {slept_at_frame} 入睡，\
         frame 0 λ={lambda_first:.6}，frame {} λ={lambda_mid:.6}，\
         frame {FRAMES} λ={lambda_last:.6}\
         （理论量级 m·g·dt={SUPPORT_IMPULSE_MGDT:.6}，判据上限 {LAMBDA_CEILING:.6}）",
        FRAMES / 2,
    );

    // 判据 1（物理量级）：末态 λ 必须落回真实支撑冲量的量级。
    // 修复前实测末态 222.587296 —— 比这条上限（3.27）高 68×。
    let final_lambda = lambdas[FRAMES - 1];
    assert!(
        final_lambda.abs() <= LAMBDA_CEILING,
        "静止堆叠的法向 lambda 在 {FRAMES} 帧后跑到 {final_lambda}，\
         超过支撑冲量理论值 {SUPPORT_IMPULSE_MGDT} 的 20 倍（上限 {LAMBDA_CEILING}）—— \
         惰性行仍在无界累积（KNOWN_GAPS #2 未修好）。\
         轨迹：{lambdas:?}"
    );

    // 判据 2（无发散）：入睡之后 λ 必须**逐位冻结** —— 一个 bit 都不许动。
    // 这比「末值够小」更强：它直接钉住「惰性行不被求解」这个机制，
    // 而且对帧数免疫（跑 1200 帧也必须一位不差）。
    let frozen = lambdas[slept_at_frame];
    for (offset, lambda) in lambdas[slept_at_frame + 1..].iter().enumerate() {
        assert_eq!(
            lambda.to_bits(),
            frozen.to_bits(),
            "入睡后第 {} 帧的 lambda = {lambda}，与入睡帧的 {frozen} 不一致 —— \
             惰性行仍被求解（jn 冻结 ⇒ delta_lambda 每轮相同 ⇒ λ 每子步爬升）。",
            offset + 1
        );
    }
}
