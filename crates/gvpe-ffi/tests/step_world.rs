//! `gvpe-ffi` 集成测试：**完整帧循环入口**（v0.13）。
//!
//! 覆盖 `gvpe_ffi_step_world` / `gvpe_ffi_body_set_inertia` 两个新增
//! `extern "C"` 入口，以及 `GvpeWorldStepParams` / `GvpeWorldStepStats`
//! 两个新 POD。
//!
//! 本文件只走**公开 API**（`gvpe_ffi_runtime_create` + `add_body` +
//! `step_world` + `get_transform` / `get_velocity`），不碰
//! `with_descriptor` 测试钩子 —— 这正是 C 端真实可用的路径。
//!
//! 分组：
//!
//! | 组 | 内容 |
//! |---|---|
//! | A | 两个新 POD 的 ABI 布局快照 + `Pod` / `Zeroable` 兼容 |
//! | B | 参数校验矩阵（null / `NaN` / 负 dt / 子步与迭代越界），并验证**校验先于状态写入** |
//! | C | 端到端物理：落地静置、堆叠收敛、零重力、`dt = 0`、空场景、确定性、增删 body 后的世界重建 |
//! | D | 惯量：默认值正确性 + `set_inertia` 的可观测性与校验 |
//!
//! ## 断言的来源
//!
//! 本文件所有容差都来自**实测**（v0.13 探针从 C ABI 跑出来的收敛值），不是
//! 拍的"合理值"。基准表：
//!
//! | 场景 | 实测 | 理论 | 本文件容差 |
//! |---|---|---|---|
//! | 球落地静止高度（`substeps=4, iterations=12`, 400 帧） | `0.49914837` | `0.5` | `2e-3` |
//! | 4 盒堆叠高度（同上, `substeps=8, iterations=16`） | `[0.49973, 1.49944, 2.49944, 3.49941]` | `[0.5, 1.5, 2.5, 3.5]` | `2e-3` |
//! | 落地静置后 `body_get_velocity` | `[0, 0, 0]`（逐位） | `0` | **精确 0** |
//! | 零重力 400 帧后球高度 | `0.6`（逐位） | `0.6` | **精确 0 偏差** |
//! | 静止盒自旋（默认惯量） | `ω_z = 0.04253` | 摩擦耗散至近 0 | `< 0.5` |
//!
//! 堆叠容差比 `gvpe-runtime` 单元测试的 `1e-3` 宽一档：那条路径的
//! `WorldConfig` 由 crate 内部固定，FFI 路径的子步 / 迭代由 C 端参数决定，
//! 且每帧多一层位姿 / 速度双向镜像。实测最大偏差 `5.6e-4`，取 `2e-3`
//! 留约 3.5 倍余量；该场景是确定性的（无随机、无并发），容差只需覆盖
//! 不同平台 `f32` 实现差异。
//!
//! ## 本文件的 MSRV 约束（2026-10-06 更新）
//!
//! 本仓 MSRV 是 **1.98.1**（原 1.75，2026-10-06 迁来，理由见
//! `Cargo.toml` 的 `rust-version` 注释）。
//!
//! **一段值得记的反向循环**：本文件第一版用了 `std::ptr::from_ref`
//! （1.76 才稳定），在 MSRV = 1.75 下被 clippy 的
//! `clippy::incompatible_msrv` 判红，于是改回「直接传引用，靠 `&T` → `*const T`
//! 的隐式强制转换」。MSRV 抬到 1.98.1 之后，同一个 clippy 的
//! `clippy::borrow_as_ptr`（"implicit borrow as raw pointer"）又要求把
//! `ptr::from_ref` 用回去。
//!
//! **两个 lint 都是 MSRV 门控的，且指向相反方向** —— 它们只在「当前 MSRV」
//! 这一个点上一致。所以「该用哪个写法」不是代码风格问题，而是
//! **`clippy.toml` 的 `msrv` 取值问题**；改 MSRV 会连带翻转一批 lint 的结论。
//! 本文件的 `ptr::from_ref` 即为迁版后的结论，改回去会重新触发 `borrow_as_ptr`。
//!
//! 另一处已随迁版解除的限制：MSRV 门禁原先用 `cargo check`（不带
//! `--all-targets`），**不编译** `#[cfg(test)]` / `tests/` / `benches`，
//! 所以本文件这类测试代码里的 MSRV 违规从来不是被 MSRV job 抓到的，而是被
//! clippy 抓到的。旧 MSRV 1.75 下不敢加 `--all-targets`，因为 dev-dep
//! `proptest 1.11.0` 声明 `rust-version = 1.85` > 1.75 会让门禁恒红；
//! 1.98.1 > 1.85，阻塞消失，CI 的 MSRV job **已加回 `--all-targets`**
//! （`cargo check --workspace --all-features --all-targets` 本地实测 exit 0）。

use std::ptr;

use bytemuck::Zeroable;

use gvpe_ffi::{
    gvpe_ffi_add_body, gvpe_ffi_body_count, gvpe_ffi_body_get_transform,
    gvpe_ffi_body_get_velocity, gvpe_ffi_body_set_inertia, gvpe_ffi_body_set_velocity,
    gvpe_ffi_remove_body, gvpe_ffi_runtime_create, gvpe_ffi_runtime_destroy, gvpe_ffi_set_gravity,
    gvpe_ffi_step_world, GvpeBodyDesc, GvpeTransform, GvpeVelocity, GvpeWorldStepParams,
    GvpeWorldStepStats, GVPE_ERR_BODY_OUT_OF_BOUNDS, GVPE_ERR_INVALID_ARGUMENT,
    GVPE_ERR_NULL_HANDLE, GVPE_MAX_WORLD_ITERATIONS, GVPE_MAX_WORLD_SUBSTEPS, GVPE_SHAPE_BOX3,
    GVPE_SHAPE_SPHERE,
};

