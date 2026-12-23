//! `gvpe-ffi` 集成测试：**关节 C ABI 入口**（v0.14）。
//!
//! 覆盖 `gvpe_ffi_add_joint` / `gvpe_ffi_remove_joint` / `gvpe_ffi_joint_count`
//! 三个新增 `extern "C"` 入口，以及 `GvpeJointDesc` 这个新 POD。
//!
//! 本文件只走**公开 API**，与 C 端真实可用的路径一致。
//!
//! 分组：
//!
//! | 组 | 内容 |
//! |---|---|
//! | A | `GvpeJointDesc` 的 ABI 布局快照 + `Pod` / `Zeroable` 兼容 + 头文件声明守护 |
//! | B | 参数校验矩阵（null / 未知 kind / 自环 / 非有限锚点 / 索引越界 / 重复），并验证**校验先于状态写入** |
//! | C | **关节活过 World 重建** —— `set_inertia` / `add_body` / `remove_body` 都会置 `world_dirty` |
//! | D | **`remove_body` 的关节索引重映射** —— 保序压缩后关节若不跟着改，会静默绑到别的 body 上 |
//! | E | 端到端物理：距离关节钉住静止长度、点关节合岛、`remove_joint` 后约束消失 |
//! | F | **v0.15 关节诊断字段** —— 纯关节场景的 `joint_rows` / `joints_skipped` 走 C ABI，并与 Rust 侧同场景的 `StepStats` 对拍 |
//!
//! ## 断言的来源
//!
//! 容差来自 v0.14 探针（先跑 `gvpe-runtime` 侧同场景标定，再走 C ABI 复测），
//! 不是拍的"合理值"：
//!
//! | 场景 | 实测 | 理论 | 容差 |
//! |---|---|---|---|
//! 距离关节 200 帧后 `\|p_b − p_a\|` | `1.000472` | `1.0` | `2e-3` |
//! 零接触点关节的岛 | `islands=1, largest=2` | 同岛 | 精确相等 |
//! 点关节行数（`substeps=4`） | `12` | `4 × 3` | 精确相等 |

use std::ptr;

use bytemuck::Zeroable;
use gvpe_math::Vec3;
use gvpe_runtime::{BodyDesc, JointSpec, World, WorldConfig};

use gvpe_ffi::{
    gvpe_ffi_add_body, gvpe_ffi_add_joint, gvpe_ffi_body_count, gvpe_ffi_body_get_transform,
    gvpe_ffi_body_set_inertia, gvpe_ffi_joint_count, gvpe_ffi_remove_body, gvpe_ffi_remove_joint,
    gvpe_ffi_runtime_create, gvpe_ffi_runtime_destroy, gvpe_ffi_set_gravity, gvpe_ffi_step_world,
    GvpeBodyDesc, GvpeJointDesc, GvpeTransform, GvpeWorldStepParams, GvpeWorldStepStats,
    GVPE_ERR_BODY_OUT_OF_BOUNDS, GVPE_ERR_INVALID_ARGUMENT, GVPE_ERR_NULL_HANDLE,
    GVPE_JOINT_DISTANCE, GVPE_JOINT_FIXED, GVPE_JOINT_POINT, GVPE_SHAPE_SPHERE,
};

/// 帧循环参数。
const fn params(dt: f32, substeps: u32, iterations: u32) -> GvpeWorldStepParams {
    GvpeWorldStepParams {
        dt,
        substeps,
        iterations,
    }
}

/// 关节场景的稳定配置（与 `gvpe-runtime` 单元测试同档）。
const CFG: GvpeWorldStepParams = params(1.0 / 60.0, 4, 12);

