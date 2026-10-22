//! **已知缺口（`known_gap`）characterization**：`gvpe-solver` 的惯量世界系处理。
//!
//! # 本文件钉住什么
//!
//! 对应 `gvpe-runtime` 的 `KNOWN_GAPS` #6「惯量张量仅对角」（**开放**，
//! 登记于 `crates/gvpe-runtime/src/lib.rs:50`）。本文件在 `gvpe-solver` 侧
//! 把该缺口的**当前真实行为**钉成可执行断言（characterization，不是愿望）。
//!
//! # 判决（代码 + git 历史实证）
//!
//! **结论：`gvpe-solver` 里根本不存在「局部惯量 → 世界系」的变换，
//! 因此也谈不上「把 `R` 当成 `R⁻¹`」——没有 `R` 可当。**
//!
//! - 惯量进入求解器的唯一通道是 `RigidBody::inv_inertia_diag: [f32; 3]`
//!   （`crates/gvpe-solver/src/body.rs:42`），构造时逐分量取倒数
//!   （`body.rs:66-82`），**此后全程按「世界轴对角」原样使用**：
//!   - `effective_mass` 的角项：`crates/gvpe-solver/src/solver.rs:709-722`；
//!   - 冲量刷入角速度：`solver.rs:362-368`；
//!   - 积分阶段角冲量与力矩：`solver.rs:634-639` / `solver.rs:643-650`。
//! - `RigidBody::rotation` 在**求解路径上完全不被读取**。全 crate 里唯一用到
//!   旋转的地方是 `body.rs:138-140` 的 `world_to_local_vec`，而它**不在**求解
//!   路径上。
//! - git 历史：`git log -S 'to_mat3' -- crates/gvpe-solver` **零命中**；
//!   `rotate_vec3` / `conjugate` / `Mat3` 仅在 `a31f482`（v0.3 求解器首版）
//!   出现过一次，且至今只剩上面那个 `world_to_local_vec`。角项表达式
//!   `a_ang_term` 自 `a31f482` 起**从未被修改**（`git log -S 'a_ang_term'`）。
//!
//! # 这意味着什么（两条，都是可核对的）
//!
//! 1. **各向异性惯量 + 非零 yaw 时，求解器用的世界系有效质量是错的**，
//!    而且是**系统性地把 body 的主轴当成世界轴**（不是 `R` 与 `R⁻¹` 用反了）。
//! 2. **各向同性惯量时，求解器的假设是精确成立的**：`R · (c·Id)⁻¹ · Rᵀ = c⁻¹·Id`
//!    （因为 `R·Rᵀ = Id`）。所以对于各向同性立方体惯量，`KNOWN_GAPS` #6
//!    **解释不了**任何 yaw 依赖 —— 若在 isotropic 场景上观测到 yaw 依赖，
//!    根因必在别处（接触几何 / 窄相，见本文件最后一个测试的说明）。
//!
//! # 判读约定
//!
//! 本文件断言的是**当前实现的行为**（含已知的错误），因此它**现在就是绿的**；
//! 它是「缺口被修时必须重新审视」的哨兵，不是「期望行为」的愿望清单。
//! 文件名与本段注释均显式标注 `known_gap` / 已知缺口。

// 测试辅助函数不必是 `const`（与 `gvpe-island` 的 crate 级 allow 对齐）。
#![allow(clippy::missing_const_for_fn)]

use gvpe_math::{Mat3, Quat, Vec3};
use gvpe_solver::{BodySlab, ConstraintRow, Island, RigidBody, Solver, SolverConfig};

/// 竖直向上的接触法向。
const UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);
/// 绕世界 Z 轴的偏航角（度）。
const YAW_DEG: f32 = 30.0;
/// 偏航角（弧度）。
const YAW_RAD: f32 = YAW_DEG * (std::f32::consts::PI / 180.0);
/// 绕 Z 轴偏航 `YAW_DEG` 的四元数。
fn yaw_quat() -> Quat {
    Quat::from_axis_angle(Vec3::Z, YAW_RAD)
}

