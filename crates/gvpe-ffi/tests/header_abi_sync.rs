//! C 头文件 `include/gvpe.h` ↔ Rust 侧 ABI 的**一致性门禁**。
//!
//! ## 这个文件为什么存在
//!
//! `crates/gvpe-ffi/include/gvpe.h` 是**手工维护**的 —— 该 crate **没有**
//! build script、**不走** cbindgen ⇒ **没有任何机制**保证它与 Rust 侧的
//! `GvpeJointDesc` / `GvpeBodyDesc` / ... 保持一致。
//!
//! 既有的 `tests/abi.rs` 钉住的是**Rust 侧**的布局快照(防 Rust 侧 regression),
//! 而**头文件这一侧完全没有被钉住** —— 两边各钉各的,中间那段没人管。
//!
//! 本文件补上那一段:把头文件**解析**出来,按 **C 的对齐规则**算出每个结构体的
//! 尺寸 / 对齐 / 逐字段偏移,再与 Rust 侧逐项比对;同时把头文件里的
//! `GVPE_*` 整型常量与 Rust 侧常量逐个比对。
//!
//! ## 为什么值得单独做一道门禁
//!
//! 头文件是 **C / C# / Unity / Unreal 集成方唯一的 ABI 依据**。
//! 头文件与库不一致时的症状是**运行时的内存踩踏**(C 端按 44 字节的
//! `GvpeJointDesc` 写、库按 56 字节读)—— 而这类问题在 Rust 侧的所有测试里
//! **全绿**,只有在真实集成时才炸。
//!
//! 本批就撞上过这个风险:铰链的 `axis` 字段是**手工**同时加进 Rust 侧与头文件的
//! —— Rust 侧有 ABI 快照测试钉住,头文件侧当时**没有任何东西**钉。
//!
//! ## 口径
//!
//! - 头文件按 **C 的对齐规则**计算:`offset = align_up(cur, align(field))`,
//!   `size = align_up(cur, max_align)`。
//! - `size_t` 取 Rust 的 `size_of::<usize>()`(C 的 `size_t` 与 Rust 的 `usize`
//!   在同一目标上同宽同对齐)⇒ 门禁**跟着目标走**,不写死 8。
//! - 字段名与顺序**两侧必须逐个相同** —— 这本身也是契约(C 端按名字/位置传参)。
//! - 常量只比对**整数值**;头文件里带表达式的(`GVPE_STEP_FLAG_* (1 << 0)`)
//!   按同一条规则求值后再比。

use std::collections::BTreeMap;
use std::mem::{align_of, offset_of, size_of};

use gvpe_ffi::{
    GvpeBodyDesc, GvpeCollisionResult, GvpeJointDesc, GvpeQuery, GvpeRuntime, GvpeStepParams,
    GvpeTransform, GvpeVelocity, GvpeWorldStepParams, GvpeWorldStepStats,
    GVPE_ERR_BODY_OUT_OF_BOUNDS, GVPE_ERR_CORE, GVPE_ERR_DANGLING_HANDLE, GVPE_ERR_EMPTY_RUNTIME,
    GVPE_ERR_INVALID_ARGUMENT, GVPE_ERR_NULL_HANDLE, GVPE_ERR_PANIC, GVPE_ERR_SHAPE_UNSUPPORTED,
    GVPE_ERR_STEP_FAILED, GVPE_ERR_UNKNOWN, GVPE_JOINT_DISTANCE, GVPE_JOINT_FIXED,
    GVPE_JOINT_HINGE, GVPE_JOINT_POINT, GVPE_MAX_WORLD_ITERATIONS, GVPE_MAX_WORLD_SUBSTEPS,
    GVPE_OK, GVPE_SHAPE_BOX3, GVPE_SHAPE_PLANE, GVPE_SHAPE_SPHERE, GVPE_STEP_FLAG_APPLY_DAMPING,
    GVPE_STEP_FLAG_APPLY_GRAVITY,
};