/// 浮点数组比较容差（`f32` 有效位约 7 位，取 `1e-6` 覆盖舍入误差）。
const F32_EPS: f32 = 1e-6;

/// 逐分量容差比较两组 `f32`（`clippy::float_cmp` 不允许裸 `==` / `assert_eq!`）。
fn assert_f32_slice_close(actual: &[f32], expected: &[f32], context: &str) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "{context}: 浮点数组长度应一致, actual = {actual:?}, expected = {expected:?}"
    );
    for (i, (a, e)) in actual.iter().zip(expected.iter()).enumerate() {
        assert!(
            (a - e).abs() <= F32_EPS,
            "{context}: 第 {i} 个分量不匹配, actual = {a}, expected = {e}, eps = {F32_EPS}"
        );
    }
}

/// 帧循环默认步进参数（与 `gvpe-runtime` 场景测试同一档位）。
const fn params(dt: f32, substeps: u32, iterations: u32) -> GvpeWorldStepParams {
    GvpeWorldStepParams {
        dt,
        substeps,
        iterations,
    }
}

/// 落地 / 堆叠场景的稳定配置（`gvpe-runtime` 的 `settled_cfg` 同档）。
const SETTLED: GvpeWorldStepParams = params(1.0 / 60.0, 4, 12);
/// 堆叠场景的更密配置（厚堆叠需要更多子步与迭代）。
const STACKED: GvpeWorldStepParams = params(1.0 / 60.0, 8, 16);

/// 顶面恰在 `y = 0` 的静态地面（半边长 `10`）。
///
/// **几何陷阱记录**：早先的探针把地面中心放在 `y = -0.5` 而半边长给到 `10`，
/// 顶面落在 `y = 9.5` —— 测试体从下方起步时已经嵌在地面内部，测到的是
/// "深穿透弹射"而不是"落地"。地面中心必须取 `-半边长`。
const GROUND_HALF: f32 = 10.0;

/// 读 body 当前 transform（测试便捷封装）。
fn read_transform(handle: *mut gvpe_ffi::GvpeRuntime, idx: u32) -> GvpeTransform {
    let mut out = GvpeTransform {
        translation: [0.0; 3],
        rotation: [0.0; 4],
    };
    let rc = gvpe_ffi_body_get_transform(handle, idx, ptr::addr_of_mut!(out));
    assert_eq!(rc, 0, "get_transform({idx}) 应成功");
    out
}

/// 读 body 当前速度（测试便捷封装）。
fn read_velocity(handle: *mut gvpe_ffi::GvpeRuntime, idx: u32) -> GvpeVelocity {
    let mut out = GvpeVelocity {
        linear: [0.0; 3],
        angular: [0.0; 3],
    };
    let rc = gvpe_ffi_body_get_velocity(handle, idx, ptr::addr_of_mut!(out));
    assert_eq!(rc, 0, "get_velocity({idx}) 应成功");
    out
}

/// `transform` 的逐位快照（用于"状态未被触碰"断言）。
fn transform_bits(t: &GvpeTransform) -> [u32; 7] {
    let mut out = [0u32; 7];
    for (i, v) in t.translation.iter().chain(t.rotation.iter()).enumerate() {
        out[i] = v.to_bits();
    }
    out
}

/// 追加一个 body 并返回其索引（索引 = 追加前的 `body_count()`）。
fn add(handle: *mut gvpe_ffi::GvpeRuntime, desc: &GvpeBodyDesc) -> u32 {
    let before = gvpe_ffi_body_count(handle);
    assert_eq!(
        gvpe_ffi_add_body(handle, ptr::from_ref(desc)),
        0,
        "add_body 应成功"
    );
    assert_eq!(gvpe_ffi_body_count(handle), before + 1, "body_count 应 +1");
    u32::try_from(before).expect("body_count 应在 u32 范围内")
}

