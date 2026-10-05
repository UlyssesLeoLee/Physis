//! `gvpe-ffi` 集成测试：**场景构建入口**（v0.11）。
//!
//! 覆盖 C 端建场景所需的新增 `extern "C"` 表面：
//! [`gvpe_ffi_add_body`] / [`gvpe_ffi_remove_body`] / [`gvpe_ffi_set_gravity`] /
//! [`gvpe_ffi_body_set_velocity`] / [`gvpe_ffi_body_get_velocity`]。
//!
//! 分组：
//!
//! | 组 | 内容 |
//! |---|---|
//! | A | `GvpeBodyDesc` / `GvpeVelocity` 的 ABI 布局快照 + `Pod` 兼容 |
//! | B | 错误码矩阵（null 指针 / 越界 / 非法参数 / 空集合） |
//! | C | 端到端：`add_body` → `set_gravity` → `step` → `get_transform`（位移对解析解） |
//! | D | `remove_body` 索引语义（保序压缩 / 失效 / 复用） |
//! | E | mock feature 下的新入口（`DanglingHandle` / `Core` / `Panic`） |
//!
//! 本文件只走**公开 API**（`gvpe_ffi_runtime_create` + 新入口），
//! 不依赖 `with_descriptor` 测试钩子 —— 这正是 C 端真实可用的路径。

use std::ptr;

use gvpe_ffi::{
    gvpe_ffi_add_body, gvpe_ffi_body_count, gvpe_ffi_body_get_transform,
    gvpe_ffi_body_get_velocity, gvpe_ffi_body_set_velocity, gvpe_ffi_remove_body,
    gvpe_ffi_runtime_create, gvpe_ffi_runtime_destroy, gvpe_ffi_set_gravity, gvpe_ffi_step,
    FfiError, GvpeBodyDesc, GvpeTransform, GvpeVelocity, GVPE_ERR_BODY_OUT_OF_BOUNDS,
    GVPE_ERR_CORE, GVPE_ERR_DANGLING_HANDLE, GVPE_ERR_EMPTY_RUNTIME, GVPE_ERR_INVALID_ARGUMENT,
    GVPE_ERR_NULL_HANDLE, GVPE_ERR_PANIC, GVPE_ERR_SHAPE_UNSUPPORTED, GVPE_ERR_STEP_FAILED,
    GVPE_ERR_UNKNOWN, GVPE_OK, GVPE_SHAPE_BOX3, GVPE_SHAPE_PLANE, GVPE_SHAPE_SPHERE,
};

/// 浮点数组比较容差（`f32` 有效位约 7 位，取 1e-6 覆盖舍入误差）。
const F32_EPS: f32 = 1e-6;

/// 自由落体位移的绝对比较容差（米）。
///
/// 半隐式 Euler 的 `f32` 累积误差随步数增长：60 步、量级 ~5 m 的位移上，
/// 逐次加法的舍入上界约 1e-5 m。取 1e-3 m 作为**解析解比对**容差
/// （相对误差 ~2e-4），既严格又远离噪声。
const DROP_TOLERANCE: f32 = 1e-3;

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

/// 构造一份合法的球体 [`GvpeBodyDesc`]（半径 0.5、质量 1.0、无阻尼）。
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

/// 读 body 当前 transform（测试便捷封装）。
fn read_transform(handle: *mut gvpe_ffi::GvpeRuntime, idx: u32) -> GvpeTransform {
    let mut out = GvpeTransform {
        translation: [0.0; 3],
        rotation: [0.0; 4],
    };
    let rc = gvpe_ffi_body_get_transform(handle, idx, std::ptr::addr_of_mut!(out));
    assert_eq!(rc, 0, "get_transform({idx}) 应成功");
    out
}

/// 读 body 当前速度（测试便捷封装）。
fn read_velocity(handle: *mut gvpe_ffi::GvpeRuntime, idx: u32) -> GvpeVelocity {
    let mut out = GvpeVelocity {
        linear: [0.0; 3],
        angular: [0.0; 3],
    };
    let rc = gvpe_ffi_body_get_velocity(handle, idx, std::ptr::addr_of_mut!(out));
    assert_eq!(rc, 0, "get_velocity({idx}) 应成功");
    out
}

/// 追加一个 body 并返回其索引（索引 = 追加前的 `body_count()`）。
fn add_sphere(handle: *mut gvpe_ffi::GvpeRuntime, y: f32) -> u32 {
    let before = gvpe_ffi_body_count(handle);
    let desc = sphere_desc(y);
    assert_eq!(
        gvpe_ffi_add_body(handle, std::ptr::addr_of!(desc)),
        0,
        "add_body 应成功"
    );
    assert_eq!(gvpe_ffi_body_count(handle), before + 1, "body_count 应 +1");
    u32::try_from(before).expect("body_count 应在 u32 范围内")
}

// ============================================================================
// A. ABI 布局快照（新 POD 结构体）
// ============================================================================