/// 半径 `0.5` 的球描述（`mass = 0` 即静态）。
const fn sphere_desc(x: f32, y: f32, mass: f32) -> GvpeBodyDesc {
    GvpeBodyDesc {
        shape_kind: GVPE_SHAPE_SPHERE,
        shape_params: [0.5, 0.0, 0.0, 0.0],
        translation: [x, y, 0.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        mass,
        linear_damping: 0.0,
    }
}

/// 追加一个 body 并返回其索引。
fn add(handle: *mut gvpe_ffi::GvpeRuntime, desc: &GvpeBodyDesc) -> u32 {
    let before = gvpe_ffi_body_count(handle);
    assert_eq!(gvpe_ffi_add_body(handle, ptr::from_ref(desc)), 0);
    u32::try_from(before).expect("body_count 应在 u32 范围内")
}

/// 便捷构造距离关节规格（两锚点都在体心）。
const fn distance(body_a: u32, body_b: u32, rest: f32) -> GvpeJointDesc {
    GvpeJointDesc {
        kind: GVPE_JOINT_DISTANCE,
        body_a,
        body_b,
        anchor_a: [0.0; 3],
        anchor_b: [0.0; 3],
        rest_length: rest,
        compliance: 0.0,
        axis: [0.0; 3],
    }
}

/// 便捷构造点关节规格（锚点在体心上下各 `0.5`）。
const fn point(body_a: u32, body_b: u32) -> GvpeJointDesc {
    GvpeJointDesc {
        kind: GVPE_JOINT_POINT,
        body_a,
        body_b,
        anchor_a: [0.0, 0.5, 0.0],
        anchor_b: [0.0, -0.5, 0.0],
        rest_length: 0.0,
        compliance: 0.0,
        axis: [0.0; 3],
    }
}

/// 两点距离。
///
/// 用连续 `hypot` 而不是 `dx²+dy²+dz²` —— 后者会被 clippy 的
/// `suboptimal_flops` 逐处点名（`mul_add` 改写会改变末位舍入，而这里的
/// 断言要跟 C demo 的 `sqrtf(dx*dx+dy*dy+dz*dz)` 对得上，`hypot` 的
/// 误差更小且不受平方溢出影响）。
fn translation_distance(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

/// 读 transform（测试便捷封装）。
fn read_transform(handle: *mut gvpe_ffi::GvpeRuntime, idx: u32) -> GvpeTransform {
    let mut out = GvpeTransform::zeroed();
    assert_eq!(
        gvpe_ffi_body_get_transform(handle, idx, ptr::addr_of_mut!(out)),
        0
    );
    out
}

/// 读活跃关节数（测试便捷封装）。
fn joint_count(handle: *mut gvpe_ffi::GvpeRuntime) -> u32 {
    let mut n = 0u32;
    assert_eq!(gvpe_ffi_joint_count(handle, ptr::addr_of_mut!(n)), 0);
    n
}

/// 步进一帧并取回统计。
fn step(handle: *mut gvpe_ffi::GvpeRuntime) -> GvpeWorldStepStats {
    let mut stats = GvpeWorldStepStats::default();
    assert_eq!(
        gvpe_ffi_step_world(handle, ptr::from_ref(&CFG), ptr::addr_of_mut!(stats)),
        0
    );
    stats
}

// ============================================================================
// A. ABI 布局快照 + 头文件声明守护
// ============================================================================

/// `GvpeJointDesc` 布局：`u32×3 + [f32;3]×2 + f32×2 + [f32;3]` = 56 字节。
///
/// **v0.23 变更**：`axis` 字段**追加在末尾** ⇒ 结构体 44 → 56 字节,
/// 而既有字段（`kind` / `body_a` / `body_b` / `anchor_a` / `anchor_b` /
/// `rest_length` / `compliance`）的偏移**逐个不变**（下面逐条钉住）。
#[test]
fn abi_snapshot_gvpe_joint_desc_layout() {
    use std::mem::{align_of, size_of};
    assert_eq!(
        size_of::<GvpeJointDesc>(),
        56,
        "GvpeJointDesc = 4+4+4+12+12+4+4+12 = 56 字节"
    );
    assert_eq!(align_of::<GvpeJointDesc>(), 4, "u32/f32 对齐均为 4");

    // 逐字段偏移:用 raw pointer offset 计算(与 `tests/abi.rs` 的既有做法一致,
    // 避免依赖 `offset_of!` 的 MSRV 讨论)。
    let sample = GvpeJointDesc {
        kind: GVPE_JOINT_DISTANCE,
        body_a: 1,
        body_b: 2,
        anchor_a: [1.0, 2.0, 3.0],
        anchor_b: [4.0, 5.0, 6.0],
        rest_length: 7.5,
        compliance: 0.125,
        axis: [0.25, 0.5, 0.75],
    };
    let base = ptr::from_ref(&sample) as usize;
    let off = |p: *const f32| p as usize - base;
    let p_kind = ptr::from_ref(&sample.kind).cast::<f32>();
    let p_anchor_a = ptr::from_ref(&sample.anchor_a[0]);
    let p_anchor_b = ptr::from_ref(&sample.anchor_b[0]);
    let p_rest = ptr::from_ref(&sample.rest_length);
    let p_compliance = ptr::from_ref(&sample.compliance);
    let p_axis = ptr::from_ref(&sample.axis[0]);
    assert_eq!(off(p_kind), 0, "kind 偏移 0");
    assert_eq!(off(p_anchor_a), 12, "anchor_a 偏移 12");
    assert_eq!(off(p_anchor_b), 24, "anchor_b 偏移 24");
    assert_eq!(off(p_rest), 36, "rest_length 偏移 36");
    assert_eq!(off(p_compliance), 40, "compliance 偏移 40");
    assert_eq!(off(p_axis), 44, "axis 偏移 44(v0.23 新增,追加在末尾)");

    // 逐字节往返:C 端按此布局写入, Rust 端必须读回逐位相同的值。
    // 用 `from_bytes`（走 `Zeroable`）而非 `Pod::read_from` —— 与
    // `tests/abi.rs` / `tests/scene.rs` 的既有做法一致（workspace 钉的是
    // bytemuck 1.14，该版本没有 `read_from`）。
    let bytes: &[u8] = bytemuck::bytes_of(&sample);
    assert_eq!(&bytes[0..4], &GVPE_JOINT_DISTANCE.to_ne_bytes());
    assert_eq!(&bytes[12..16], &1.0_f32.to_ne_bytes());
    assert_eq!(&bytes[36..40], &7.5_f32.to_ne_bytes());
    assert_eq!(&bytes[40..44], &0.125_f32.to_ne_bytes());
    assert_eq!(&bytes[44..48], &0.25_f32.to_ne_bytes());
    let round: GvpeJointDesc = *bytemuck::from_bytes(bytes);
    assert_eq!(round, sample);
}

/// `GvpeJointDesc` 必须是 `Pod` + `Zeroable`（`bytemuck`）。
///
/// C 端用 `GvpeJointDesc j = {0};` 零初始化后逐字段赋值,依赖本 POD 无效位。
#[test]
fn gvpe_joint_desc_is_pod_and_zeroable() {
    fn assert_pod<T: bytemuck::Pod>() {}
    assert_pod::<GvpeJointDesc>();
    let zeroed = GvpeJointDesc::zeroed();
    assert_eq!(zeroed.kind, 0);
    assert_eq!(zeroed.body_a, 0);
    assert_eq!(zeroed.body_b, 0);
    // 零值用 `to_bits` 逐位断言 —— `clippy::float_cmp` 不允许裸 `==`,
    // 而这里要的正是**逐位 0**（不是"约等于 0"）。
    for c in zeroed.anchor_a.iter().chain(zeroed.anchor_b.iter()) {
        assert_eq!(
            c.to_bits(),
            0.0_f32.to_bits(),
            "零初始化后的锚点分量应逐位为 0"
        );
    }
    assert_eq!(zeroed.rest_length.to_bits(), 0.0_f32.to_bits());
    assert_eq!(zeroed.compliance.to_bits(), 0.0_f32.to_bits());
}

/// 三个新入口与 `GvpeJointDesc` / `GVPE_JOINT_*` 必须在生成的头文件里声明。
///
/// **负向断言锚定语法位置**（行首的完整返回类型 + 函数名),而不是整文件子串
/// 匹配 —— cbindgen 会把 Rust 的 doc comment 原样抄进头文件,若只做子串匹配,
/// 注释里出现的 `gvpe_ffi_add_joint(` 会让这条守护测试在**声明真的消失时仍然
/// 通过**。
#[test]
fn header_declares_joint_abi() {
    let header = include_str!("../include/gvpe.h");
    for name in [
        "gvpe_ffi_add_joint",
        "gvpe_ffi_remove_joint",
        "gvpe_ffi_joint_count",
    ] {
        let declared = header
            .lines()
            .any(|l| l.trim_start().starts_with("int32_t ") && l.contains(&format!("{name}(")));
        assert!(declared, "gvpe.h 必须在行首声明 `{name}(`");
    }
    assert!(
        header.contains("} GvpeJointDesc;"),
        "gvpe.h 必须声明 GvpeJointDesc"
    );
    for (macro_name, value) in [
        ("GVPE_JOINT_POINT", 0),
        ("GVPE_JOINT_DISTANCE", 1),
        ("GVPE_JOINT_FIXED", 2),
        ("GVPE_JOINT_HINGE", 3),
    ] {
        assert!(
            header.contains(&format!("#define {macro_name} {value}")),
            "gvpe.h 必须定义 {macro_name} = {value}"
        );
    }
}

// ============================================================================
// B. 参数校验矩阵（全部先于状态写入）
// ============================================================================

#[test]
fn add_joint_rejects_invalid_specs_without_mutating_state() {
    let handle = gvpe_ffi_runtime_create();
    let idx_a = add(handle, &sphere_desc(0.0, 0.0, 1.0));
    let idx_b = add(handle, &sphere_desc(1.0, 0.0, 1.0));

    // null
    assert_eq!(
        gvpe_ffi_add_joint(ptr::null_mut(), ptr::from_ref(&distance(0, 1, 1.0))),
        GVPE_ERR_NULL_HANDLE
    );
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::null()),
        GVPE_ERR_NULL_HANDLE
    );

    // 未知 kind
    let mut bad_kind = distance(idx_a, idx_b, 1.0);
    bad_kind.kind = 99;
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::from_ref(&bad_kind)),
        GVPE_ERR_INVALID_ARGUMENT
    );

    // 自环
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::from_ref(&distance(idx_a, idx_a, 1.0))),
        GVPE_ERR_INVALID_ARGUMENT
    );

    // 非有限锚点
    let mut nan_anchor = distance(idx_a, idx_b, 1.0);
    nan_anchor.anchor_a[1] = f32::NAN;
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::from_ref(&nan_anchor)),
        GVPE_ERR_INVALID_ARGUMENT
    );

    // 距离关节的非有限静止长度
    let mut inf_rest = distance(idx_a, idx_b, 1.0);
    inf_rest.rest_length = f32::INFINITY;
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::from_ref(&inf_rest)),
        GVPE_ERR_INVALID_ARGUMENT
    );

    // 索引越界（两个端点都要查）
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::from_ref(&distance(idx_a, 42, 1.0))),
        GVPE_ERR_BODY_OUT_OF_BOUNDS
    );
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::from_ref(&distance(42, idx_b, 1.0))),
        GVPE_ERR_BODY_OUT_OF_BOUNDS
    );

    // 全部失败后关节表必须仍是空的 —— 校验先于状态写入。
    assert_eq!(joint_count(handle), 0, "被拒绝的关节一律不得入列");

    // 合法关节此后仍能加进去。
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::from_ref(&distance(idx_a, idx_b, 1.0))),
        0
    );
    assert_eq!(joint_count(handle), 1);

    // 完全重复的关节被拒（否则同一约束被施加两次刚度）。
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::from_ref(&distance(idx_a, idx_b, 1.0))),
        GVPE_ERR_INVALID_ARGUMENT
    );
    assert_eq!(joint_count(handle), 1, "重复关节不得入列");

    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn remove_joint_does_not_reuse_ids() {
    let handle = gvpe_ffi_runtime_create();
    let idx_a = add(handle, &sphere_desc(0.0, 0.0, 1.0));
    let idx_b = add(handle, &sphere_desc(1.0, 0.0, 1.0));
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::from_ref(&distance(idx_a, idx_b, 1.0))),
        0
    );
    assert_eq!(joint_count(handle), 1);

    assert_eq!(gvpe_ffi_remove_joint(handle, 0), 0);
    assert_eq!(joint_count(handle), 0);
    // 过期 id 不得误删到后来创建的关节上。
    assert_eq!(gvpe_ffi_remove_joint(handle, 0), GVPE_ERR_INVALID_ARGUMENT);
    // id 不复用:新建的关节拿到的 id 与刚删掉的相同,但**槽位已重新分配**,
    // 故旧 id 依然查不到 —— 这正是「id 递增」要保证的性质。
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::from_ref(&distance(idx_a, idx_b, 2.0))),
        0
    );
    assert_eq!(joint_count(handle), 1);
    assert_eq!(
        gvpe_ffi_remove_joint(handle, 0),
        GVPE_ERR_INVALID_ARGUMENT,
        "旧 id 必须保持失效"
    );

    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn joint_count_rejects_null_arguments() {
    let handle = gvpe_ffi_runtime_create();
    let mut n = 0u32;
    assert_eq!(
        gvpe_ffi_joint_count(ptr::null_mut(), ptr::addr_of_mut!(n)),
        GVPE_ERR_NULL_HANDLE
    );
    assert_eq!(
        gvpe_ffi_joint_count(handle, ptr::null_mut()),
        GVPE_ERR_NULL_HANDLE
    );
    gvpe_ffi_runtime_destroy(handle);
}