/// 用 `Mat3` 算「正确的」世界系逆惯量 `R · I⁻¹ · Rᵀ`。
///
/// **为什么逐列手算而不直接用 `Mat3::mul_mat3`**：本文件要算的是「**真值**」，
/// 若它自己依赖另一个矩阵库函数来构造真值，那个函数一旦有偏差，真值也会跟着偏
/// —— 这正是本文件在修 bug 之前踩到的坑：`gvpe-math` 的 `Mat3::mul_mat3` 曾返回
/// 乘积的**转置**（已修，回归见 `gvpe-math/tests/mat3_matrix_product.rs`）。
/// 这里只依赖 `Mat3::mul_vec3`（其「列向量」约定自洽），按列手工展开：
///
/// ```text
/// (R · D · Rᵀ) 的第 j 列 = R · (I⁻¹ ⊙ (R 的第 j 行))
/// ```
///
/// 其中 `Rᵀ` 的第 j 列就是 `R` 的第 j 行（`R` 行主序存储，`transpose()` 亦然）。
fn world_inverse_inertia(local_inertia: [f32; 3], rotation: Quat) -> Mat3 {
    let inv = [
        1.0 / local_inertia[0],
        1.0 / local_inertia[1],
        1.0 / local_inertia[2],
    ];
    let r = Mat3::from_quat(rotation);

    // `r.m[j]` 是 `R` 的第 j 行；`Rᵀ` 的第 j 列即该行。
    let row = |j: usize| -> Vec3 {
        match j {
            0 => r.m[0],
            1 => r.m[1],
            _ => r.m[2],
        }
    };
    // 第 j 列 = R · (I⁻¹ ⊙ 第 j 行)
    let col = |j: usize| -> Vec3 {
        let v = row(j);
        r.mul_vec3(Vec3::new(v.x * inv[0], v.y * inv[1], v.z * inv[2]))
    };

    let c0 = col(0);
    let c1 = col(1);
    let c2 = col(2);
    Mat3::new(
        c0.x, c1.x, c2.x, //
        c0.y, c1.y, c2.y, //
        c0.z, c1.z, c2.z, //
    )
}

/// 各向异性局部惯量 `[Ixx, Iyy, Izz]`（主轴 = 局部轴）。
const ANISO_INERTIA: [f32; 3] = [1.0, 4.0, 2.0];
/// 各向同性惯量（单位立方体，mass = 1 ⇒ `I = 1/6` 每轴）。
const ISO_INERTIA: [f32; 3] = [1.0 / 6.0, 1.0 / 6.0, 1.0 / 6.0];
/// 数值比较容差（`f32` 有效位约 7 位，1e-5 足够分辨本文件关心的量级差）。
const EPS: f32 = 1e-5;

/// 造一个动态 body（惯量给定，旋转可选）。
fn dyn_body(mass: f32, inertia: [f32; 3], rotation: Quat) -> RigidBody {
    let mut body = RigidBody::new_dynamic(gvpe_core::BodyHandle::new(0, 0), 0, mass, inertia);
    body.rotation = rotation;
    body
}

/// 造一个静态 body。
fn static_body() -> RigidBody {
    RigidBody::new_static(gvpe_core::BodyHandle::new(1, 0), 1)
}

/// 角雅可比 `J_ang = r × n`（与 `ConstraintRow::contact_normal` 同一约定：
/// body B 侧是 `r_b × normal`）。
fn angular_jacobian(r: Vec3, n: Vec3) -> Vec3 {
    r.cross(n)
}

/// 标量 `vᵀ · M · v`。
fn quad_form(m: Mat3, v: Vec3) -> f32 {
    v.dot(m.mul_vec3(v))
}

/// `Vec3` 的逐分量位模式。
///
/// **为什么需要它**：`gvpe-math` **没有** `Vec3::to_bits`（实测：`crates/gvpe-math/src/`
/// 全库无 `fn to_bits` 定义，只有 `f32::to_bits` 这个原语）。要逐位比较两个
/// `Vec3`，只能自己把三个分量各自的 `f32::to_bits()` 收集起来。
fn vec3_bits(v: Vec3) -> (u32, u32, u32) {
    (v.x.to_bits(), v.y.to_bits(), v.z.to_bits())
}