/// 头文件里一个结构体的字段。
#[derive(Debug, Clone)]
struct CField {
    /// 字段名。
    name: String,
    /// C 类型名(已剥离指针标记)。
    ty: String,
    /// 数组长度(非数组为 1)。
    count: usize,
    /// 是否为指针类型。
    is_ptr: bool,
    /// 在结构体里的字节偏移(布局计算填入)。
    offset: usize,
}

/// 头文件里一个结构体的解析结果。
#[derive(Debug, Clone)]
struct CStruct {
    /// 结构体名。
    name: String,
    /// 字段列表(按声明顺序)。
    fields: Vec<CField>,
    /// 按 C 对齐规则算出的字节尺寸。
    size: usize,
    /// 按 C 对齐规则算出的对齐要求。
    align: usize,
}

/// 头文件路径(`CARGO_MANIFEST_DIR` = `crates/gvpe-ffi`)。
fn header_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("include")
        .join("gvpe.h")
}

/// 去掉 C 注释:块注释优先,行注释随后。
///
/// **为什么按字节扫而不是按行替换**:头文件里有大量中文注释与 `/** ... */`
/// 块注释,块注释内部**还会出现** `//`(例如 URL 形态的说明)⇒ 必须先整块
/// 去掉,否则会把块注释的后半截当代码解析。
fn strip_comments(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'/' && i + 1 < bytes.len() {
            if bytes[i + 1] == b'*' {
                i += 2;
                while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(bytes.len());
                out.push(' ');
                continue;
            }
            if bytes[i + 1] == b'/' {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
        }
        // 复制一个完整的 UTF-8 字符(头文件含中文,不能按字节切)。
        let ch = src[i..].chars().next().unwrap_or('\u{0}');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// 把 `v` 按 `a` 向上取整。
const fn align_up(v: usize, a: usize) -> usize {
    v.div_ceil(a) * a
}

/// 解析一个结构体体部里的字段声明。
fn parse_fields(body: &str) -> Vec<CField> {
    let mut fields = Vec::new();
    for line in body.lines() {
        let trimmed = line.trim();
        let Some(decl) = trimmed.strip_suffix(';') else {
            continue;
        };
        let decl = decl.trim();
        let is_ptr = decl.contains('*');
        let decl = decl.replace('*', " ");
        let decl = decl.trim();
        // 拆出数组后缀:`float anchor_a[3]` → `anchor_a` + 3。
        let (base, count) = match decl.split_once('[') {
            Some((b, a)) => {
                let n: usize = a.trim_end_matches(']').trim().parse().unwrap_or(0);
                (b.trim(), n)
            }
            None => (decl, 1),
        };
        let Some((ty, name)) = base.split_once(char::is_whitespace) else {
            continue;
        };
        fields.push(CField {
            name: name.trim().to_owned(),
            ty: ty.trim().to_owned(),
            count,
            is_ptr,
            offset: 0,
        });
    }
    fields
}

/// 按 C 的对齐规则算出结构体的尺寸与逐字段偏移。
fn c_layout(fields: &mut [CField]) -> (usize, usize) {
    let mut cursor = 0usize;
    let mut max_align = 1usize;
    for field in fields.iter_mut() {
        let Some((size, align)) = c_type_layout(field) else {
            continue;
        };
        cursor = align_up(cursor, align);
        field.offset = cursor;
        cursor += size * field.count;
        max_align = max_align.max(align);
    }
    (align_up(cursor, max_align), max_align)
}

/// C 类型的 (字节数, 对齐)—— 只覆盖头文件实际用到的类型。
fn c_type_layout(field: &CField) -> Option<(usize, usize)> {
    if field.is_ptr {
        return Some((size_of::<*const u8>(), align_of::<*const u8>()));
    }
    Some(match field.ty.as_str() {
        "bool" | "char" | "int8_t" | "uint8_t" => (1, 1),
        "int16_t" | "uint16_t" => (2, 2),
        "float" | "int32_t" | "uint32_t" => (4, 4),
        "double" | "int64_t" | "uint64_t" => (8, 8),
        "size_t" => (size_of::<usize>(), align_of::<usize>()),
        _ => return None,
    })
}

/// 解析头文件里的全部 `typedef struct`。
fn parse_structs(src: &str) -> BTreeMap<String, CStruct> {
    let mut map = BTreeMap::new();
    let mut rest = src;
    while let Some(pos) = rest.find("typedef struct ") {
        let after = &rest[pos + "typedef struct ".len()..];
        let name_end = after
            .find(|c: char| c.is_whitespace() || c == '{')
            .unwrap_or(after.len());
        let name = after[..name_end].trim().to_owned();
        let Some(body_start) = after.find('{') else {
            break;
        };
        let body = &after[body_start + 1..];
        let Some(close) = body.find('}') else {
            break;
        };
        let mut fields = parse_fields(&body[..close]);
        let (size, align) = c_layout(&mut fields);
        map.insert(
            name.clone(),
            CStruct {
                name,
                fields,
                size,
                align,
            },
        );
        rest = &body[close + 1..];
    }
    map
}

/// 求值头文件里的整型常量值(支持十进制与 `1 << n` 两种写法)。
fn eval_c_int(raw: &str) -> Option<i64> {
    let v = raw
        .trim()
        .trim_start_matches('(')
        .trim_end_matches(')')
        .trim();
    if let Ok(n) = v.parse::<i64>() {
        return Some(n);
    }
    let (lhs, rhs) = v.split_once("<<")?;
    let l: i64 = lhs.trim().parse().ok()?;
    let r: u32 = rhs.trim().parse().ok()?;
    Some(l << r)
}

/// 解析头文件里的 `#define <名字> <整数值>`。
fn parse_constants(src: &str) -> BTreeMap<String, i64> {
    let mut map = BTreeMap::new();
    for line in src.lines() {
        let Some(rest) = line.trim().strip_prefix("#define ") else {
            continue;
        };
        let mut parts = rest.splitn(2, char::is_whitespace);
        let name = parts.next().unwrap_or_default().trim().to_owned();
        let Some(value) = parts.next() else {
            continue;
        };
        if let Some(v) = eval_c_int(value) {
            map.insert(name, v);
        }
    }
    map
}

/// 头文件内容(去注释后)。
fn header_source() -> String {
    let path = header_path();
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("读不到 C 头文件 {}: {e}", path.display()));
    strip_comments(&raw)
}

/// 比对一个结构体的头文件布局与 Rust 侧布局。
macro_rules! assert_header_struct {
    ($ty:ty, $c_name:literal, [$($field:ident),* $(,)?]) => {{
        let src = header_source();
        let structs = parse_structs(&src);
        let c = structs
            .get($c_name)
            .unwrap_or_else(|| panic!("头文件里没有结构体 `{}`", $c_name));
        assert_eq!(
            c.size,
            size_of::<$ty>(),
            "`{}` 的 C 侧尺寸与 Rust 侧不一致",
            $c_name
        );
        assert_eq!(
            c.align,
            align_of::<$ty>(),
            "`{}` 的 C 侧对齐与 Rust 侧不一致",
            $c_name
        );
        let c_names: Vec<&str> = c.fields.iter().map(|f| f.name.as_str()).collect();
        let rust_names: Vec<&str> = vec![$(stringify!($field)),*];
        assert_eq!(
            c_names, rust_names,
            "`{}` 的字段名或顺序两侧不一致",
            $c_name
        );
        let rust_offsets: Vec<usize> = vec![$(offset_of!($ty, $field)),*];
        for (i, (cf, ro)) in c.fields.iter().zip(rust_offsets.iter()).enumerate() {
            assert_eq!(
                cf.offset, *ro,
                "`{}` 的第 {} 个字段 `{}` 偏移不一致",
                $c_name, i, cf.name
            );
        }
    }};
}

/// 比对一个**不透明**结构体(字段在 Rust 侧私有)的尺寸与对齐。
macro_rules! assert_header_struct_opaque {
    ($ty:ty, $c_name:literal) => {{
        let src = header_source();
        let structs = parse_structs(&src);
        let c = structs
            .get($c_name)
            .unwrap_or_else(|| panic!("头文件里没有结构体 `{}`", $c_name));
        assert_eq!(
            c.size,
            size_of::<$ty>(),
            "`{}` 的 C 侧尺寸与 Rust 侧不一致",
            $c_name
        );
        assert_eq!(
            c.align,
            align_of::<$ty>(),
            "`{}` 的 C 侧对齐与 Rust 侧不一致",
            $c_name
        );
    }};
}

/// 头文件里的每个结构体都必须与 Rust 侧逐字段一致。
#[test]
fn header_struct_layouts_match_rust_side() {
    assert_header_struct!(GvpeTransform, "GvpeTransform", [translation, rotation]);
    assert_header_struct!(GvpeQuery, "GvpeQuery", [body_a, body_b]);
    assert_header_struct!(
        GvpeCollisionResult,
        "GvpeCollisionResult",
        [intersecting, distance, normal, penetration]
    );
    assert_header_struct!(GvpeStepParams, "GvpeStepParams", [dt, substeps, flags]);
    assert_header_struct!(
        GvpeBodyDesc,
        "GvpeBodyDesc",
        [
            shape_kind,
            shape_params,
            translation,
            rotation,
            mass,
            linear_damping
        ]
    );
    assert_header_struct!(GvpeVelocity, "GvpeVelocity", [linear, angular]);
    assert_header_struct!(
        GvpeWorldStepParams,
        "GvpeWorldStepParams",
        [dt, substeps, iterations]
    );
    assert_header_struct!(
        GvpeWorldStepStats,
        "GvpeWorldStepStats",
        [
            substeps,
            broad_phase_pairs,
            contact_manifolds,
            constraint_rows,
            island_count,
            largest_island,
            guard_rollbacks,
            speed_clamps,
            warm_start_hits,
            joint_rows,
            joints_skipped
        ]
    );
    assert_header_struct!(
        GvpeJointDesc,
        "GvpeJointDesc",
        [
            kind,
            body_a,
            body_b,
            anchor_a,
            anchor_b,
            rest_length,
            compliance,
            axis
        ]
    );
}

/// 句柄结构体在 Rust 侧字段私有 ⇒ 只比尺寸与对齐。
#[test]
fn header_opaque_handle_layout_matches_rust_side() {
    assert_header_struct_opaque!(GvpeRuntime, "GvpeRuntime");
}

/// 头文件里的 `GVPE_*` 整型常量必须与 Rust 侧常量逐个一致。
#[test]
fn header_constants_match_rust_side() {
    let src = header_source();
    let consts = parse_constants(&src);
    let cases: Vec<(&str, i64)> = vec![
        ("GVPE_OK", GVPE_OK as i64),
        ("GVPE_ERR_NULL_HANDLE", GVPE_ERR_NULL_HANDLE as i64),
        ("GVPE_ERR_DANGLING_HANDLE", GVPE_ERR_DANGLING_HANDLE as i64),
        ("GVPE_ERR_EMPTY_RUNTIME", GVPE_ERR_EMPTY_RUNTIME as i64),
        (
            "GVPE_ERR_BODY_OUT_OF_BOUNDS",
            GVPE_ERR_BODY_OUT_OF_BOUNDS as i64,
        ),
        ("GVPE_ERR_CORE", GVPE_ERR_CORE as i64),
        ("GVPE_ERR_PANIC", GVPE_ERR_PANIC as i64),
        ("GVPE_ERR_UNKNOWN", GVPE_ERR_UNKNOWN as i64),
        (
            "GVPE_ERR_INVALID_ARGUMENT",
            GVPE_ERR_INVALID_ARGUMENT as i64,
        ),
        (
            "GVPE_ERR_SHAPE_UNSUPPORTED",
            GVPE_ERR_SHAPE_UNSUPPORTED as i64,
        ),
        ("GVPE_ERR_STEP_FAILED", GVPE_ERR_STEP_FAILED as i64),
        (
            "GVPE_STEP_FLAG_APPLY_GRAVITY",
            GVPE_STEP_FLAG_APPLY_GRAVITY as i64,
        ),
        (
            "GVPE_STEP_FLAG_APPLY_DAMPING",
            GVPE_STEP_FLAG_APPLY_DAMPING as i64,
        ),
        ("GVPE_SHAPE_SPHERE", GVPE_SHAPE_SPHERE as i64),
        ("GVPE_SHAPE_BOX3", GVPE_SHAPE_BOX3 as i64),
        ("GVPE_SHAPE_PLANE", GVPE_SHAPE_PLANE as i64),
        ("GVPE_MAX_WORLD_SUBSTEPS", GVPE_MAX_WORLD_SUBSTEPS as i64),
        (
            "GVPE_MAX_WORLD_ITERATIONS",
            GVPE_MAX_WORLD_ITERATIONS as i64,
        ),
        ("GVPE_JOINT_POINT", GVPE_JOINT_POINT as i64),
        ("GVPE_JOINT_DISTANCE", GVPE_JOINT_DISTANCE as i64),
        ("GVPE_JOINT_FIXED", GVPE_JOINT_FIXED as i64),
        ("GVPE_JOINT_HINGE", GVPE_JOINT_HINGE as i64),
    ];
    for (name, rust_value) in cases {
        let header_value = consts
            .get(name)
            .unwrap_or_else(|| panic!("头文件里没有常量 `{name}`"));
        assert_eq!(
            *header_value, rust_value,
            "常量 `{name}` 两侧不一致(头文件 {header_value} vs Rust {rust_value})"
        );
    }
}

/// 解析器自身的**非空洞**检查:头文件里确实有这些结构体、且字段数对得上。
///
/// **为什么要有这条**:上面三条测试都建立在「解析器能找到东西」的前提上 ——
/// 若解析器因为头文件格式变化而**悄悄返回空集**,比对会**空洞地全绿**。
/// 这条把「解析结果非空」本身钉成断言。
#[test]
fn header_parser_finds_every_expected_struct() {
    let src = header_source();
    let structs = parse_structs(&src);
    let expected: Vec<(&str, usize)> = vec![
        ("GvpeRuntime", 1),
        ("GvpeTransform", 2),
        ("GvpeQuery", 2),
        ("GvpeCollisionResult", 4),
        ("GvpeStepParams", 3),
        ("GvpeBodyDesc", 6),
        ("GvpeVelocity", 2),
        ("GvpeWorldStepParams", 3),
        ("GvpeWorldStepStats", 11),
        ("GvpeJointDesc", 8),
    ];
    assert_eq!(
        structs.len(),
        expected.len(),
        "解析到的结构体数不对(头文件里新增/删除了结构体?)"
    );
    for (name, field_count) in expected {
        let c = structs
            .get(name)
            .unwrap_or_else(|| panic!("解析结果里没有结构体 `{name}`"));
        assert_eq!(c.name, *name, "解析出的结构体名与键不一致");
        assert_eq!(
            c.fields.len(),
            field_count,
            "`{name}` 的字段数不对(头文件里新增/删除了字段?)"
        );
        assert!(
            c.size.is_multiple_of(c.align),
            "`{name}` 的尺寸 {size} 不是对齐 {align} 的整数倍",
            size = c.size,
            align = c.align
        );
    }
}