// ============================================================================
// C. 关节必须活过 World 重建
// ============================================================================

/// `set_inertia` / `add_body` 都会置 `world_dirty` 并从零重建内部 `World`。
/// 若不重施关节,它们会**静默消失**且 C 端拿不到任何报错。
#[test]
fn joints_survive_world_rebuild() {
    let handle = gvpe_ffi_runtime_create();
    let idx_anchor = add(handle, &sphere_desc(0.0, 0.0, 0.0)); // 静态
    let idx_bob = add(handle, &sphere_desc(1.0, 0.0, 1.0));
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::from_ref(&distance(idx_anchor, idx_bob, 1.0))),
        0
    );

    // 第一次步进:关节生效（摆锤开始下落）。
    for _ in 0..60 {
        step(handle);
    }
    let after_first = read_transform(handle, idx_bob).translation;
    assert!(
        after_first[1] < 0.5,
        "关节生效时摆锤应开始下落, 实测 {after_first:?}"
    );

    // 触发两次 World 重建。关节表是唯一真值,重建后必须自动重施。
    let inertia = [0.5_f32, 0.5, 0.5];
    assert_eq!(
        gvpe_ffi_body_set_inertia(handle, idx_bob, inertia.as_ptr()),
        0
    );
    let _spare = add(handle, &sphere_desc(50.0, 0.0, 1.0)); // add_body 也置 dirty

    assert_eq!(joint_count(handle), 1, "重建不应影响 FFI 侧关节表");
    for _ in 0..60 {
        step(handle);
    }
    let (pa, pb) = {
        let a = read_transform(handle, idx_anchor).translation;
        let b = read_transform(handle, idx_bob).translation;
        (a, b)
    };
    let dist = translation_distance(&pa, &pb);
    assert!(
        (dist - 1.0).abs() < 2.0e-3,
        "World 重建后距离关节必须仍然生效（实测间距 {dist}）"
    );

    gvpe_ffi_runtime_destroy(handle);
}