#[test]
fn world_to_local_vec_uses_the_transpose_not_the_rotation() {
    // 唯一的「R vs R⁻¹」语义点在 `RigidBody::world_to_local_vec`
    // （`crates/gvpe-solver/src/body.rs:138-140`）：它用
    // `rotation.conjugate().rotate_vec3(w)`，即 `Rᵀ · w` —— **正确的**世界→局部。
    //
    // 对 yaw 30°（绕 Z）：`Rᵀ · (1,0,0) = (cos30, -sin30, 0)`；
    // 若误用 `R`（= 误当成 `R⁻¹`）会得到 `(cos30, +sin30, 0)`。两者 y 分量反号，
    // 因此本断言能真正区分「转置」与「没转置」。
    let body = dyn_body(1.0, ANISO_INERTIA, yaw_quat());
    let local = body.world_to_local_vec(Vec3::new(1.0, 0.0, 0.0));

    assert!(
        (local.x - 0.866_025_4).abs() < EPS,
        "x 分量应为 cos30 = 0.8660254，实测 {}",
        local.x
    );
    assert!(
        (local.y + 0.5).abs() < EPS,
        "y 分量应为 -sin30 = -0.5（用转置 Rᵀ）；实测 {} —— 若为 +0.5 说明用了 R 而非 Rᵀ",
        local.y
    );
    assert!(
        local.z.abs() < EPS,
        "绕 Z 旋转不改变 z 分量，实测 {}",
        local.z
    );
}

#[test]
fn world_to_local_vec_inverts_the_rotation_matrix() {
    // 往返一致性：`world_to_local_vec(R · v) == v`。
    // 这条比上一条更强：它对任意 `v` 成立，而不是只在一个方向上试探。
    let body = dyn_body(1.0, ANISO_INERTIA, yaw_quat());
    for v in [
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(0.3, -0.7, 0.11),
    ] {
        let world = yaw_quat().rotate_vec3(v);
        let back = body.world_to_local_vec(world);
        assert!(
            (back - v).length_squared() < EPS * EPS,
            "往返必须回到原向量：期望 {v:?}，实测 {back:?}"
        );
    }
}

#[test]
fn rotation_integration_uses_world_frame_angular_velocity() {
    // `Solver::integrate`（`crates/gvpe-solver/src/solver.rs:655-668`）用
    // `dq = omega_quat.mul(body.rotation)` = `ω ⊗ q`（**左乘**）⇒ 世界系角速度。
    // 若误写成 `q ⊗ ω`（右乘），角速度就被当成 body 局部系 —— 那是真正的
    // 「R 用反了」。本测试用「初始 yaw 90° + 世界 X 轴角速度」把两者区分开：
    // 左乘 ⇒ 增量旋转轴 = 世界 X；右乘 ⇒ 增量旋转轴 = body 局部 X = 世界 Y。
    let dt = 0.1_f32;
    let omega = Vec3::new(1.0, 0.0, 0.0);
    let q0 = Quat::from_axis_angle(Vec3::Z, std::f32::consts::FRAC_PI_2);

    // 复刻 `Solver::integrate` 的积分式（`solver.rs:655-668`）。
    let omega_quat = Quat::new(
        omega.x * 0.5 * dt,
        omega.y * 0.5 * dt,
        omega.z * 0.5 * dt,
        0.0,
    );
    let dq = omega_quat.mul(q0);
    let q1 = Quat::new(q0.x + dq.x, q0.y + dq.y, q0.z + dq.z, q0.w + dq.w).normalize();

    // 世界系增量：`dq_world = q1 · q0⁻¹`。
    let dq_world = q1.mul(q0.conjugate());
    // body 局部系增量：`dq_body = q0⁻¹ · q1`。
    //
    // **符号（这里踩过一个坑）**：body 的 yaw 是 **+90°**（绕 Z 逆时针），即 body 的
    // Y 轴指向**世界 -X**。所以「绕世界 X 轴转」这件事，在 **body 局部系**里绕的是
    // **-Y** 轴 —— `dq_body.y` 必须是**负**的（约 -0.5·ω·dt = -0.05）。
    //
    // 反过来说：如果实现是右乘（把 ω 当成 body 局部系角速度），那么增量会绕
    // **body 的 +X**（= 世界 +Y）轴，`dq_body.x` 会是 +0.05 量级且 `dq_body.y ≈ 0`。
    // 两者的符号完全相反，所以下面这条断言足以区分「左乘（世界系角速度）」与
    // 「右乘（body 局部系角速度）」。
    let dq_body = q0.conjugate().mul(q1);

    assert!(
        dq_world.x > 0.04,
        "世界系增量绕轴的 x 分量应约为 0.5·ω·dt = 0.05，实测 {}",
        dq_world.x
    );
    assert!(
        dq_world.y.abs() < 0.01,
        "世界系增量不该有 y 分量（左乘 ⇒ 绕世界 X）；实测 {} —— \
         若显著非零说明用的是右乘（body 局部系角速度）",
        dq_world.y
    );
    assert!(
        dq_body.y < -0.04,
        "body 局部系增量应绕 body 的 -Y（yaw +90° 时 body +Y = 世界 -X）；\
         实测 y = {}，应为负（约 -0.05）",
        dq_body.y
    );
    assert!(
        dq_body.x.abs() < 0.01,
        "body 局部系增量不该有 x 分量（右乘才会绕 body +X）；实测 x = {}",
        dq_body.x
    );
}