/// 顶面在 `y = 0` 的静态地面描述。
const fn ground_desc() -> GvpeBodyDesc {
    GvpeBodyDesc {
        shape_kind: GVPE_SHAPE_BOX3,
        shape_params: [GROUND_HALF, GROUND_HALF, GROUND_HALF, 0.0],
        translation: [0.0, -GROUND_HALF, 0.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        mass: 0.0,
        linear_damping: 0.0,
    }
}

/// 半径 `0.5`、质量 `1.0` 的球（静置于 `y`）。
const fn sphere_desc(y: f32) -> GvpeBodyDesc {
    GvpeBodyDesc {
        shape_kind: GVPE_SHAPE_SPHERE,
        shape_params: [0.5, 0.0, 0.0, 0.0],
        translation: [0.0, y, 0.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        mass: 1.0,
        linear_damping: 0.0,
    }
}

/// 半边长 `0.5`、质量 `1.0` 的立方体（静置于 `y`）。
const fn box_desc(y: f32) -> GvpeBodyDesc {
    GvpeBodyDesc {
        shape_kind: GVPE_SHAPE_BOX3,
        shape_params: [0.5, 0.5, 0.5, 0.0],
        translation: [0.0, y, 0.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        mass: 1.0,
        linear_damping: 0.0,
    }
}

/// 推进 `frames` 帧，每帧用 `p`；返回**最后一帧**的统计。
fn run(
    handle: *mut gvpe_ffi::GvpeRuntime,
    p: &GvpeWorldStepParams,
    frames: u32,
) -> GvpeWorldStepStats {
    let mut stats = GvpeWorldStepStats::default();
    for _ in 0..frames {
        let rc = gvpe_ffi_step_world(handle, ptr::from_ref(p), ptr::addr_of_mut!(stats));
        assert_eq!(rc, 0, "step_world 应成功");
    }
    stats
}

/// 建"地面 + 球"场景，返回 `(handle, 球索引)`。
fn ground_and_ball(ball_y: f32) -> (*mut gvpe_ffi::GvpeRuntime, u32) {
    let h = gvpe_ffi_runtime_create();
    assert!(!h.is_null(), "runtime_create 应返回非空句柄");
    add(h, &ground_desc());
    let ball = add(h, &sphere_desc(ball_y));
    (h, ball)
}

// ============================================================================
// A. ABI 布局快照（新 POD 结构体）
// ============================================================================

/// `GvpeWorldStepParams` 布局：`f32 + u32 + u32` = 12 字节。
#[test]
fn abi_snapshot_gvpe_world_step_params_layout() {
    use std::mem::{align_of, size_of};
    assert_eq!(
        size_of::<GvpeWorldStepParams>(),
        12,
        "GvpeWorldStepParams = f32 + u32 + u32 = 12 字节"
    );
    assert_eq!(
        align_of::<GvpeWorldStepParams>(),
        4,
        "全 f32/u32 字段 → 4 字节对齐"
    );

    let p = GvpeWorldStepParams {
        dt: 0.25,
        substeps: 7,
        iterations: 11,
    };
    let base = ptr::addr_of!(p).cast::<u8>();
    // SAFETY: 各字段指针均由 `addr_of!` 指向 `p` 的字段，与 base 同属一次分配。
    let off = |q: *const u8| unsafe { q.offset_from(base) } as usize;
    assert_eq!(off(ptr::addr_of!(p.dt).cast::<u8>()), 0);
    assert_eq!(off(ptr::addr_of!(p.substeps).cast::<u8>()), 4);
    assert_eq!(off(ptr::addr_of!(p.iterations).cast::<u8>()), 8);

    // 无 padding：整段字节恰好是 3 个 4 字节槽，且 `Pod` 视角可逐字节往返。
    let bytes: &[u8] = bytemuck::bytes_of(&p);
    assert_eq!(bytes.len(), 12, "无 padding");
    let round: GvpeWorldStepParams = *bytemuck::from_bytes(bytes);
    assert_eq!(round, p, "逐字节往返应保持原值");
}

/// `GvpeWorldStepStats` 布局：`11 × u32` = 44 字节。
///
/// v0.15 起追加了 `joint_rows` / `joints_skipped`（见 `lib.rs` 的 ABI 破坏批次
/// 说明）；前 9 个字段的偏移逐字节不变，故本测试的既有断言全部保留，
/// 只在尾部补两条新偏移。
#[test]
fn abi_snapshot_gvpe_world_step_stats_layout() {
    use std::mem::{align_of, size_of};
    assert_eq!(
        size_of::<GvpeWorldStepStats>(),
        44,
        "GvpeWorldStepStats = 11 × u32 = 44 字节"
    );
    assert_eq!(
        align_of::<GvpeWorldStepStats>(),
        4,
        "全 u32 字段 → 4 字节对齐"
    );

    let s = GvpeWorldStepStats {
        substeps: 1,
        broad_phase_pairs: 2,
        contact_manifolds: 3,
        constraint_rows: 4,
        island_count: 5,
        largest_island: 6,
        guard_rollbacks: 7,
        speed_clamps: 8,
        warm_start_hits: 9,
        joint_rows: 10,
        joints_skipped: 11,
    };
    let base = ptr::addr_of!(s).cast::<u8>();
    // SAFETY: 各字段指针均由 `addr_of!` 指向 `s` 的字段，与 base 同属一次分配。
    let off = |q: *const u8| unsafe { q.offset_from(base) } as usize;
    assert_eq!(off(ptr::addr_of!(s.substeps).cast::<u8>()), 0);
    assert_eq!(off(ptr::addr_of!(s.broad_phase_pairs).cast::<u8>()), 4);
    assert_eq!(off(ptr::addr_of!(s.contact_manifolds).cast::<u8>()), 8);
    assert_eq!(off(ptr::addr_of!(s.constraint_rows).cast::<u8>()), 12);
    assert_eq!(off(ptr::addr_of!(s.island_count).cast::<u8>()), 16);
    assert_eq!(off(ptr::addr_of!(s.largest_island).cast::<u8>()), 20);
    assert_eq!(off(ptr::addr_of!(s.guard_rollbacks).cast::<u8>()), 24);
    assert_eq!(off(ptr::addr_of!(s.speed_clamps).cast::<u8>()), 28);
    assert_eq!(off(ptr::addr_of!(s.warm_start_hits).cast::<u8>()), 32);
    assert_eq!(off(ptr::addr_of!(s.joint_rows).cast::<u8>()), 36);
    assert_eq!(off(ptr::addr_of!(s.joints_skipped).cast::<u8>()), 40);

    // `Zeroable` 契约：全零字节 = `default()`。
    assert_eq!(
        GvpeWorldStepStats::zeroed(),
        GvpeWorldStepStats::default(),
        "全零字节应等于 default()"
    );
}

// ============================================================================
// B. 参数校验矩阵
// ============================================================================

/// null 句柄 / null params 都必须返 `GVPE_ERR_NULL_HANDLE`。
#[test]
fn step_world_null_arguments_are_rejected() {
    let (h, _) = ground_and_ball(0.6);
    let mut stats = GvpeWorldStepStats::default();
    assert_eq!(
        gvpe_ffi_step_world(ptr::null_mut(), &SETTLED, ptr::addr_of_mut!(stats)),
        GVPE_ERR_NULL_HANDLE,
        "null 句柄应返 1"
    );
    assert_eq!(
        gvpe_ffi_step_world(h, ptr::null(), ptr::addr_of_mut!(stats)),
        GVPE_ERR_NULL_HANDLE,
        "null params 应返 1"
    );
    gvpe_ffi_runtime_destroy(h);
}

/// 非法 `dt`（`NaN` / `Inf` / 负值）一律返 `GVPE_ERR_INVALID_ARGUMENT`。
#[test]
fn step_world_rejects_invalid_dt() {
    let (h, ball) = ground_and_ball(0.6);
    for (label, dt) in [
        ("NaN", f32::NAN),
        ("+Inf", f32::INFINITY),
        ("-Inf", f32::NEG_INFINITY),
        ("负 dt", -1.0 / 60.0),
    ] {
        let p = params(dt, 1, 1);
        let rc = gvpe_ffi_step_world(h, ptr::from_ref(&p), ptr::null_mut());
        assert_eq!(
            rc, GVPE_ERR_INVALID_ARGUMENT,
            "{label} 的 dt 应返 8，实际 {rc}"
        );
    }
    // 被拒的调用不得推进任何状态：球仍在出发高度。
    let y = read_transform(h, ball).translation[1];
    assert_f32_slice_close(&[y], &[0.6], "非法 dt 调用后状态未被推进");
    gvpe_ffi_runtime_destroy(h);
}

/// `substeps` / `iterations` 越界（`0` 或超上限）返 `GVPE_ERR_INVALID_ARGUMENT`。
#[test]
fn step_world_rejects_out_of_range_substeps_and_iterations() {
    let (h, _ball) = ground_and_ball(0.6);
    let cases = [
        ("substeps = 0", params(1.0 / 60.0, 0, 1)),
        (
            "substeps 超上限",
            params(1.0 / 60.0, GVPE_MAX_WORLD_SUBSTEPS + 1, 1),
        ),
        ("substeps = u32::MAX", params(1.0 / 60.0, u32::MAX, 1)),
        ("iterations = 0", params(1.0 / 60.0, 1, 0)),
        (
            "iterations 超上限",
            params(1.0 / 60.0, 1, GVPE_MAX_WORLD_ITERATIONS + 1),
        ),
    ];
    for (label, p) in cases {
        let rc = gvpe_ffi_step_world(h, ptr::from_ref(&p), ptr::null_mut());
        assert_eq!(rc, GVPE_ERR_INVALID_ARGUMENT, "{label} 应返 8，实际 {rc}");
    }
    // 上限本身**合法** —— 上限是"最大允许值"而不是"首个非法值"。
    for (label, p) in [
        (
            "substeps = 上限",
            params(1.0 / 60.0, GVPE_MAX_WORLD_SUBSTEPS, 1),
        ),
        (
            "iterations = 上限",
            params(1.0 / 60.0, 1, GVPE_MAX_WORLD_ITERATIONS),
        ),
    ] {
        let rc = gvpe_ffi_step_world(h, ptr::from_ref(&p), ptr::null_mut());
        assert_eq!(rc, 0, "{label} 应被接受，实际 {rc}");
    }
    gvpe_ffi_runtime_destroy(h);
}

/// `out_stats` 允许为 `NULL`：只要步进、不取统计。
#[test]
fn step_world_allows_null_out_stats() {
    let (h, ball) = ground_and_ball(0.6);
    let before = transform_bits(&read_transform(h, ball));
    for _ in 0..10 {
        let rc = gvpe_ffi_step_world(h, &SETTLED, ptr::null_mut());
        assert_eq!(rc, 0, "out_stats = NULL 应被接受，实际 {rc}");
    }
    let after = transform_bits(&read_transform(h, ball));
    assert_ne!(before, after, "10 帧后球应已移动（证明调用真的跑了）");
    gvpe_ffi_runtime_destroy(h);
}

/// 被拒的调用**不触碰** `out_stats`（失败时输出缓冲保持调用方原值）。
#[test]
fn step_world_rejected_call_leaves_out_stats_untouched() {
    let (h, _) = ground_and_ball(0.6);
    let mut stats = GvpeWorldStepStats {
        substeps: 12345,
        ..GvpeWorldStepStats::default()
    };
    let bad = params(f32::NAN, 1, 1);
    let rc = gvpe_ffi_step_world(h, ptr::from_ref(&bad), ptr::addr_of_mut!(stats));
    assert_eq!(rc, GVPE_ERR_INVALID_ARGUMENT);
    assert_eq!(
        stats.substeps, 12345,
        "失败时不得写入 out_stats，调用方缓冲区应保持原值"
    );
    gvpe_ffi_runtime_destroy(h);
}

// ============================================================================
// C. 端到端物理
// ============================================================================

/// 球落到静态地面后静止在解析高度附近，且无水平漂移。
#[test]
fn ball_rests_on_ground_near_analytic_height() {
    let (h, ball) = ground_and_ball(0.6);
    let stats = run(h, &SETTLED, 400);
    let t = read_transform(h, ball);
    // 理论静止高度 = 地面顶面 0 + 球半径 0.5；FFI 路径实测 0.49914837。
    assert!(
        (t.translation[1] - 0.5).abs() < 2.0e-3,
        "球应静止在 y ≈ 0.5（实测基准 0.49914837），实际 {}",
        t.translation[1]
    );
    assert_f32_slice_close(&[t.translation[0]], &[0.0], "无水平外力，x 不应漂移");
    assert_f32_slice_close(&[t.translation[2]], &[0.0], "无水平外力，z 不应漂移");
    assert!(
        stats.contact_manifolds > 0,
        "球贴地时应有接触流形，实际 {}",
        stats.contact_manifolds
    );
    gvpe_ffi_runtime_destroy(h);
}

/// 静置入睡后，`body_get_velocity` 读到**精确零**。
///
/// 这是"入睡 = 对外读作静止"的契约：求解器侧的睡眠是"停止积分"，状态里
/// 留的是最后一帧的残余速度，FFI 侧必须清零，否则调用方会据残余速度外推。
#[test]
fn resting_ball_reports_exact_zero_velocity() {
    let (h, ball) = ground_and_ball(0.6);
    run(h, &SETTLED, 400);
    let v = read_velocity(h, ball);
    for (i, c) in v.linear.iter().chain(v.angular.iter()).enumerate() {
        assert_eq!(
            c.to_bits(),
            0.0f32.to_bits(),
            "静置球的第 {i} 个速度分量应精确为 0，实际 {c}"
        );
    }
    gvpe_ffi_runtime_destroy(h);
}

/// 4 盒堆叠收敛到解析高度（`[0.5, 1.5, 2.5, 3.5]`）。
#[test]
fn four_box_stack_converges_to_analytic_heights() {
    let h = gvpe_ffi_runtime_create();
    add(h, &ground_desc());
    for i in 0..4u32 {
        add(h, &box_desc(0.5 + i as f32));
    }
    let stats = run(h, &STACKED, 400);
    // 实测 [0.49973, 1.49944, 2.49944, 3.49941]，最大偏差 5.6e-4。
    for (i, expected) in [0.5f32, 1.5, 2.5, 3.5].iter().enumerate() {
        let y = read_transform(h, 1 + i as u32).translation[1];
        assert!(
            (y - expected).abs() < 2.0e-3,
            "第 {i} 层应静止在 y ≈ {expected}，实际 {y}"
        );
    }
    assert!(
        stats.largest_island >= 5,
        "地面 + 4 盒构成一个连通岛，最大岛应 >= 5，实际 {}",
        stats.largest_island
    );
    gvpe_ffi_runtime_destroy(h);
}

/// 统计字段与请求一致，且护栏未被触发。
#[test]
fn step_world_stats_report_requested_substeps_and_clean_guards() {
    let (h, _) = ground_and_ball(0.6);
    // 只跑 3 帧（球尚在空中）以观察"无接触"帧的统计。
    let stats = run(h, &SETTLED, 3);
    assert_eq!(
        stats.substeps, SETTLED.substeps,
        "统计应回报实际执行的子步数 = 请求值"
    );
    assert_eq!(stats.guard_rollbacks, 0, "正常输入不应触发发散守卫回滚");
    assert_eq!(stats.speed_clamps, 0, "限速默认关闭，正常输入不应触发限速");
    gvpe_ffi_runtime_destroy(h);
}

/// 零重力时球不下落 —— 重力取自 `gvpe_ffi_set_gravity` 而非硬编码。
#[test]
fn zero_gravity_keeps_body_floating() {
    let (h, ball) = ground_and_ball(0.6);
    assert_eq!(
        gvpe_ffi_set_gravity(h, 0.0, 0.0, 0.0),
        0,
        "set_gravity 应成功"
    );
    run(h, &SETTLED, 400);
    let t = read_transform(h, ball);
    assert_f32_slice_close(
        &t.translation,
        &[0.0, 0.6, 0.0],
        "零重力下球应停在出发高度（逐位）",
    );
    gvpe_ffi_runtime_destroy(h);
}

/// `dt = 0` 是 no-op：不推进状态、统计全 0。
#[test]
fn zero_dt_is_noop() {
    let (h, ball) = ground_and_ball(0.6);
    let before = transform_bits(&read_transform(h, ball));
    let stats = run(h, &params(0.0, 4, 12), 10);
    let after = transform_bits(&read_transform(h, ball));
    assert_eq!(before, after, "dt = 0 不应改变状态（逐位比较）");
    assert_eq!(
        stats,
        GvpeWorldStepStats::default(),
        "dt = 0 时统计应全为 0（不执行子步）"
    );
    gvpe_ffi_runtime_destroy(h);
}

/// 空场景（无 body）返回全 0 统计且不报错。
#[test]
fn empty_world_returns_default_stats() {
    let h = gvpe_ffi_runtime_create();
    let stats = run(h, &SETTLED, 5);
    assert_eq!(stats, GvpeWorldStepStats::default(), "空场景不应产出统计");
    gvpe_ffi_runtime_destroy(h);
}

/// 两个独立构造的世界逐位一致（确定性）。
#[test]
fn two_identical_runtimes_agree_bit_for_bit() {
    let run_once = || -> ([u32; 7], GvpeWorldStepStats) {
        let (h, ball) = ground_and_ball(0.6);
        add(h, &box_desc(1.4));
        let stats = run(h, &STACKED, 120);
        let bits = transform_bits(&read_transform(h, ball));
        gvpe_ffi_runtime_destroy(h);
        (bits, stats)
    };
    let (a_pos, a_stats) = run_once();
    let (b_pos, b_stats) = run_once();
    assert_eq!(a_pos, b_pos, "同输入两次构造的世界应逐位一致");
    assert_eq!(a_stats, b_stats, "同输入两次步进的统计应一致");
}

/// `step_world` 之后 `add_body`：新 body 必须参与下一次步进。
///
/// 覆盖"body 集合变化 → 内部 World 重建"这条路径：重建时新 body 会按
/// `add_body` 时的状态灌入，若重建漏掉它，新 body 会停在原地或索引错位。
#[test]
fn body_added_after_stepping_participates_in_next_frame() {
    let (h, _first) = ground_and_ball(0.6);
    run(h, &SETTLED, 30);
    let second = add(h, &sphere_desc(3.0));
    let before = read_transform(h, second);
    assert_f32_slice_close(
        &before.translation,
        &[0.0, 3.0, 0.0],
        "新 body 的初始位姿应与 add 时一致",
    );
    run(h, &SETTLED, 30);
    let after = read_transform(h, second).translation[1];
    assert!(
        after < 3.0 - 1.0,
        "新增 body 应在后续帧里受重力下落，实际 y = {after}"
    );
    gvpe_ffi_runtime_destroy(h);
}

/// `step_world` 之后 `remove_body`：世界缩到剩余 body，旧索引失效。
#[test]
fn body_removed_after_stepping_shrinks_world() {
    let (h, ball) = ground_and_ball(0.6);
    let other = add(h, &box_desc(1.4));
    run(h, &STACKED, 60);
    assert_eq!(gvpe_ffi_remove_body(h, other), 0, "remove_body 应成功");
    // 场景原本 3 个 body（地面 + 球 + 盒），删掉盒后剩 2。
    assert_eq!(gvpe_ffi_body_count(h), 2, "body_count 应 -1");
    // 被删的索引现在是越界的。
    let mut tmp = GvpeTransform {
        translation: [0.0; 3],
        rotation: [0.0; 4],
    };
    assert_eq!(
        gvpe_ffi_body_get_transform(h, other, ptr::addr_of_mut!(tmp)),
        GVPE_ERR_BODY_OUT_OF_BOUNDS,
        "删除后旧索引应返 4"
    );
    // 剩余 body 继续正常步进（重建后索引 0 仍指向它）。
    run(h, &STACKED, 60);
    let y = read_transform(h, ball).translation[1];
    assert!(y > 0.4 && y < 0.6, "剩余 body 应仍静止在地面附近，实际 {y}");
    gvpe_ffi_runtime_destroy(h);
}

// ============================================================================
// D. 惯量
// ============================================================================

/// 默认惯量必须与**显式设置的同一数值**产生逐位相同的结果。
///
/// `add_body` 写入的惯量是逐形状精确值（立方体 `m·a²/6 = 1/6`）。本测试把
/// 显式设置 `1/6` 的对照组与用默认值的实验组对拍：两者逐位一致 ⇒ 默认值
/// 确实等于 `1/6`。
///
/// **这条断言的历史价值**：v0.13 最初的默认值是「同包围球的实心球」近似
/// （对边长 1 的立方体算成 `0.3`，偏大 1.8 倍），实测该默认下同一堆叠
/// 收敛到 `[0.500, 33.211, 43.717, 48.153]` —— 堆叠炸飞。机理是角冲量按
/// `1/I` 缩放，`I` 偏大 → 角响应偏弱 → 立方体在角接触处无法靠转动吸收
/// 切向冲量，误差在堆叠中逐层放大。**惯量偏大在多接触场景里不是保守的
/// 保守，是失稳源。** 本测试是那次修复的回归锁。
#[test]
fn default_inertia_equals_explicit_solid_cube_inertia_bitwise() {
    let run_stack = |explicit: Option<[f32; 3]>| -> Vec<f32> {
        let h = gvpe_ffi_runtime_create();
        add(h, &ground_desc());
        for i in 0..4u32 {
            let idx = add(h, &box_desc(0.5 + i as f32));
            if let Some(d) = explicit {
                assert_eq!(gvpe_ffi_body_set_inertia(h, idx, d.as_ptr()), 0);
            }
        }
        run(h, &STACKED, 400);
        let ys = (0..4u32)
            .map(|i| read_transform(h, 1 + i).translation[1])
            .collect();
        gvpe_ffi_runtime_destroy(h);
        ys
    };
    let by_default = run_stack(None);
    // 边长 1、质量 1 的均质实心立方体：I = m·a²/6 = 1/6。
    let by_explicit = run_stack(Some([1.0 / 6.0; 3]));
    let bits = |v: &[f32]| -> Vec<u32> { v.iter().map(|x| x.to_bits()).collect() };
    assert_eq!(
        bits(&by_default),
        bits(&by_explicit),
        "默认惯量应与显式 1/6 产生逐位相同的结果；默认 {by_default:?} vs 显式 {by_explicit:?}"
    );
}

/// `set_inertia` 对自旋响应有**可观测**影响（证明它真的进了求解器）。
///
/// 实测（400 帧，落地静置，初始 `ω_z = 4`；求解器形态 = 逐行 Gauss–Seidel）：
///
/// | 惯量 | 落地后第 25 帧 `ω_z` | 末帧（400）`ω_z` |
/// |---|---|---|
/// | 默认（`1/6`） | `0.048253` —— 摩擦把自旋耗散掉 | `0.042526` |
/// | `1.0` | `1.560115` —— `I` 过大，同样大小的摩擦力矩只能改变一点点角速度 | `0.000000` |
///
/// 断言用"差异足够大"而非"某个具体值"：过冲方向依赖求解器内部顺序，
/// 锁死具体数字会让求解器的合法改进变成测试失败。差异量级（`>= 1.0`）才是
/// "惯量有没有真的接进去"的判据 —— 若 `set_inertia` 失效，两组会完全相同。
///
/// ## 为什么观测量是「第 25 帧」而不是「末帧」（2026-12-23 更正）
///
/// 原实现取的是**末帧** `ω_z`，旧读数是 `0.0222`（默认）/ `30.70`（`I = 1.0`）。
/// 求解器改成逐行 Gauss–Seidel 之后：
///
/// - `I = 1.0` 那档的末帧变成 **`0.000000`** —— 旧读数 `30.70` 是**角冲量过冲**
///   的产物（块 Jacobi 形态下摩擦行与法向行按同一份过时速度各算各的），
///   新形态下这个过冲**消失**了；
/// - 于是两档在**末帧**都趋近 0（`0.0425` vs `0.0`），差值 `0.0425 < 1.0`
///   ⇒ 末帧这个观测量**变得不敏感**，测试失败。
///
/// 但「末帧自旋」本来就不是「惯量有没有接进去」的好观测量：它测的是
/// 「摩擦最终把自旋耗散掉多少」，而这两档**都**耗散掉了（只是快慢不同）。
/// 真正的判据是**耗散速率**：同样大小的摩擦力矩作用在更大的 `I` 上，
/// 角速度变化更小 ⇒ **落地后不久**的 `ω_z` 差得最开（实测第 15–29 帧稳定在
/// `1.51` 的差值，第 30–40 帧之后两档都归零、差值塌掉）。
///
/// 取**第 25 帧**：落在落地（第 15 帧）之后 10 帧、差值塌掉之前 5+ 帧，
/// 两侧各留余量。实测 `0.048253` vs `1.560115` ⇒ 差值 `1.5119`，阈值 `1.0`
/// 有约 **50%** 余量。
#[test]
fn set_inertia_measurably_changes_spin_response() {
    // 推进到第 `frame` 帧（含）后读 `ω_z`。
    let spin_at = |inertia: Option<[f32; 3]>, frame: u32| -> f32 {
        let h = gvpe_ffi_runtime_create();
        add(h, &ground_desc());
        let idx = add(h, &box_desc(1.0));
        if let Some(d) = inertia {
            assert_eq!(gvpe_ffi_body_set_inertia(h, idx, d.as_ptr()), 0);
        }
        let v0 = GvpeVelocity {
            linear: [0.0; 3],
            angular: [0.0, 0.0, 4.0],
        };
        assert_eq!(gvpe_ffi_body_set_velocity(h, idx, ptr::from_ref(&v0)), 0);
        for _ in 0..=frame {
            run(h, &SETTLED, 1);
        }
        let w = read_velocity(h, idx).angular[2];
        gvpe_ffi_runtime_destroy(h);
        w
    };

    let default_at_25 = spin_at(None, 25);
    let explicit_at_25 = spin_at(Some([1.0; 3]), 25);
    let default_final = spin_at(None, 400);
    println!(
        "PROBE spin: default@25={default_at_25} explicit@25={explicit_at_25} default@400={default_final}"
    );

    // ① 默认惯量下摩擦最终把落地后的自旋耗散掉（实测 0.0425）。
    assert!(
        default_final.abs() < 0.5,
        "默认惯量下摩擦应把落地后的自旋耗散掉，实测 ω_z = {default_final}"
    );
    // ② 显式设 I = 1.0 应产生显著不同的自旋响应（否则 set_inertia
    //    很可能没接进求解器）。
    assert!(
        (explicit_at_25 - default_at_25).abs() >= 1.0,
        "显式设 I = 1.0 应与默认值产生显著不同的自旋响应（否则 set_inertia \
         很可能没接进求解器）：默认 {default_at_25} vs 显式 {explicit_at_25}"
    );
}

/// `set_inertia` 的参数校验。
#[test]
fn set_inertia_validates_arguments() {
    let (h, _) = ground_and_ball(0.6);
    assert_eq!(
        gvpe_ffi_body_set_inertia(ptr::null_mut(), 0, [1.0f32; 3].as_ptr()),
        GVPE_ERR_NULL_HANDLE,
        "null 句柄应返 1"
    );
    assert_eq!(
        gvpe_ffi_body_set_inertia(h, 0, ptr::null()),
        GVPE_ERR_NULL_HANDLE,
        "null inertia 应返 1"
    );
    assert_eq!(
        gvpe_ffi_body_set_inertia(h, 99, [1.0f32; 3].as_ptr()),
        GVPE_ERR_BODY_OUT_OF_BOUNDS,
        "越界索引应返 4"
    );
    for (label, diag) in [
        ("负分量", [-1.0, 1.0, 1.0]),
        ("NaN 分量", [f32::NAN, 1.0, 1.0]),
        ("Inf 分量", [1.0, f32::INFINITY, 1.0]),
    ] {
        assert_eq!(
            gvpe_ffi_body_set_inertia(h, 1, diag.as_ptr()),
            GVPE_ERR_INVALID_ARGUMENT,
            "{label} 应返 8"
        );
    }
    // `0.0` 合法 —— 该轴转动惯量为零（无限转动惯量，不受角冲量改变）。
    assert_eq!(
        gvpe_ffi_body_set_inertia(h, 1, [0.0f32; 3].as_ptr()),
        0,
        "全 0 惯量合法"
    );
    // static body 设惯量不报错（它本来就不被积分）。
    assert_eq!(
        gvpe_ffi_body_set_inertia(h, 0, [1.0f32; 3].as_ptr()),
        0,
        "static body 设惯量不应报错"
    );
    gvpe_ffi_runtime_destroy(h);
}

// ============================================================================
// E. 阻尼：world 路径必须遵从 C ABI 的 `linear_damping`
// ============================================================================

/// `linear_damping` 必须在 **world 路径**上真正生效。
///
/// **它此前被静默丢弃**：`BodyState` 带着 `damping_linear`，但
/// `to_runtime_body_desc` 没有把它搬进 world 的 body ⇒ world 路径
/// （`gvpe_ffi_step_world`，也就是**唯一**跑碰撞与关节求解的那条路径）
/// 上阻尼**不可达**。本批把它接上 ⇒ 这里钉住它确实生效。
///
/// **场景选「零重力 + 纯初速度」**：速度的唯一变化来源就只剩阻尼 —— 若场景
/// 里还有重力或接触，衰减与别的效应就分不开了。
///
/// **单变量对照**：同一场景两个 body，**只改 `linear_damping`**。
#[test]
// **为什么显式 `allow(clippy::suboptimal_flops)`**:实现用的**正是**
// `k.mul_add(dt, 1.0)`(融合乘加)。若照 clippy 的建议把闭式也改成 `mul_add`,
// 这条断言就变成「实现等于它自己」⇒ 钉不到任何东西。**闭式必须与实现写法
// 不同**,这正是本断言的意义所在。
#[allow(clippy::suboptimal_flops)]
fn world_path_honors_linear_damping() {
    const K: f32 = 0.5;
    const DT: f32 = 1.0 / 60.0;
    const SUBSTEPS: u32 = 4;

    let h = gvpe_ffi_runtime_create();
    assert!(!h.is_null(), "runtime_create 应返回非空句柄");
    assert_eq!(
        gvpe_ffi_set_gravity(h, 0.0, 0.0, 0.0),
        0,
        "set_gravity 应成功"
    );

    let mut desc = sphere_desc(5.0);
    desc.linear_damping = K;
    let damped_idx = add(h, &desc);
    // **两个球必须分开放**（相距 `45 m` ≫ 半径 `0.5`）—— 否则它们**重合**、
    // 互相接触 ⇒ 接触约束会给速度加冲量 ⇒ 「无阻尼那一路速度逐位不变」的前提
    // 直接失效（**实测踩过**：两球同位时速度从 `10.0` 变成 `34.12`）。
    let plain_idx = add(h, &sphere_desc(50.0));

    let v0 = GvpeVelocity {
        linear: [10.0, 0.0, 0.0],
        angular: [0.0; 3],
    };
    for idx in [damped_idx, plain_idx] {
        assert_eq!(
            gvpe_ffi_body_set_velocity(h, idx, ptr::from_ref(&v0)),
            0,
            "set_velocity 应成功"
        );
    }

    run(h, &params(DT, SUBSTEPS, 12), 1);

    let damped_v = read_velocity(h, damped_idx).linear[0];
    let plain_v = read_velocity(h, plain_idx).linear[0];

    // 无阻尼那一路必须**逐位不变**：零重力、无接触 ⇒ 没有别的机制能改速度。
    assert_eq!(
        plain_v.to_bits(),
        10.0f32.to_bits(),
        "无阻尼的 body 速度不该被改动（前提失效 ⇒ 场景里混进了别的效应）"
    );

    // 有阻尼那一路按 `1/(1+k*h)` **逐子步**衰减（`h = dt / substeps`）。
    let h_step = DT / SUBSTEPS as f32;
    let mut expect = 10.0_f32;
    for _ in 0..SUBSTEPS {
        expect /= 1.0 + K * h_step;
    }
    assert!(
        (damped_v - expect).abs() <= 1.0e-5 * expect,
        "world 路径的 linear_damping 未生效：实测 {damped_v}，期望 {expect}"
    );

    gvpe_ffi_runtime_destroy(h);
}

/// `set_velocity` 注入的速度会被帧循环消费（不是只在 `gvpe_ffi_step` 生效）。
#[test]
fn injected_velocity_is_consumed_by_step_world() {
    let h = gvpe_ffi_runtime_create();
    let ball = add(h, &sphere_desc(50.0));
    let v0 = GvpeVelocity {
        linear: [2.0, 0.0, 0.0],
        angular: [0.0; 3],
    };
    assert_eq!(gvpe_ffi_body_set_velocity(h, ball, ptr::from_ref(&v0)), 0);
    let before = read_transform(h, ball).translation[0];
    run(h, &SETTLED, 60);
    let after = read_transform(h, ball).translation[0];
    // 1 秒水平位移应约 2 m（无水平外力、无碰撞）。
    assert!(
        (after - before - 2.0).abs() < 0.1,
        "注入的 2 m/s 水平速度应产生约 2 m 水平位移，实际 {}",
        after - before
    );
    gvpe_ffi_runtime_destroy(h);
}