// ============================================================================
// D. remove_body 的关节索引重映射
// ============================================================================

/// `remove_body` 是**保序压缩**:更高索引的 body 整体前移。关节里的
/// `body_a` / `body_b` 若不跟着改,原本连 body 0 与 body 2 的关节会在删掉
/// body 1 之后**静默地**改成连 body 0 与 body 1 —— 不报错,只在画面上表现为
/// "绳子接到了旁边那个物体上"。
#[test]
fn remove_body_remaps_joint_indices() {
    let handle = gvpe_ffi_runtime_create();
    // 静态锚点(0) + 摆锤(1) + 无关体(2);关节连 0 与 2。
    // 删掉中间的 body 1 后,body 2 前移成 body 1,关节必须跟着改成 (0,1)。
    let idx_anchor = add(handle, &sphere_desc(0.0, 0.0, 0.0));
    let idx_bob = add(handle, &sphere_desc(1.0, 0.0, 1.0));
    let idx_other = add(handle, &sphere_desc(2.0, 0.0, 1.0));
    assert_eq!(joint_count(handle), 0);

    // 关节连 anchor 与 other;把 other 当作摆锤。
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::from_ref(&distance(idx_anchor, idx_other, 2.0))),
        0
    );
    assert_eq!(joint_count(handle), 1);

    // 删掉中间的 idx_bob(索引 1)。`idx_other` 因此前移成索引 1。
    assert_eq!(gvpe_ffi_remove_body(handle, idx_bob), 0);
    assert_eq!(gvpe_ffi_body_count(handle), 2);
    assert_eq!(joint_count(handle), 1, "删掉的不是关节端点,关节应保留");

    // 让 former idx_other(现索引 1)受重力下落:若关节索引被正确重映射,
    // 它会被距离 anchor=2.0 的关节拽住;若静默绑到了 idx_bob(已不存在)或
    // 别的 body 上,约束就完全失效。
    assert_eq!(gvpe_ffi_set_gravity(handle, 0.0, -9.81, 0.0), 0);
    for _ in 0..240 {
        step(handle);
    }
    let pa = read_transform(handle, idx_anchor).translation;
    let pb = read_transform(handle, 1).translation;
    let dist = translation_distance(&pa, &pb);
    assert!(
        (dist - 2.0).abs() < 2.0e-3,
        "删体后关节索引必须重映射（实测间距 {dist}，期望 2.0）"
    );

    gvpe_ffi_runtime_destroy(handle);
}