#[test]
fn solver_inertia_path_ignores_body_rotation_entirely() {
    // **characterization（已知缺口）**：求解路径对 `rotation` **完全不敏感**。
    //
    // 断言的是**当前真实行为**：同一个 body，除 `rotation` 外逐位相同，
    // 在同样的约束行下，`effective_mass` 与整帧 `solve` 的结果**逐位相同**。
    // 若将来真的实现了 `R · I⁻¹ · Rᵀ`，本测试会失败 —— 那正是需要重新审视
    // 本文件判决的时刻。
    let ground = static_body();
    let a = dyn_body(2.0, ANISO_INERTIA, Quat::IDENTITY);
    let b = dyn_body(2.0, ANISO_INERTIA, yaw_quat());

    let r = Vec3::new(0.3, 0.1, 0.2);
    let n = Vec3::new(0.6, 0.8, 0.0);
    let row = ConstraintRow::contact_normal(
        gvpe_core::BodyHandle::new(1, 0),
        gvpe_core::BodyHandle::new(0, 0),
        n,
        Vec3::ZERO,
        r,
        0.0,
    );

    let k_a = gvpe_solver::effective_mass(row.jacobian, &ground, &a);
    let k_b = gvpe_solver::effective_mass(row.jacobian, &ground, &b);
    assert_eq!(
        k_a.to_bits(),
        k_b.to_bits(),
        "known_gap：求解器的 effective_mass 逐位不读 rotation（实测 {k_a} vs {k_b}）"
    );
}

#[test]
fn solve_results_are_bit_identical_regardless_of_body_rotation() {
    // **characterization（已知缺口）**：整帧 `solve` 的结果同样与 `rotation`
    // 无关（速度 / 位置逐位相同）；只有被积分的旋转四元数本身会不同 ——
    // 这说明本测试不是空跑（body 的姿态确实被积分了）。
    let dt = 1.0 / 60.0;
    let cfg = SolverConfig {
        iterations: 10,
        dt,
        bias_beta: 0.2,
        ..SolverConfig::default()
    };

    let run = |rotation: Quat| -> (Vec3, Vec3, Vec3, Quat) {
        let mut bodies = BodySlab::new();
        let (h_ground, _) = bodies.insert_static().unwrap();
        let (h_box, _) = bodies.insert_dynamic(2.0, ANISO_INERTIA).unwrap();
        bodies.get_mut(h_box).unwrap().rotation = rotation;
        bodies.get_mut(h_box).unwrap().lin_vel = Vec3::new(0.0, -1.0, 0.0);

        let mut island = Island::new();
        island.push(ConstraintRow::contact_normal(
            h_ground,
            h_box,
            UP,
            Vec3::ZERO,
            Vec3::new(0.3, 0.1, 0.2),
            0.0,
        ));

        let mut solver = Solver::new(cfg);
        solver.solve(&mut island, &mut bodies).unwrap();
        let body = bodies.get(h_box).unwrap();
        (body.lin_vel, body.ang_vel, body.position, body.rotation)
    };

    let flat = run(Quat::IDENTITY);
    let yawed = run(yaw_quat());

    assert_eq!(
        vec3_bits(flat.0),
        vec3_bits(yawed.0),
        "known_gap：线速度与 yaw 无关（实测 {:?} vs {:?}）",
        flat.0,
        yawed.0
    );
    assert_eq!(
        vec3_bits(flat.1),
        vec3_bits(yawed.1),
        "known_gap：角速度与 yaw 无关（实测 {:?} vs {:?}）",
        flat.1,
        yawed.1
    );
    assert_eq!(
        vec3_bits(flat.2),
        vec3_bits(yawed.2),
        "known_gap：位置与 yaw 无关（实测 {:?} vs {:?}）",
        flat.2,
        yawed.2
    );
    assert_ne!(
        (
            flat.3.x.to_bits(),
            flat.3.y.to_bits(),
            flat.3.z.to_bits(),
            flat.3.w.to_bits()
        ),
        (
            yawed.3.x.to_bits(),
            yawed.3.y.to_bits(),
            yawed.3.z.to_bits(),
            yawed.3.w.to_bits()
        ),
        "前提自检：姿态本身必须真的被积分（两个 rotation 不应逐位相同）"
    );
}