/// `GvpeBodyDesc` 布局：`u32 + [f32;4] + [f32;3] + [f32;4] + f32 + f32` = 56 字节。
#[test]
fn abi_snapshot_gvpe_body_desc_layout() {
    use std::mem::{align_of, size_of};
    assert_eq!(
        size_of::<GvpeBodyDesc>(),
        56,
        "GvpeBodyDesc = 4+16+12+16+4+4 = 56 字节"
    );
    assert_eq!(
        align_of::<GvpeBodyDesc>(),
        4,
        "全 f32/u32 字段 → 4 字节对齐"
    );

    let d = GvpeBodyDesc {
        shape_kind: GVPE_SHAPE_BOX3,
        shape_params: [1.0, 2.0, 3.0, 4.0],
        translation: [5.0, 6.0, 7.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        mass: 2.5,
        linear_damping: 0.25,
    };
    let base = std::ptr::addr_of!(d).cast::<u8>();
    // SAFETY: 各字段指针均由 `addr_of!` 指向 `d` 的字段,与 base 同属一次分配。
    let off = |p: *const u8| unsafe { p.offset_from(base) } as usize;
    assert_eq!(off(std::ptr::addr_of!(d.shape_kind).cast::<u8>()), 0);
    assert_eq!(off(std::ptr::addr_of!(d.shape_params).cast::<u8>()), 4);
    assert_eq!(off(std::ptr::addr_of!(d.translation).cast::<u8>()), 20);
    assert_eq!(off(std::ptr::addr_of!(d.rotation).cast::<u8>()), 32);
    assert_eq!(off(std::ptr::addr_of!(d.mass).cast::<u8>()), 48);
    assert_eq!(off(std::ptr::addr_of!(d.linear_damping).cast::<u8>()), 52);

    // 无 padding：整段字节恰好是 14 个 4 字节槽。
    let bytes: &[u8] = bytemuck::bytes_of(&d);
    assert_eq!(bytes.len(), 56);
    assert_eq!(&bytes[0..4], &GVPE_SHAPE_BOX3.to_ne_bytes());
    assert_eq!(&bytes[20..24], &5.0_f32.to_ne_bytes());
    assert_eq!(&bytes[48..52], &2.5_f32.to_ne_bytes());
    assert_eq!(&bytes[52..56], &0.25_f32.to_ne_bytes());
}

/// `GvpeVelocity` 布局：`[f32;3] + [f32;3]` = 24 字节。
#[test]
fn abi_snapshot_gvpe_velocity_layout() {
    use std::mem::{align_of, size_of};
    assert_eq!(
        size_of::<GvpeVelocity>(),
        24,
        "GvpeVelocity = 12+12 = 24 字节"
    );
    assert_eq!(align_of::<GvpeVelocity>(), 4);

    let v = GvpeVelocity {
        linear: [1.0, 2.0, 3.0],
        angular: [4.0, 5.0, 6.0],
    };
    let base = std::ptr::addr_of!(v).cast::<u8>();
    // SAFETY: 同上（字段指针均由 `addr_of!` 取得）。
    let linear_off =
        unsafe { std::ptr::addr_of!(v.linear).cast::<u8>().offset_from(base) } as usize;
    // SAFETY: 同上。
    let angular_off =
        unsafe { std::ptr::addr_of!(v.angular).cast::<u8>().offset_from(base) } as usize;
    assert_eq!(linear_off, 0, "linear 偏移应为 0");
    assert_eq!(angular_off, 12, "angular 偏移应为 12");

    let bytes: &[u8] = bytemuck::bytes_of(&v);
    assert_eq!(bytes.len(), 24);
    assert_eq!(&bytes[0..4], &1.0_f32.to_ne_bytes());
    assert_eq!(&bytes[12..16], &4.0_f32.to_ne_bytes());
}

/// 两个新结构体的 `Pod` / `Zeroable` 编译期 + 运行期兼容性。
#[test]
fn abi_scene_structs_are_pod() {
    use bytemuck::{Pod, Zeroable};
    fn assert_pod<T: Pod + Zeroable>() {}
    assert_pod::<GvpeBodyDesc>();
    assert_pod::<GvpeVelocity>();

    // Zeroable:全 0 字节合法（shape_kind = 0 = Sphere,但 radius = 0 会返
    // InvalidArgument —— Zeroable 只保证字节可安全归零,不保证语义有效）。
    let d: GvpeBodyDesc = bytemuck::Zeroable::zeroed();
    let v: GvpeVelocity = bytemuck::Zeroable::zeroed();
    assert!(bytemuck::bytes_of(&d).iter().all(|&b| b == 0));
    assert!(bytemuck::bytes_of(&v).iter().all(|&b| b == 0));
}

/// `GvpeRuntime` 句柄必须与"一个裸指针"逐位同布局。
///
/// 头文件里 `GvpeRuntime` 是零可见字段的不透明 struct（占位成员由
/// `cbindgen.toml` 的 `[export.pre_body]` 注入），Rust 侧对应的是单私有
/// 字段的 `#[repr(C)]` 结构体 —— 两者的**指针级** ABI 必须一致，
/// 即 `*mut GvpeRuntime` 与 `*mut ()` 兼容（这正是各
/// `#[no_mangle]` 入口在 C 侧的 `GvpeRuntime*`）。
#[test]
fn gvpe_runtime_handle_layout_is_one_pointer() {
    use gvpe_ffi::GvpeRuntime;
    assert_eq!(
        std::mem::size_of::<GvpeRuntime>(),
        std::mem::size_of::<*mut core::ffi::c_void>(),
        "GvpeRuntime 应与裸指针同尺寸"
    );
    assert_eq!(
        std::mem::align_of::<GvpeRuntime>(),
        std::mem::align_of::<*mut core::ffi::c_void>(),
        "GvpeRuntime 应与裸指针同对齐"
    );
}

/// `include/gvpe.h` 快照：句柄必须是不透明 struct，私有实现类型不得泄漏。
///
/// 这是"头文件能不能被 C 端正确使用"的机器可验证部分：
/// - `GvpeRuntime` 必须是 `typedef struct GvpeRuntime { ... } GvpeRuntime;`
///   形态。若回退成 `typedef struct RuntimeInner *GvpeRuntime;`,C 端写
///   `GvpeRuntime *rt` 就是二级指针 —— 整条链路静默错位一格。
/// - 任何**非注释**行都不得出现 `RuntimeInner`（私有实现类型）。
#[test]
fn header_gvpe_h_declares_opaque_handle_and_hides_internals() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/include/gvpe.h");
    let header = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("读不到 {path}: {e}（头文件应为入库产物）"));

    assert!(
        header.contains("typedef struct GvpeRuntime {"),
        "GvpeRuntime 应是不透明 struct 的 typedef"
    );
    assert!(
        !header.contains("typedef struct RuntimeInner"),
        "私有类型 RuntimeInner 不得出现在头文件声明中"
    );
    // 逐行检查：非注释行不得出现 RuntimeInner。
    for (i, line) in header.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('*') || trimmed.starts_with("/*") || trimmed.starts_with("//") {
            continue;
        }
        assert!(
            !line.contains("RuntimeInner"),
            "头文件第 {} 行泄漏了私有类型: {line}",
            i + 1
        );
    }
    // 全部 15 个入口都必须在头文件里出现（C 端可见 = 库可用）。
    for sym in [
        "gvpe_ffi_runtime_create",
        "gvpe_ffi_runtime_destroy",
        "gvpe_ffi_step",
        "gvpe_ffi_body_count",
        "gvpe_ffi_body_get_transform",
        "gvpe_ffi_body_set_transform",
        "gvpe_ffi_collision_query",
        "gvpe_ffi_step_advanced",
        "gvpe_ffi_add_body",
        "gvpe_ffi_remove_body",
        "gvpe_ffi_set_gravity",
        "gvpe_ffi_body_set_velocity",
        "gvpe_ffi_body_get_velocity",
        // v0.13: 完整帧循环 + 惯量覆盖。
        "gvpe_ffi_step_world",
        "gvpe_ffi_body_set_inertia",
    ] {
        assert!(
            header.contains(sym),
            "头文件缺少入口声明: {sym}（头文件与 lib.rs 不同步,请重新生成）"
        );
    }
    // v0.13 的两个 POD 与两个上限常量同样必须可见。
    for sym in [
        "typedef struct GvpeWorldStepParams",
        "typedef struct GvpeWorldStepStats",
        "#define GVPE_MAX_WORLD_SUBSTEPS",
        "#define GVPE_MAX_WORLD_ITERATIONS",
        "#define GVPE_ERR_STEP_FAILED",
    ] {
        assert!(
            header.contains(sym),
            "头文件缺少 v0.13 符号: {sym}（头文件与 lib.rs 不同步,请重新生成）"
        );
    }
    // `gvpe_ffi_body_set_inertia` 的第三参数必须是标量指针。cbindgen 若看到
    // Rust 侧的 `*const [f32; 3]` 会生成「指向 3 元数组的指针」—— ABI 相同，
    // 但 C 端传 `float*` 会告警，等于把 Rust 侧的数组类型漏给 C 端。
    //
    // **断言只认「行首即 `int32_t`」的那一行**，不能 `find` 首次出现、也不能
    // 整文件负向匹配:cbindgen 把 doc comment 原样抄进头文件,而本函数的文档
    // 注释里恰好写了两遍这个签名(一次 C 签名示例、一次"为什么用标量指针"的
    // 说明)。按首次出现取会取到文档注释里的那份 —— 我第一版就是这么写的,
    // 结果断言拿注释里的 `const float* inertia`(无空格)去比真声明的
    // `const float *inertia`(有空格),假失败。
    // 同 `GvpeRuntime` 文档注释里记的禁留字符串坑:守护测试不能匹配自己的说明文字。
    let lines: Vec<&str> = header.lines().collect();
    let start = lines
        .iter()
        .position(|l| {
            l.trim_start()
                .starts_with("int32_t gvpe_ffi_body_set_inertia")
        })
        .expect("头文件应有以 `int32_t` 开头的 gvpe_ffi_body_set_inertia 声明行");
    // 声明跨 3 行,逐行拼到第一个 ';' 为止。
    let mut decl = String::new();
    for line in &lines[start..] {
        decl.push_str(line);
        if decl.contains(';') {
            break;
        }
    }
    assert!(
        decl.contains("const float *inertia"),
        "set_inertia 的惯量参数应是 `const float *`（标量指针），实际声明: {decl}"
    );
    assert!(
        !decl.contains("[3]"),
        "set_inertia 的惯量参数不得是数组指针，实际声明: {decl}"
    );
    // mock 注入入口不得出现在生产头文件里。
    assert!(
        !header.contains("gvpe_ffi_mock_"),
        "mock 测试入口不得泄漏进头文件"
    );
}