/// 删掉关节端点 body 时,引用它的关节被连带作废（而不是留在表里指向空气）。
#[test]
fn removing_a_joint_endpoint_body_invalidates_that_joint() {
    let handle = gvpe_ffi_runtime_create();
    let idx_a = add(handle, &sphere_desc(0.0, 0.0, 1.0));
    let idx_b = add(handle, &sphere_desc(1.0, 0.0, 1.0));
    let idx_c = add(handle, &sphere_desc(0.0, 1.0, 0.0));
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::from_ref(&distance(idx_a, idx_b, 1.0))),
        0
    );
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::from_ref(&distance(idx_a, idx_c, 1.0))),
        0
    );
    assert_eq!(joint_count(handle), 2);

    assert_eq!(gvpe_ffi_remove_body(handle, idx_b), 0);
    assert_eq!(joint_count(handle), 1, "引用被删 body 的关节必须连带作废");
    // 步进不得因此失败(关节表里不该有死引用)。
    assert_eq!(
        gvpe_ffi_step_world(handle, ptr::from_ref(&CFG), ptr::null_mut()),
        0
    );

    gvpe_ffi_runtime_destroy(handle);
}

// ============================================================================
// E. 端到端物理
// ============================================================================

/// 距离关节钉住静止长度（实测 200 帧后 `1.000472`,容差 `2e-3`）。
#[test]
fn distance_joint_holds_rest_length_through_c_abi() {
    let handle = gvpe_ffi_runtime_create();
    assert_eq!(gvpe_ffi_set_gravity(handle, 0.0, -9.81, 0.0), 0);
    let idx_anchor = add(handle, &sphere_desc(0.0, 0.0, 0.0)); // 静态
    let idx_bob = add(handle, &sphere_desc(1.0, 0.0, 1.0));
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::from_ref(&distance(idx_anchor, idx_bob, 1.0))),
        0
    );

    for _ in 0..200 {
        step(handle);
    }
    let pa = read_transform(handle, idx_anchor).translation;
    let pb = read_transform(handle, idx_bob).translation;
    let dist = translation_distance(&pa, &pb);
    assert!(
        (dist - 1.0).abs() < 2.0e-3,
        "距离关节应把间距钉在 1.0（实测 {dist}）"
    );
    // 静态锚点不应被拉动 —— 位级精确 0。
    for (i, c) in pa.iter().enumerate() {
        assert_eq!(
            c.to_bits(),
            0.0_f32.to_bits(),
            "静态锚点第 {i} 分量应逐位为 0"
        );
    }
    // 摆锤真的被带着走,而不是"什么都没发生"。
    assert!(pb[1] < -0.1, "摆锤应荡到锚点下方（实测 y = {}）", pb[1]);

    gvpe_ffi_runtime_destroy(handle);
}