#[test]
fn anisotropic_yaw_drops_the_off_diagonal_world_inertia_terms() {
    // 量化「仅对角」缺口在**各向异性**惯量下的后果。
    //
    // 正确的世界系逆惯量是 `R · I⁻¹ · Rᵀ`；求解器用的是对角 `I⁻¹` 本身。
    // 对 yaw 30°、`I = [1, 4, 2]`（⇒ `I⁻¹ = [1, 0.25, 0.5]`），真值是：
    //
    // ```text
    // R·I⁻¹·Rᵀ = | 0.8125  0.32476  0 |
    //            | 0.32476 0.4375   0 |
    //            | 0       0        0.5 |
    // ```
    //
    // 非对角项 `0.32476` 被整个丢掉 ⇒ 角有效质量算错。
    let world = world_inverse_inertia(ANISO_INERTIA, yaw_quat());

    // `Mat3` 是**行主序**（`crates/gvpe-math/src/mat3.rs:17`：`pub m: [Vec3; 3]`，
    // 文档明写「3 行，每行是一个 `Vec3`（行优先存储）」），所以 `m[0]` 是**第 0 行**。
    //
    // 注意：`R · I⁻¹ · Rᵀ` 在 `I⁻¹` 对称时**对称**，故此处行列取值相同 ——
    // 即便把布局理解成列主序，这几个断言的数值也一样成立。但事实是行主序。
    let (c0, c1, c2) = (world.m[0], world.m[1], world.m[2]);
    assert!(
        (c0.x - 0.8125).abs() < EPS,
        "世界系逆惯量 (0,0) 应为 0.8125，实测 {}",
        c0.x
    );
    assert!(
        (c0.y - 0.324_759_5).abs() < EPS,
        "世界系逆惯量 (0,1) 非对角项应为 0.3247595（非零！），实测 {}",
        c0.y
    );
    assert!(
        (c1.y - 0.4375).abs() < EPS,
        "世界系逆惯量 (1,1) 应为 0.4375，实测 {}",
        c1.y
    );
    assert!(
        (c2.z - 0.5).abs() < EPS,
        "绕 Z 偏航不改变 z 轴惯量，应为 0.5，实测 {}",
        c2.z
    );

    // 角有效质量的差：求解器用的对角项 vs 真值。
    let r = Vec3::new(0.3, 0.1, 0.2);
    let n = Vec3::new(0.6, 0.8, 0.0);
    let j_ang = angular_jacobian(r, n);

    let inv_diag = Mat3::from_diagonal(Vec3::new(1.0, 0.25, 0.5));
    let solver_ang = quad_form(inv_diag, j_ang);
    let correct_ang = quad_form(world, j_ang);

    assert!(
        (solver_ang - 0.045_4).abs() < EPS,
        "求解器的角项（对角假设）应为 0.0454，实测 {solver_ang}"
    );
    assert!(
        (correct_ang - 0.030_829_24).abs() < EPS,
        "真值角项（含非对角项）应为 0.03082924，实测 {correct_ang}"
    );
    assert!(
        (solver_ang - correct_ang).abs() > 0.01,
        "两者的差必须显著（实测 {}），否则本测试测不到缺口",
        solver_ang - correct_ang
    );
}