/// 形状种类常量锚定（C 端 `#define` 与 Rust 常量必须一致）。
#[test]
fn shape_kind_constants_match_documented_values() {
    assert_eq!(GVPE_SHAPE_SPHERE, 0);
    assert_eq!(GVPE_SHAPE_BOX3, 1);
    assert_eq!(GVPE_SHAPE_PLANE, 2);
}

/// C 端错误码常量必须与 [`FfiError::code`] 逐一对齐（防文档/常量漂移）。
#[test]
fn error_code_constants_match_ffi_error_codes() {
    assert_eq!(GVPE_OK, 0);
    assert_eq!(GVPE_ERR_NULL_HANDLE, FfiError::NullHandle.code());
    assert_eq!(GVPE_ERR_DANGLING_HANDLE, FfiError::DanglingHandle.code());
    assert_eq!(GVPE_ERR_EMPTY_RUNTIME, FfiError::EmptyRuntime.code());
    assert_eq!(
        GVPE_ERR_BODY_OUT_OF_BOUNDS,
        FfiError::BodyOutOfBounds { idx: 0, count: 0 }.code()
    );
    assert_eq!(
        GVPE_ERR_CORE,
        FfiError::Core(gvpe_core::CoreError::DescriptorEmpty).code()
    );
    assert_eq!(GVPE_ERR_PANIC, FfiError::Panic.code());
    assert_eq!(GVPE_ERR_UNKNOWN, FfiError::Unknown.code());
    assert_eq!(
        GVPE_ERR_INVALID_ARGUMENT,
        FfiError::InvalidArgument {
            field: "dt",
            value: 0.0
        }
        .code()
    );
    assert_eq!(
        GVPE_ERR_SHAPE_UNSUPPORTED,
        FfiError::ShapeUnsupported.code()
    );
    // v0.13 新增码 10（帧循环内部步骤失败）。
    assert_eq!(
        GVPE_ERR_STEP_FAILED,
        FfiError::StepFailed("solver".to_owned()).code()
    );
    // 码表只增不改:既有 1..=9 不得因新增变体而重编号。
    assert_eq!(GVPE_ERR_NULL_HANDLE, 1);
    assert_eq!(GVPE_ERR_DANGLING_HANDLE, 2);
    assert_eq!(GVPE_ERR_EMPTY_RUNTIME, 3);
    assert_eq!(GVPE_ERR_BODY_OUT_OF_BOUNDS, 4);
    assert_eq!(GVPE_ERR_CORE, 5);
    assert_eq!(GVPE_ERR_PANIC, 6);
    assert_eq!(GVPE_ERR_UNKNOWN, 7);
    assert_eq!(GVPE_ERR_INVALID_ARGUMENT, 8);
    assert_eq!(GVPE_ERR_SHAPE_UNSUPPORTED, 9);
    assert_eq!(GVPE_ERR_STEP_FAILED, 10);
}