/// 零接触的两体靠点关节相连,必须落进**同一物理岛**。
#[test]
fn point_joint_unites_two_bodies_into_one_island() {
    let handle = gvpe_ffi_runtime_create();
    let idx_a = add(handle, &sphere_desc(0.0, 5.0, 1.0));
    let idx_b = add(handle, &sphere_desc(0.0, 7.0, 1.0));
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::from_ref(&point(idx_a, idx_b))),
        0
    );

    let stats = step(handle);
    assert_eq!(stats.contact_manifolds, 0, "本场景刻意零接触");
    assert_eq!(stats.island_count, 1, "关节相连的两体必须同岛");
    assert_eq!(stats.largest_island, 2, "最大岛应含 2 个体");

    gvpe_ffi_runtime_destroy(handle);
}

/// 移除关节后约束立即消失(摆锤不再被拽住)。
#[test]
fn removing_the_joint_releases_the_constraint() {
    let handle = gvpe_ffi_runtime_create();
    assert_eq!(gvpe_ffi_set_gravity(handle, 0.0, -9.81, 0.0), 0);
    let idx_anchor = add(handle, &sphere_desc(0.0, 0.0, 0.0));
    let idx_bob = add(handle, &sphere_desc(1.0, 0.0, 1.0));
    assert_eq!(
        gvpe_ffi_add_joint(handle, ptr::from_ref(&distance(idx_anchor, idx_bob, 1.0))),
        0
    );
    step(handle);
    assert_eq!(gvpe_ffi_remove_joint(handle, 0), 0);
    assert_eq!(joint_count(handle), 0);

    // 关节没了 → 摆锤做自由落体,4 帧后应明显下坠。
    let before = read_transform(handle, idx_bob).translation[1];
    for _ in 0..4 {
        step(handle);
    }
    let after = read_transform(handle, idx_bob).translation[1];
    // 自由落体 4 帧 ≈ ½·9.81·(4/60)² ≈ 0.0218 m;有关节时被钉在圆周上。
    assert!(
        before - after > 5.0e-3,
        "移除关节后摆锤应自由落体（4 帧位移 {}）",
        before - after
    );

    gvpe_ffi_runtime_destroy(handle);
}