#[test]
fn isotropic_inertia_makes_the_diagonal_assumption_exact() {
    // **交叉验证**：各向同性惯量时，`R · (c·Id)⁻¹ · Rᵀ = c⁻¹ · Id` 精确成立。
    //
    // 这条的意义在于**划定缺口的适用范围**：若在**各向同性**（例如单位立方体
    // `I = 1/6` 每轴）场景上观测到 yaw 依赖，那么 `KNOWN_GAPS` #6
    // **解释不了**它 —— 根因必在接触几何 / 窄相一侧，不在惯量路径。
    let world = world_inverse_inertia(ISO_INERTIA, yaw_quat());
    let inv_iso = 6.0_f32;

    assert!(
        (world.m[0].x - inv_iso).abs() < EPS,
        "各向同性下世界系逆惯量的对角项应仍为 6.0，实测 {}",
        world.m[0].x
    );
    assert!(
        (world.m[1].y - inv_iso).abs() < EPS,
        "各向同性下世界系逆惯量的对角项应仍为 6.0，实测 {}",
        world.m[1].y
    );
    assert!(
        (world.m[0].y).abs() < EPS,
        "各向同性下非对角项必须为 0（实测 {}）—— 这正是 #6 解释不了 yaw 依赖的原因",
        world.m[0].y
    );
    assert!(
        (world.m[2].z - inv_iso).abs() < EPS,
        "z 轴同理，实测 {}",
        world.m[2].z
    );
}

#[test]
fn yaw_dependence_enters_through_the_contact_jacobian_not_the_inertia() {
    // 单变量对照：**同一个 body、同一份惯量**，只把「接触臂」按 yaw 30° 旋转
    // —— 这正是窄相为一个偏航过的盒子算接触点时会做的事（接触点从体心出发，
    // 在局部系是 `(0, -0.5, 0)`，转到世界系后带上了 x 分量）。
    //
    // 结果：角雅可比从 0 变成 `(0, 0, 0.25)`，角有效质量项从 0 变成
    // `0.0625 · I⁻¹_zz`。**yaw 依赖就是这么进来的 —— 走雅可比，不走惯量。**
    let r_local = Vec3::new(0.0, -0.5, 0.0);
    let r_world_yawed = yaw_quat().rotate_vec3(r_local);

    assert!(
        (r_world_yawed.x - 0.25).abs() < EPS,
        "偏航 30° 后接触臂的 x 分量应为 0.25，实测 {}",
        r_world_yawed.x
    );
    assert!(
        (r_world_yawed.y + 0.433_012_7).abs() < EPS,
        "偏航 30° 后接触臂的 y 分量应为 -0.4330127，实测 {}",
        r_world_yawed.y
    );

    let j_flat = angular_jacobian(r_local, UP);
    let j_yawed = angular_jacobian(r_world_yawed, UP);
    assert!(
        j_flat.length_squared() < EPS * EPS,
        "未偏航时竖直接触的角雅可比应为 0，实测 {j_flat:?}"
    );
    assert!(
        (j_yawed.z - 0.25).abs() < EPS,
        "偏航 30° 后角雅可比的 z 分量应为 0.25，实测 {j_yawed:?}"
    );

    // 有效质量（mass = 1 的动态体 + 静态地面）：1/m + 角项。
    let k_flat = 1.0 + quad_form(Mat3::from_diagonal(Vec3::new(1.0, 0.25, 0.5)), j_flat);
    let k_yawed = 1.0 + quad_form(Mat3::from_diagonal(Vec3::new(1.0, 0.25, 0.5)), j_yawed);
    assert!(
        (k_flat - 1.0).abs() < EPS,
        "未偏航时有效质量应为 1.0（无线性角贡献），实测 {k_flat}"
    );
    assert!(
        (k_yawed - 1.031_25).abs() < EPS,
        "偏航 30° 后有效质量应为 1.03125（= 1 + 0.0625·0.5），实测 {k_yawed}"
    );
}