// ============================================================================
// B. 错误码矩阵
// ============================================================================

#[test]
fn add_body_null_handle_error() {
    let desc = sphere_desc(0.0);
    assert_eq!(
        gvpe_ffi_add_body(ptr::null_mut(), std::ptr::addr_of!(desc)),
        FfiError::NullHandle.code()
    );
}

#[test]
fn add_body_null_desc_error() {
    let handle = gvpe_ffi_runtime_create();
    assert_eq!(
        gvpe_ffi_add_body(handle, ptr::null()),
        FfiError::NullHandle.code()
    );
    assert_eq!(
        gvpe_ffi_body_count(handle),
        0,
        "失败调用不应改变 body_count"
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn add_body_rejects_unknown_shape_kind() {
    let handle = gvpe_ffi_runtime_create();
    let mut desc = sphere_desc(0.0);
    desc.shape_kind = 42;
    let rc = gvpe_ffi_add_body(handle, std::ptr::addr_of!(desc));
    assert_eq!(
        rc,
        FfiError::InvalidArgument {
            field: "shape_kind",
            value: 42.0
        }
        .code()
    );
    assert_eq!(gvpe_ffi_body_count(handle), 0, "非法 desc 不应落盘");
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn add_body_rejects_non_positive_radius() {
    let handle = gvpe_ffi_runtime_create();
    let mut desc = sphere_desc(0.0);
    desc.shape_params[0] = 0.0;
    assert_eq!(
        gvpe_ffi_add_body(handle, std::ptr::addr_of!(desc)),
        FfiError::InvalidArgument {
            field: "shape_params[0]",
            value: 0.0
        }
        .code()
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn add_body_rejects_nan_translation() {
    let handle = gvpe_ffi_runtime_create();
    let mut desc = sphere_desc(0.0);
    desc.translation[1] = f32::NAN;
    assert_eq!(
        gvpe_ffi_add_body(handle, std::ptr::addr_of!(desc)),
        FfiError::InvalidArgument {
            field: "translation",
            value: f32::NAN
        }
        .code()
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn add_body_rejects_nan_mass() {
    let handle = gvpe_ffi_runtime_create();
    let mut desc = sphere_desc(0.0);
    desc.mass = f32::NAN;
    assert_eq!(
        gvpe_ffi_add_body(handle, std::ptr::addr_of!(desc)),
        FfiError::InvalidArgument {
            field: "mass",
            value: f32::NAN
        }
        .code()
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn add_body_rejects_out_of_range_damping() {
    let handle = gvpe_ffi_runtime_create();
    let mut desc = sphere_desc(0.0);
    desc.linear_damping = 2.0;
    assert_eq!(
        gvpe_ffi_add_body(handle, std::ptr::addr_of!(desc)),
        FfiError::InvalidArgument {
            field: "linear_damping",
            value: 2.0
        }
        .code()
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn remove_body_null_handle_error() {
    assert_eq!(
        gvpe_ffi_remove_body(ptr::null_mut(), 0),
        FfiError::NullHandle.code()
    );
}

#[test]
fn remove_body_out_of_bounds_on_empty_runtime() {
    let handle = gvpe_ffi_runtime_create();
    assert_eq!(
        gvpe_ffi_remove_body(handle, 0),
        FfiError::BodyOutOfBounds { idx: 0, count: 0 }.code()
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn set_gravity_null_handle_error() {
    assert_eq!(
        gvpe_ffi_set_gravity(ptr::null_mut(), 0.0, -9.81, 0.0),
        FfiError::NullHandle.code()
    );
}

#[test]
fn set_gravity_rejects_non_finite_components() {
    let handle = gvpe_ffi_runtime_create();
    assert_eq!(
        gvpe_ffi_set_gravity(handle, f32::NAN, -9.81, 0.0),
        FfiError::InvalidArgument {
            field: "gravity.x",
            value: f32::NAN
        }
        .code()
    );
    assert_eq!(
        gvpe_ffi_set_gravity(handle, 0.0, f32::INFINITY, 0.0),
        FfiError::InvalidArgument {
            field: "gravity.y",
            value: f32::INFINITY
        }
        .code()
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn body_set_velocity_null_args() {
    let handle = gvpe_ffi_runtime_create();
    let v = GvpeVelocity {
        linear: [1.0, 0.0, 0.0],
        angular: [0.0; 3],
    };
    assert_eq!(
        gvpe_ffi_body_set_velocity(ptr::null_mut(), 0, std::ptr::addr_of!(v)),
        FfiError::NullHandle.code()
    );
    assert_eq!(
        gvpe_ffi_body_set_velocity(handle, 0, ptr::null()),
        FfiError::NullHandle.code()
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn body_set_velocity_out_of_bounds_leaves_out_untouched() {
    let handle = gvpe_ffi_runtime_create();
    let idx = add_sphere(handle, 0.0);
    let vel = GvpeVelocity {
        linear: [1.0, 2.0, 3.0],
        angular: [4.0, 5.0, 6.0],
    };
    let bad = idx + 1;
    assert_eq!(
        gvpe_ffi_body_set_velocity(handle, bad, std::ptr::addr_of!(vel)),
        FfiError::BodyOutOfBounds { idx: bad, count: 1 }.code()
    );
    // 越界不得写入入参。
    assert_f32_slice_close(&vel.linear, &[1.0, 2.0, 3.0], "越界时入参不应被改写");
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn body_set_velocity_rejects_non_finite() {
    let handle = gvpe_ffi_runtime_create();
    add_sphere(handle, 0.0);
    let mut v = GvpeVelocity {
        linear: [0.0, f32::NAN, 0.0],
        angular: [0.0; 3],
    };
    assert_eq!(
        gvpe_ffi_body_set_velocity(handle, 0, std::ptr::addr_of!(v)),
        FfiError::InvalidArgument {
            field: "linear.y",
            value: f32::NAN
        }
        .code()
    );
    v.linear = [0.0; 3];
    v.angular[2] = f32::INFINITY;
    assert_eq!(
        gvpe_ffi_body_set_velocity(handle, 0, std::ptr::addr_of!(v)),
        FfiError::InvalidArgument {
            field: "angular.z",
            value: f32::INFINITY
        }
        .code()
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn body_get_velocity_null_args_and_out_of_bounds() {
    let handle = gvpe_ffi_runtime_create();
    add_sphere(handle, 0.0);
    let mut out = GvpeVelocity {
        linear: [0.0; 3],
        angular: [0.0; 3],
    };
    assert_eq!(
        gvpe_ffi_body_get_velocity(ptr::null_mut(), 0, std::ptr::addr_of_mut!(out)),
        FfiError::NullHandle.code()
    );
    assert_eq!(
        gvpe_ffi_body_get_velocity(handle, 0, ptr::null_mut()),
        FfiError::NullHandle.code()
    );
    assert_eq!(
        gvpe_ffi_body_get_velocity(handle, 9, std::ptr::addr_of_mut!(out)),
        FfiError::BodyOutOfBounds { idx: 9, count: 1 }.code()
    );
    gvpe_ffi_runtime_destroy(handle);
}

// ============================================================================
// C. 端到端：add → set_gravity → step → get_transform
// ============================================================================

/// 半隐式 Euler 自由落体的闭式解：`x_n = g * dt^2 * n(n+1)/2`。
fn analytic_drop(g: f32, dt: f32, steps: u32) -> f32 {
    let n = steps as f32;
    g * dt * dt * (n * (n + 1.0) * 0.5)
}

#[test]
fn e2e_gravity_drop_matches_analytic_solution() {
    // 完整生命周期：create → set_gravity → add_body → step × 60 → get_transform。
    let handle = gvpe_ffi_runtime_create();
    assert_eq!(gvpe_ffi_set_gravity(handle, 0.0, -9.81, 0.0), 0);
    assert_eq!(gvpe_ffi_body_count(handle), 0, "建场前为空");
    add_sphere(handle, 0.0);

    let (dt, steps) = (1.0_f32 / 60.0, 60_u32);
    for i in 0..steps {
        assert_eq!(gvpe_ffi_step(handle, dt), 0, "第 {} 步应成功", i + 1);
    }
    let out = read_transform(handle, 0);
    let expected = analytic_drop(-9.81, dt, steps);
    assert!(
        (out.translation[1] - expected).abs() < DROP_TOLERANCE,
        "60 步后 y 应 ≈ {expected}（半隐式 Euler 闭式解）, 实际 {}",
        out.translation[1]
    );
    assert_f32_slice_close(
        &[out.translation[0], out.translation[2]],
        &[0.0, 0.0],
        "x/z 不应变化",
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn e2e_analytic_matches_half_gravity_displacement() {
    // g 取半值 → 位移应减半（x ∝ g 的线性性）。这是对积分器线性性的独立交叉验证:
    // 与解析解比对之外,再验证"改重力真的改积分结果"而非被忽略。
    let run = |g: f32| -> f32 {
        let handle = gvpe_ffi_runtime_create();
        assert_eq!(gvpe_ffi_set_gravity(handle, 0.0, g, 0.0), 0);
        add_sphere(handle, 0.0);
        let dt = 1.0_f32 / 60.0;
        for _ in 0..30 {
            assert_eq!(gvpe_ffi_step(handle, dt), 0);
        }
        let y = read_transform(handle, 0).translation[1];
        gvpe_ffi_runtime_destroy(handle);
        y
    };
    let full = run(-9.81);
    let half = run(-9.81 / 2.0);
    // 半隐式 Euler 的 x_n = g * dt^2 * n(n+1)/2 对 g 线性 → full == 2 * half。
    // 用 `half + half` 而非 `2.0 * half`：指数 2 的缩放在 IEEE 下逐位精确。
    let doubled = half + half;
    assert!(
        (full - doubled).abs() < DROP_TOLERANCE,
        "位移应与 g 成正比: full={full}, 2*half={doubled}"
    );
    // 同时确认两者都等于各自的解析解（防止"两者一起错"导致比值恰好成立）。
    let (dt, steps) = (1.0_f32 / 60.0, 30_u32);
    assert!((full - analytic_drop(-9.81, dt, steps)).abs() < DROP_TOLERANCE);
    assert!((half - analytic_drop(-9.81 / 2.0, dt, steps)).abs() < DROP_TOLERANCE);
}

#[test]
fn e2e_velocity_accumulates_as_n_times_g_dt() {
    // 半隐式 Euler:第 n 步后速度 v_n = g * n * dt。
    let handle = gvpe_ffi_runtime_create();
    let g = -9.81_f32;
    assert_eq!(gvpe_ffi_set_gravity(handle, 0.0, g, 0.0), 0);
    add_sphere(handle, 100.0);
    let dt = 1.0_f32 / 60.0;
    for n in 1..=10_u32 {
        assert_eq!(gvpe_ffi_step(handle, dt), 0);
        let v = read_velocity(handle, 0);
        let expected_v = g * n as f32 * dt;
        assert!(
            (v.linear[1] - expected_v).abs() < 1e-5,
            "第 {n} 步后 v_y 应 ≈ {expected_v}, 实际 {}",
            v.linear[1]
        );
    }
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn e2e_injected_velocity_drives_ballistic_arc() {
    // 注入初速度后:有重力时应是抛物线；关重力时是匀速直线。
    let handle = gvpe_ffi_runtime_create();
    assert_eq!(gvpe_ffi_set_gravity(handle, 0.0, 0.0, 0.0), 0);
    add_sphere(handle, 0.0);
    let v0 = GvpeVelocity {
        linear: [10.0, 0.0, 0.0],
        angular: [0.0; 3],
    };
    assert_eq!(
        gvpe_ffi_body_set_velocity(handle, 0, std::ptr::addr_of!(v0)),
        0
    );
    let dt = 0.1_f32;
    for _ in 0..10 {
        assert_eq!(gvpe_ffi_step(handle, dt), 0);
    }
    let out = read_transform(handle, 0);
    // 10 步 × 0.1s × 10 m/s = 10 m。
    assert_f32_slice_close(
        &out.translation,
        &[10.0, 0.0, 0.0],
        "零重力下应匀速前进 10 m",
    );
    let v = read_velocity(handle, 0);
    assert_f32_slice_close(&v.linear, &[10.0, 0.0, 0.0], "速度应保持不变");
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn e2e_angular_velocity_spins_body_and_stays_unit_quat() {
    // 角速度积分：q 每步半隐式推进后归一化，长度必须恒为 1（不产生 NaN / 漂移）。
    let handle = gvpe_ffi_runtime_create();
    assert_eq!(gvpe_ffi_set_gravity(handle, 0.0, 0.0, 0.0), 0);
    add_sphere(handle, 0.0);
    let v0 = GvpeVelocity {
        linear: [0.0; 3],
        angular: [0.0, 3.0, 0.0],
    };
    assert_eq!(
        gvpe_ffi_body_set_velocity(handle, 0, std::ptr::addr_of!(v0)),
        0
    );
    for _ in 0..120 {
        assert_eq!(gvpe_ffi_step(handle, 1.0 / 60.0), 0);
    }
    let out = read_transform(handle, 0);
    let q = out.rotation;
    // 逐项平方后求和再开方（写成迭代求和以避免 a*b+c 形式触发 suboptimal_flops）。
    let sum_sq: f32 = [q[0] * q[0], q[1] * q[1], q[2] * q[2], q[3] * q[3]]
        .iter()
        .sum();
    let norm = sum_sq.sqrt();
    assert!(
        (norm - 1.0).abs() < 1e-4,
        "旋转 2 秒后四元数应保持单位长度, 实际范数 {norm}"
    );
    assert!(
        q[1].abs() > 0.1,
        "绕 Y 轴自转应产生非平凡 y 分量, 实际 {}",
        q[1]
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn e2e_static_body_ignores_gravity_and_velocity() {
    // mass = 0 → static:重力与注入速度都不应让它移动。
    let handle = gvpe_ffi_runtime_create();
    assert_eq!(gvpe_ffi_set_gravity(handle, 0.0, -9.81, 0.0), 0);
    let mut desc = sphere_desc(5.0);
    desc.mass = 0.0;
    assert_eq!(gvpe_ffi_add_body(handle, std::ptr::addr_of!(desc)), 0);
    let v0 = GvpeVelocity {
        linear: [100.0, 0.0, 0.0],
        angular: [0.0; 3],
    };
    assert_eq!(
        gvpe_ffi_body_set_velocity(handle, 0, std::ptr::addr_of!(v0)),
        0
    );
    for _ in 0..60 {
        assert_eq!(gvpe_ffi_step(handle, 1.0 / 60.0), 0);
    }
    let out = read_transform(handle, 0);
    assert_f32_slice_close(&out.translation, &[0.0, 5.0, 0.0], "static body 不应移动");
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn e2e_multi_body_scene_steps_independently() {
    // 3 个球、不同初始高度 → 同重力下位移相同（相对位移差不变）。
    let handle = gvpe_ffi_runtime_create();
    assert_eq!(gvpe_ffi_set_gravity(handle, 0.0, -9.81, 0.0), 0);
    for y in [0.0_f32, 10.0, 20.0] {
        add_sphere(handle, y);
    }
    assert_eq!(gvpe_ffi_body_count(handle), 3);
    let (dt, steps) = (1.0_f32 / 60.0, 30_u32);
    for _ in 0..steps {
        assert_eq!(gvpe_ffi_step(handle, dt), 0);
    }
    let drop = analytic_drop(-9.81, dt, steps);
    for (i, y0) in [0.0_f32, 10.0, 20.0].iter().enumerate() {
        let idx = u32::try_from(i).expect("索引在 u32 范围内");
        let out = read_transform(handle, idx);
        assert!(
            (out.translation[1] - (y0 + drop)).abs() < DROP_TOLERANCE,
            "body {i} 应落到 {}，实际 {}",
            y0 + drop,
            out.translation[1]
        );
    }
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn e2e_box_and_plane_shapes_are_accepted() {
    // Box3 / Plane 均可入库（Plane 仅在窄相位查询时不被支持）。
    let handle = gvpe_ffi_runtime_create();
    let mut box_desc = sphere_desc(0.0);
    box_desc.shape_kind = GVPE_SHAPE_BOX3;
    box_desc.shape_params = [1.0, 2.0, 3.0, 0.0];
    assert_eq!(
        gvpe_ffi_add_body(handle, std::ptr::addr_of!(box_desc)),
        0,
        "Box3 应被接受"
    );
    let mut plane_desc = sphere_desc(1.0);
    plane_desc.shape_kind = GVPE_SHAPE_PLANE;
    plane_desc.shape_params = [0.0, 1.0, 0.0, 0.0];
    assert_eq!(
        gvpe_ffi_add_body(handle, std::ptr::addr_of!(plane_desc)),
        0,
        "Plane 应被入库"
    );
    assert_eq!(gvpe_ffi_body_count(handle), 2);
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn e2e_damping_flag_decays_injected_velocity() {
    // linear_damping > 0 + GVPE_STEP_FLAG_APPLY_DAMPING → 指数衰减。
    let handle = gvpe_ffi_runtime_create();
    assert_eq!(gvpe_ffi_set_gravity(handle, 0.0, 0.0, 0.0), 0);
    let mut desc = sphere_desc(0.0);
    desc.linear_damping = 0.5;
    assert_eq!(gvpe_ffi_add_body(handle, std::ptr::addr_of!(desc)), 0);
    let v0 = GvpeVelocity {
        linear: [0.0, 4.0, 0.0],
        angular: [0.0; 3],
    };
    assert_eq!(
        gvpe_ffi_body_set_velocity(handle, 0, std::ptr::addr_of!(v0)),
        0
    );
    let dt = 0.1_f32;
    let params = gvpe_ffi::GvpeStepParams {
        dt,
        substeps: 1,
        flags: gvpe_ffi::GVPE_STEP_FLAG_APPLY_DAMPING,
    };
    for _ in 0..5 {
        assert_eq!(
            gvpe_ffi::gvpe_ffi_step_advanced(handle, std::ptr::addr_of!(params)),
            0
        );
    }
    let v = read_velocity(handle, 0);
    let k = 1.0_f32 / (0.5_f32.mul_add(dt, 1.0));
    let expected = 4.0 * k * k * k * k * k;
    assert!(
        (v.linear[1] - expected).abs() < 1e-4,
        "5 步阻尼后 v_y 应 ≈ {expected}, 实际 {}",
        v.linear[1]
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn e2e_full_lifecycle_no_leak() {
    // 50 轮完整建场 / 销毁循环:无 panic、无句柄泄漏症状。
    for _ in 0..50 {
        let handle = gvpe_ffi_runtime_create();
        assert_eq!(gvpe_ffi_set_gravity(handle, 0.0, -9.81, 0.0), 0);
        for y in 0..4 {
            add_sphere(handle, y as f32);
        }
        assert_eq!(gvpe_ffi_remove_body(handle, 1), 0);
        assert_eq!(gvpe_ffi_body_count(handle), 3);
        for _ in 0..10 {
            assert_eq!(gvpe_ffi_step(handle, 1.0 / 60.0), 0);
        }
        gvpe_ffi_runtime_destroy(handle);
    }
}

// ============================================================================
// D. remove_body 索引语义
// ============================================================================

#[test]
fn remove_body_shifts_higher_indices_down() {
    // y = [0, 1, 2, 3];删 idx=1 → y = [0, 2, 3]（保序压缩,不与末尾交换）。
    let handle = gvpe_ffi_runtime_create();
    for y in 0..4 {
        add_sphere(handle, y as f32);
    }
    assert_eq!(gvpe_ffi_remove_body(handle, 1), 0);
    assert_eq!(gvpe_ffi_body_count(handle), 3);
    for (idx, expected_y) in [(0_u32, 0.0_f32), (1, 2.0), (2, 3.0)] {
        let out = read_transform(handle, idx);
        assert!(
            (out.translation[1] - expected_y).abs() <= F32_EPS,
            "压缩后索引 {idx} 应持有 y = {expected_y}, 实际 {}",
            out.translation[1]
        );
    }
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn remove_body_invalidates_old_last_index() {
    // 压缩后原最高索引立即失效。
    let handle = gvpe_ffi_runtime_create();
    for y in 0..3 {
        add_sphere(handle, y as f32);
    }
    assert_eq!(gvpe_ffi_body_count(handle), 3);
    assert_eq!(gvpe_ffi_remove_body(handle, 0), 0);
    assert_eq!(gvpe_ffi_body_count(handle), 2);
    assert_eq!(
        gvpe_ffi_body_get_velocity(handle, 2, ptr::null_mut()),
        FfiError::NullHandle.code(),
        "null 输出指针优先于越界检查（保持既有入口的检查顺序契约）"
    );
    let mut out = GvpeVelocity {
        linear: [0.0; 3],
        angular: [0.0; 3],
    };
    assert_eq!(
        gvpe_ffi_body_get_velocity(handle, 2, std::ptr::addr_of_mut!(out)),
        FfiError::BodyOutOfBounds { idx: 2, count: 2 }.code(),
        "原最高索引 2 应失效"
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn remove_body_out_of_bounds_reports_current_count() {
    let handle = gvpe_ffi_runtime_create();
    for y in 0..2 {
        add_sphere(handle, y as f32);
    }
    assert_eq!(
        gvpe_ffi_remove_body(handle, 5),
        FfiError::BodyOutOfBounds { idx: 5, count: 2 }.code()
    );
    assert_eq!(gvpe_ffi_body_count(handle), 2, "失败的 remove 不应改变集合");
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn remove_all_bodies_then_add_again_yields_dense_indices() {
    // 删空后索引区间回到 [0, 0);再追加仍是稠密的 0 基索引。
    let handle = gvpe_ffi_runtime_create();
    for y in 0..3 {
        add_sphere(handle, y as f32);
    }
    for _ in 0..3 {
        assert_eq!(gvpe_ffi_remove_body(handle, 0), 0, "总是删 0 号即可删空");
    }
    assert_eq!(gvpe_ffi_body_count(handle), 0);
    let idx = add_sphere(handle, 7.0);
    assert_eq!(idx, 0, "删空后新 body 索引从 0 开始");
    let out = read_transform(handle, 0);
    assert!((out.translation[1] - 7.0).abs() <= F32_EPS);
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn remove_body_frees_slot_reused_by_later_add() {
    // 被删槽位被复用时,新 body 的数据必须可正确读回（世代句柄寻址）。
    let handle = gvpe_ffi_runtime_create();
    for y in 0..3 {
        add_sphere(handle, y as f32);
    }
    assert_eq!(gvpe_ffi_remove_body(handle, 1), 0);
    let idx = add_sphere(handle, 42.0);
    assert_eq!(idx, 2);
    assert_eq!(gvpe_ffi_body_count(handle), 3);
    let out = read_transform(handle, idx);
    assert!(
        (out.translation[1] - 42.0).abs() <= F32_EPS,
        "复用槽位后应读到新 body 的数据, 实际 y = {}",
        out.translation[1]
    );
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn remove_body_middle_keeps_remaining_bodies_stepping() {
    // 压缩后 step 仍作用于全部存活 body（descriptor 与索引表同序）。
    let handle = gvpe_ffi_runtime_create();
    assert_eq!(gvpe_ffi_set_gravity(handle, 0.0, -9.81, 0.0), 0);
    for y in 0..3 {
        add_sphere(handle, y as f32);
    }
    assert_eq!(gvpe_ffi_remove_body(handle, 1), 0);
    let dt = 1.0_f32 / 60.0;
    for _ in 0..30 {
        assert_eq!(gvpe_ffi_step(handle, dt), 0);
    }
    let drop = analytic_drop(-9.81, dt, 30);
    for (idx, y0) in [(0_u32, 0.0_f32), (1, 2.0)] {
        let out = read_transform(handle, idx);
        assert!(
            (out.translation[1] - (y0 + drop)).abs() < DROP_TOLERANCE,
            "body {idx} 应按重力下落, 实际 {}",
            out.translation[1]
        );
    }
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn removed_body_no_longer_participates_in_step() {
    // 被删 body 不再下落:比较"删前 step"与"删后 step"新增的位移。
    let handle = gvpe_ffi_runtime_create();
    let dt = 1.0_f32 / 60.0;
    add_sphere(handle, 0.0);
    assert_eq!(gvpe_ffi_step(handle, dt), 0);
    let before = read_transform(handle, 0).translation[1];
    assert_eq!(gvpe_ffi_remove_body(handle, 0), 0);
    assert_eq!(gvpe_ffi_body_count(handle), 0);
    assert_eq!(gvpe_ffi_step(handle, dt), 0, "空集合上 step 仍应成功");
    let mut out = GvpeTransform {
        translation: [0.0; 3],
        rotation: [0.0; 4],
    };
    assert_eq!(
        gvpe_ffi_body_get_transform(handle, 0, std::ptr::addr_of_mut!(out)),
        FfiError::BodyOutOfBounds { idx: 0, count: 0 }.code(),
        "被删 body 的索引不再可读"
    );
    // 记录删前位移作为对照,确认删除确实改变了集合。
    assert!(before < 0.0, "step 后应已下落");
    gvpe_ffi_runtime_destroy(handle);
}

#[test]
fn add_body_after_remove_appends_at_new_tail() {
    // 契约:新 body 索引 = 追加前的 body_count（不填补空洞）。
    let handle = gvpe_ffi_runtime_create();
    for y in 0..3 {
        add_sphere(handle, y as f32);
    }
    assert_eq!(gvpe_ffi_remove_body(handle, 0), 0);
    let idx = add_sphere(handle, 50.0);
    assert_eq!(idx, 2, "追加到尾部 = 当前 body_count");
    assert_eq!(gvpe_ffi_body_count(handle), 3);
    gvpe_ffi_runtime_destroy(handle);
}

// ============================================================================
// E. mock feature 下的新入口
// ============================================================================

/// mock 依赖注入:标记销毁后,新入口应全部返 `DanglingHandle(2)`。
#[cfg(feature = "mock")]
#[test]
fn mock_new_entries_return_dangling_handle_after_mark_destroyed() {
    let handle = gvpe_ffi_runtime_create();
    let desc = sphere_desc(0.0);
    let vel = GvpeVelocity {
        linear: [0.0; 3],
        angular: [0.0; 3],
    };
    let mut out = GvpeVelocity {
        linear: [0.0; 3],
        angular: [0.0; 3],
    };
    // SAFETY: handle 来自 create,仅设置 mock 标志位。
    unsafe { gvpe_ffi::gvpe_ffi_mock_mark_destroyed(handle) };

    let dangling = FfiError::DanglingHandle.code();
    assert_eq!(
        gvpe_ffi_add_body(handle, std::ptr::addr_of!(desc)),
        dangling
    );
    assert_eq!(gvpe_ffi_remove_body(handle, 0), dangling);
    assert_eq!(gvpe_ffi_set_gravity(handle, 0.0, -9.81, 0.0), dangling);
    assert_eq!(
        gvpe_ffi_body_set_velocity(handle, 0, std::ptr::addr_of!(vel)),
        dangling
    );
    assert_eq!(
        gvpe_ffi_body_get_velocity(handle, 0, std::ptr::addr_of_mut!(out)),
        dangling
    );
    gvpe_ffi_runtime_destroy(handle);
}

/// mock 依赖注入:核心错误注入应被新入口透传为 `Core(5)`（one-shot）。
#[cfg(feature = "mock")]
#[test]
fn mock_new_entries_propagate_injected_core_error() {
    let handle = gvpe_ffi_runtime_create();
    // SAFETY: handle 来自 create,仅设置 mock 标志位。
    unsafe { gvpe_ffi::gvpe_ffi_mock_inject_core_error(handle, 0) };
    let desc = sphere_desc(0.0);
    assert_eq!(
        gvpe_ffi_add_body(handle, std::ptr::addr_of!(desc)),
        FfiError::Core(gvpe_core::CoreError::DescriptorEmpty).code()
    );
    // one-shot:第二次调用应正常。
    assert_eq!(
        gvpe_ffi_add_body(handle, std::ptr::addr_of!(desc)),
        0,
        "core 错误注入是 one-shot"
    );
    gvpe_ffi_runtime_destroy(handle);
}

/// mock 依赖注入:panic 注入应被 `catch_unwind` 转成 `Panic(6)`,且状态不被改动。
#[cfg(feature = "mock")]
#[test]
fn mock_new_entries_convert_injected_panic_to_error_code() {
    let handle = gvpe_ffi_runtime_create();
    let before = gvpe_ffi_body_count(handle);
    // SAFETY: handle 来自 create,仅设置 mock 标志位。
    unsafe { gvpe_ffi::gvpe_ffi_mock_panic_on_next(handle) };
    let desc = sphere_desc(0.0);
    assert_eq!(
        gvpe_ffi_add_body(handle, std::ptr::addr_of!(desc)),
        FfiError::Panic.code()
    );
    assert_eq!(
        gvpe_ffi_body_count(handle),
        before,
        "panic 被捕获时不应留下半写状态"
    );
    assert_eq!(
        gvpe_ffi_add_body(handle, std::ptr::addr_of!(desc)),
        0,
        "panic 注入是 one-shot"
    );
    gvpe_ffi_runtime_destroy(handle);
}

/// mock 严格空场景:未被 `add_body` 填充的 runtime 上 `step` 仍按既有契约工作。
#[cfg(feature = "mock")]
#[test]
fn mock_strict_empty_runtime_consistent_with_add_body_api() {
    let handle = gvpe_ffi_runtime_create();
    assert_eq!(gvpe_ffi_body_count(handle), 0);
    // SAFETY: handle 来自 create,仅设置 mock 标志位。
    unsafe { gvpe_ffi::gvpe_ffi_mock_strict_empty_once(handle) };
    assert_eq!(
        gvpe_ffi_step(handle, 1.0 / 60.0),
        FfiError::EmptyRuntime.code(),
        "严格模式下空 runtime 的 step 仍返 EmptyRuntime"
    );
    // 加了 body 后同样的 step 应成功。
    add_sphere(handle, 0.0);
    assert_eq!(gvpe_ffi_step(handle, 1.0 / 60.0), 0);
    gvpe_ffi_runtime_destroy(handle);
}