/// 固定关节（3 点行 + 3 角行）走 C ABI 也能建出来并进入同岛。
#[test]
fn fixed_joint_is_accepted_and_unites_islands() {
    let handle = gvpe_ffi_runtime_create();
    let idx_a = add(handle, &sphere_desc(0.0, 5.0, 1.0));
    let idx_b = add(handle, &sphere_desc(0.0, 6.0, 1.0));
    let fixed = GvpeJointDesc {
        kind: GVPE_JOINT_FIXED,
        body_a: idx_a,
        body_b: idx_b,
        anchor_a: [0.0, 0.5, 0.0],
        anchor_b: [0.0, -0.5, 0.0],
        rest_length: 0.0,
        compliance: 0.0,
        axis: [0.0; 3],
    };
    assert_eq!(gvpe_ffi_add_joint(handle, ptr::from_ref(&fixed)), 0);
    let stats = step(handle);
    assert_eq!(stats.island_count, 1);
    assert_eq!(stats.largest_island, 2);
    // 固定关节 = 6 行 / 子步 × 4 子步 = 24。
    assert_eq!(stats.constraint_rows, 24, "固定关节 4 子步 × 6 行 = 24");

    gvpe_ffi_runtime_destroy(handle);
}

// ============================================================================
// F. 关节诊断字段（v0.15：GvpeWorldStepStats 的 joint_rows / joints_skipped）
// ============================================================================
//
// 这两个字段是 C 端**唯一**能看到关节行数的入口（`9fd19d8` 之前关节行只
// 被折进 `constraint_rows`，C 端无法区分"这 24 行里有几行是关节产的"）。
//
// 断言的来源不是"看起来合理"，而是与 **Rust 侧同一场景**的
// `gvpe_runtime::StepStats` 逐字段对拍：两侧用同样的 2 体 + 点关节 +
// 4 子步跑一帧，FFI 侧读回的数必须与 `World::step` 直接返回的数相同。
// 这样断言同时证明两件事 —— 字段**没有接错线**，且值本身是对的。

/// 半径可配的球描述（与 [`sphere_desc`] 同形，只是半径不是写死的 `0.5`）。
///
/// 存在的理由：要与 Rust 侧场景**完全同参**（`gvpe-runtime` 的对拍基线用
/// 半径 `0.2`），否则"同一个场景"这句话就不成立。
const fn sphere_of_radius(x: f32, y: f32, radius: f32, mass: f32) -> GvpeBodyDesc {
    GvpeBodyDesc {
        shape_kind: GVPE_SHAPE_SPHERE,
        shape_params: [radius, 0.0, 0.0, 0.0],
        translation: [x, y, 0.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        mass,
        linear_damping: 0.0,
    }
}

/// 纯关节场景（零接触）：C ABI 与 Rust 侧的关节行数必须一致。
///
/// 场景：`(0, 5, 0)` / `(0, 7, 0)` 两个半径 `0.2` 的球 + 一个点关节
/// （锚点各在体心上下 `0.5`），`substeps = 4`、`iterations = 12`、`dt = 1/60`。
/// 两体相距 2 m、无支撑面 → `contact_manifolds == 0`，故所有约束行都来自关节。
#[test]
fn joint_only_scene_reports_joint_rows_through_c_abi() {
    // --- C ABI 侧 ---
    let handle = gvpe_ffi_runtime_create();
    let a = add(handle, &sphere_of_radius(0.0, 5.0, 0.2, 1.0));
    let b = add(handle, &sphere_of_radius(0.0, 7.0, 0.2, 1.0));
    assert_eq!(gvpe_ffi_add_joint(handle, ptr::from_ref(&point(a, b))), 0);
    let ffi = step(handle);

    // --- Rust 侧同一场景 ---
    let mut w = World::new(WorldConfig {
        substeps: CFG.substeps,
        iterations: CFG.iterations,
        ..WorldConfig::default()
    });
    let ra = w
        .add_body(BodyDesc::sphere(Vec3::new(0.0, 5.0, 0.0), 0.2, 1.0))
        .expect("Rust 侧加 body 应成功");
    let rb = w
        .add_body(BodyDesc::sphere(Vec3::new(0.0, 7.0, 0.0), 0.2, 1.0))
        .expect("Rust 侧加 body 应成功");
    w.add_joint(JointSpec::Point {
        body_a: w.handle(ra).expect("handle 应有效"),
        body_b: w.handle(rb).expect("handle 应有效"),
        anchor_a: Vec3::new(0.0, 0.5, 0.0),
        anchor_b: Vec3::new(0.0, -0.5, 0.0),
        compliance: 0.0,
    })
    .expect("Rust 侧加关节应成功");
    let rust = w.step(CFG.dt).expect("Rust 侧步进应成功");

    // 逐字段对拍：C ABI 只是转发，多/少/错一个字段都会在这里露出来。
    assert_eq!(
        ffi.joint_rows, rust.joint_rows,
        "joint_rows 必须与 Rust 侧 StepStats 一致"
    );
    assert_eq!(
        ffi.joints_skipped, rust.joints_skipped,
        "joints_skipped 必须与 Rust 侧 StepStats 一致"
    );
    assert_eq!(ffi.constraint_rows, rust.constraint_rows);

    // 理论值（点关节 = 3 条点行 / 子步）：4 子步 × 3 = 12。
    assert_eq!(rust.joint_rows, 12, "4 子步 × 3 点行 = 12 行");
    assert_eq!(ffi.joint_rows, 12, "C ABI 侧同样应报 12 行关节");
    assert_eq!(ffi.joints_skipped, 0, "非退化关节不应被丢弃");
    assert_eq!(ffi.contact_manifolds, 0, "本场景刻意零接触");

    // 零接触下 `constraint_rows` **全部**是关节行 —— 这是 `joint_rows ⊆
    // constraint_rows`（两个数重叠、不可相加）的最直接证据：两者相等而不是
    // 互斥。若哪天 FFI 把 `joint_rows` 误接成"接触行"，本断言会立刻失败。
    assert_eq!(
        ffi.constraint_rows, ffi.joint_rows,
        "纯关节场景下 constraint_rows 应与 joint_rows 相等（重叠,非相加）"
    );
    assert_eq!(ffi.constraint_rows, 12);

    gvpe_ffi_runtime_destroy(handle);
}

/// `joint_rows` 跟的是"关节展开成几行"，不是某个常数。
///
/// 固定关节 = 6 行 / 子步（3 点行 + 3 角行），点关节 = 3 行 / 子步。
/// 同一帧、同样 4 子步，只换关节种类，数字就该从 12 变成 24。
#[test]
fn joint_rows_tracks_joint_kind_row_expansion() {
    let handle = gvpe_ffi_runtime_create();
    let a = add(handle, &sphere_of_radius(0.0, 5.0, 0.2, 1.0));
    let b = add(handle, &sphere_of_radius(0.0, 7.0, 0.2, 1.0));
    let fixed = GvpeJointDesc {
        kind: GVPE_JOINT_FIXED,
        body_a: a,
        body_b: b,
        anchor_a: [0.0, 0.5, 0.0],
        anchor_b: [0.0, -0.5, 0.0],
        rest_length: 0.0,
        compliance: 0.0,
        axis: [0.0; 3],
    };
    assert_eq!(gvpe_ffi_add_joint(handle, ptr::from_ref(&fixed)), 0);
    let stats = step(handle);
    assert_eq!(
        stats.joint_rows, 24,
        "固定关节 4 子步 × 6 行 = 24（点关节同参数下是 12）"
    );
    assert_eq!(stats.joints_skipped, 0);
    assert_eq!(stats.contact_manifolds, 0);
    // 仍是零接触 → 24 行全部是关节行。
    assert_eq!(stats.constraint_rows, 24);

    gvpe_ffi_runtime_destroy(handle);
}
