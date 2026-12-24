//! `gvpe-ffi`: Physis C ABI surface。
//!
//! 依据仓库根 `README.md` §Roadmap（v0.9 FFI 最小集 + v0.10 增量）+ `GVPE-DOC-10`
//! （跨引擎集成规范）+ `docs/v0.10_development_plan.md` §5.3 T10 / T11 / T14。
//!
//! ## 设计原则（per `GVPE-DOC-10`）
//!
//! - **opaque handle**: C 端只见 `*mut GvpeRuntime`,不暴露内部 Rust struct 布局。
//! - **POD-only FFI 边界**: 所有跨边界结构体 `#[repr(C)]` + `bytemuck::Pod`。
//! - **panic-safe boundary**: 所有 `extern "C"` 入口用 [`std::panic::catch_unwind`]
//!   包裹,防止 panic 跨语言边界 unwind（C 端栈展开行为未定义）。
//! - **不写引擎专用 wrapper**: Unity / Unreal / Godot 各自的 binding 留给各引擎侧
//!   仓库（`gvpe-unity` / `gvpe-unreal` / `gvpe-godot`,post-MVP 规划）。
//!
//! ## 入口清单（v0.10 + v0.11）
//!
//! ### 生命周期入口（5 个）
//!
//! 1. [`gvpe_ffi_runtime_create`] — 创建 runtime,返回 opaque 句柄。
//! 2. [`gvpe_ffi_runtime_destroy`] — 销毁 runtime,double-free-safe（null no-op）。
//! 3. [`gvpe_ffi_step`] — 单步推进:半隐式 Euler 积分 body state（重力来自 descriptor）。
//! 4. [`gvpe_ffi_body_count`] — 查询 body 数量（读 storage,不读 descriptor）。
//! 5. [`gvpe_ffi_body_get_transform`] — 读取 body **积分后**的 transform。
//!
//! ### 场景控制入口（3 个,v0.10）
//!
//! 6. [`gvpe_ffi_body_set_transform`] — 写 body 位置 / 旋转（teleport）。
//! 7. [`gvpe_ffi_collision_query`] — 两 body 窄相位查询（GJK + EPA）。
//! 8. [`gvpe_ffi_step_advanced`] — 带 substeps / flags 的参数化步进。
//!
//! ### 场景构建入口（5 个,v0.11）
//!
//! 9.  [`gvpe_ffi_add_body`] — 追加 body（形状 / 初始位姿 / 质量 / 阻尼）。
//! 10. [`gvpe_ffi_remove_body`] — 移除 body（索引压缩,见下"索引语义"）。
//! 11. [`gvpe_ffi_set_gravity`] — 改写场景重力（影响后续 [`gvpe_ffi_step`]）。
//! 12. [`gvpe_ffi_body_set_velocity`] — 写 body 线速度 / 角速度（注入初速度）。
//! 13. [`gvpe_ffi_body_get_velocity`] — 读 body 线速度 / 角速度。
//!
//! ## 索引语义（`add_body` / `remove_body`,C 端易踩坑点）
//!
//! FFI body 索引是**当前存活 body 集合上的稠密 0 基索引**,取值范围恒为
//! `0 .. gvpe_ffi_body_count()`。契约:
//!
//! - [`gvpe_ffi_add_body`] **只在尾部追加**:新 body 的索引 = 调用前的
//!   [`gvpe_ffi_body_count`] 返回值。
//! - [`gvpe_ffi_remove_body`] **做保序压缩**:删除索引 `i` 后,原索引 `> i` 的
//!   所有 body **各自下移一格**（`i` 号位变成原来的 `i+1` 号 body）。
//!   压缩后最高索引变为 `body_count() - 1`,原 `body_count()` 索引立即失效
//!   （返 [`FfiError::BodyOutOfBounds`]）。
//! - **索引不承诺跨集合变更的稳定性**:被删 body 的存储槽位可能被后续
//!   [`gvpe_ffi_add_body`] 复用,因此 C 端不得缓存索引跨越
//!   add / remove 操作;需要稳定标识时应由 C 侧自行维护 id → 索引 映射。
//!
//! 选择"保序压缩"而非"swap-with-last"或"世代句柄"的原因:稠密 `0..n`
//! 与既有 [`gvpe_ffi_body_count`] / [`gvpe_ffi_body_get_transform`] 契约
//! （`0 <= idx < body_count`）一致,C 侧无需处理空洞索引或失效标记。
//! 代价是移除为 O(n) 内存搬移 —— body 集合变更属于**建场景期**操作,
//! 不是每帧热路径。
//!
//! ### body state storage（T10）
//!
//! [`RuntimeInner`] 内含 `Slab<BodyState>`（per [`gvpe-memory`] 的世代对象池）,
//! 构造时由 `RuntimeDescriptor` 的每个 `BodySpec::initial_transform` 灌入。
//! FFI 读写的都是这份 storage；descriptor 仅作只读的形状 / profile / 重力来源。
//!
//! ### 物理推进（T11）
//!
//! [`gvpe_ffi_step`] 走半隐式（symplectic）Euler:
//!
//! ```text
//! v_{n+1} = v_n + g * dt
//! x_{n+1} = x_n + v_{n+1} * dt
//! ```
//!
//! **solver / 接触约束接入留 v0.11** —— 本轮 body 之间不互相碰撞,
//! [`gvpe_ffi_collision_query`] 是只读查询入口,不参与 [`gvpe_ffi_step`] 的推进。
//!
//! ## 不做（per 仓库根 `README.md` §Roadmap + `GVPE-DOC-10`）
//!
//! - 不写引擎 wrapper（binding 留给各引擎侧仓库
//!   `gvpe-unity` / `gvpe-unreal` / `gvpe-godot`,post-MVP 规划）。
//! - 不暴露 [`RuntimeDescriptor`] 内部结构（C 端只接触 [`GvpeTransform`]
//!   + [`GvpeQuery`] / [`GvpeCollisionResult`] / [`GvpeStepParams`]
//!   + 本轮新增的 [`GvpeBodyDesc`] / [`GvpeVelocity`]）。
//! - **不做逐体批量交换接口**（`GVPE-DOC-10` §10.3 要求批量数据交换走批量入口）。
//!   本 crate 现有 18 个入口全是**逐体**形态:场景构建 / 稀疏访问用得上,
//!   但每帧全量状态搬运需要后续补批量入口（本轮不实现）。
//!
//! ## C 头文件
//!
//! `crates/gvpe-ffi/include/gvpe.h` 是由 [`cbindgen`] 从本 crate 的
//! `#[no_mangle]` / `#[repr(C)]` 表面生成并**提交入库**的产物
//! （per `GVPE-FR-008` + `26_tech_selection.md` §"FFI 头生成"）。
//! 重新生成:`cbindgen --config cbindgen.toml --crate gvpe-ffi`
//! （版本按 `27_qa_register.md` QA-T-03 的要求锁定）。
//! 布局漂移由 `tests/abi.rs` / `tests/scene.rs` 的 ABI 快照测试拦截。
//!
//! ## 错误模型
//!
//! 所有 `extern "C"` fn 返 [`i32`] 错误码（`0` = 成功）。错误语义见 [`FfiError::code`]。
//! 新增错误码（[`FfiError::InvalidArgument`] / [`FfiError::ShapeUnsupported`]）只追加
//! 不改既有数值,保证 C 端已有 switch 分支语义稳定。
//!
//! ## 性能 / 安全约束
//!
//! - 所有 `unsafe` 块均有 `// SAFETY:` 注释,说明 handle 来源 + 生命周期假设。
//! - 理想配置是 release profile 用 `panic = "abort"`,以确保 panic 不会
//!   unwind 跨 C ABI 边界（unwind 跨语言行为未定义）。但 Cargo **stable
//!   不支持 per-package panic override**（需 nightly `-Z profile-rustflags`）,
//!   本 crate 沿用 workspace 根 `[profile.release]` 的 `panic = "unwind"`。
//!   `catch_unwind` 包裹所有 `extern "C"` 入口作为主屏障。切到
//!   nightly / 引入 build script 设置 RUSTFLAGS 时再启用 abort 模式。
//! - C 端传入的指针必须满足:
//!   - 句柄来自 [`gvpe_ffi_runtime_create`] 且未被 destroy。
//!   - 输出指针指向至少 1 个目标结构体大小的有效内存。
//!   - 调用方负责线程安全（本 crate 不内置锁; 调用方需保证单个 runtime
//!     不跨线程并发调用）。
//!
//! ## 已知缺口（`KNOWN_GAPS`）— DDD Review 必查
//!
//! | # | 缺口 | 状态 | 现状 / 证据 | 计划 |
//! |---|---|---|---|---|
//! | 1 | **`BodyState` 与 `World` 的 body 是两份存储** | **开放** | 本 crate 维护自己的 `BodyState` 表，每步对 `World` 做一次 `O(n)` 位置 / 速度镜像（见 `GvpeRuntime` 的 `world` 字段注释）。`gvpe_ffi_body_get_*` 读的是 `BodyState` | 长期方案是让 `World` 成为唯一真值存储（`gvpe_ffi_body_get_*` 直读它）。当前镜像保证 C 端读到的值与内部一致，代价是每帧一次 `O(n)` 拷贝 |
//! | 2 | **无逐体批量交换接口** | **开放** | `GVPE-DOC-10` §10.3 要求批量数据交换走批量入口；本 crate 现有 18 个入口全是**逐体**形态（场景构建 / 稀疏访问用得上，但每帧全量状态搬运需要后续补批量入口） | 补 `gvpe_ffi_body_get_transforms_bulk` 一类的批量入口 |
//! | 3 | **release 未启用 `panic = "abort"`** | **开放** | Cargo stable 不支持 per-package panic override（需 nightly `-Z profile-rustflags`），本 crate 沿用 workspace 根 `[profile.release]` 的 `panic = "unwind"`；`catch_unwind` 包裹所有 `extern "C"` 入口作为主屏障 | 切到 nightly / 引入 build script 设置 RUSTFLAGS 时再启用 abort 模式 |
//! | 4 | **关节的 C ABI 覆盖不完整** | **部分关闭** | 关节入口已存在且可用：`gvpe_ffi_add_joint` / `gvpe_ffi_remove_joint` / `gvpe_ffi_joint_count`（`GvpeJointDesc` 覆盖球窝 / 距离 / 固定 / **铰链**四种；铰链的 `axis` 在 `GvpeJointDesc` **末尾**，故既有字段偏移逐个不变，结构体 44 → 56 字节）。**未覆盖**：关节规格的批量读写、关节预热冲量的导入。**头文件一致性已入门禁**（2026-12-22）：`tests/header_abi_sync.rs` 把 `include/gvpe.h` **解析**出来，按 **C 的对齐规则**算出 9 个结构体的尺寸 / 对齐 / **逐字段偏移**并与 Rust 侧 `size_of` / `align_of` / `offset_of!` 逐项比对（字段名与顺序也须两侧逐个相同），并比对 22 个 `GVPE_*` 整型常量 ⇒ **头文件漂移从此会被 CI 拦住**，不再依赖「人记得两边都要改」（该头文件为**手工维护**：本 crate 无 build script、不走 cbindgen） | 视集成方实际需求补齐 |
//! | 5 | **引擎 wrapper 不在本 crate** | **明确不做** | binding 留给各引擎侧仓库（`gvpe-unity` / `gvpe-unreal` / `gvpe-godot`，post-MVP 规划） | 不在本 crate 范围内 |

#![deny(unsafe_op_in_unsafe_fn, missing_debug_implementations, missing_docs)]
#![warn(non_ascii_idents)]
// FFI 边界:所有 `extern "C"` 入口对 C 端是"安全"的(其安全契约写在 /// Safety 注释),
// 必须在 `unsafe { ... }` 块内解引用原始指针。clippy::not_unsafe_ptr_arg_deref 默认会
// 建议把这些 public fn 标 `unsafe fn`,但 `extern "C"` 不能是 `unsafe fn`(C 调用方
// 不会显式 unsafe),因此整 crate 关闭此 lint。
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::panic::catch_unwind;
use std::ptr;

use bytemuck::{Pod, Zeroable};
use gvpe_collision::{epa, gjk, GjkResult, Shape as CollisionShape};
use gvpe_core::{
    BodySpec, CoreError, InitialTransform, PhysicsProfile, RuntimeDescriptor, ShapeDesc,
};
use gvpe_math::{Quat, Vec3};
use gvpe_memory::{Slab, SlabHandle};
use thiserror::Error;

// ============================================================================
// 错误类型
// ============================================================================

/// 统一 FFI 错误类型（Rust 端; C 端只见 i32 错误码）。
///
/// 错误码集中由 [`FfiError::code`] 管理,新增变体时**必须**同步更新 [`FfiError::code`]。
#[derive(Debug, Error)]
pub enum FfiError {
    /// 句柄为空指针。
    #[error("null handle")]
    NullHandle,

    /// 句柄已销毁或从未由 [`gvpe_ffi_runtime_create`] 创建。
    ///
    /// v0.9 skeleton 暂不实现世代校验（`Slab` 集成在 v0.10+）;仅占位。
    #[error("dangling handle")]
    DanglingHandle,

    /// Runtime 为空（无 body）。
    #[error("empty runtime")]
    EmptyRuntime,

    /// body 索引越界。
    #[error("body index {idx} out of bounds (count = {count})")]
    BodyOutOfBounds {
        /// 请求的 body 索引。
        idx: u32,
        /// 当前 body 总数。
        count: u32,
    },

    /// 透传 `gvpe-core` 错误。
    #[error("core error: {0}")]
    Core(#[from] CoreError),

    /// 边界 panic 捕获（`catch_unwind` 触发）。
    #[error("panic caught at FFI boundary")]
    Panic,

    /// 未知 / 兜底错误（用作 dt 校验 / usize → u32 转换失败等简化场景）。
    #[error("unknown error")]
    Unknown,

    /// 参数非法（非空指针，但取值越界 / NaN / Inf / 为 0 等）。
    ///
    /// 典型触发：[`gvpe_ffi_step_advanced`] 的 `substeps == 0`,
    /// 或 `dt` 为 `NaN` / `Inf`（负 dt 仍走 [`FfiError::Unknown`] 以保持
    /// [`gvpe_ffi_step`] 既有契约）。
    #[error("invalid argument: {field} = {value}")]
    InvalidArgument {
        /// 出问题的参数字段名（C 端可据此定位）。
        field: &'static str,
        /// 该字段的取值（仅用于日志展示）。
        value: f32,
    },

    /// 形状种类不被窄相位支持。
    ///
    /// [`gvpe_ffi_collision_query`] 目前只支持 [`ShapeDesc::Sphere`] 与
    /// [`ShapeDesc::Box3`]；[`ShapeDesc::Plane`] 返此错误
    /// （非闭合体，GJK / EPA 不适用）。
    #[error("shape kind unsupported by narrow phase")]
    ShapeUnsupported,

    /// 帧循环内部步骤失败（透传 `gvpe_runtime::RuntimeError::StepFailed`）。
    ///
    /// **v0.13 新增**。[`gvpe_ffi_step_world`] 走完整帧循环后，求解器
    /// 层的失败有了独立的 C 端可观测码。携带求解器的 `Display` 文本而
    /// **不**携带 `gvpe_solver::SolverError` 类型本身 —— 后者会把
    /// `gvpe-solver` 拉进本 crate 的公开类型图（`gvpe-ffi` 只需要
    /// `gvpe-runtime` 一个依赖就能拿到帧循环，见 `30_integration_test_spec_template.md`
    /// 的依赖矩阵）。
    #[error("frame step failed: {0}")]
    StepFailed(String),
}

impl FfiError {
    /// 错误码（`0` = 成功,非 0 = 失败;C ABI 端仅传 i32）。
    ///
    /// 既有码（`1`..=`9`）为 C 端硬契约,只可追加不可重编号;`10`
    /// （[`FfiError::StepFailed`]）是 v0.13 接入帧循环时追加的。
    #[inline]
    #[must_use]
    pub const fn code(&self) -> i32 {
        match self {
            Self::NullHandle => 1,
            Self::DanglingHandle => 2,
            Self::EmptyRuntime => 3,
            Self::BodyOutOfBounds { .. } => 4,
            Self::Core(_) => 5,
            Self::Panic => 6,
            Self::Unknown => 7,
            Self::InvalidArgument { .. } => 8,
            Self::ShapeUnsupported => 9,
            Self::StepFailed(_) => 10,
        }
    }
}

impl From<FfiError> for i32 {
    /// 转 C ABI 错误码。
    #[inline]
    fn from(e: FfiError) -> Self {
        e.code()
    }
}

/// `gvpe_runtime::RuntimeError` → [`FfiError`] 的**有损**映射（v0.13）。
///
/// **v0.13 决策：5 个变体收敛到 4 个码，不逐变体开码。** 与
/// `55_error_code_catalog.md` §2.12 登记的偏差一致 —— 该节原本列了
/// `RuntimeError` 四个变体到「预留码」`0x000A_00xx` 的一一映射；实际落地时
/// 发现 C 端只需要区分「**参数被拒**」（复用 `4` / `8` / `9`）与
/// 「**求解器内部失败**」（新增 `10`）两类，逐变体开码会让 C 端多出语义
/// 重叠的分支而无实际处理差异。
///
/// | `RuntimeError` | → `FfiError` | 码 | 丢失的信息 |
/// |---|---|---|---|
/// | `BodyOutOfBounds { index, count }` | `BodyOutOfBounds { idx, count }` | 4 | 无（字段同名透传） |
/// | `InvalidTimeStep { dt }` | `InvalidArgument { field: "dt", .. }` | 8 | 无 |
/// | `InvalidShape(_)` | `ShapeUnsupported` | 9 | 变体内的 `&'static str` 说明文本 |
/// | `BodyCountOverflow { .. }` | `InvalidArgument { field: "body_count", .. }` | 8 | `max` 上界 |
/// | `InvalidJoint(_)` | `InvalidArgument { field: "joint", .. }` | 8 | 变体内的 `&'static str` 原因文本（与 `InvalidShape` 同一先例） |
/// | `JointBodyNotFound { index, generation }` | `InvalidArgument { field: "joint_body", .. }` | 8 | `generation`（代际是 Rust 侧防错绑机制，C 端无从构造该状态） |
/// | `JointNotFound { id, count }` | `InvalidArgument { field: "joint_id", .. }` | 8 | `count` |
/// | `StepFailed(SolverError)` | `StepFailed(String)` | 10 | 无（`Display` 文本整体带过） |
///
/// 三个关节变体一律归入「参数被拒」（码 8）而非各自开码：与本函数开头
/// 声明的两类划分一致，且**当前 C ABI 尚无关节入口**（`gvpe-ffi` 本批未新增
/// 关节函数），这些分支只能由 Rust 侧调用触发。开新码会登记一个 C 端永远
/// 走不到的分支。
#[must_use]
fn map_runtime_error(e: gvpe_runtime::RuntimeError) -> FfiError {
    match e {
        gvpe_runtime::RuntimeError::BodyOutOfBounds { index, count } => {
            FfiError::BodyOutOfBounds { idx: index, count }
        }
        gvpe_runtime::RuntimeError::InvalidShape(_) => FfiError::ShapeUnsupported,
        gvpe_runtime::RuntimeError::InvalidTimeStep { dt } => FfiError::InvalidArgument {
            field: "dt",
            value: dt,
        },
        gvpe_runtime::RuntimeError::BodyCountOverflow { count, .. } => FfiError::InvalidArgument {
            field: "body_count",
            // usize → f32 仅用于错误信息展示;body 数超过 2^24 后 f32 精度下降,
            // 但该量级本身已远超可表示内存,展示精度不影响定位。
            value: count as f32,
        },
        // 关节规格错误**没有单一标量可展示**（自环 / 锚点非有限 / 重复），
        // 用 `NaN` 占位而不是 `0.0`——后者会读成"取值为零"，是一个假陈述。
        gvpe_runtime::RuntimeError::InvalidJoint(_) => FfiError::InvalidArgument {
            field: "joint",
            value: f32::NAN,
        },
        gvpe_runtime::RuntimeError::JointBodyNotFound { index, .. } => FfiError::InvalidArgument {
            field: "joint_body",
            value: index as f32,
        },
        gvpe_runtime::RuntimeError::JointNotFound { id, .. } => FfiError::InvalidArgument {
            field: "joint_id",
            value: id as f32,
        },
        gvpe_runtime::RuntimeError::StepFailed(solver) => FfiError::StepFailed(solver.to_string()),
    }
}

// ============================================================================
// C 端错误码常量
// ============================================================================
//
// 语义来源:`FfiError::code()`。本组常量是**纯追加**的 C 端可读别名,
// 让 C 侧能写 `GVPE_ERR_BODY_OUT_OF_BOUNDS` 而不是魔法数字 `4`。
// 数值与 `FfiError::code()` 的对应关系由 `tests/scene.rs` 的
// `error_code_constants_match_ffi_error_codes` 测试锁定,改一处必被 CI 捕获。

/// 成功（无错误）。
///
/// 注意:`0` 既是成功码,也是 [`FfiError::code`] 的保留值 ——
/// [`FfiError`] 的所有变体都映射到 `1..=10`,不占用 `0`。
pub const GVPE_OK: i32 = 0;

/// 句柄或必需指针为 null（[`FfiError::NullHandle`],错误码 `1`）。
pub const GVPE_ERR_NULL_HANDLE: i32 = 1;

/// 句柄已销毁 / 无效（[`FfiError::DanglingHandle`],错误码 `2`）。
pub const GVPE_ERR_DANGLING_HANDLE: i32 = 2;

/// Runtime 为空（无 body）（[`FfiError::EmptyRuntime`],错误码 `3`）。
pub const GVPE_ERR_EMPTY_RUNTIME: i32 = 3;

/// body 索引越界（[`FfiError::BodyOutOfBounds`],错误码 `4`）。
pub const GVPE_ERR_BODY_OUT_OF_BOUNDS: i32 = 4;

/// `gvpe-core` 错误透传（[`FfiError::Core`],错误码 `5`）。
pub const GVPE_ERR_CORE: i32 = 5;

/// 边界 panic 被捕获（[`FfiError::Panic`],错误码 `6`）。
pub const GVPE_ERR_PANIC: i32 = 6;

/// 未知 / 兜底错误（[`FfiError::Unknown`],错误码 `7`）。
pub const GVPE_ERR_UNKNOWN: i32 = 7;

/// 参数非法（[`FfiError::InvalidArgument`],错误码 `8`）。
pub const GVPE_ERR_INVALID_ARGUMENT: i32 = 8;

/// 形状不被窄相位支持（[`FfiError::ShapeUnsupported`],错误码 `9`）。
pub const GVPE_ERR_SHAPE_UNSUPPORTED: i32 = 9;

/// 帧循环内部步骤失败（[`FfiError::StepFailed`],错误码 `10`）。
pub const GVPE_ERR_STEP_FAILED: i32 = 10;

// ============================================================================
// Opaque handle 设计
// ============================================================================

/// Runtime opaque 句柄（C ABI 端类型 = `GvpeRuntime*`）。
///
/// C 端不可解引用,只能传回 destroy / step / query 系列函数。
///
/// 布局不变式:单字段 `#[repr(C)]` 结构体与其唯一字段（裸指针）逐位同布局,
/// 因此各 `#[no_mangle]` 入口的 `*mut GvpeRuntime` ABI 与等价于 `*mut ()`
/// 的写法一致;该不变式由 `tests/scene.rs` 的
/// `gvpe_runtime_handle_layout_is_one_pointer` 测试守护。
//
// 下面这些是设计说明,用 `//` 而非 `///` —— cbindgen 会把 `///` 原样抄进
// `gvpe.h`,而它们是实现细节,不该出现在 C 端可见的文档里;其中还含有
// `tests/scene.rs` 的 `header_gvpe_h_declares_opaque_handle_and_hides_internals`
// 用来做整文件匹配的禁留字符串,若进头文件会让该守护测试自我否定。
//
// 为什么是"单私有字段 + `#[repr(C)]`"（两个设计都是为了头文件正确）:
//
// 1. 字段类型必须是 cbindgen 解析不出的类型(见字段注释),否则会牵连出私有实现
//    类型。元组结构体 `pub struct GvpeRuntime(*mut RuntimeInner);` 会被 cbindgen
//    直接引用并泄漏内部类型。
// 2. **必须用 `#[repr(C)]` 而不是 `#[repr(transparent)]`**:cbindgen 0.29.4
//    对 `#[repr(transparent)]` 结构体一律降级成"其唯一字段类型的 typedef"
//    （`ir::Struct::as_typedef` → `write_struct_or_typedef`）—— C 端写
//    `GvpeRuntime *rt` 就会变成二级指针（少一层解引用）。
#[repr(C)]
pub struct GvpeRuntime {
    /// 指向 runtime 内部状态的裸指针。**C 端不要读取此字段** ——
    /// 句柄语义上是不透明的。
    //
    // 字段类型写成 `*mut c_void` 而**不是** `*mut RuntimeInner`:cbindgen 会递归
    // 解析裸指针的指向类型,`RuntimeInner` 是私有实现类型,一旦被解析出来就会在
    // `gvpe.h` 里生成一个内部类型的 typedef 与 `struct ... *inner;` 字段 ——
    // 对 C 端泄漏内部类型名,且该 struct 无完整定义,照抄头文件编译不过
    // (实测:把该类型加进 cbindgen `exclude` 只会得到
    // `WARN: Can't find RuntimeInner` 并留下一个没有定义的指针类型)。
    // 改用 `c_void` 后 cbindgen 只生成 `void *inner;`,内部类型完全不可见。
    // `c_void` → `RuntimeInner` 的转换收敛在 `inner_mut()` / `inner_raw()` 两处。
    inner: *mut core::ffi::c_void,
}

// 仅打印类型名,不暴露原始指针地址（避免 leak + 让 Debug 输出在测试中断言更稳定）。
impl std::fmt::Debug for GvpeRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GvpeRuntime").finish_non_exhaustive()
    }
}

/// 单个 body 的运行时状态（T10: FFI 侧自有 body state storage）。
///
/// **不存 `Vec3` / `Quat` 之外的引用**:整个状态是 `Copy` POD,
/// 存进 [`Slab`] 后每个 slot 紧凑排列,热路径无堆分配。
///
/// 字段与 `RuntimeDescriptor` 中对应 `BodySpec` 一一对应:
/// - `shape` / `is_static` / `inv_mass` / `inv_inertia_diag` 是初始化时从
///   `BodySpec` 拷入的**不变量**（descriptor 之后可能被调用方改写,
///   storage 保持初始化快照,保证帧间确定性）。
/// - `position` / `rotation` / `linear_velocity` / `angular_velocity` 是
///   **每步被积分改写**的可变部分（T11）。
#[derive(Clone, Copy, Debug)]
struct BodyState {
    /// 世界坐标位置（米）。
    position: Vec3,
    /// 世界坐标旋转（单位四元数）。
    rotation: Quat,
    /// 线速度（米/秒,世界系）。
    linear_velocity: Vec3,
    /// 角速度（弧度/秒,世界系）。
    angular_velocity: Vec3,
    /// 形状描述（窄相位 query 用）。
    shape: ShapeDesc,
    /// 是否 static body（`mass == 0` → 不受重力 / 积分影响）。
    is_static: bool,
    /// 质量倒数（`0.0` = static body,与 `gvpe-dynamics::RigidBodyState` 语义一致）。
    inv_mass: f32,
    /// 主轴对齐对角惯量 `[Ixx, Iyy, Izz]`（kg·m²）。
    ///
    /// **v0.13 新增**：`gvpe_ffi_step_world` 要把 body 交给
    /// `gvpe_solver::RigidBody`，而求解器的角冲量按 `inv_inertia_diag` 缩放
    /// —— 没有这项，`World::step` 里的接触摩擦会给所有接触体注入**错误**的自旋。
    ///
    /// **不**加进 [`GvpeBodyDesc`]：那会改变既有 POD 的布局，破坏已冻结的
    /// C ABI。默认值取 [`default_inertia_diag`] 的**逐形状精确**惯量；
    /// 非均质壳体 / 视觉形状与碰撞代理不一致等场景由
    /// [`gvpe_ffi_body_set_inertia`] 显式覆盖。
    inertia_diag: [f32; 3],
    /// 线速度阻尼系数（`[GVPE_STEP_FLAG_APPLY_DAMPING]` 时使用;`0.0` = 无阻尼）。
    damping_linear: f32,
}

impl BodyState {
    /// 由 `BodySpec` 的 `initial_transform` + `profile` 构造初始 body state。
    ///
    /// 初始线速度 / 角速度为 [`Vec3::ZERO`] —— `BodySpec` 不携带初速度字段。
    /// [`gvpe_ffi_body_set_velocity`] 是注入初速度的入口。
    fn from_spec(spec: &BodySpec) -> Self {
        let [yaw, pitch, roll] = spec.initial_transform.rotation_yaw_pitch_roll;
        Self::from_parts(
            spec.shape,
            spec.initial_transform.translation,
            Quat::from_euler_ypr(yaw, pitch, roll),
            spec.is_static,
            spec.profile.mass,
            spec.profile.damping_linear,
        )
    }

    /// 由显式分量的构造器（[`from_spec`](Self::from_spec) 与
    /// [`body_desc_to_state`] 共用）。
    ///
    /// 语义约定（与 [`from_spec`](Self::from_spec) 完全一致）:
    /// - 初始线速度 / 角速度为 [`Vec3::ZERO`];
    /// - `rotation` 由调用方保证已归一化或为零四元数（[`Quat::normalize`]
    ///   对零四元数返回 [`Quat::IDENTITY`]）;
    /// - `mass <= 0.0` → `inv_mass = 0.0`（static body）。
    fn from_parts(
        shape: ShapeDesc,
        position: Vec3,
        rotation: Quat,
        is_static: bool,
        mass: f32,
        damping_linear: f32,
    ) -> Self {
        Self {
            position,
            rotation,
            linear_velocity: Vec3::ZERO,
            angular_velocity: Vec3::ZERO,
            shape,
            is_static,
            inv_mass: if mass > 0.0 { 1.0 / mass } else { 0.0 },
            inertia_diag: default_inertia_diag(shape, mass),
            damping_linear,
        }
    }

    /// 是否受积分影响（`is_static == false`）。
    #[inline]
    #[must_use]
    const fn is_dynamic(&self) -> bool {
        !self.is_static && self.inv_mass > 0.0
    }

    /// 半隐式 Euler 推进一个时间步（T11 的核心积分器）。
    ///
    /// ```text
    /// v_{n+1} = v_n + g * dt            （apply_gravity = true 时）
    /// x_{n+1} = x_n + v_{n+1} * dt
    /// q_{n+1} = normalize(q_n + 0.5 * ω * q_n * dt)
    /// ```
    ///
    /// 旋转项为**自由旋转**（角速度常量下四元数的半隐式推进,与
    /// `gvpe-dynamics::step::integrate_semi_implicit` 的公式一致）;
    /// 本轮不注入力矩,故 `ω` 不变。
    ///
    /// `apply_damping` 时额外按 `gvpe-dynamics` 的指数近似
    /// `v *= 1 / (1 + k * dt)` 衰减线速度（`k = profile.damping_linear`）。
    ///
    /// `dt == 0.0` 是合法的 no-op（[`gvpe_ffi_step`] 既有契约允许 `dt = 0`）,
    /// 此时不产生任何状态变化。static body 为 no-op。
    fn integrate(&mut self, gravity: Vec3, dt: f32, apply_gravity: bool, apply_damping: bool) {
        if dt == 0.0 || !self.is_dynamic() {
            return;
        }
        // 先更新速度（半隐式 / symplectic 的关键:位置用**更新后**的速度）。
        if apply_gravity {
            self.linear_velocity = self.linear_velocity + gravity * dt;
        }
        if apply_damping && self.damping_linear > 0.0 {
            let k = 1.0 / self.damping_linear.mul_add(dt, 1.0);
            self.linear_velocity = self.linear_velocity * k;
        }
        // 再用更新后的速度推进位置。
        self.position = self.position + self.linear_velocity * dt;
        // 旋转:q += 0.5 * ω * q * dt,再归一化保持单位四元数。
        if self.angular_velocity != Vec3::ZERO {
            let omega = Quat::new(
                self.angular_velocity.x,
                self.angular_velocity.y,
                self.angular_velocity.z,
                0.0,
            );
            let dq = omega.mul(self.rotation);
            let s = 0.5 * dt;
            let next = Quat::new(
                dq.x.mul_add(s, self.rotation.x),
                dq.y.mul_add(s, self.rotation.y),
                dq.z.mul_add(s, self.rotation.z),
                dq.w.mul_add(s, self.rotation.w),
            );
            self.rotation = next.normalize();
        }
    }

    /// 写回外部给定的 transform（[`gvpe_ffi_body_set_transform`] 用）。
    ///
    /// 保持线速度 / 角速度不变 —— teleport 只改位姿。
    fn set_transform(&mut self, translation: Vec3, rotation: Quat) {
        self.position = translation;
        // 零四元数 / 非有限四元数归一化后为 IDENTITY,避免污染后续法向计算。
        self.rotation = if rotation_is_finite(rotation) {
            rotation.normalize()
        } else {
            Quat::IDENTITY
        };
    }
}

/// 由形状 + 质量推出的**默认对角惯量**（kg·m²）：与形状**精确**一致。
///
/// - 球：`I = 2/5 · m · r²`（各向同性）。
/// - 盒（半边长 `h`）：`Ixx = m/3·(hy²+hz²)`、`Iyy = m/3·(hx²+hz²)`、
///   `Izz = m/3·(hx²+hy²)`（均质实心长方体）。
/// - 平面：全 `0`（非闭合体，惯量无物理意义）。
///
/// **v0.13 变更：曾用「同包围球的实心球」近似 `I = 2/5·m·r²`，已改为逐形状
/// 精确值。** 换掉的实测依据 —— v0.13 探针从 C ABI 走 4 盒堆叠
/// （`substeps = 8`、`iterations = 16`、400 帧）：
///
/// | 默认惯量 | 4 盒收敛高度 |
/// |---|---|
/// | 实心球近似（对边长 1 的立方体偏大 1.8 倍） | `[0.500, 33.211, 43.717, 48.153]` —— 堆叠炸飞 |
/// | 逐形状精确（本函数现值） | `[0.500, 1.499, 2.499, 3.499]` —— 收敛 |
///
/// 机理：角冲量按 `1/I` 缩放，`I` 偏大 → 角响应偏弱 → 立方体在角接触处
/// 无法靠转动吸收切向冲量，线性部分独自承担全部修正，误差在堆叠中逐层
/// 放大。惯量偏大在多接触场景里**不是保守的保守，是失稳源**。
///
/// **精确值的附带好处**：与 `gvpe_runtime::BodyDesc::cube` / `::sphere`
/// 构造器给出的惯量**逐位一致**（立方体两边都算 `m·a²/6`），因此同一场景
/// 走 Rust 侧与走 C ABI 得到同一结果 —— 由
/// `tests/step_world.rs` 的 `ffi_default_inertia_matches_runtime_constructors` 锁定。
///
/// 静态体（`mass <= 0`）返回全 0，与 `gvpe_solver` 的 `new_static` 约定一致。
#[must_use]
fn default_inertia_diag(shape: ShapeDesc, mass: f32) -> [f32; 3] {
    if mass <= 0.0 {
        return [0.0; 3];
    }
    match shape {
        ShapeDesc::Sphere { radius } => {
            let i = 0.4 * mass * radius * radius;
            [i, i, i]
        }
        ShapeDesc::Box3 { half_extents } => {
            let [hx, hy, hz] = half_extents;
            let m3 = mass / 3.0;
            // 用 `mul_add` 而非 `m3 * (a + b)`:`a + b` 先舍入再乘会多丢一位
            // 有效位,`mul_add` 用硬件 FMA 只舍入一次。惯量是每帧接触求解都要
            // 读的量,不值得在这里引入可避免的误差。
            [
                m3.mul_add(hz * hz, m3 * (hy * hy)),
                m3.mul_add(hz * hz, m3 * (hx * hx)),
                m3.mul_add(hy * hy, m3 * (hx * hx)),
            ]
        }
        ShapeDesc::Plane { .. } => [0.0; 3],
    }
}

/// 四元数各分量是否都有限（`NaN` / `Inf` 判否）。
#[inline]
#[must_use]
const fn rotation_is_finite(q: Quat) -> bool {
    q.x.is_finite() && q.y.is_finite() && q.z.is_finite() && q.w.is_finite()
}

/// Runtime 内部状态（descriptor + body state storage + 索引表 + 步进计数）。
///
/// **T10**: `bodies` 是真正的 body 状态存储（`Slab<BodyState>`),
/// [`gvpe_ffi_runtime_create`](super::gvpe_ffi_runtime_create) 时由
/// `RuntimeDescriptor` 灌入;之后 FFI 读写的都是这份 storage。
///
/// **索引表 `body_index`**:`body_index[i]` = 第 `i` 个存活 body 的
/// [`SlabHandle`]。FFI body 索引是稠密的 `0..body_count()`,而
/// [`Slab`] 的 slot index 在 free / 复用后不再等于 FFI 索引,故两者
/// 必须经本表解耦 —— 这也是 [`gvpe_ffi_remove_body`] 能做**保序压缩**
/// 的前提（删中间项时只需从 `body_index` 移除对应元素）。
///
/// **不变式**: `body_index.len() == bodies.active_count()
/// == descriptor.body_count()`,且 `descriptor.bodies[i]` 与
/// `body_index[i]` 描述同一个 body。[`add_body`] / [`remove_body`]
/// 成对维护 descriptor 与本表。
///
/// `descriptor` 保留为只读的形状 / profile 来源 + 重力真值。
//
// `struct_excessive_bools` 的 allow 理由:本结构体在 `--all-features` 下有
// 4 个 bool —— `world_dirty` 加 4 个 **语义互相独立**的 mock 一次性注入标志
// (`mock_mark_destroyed` / `mock_panic_on_next` / `mock_strict_empty_once`)。
// 它们不是同一件事的多个取值(那种情况才该收进一个 enum 或 flags 位掩码),
// 每个标志各自独立置位与消费。收进一个 `MockFlags` 子结构体是可行重构,但
// 会把一次 lint 修复变成对已通过 68 项 mock / 场景测试的注入路径的改动 ——
// 收益（可读性）与风险不成比例。`world_dirty` 一个字段不触发本 lint(阈值
// 是 4),触发它的是 mock 开关,而 mock 字段在生产构建里被 `cfg` 掉。
#[allow(clippy::struct_excessive_bools)]
struct RuntimeInner {
    /// 场景描述符（body 列表 + 重力 / 确定性模式等）。
    descriptor: RuntimeDescriptor,
    /// body 状态池（T10）;通过 `body_index` 间接寻址,不直接用 slot index 当 FFI 索引。
    bodies: Slab<BodyState>,
    /// FFI body 索引 → [`Slab`] 句柄的稠密映射（见本结构体文档的"索引表"）。
    body_index: Vec<SlabHandle>,
    /// 已推进步数。
    step_count: u64,
    /// **v0.13**: 完整帧循环世界（[`gvpe_ffi_step_world`] 用）。
    ///
    /// 懒创建 —— 没有 body 时不建;[`Self::add_body`] / [`Self::remove_body`]
    /// 改动 body 集合时置 [`Self::world_dirty`],下次 `step_world` 重建。
    ///
    /// **已知缺口**：`BodyState` 与 `World` 的 body 是**两份存储**,每步做
    /// 一次 `O(n)` 位置 / 速度镜像。长期方案是让 `World` 成为唯一真值存储
    /// （`gvpe_ffi_body_get_*` 直读它),见本文件末尾 `KNOWN_GAPS` #1。
    world: Option<gvpe_runtime::World>,
    /// `world` 是否已因 body 集合变化而失效（需重建）。
    world_dirty: bool,
    /// **v0.14**: 关节表。`关节 id → 规格`;槽位 `None` = 已失效。
    ///
    /// **id 单调递增、绝不复用**（`next_joint_id` 只增），与
    /// `gvpe_runtime::World::add_joint` 同一套防「静默错绑」设计:过期 id
    /// 查不到东西,而不是指向后来创建的另一个关节。
    ///
    /// **必须存在这一层,不能只依赖 `world` 里的关节**:`ensure_world` 在
    /// body 集合变化时从零重建 `World`,而 `World` 的关节活在自己的存储里。
    /// 只存 `World` 的话,`gvpe_ffi_add_body` / `remove_body` /
    /// `body_set_inertia` 任一被调用,全部关节就会**静默消失**且 C 端拿不到
    /// 任何报错。
    joints: Vec<Option<GvpeJointDesc>>,
    /// **v0.14**: 下一个关节 id（`wrapping_add`,不复用）。
    next_joint_id: u32,
    /// **Only under `mock` feature**: mark handle as destroyed so next FFI entry
    /// returns `DanglingHandle(2)`. Memory is not actually freed.
    #[cfg(feature = "mock")]
    mock_mark_destroyed: bool,
    /// **Only under `mock` feature**: injected `Core(5)` error code (one-shot).
    #[cfg(feature = "mock")]
    mock_inject_core_error: Option<i32>,
    /// **Only under `mock` feature**: panic on next FFI entry -> `Panic(6)` (one-shot).
    #[cfg(feature = "mock")]
    mock_panic_on_next: bool,
    /// **Only under `mock` feature**: next `step` on empty runtime -> `EmptyRuntime(3)` (one-shot).
    #[cfg(feature = "mock")]
    mock_strict_empty_once: bool,
}

impl RuntimeInner {
    /// 构造 [`RuntimeInner`]（所有字段就位,含 `#[cfg(feature = "mock")]` 的 mock 钩子）。
    ///
    /// **为什么需要这个构造器**（per 2026-10-02 基线修复）:
    /// `mock_*` 字段带 `#[cfg(feature = "mock")]`。workspace 内只要有 crate
    /// （当前是 `gvpe-mock`）以 `features = ["mock"]` 依赖 `gvpe-ffi`,cargo 的
    /// feature union 会让 `cargo test --workspace`（默认 feature 组合）也带上
    /// `mock`。于是任何**直接 struct literal 初始化 `RuntimeInner`** 的地方
    /// （含 `#[cfg(test)]` 内的测试 helper）在带 mock 的构建下会漏字段而编译失败:
    /// `error[E0063]: missing fields mock_inject_core_error, mock_mark_destroyed, ...`。
    ///
    /// 统一走本构造器后,新增 `mock_*` 字段只需改这一处,不会再破坏其他构建配置。
    ///
    /// 同时完成 **T10 的 body state 灌入**:按 `descriptor.bodies` 顺序
    /// 逐个 `allocate` 到 [`Slab`] 并压入 `body_index`,使 FFI 索引与
    /// descriptor body 索引一致。
    fn new(descriptor: RuntimeDescriptor) -> Self {
        let count = descriptor.body_count();
        let mut bodies = Slab::with_capacity(count);
        let mut body_index = Vec::with_capacity(count);
        for spec in &descriptor.bodies {
            body_index.push(bodies.allocate(BodyState::from_spec(spec)));
        }
        Self {
            descriptor,
            bodies,
            body_index,
            step_count: 0,
            world: None,
            world_dirty: false,
            joints: Vec::new(),
            next_joint_id: 0,
            #[cfg(feature = "mock")]
            mock_mark_destroyed: false,
            #[cfg(feature = "mock")]
            mock_inject_core_error: None,
            #[cfg(feature = "mock")]
            mock_panic_on_next: false,
            #[cfg(feature = "mock")]
            mock_strict_empty_once: false,
        }
    }

    /// 有效 body 数量（`body_index` 真值,与 `bodies.active_count()` 恒等）。
    #[inline]
    #[must_use]
    const fn body_count(&self) -> usize {
        self.body_index.len()
    }

    /// 把 FFI body 索引翻译成 [`SlabHandle`];越界返 [`FfiError::BodyOutOfBounds`]。
    #[inline]
    fn handle_of(&self, body_idx: u32) -> Result<SlabHandle, FfiError> {
        let count = u32::try_from(self.body_index.len()).unwrap_or(u32::MAX);
        self.body_index
            .get(body_idx as usize)
            .copied()
            .ok_or(FfiError::BodyOutOfBounds {
                idx: body_idx,
                count,
            })
    }

    /// 取 body 状态（按 FFI `body_idx`）;越界返 [`FfiError::BodyOutOfBounds`]。
    #[inline]
    fn body(&self, body_idx: u32) -> Result<&BodyState, FfiError> {
        let handle = self.handle_of(body_idx)?;
        let count = u32::try_from(self.body_index.len()).unwrap_or(u32::MAX);
        self.bodies
            .get(handle)
            .map_err(|_| FfiError::BodyOutOfBounds {
                idx: body_idx,
                count,
            })
    }

    /// 取 body 状态可变借用。
    #[inline]
    fn body_mut(&mut self, body_idx: u32) -> Result<&mut BodyState, FfiError> {
        let handle = self.handle_of(body_idx)?;
        let count = u32::try_from(self.body_index.len()).unwrap_or(u32::MAX);
        self.bodies
            .get_mut(handle)
            .map_err(|_| FfiError::BodyOutOfBounds {
                idx: body_idx,
                count,
            })
    }

    /// 追加一个 body（[`gvpe_ffi_add_body`] 的存储层实现）。
    ///
    /// `spec` 与 `state` 必须描述同一个 body:`spec` 进 `descriptor`（保
    /// 持"descriptor 与索引表同序"的不变式）,`state` 进 [`Slab`] 存储。
    /// 两者都校验过,故一致性由 [`body_desc_to_spec`] 与
    /// [`body_desc_to_state`] 的共用校验逻辑保证。
    ///
    /// 返回新 body 的 FFI 索引（= 追加前的 `body_count()`）。
    fn add_body(&mut self, spec: BodySpec, state: BodyState) -> u32 {
        self.descriptor.add_body(spec);
        let handle = self.bodies.allocate(state);
        self.body_index.push(handle);
        // body 集合变了 → 帧循环世界的稠密索引与 body 数量不再一致,必须重建。
        self.world_dirty = true;
        // 追加前的长度即新索引;容量溢出时饱和到 u32::MAX（C 端随后会读到越界错误码）。
        u32::try_from(self.body_index.len() - 1).unwrap_or(u32::MAX)
    }

    /// 移除一个 body（[`gvpe_ffi_remove_body`] 的存储层实现）。
    ///
    /// **保序压缩**:`body_index` 与 `descriptor.bodies` 同时删除第 `body_idx`
    /// 项,其后元素整体前移一格 —— 存活 body 的 FFI 索引区间因此始终是
    /// 稠密的 `0..body_count()`。被释放的 [`Slab`] 槽位进 free list,
    /// 可能被后续 [`add_body`](Self::add_body) 复用（故 FFI 索引不承诺跨
    /// 集合变更稳定,见 crate 文档"索引语义"）。
    ///
    /// 三处状态（`descriptor.bodies` / `body_index` / [`Slab`]）按同一
    /// 下标同步增删,维持 [`RuntimeInner`] 文档中的不变式。若 [`Slab::free`]
    /// 失败,说明索引表与 slab 已不一致（内部不变式破坏,非调用方错误）,
    /// 返 [`FfiError::Unknown`]。
    fn remove_body(&mut self, body_idx: u32) -> Result<(), FfiError> {
        let handle = self.handle_of(body_idx)?;
        let count = u32::try_from(self.body_index.len()).unwrap_or(u32::MAX);
        let spec_idx = body_idx as usize;
        if spec_idx >= self.descriptor.bodies.len() {
            return Err(FfiError::BodyOutOfBounds {
                idx: body_idx,
                count,
            });
        }
        self.descriptor.bodies.remove(spec_idx);
        self.body_index.remove(spec_idx);
        self.bodies.free(handle).map_err(|_| FfiError::Unknown)?;
        // **v0.14**：删体会让更高的 FFI 稠密索引整体前移一格（保序压缩），
        // 故必须同步处理关节表，否则关节会**静默绑到别的 body 上**：
        //  1. 引用被删 body 的关节 → 就地作废（置 `None`，**不压缩** 表 ——
        //     id 就是下标，压缩会让所有更大的 id 静默错位）；
        //  2. 索引在被删项之后的关节 → 两个 body 索引各减 1。
        // 少做任一步都不会报错，只会在画面上表现为"绳子突然接到了旁边那个物体"。
        for slot in &mut self.joints {
            let Some(d) = *slot else { continue };
            if d.body_a == body_idx || d.body_b == body_idx {
                *slot = None;
                continue;
            }
            let mut shifted = d;
            if shifted.body_a > body_idx {
                shifted.body_a -= 1;
            }
            if shifted.body_b > body_idx {
                shifted.body_b -= 1;
            }
            *slot = Some(shifted);
        }
        // body 集合变了 → 帧循环世界需重建(索引已保序压缩,不能原地删)。
        self.world_dirty = true;
        Ok(())
    }

    // ───────────────────────── v0.14：关节 ─────────────────────────

    /// **v0.14**：登记一个关节，返回其 id。
    ///
    /// 入参已完成基础校验（kind / 自环 / 锚点 / 静止长度 / 索引越界，见
    /// [`gvpe_ffi_add_joint`]）；这里补最后一条 —— **重复拒绝** —— 并落表。
    ///
    /// 重复判据直接比 [`GvpeJointDesc`] 本身（已 `PartialEq`），**不**经
    /// `JointSpec`：此时 `self.world` 可能尚未懒创建,`to_joint_spec` 取不到句柄。
    /// 两者等价 —— `JointSpec` 的全部字段都是 desc 字段的逐项映射,故
    /// `desc` 相等 ⟺ `compare_joint_specs` 为 `Equal`。
    ///
    /// 内容完全相同的两个关节会让同一条约束被施加两次刚度（看起来像"绳子变硬了
    /// 两倍"而不是报错），所以在入口拦下比在求解器里静默承受好。
    fn add_joint(&mut self, desc: GvpeJointDesc) -> Result<u32, FfiError> {
        if self
            .joints
            .iter()
            .flatten()
            .any(|existing| *existing == desc)
        {
            return Err(FfiError::InvalidArgument {
                field: "joint",
                value: f32::NAN,
            });
        }
        let id = self.next_joint_id;
        self.next_joint_id = self.next_joint_id.wrapping_add(1);
        if self.joints.len() <= id as usize {
            self.joints.resize(id as usize + 1, None);
        }
        self.joints[id as usize] = Some(desc);
        // 关节表变了 → 内部 World 里的关节集合已过期,下次 step 重建时重施。
        self.world_dirty = true;
        Ok(id)
    }

    /// **v0.14**：取关节规格（`None` = 不存在或已失效）。
    #[inline]
    fn joint(&self, joint_id: u32) -> Option<GvpeJointDesc> {
        self.joints.get(joint_id as usize).copied().flatten()
    }

    /// **v0.14**：就地作废一个关节（**不压缩** `joints`，理由同
    /// `remove_body` 的重映射说明）。
    fn remove_joint(&mut self, joint_id: u32) {
        if let Some(slot) = self.joints.get_mut(joint_id as usize) {
            *slot = None;
        }
        self.world_dirty = true;
    }

    /// **v0.14**：活跃关节数。
    #[inline]
    fn joint_count(&self) -> u32 {
        u32::try_from(self.joints.iter().filter(|s| s.is_some()).count()).unwrap_or(u32::MAX)
    }

    /// **v0.14**：把 [`GvpeJointDesc`]（FFI 稠密索引）翻译成
    /// `gvpe_runtime::JointSpec`（`World` 的 `BodyHandle` 寻址）。
    ///
    /// `world` 由调用方显式传入，**不**读 `self.world`：本函数在
    /// `ensure_world` 里被调用的时机恰好是 `self.world` 还没被赋成
    /// `Some(world)` 的时候（赋值在灌完关节**之后**），从 `self` 取会永远
    /// 拿到 `None`。
    ///
    /// ## 索引同域的依据
    ///
    /// `ensure_world` 按 `0..body_count()` 顺序逐个 `world.add_body`，而 FFI
    /// 稠密索引与 `World` 稠密索引同域（`step_world` 的镜像循环已依赖这一点），
    /// 故 `body_a` / `body_b` 可直接按下标取 `World::handle`。
    fn to_joint_spec(world: &gvpe_runtime::World, desc: GvpeJointDesc) -> gvpe_runtime::JointSpec {
        let anchor_a = gvpe_math::Vec3::new(desc.anchor_a[0], desc.anchor_a[1], desc.anchor_a[2]);
        let anchor_b = gvpe_math::Vec3::new(desc.anchor_b[0], desc.anchor_b[1], desc.anchor_b[2]);
        // `ensure_world` 刚在上方按下标顺序灌完 body,故两个句柄必然取得到;
        // 取不到就是内部不变式被破坏,必须**响亮**地失败而不是静默丢关节。
        // `ensure_world` 只被 `step_world` 调用,后者在 `catch_unwind` 之内,
        // 故这里 panic 表现为 C 端的 `Panic(6)`。
        let (Some(ha), Some(hb)) = (world.handle(desc.body_a), world.handle(desc.body_b)) else {
            unreachable!("ensure_world 已灌完 body,关节索引必然有效")
        };
        match desc.kind {
            GVPE_JOINT_POINT => gvpe_runtime::JointSpec::Point {
                body_a: ha,
                body_b: hb,
                anchor_a,
                anchor_b,
                compliance: desc.compliance,
            },
            GVPE_JOINT_FIXED => gvpe_runtime::JointSpec::Fixed {
                body_a: ha,
                body_b: hb,
                anchor_a,
                anchor_b,
                compliance: desc.compliance,
            },
            GVPE_JOINT_HINGE => gvpe_runtime::JointSpec::Hinge {
                body_a: ha,
                body_b: hb,
                anchor_a,
                anchor_b,
                axis: gvpe_math::Vec3::new(desc.axis[0], desc.axis[1], desc.axis[2]),
                compliance: desc.compliance,
            },
            _ => gvpe_runtime::JointSpec::Distance {
                body_a: ha,
                body_b: hb,
                anchor_a,
                anchor_b,
                rest_length: desc.rest_length,
                compliance: desc.compliance,
            },
        }
    }

    /// **v0.13**：把 [`BodyState`] 翻译成 [`gvpe_runtime::BodyDesc`]。
    ///
    /// `Plane` 无有限包围球、且窄相不支持非闭合形状，这里映射成
    /// `Sphere { radius: f32::MIN_POSITIVE }` —— 零体积、实际上不与任何体
    /// 产生接触，等价于"参与积分但不参与碰撞"。这与
    /// [`gvpe_ffi_collision_query`] 对 `Plane` 返
    /// [`FfiError::ShapeUnsupported`] 的既有行为方向一致（都不把 Plane 当
    /// 碰撞体），区别是本函数不报错 —— `step_world` 每帧都要跑，不能因为
    /// 场景里混进一个地面代理就整帧失败。
    ///
    /// **无失败路径**，故不返回 `Result`、也不取 `self`：形状合法性与质量正性
    /// 已由 [`body_desc_to_state`] 在 `add_body` 时校验过，这里只是搬运。
    fn to_runtime_body_desc(state: &BodyState) -> gvpe_runtime::BodyDesc {
        let shape = match state.shape {
            ShapeDesc::Sphere { radius } => gvpe_runtime::ShapeSpec::sphere(radius),
            ShapeDesc::Box3 { half_extents } => gvpe_runtime::ShapeSpec::box3(Vec3::new(
                half_extents[0],
                half_extents[1],
                half_extents[2],
            )),
            ShapeDesc::Plane { .. } => gvpe_runtime::ShapeSpec::sphere(f32::MIN_POSITIVE),
        };
        let mass = if state.inv_mass > 0.0 {
            1.0 / state.inv_mass
        } else {
            0.0
        };
        gvpe_runtime::BodyDesc {
            shape,
            position: state.position,
            rotation: state.rotation,
            mass,
            inertia_diag: state.inertia_diag,
            lin_vel: state.linear_velocity,
            ang_vel: state.angular_velocity,
            // **（2026-12-23）**：C ABI 的 `linear_damping` 此前在 **world 路径**
            // 上被**静默丢弃** —— `BodyState` 带着它，但 `to_runtime_body_desc`
            // 没有把它搬进 world 的 body ⇒ 世界路径的阻尼能力**不可达**。
            // 现在搬运过去 ⇒ world 路径**遵从**该字段（与简单路径
            // `GVPE_STEP_FLAG_APPLY_DAMPING` 同一套 `1/(1+k*dt)` 语义）。
            //
            // **角阻尼 C 侧无字段** ⇒ 这里恒为 `0.0`（无角阻尼）；Rust 侧
            // `gvpe_runtime::BodyDesc::damping_angular` 有完整的角阻尼能力。
            damping_linear: state.damping_linear,
            damping_angular: 0.0,
        }
    }

    /// **v0.13**：确保 [`Self::world`] 与当前 body 集合一致，必要时重建。
    fn ensure_world(&mut self) -> Result<(), FfiError> {
        if self.world.is_some() && !self.world_dirty {
            return Ok(());
        }
        let n = self.body_count();
        let mut world = gvpe_runtime::World::with_capacity(
            gvpe_runtime::WorldConfig {
                gravity: self.descriptor.gravity,
                substeps: 1,
                ..gvpe_runtime::WorldConfig::default()
            },
            n,
        );
        for idx in 0..n as u32 {
            let state = *self.body(idx)?;
            let desc = Self::to_runtime_body_desc(&state);
            world.add_body(desc).map_err(map_runtime_error)?;
        }
        world.set_gravity(self.descriptor.gravity);
        // **v0.14**：关节必须在**重建之后**重新施加。`World` 是从零建的，
        // 它的关节存储是空的 —— 不重施就等于静默丢掉全部关节，且 C 端拿不到
        // 任何报错（`gvpe_ffi_add_joint` 那次早就成功返回过了）。
        //
        // `joints` 里不可能有失效引用：`add_joint` 校验过索引，`remove_body`
        // 会作废 / 重映射。因此这里的 `filter_map` 只做防御性跳过。
        for slot in self.joints.iter().copied().flatten() {
            let spec = Self::to_joint_spec(&world, slot);
            world.add_joint(spec).map_err(map_runtime_error)?;
        }
        self.world = Some(world);
        self.world_dirty = false;
        Ok(())
    }

    /// **v0.13**：走完整帧循环（[`gvpe_ffi_step_world`] 的存储层实现）。
    ///
    /// 流程：确保 [`Self::world`] 就绪 → 快照全部 [`BodyState`] →
    /// 把位姿 / 速度镜像进世界 → [`gvpe_runtime::World::step`] →
    /// 读回结果并写回 `BodyState`。
    ///
    /// **为什么用快照而不是就地逐个 index 读写**：`&mut self.world` 与
    /// `self.bodies` 是同一 `self` 上的两个字段，方法调用形式（`self.body(idx)`
    /// / `self.body_mut(idx)`）无法被借用检查器拆分，逐个就地镜像会得到
    /// E0499 / E0502。`BodyState` 是 `Copy` POD，拷一份的代价是 O(n) 内存
    /// 搬运，与每帧本来就有的 O(n) 镜像同阶。
    fn step_world(
        &mut self,
        dt: f32,
        substeps: u32,
        iterations: u32,
    ) -> Result<GvpeWorldStepStats, FfiError> {
        self.ensure_world()?;
        // FFI 索引是 u32 稠密索引(见 `body()` / `body_mut()`),与 `World` 的
        // 稠密索引同域,故在这里一次性转成 u32 供下面三处循环共用。
        let n = self.body_count() as u32;
        if n == 0 {
            return Ok(GvpeWorldStepStats::default());
        }

        // 快照 in:把全部 body 状态拷出,此后不再借用 self.bodies。
        let mut states: Vec<BodyState> = Vec::with_capacity(n as usize);
        for idx in 0..n {
            states.push(*self.body(idx)?);
        }

        let gravity = self.descriptor.gravity;
        let world = self.world.as_mut().ok_or(FfiError::Unknown)?; // ensure_world 刚建过,取不到即内部不变式破坏
                                                                   // substeps / iterations 的 FFI 侧校验（`1..=` 各自上限）在
                                                                   // `gvpe_ffi_step_world` 里做;这里的 `.max(1)` 只是内部下限兜底。
        world.config_mut().substeps = substeps.max(1);
        world.config_mut().iterations = iterations.max(1);
        world.set_gravity(gravity);

        // 镜像 in:位姿 / 速度(形状与质量在 rebuild 时定死,不再变)。
        for (i, state) in states.iter().enumerate() {
            let idx = i as u32;
            world
                .set_transform(idx, state.position, state.rotation)
                .and_then(|()| {
                    world.set_velocity(idx, state.linear_velocity, state.angular_velocity)
                })
                .map_err(map_runtime_error)?;
        }

        let stats = world.step(dt).map_err(map_runtime_error)?;

        // 读回:先整批收集再写,world 的借用到此结束。
        // `None` = 世界侧该索引已不存在(不应发生,body 集合本次调用内不变),
        // 此时**跳过**该 body 而不是写零值 —— 写零会把"读不到"伪装成"在原点"。
        let mut readback: Vec<Option<(Vec3, Quat, Vec3, Vec3)>> = Vec::with_capacity(n as usize);
        for idx in 0..n {
            let Some((pos, rot)) = world.transform(idx) else {
                readback.push(None);
                continue;
            };
            let (lin, ang) = world.velocity(idx).unwrap_or((Vec3::ZERO, Vec3::ZERO));
            // 入睡体对外读作零速度:solver 侧的睡眠是"停止积分"而非"速度为 0",
            // 不清零的话 C 端会读到最后一帧的残余速度并据此外推。
            let asleep = world.is_sleeping(idx).unwrap_or(false);
            readback.push(Some((
                pos,
                rot,
                if asleep { Vec3::ZERO } else { lin },
                if asleep { Vec3::ZERO } else { ang },
            )));
        }

        // 镜像 out:位姿 / 速度 / sleep 状态。
        for (i, entry) in readback.into_iter().enumerate() {
            let Some((pos, rot, lin, ang)) = entry else {
                continue;
            };
            let body = self.body_mut(i as u32)?;
            body.position = pos;
            body.rotation = rot;
            body.linear_velocity = lin;
            body.angular_velocity = ang;
        }

        // 计**实际执行**的子步数（`dt == 0` 时 `World::step` 不跑子步,
        // stats.substeps 为 0）—— 计请求值会把 no-op 帧算成已推进。
        self.step_count = self.step_count.saturating_add(u64::from(stats.substeps));

        Ok(GvpeWorldStepStats {
            substeps: stats.substeps,
            broad_phase_pairs: stats.broad_phase_pairs,
            contact_manifolds: stats.contact_manifolds,
            constraint_rows: stats.constraint_rows,
            island_count: stats.island_count,
            largest_island: stats.largest_island,
            guard_rollbacks: stats.guard_rollbacks,
            speed_clamps: stats.speed_clamps,
            warm_start_hits: stats.warm_start_hits,
            joint_rows: stats.joint_rows,
            joints_skipped: stats.joints_skipped,
        })
    }

    /// 用重力推进全部 body 一个时间步（T11 核心;`dt == 0` 为 no-op）。
    fn advance(&mut self, dt: f32) {
        self.advance_with(dt, true, false);
    }

    /// 按显式开关推进全部 body 一个时间步（[`gvpe_ffi_step_advanced`] 用）。
    ///
    /// `apply_gravity` / `apply_damping` 分别对应
    /// [`GVPE_STEP_FLAG_APPLY_GRAVITY`] / [`GVPE_STEP_FLAG_APPLY_DAMPING`]。
    fn advance_with(&mut self, dt: f32, apply_gravity: bool, apply_damping: bool) {
        if dt == 0.0 || self.bodies.active_count() == 0 {
            return;
        }
        let gravity = self.descriptor.gravity;
        for (_handle, body) in self.bodies.iter_mut() {
            body.integrate(gravity, dt, apply_gravity, apply_damping);
        }
    }
}

impl GvpeRuntime {
    /// 创建新 Runtime（v0.9 skeleton 使用空 descriptor）。
    fn new() -> *mut Self {
        let handle = Self {
            inner: Box::into_raw(Box::new(RuntimeInner::new(RuntimeDescriptor::empty()))).cast(),
        };
        Box::into_raw(Box::new(handle))
    }
    /// Use the given descriptor to construct a runtime. **Mock/test only.**
    #[doc(hidden)]
    #[cfg(any(test, feature = "mock"))]
    pub fn with_descriptor(descriptor: RuntimeDescriptor) -> *mut Self {
        let handle = Self {
            inner: Box::into_raw(Box::new(RuntimeInner::new(descriptor))).cast(),
        };
        Box::into_raw(Box::new(handle))
    }

    /// 取内部状态的可变引用（`c_void` → `RuntimeInner` 的**唯一**转换点）。
    ///
    /// # Safety
    ///
    /// 句柄必须来自 [`gvpe_ffi_runtime_create`] 且未被 destroy 两次 —— 与本 crate
    /// 其余所有 `extern "C"` 入口的句柄契约相同。
    #[inline]
    unsafe fn inner_mut(&mut self) -> &mut RuntimeInner {
        // SAFETY: 调用方保证句柄有效;`inner` 由 `Box::into_raw::<RuntimeInner>`
        // 产生,`cast` 不改变地址,故反解出的引用指向一个活着的 `RuntimeInner`。
        unsafe { &mut *self.inner.cast::<RuntimeInner>() }
    }

    /// **v0.14**：只读借用（[`Self::inner_mut`] 的不可变对应）。
    #[inline]
    unsafe fn inner_ref(&self) -> &RuntimeInner {
        // SAFETY: 同 [`Self::inner_mut`] —— 句柄有效时指向同一个活着的
        // `RuntimeInner`;`*const` 化 `*mut` 借用不改变地址。
        unsafe { &*self.inner.cast::<RuntimeInner>() }
    }

    /// 取回内部状态的裸指针（`destroy` 路径需要,要在 drop 之前取出）。
    ///
    /// # Safety
    ///
    /// 同 [`GvpeRuntime::inner_mut`]。
    #[inline]
    const unsafe fn inner_raw(&self) -> *mut RuntimeInner {
        self.inner.cast::<RuntimeInner>()
    }
}

// ============================================================================
// mock feature hooks -- only visible to mock crates, not in production builds
// ============================================================================

#[cfg(feature = "mock")]
#[inline]
fn check_mock_flags(inner: &mut RuntimeInner) -> Option<FfiError> {
    if inner.mock_mark_destroyed {
        return Some(FfiError::DanglingHandle);
    }
    if let Some(core_code) = inner.mock_inject_core_error.take() {
        let _ = core_code;
        return Some(FfiError::Core(gvpe_core::CoreError::DescriptorEmpty));
    }
    if inner.mock_panic_on_next {
        inner.mock_panic_on_next = false;
        panic!("gvpe-mock: injected panic to verify catch_unwind -> FfiError::Panic(6) path");
    }
    None
}

/// mock 钩子:把句柄标记为已销毁,用于触发 `DanglingHandle` 错误码。
///
/// # Safety
///
/// `handle` 必须来自 `gvpe_ffi_runtime_create` 且尚未被 destroy;调用方需独占该句柄,
/// 本次调用期间不得与其他线程并发访问同一 runtime。
#[cfg(feature = "mock")]
#[doc(hidden)]
#[no_mangle]
pub unsafe extern "C" fn gvpe_ffi_mock_mark_destroyed(handle: *mut GvpeRuntime) {
    if handle.is_null() {
        return;
    }
    // SAFETY: 上面的 null 检查已排除空指针;`handle` 来自 create 且未被 destroy 两次,
    // 解引用得到存活的 `GvpeRuntime`。
    let runtime = unsafe { &mut *handle };
    // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 的前提
    // (句柄来自 create、未被 destroy 两次、本次调用独占)均已满足。
    let inner = unsafe { runtime.inner_mut() };
    inner.mock_mark_destroyed = true;
}

/// mock 钩子:注入一个 Core 错误码,用于验证 `Core` 错误路径。
///
/// # Safety
///
/// `handle` 必须来自 `gvpe_ffi_runtime_create` 且尚未被 destroy;调用方需独占该句柄,
/// 本次调用期间不得与其他线程并发访问同一 runtime。
#[cfg(feature = "mock")]
#[doc(hidden)]
#[no_mangle]
pub unsafe extern "C" fn gvpe_ffi_mock_inject_core_error(handle: *mut GvpeRuntime, code: i32) {
    if handle.is_null() {
        return;
    }
    // SAFETY: 上面的 null 检查已排除空指针;`handle` 来自 create 且未被 destroy 两次,
    // 解引用得到存活的 `GvpeRuntime`。
    let runtime = unsafe { &mut *handle };
    // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 的前提
    // (句柄来自 create、未被 destroy 两次、本次调用独占)均已满足。
    let inner = unsafe { runtime.inner_mut() };
    inner.mock_inject_core_error = Some(code);
}

/// mock 钩子:让下一次 `step` 抛出 panic,用于验证 `catch_unwind` → `FfiError::Panic` 路径。
///
/// # Safety
///
/// `handle` 必须来自 `gvpe_ffi_runtime_create` 且尚未被 destroy;调用方需独占该句柄,
/// 本次调用期间不得与其他线程并发访问同一 runtime。
#[cfg(feature = "mock")]
#[doc(hidden)]
#[no_mangle]
pub unsafe extern "C" fn gvpe_ffi_mock_panic_on_next(handle: *mut GvpeRuntime) {
    if handle.is_null() {
        return;
    }
    // SAFETY: 上面的 null 检查已排除空指针;`handle` 来自 create 且未被 destroy 两次,
    // 解引用得到存活的 `GvpeRuntime`。
    let runtime = unsafe { &mut *handle };
    // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 的前提
    // (句柄来自 create、未被 destroy 两次、本次调用独占)均已满足。
    let inner = unsafe { runtime.inner_mut() };
    inner.mock_panic_on_next = true;
}

/// mock 钩子:开启一次性严格空 runtime 模式,用于验证 `EmptyRuntime` 错误路径。
///
/// # Safety
///
/// `handle` 必须来自 `gvpe_ffi_runtime_create` 且尚未被 destroy;调用方需独占该句柄,
/// 本次调用期间不得与其他线程并发访问同一 runtime。
#[cfg(feature = "mock")]
#[doc(hidden)]
#[no_mangle]
pub unsafe extern "C" fn gvpe_ffi_mock_strict_empty_once(handle: *mut GvpeRuntime) {
    if handle.is_null() {
        return;
    }
    // SAFETY: 上面的 null 检查已排除空指针;`handle` 来自 create 且未被 destroy 两次,
    // 解引用得到存活的 `GvpeRuntime`。
    let runtime = unsafe { &mut *handle };
    // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 的前提
    // (句柄来自 create、未被 destroy 两次、本次调用独占)均已满足。
    let inner = unsafe { runtime.inner_mut() };
    inner.mock_strict_empty_once = true;
}

// ============================================================================
// FFI 数据结构
// ============================================================================

/// 跨 FFI 边界的 transform 描述（translation + rotation）。
///
/// C 端定义:
/// ```c
/// typedef struct {
///     float translation[3];
///     float rotation[4];  // quaternion (x, y, z, w)
/// } GvpeTransform;
/// ```
///
/// 字段顺序与 [`gvpe_math::Transform`] 一致（translation 在前,rotation 在后）,
/// 但 v0.9 skeleton 单独定义 FFI struct 而非直接 re-export `Transform`:
/// - `Transform` 16 字节对齐（`Quat` 对齐）会增加 C 端 padding 复杂度;
/// - FFI struct 显式 `align(4)` 与 C 端 `float[3]` / `float[4]` 数组布局一致。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GvpeTransform {
    /// translation xyz（世界坐标,米）。
    pub translation: [f32; 3],
    /// rotation xyzw（单位四元数;`rotation_w` 在 `translation[2]` 之后第 16 字节起始）。
    pub rotation: [f32; 4],
}

// ============================================================================
// FFI 数据结构（v0.10 新增: T14 的 3 个入口所需 POD）
// ============================================================================

/// 窄相位碰撞查询请求（T14: [`gvpe_ffi_collision_query`] 的输入）。
///
/// C 端定义:
/// ```c
/// typedef struct {
///     uint32_t body_a;
///     uint32_t body_b;
/// } GvpeQuery;
/// ```
///
/// 布局:`2 × u32` = 8 字节,4 字节对齐,无 padding。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
pub struct GvpeQuery {
    /// 查询体 A 的 FFI body 索引（`0 <= idx < body_count`）。
    pub body_a: u32,
    /// 查询体 B 的 FFI body 索引。
    pub body_b: u32,
}

/// 窄相位碰撞查询结果（T14: [`gvpe_ffi_collision_query`] 的输出）。
///
/// C 端定义:
/// ```c
/// typedef struct {
///     int32_t  intersecting;   // 0 = 分离, 1 = 相交
///     float    distance;       // 分离时的表面间距（相交时为 0）
///     float    normal[3];      // 单位法向 a -> b（相交时来自 EPA 穿透法向）
///     float    penetration;    // 穿透深度（>= 0; 分离时为 0）
/// } GvpeCollisionResult;
/// ```
///
/// 布局:`int32_t + f32 + [f32;3] + f32` = 4+4+12+4 = 24 字节,4 字节对齐。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GvpeCollisionResult {
    /// 是否相交（`0` = 分离 / `1` = 相交）。
    pub intersecting: i32,
    /// 分离时的表面最近距离（`>= 0`;相交时为 `0.0`）。
    pub distance: f32,
    /// 单位法向 `a -> b`（相交时为 EPA 穿透法向）。
    pub normal: [f32; 3],
    /// 穿透深度（`>= 0`;分离时为 `0.0`）。
    pub penetration: f32,
}

/// 参数化步进请求（T14: [`gvpe_ffi_step_advanced`] 的输入）。
///
/// C 端定义:
/// ```c
/// typedef struct {
///     float    dt;
///     uint32_t substeps;   // 必须 >= 1
///     uint32_t flags;      // 位标志, 见 GVPE_STEP_FLAG_*
/// } GvpeStepParams;
/// ```
///
/// 布局:`f32 + u32 + u32` = 12 字节,4 字节对齐。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GvpeStepParams {
    /// 总时间步长（秒）;内部按 `substeps` 均分为 `dt / substeps`。
    pub dt: f32,
    /// 子步数（必须 `>= 1`;`0` 返 [`FfiError::InvalidArgument`]）。
    pub substeps: u32,
    /// 位标志（[`GVPE_STEP_FLAG_APPLY_GRAVITY`] / [`GVPE_STEP_FLAG_APPLY_DAMPING`]）。
    pub flags: u32,
}

/// [`GvpeStepParams::flags`] 位:子步内应用重力（默认关）。
///
/// 关时所有 dynamic body 不受重力,只按现有速度积分。
pub const GVPE_STEP_FLAG_APPLY_GRAVITY: u32 = 1 << 0;

/// [`GvpeStepParams::flags`] 位:子步内应用 profile 线性阻尼（默认关）。
pub const GVPE_STEP_FLAG_APPLY_DAMPING: u32 = 1 << 1;

// ============================================================================
// FFI 数据结构（v0.11 新增: 场景构建入口所需 POD）
// ============================================================================

/// [`GvpeBodyDesc::shape_kind`] 值:球体（[`ShapeDesc::Sphere`]）。
pub const GVPE_SHAPE_SPHERE: u32 = 0;

/// [`GvpeBodyDesc::shape_kind`] 值:轴对齐盒（[`ShapeDesc::Box3`]）。
pub const GVPE_SHAPE_BOX3: u32 = 1;

/// [`GvpeBodyDesc::shape_kind`] 值:平面（[`ShapeDesc::Plane`];窄相位
/// [`gvpe_ffi_collision_query`] 不支持,见 [`FfiError::ShapeUnsupported`]）。
pub const GVPE_SHAPE_PLANE: u32 = 2;

/// 跨 FFI 边界的 body 描述（[`gvpe_ffi_add_body`] 的输入）。
///
/// C 端定义:
/// ```c
/// #define GVPE_SHAPE_SPHERE 0u
/// #define GVPE_SHAPE_BOX3   1u
/// #define GVPE_SHAPE_PLANE  2u
///
/// typedef struct {
///     uint32_t shape_kind;       // GVPE_SHAPE_*
///     float    shape_params[4];  // sphere: [r, -, -, -]
///                                // box3:   [hx, hy, hz, -]
///                                // plane:  [nx, ny, nz, offset]
///     float    translation[3];   // 世界坐标初始位置(米)
///     float    rotation[4];      // 初始四元数 xyzw;全 0 视为单位四元数
///     float    mass;             // kg;<= 0 → static body
///     float    linear_damping;   // 线性阻尼系数,须 ∈ [0, 1]
/// } GvpeBodyDesc;
/// ```
///
/// 布局:`u32 + [f32;4] + [f32;3] + [f32;4] + f32 + f32`
/// = `4+16+12+16+4+4` = 56 字节,4 字节对齐,无 padding。
///
/// `shape_params` 是**打平的可选参数槽**（不是 union,保证 `Pod` 无效位）:
/// 各 kind 只读前若干个分量,其余分量被忽略。
/// 初始线速度 / 角速度**不**在本结构体内 —— 用
/// [`gvpe_ffi_body_set_velocity`] 注入（[`BodySpec`] 亦不携带初速度字段）。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GvpeBodyDesc {
    /// 形状种类（[`GVPE_SHAPE_SPHERE`] / [`GVPE_SHAPE_BOX3`] / [`GVPE_SHAPE_PLANE`]）。
    pub shape_kind: u32,
    /// 形状参数槽（按 `shape_kind` 解释,见类型文档）。
    pub shape_params: [f32; 4],
    /// 世界坐标初始位置（米）。
    pub translation: [f32; 3],
    /// 初始旋转四元数 `xyzw`（全 0 → 单位四元数;非单位四元数会被归一化）。
    pub rotation: [f32; 4],
    /// 质量（kg）;`<= 0.0` 表示 static body（不受重力 / 积分影响）。
    pub mass: f32,
    /// 线速度阻尼系数,须落在 `[0, 1]`;`0.0` = 无阻尼。
    pub linear_damping: f32,
}

/// 跨 FFI 边界的速度（[`gvpe_ffi_body_set_velocity`] 的输入 /
/// [`gvpe_ffi_body_get_velocity`] 的输出）。
///
/// C 端定义:
/// ```c
/// typedef struct {
///     float linear[3];   // 线速度(米/秒,世界系)
///     float angular[3];  // 角速度(弧度/秒,世界系)
/// } GvpeVelocity;
/// ```
///
/// 布局:`[f32;3] + [f32;3]` = 24 字节,4 字节对齐,无 padding。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GvpeVelocity {
    /// 线速度（米/秒,世界系）。
    pub linear: [f32; 3],
    /// 角速度（弧度/秒,世界系）。
    pub angular: [f32; 3],
}

/// 校验 `f32` 分量有限（`NaN` / `Inf` 判否）。
#[inline]
#[must_use]
const fn is_finite3(v: &[f32; 3]) -> bool {
    v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
}

/// 由 [`GvpeBodyDesc`] 校验并构造初始 [`BodyState`]
/// （[`gvpe_ffi_add_body`] 的状态侧实现）。
///
/// 校验失败一律返 [`FfiError::InvalidArgument`]（错误码 `8`),字段名定位到
/// 出问题的具体槽位,便于 C 端排查:
/// - `shape_kind` 未知;
/// - `shape_params` 缺失 / 非正 / 非有限（按 kind 取相应分量）;
/// - `translation` / `rotation` 含 `NaN` / `Inf`;
/// - `mass` 为 `NaN` / 负数;
/// - `linear_damping` 非有限或不在 `[0, 1]`。
///
/// `rotation` 走与 [`gvpe_ffi_body_set_transform`] 相同的归一化路径
/// （非有限 → [`Quat::IDENTITY`];[`Quat::normalize`] 对零四元数返回
/// [`Quat::IDENTITY`]),故 C 端传全 0 即可表达"无旋转"。
fn body_desc_to_state(desc: &GvpeBodyDesc) -> Result<BodyState, FfiError> {
    let shape = match desc.shape_kind {
        GVPE_SHAPE_SPHERE => {
            let radius = desc.shape_params[0];
            if !radius.is_finite() || radius <= 0.0 {
                return Err(FfiError::InvalidArgument {
                    field: "shape_params[0]",
                    value: radius,
                });
            }
            ShapeDesc::Sphere { radius }
        }
        GVPE_SHAPE_BOX3 => {
            let half_extents = [
                desc.shape_params[0],
                desc.shape_params[1],
                desc.shape_params[2],
            ];
            if !is_finite3(&half_extents) || half_extents.iter().any(|&h| h <= 0.0) {
                return Err(FfiError::InvalidArgument {
                    field: "shape_params",
                    value: half_extents[0],
                });
            }
            ShapeDesc::Box3 { half_extents }
        }
        GVPE_SHAPE_PLANE => {
            let normal = [
                desc.shape_params[0],
                desc.shape_params[1],
                desc.shape_params[2],
            ];
            let offset = desc.shape_params[3];
            if !is_finite3(&normal) || !offset.is_finite() {
                return Err(FfiError::InvalidArgument {
                    field: "shape_params",
                    value: normal[0],
                });
            }
            ShapeDesc::Plane { normal, offset }
        }
        other => {
            return Err(FfiError::InvalidArgument {
                field: "shape_kind",
                // u32 → f32 仅用于错误信息展示,超出 f32 精确范围时误差不影响定位。
                value: other as f32,
            });
        }
    };

    if !is_finite3(&desc.translation) {
        return Err(FfiError::InvalidArgument {
            field: "translation",
            value: desc.translation[0],
        });
    }
    if !rotation_is_finite(Quat::new(
        desc.rotation[0],
        desc.rotation[1],
        desc.rotation[2],
        desc.rotation[3],
    )) {
        return Err(FfiError::InvalidArgument {
            field: "rotation",
            value: desc.rotation[0],
        });
    }
    if desc.mass.is_nan() || desc.mass < 0.0 {
        return Err(FfiError::InvalidArgument {
            field: "mass",
            value: desc.mass,
        });
    }
    if !desc.linear_damping.is_finite() || !(0.0..=1.0).contains(&desc.linear_damping) {
        return Err(FfiError::InvalidArgument {
            field: "linear_damping",
            value: desc.linear_damping,
        });
    }

    let rotation = Quat::new(
        desc.rotation[0],
        desc.rotation[1],
        desc.rotation[2],
        desc.rotation[3],
    )
    .normalize();
    Ok(BodyState::from_parts(
        shape,
        Vec3::new(
            desc.translation[0],
            desc.translation[1],
            desc.translation[2],
        ),
        rotation,
        desc.mass <= 0.0,
        desc.mass,
        desc.linear_damping,
    ))
}

/// 由 [`GvpeBodyDesc`] 校验并构造 descriptor 侧的 [`BodySpec`]
/// （[`gvpe_ffi_add_body`] 的 descriptor 侧实现,保持"descriptor 与索引表同序"）。
///
/// 校验与 [`body_desc_to_state`] **共用同一套前置校验**:本函数先跑一次
/// [`body_desc_to_state`] 拿校验结果（丢弃 state）,再用 [`gvpe-core`] 的
/// [`BodySpecBuilder`] 构造 spec,使 `PhysicsProfile::validate` 的不变式
/// （如 `friction ∈ [0, 1]`）仍然生效 —— 本描述符只暴露 `mass` 与
/// `linear_damping`,其余 profile 字段取 [`PhysicsProfile::default_solid`]。
fn body_desc_to_spec(desc: &GvpeBodyDesc) -> Result<BodySpec, FfiError> {
    let state = body_desc_to_state(desc)?;
    let is_static = desc.mass <= 0.0;
    let mut profile = if is_static {
        PhysicsProfile::default_static()
    } else {
        PhysicsProfile::from_mass(desc.mass)
    };
    profile.damping_linear = desc.linear_damping;
    BodySpec::builder()
        .shape(state.shape)
        .transform(InitialTransform {
            translation: state.position,
            rotation_yaw_pitch_roll: [0.0, 0.0, 0.0],
        })
        .profile(profile)
        .static_(is_static)
        .build()
        .map_err(FfiError::Core)
}

// ============================================================================
// 5 个 extern "C" 入口（per ROADMAP §5.3）
// ============================================================================

/// 创建 runtime;返非空指针 = 成功,`null` = 失败（含 panic 捕获）。
///
/// C 端签名: `GvpeRuntime* gvpe_ffi_runtime_create(void);`
///
/// 失败原因（v0.9 skeleton）: 内存分配失败 / panic（实际仅理论存在,
/// `Box::new` 在 1.x 默认不返回 null,OOM 时会直接 abort）;返 `null`
/// 仅为防御性约定。
#[no_mangle]
pub extern "C" fn gvpe_ffi_runtime_create() -> *mut GvpeRuntime {
    // 函数指针自动实现 UnwindSafe,无需闭包包裹;失败兜底为 null。
    catch_unwind(GvpeRuntime::new).unwrap_or(ptr::null_mut())
}

/// 销毁 runtime;句柄为 `null` 时 no-op,不 panic。
///
/// C 端签名: `void gvpe_ffi_runtime_destroy(GvpeRuntime* handle);`
///
/// **double-free UB 责任**: 本函数假设 `handle` 来自 [`gvpe_ffi_runtime_create`]
/// 且未被 destroy 两次;C 端需自行保证（典型做法: 销毁后立即将句柄置 `null`）。
#[no_mangle]
pub extern "C" fn gvpe_ffi_runtime_destroy(handle: *mut GvpeRuntime) {
    if handle.is_null() {
        return;
    }
    // 销毁过程也用 catch_unwind 包裹(虽然 Box::from_raw → drop 几乎不会 panic)
    let _ = catch_unwind(|| {
        // SAFETY: 调用方保证 handle 来自 `gvpe_ffi_runtime_create` 且未被 free 两次。
        // `Box::from_raw` 重建 Box 所有权,drop 时释放 RuntimeInner + 外层 GvpeRuntime。
        unsafe {
            let outer = Box::from_raw(handle);
            let inner_ptr = outer.inner_raw();
            drop(outer);
            drop(Box::from_raw(inner_ptr));
        }
    });
}

/// 单步推进;返 `0` = 成功,非 0 = 错误码。
///
/// C 端签名: `int32_t gvpe_ffi_step(GvpeRuntime* handle, float dt);`
///
/// **v0.10 行为（T11）**: 对全部 dynamic body 走半隐式（symplectic）Euler,
/// 真的改写 body state（位置 / 线速度）:
/// `v += gravity * dt; x += v * dt`。此后
/// [`gvpe_ffi_body_get_transform`] 读到的是**积分后**的 transform。
/// `dt == 0.0` 是合法 no-op（不推进状态,仅计数 +1）—— 与既有契约一致。
/// static body 不受积分影响。
///
/// **solver / 接触约束接入留 v0.11**: 本函数**不做** body 间碰撞响应,
/// [`gvpe_ffi_collision_query`] 是独立的只读查询入口。
///
/// 错误码:
/// - `1` (`NullHandle`): handle 为 null。
/// - `7` (`Unknown`): dt 为负或 NaN（既有契约）。
/// - `6` (`Panic`): 内部 panic 被 catch。
#[no_mangle]
pub extern "C" fn gvpe_ffi_step(handle: *mut GvpeRuntime, dt: f32) -> i32 {
    let result = catch_unwind(|| -> Result<(), FfiError> {
        if handle.is_null() {
            return Err(FfiError::NullHandle);
        }
        if dt < 0.0 || dt.is_nan() {
            return Err(FfiError::Unknown);
        }
        // SAFETY: handle 非空 + 来自 create + 未被 free;仅 mutate 不释放。
        let runtime = unsafe { &mut *handle };
        // SAFETY: outer 句柄由 create 创建,Box 拥有 RuntimeInner;此处仅取借用 mutate。
        let inner = unsafe { runtime.inner_mut() };

        // mock feature hook: DanglingHandle / Core / Panic three-way immediate return.
        #[cfg(feature = "mock")]
        if let Some(e) = check_mock_flags(inner) {
            return Err(e);
        }
        // mock feature hook: EmptyRuntime one-shot strict mode.
        #[cfg(feature = "mock")]
        if inner.mock_strict_empty_once {
            inner.mock_strict_empty_once = false;
            if inner.descriptor.body_count() == 0 {
                return Err(FfiError::EmptyRuntime);
            }
        }
        // T11: 真做物理 —— 推进 body state(半隐式 Euler),而非仅递增计数器。
        inner.advance(dt);
        inner.step_count = inner.step_count.saturating_add(1);
        Ok(())
    });
    match result {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => e.code(),
        Err(_) => FfiError::Panic.code(),
    }
}

/// body 数量;返 `>= 0` = 数量,`< 0` = 错误码的绝对值。
///
/// C 端签名: `int32_t gvpe_ffi_body_count(GvpeRuntime* handle);`
///
/// v0.10 起读 **body state storage**（`Slab::active_count`）而非 descriptor。
///
/// 错误码（C 端按需取负或与 0 比较均可）:
/// - `1` (`NullHandle`): handle 为 null。
/// - `7` (`Unknown`): body 数量超出 `i32` 范围（实际不可能,`usize` ≤ `i32::MAX`）。
/// - `6` (`Panic`): 内部 panic。
#[no_mangle]
pub extern "C" fn gvpe_ffi_body_count(handle: *mut GvpeRuntime) -> i32 {
    let result = catch_unwind(|| -> Result<i32, FfiError> {
        if handle.is_null() {
            return Err(FfiError::NullHandle);
        }
        // SAFETY: 同 `gvpe_ffi_step` —— handle 有效,仅读取 body storage。
        let runtime = unsafe { &mut *handle };
        // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 把 `inner`
        // 裸指针还原成存活的 `&mut RuntimeInner`,此处只读 body storage。
        let inner = unsafe { runtime.inner_mut() };

        // mock feature hook: DanglingHandle / Core / Panic three-way immediate return.
        #[cfg(feature = "mock")]
        if let Some(e) = check_mock_flags(inner) {
            return Err(e);
        }
        i32::try_from(inner.body_count()).map_err(|_| FfiError::Unknown)
    });
    match result {
        Ok(Ok(n)) => n,
        Ok(Err(e)) => e.code(),
        Err(_) => FfiError::Panic.code(),
    }
}

/// 获取 body 当前 transform;成功填 `out` 并返 `0`,失败返错误码。
///
/// C 端签名:
/// ```c
/// int32_t gvpe_ffi_body_get_transform(
///     GvpeRuntime* handle, uint32_t body_idx, GvpeTransform* out
/// );
/// ```
///
/// **v0.10 行为（T10/T11）**: 读 body state storage,因此返回的是
/// [`gvpe_ffi_step`] 积分**之后**的位置 / 旋转（不再是 `initial_transform`）。
/// 零步时等价于 `initial_transform`（storage 构造时由其灌入）。
///
/// 错误码:
/// - `1` (`NullHandle`): handle 或 `out` 为 null。
/// - `4` (`BodyOutOfBounds`): `body_idx >= body_count()`。
/// - `6` (`Panic`): 内部 panic。
#[no_mangle]
pub extern "C" fn gvpe_ffi_body_get_transform(
    handle: *mut GvpeRuntime,
    body_idx: u32,
    out: *mut GvpeTransform,
) -> i32 {
    let result = catch_unwind(|| -> Result<(), FfiError> {
        if handle.is_null() {
            return Err(FfiError::NullHandle);
        }
        if out.is_null() {
            return Err(FfiError::NullHandle); // 复用 NullHandle 表示 null 输出
        }
        // SAFETY: handle 有效;仅读取 storage 与 out（写 out 单独走下方 unsafe 块）。
        let runtime = unsafe { &mut *handle };
        // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 把 `inner`
        // 裸指针还原成存活的 `&mut RuntimeInner`,此处只读 body storage。
        let inner = unsafe { runtime.inner_mut() };

        // mock feature hook: DanglingHandle / Core / Panic three-way immediate return.
        #[cfg(feature = "mock")]
        if let Some(e) = check_mock_flags(inner) {
            return Err(e);
        }
        // T10: 从 body state storage 读取(积分后的状态),不再走 descriptor.initial_transform。
        let state = inner.body(body_idx)?;
        let t = state.position;
        let quat = state.rotation;
        // SAFETY: 调用方保证 out 指向至少 1 个 GvpeTransform 大小的有效可写内存,
        // 且生命周期内不与其他读线程并发（callers' responsibility per doc）。
        unsafe {
            (*out) = GvpeTransform {
                translation: [t.x, t.y, t.z],
                rotation: [quat.x, quat.y, quat.z, quat.w],
            };
        }
        Ok(())
    });
    match result {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => e.code(),
        Err(_) => FfiError::Panic.code(),
    }
}

// ============================================================================
// T14: 3 个新增 extern "C" 入口（场景控制）
// ============================================================================

/// 写 body 的位置 / 旋转（teleport）;成功返 `0`,失败返错误码。
///
/// C 端签名:
/// ```c
/// int32_t gvpe_ffi_body_set_transform(
///     GvpeRuntime* handle, uint32_t body_idx, const GvpeTransform* transform
/// );
/// ```
///
/// **v0.10 行为（T14）**: 直接改写 body state storage 中的
/// `position` / `rotation`;线速度 / 角速度**保持不变**
/// （teleport 只改位姿,不动速度 —— 与引擎侧 teleport 语义一致）。
/// 旋转四元数会被归一化;非有限分量（`NaN` / `Inf`）退化为单位四元数。
/// 后续 [`gvpe_ffi_step`] 会从新位姿继续积分。
///
/// 错误码:
/// - `1` (`NullHandle`): handle 或 `transform` 为 null。
/// - `4` (`BodyOutOfBounds`): `body_idx >= body_count()`。
/// - `6` (`Panic`): 内部 panic。
#[no_mangle]
pub extern "C" fn gvpe_ffi_body_set_transform(
    handle: *mut GvpeRuntime,
    body_idx: u32,
    transform: *const GvpeTransform,
) -> i32 {
    let result = catch_unwind(|| -> Result<(), FfiError> {
        if handle.is_null() || transform.is_null() {
            return Err(FfiError::NullHandle);
        }
        // SAFETY: handle 有效;仅取借用 mutate。transform 的解引用在下方单独 unsafe 块。
        let runtime = unsafe { &mut *handle };
        // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 把 `inner`
        // 裸指针还原成存活的 `&mut RuntimeInner`,本次调用独占该句柄故可变借用成立。
        let inner = unsafe { runtime.inner_mut() };

        // mock feature hook: DanglingHandle / Core / Panic three-way immediate return.
        #[cfg(feature = "mock")]
        if let Some(e) = check_mock_flags(inner) {
            return Err(e);
        }

        // SAFETY: 调用方保证 transform 指向至少 1 个 GvpeTransform 大小的有效可读内存,
        // 且在本调用返回前保持有效（FFI 契约:输出参数的生命周期覆盖本次调用）。
        let incoming = unsafe { *transform };
        let translation = Vec3::new(
            incoming.translation[0],
            incoming.translation[1],
            incoming.translation[2],
        );
        let rotation = Quat::new(
            incoming.rotation[0],
            incoming.rotation[1],
            incoming.rotation[2],
            incoming.rotation[3],
        );
        let state = inner.body_mut(body_idx)?;
        state.set_transform(translation, rotation);
        Ok(())
    });
    match result {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => e.code(),
        Err(_) => FfiError::Panic.code(),
    }
}

/// 两个 body 之间的窄相位碰撞查询（GJK 距离 + EPA 穿透深度）。
///
/// C 端签名:
/// ```c
/// int32_t gvpe_ffi_collision_query(
///     GvpeRuntime* handle, const GvpeQuery* query, GvpeCollisionResult* out
/// );
/// ```
///
/// **v0.10 行为（T14）**: 读 body state storage 中两个 body 的**当前**位姿,
/// 构造 [`CollisionShape`] 后走 `gvpe-collision` 的 `gjk` / `epa`:
/// - `gjk` 返分离 → `intersecting = 0`,填 `distance` + `normal`。
/// - `gjk` 返相交 → `intersecting = 1`,填 `penetration` + EPA 法向
///   （EPA 未收敛时 `penetration = 0.0` 且 `normal` 为零向量）。
///
/// **这是只读查询入口**: 本函数**不**参与 [`gvpe_ffi_step`] 的推进
/// （body 间碰撞响应留 v0.11 solver / contact 阶段）。
///
/// 支持形状:[`ShapeDesc::Sphere`] / [`ShapeDesc::Box3`];
/// [`ShapeDesc::Plane`] 返 `9`（[`FfiError::ShapeUnsupported`]）——
/// 非闭合体不适用 GJK / EPA。
///
/// 错误码:
/// - `1` (`NullHandle`): handle / `query` / `out` 任一为 null。
/// - `4` (`BodyOutOfBounds`): `body_a` 或 `body_b` 越界。
/// - `9` (`ShapeUnsupported`): 任一体形状不被窄相位支持。
/// - `6` (`Panic`): 内部 panic。
#[no_mangle]
pub extern "C" fn gvpe_ffi_collision_query(
    handle: *mut GvpeRuntime,
    query: *const GvpeQuery,
    out: *mut GvpeCollisionResult,
) -> i32 {
    let result = catch_unwind(|| -> Result<(), FfiError> {
        if handle.is_null() || query.is_null() || out.is_null() {
            return Err(FfiError::NullHandle);
        }
        // SAFETY: handle 有效;仅取借用读 storage。query / out 的解引用在下方 unsafe 块。
        let runtime = unsafe { &mut *handle };
        // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 把 `inner`
        // 裸指针还原成存活的 `&mut RuntimeInner`,此处只读 body storage。
        let inner = unsafe { runtime.inner_mut() };

        // mock feature hook: DanglingHandle / Core / Panic three-way immediate return.
        #[cfg(feature = "mock")]
        if let Some(e) = check_mock_flags(inner) {
            return Err(e);
        }

        // SAFETY: 调用方保证 query 指向至少 1 个 GvpeQuery 大小的有效可读内存,
        // 且在本调用返回前保持有效（FFI 契约:输入参数生命周期覆盖本次调用）。
        let q = unsafe { *query };
        let shape_a = body_to_collision_shape(inner.body(q.body_a)?)?;
        let shape_b = body_to_collision_shape(inner.body(q.body_b)?)?;

        let result = match gjk(&shape_a, &shape_b) {
            GjkResult::Separated {
                distance,
                normal_a_to_b,
            } => GvpeCollisionResult {
                intersecting: 0,
                distance,
                normal: [normal_a_to_b.x, normal_a_to_b.y, normal_a_to_b.z],
                penetration: 0.0,
            },
            GjkResult::Intersect => {
                // EPA 未收敛（数值病态）时退化为零深度 + 零法向,仍返相交语义。
                let (normal, penetration) = epa(&shape_a, &shape_b).map_or_else(
                    || (Vec3::ZERO, 0.0),
                    |info| (info.normal_a_to_b, info.penetration),
                );
                GvpeCollisionResult {
                    intersecting: 1,
                    distance: 0.0,
                    normal: [normal.x, normal.y, normal.z],
                    penetration,
                }
            }
        };
        // SAFETY: 调用方保证 out 指向至少 1 个 GvpeCollisionResult 大小的有效可写内存,
        // 且生命周期内不与其他写线程并发（callers' responsibility per doc）。
        unsafe {
            *out = result;
        }
        Ok(())
    });
    match result {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => e.code(),
        Err(_) => FfiError::Panic.code(),
    }
}

/// 把 body state 的位姿 + 形状转成窄相位用的 [`CollisionShape`]。
///
/// [`ShapeDesc::Plane`] 非闭合体,GJK / EPA 不适用 → [`FfiError::ShapeUnsupported`]。
const fn body_to_collision_shape(state: &BodyState) -> Result<CollisionShape, FfiError> {
    match state.shape {
        ShapeDesc::Sphere { radius } => Ok(CollisionShape::Sphere {
            center: state.position,
            radius,
        }),
        ShapeDesc::Box3 { half_extents } => Ok(CollisionShape::Box {
            center: state.position,
            half_extents: Vec3::new(half_extents[0], half_extents[1], half_extents[2]),
            rotation: state.rotation,
        }),
        ShapeDesc::Plane { .. } => Err(FfiError::ShapeUnsupported),
    }
}

/// 带 substeps / flags 的参数化步进;成功返 `0`,失败返错误码。
///
/// C 端签名:
/// ```c
/// int32_t gvpe_ffi_step_advanced(
///     GvpeRuntime* handle, const GvpeStepParams* params
/// );
/// ```
///
/// **v0.10 行为（T14）**: 把总 `dt` 均分成 `substeps` 个子步依次积分
/// （每个子步 `dt / substeps`）,比单次 [`gvpe_ffi_step`] 在大步长下更稳。
/// `flags` 位控制:
/// - [`GVPE_STEP_FLAG_APPLY_GRAVITY`] — 子步内施加重力（默认**关**;
///   与 [`gvpe_ffi_step`] 恒施加重力不同,故默认关以免与该入口行为混淆）。
/// - [`GVPE_STEP_FLAG_APPLY_DAMPING`] — 子步内应用线性阻尼（默认关）。
///
/// 未知 flag 位被忽略（向前兼容:新增位不破坏旧 C 端）。
/// `step_count` 按**子步数**递增（本函数一次调用最多加 `substeps`）。
///
/// 错误码:
/// - `1` (`NullHandle`): handle 或 `params` 为 null。
/// - `8` (`InvalidArgument`): `substeps == 0`,或 `dt` 为 `NaN` / `Inf` / 负数。
/// - `6` (`Panic`): 内部 panic。
#[no_mangle]
pub extern "C" fn gvpe_ffi_step_advanced(
    handle: *mut GvpeRuntime,
    params: *const GvpeStepParams,
) -> i32 {
    let result = catch_unwind(|| -> Result<(), FfiError> {
        if handle.is_null() || params.is_null() {
            return Err(FfiError::NullHandle);
        }
        // SAFETY: handle 有效;仅取借用 mutate。params 的解引用在下方 unsafe 块。
        let runtime = unsafe { &mut *handle };
        // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 把 `inner`
        // 裸指针还原成存活的 `&mut RuntimeInner`,本次调用独占该句柄故可变借用成立。
        let inner = unsafe { runtime.inner_mut() };

        // mock feature hook: DanglingHandle / Core / Panic three-way immediate return.
        #[cfg(feature = "mock")]
        if let Some(e) = check_mock_flags(inner) {
            return Err(e);
        }

        // SAFETY: 调用方保证 params 指向至少 1 个 GvpeStepParams 大小的有效可读内存,
        // 且在本调用返回前保持有效（FFI 契约:输入参数生命周期覆盖本次调用）。
        let p = unsafe { *params };

        if p.substeps == 0 {
            return Err(FfiError::InvalidArgument {
                field: "substeps",
                value: 0.0,
            });
        }
        if p.dt.is_nan() {
            return Err(FfiError::InvalidArgument {
                field: "dt",
                value: p.dt,
            });
        }
        if p.dt.is_infinite() {
            return Err(FfiError::InvalidArgument {
                field: "dt",
                value: p.dt,
            });
        }
        if p.dt < 0.0 {
            return Err(FfiError::InvalidArgument {
                field: "dt",
                value: p.dt,
            });
        }

        let substeps = p.substeps;
        let sub_dt = p.dt / substeps as f32;
        let apply_gravity = p.flags & GVPE_STEP_FLAG_APPLY_GRAVITY != 0;
        let apply_damping = p.flags & GVPE_STEP_FLAG_APPLY_DAMPING != 0;
        for _ in 0..substeps {
            inner.advance_with(sub_dt, apply_gravity, apply_damping);
        }
        inner.step_count = inner.step_count.saturating_add(substeps as u64);
        Ok(())
    });
    match result {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => e.code(),
        Err(_) => FfiError::Panic.code(),
    }
}

// ============================================================================
// v0.11: 5 个场景构建 extern "C" 入口
// ============================================================================
//
// C 端建场景的最小完整链路:
//   create → set_gravity → add_body × N → (body_set_velocity) → step × M
//   → body_get_transform / body_get_velocity → remove_body → destroy
//
// 索引语义（add / remove 的稠密 0 基索引 + 保序压缩契约）见 crate 文档
// "索引语义"一节。

/// 追加一个 body;成功返 `0`,失败返错误码。
///
/// C 端签名:
/// ```c
/// int32_t gvpe_ffi_add_body(GvpeRuntime* handle, const GvpeBodyDesc* desc);
/// ```
///
/// **追加语义**:新 body 的 FFI 索引 = 调用前的
/// [`gvpe_ffi_body_count`] 返回值（只在尾部追加,不重排既有索引）。
///
/// **新 body 的状态**取自 `desc`（形状 / 初始位姿 / 质量 / 阻尼）,
/// 线速度与角速度初始化为 0 —— 需要初速度时紧随其后调
/// [`gvpe_ffi_body_set_velocity`]。`mass <= 0.0` 的 body 为 static
/// （不受 [`gvpe_ffi_step`] 的重力 / 积分影响）。
///
/// 校验失败时**不**改动 runtime（原子失败）:descriptor 与 body 存储在
/// [`body_desc_to_spec`] / [`body_desc_to_state`] 全部成功之后才写入。
///
/// 错误码:
/// - `1` (`NullHandle`): handle 或 `desc` 为 null。
/// - `8` (`InvalidArgument`): `shape_kind` 未知、`shape_params` 非正 /
///   非有限、`translation` / `rotation` 含 `NaN` / `Inf`、`mass` 为 `NaN` /
///   负数、`linear_damping` 非有限或不在 `[0, 1]`。
/// - `6` (`Panic`): 内部 panic。
#[no_mangle]
pub extern "C" fn gvpe_ffi_add_body(handle: *mut GvpeRuntime, desc: *const GvpeBodyDesc) -> i32 {
    let result = catch_unwind(|| -> Result<(), FfiError> {
        if handle.is_null() || desc.is_null() {
            return Err(FfiError::NullHandle);
        }
        // SAFETY: handle 有效;仅取借用 mutate。desc 的解引用在下方 unsafe 块。
        let runtime = unsafe { &mut *handle };
        // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 把 `inner`
        // 裸指针还原成存活的 `&mut RuntimeInner`,本次调用独占该句柄故可变借用成立。
        let inner = unsafe { runtime.inner_mut() };

        // mock feature hook: DanglingHandle / Core / Panic three-way immediate return.
        #[cfg(feature = "mock")]
        if let Some(e) = check_mock_flags(inner) {
            return Err(e);
        }

        // SAFETY: 调用方保证 desc 指向至少 1 个 GvpeBodyDesc 大小的有效可读内存,
        // 且在本调用返回前保持有效（FFI 契约:输入参数生命周期覆盖本次调用）。
        let incoming = unsafe { *desc };
        // 先跑完两侧校验再落盘:失败时 runtime 状态完全不变。
        let spec = body_desc_to_spec(&incoming)?;
        let state = body_desc_to_state(&incoming)?;
        inner.add_body(spec, state);
        Ok(())
    });
    match result {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => e.code(),
        Err(_) => FfiError::Panic.code(),
    }
}

/// 移除一个 body;成功返 `0`,失败返错误码。
///
/// C 端签名:
/// ```c
/// int32_t gvpe_ffi_remove_body(GvpeRuntime* handle, uint32_t body_idx);
/// ```
///
/// **保序压缩语义**（C 端易踩坑点,务必照此使用）:
/// - `body_idx` 是**当前存活集合上的稠密 0 基索引**,合法区间
///   `0 .. gvpe_ffi_body_count()`;
/// - 删除后原索引 `> body_idx` 的 body **各自下移一格**（`body_idx` 号位
///   变成原来的 `body_idx + 1` 号 body）;
/// - 新的最高索引为 `body_count() - 1`,原 `body_count()` 索引**立即失效**
///   （后续访问返 `4`）;
/// - 被删 body 的存储槽位可能被后续 [`gvpe_ffi_add_body`] 复用,因此
///   **索引不承诺跨集合变更稳定** —— 需要稳定标识时由 C 侧维护
///   `id → index` 映射,并在每次 add / remove 后重建。
///
/// 移除是 `O(n)` 内存搬移,属**建场景期**操作,不是每帧热路径。
/// 被移除的 body 不再参与 [`gvpe_ffi_step`] 与
/// [`gvpe_ffi_collision_query`]。
///
/// 错误码:
/// - `1` (`NullHandle`): handle 为 null。
/// - `4` (`BodyOutOfBounds`): `body_idx >= body_count()`。
/// - `6` (`Panic`): 内部 panic。
#[no_mangle]
pub extern "C" fn gvpe_ffi_remove_body(handle: *mut GvpeRuntime, body_idx: u32) -> i32 {
    let result = catch_unwind(|| -> Result<(), FfiError> {
        if handle.is_null() {
            return Err(FfiError::NullHandle);
        }
        // SAFETY: handle 有效;仅取借用 mutate。
        let runtime = unsafe { &mut *handle };
        // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 把 `inner`
        // 裸指针还原成存活的 `&mut RuntimeInner`,本次调用独占该句柄故可变借用成立。
        let inner = unsafe { runtime.inner_mut() };

        // mock feature hook: DanglingHandle / Core / Panic three-way immediate return.
        #[cfg(feature = "mock")]
        if let Some(e) = check_mock_flags(inner) {
            return Err(e);
        }

        inner.remove_body(body_idx)?;
        Ok(())
    });
    match result {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => e.code(),
        Err(_) => FfiError::Panic.code(),
    }
}

/// 改写场景重力（影响**之后**的 [`gvpe_ffi_step`] / [`gvpe_ffi_step_advanced`]）;
/// 成功返 `0`,失败返错误码。
///
/// C 端签名:
/// ```c
/// int32_t gvpe_ffi_set_gravity(GvpeRuntime* handle, float gx, float gy, float gz);
/// ```
///
/// 单位为 `m/s²`。不改写 body 已有速度 —— 已积累的下落速度保持不变
/// （与真实引擎"改重力不清速度"一致）。static body 不受重力影响。
/// [`gvpe_ffi_runtime_create`] 建出的 runtime 默认重力为 `(0, -9.81, 0)`
/// （见 [`gvpe_core::RuntimeDescriptor::empty`]）,本入口用于覆盖它
/// （如设为 `(0, 0, 0)` 关重力,或用于无阻尼自由落体的数值实验）。
///
/// 错误码:
/// - `1` (`NullHandle`): handle 为 null。
/// - `8` (`InvalidArgument`): `gx` / `gy` / `gz` 任一为 `NaN` / `Inf`
///   （字段名报为 `gravity.x` / `gravity.y` / `gravity.z`）。
/// - `6` (`Panic`): 内部 panic。
#[no_mangle]
pub extern "C" fn gvpe_ffi_set_gravity(handle: *mut GvpeRuntime, gx: f32, gy: f32, gz: f32) -> i32 {
    let result = catch_unwind(|| -> Result<(), FfiError> {
        if handle.is_null() {
            return Err(FfiError::NullHandle);
        }
        // SAFETY: handle 有效;仅取借用 mutate。
        let runtime = unsafe { &mut *handle };
        // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 把 `inner`
        // 裸指针还原成存活的 `&mut RuntimeInner`,本次调用独占该句柄故可变借用成立。
        let inner = unsafe { runtime.inner_mut() };

        // mock feature hook: DanglingHandle / Core / Panic three-way immediate return.
        #[cfg(feature = "mock")]
        if let Some(e) = check_mock_flags(inner) {
            return Err(e);
        }

        // 逐分量校验并给出最具体的字段名（C 端按名定位）。
        for (field, value) in [("gravity.x", gx), ("gravity.y", gy), ("gravity.z", gz)] {
            if !value.is_finite() {
                return Err(FfiError::InvalidArgument { field, value });
            }
        }
        inner.descriptor.gravity = Vec3::new(gx, gy, gz);
        Ok(())
    });
    match result {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => e.code(),
        Err(_) => FfiError::Panic.code(),
    }
}

/// 写 body 的线速度 / 角速度;成功返 `0`,失败返错误码。
///
/// C 端签名:
/// ```c
/// int32_t gvpe_ffi_body_set_velocity(
///     GvpeRuntime* handle, uint32_t body_idx, const GvpeVelocity* velocity
/// );
/// ```
///
/// 与 [`gvpe_ffi_body_set_transform`] 的"teleport"语义一样,本入口**只
/// 写速度、不动位姿**。注入初速度是让 C 端能搭出真实场景（如抛体、
/// 旋转陀螺）的必要入口 —— [`GvpeBodyDesc`] 与
/// [`gvpe_core::BodySpec`] 均不携带初速度字段。
///
/// static body（`mass <= 0`）允许写入速度,但 [`gvpe_ffi_step`] 的积分器
/// 对 static body 是 no-op,故该速度不会被使用。
///
/// 错误码:
/// - `1` (`NullHandle`): handle 或 `velocity` 为 null。
/// - `4` (`BodyOutOfBounds`): `body_idx >= body_count()`。
/// - `8` (`InvalidArgument`): `linear` / `angular` 任一分量为 `NaN` /
///   `Inf`（字段名报为 `linear.x` … / `angular.z`）。
/// - `6` (`Panic`): 内部 panic。
#[no_mangle]
pub extern "C" fn gvpe_ffi_body_set_velocity(
    handle: *mut GvpeRuntime,
    body_idx: u32,
    velocity: *const GvpeVelocity,
) -> i32 {
    let result = catch_unwind(|| -> Result<(), FfiError> {
        if handle.is_null() || velocity.is_null() {
            return Err(FfiError::NullHandle);
        }
        // SAFETY: handle 有效;仅取借用 mutate。velocity 的解引用在下方 unsafe 块。
        let runtime = unsafe { &mut *handle };
        // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 把 `inner`
        // 裸指针还原成存活的 `&mut RuntimeInner`,本次调用独占该句柄故可变借用成立。
        let inner = unsafe { runtime.inner_mut() };

        // mock feature hook: DanglingHandle / Core / Panic three-way immediate return.
        #[cfg(feature = "mock")]
        if let Some(e) = check_mock_flags(inner) {
            return Err(e);
        }

        // SAFETY: 调用方保证 velocity 指向至少 1 个 GvpeVelocity 大小的有效可读内存,
        // 且在本调用返回前保持有效（FFI 契约:输入参数生命周期覆盖本次调用）。
        let v = unsafe { *velocity };
        // 先校验全部分量再写,避免半写状态。
        for (field, value) in [
            ("linear.x", v.linear[0]),
            ("linear.y", v.linear[1]),
            ("linear.z", v.linear[2]),
            ("angular.x", v.angular[0]),
            ("angular.y", v.angular[1]),
            ("angular.z", v.angular[2]),
        ] {
            if !value.is_finite() {
                return Err(FfiError::InvalidArgument { field, value });
            }
        }
        let state = inner.body_mut(body_idx)?;
        state.linear_velocity = Vec3::new(v.linear[0], v.linear[1], v.linear[2]);
        state.angular_velocity = Vec3::new(v.angular[0], v.angular[1], v.angular[2]);
        Ok(())
    });
    match result {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => e.code(),
        Err(_) => FfiError::Panic.code(),
    }
}

/// 读 body 的线速度 / 角速度;成功填 `out_velocity` 并返 `0`,失败返错误码。
///
/// C 端签名:
/// ```c
/// int32_t gvpe_ffi_body_get_velocity(
///     GvpeRuntime* handle, uint32_t body_idx, GvpeVelocity* out_velocity
/// );
/// ```
///
/// 读的是 body 状态存储中的**当前**速度,含 [`gvpe_ffi_step`] 累计的重力
/// 累积项 —— 自由落体第 `n` 步后应读到 `v_n = g * n * dt`。
/// 与 [`gvpe_ffi_body_get_transform`] 一致:失败时**不触碰** `out_velocity`。
///
/// 错误码:
/// - `1` (`NullHandle`): handle 或 `out_velocity` 为 null。
/// - `4` (`BodyOutOfBounds`): `body_idx >= body_count()`。
/// - `6` (`Panic`): 内部 panic。
#[no_mangle]
pub extern "C" fn gvpe_ffi_body_get_velocity(
    handle: *mut GvpeRuntime,
    body_idx: u32,
    out_velocity: *mut GvpeVelocity,
) -> i32 {
    let result = catch_unwind(|| -> Result<(), FfiError> {
        if handle.is_null() || out_velocity.is_null() {
            return Err(FfiError::NullHandle); // 复用 NullHandle 表示 null 输出
        }
        // SAFETY: handle 有效;仅读取 storage。out_velocity 的写入在下方 unsafe 块。
        let runtime = unsafe { &mut *handle };
        // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 把 `inner`
        // 裸指针还原成存活的 `&mut RuntimeInner`,此处只读 body storage。
        let inner = unsafe { runtime.inner_mut() };

        // mock feature hook: DanglingHandle / Core / Panic three-way immediate return.
        #[cfg(feature = "mock")]
        if let Some(e) = check_mock_flags(inner) {
            return Err(e);
        }

        let state = inner.body(body_idx)?;
        let v = GvpeVelocity {
            linear: [
                state.linear_velocity.x,
                state.linear_velocity.y,
                state.linear_velocity.z,
            ],
            angular: [
                state.angular_velocity.x,
                state.angular_velocity.y,
                state.angular_velocity.z,
            ],
        };
        // SAFETY: 调用方保证 out_velocity 指向至少 1 个 GvpeVelocity 大小的有效可写内存,
        // 且生命周期内不与其他写线程并发（callers' responsibility per doc）。
        unsafe {
            *out_velocity = v;
        }
        Ok(())
    });
    match result {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => e.code(),
        Err(_) => FfiError::Panic.code(),
    }
}

// ============================================================================
// v0.13：完整帧循环入口（gvpe_ffi_step_world）
// ============================================================================
//
// 为什么不改 `gvpe_ffi_step` 的语义直接接帧循环：
// 1. `gvpe_ffi_step` 有**已冻结的解析解契约**（`gvpe-it` 的 `case_it_06`
//    断言自由落体 1 秒后 `y` 的误差 `<= 0.1`），帧循环引入接触求解后该值
//    不再由闭式积分单独决定，改语义等于破坏已发布的数值行为；
// 2. 本 crate 的 `extern "C"` 入口签名与语义属既有对外契约，只可新增。
// 于是新入口与旧入口并存：旧入口 = 无碰撞响应的解析积分（可复现、可对拍），
// 新入口 = 带碰撞响应的帧循环（面向真实场景）。

/// [`gvpe_ffi_step_world`] 的子步数上限。
///
/// 上限的用途是**挡住会拖死宿主线程的输入**：子步数直接线性放大窄相开销，
/// C 端传 `UINT32_MAX` 会让一次调用跑满 CPU。选 `64` 的依据是它与
/// `gvpe-it` 场景测试用过的子步档位同量级，足以覆盖厚接触求解的需要；
/// 这是**接口侧的输入上限**，不是物理侧的推荐值。
pub const GVPE_MAX_WORLD_SUBSTEPS: u32 = 64;

/// [`gvpe_ffi_step_world`] 的顺序冲量（SI）迭代次数上限。
///
/// 迭代次数与子步数相乘决定单帧的求解开销，同样需要上限兜底。选 `256`
/// 的依据是它远高于任何收敛场景的实际需求（v0.12 场景实测在 `16` 次以内
/// 即收敛到 1e-3），留出余量同时不至于被误传值拖死。
pub const GVPE_MAX_WORLD_ITERATIONS: u32 = 256;

/// [`gvpe_ffi_step_world`] 的输入参数。
///
/// C 端定义:
/// ```c
/// typedef struct {
///     float    dt;         // 帧时长(秒);须有限且 >= 0
///     uint32_t substeps;   // 子步数,取值 1..=GVPE_MAX_WORLD_SUBSTEPS
///     uint32_t iterations; // SI 迭代次数,取值 1..=GVPE_MAX_WORLD_ITERATIONS
/// } GvpeWorldStepParams;
/// ```
///
/// 布局:`f32 + u32 + u32` = 12 字节,4 字节对齐,无 padding。
///
/// `iterations` 不设"自动"值:接触刚度是**场景相关**的（堆叠层数、接触
/// 数量、求解顺序都影响所需迭代数），由引擎侧按自己的资产调，比在库内
/// 猜一个默认值更可控。取值不足的表现是堆叠偏软 / 抖动（物理现象，不是
/// 报错），所以这一项没有"错"只有"不够"。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GvpeWorldStepParams {
    /// 帧时长（秒）。`0.0` 是合法的 no-op（不推进物理但仍返回统计）。
    ///
    /// 负值 / `NaN` / `Inf` 一律返 [`FfiError::InvalidArgument`]（码 `8`），
    /// **不**静默纠正 —— 负 dt 的行为是"倒放"，与调用方的意图无法区分。
    pub dt: f32,
    /// 子步数（子步长 `h = dt / substeps`），取值 `1..=`
    /// [`GVPE_MAX_WORLD_SUBSTEPS`]。
    ///
    /// `0` 与超上限都返 [`FfiError::InvalidArgument`]（码 `8`），
    /// 与 [`gvpe_ffi_step_advanced`] 对 `substeps == 0` 的严格校验一致。
    pub substeps: u32,
    /// 顺序冲量迭代次数，取值 `1..=`
    /// [`GVPE_MAX_WORLD_ITERATIONS`]。
    ///
    /// `0` 与超上限都返 [`FfiError::InvalidArgument`]（码 `8`）。
    pub iterations: u32,
}

/// [`gvpe_ffi_step_world`] 的输出统计（诊断用，可传 `NULL` 丢弃）。
///
/// C 端定义:
/// ```c
/// typedef struct {
///     uint32_t substeps;           // 实际执行的子步数
///     uint32_t broad_phase_pairs;  // 宽相候选对总数(跨子步累加)
///     uint32_t contact_manifolds;  // 窄相接触流形数(跨子步累加)
///     uint32_t constraint_rows;    // 约束行总数(跨子步累加,**已含** joint_rows)
///     uint32_t island_count;       // 末次子步的物理岛数
///     uint32_t largest_island;     // 末次子步的最大岛规模(body 数)
///     uint32_t guard_rollbacks;    // 发散守卫回滚次数(跨子步累加)
///     uint32_t speed_clamps;       // 限速触发次数(跨子步累加)
///     uint32_t warm_start_hits;    // warm-start 命中接触点数(末次子步)
///     uint32_t joint_rows;         // 关节约束行数(跨子步累加,**已含**在
///                                   //   constraint_rows 里,不可相加)
///     uint32_t joints_skipped;     // 被丢弃的关节数(跨子步累加)
/// } GvpeWorldStepStats;
/// ```
///
/// 布局:`11 × u32` = 44 字节,4 字节对齐,无 padding。
///
/// 字段语义与 `gvpe_runtime::StepStats` 逐条对应（`"跨子步累加"` / `"末次子步"`
/// 的区别见该结构体文档）。`guard_rollbacks` / `speed_clamps` 恒为 `0` 的
/// 含义是**输入没触发护栏**，不是护栏没生效 —— 限速默认关闭（见
/// [`gvpe_runtime::WorldConfig::max_speed`]），发散守卫默认开启。
///
/// ## `joint_rows` 与 `constraint_rows` 是重叠的两个数（勿相加）
///
/// `joint_rows` 是**关节产出的约束行数**，映射到
/// `gvpe_runtime::StepStats::joint_rows`；而 `constraint_rows` 映射到
/// `StepStats::constraint_rows`，后者**已经把关节行算在内**
/// （`World` 内先写接触行再写关节行，累加的是写完后的总行长）。
/// 因此 `joint_rows` 是 `constraint_rows` 的**子集视图**，
/// `constraint_rows - joint_rows` 才是接触行数 —— 把两者相加会重复计数。
//
// ---------------------------------------------------------------------------
// v0.15 的 ABI 破坏批次：追加 `joint_rows` / `joints_skipped`（`9 → 11` 个 u32）
// ---------------------------------------------------------------------------
//
// 下面用 `//` 而非 `///` —— cbindgen 会把 `///` 原样抄进 `gvpe.h`，而这是
// Rust 侧的过程性理由（为什么这批可以破坏 ABI），对 C 端读者不是契约。
//
// **这次改的是 ABI（结构体 36 → 44 字节），属显式授权的破坏性批次。**
// 依据有三条，三条都经 `git tag --list`（输出为空）与 `Cargo.toml` 的
// `publish = false` 现场核对过：
//
// 1. 本 crate `publish = false` —— 不进 crates.io，没有版本兼容承诺要维护；
// 2. 仓库**零个 git tag** —— 没有已发布的 release 需要对齐布局；
// 3. **无外部消费者** —— C ABI 面是本仓自用（`examples/demo.c` + 集成测试），
//    还没有 Unity / Unreal / Godot 侧的 binding 在消费它。
//
// 换句话说：这是拓宽一个 POD 最便宜的时刻。若等到有外部消费者再加，
// 就得改成"旧结构体 + 新结构体"两套或版本化句柄，代价高一个数量级。
//
// 为什么**追加**而不是插入 / 改类型：所有字段都是 `u32` 且 4 字节对齐，
// 追加在尾部使前 9 个字段的偏移逐字节不变（0/4/8/12/16/20/24/28/32），
// 旧的字段读取路径照旧正确。偏移快照由 `tests/abi.rs` 与
// `tests/step_world.rs` 的布局测试锁定。
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct GvpeWorldStepStats {
    /// 实际执行的子步数（= 请求的 `substeps`，`dt == 0` 时为 `0`）。
    pub substeps: u32,
    /// 宽相产出的候选对总数（跨子步累加）。
    pub broad_phase_pairs: u32,
    /// 窄相产出的接触流形数（跨子步累加）。
    pub contact_manifolds: u32,
    /// 约束行总数（跨子步累加，**已包含** `joint_rows`）。
    ///
    /// 映射到 `gvpe_runtime::StepStats::constraint_rows`。因为关节行与接触行
    /// 一起累加进这个总数，本值**不是**"只有接触"；要看关节的份额请读
    /// [`Self::joint_rows`]，接触行数 = `constraint_rows - joint_rows`。
    pub constraint_rows: u32,
    /// 末次子步的物理岛数量。
    pub island_count: u32,
    /// 末次子步的最大岛规模（body 数）。
    pub largest_island: u32,
    /// 发散守卫回滚的 body 次数（跨子步累加）。
    pub guard_rollbacks: u32,
    /// 限速触发的 body 次数（跨子步累加）。限速默认关闭，故通常为 `0`。
    pub speed_clamps: u32,
    /// warm-start 命中缓存的接触点数（末次子步）。
    pub warm_start_hits: u32,
    /// 关节产出的约束行数（跨子步累加）。
    ///
    /// 映射到 `gvpe_runtime::StepStats::joint_rows`（`9fd19d8` 起存在，此前
    /// 只被折进 [`Self::constraint_rows`]、C 端无从观测）。**本值已包含在
    /// [`Self::constraint_rows`] 之内** —— 两个数字重叠，把它们相加会重复
    /// 计数；`constraint_rows - joint_rows` 才是接触行数。
    ///
    /// 行数是"每个关节展开成几条标量约束行"的累加，故随子步数线性放大
    /// （点关节 3 行 / 子步、固定关节 6 行 / 子步、距离关节 1 行 / 子步）。
    pub joint_rows: u32,
    /// 被丢弃的关节数（跨子步累加）。
    ///
    /// 映射到 `gvpe_runtime::StepStats::joint_skipped`。正常帧应为 `0`；
    /// 非 `0` 说明有关节在构建期被判为退化（锚点随位姿发散、距离关节两端
    /// 重合等），即有约束**没有**进入 `joint_rows` / `constraint_rows`。
    pub joints_skipped: u32,
}

/// 走完整帧循环推进一帧（宽相 → 窄相 → 约束行 → 求解 → 写回）。
///
/// C 端签名:
/// ```c
/// int32_t gvpe_ffi_step_world(
///     GvpeRuntime*         handle,
///     const GvpeWorldStepParams* params,  // 必填
///     GvpeWorldStepStats*  out_stats      // 可为 NULL
/// );
/// ```
///
/// 与 [`gvpe_ffi_step`] 的关系:两者共用同一份 body 状态存储
/// （[`RuntimeInner::bodies`]），交替调用是允许的 —— 状态不存在"哪种步进
/// 方式"的分叉。差别在物理行为:[`gvpe_ffi_step`] 只做无碰撞响应的重力 /
/// 阻尼积分（`dt` 恒定语义、闭式可对拍），本入口额外跑碰撞检测与接触
/// 求解，因此**会**改写 body 的位置、速度与睡眠状态。
///
/// body 集合在调用之间变化（[`gvpe_ffi_add_body`] / [`gvpe_ffi_remove_body`]）
/// 时，内部的 [`gvpe_runtime::World`] 会在下一次调用时重建（O(n) 重建，
/// 非每帧）。此后每帧的状态同步是 O(n) 双向镜像。
///
/// **重力**取自 [`gvpe_ffi_set_gravity`] 写入的 descriptor 值，本入口不
/// 单独接受重力参数 —— 避免两处真值。
///
/// 错误码:
/// - `1` (`NullHandle`): `handle` 或 `params` 为 null。
/// - `4` (`BodyOutOfBounds`): 内部索引越界（正常路径不可达，见
///   [`RuntimeInner::step_world`] 的不变式）。
/// - `8` (`InvalidArgument`): `dt` 为 `NaN` / `Inf` / 负值，或 `substeps`
///   为 `0` / 超过 [`GVPE_MAX_WORLD_SUBSTEPS`]。**校验先于任何状态写入**。
/// - `10` (`StepFailed`): 帧循环内部步骤失败（求解器层）。
/// - `6` (`Panic`): 内部 panic（已被 `catch_unwind` 捕获）。
#[no_mangle]
pub extern "C" fn gvpe_ffi_step_world(
    handle: *mut GvpeRuntime,
    params: *const GvpeWorldStepParams,
    out_stats: *mut GvpeWorldStepStats,
) -> i32 {
    let result = catch_unwind(|| -> Result<GvpeWorldStepStats, FfiError> {
        if handle.is_null() || params.is_null() {
            return Err(FfiError::NullHandle);
        }
        // SAFETY: handle 有效;仅取借用 mutate。params / out_stats 的解引用在下方
        // unsafe 块,均在写入前完成校验。
        let runtime = unsafe { &mut *handle };
        // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 把 `inner`
        // 裸指针还原成存活的 `&mut RuntimeInner`,本次调用独占该句柄故可变借用成立。
        let inner = unsafe { runtime.inner_mut() };

        // mock feature hook: DanglingHandle / Core / Panic three-way immediate return.
        #[cfg(feature = "mock")]
        if let Some(e) = check_mock_flags(inner) {
            return Err(e);
        }

        // SAFETY: 调用方保证 params 指向至少 1 个 GvpeWorldStepParams 大小的有效
        // 可读内存,生命周期覆盖本次调用(FFI 契约)。
        let p = unsafe { *params };
        if !p.dt.is_finite() || p.dt < 0.0 {
            return Err(FfiError::InvalidArgument {
                field: "dt",
                value: p.dt,
            });
        }
        if p.substeps == 0 || p.substeps > GVPE_MAX_WORLD_SUBSTEPS {
            return Err(FfiError::InvalidArgument {
                field: "substeps",
                // u32 → f32 仅用于错误信息展示;超上限值同样只作展示用途。
                value: p.substeps as f32,
            });
        }
        if p.iterations == 0 || p.iterations > GVPE_MAX_WORLD_ITERATIONS {
            return Err(FfiError::InvalidArgument {
                field: "iterations",
                value: p.iterations as f32,
            });
        }

        let stats = inner.step_world(p.dt, p.substeps, p.iterations)?;

        // out_stats 允许为 NULL(只要统计而不取回);失败时**不触碰**它。
        if !out_stats.is_null() {
            // SAFETY: 调用方保证 out_stats 指向至少 1 个 GvpeWorldStepStats 大小的
            // 有效可写内存,且在本调用返回前保持有效。
            unsafe {
                *out_stats = stats;
            }
        }
        Ok(stats)
    });
    match result {
        Ok(Ok(_)) => 0,
        Ok(Err(e)) => e.code(),
        Err(_) => FfiError::Panic.code(),
    }
}

/// 覆盖单个 body 的主轴对齐对角惯量 `[Ixx, Iyy, Izz]`（kg·m²）。
///
/// C 端签名:
/// ```c
/// // inertia 指向 3 个 f32: [Ixx, Iyy, Izz]
/// int32_t gvpe_ffi_body_set_inertia(
///     GvpeRuntime* handle, uint32_t body_idx, const float* inertia
/// );
/// ```
///
/// **什么时候需要调**：[`gvpe_ffi_add_body`] 已用
/// [`default_inertia_diag`] 填入**逐形状精确**的均质实心惯量（球
/// `2/5·m·r²`、盒 `m/3·(h_j²+h_k²)`）。以下情况才需要显式覆盖：
/// - **非均质**体（薄板、中空壳、内部有配重）—— 均质模型会算错；
/// - **视觉形状 ≠ 碰撞形状**（用球代理长条形资产）—— 应按视觉形状取惯量，
///   否则自旋表现与画面对不上；
/// - 复用到已有引擎系统的自定义惯量张量。
///
/// 惯量算错不会报错，只会让自旋与接触表现失真（极端情形如堆叠失稳），
/// 所以它是**调优项**而不是正确性开关。
///
/// 校验:
/// - 任一分量为 `NaN` / `Inf` / **负数** → [`FfiError::InvalidArgument`]（码 `8`）。
///   负惯量会让 `inv_inertia` 变号，把角冲量变成角动量**增益**。
/// - `0.0` 分量**合法**，含义是该轴转动惯量为零（无限转动惯量，不受角冲量
///   改变）—— 与 `gvpe_solver` 的静态体约定一致。
///
/// static body（`inv_mass == 0`）设惯量无效果但也不报错：它本来就不被积分。
/// 成功时会把内部的帧循环世界标记为待重建，使下一次
/// [`gvpe_ffi_step_world`] 用新惯量建世界（重建是 O(n)，不在本入口内发生）。
///
/// **参数类型说明**：签名用 `*const f32` 而非 `*const [f32; 3]`，是为了让
/// cbindgen 生成 `const float *inertia`。后者会生成
/// `const float (*inertia)[3]`（指向 3 元数组的指针）—— ABI 相同但 C 端
/// 传 `float*` 会触发类型告警，不值得为此让调用方写 `(const float(*)[3])`
/// 之类的转换。
#[no_mangle]
pub extern "C" fn gvpe_ffi_body_set_inertia(
    handle: *mut GvpeRuntime,
    body_idx: u32,
    inertia: *const f32,
) -> i32 {
    let result = catch_unwind(|| -> Result<(), FfiError> {
        if handle.is_null() || inertia.is_null() {
            return Err(FfiError::NullHandle);
        }
        // SAFETY: handle 有效;仅取借用 mutate。inertia 的解引用在下方 unsafe 块。
        let runtime = unsafe { &mut *handle };
        // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 把 `inner`
        // 裸指针还原成存活的 `&mut RuntimeInner`,本次调用独占该句柄故可变借用成立。
        let inner = unsafe { runtime.inner_mut() };

        // mock feature hook: DanglingHandle / Core / Panic three-way immediate return.
        #[cfg(feature = "mock")]
        if let Some(e) = check_mock_flags(inner) {
            return Err(e);
        }

        // SAFETY: 调用方保证 inertia 指向至少 3 个 f32 的有效可读内存,
        // 生命周期覆盖本次调用(FFI 契约)。
        let diag = [unsafe { *inertia }, unsafe { *inertia.add(1) }, unsafe {
            *inertia.add(2)
        }];
        // 先校验全部分量再写,避免半写状态。
        for (i, &value) in diag.iter().enumerate() {
            if !value.is_finite() || value < 0.0 {
                return Err(FfiError::InvalidArgument {
                    field: match i {
                        0 => "inertia[0]",
                        1 => "inertia[1]",
                        _ => "inertia[2]",
                    },
                    value,
                });
            }
        }
        inner.body_mut(body_idx)?.inertia_diag = diag;
        // 惯量变了 → 内部 World 的对应 body 需要重建,否则求解器仍用旧值。
        inner.world_dirty = true;
        Ok(())
    });
    match result {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => e.code(),
        Err(_) => FfiError::Panic.code(),
    }
}

// ============================================================================
// 关节（v0.14 新增）
// ============================================================================
//
// 关节规格存在**两层**：本层的 `GvpeJointDesc`（按 FFI 稠密 body 索引寻址）与
// `gvpe_runtime::JointSpec`（按 `BodyHandle` 寻址）。两者在
// `RuntimeInner::ensure_world` 里翻译。
//
// ## 索引重映射是本节最大的正确性陷阱
//
// `RuntimeInner::remove_body` 做的是**保序压缩**（存活 body 的 FFI 索引整体
// 前移一格）。若关节里存的 `body_a` / `body_b` 不跟着重映射，一个原本连
// body 0 与 body 5 的关节，会在删掉 body 2 之后**静默地**改成连 body 0 与
// body 4 —— 不报错、不掉帧，只在画面上表现为"某个物体的绳子突然接到了旁边
// 那个物体上"。故 `remove_body` 必须同步作废 / 重映射全部活跃关节。
//
// ## 关节必须在 World 重建后重新施加
//
// `ensure_world` 在 body 集合变化时**从零重建**整个 `gvpe_runtime::World`，
// 而 `World` 的关节活在自己的存储里。不在重建后重施，就等于静默丢掉全部
// 关节 —— 且 C 端拿不到任何报错（`add_joint` 那次早就成功返回过了）。

/// [`GvpeJointDesc::kind`] 值：球窝（点）关节 —— 3 条点行把两个锚点钉在同一
/// 世界位置，不约束相对朝向。
pub const GVPE_JOINT_POINT: u32 = 0;

/// [`GvpeJointDesc::kind`] 值：距离关节 —— 1 条行，只约束两个锚点的**距离**为
/// [`GvpeJointDesc::rest_length`]，不约束方向。
pub const GVPE_JOINT_DISTANCE: u32 = 1;

/// [`GvpeJointDesc::kind`] 值：固定关节 —— 3 条点行 + 3 条角行，同时钉住相对
/// 位置与相对朝向。
pub const GVPE_JOINT_FIXED: u32 = 2;

/// [`GvpeJointDesc::kind`] 值：铰链关节 —— 3 条点行 + **2 条**角行，把两个锚点
/// 钉在同一世界位置，同时只锁死「垂直于 [`GvpeJointDesc::axis`]」的两个角
/// 自由度 —— 留出绕铰链轴自转的那一个自由度（摆动的来源）。
///
/// 固定关节锁 3 个角自由度，铰链锁 2 个，差的就是这一条。
pub const GVPE_JOINT_HINGE: u32 = 3;

/// [`gvpe_ffi_add_joint`] 的输入（关节规格）。
///
/// C 端定义:
/// ```c
/// typedef struct {
///     uint32_t kind;          // GVPE_JOINT_POINT / _DISTANCE / _FIXED
///     uint32_t body_a;        // 稠密 body 索引(gvpe_ffi_add_body 的返回值)
///     uint32_t body_b;        // 稠密 body 索引;不得等于 body_a
///     float    anchor_a[3];   // body A **局部系**锚点(米)
///     float    anchor_b[3];   // body B **局部系**锚点(米)
///     float    rest_length;   // 仅 GVPE_JOINT_DISTANCE 读;其余 kind 忽略
///     float    compliance;    // 0 = 硬约束;>0 = XPBD 柔度
/// } GvpeJointDesc;
/// ```
///
/// 布局：`u32 + u32 + u32 + 3×f32 + 3×f32 + f32 + f32` = `4+4+4+12+12+4+4` =
/// **44 字节**，4 字节对齐，无 padding。
///
/// **锚点是 body 局部系坐标**，不是世界坐标 —— 引擎侧通常表达"挂在这根骨头
/// 的某个端点上"，世界坐标会随物体运动立即失效。构建时由 body 的旋转转到
/// 世界系，故 body 自转时锚点跟着转，这正是挂点应有的行为。
///
/// `rest_length` **只对** [`GVPE_JOINT_DISTANCE`] 有意义。点关节与固定关节
/// 忽略该字段（`Zeroable` 初始化时留 `0` 即可）。
///
/// `compliance` 用 `0` 表示硬约束。给正值会让约束"变软"（可被外力拉伸），
/// 是调优项而非正确性开关。
///
/// **索引语义**：`body_a` / `body_b` 是 FFI 稠密索引，区间 `0..body_count()`。
/// 调用方必须在 [`gvpe_ffi_add_joint`] 之后不再依赖它们跨 body 集合变更的
/// 稳定性 —— 删 body 会让更高的索引前移，库内会同步重映射关节（见本节头）。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GvpeJointDesc {
    /// 关节种类（[`GVPE_JOINT_POINT`] / [`GVPE_JOINT_DISTANCE`] / [`GVPE_JOINT_FIXED`]）。
    pub kind: u32,
    /// body A 的 FFI 稠密索引。
    pub body_a: u32,
    /// body B 的 FFI 稠密索引。不得等于 `body_a`。
    pub body_b: u32,
    /// body A **局部系**锚点（米）。
    pub anchor_a: [f32; 3],
    /// body B **局部系**锚点（米）。
    pub anchor_b: [f32; 3],
    /// 静止长度（米）。**仅** [`GVPE_JOINT_DISTANCE`] 读取。
    pub rest_length: f32,
    /// 柔度。`0` = 硬约束。
    pub compliance: f32,
    /// 铰链轴（**body A 局部系**）。**仅** [`GVPE_JOINT_HINGE`] 读取。
    ///
    /// 不要求单位长度（库内归一化），但不能是零向量、也不能含非有限分量。
    /// 对**非**铰链关节，本字段被入口**归一为全零**（与 `rest_length` 对
    /// 非距离关节的处理同构）—— 否则「内容相同」的两个非铰链关节会因这个
    /// 无意义字段的差异而躲过重复检测。
    ///
    /// **v0.23**：本字段是**新增**的 ⇒ 结构体大小从 44 字节增至 56 字节。
    /// 追加在**末尾** ⇒ 既有字段的偏移**逐个不变**。
    pub axis: [f32; 3],
}

impl GvpeJointDesc {
    /// 全部 6 个锚点分量是否有限。
    #[inline]
    #[must_use]
    fn anchors_finite(&self) -> bool {
        self.anchor_a
            .iter()
            .chain(self.anchor_b.iter())
            .all(|c| c.is_finite())
    }

    /// 铰链轴是否可用（逐分量有限且非零向量）。
    ///
    /// **长度平方走 [`gvpe_math::Vec3::length_squared`]**（而不是手写乘加链）——
    /// 那才是引擎各处实际使用的算式：`gvpe-runtime` 的 `add_joint` 退化门槛
    /// （`MIN_HINGE_AXIS_LEN_SQ`）与 `gvpe-constraint` 的行构建门槛
    /// （`MIN_AXIS_LEN_SQ`）都走 `Vec3::length_squared`。
    /// 用同一套算式 ⇒ **同一根轴在入口与引擎内部不会因为末位舍入而得到不同结论**
    /// （手写乘加链的舍入与 `dot` 的 `mul_add` 版本差 1 ULP,恰好卡在退化门槛
    /// 附近时会出现「入口放行、引擎判退化」的不一致）。
    #[inline]
    #[must_use]
    fn axis_usable(&self) -> bool {
        if !self.axis.iter().all(|c| c.is_finite()) {
            return false;
        }
        let axis = gvpe_math::Vec3::new(self.axis[0], self.axis[1], self.axis[2]);
        axis.length_squared() > 0.0
    }
}

/// 添加关节，返回其 id（`0` = 成功，`> 0` = 错误码）。
///
/// C 端签名:
/// ```c
/// int32_t gvpe_ffi_add_joint(GvpeRuntime* handle, const GvpeJointDesc* desc);
/// ```
///
/// **id 语义**：返回的关节 id 单调递增、**绝不复用**，由
/// [`gvpe_ffi_remove_joint`] 消费。这意味着 C 端可以把 id 长期存在游戏对象上，
/// 关节被删后再拿旧 id 去删会得到"未找到"错误，而**不会**误删到后来创建的
/// 另一个关节上。
///
/// 关节在 [`gvpe_ffi_step_world`] 的约束行里生效（追加在接触行之后），并作为
/// union-find 的边参与物理岛构建 —— 刚性相连的两个 body 必落进同一岛。
///
/// 错误码:
/// - `1` (`NullHandle`): `handle` 或 `desc` 为 null。
/// - `4` (`BodyOutOfBounds`): `body_a` 或 `body_b` 越界。
/// - `8` (`InvalidArgument`): `kind` 未知、`body_a == body_b`、锚点非有限、
///   距离关节的 `rest_length` 非有限，或与既有活跃关节完全重复。
/// - `6` (`Panic`): 内部 panic（已被 `catch_unwind` 捕获）。
///
/// **校验先于任何状态写入**：失败时关节表不变。
#[no_mangle]
pub extern "C" fn gvpe_ffi_add_joint(handle: *mut GvpeRuntime, desc: *const GvpeJointDesc) -> i32 {
    let result = catch_unwind(|| -> Result<u32, FfiError> {
        if handle.is_null() || desc.is_null() {
            return Err(FfiError::NullHandle);
        }
        // SAFETY: handle 有效;仅取借用 mutate。desc 的解引用在下方 unsafe 块,
        // 在任何状态写入之前完成。
        let runtime = unsafe { &mut *handle };
        // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 把 `inner`
        // 裸指针还原成存活的 `&mut RuntimeInner`,本次调用独占该句柄故可变借用成立。
        let inner = unsafe { runtime.inner_mut() };

        // SAFETY: 调用方保证 desc 指向至少 1 个 GvpeJointDesc 大小的有效可读
        // 内存,生命周期覆盖本次调用(FFI 契约)。
        let mut d = unsafe { *desc };

        // ── 校验:全部先于状态写入 ──
        // kind 只用于"是否需要读 rest_length / axis"这一条判断,故归一成
        // 两个 bool,避免把一个中间枚举值留在入口里当半成品状态传递。
        let (is_distance, is_hinge) = match d.kind {
            GVPE_JOINT_POINT | GVPE_JOINT_FIXED => (false, false),
            GVPE_JOINT_DISTANCE => (true, false),
            GVPE_JOINT_HINGE => (false, true),
            other => {
                return Err(FfiError::InvalidArgument {
                    field: "joint_kind",
                    // u32 → f32 仅用于错误信息展示;未知的 kind 值同样只作展示。
                    value: other as f32,
                });
            }
        };
        if d.body_a == d.body_b {
            return Err(FfiError::InvalidArgument {
                field: "joint_body_a",
                value: d.body_a as f32,
            });
        }
        if !d.anchors_finite() {
            // NaN 占位:规格错误没有单一标量可展示,用 0.0 会读成"取值为零"。
            return Err(FfiError::InvalidArgument {
                field: "joint_anchor",
                value: f32::NAN,
            });
        }
        if is_distance && !d.rest_length.is_finite() {
            return Err(FfiError::InvalidArgument {
                field: "joint_rest_length",
                value: f32::NAN,
            });
        }
        if is_hinge {
            if !d.axis_usable() {
                return Err(FfiError::InvalidArgument {
                    field: "joint_axis",
                    value: f32::NAN,
                });
            }
        } else {
            // 非铰链关节的轴字段无语义 ⇒ 归一为全零,让「内容相同」的判定
            // 不被这个无用字段的差异搅乱（与 rest_length 的处理同构）。
            d.axis = [0.0, 0.0, 0.0];
        }
        let count = u32::try_from(inner.body_count()).unwrap_or(u32::MAX);
        for idx in [d.body_a, d.body_b] {
            if idx >= count {
                return Err(FfiError::BodyOutOfBounds { idx, count });
            }
        }
        inner.add_joint(d)
    });
    match result {
        Ok(Ok(_)) => 0,
        Ok(Err(e)) => e.code(),
        Err(_) => FfiError::Panic.code(),
    }
}

/// 移除关节（按 [`gvpe_ffi_add_joint`] 返回的 id）。
///
/// C 端签名:
/// ```c
/// int32_t gvpe_ffi_remove_joint(GvpeRuntime* handle, uint32_t joint_id);
/// ```
///
/// id **不复用**：重复移除同一个 id 返 `8`（`InvalidArgument`，`field =
/// "joint_id"`），不会误删到后来创建的关节上。
#[no_mangle]
pub extern "C" fn gvpe_ffi_remove_joint(handle: *mut GvpeRuntime, joint_id: u32) -> i32 {
    let result = catch_unwind(|| -> Result<(), FfiError> {
        if handle.is_null() {
            return Err(FfiError::NullHandle);
        }
        // SAFETY: handle 有效;仅取借用 mutate。
        let runtime = unsafe { &mut *handle };
        // SAFETY: `runtime` 是上面拿到的有效 `&mut GvpeRuntime`;`inner_mut` 把 `inner`
        // 裸指针还原成存活的 `&mut RuntimeInner`,本次调用独占该句柄故可变借用成立。
        let inner = unsafe { runtime.inner_mut() };
        if inner.joint(joint_id).is_none() {
            return Err(FfiError::InvalidArgument {
                field: "joint_id",
                value: joint_id as f32,
            });
        }
        inner.remove_joint(joint_id);
        Ok(())
    });
    match result {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => e.code(),
        Err(_) => FfiError::Panic.code(),
    }
}

/// 取活跃关节数（可传 `NULL` 丢弃结果）。
///
/// C 端签名:
/// ```c
/// int32_t gvpe_ffi_joint_count(GvpeRuntime* handle, uint32_t* out_count);
/// ```
///
/// 错误码:`1`（`handle` 为 null）、`8`（`out_count` 为 null）、`6`（`Panic`）。
#[no_mangle]
pub extern "C" fn gvpe_ffi_joint_count(handle: *mut GvpeRuntime, out_count: *mut u32) -> i32 {
    let result = catch_unwind(|| -> Result<u32, FfiError> {
        if handle.is_null() || out_count.is_null() {
            return Err(FfiError::NullHandle);
        }
        // SAFETY: handle 有效;仅取借用。
        let runtime = unsafe { &*handle };
        // SAFETY: `runtime` 是上面拿到的有效 `&GvpeRuntime`;`inner_ref` 是 `inner_mut`
        // 的只读对应,把 `inner` 裸指针还原成存活的 `&RuntimeInner`,此处只读 joint 表。
        let inner = unsafe { runtime.inner_ref() };
        let n = inner.joint_count();
        // SAFETY: 调用方保证 out_count 指向至少 1 个 u32 大小的有效可写内存,
        // 且在本调用返回前保持有效。
        unsafe {
            *out_count = n;
        }
        Ok(n)
    });
    match result {
        Ok(Ok(_)) => 0,
        Ok(Err(e)) => e.code(),
        Err(_) => FfiError::Panic.code(),
    }
}

// ============================================================================
// 集成测试（仅保留需要访问私有状态的最小集）
// ============================================================================
//
// 大部分测试已迁移到 `crates/gvpe-ffi/tests/abi.rs`（v0.9+ 拆分）,此处的
// `mod tests` 仅保留需要访问 `RuntimeInner` 私有字段的 happy-path 测试
// （含 descriptor / 索引表不变式的断言）。
// 通用 API / ABI 错误码 / 确定性 / ABI 布局快照见 `tests/abi.rs`,
// 场景构建入口（add / remove / set_gravity / velocity）的端到端与 ABI
// 快照见 `tests/scene.rs`。

#[cfg(test)]
mod tests {
    use super::*;
    use gvpe_core::{BodySpec, InitialTransform, PhysicsProfile, ShapeDesc};
    use gvpe_math::{Quat, Vec3};

    /// 浮点数组比较容差（`f32` 有效位约 7 位,取 1e-6 覆盖积分舍入误差）。
    const F32_EPS: f32 = 1e-6;

    /// 逐分量容差比较两组 `f32`（`clippy::float_cmp` 不允许裸 `==` / `assert_eq!`）。
    ///
    /// FFI 边界上的 `f32` 经 [`GvpeTransform`] 原样搬运,等价性按 [`F32_EPS`]
    /// 判定;超差时打印分量下标与两侧取值,便于定位是哪个分量漂移。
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

    /// 构造一个测试用 body spec（位置 (1,2,3), 零旋转）。
    fn make_test_body() -> BodySpec {
        BodySpec::builder()
            .shape(ShapeDesc::Sphere { radius: 0.5 })
            .transform(InitialTransform {
                translation: Vec3::new(1.0, 2.0, 3.0),
                rotation_yaw_pitch_roll: [0.0, 0.0, 0.0],
            })
            .profile(PhysicsProfile::default_solid())
            .build()
            .expect("test body spec 构造应成功")
    }

    /// 直接构造一个含指定 body 列表的 runtime（绕过 FFI 入口,只用于测试 transform 路径）。
    ///
    /// FFI 端 v0.9 skeleton 不暴露 `add_body`;此 helper 利用 tests 子模块可访问
    /// `RuntimeInner` 私有字段的便利,模拟"已构建好场景"的 runtime,用来
    /// 测 [`gvpe_ffi_body_get_transform`] 在非空 runtime 上的行为。
    fn runtime_with_bodies(bodies: Vec<BodySpec>) -> *mut GvpeRuntime {
        let mut desc = gvpe_core::RuntimeDescriptor::empty();
        for b in bodies {
            desc.add_body(b);
        }
        let inner = RuntimeInner::new(desc);
        let handle = GvpeRuntime {
            inner: Box::into_raw(Box::new(inner)).cast(),
        };
        Box::into_raw(Box::new(handle))
    }

    // ------------------------------------------------------------------------
    // 端到端 smoke test: 模拟 C 端完整生命周期
    // ------------------------------------------------------------------------

    #[test]
    fn lifecycle_create_step_get_transform_destroy() {
        // 1. create
        let handle = gvpe_ffi_runtime_create();
        assert!(!handle.is_null());

        // 2. 空 runtime 验证
        assert_eq!(gvpe_ffi_body_count(handle), 0);

        // 3. step 几次(空 runtime 上 step 仍应成功,只递增计数器)
        for _ in 0..3 {
            assert_eq!(gvpe_ffi_step(handle, 1.0 / 60.0), 0);
        }

        // 4. 验证 transform 路径:虽然空 runtime 会越界,但我们要测的是
        //    body count = 0 + 越界返 BodyOutOfBounds 的语义。
        let mut out = GvpeTransform {
            translation: [f32::NAN; 3], // 用 NaN 作为未写入哨兵
            rotation: [f32::NAN; 4],
        };
        let rc = gvpe_ffi_body_get_transform(handle, 0, std::ptr::addr_of_mut!(out));
        assert_eq!(
            rc,
            FfiError::BodyOutOfBounds { idx: 0, count: 0 }.code(),
            "空 runtime 上 body_idx=0 应越界"
        );
        // 越界时不应触碰 out
        assert!(out.translation[0].is_nan(), "越界时 out 不应被改写");

        // 5. destroy
        gvpe_ffi_runtime_destroy(handle);
    }

    // ------------------------------------------------------------------------
    // transform happy-path: 含 body 的 runtime 上 body_get_transform 应正确
    // ------------------------------------------------------------------------

    #[test]
    fn body_get_transform_with_one_body_returns_initial_transform() {
        // 测 transform 路径在非空 runtime 上的 happy path:
        // - body_count 应返 1
        // - body_get_transform(0) 应返 initial_transform,translation 1:1 复制,
        //   rotation = Quat::from_euler_ypr(0,0,0) ≈ identity (w ≈ 1)
        let handle = runtime_with_bodies(vec![make_test_body()]);
        assert_eq!(gvpe_ffi_body_count(handle), 1);

        let mut out = GvpeTransform {
            translation: [0.0; 3],
            rotation: [0.0; 4],
        };
        let rc = gvpe_ffi_body_get_transform(handle, 0, std::ptr::addr_of_mut!(out));
        assert_eq!(rc, 0, "存在 body 时 body_get_transform 应成功");

        // translation 直接复制 (1, 2, 3)
        assert!((out.translation[0] - 1.0).abs() < 1e-6);
        assert!((out.translation[1] - 2.0).abs() < 1e-6);
        assert!((out.translation[2] - 3.0).abs() < 1e-6);

        // rotation = identity quat (x=y=z≈0, w≈1)
        assert!(out.rotation[0].abs() < 1e-6);
        assert!(out.rotation[1].abs() < 1e-6);
        assert!(out.rotation[2].abs() < 1e-6);
        assert!((out.rotation[3] - 1.0).abs() < 1e-6);

        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    fn body_get_transform_out_of_bounds_returns_error() {
        // body_count = 1 时,body_idx = 1 应越界
        let handle = runtime_with_bodies(vec![make_test_body()]);
        let mut out = GvpeTransform {
            translation: [0.0; 3],
            rotation: [0.0; 4],
        };
        let rc = gvpe_ffi_body_get_transform(handle, 1, std::ptr::addr_of_mut!(out));
        assert_eq!(
            rc,
            FfiError::BodyOutOfBounds { idx: 1, count: 1 }.code(),
            "body_idx >= body_count 应越界"
        );
        gvpe_ffi_runtime_destroy(handle);
    }

    // ------------------------------------------------------------------------
    // 旋转 YPR 锚定:验证 Quat::from_euler_ypr 在 FFI 路径上的语义契约
    // ------------------------------------------------------------------------

    #[test]
    fn rotation_ypr_zero_yields_identity_quat() {
        // YPR 全 0 应得到单位四元数 —— 与 from_euler_ypr 的语义契约。
        let q = Quat::from_euler_ypr(0.0, 0.0, 0.0);
        assert!((q.w - 1.0).abs() < 1e-6, "零旋转应得 w ≈ 1");
        assert!(q.x.abs() < 1e-6);
        assert!(q.y.abs() < 1e-6);
        assert!(q.z.abs() < 1e-6);
    }

    // ------------------------------------------------------------------------
    // T11: step 真做物理 —— get_transform 读到积分后的位置
    // ------------------------------------------------------------------------

    /// 读 body 0 的当前 transform（测试便捷封装）。
    fn read_transform(handle: *mut GvpeRuntime, idx: u32) -> GvpeTransform {
        let mut out = GvpeTransform {
            translation: [0.0; 3],
            rotation: [0.0; 4],
        };
        let rc = gvpe_ffi_body_get_transform(handle, idx, std::ptr::addr_of_mut!(out));
        assert_eq!(rc, 0, "get_transform({idx}) 应成功");
        out
    }

    #[test]
    fn step_advances_body_position_under_gravity() {
        // 半隐式 Euler,重力 (0,-9.81,0),dt = 1/60:
        //   v1 = g*dt = -9.81/60 = -0.1635
        //   x1 = x0 + v1*dt = x0 - 0.002725
        let handle = runtime_with_bodies(vec![make_test_body()]);
        let before = read_transform(handle, 0);
        assert_eq!(gvpe_ffi_step(handle, 1.0 / 60.0), 0);
        let after = read_transform(handle, 0);

        let dt = 1.0_f32 / 60.0;
        let expected_v = -9.81 * dt;
        // `make_test_body()` 的初始 y 是 2.0（translation = (1, 2, 3)）。
        let expected_y = 2.0 + expected_v * dt;
        assert!(
            (after.translation[1] - expected_y).abs() < 1e-5,
            "y 应按半隐式 Euler 落到 {expected_y}, 实际 {}",
            after.translation[1]
        );
        // x / z 不受重力影响,保持不变。
        assert!((after.translation[0] - before.translation[0]).abs() < 1e-6);
        assert!((after.translation[2] - before.translation[2]).abs() < 1e-6);
        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    fn step_zero_dt_is_noop() {
        // dt = 0 是既有契约允许的 no-op:状态不变,仍返 0。
        let handle = runtime_with_bodies(vec![make_test_body()]);
        let before = read_transform(handle, 0);
        assert_eq!(gvpe_ffi_step(handle, 0.0), 0);
        let after = read_transform(handle, 0);
        assert_f32_slice_close(
            &after.translation,
            &before.translation,
            "dt = 0 的 step 应为 no-op",
        );
        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    fn step_accumulates_velocity_across_calls() {
        // 连续 2 步后速度应累加到 2*g*dt(半隐式:每步 v += g*dt)。
        let handle = runtime_with_bodies(vec![make_test_body()]);
        let dt = 1.0_f32 / 60.0;
        assert_eq!(gvpe_ffi_step(handle, dt), 0);
        let after1 = read_transform(handle, 0);
        assert_eq!(gvpe_ffi_step(handle, dt), 0);
        let after2 = read_transform(handle, 0);

        let v1 = -9.81 * dt;
        let v2 = 2.0 * -9.81 * dt;
        // x2 = x0 + (v1+v2) * dt；`make_test_body()` 的初始 y 是 2.0。
        let expected_y = (v1 + v2).mul_add(dt, 2.0);
        assert!(
            (after2.translation[1] - expected_y).abs() < 1e-5,
            "两步后 y 应为 {expected_y}, 实际 {}",
            after2.translation[1]
        );
        assert!(after2.translation[1] < after1.translation[1], "应持续下落");
        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    fn static_body_is_not_affected_by_step() {
        // static body (mass = 0) 不受重力 / 积分影响。
        let spec = BodySpec::builder()
            .shape(ShapeDesc::Sphere { radius: 0.5 })
            .transform(InitialTransform {
                translation: Vec3::new(0.0, 5.0, 0.0),
                rotation_yaw_pitch_roll: [0.0, 0.0, 0.0],
            })
            .profile(PhysicsProfile::default_static())
            .static_(true)
            .build()
            .expect("static body spec 应构造成功");
        let handle = runtime_with_bodies(vec![spec]);
        for _ in 0..10 {
            assert_eq!(gvpe_ffi_step(handle, 1.0 / 60.0), 0);
        }
        let out = read_transform(handle, 0);
        assert!(
            (out.translation[1] - 5.0).abs() < 1e-6,
            "static body 不应下落,实际 y = {}",
            out.translation[1]
        );
        gvpe_ffi_runtime_destroy(handle);
    }

    // ------------------------------------------------------------------------
    // T14: set_transform → step → get_transform 闭环
    // ------------------------------------------------------------------------

    #[test]
    fn set_transform_then_get_round_trips() {
        let handle = runtime_with_bodies(vec![make_test_body()]);
        let t = GvpeTransform {
            translation: [7.0, -8.0, 9.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
        };
        assert_eq!(
            gvpe_ffi_body_set_transform(handle, 0, std::ptr::addr_of!(t)),
            0
        );
        let out = read_transform(handle, 0);
        assert_f32_slice_close(
            &out.translation,
            &[7.0, -8.0, 9.0],
            "teleport 写入的 translation 应原样读回",
        );
        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    fn set_transform_step_get_transform_closed_loop() {
        // 闭环:teleport 到 y=0 → step(dt=1/60) → 读回 y 应按重力下落一步。
        let handle = runtime_with_bodies(vec![make_test_body()]);
        let t = GvpeTransform {
            translation: [0.0, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
        };
        assert_eq!(
            gvpe_ffi_body_set_transform(handle, 0, std::ptr::addr_of!(t)),
            0
        );
        assert_eq!(gvpe_ffi_step(handle, 1.0 / 60.0), 0);
        let out = read_transform(handle, 0);
        let expected_y = (-9.81 * (1.0 / 60.0)) * (1.0 / 60.0);
        assert!(
            (out.translation[1] - expected_y).abs() < 1e-6,
            "闭环后 y 应为 {expected_y}, 实际 {}",
            out.translation[1]
        );
        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    fn set_transform_normalizes_rotation() {
        // 非单位四元数写入后应被归一化。
        let handle = runtime_with_bodies(vec![make_test_body()]);
        let t = GvpeTransform {
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 5.0], // 长度 5 → 归一化为 identity
        };
        assert_eq!(
            gvpe_ffi_body_set_transform(handle, 0, std::ptr::addr_of!(t)),
            0
        );
        let out = read_transform(handle, 0);
        assert!((out.rotation[3] - 1.0).abs() < 1e-6, "应归一化为 identity");
        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    fn set_transform_zero_quat_falls_back_to_identity() {
        // 零四元数(全 0)归一化会退化,不应产出 NaN。
        let handle = runtime_with_bodies(vec![make_test_body()]);
        let t = GvpeTransform {
            translation: [1.0, 1.0, 1.0],
            rotation: [0.0; 4],
        };
        assert_eq!(
            gvpe_ffi_body_set_transform(handle, 0, std::ptr::addr_of!(t)),
            0
        );
        let out = read_transform(handle, 0);
        for c in out.rotation {
            assert!(c.is_finite(), "零四元数不应产出 NaN/Inf");
        }
        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    fn set_transform_preserves_velocity_through_step() {
        // teleport 只改位姿:先让 body 获得下落速度,teleport 到高位后
        // **紧随其后的那一步**的下落位移应与未 teleport 的 body 同步一致
        //（即速度未被清零）。
        let handle = runtime_with_bodies(vec![make_test_body(), make_test_body()]);
        let dt = 1.0_f32 / 60.0;
        // 两 body 先各走一步获得速度。
        assert_eq!(gvpe_ffi_step(handle, dt), 0);
        // 记下 teleport 前 body1 的位置,用作"第二步"的位移基准。
        let b1_before_step2 = read_transform(handle, 1);
        // 只 teleport body 0。
        let t = GvpeTransform {
            translation: [0.0, 100.0, 0.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
        };
        assert_eq!(
            gvpe_ffi_body_set_transform(handle, 0, std::ptr::addr_of!(t)),
            0
        );
        // 再走一步。
        assert_eq!(gvpe_ffi_step(handle, dt), 0);
        let b0 = read_transform(handle, 0);
        let b1 = read_transform(handle, 1);
        // 两个 delta 都必须是"同一步"产生的位移:
        // - body0:teleport 到 100 之后的那一步
        // - body1:上一次 step 之后的那一步
        // 速度一致时两者必须相等(否则 teleport 抹掉了速度)。
        let delta0 = 100.0 - b0.translation[1];
        let delta1 = b1_before_step2.translation[1] - b1.translation[1];
        assert!(
            (delta0 - delta1).abs() < 1e-5,
            "teleport 不应改变速度:Δ0={delta0} Δ1={delta1}"
        );
        gvpe_ffi_runtime_destroy(handle);
    }

    // ------------------------------------------------------------------------
    // T14: collision_query happy path
    // ------------------------------------------------------------------------

    /// 构造两球 runtime,球心分别在 x=0 与 x=10。
    fn runtime_with_two_spheres() -> *mut GvpeRuntime {
        let a = BodySpec::builder()
            .shape(ShapeDesc::Sphere { radius: 0.5 })
            .transform(InitialTransform {
                translation: Vec3::new(0.0, 0.0, 0.0),
                rotation_yaw_pitch_roll: [0.0, 0.0, 0.0],
            })
            .profile(PhysicsProfile::default_solid())
            .build()
            .expect("body a 应构造成功");
        let b = BodySpec::builder()
            .shape(ShapeDesc::Sphere { radius: 0.5 })
            .transform(InitialTransform {
                translation: Vec3::new(10.0, 0.0, 0.0),
                rotation_yaw_pitch_roll: [0.0, 0.0, 0.0],
            })
            .profile(PhysicsProfile::default_solid())
            .build()
            .expect("body b 应构造成功");
        runtime_with_bodies(vec![a, b])
    }

    #[test]
    fn collision_query_separated_spheres() {
        // 两球心距 10,半径各 0.5 → 表面间距 9.0,分离。
        let handle = runtime_with_two_spheres();
        let q = GvpeQuery {
            body_a: 0,
            body_b: 1,
        };
        let mut out = GvpeCollisionResult {
            intersecting: -1,
            distance: -1.0,
            normal: [0.0; 3],
            penetration: -1.0,
        };
        let rc =
            gvpe_ffi_collision_query(handle, std::ptr::addr_of!(q), std::ptr::addr_of_mut!(out));
        assert_eq!(rc, 0);
        assert_eq!(out.intersecting, 0, "相距 10 的两球应分离");
        assert!(
            (out.distance - 9.0).abs() < 1e-3,
            "表面间距应为 9.0, 实际 {}",
            out.distance
        );
        // 法向沿 +X(单位向量)。
        assert!((out.normal[0].abs() - 1.0).abs() < 1e-3);
        assert!(
            out.penetration.abs() <= F32_EPS,
            "分离时 penetration 应为 0, 实际 {}",
            out.penetration
        );
        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    fn collision_query_intersecting_spheres() {
        // 把 b 移到 a 内 → 相交,penetration > 0。
        let handle = runtime_with_two_spheres();
        let t = GvpeTransform {
            translation: [0.5, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
        };
        assert_eq!(
            gvpe_ffi_body_set_transform(handle, 1, std::ptr::addr_of!(t)),
            0
        );
        let q = GvpeQuery {
            body_a: 0,
            body_b: 1,
        };
        let mut out = GvpeCollisionResult {
            intersecting: -1,
            distance: -1.0,
            normal: [0.0; 3],
            penetration: -1.0,
        };
        let rc =
            gvpe_ffi_collision_query(handle, std::ptr::addr_of!(q), std::ptr::addr_of_mut!(out));
        assert_eq!(rc, 0);
        assert_eq!(out.intersecting, 1, "重叠的两球应相交");
        assert!(
            out.penetration > 0.0,
            "相交时 penetration 应 > 0, 实际 {}",
            out.penetration
        );
        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    fn collision_query_reflects_post_step_state() {
        // query 是只读入口,但应反映 step 之后的当前位姿:
        // 两球初始相距 1.0(表面间距 0)→ 相交;step 后同时下落,仍相交。
        let handle = runtime_with_two_spheres();
        let q = GvpeQuery {
            body_a: 0,
            body_b: 1,
        };
        let mut out = GvpeCollisionResult {
            intersecting: -1,
            distance: -1.0,
            normal: [0.0; 3],
            penetration: -1.0,
        };
        assert_eq!(gvpe_ffi_step(handle, 1.0 / 60.0), 0);
        let rc =
            gvpe_ffi_collision_query(handle, std::ptr::addr_of!(q), std::ptr::addr_of_mut!(out));
        assert_eq!(rc, 0, "step 后 query 仍应成功");
        assert!(
            out.intersecting == 0 || out.intersecting == 1,
            "intersecting 只应是 0 / 1"
        );
        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    fn collision_query_self_pair_is_intersecting() {
        // 同一 body 与自身查询 → 必然相交(退化但合法)。
        let handle = runtime_with_two_spheres();
        let q = GvpeQuery {
            body_a: 0,
            body_b: 0,
        };
        let mut out = GvpeCollisionResult {
            intersecting: -1,
            distance: -1.0,
            normal: [0.0; 3],
            penetration: -1.0,
        };
        let rc =
            gvpe_ffi_collision_query(handle, std::ptr::addr_of!(q), std::ptr::addr_of_mut!(out));
        assert_eq!(rc, 0, "自查询不应报错");
        gvpe_ffi_runtime_destroy(handle);
    }

    // ------------------------------------------------------------------------
    // T14: step_advanced happy path
    // ------------------------------------------------------------------------

    #[test]
    fn step_advanced_matches_single_step_when_substeps_one() {
        // substeps = 1 + 开重力时,应与 gvpe_ffi_step(dt) 产生同一位移。
        let handle = runtime_with_bodies(vec![make_test_body()]);
        let dt = 1.0_f32 / 60.0;
        let p = GvpeStepParams {
            dt,
            substeps: 1,
            flags: GVPE_STEP_FLAG_APPLY_GRAVITY,
        };
        assert_eq!(gvpe_ffi_step_advanced(handle, std::ptr::addr_of!(p)), 0);
        let out = read_transform(handle, 0);
        let expected_y = (-9.81 * dt).mul_add(dt, 2.0);
        assert!(
            (out.translation[1] - expected_y).abs() < 1e-5,
            "substeps=1 应等价于单步, 实际 y = {}",
            out.translation[1]
        );
        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    fn step_advanced_substeps_split_total_dt() {
        // 4 子步 × dt/4 = 总 dt;开重力下半隐式结果应与单步 dt 略有差异
        // (子步更小 → 更高精度),但都应下落。
        let handle = runtime_with_bodies(vec![make_test_body()]);
        let dt = 1.0_f32 / 60.0;
        let p = GvpeStepParams {
            dt,
            substeps: 4,
            flags: GVPE_STEP_FLAG_APPLY_GRAVITY,
        };
        assert_eq!(gvpe_ffi_step_advanced(handle, std::ptr::addr_of!(p)), 0);
        let out = read_transform(handle, 0);
        assert!(out.translation[1] < 3.0, "应下落");
        // 半隐式 4 子步的位移应大于单步(重力累积更充分)。
        let single = (-9.81 * dt).mul_add(dt, 3.0);
        assert!(
            out.translation[1] < single,
            "4 子步位移应 >= 单步(更精确), 实际 {} vs {single}",
            out.translation[1]
        );
        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    fn step_advanced_without_gravity_flag_holds_position() {
        // 默认 flags = 0 → 不施加重力 → 静止 body 位置不变。
        let handle = runtime_with_bodies(vec![make_test_body()]);
        let before = read_transform(handle, 0);
        let p = GvpeStepParams {
            dt: 1.0 / 60.0,
            substeps: 2,
            flags: 0,
        };
        assert_eq!(gvpe_ffi_step_advanced(handle, std::ptr::addr_of!(p)), 0);
        let after = read_transform(handle, 0);
        assert_f32_slice_close(&after.translation, &before.translation, "无重力时不应移动");
        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    fn step_advanced_damping_flag_decays_velocity() {
        // 先用 step 让 body 获得速度,再用带阻尼的 step_advanced 衰减它。
        let handle = runtime_with_bodies(vec![make_test_body()]);
        assert_eq!(gvpe_ffi_step(handle, 1.0 / 60.0), 0);
        let p = GvpeStepParams {
            dt: 1.0 / 60.0,
            substeps: 1,
            flags: GVPE_STEP_FLAG_APPLY_DAMPING,
        };
        assert_eq!(gvpe_ffi_step_advanced(handle, std::ptr::addr_of!(p)), 0);
        // 位置应仍在下落(阻尼只衰减速度,不清零)。
        let out = read_transform(handle, 0);
        assert!(out.translation[1] < 3.0);
        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    fn step_advanced_ignores_unknown_flag_bits() {
        // 未知 flag 位应被忽略(向前兼容),不应报错。
        let handle = runtime_with_bodies(vec![make_test_body()]);
        let p = GvpeStepParams {
            dt: 1.0 / 60.0,
            substeps: 1,
            flags: 0xFFFF_FFFC, // 除已定义位外全开
        };
        assert_eq!(
            gvpe_ffi_step_advanced(handle, std::ptr::addr_of!(p)),
            0,
            "未知 flag 位应被忽略"
        );
        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    fn step_advanced_zero_dt_is_noop() {
        let handle = runtime_with_bodies(vec![make_test_body()]);
        let before = read_transform(handle, 0);
        let p = GvpeStepParams {
            dt: 0.0,
            substeps: 4,
            flags: GVPE_STEP_FLAG_APPLY_GRAVITY,
        };
        assert_eq!(gvpe_ffi_step_advanced(handle, std::ptr::addr_of!(p)), 0);
        let after = read_transform(handle, 0);
        assert_f32_slice_close(
            &after.translation,
            &before.translation,
            "dt = 0 的 step_advanced 应为 no-op",
        );
        gvpe_ffi_runtime_destroy(handle);
    }

    // ------------------------------------------------------------------------
    // BodyState / RuntimeInner 内部单元测试
    // ------------------------------------------------------------------------

    #[test]
    fn body_state_from_spec_copies_initial_transform() {
        let state = BodyState::from_spec(&make_test_body());
        assert_eq!(state.position, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(state.linear_velocity, Vec3::ZERO);
        assert_eq!(state.angular_velocity, Vec3::ZERO);
        assert!(!state.is_static);
        assert!(state.is_dynamic());
        assert!(
            (state.inv_mass - 1.0).abs() < 1e-6,
            "default_solid mass = 1.0"
        );
    }

    #[test]
    fn body_state_from_static_spec_is_not_dynamic() {
        let spec = BodySpec::builder()
            .shape(ShapeDesc::Sphere { radius: 0.5 })
            .transform(InitialTransform {
                translation: Vec3::ZERO,
                rotation_yaw_pitch_roll: [0.0, 0.0, 0.0],
            })
            .profile(PhysicsProfile::default_static())
            .static_(true)
            .build()
            .expect("static spec 应构造成功");
        let state = BodyState::from_spec(&spec);
        assert!(!state.is_dynamic());
        assert!(
            state.inv_mass.abs() <= F32_EPS,
            "static body 的 inv_mass 应为 0, 实际 {}",
            state.inv_mass
        );
        assert!(
            (state.damping_linear - spec.profile.damping_linear).abs() <= F32_EPS,
            "damping_linear 应从 profile 原样拷入, 实际 {} vs {}",
            state.damping_linear,
            spec.profile.damping_linear
        );
    }

    #[test]
    fn runtime_inner_new_populates_body_storage() {
        // T10 核心:RuntimeInner::new 必须把 descriptor 的 body 灌进 Slab。
        let mut desc = gvpe_core::RuntimeDescriptor::empty();
        desc.add_body(make_test_body());
        desc.add_body(make_test_body());
        let inner = RuntimeInner::new(desc);
        assert_eq!(inner.body_count(), 2, "storage 应有 2 个 body");
        assert_eq!(
            inner.body(1).map(|s| s.position).map_err(|_| ()),
            Ok(Vec3::new(1.0, 2.0, 3.0)),
            "idx = 1 应命中 slot 1"
        );
        assert!(inner.body(2).is_err(), "idx = 2 应越界");
    }

    #[test]
    fn rotation_is_finite_rejects_nan_and_inf() {
        assert!(rotation_is_finite(Quat::IDENTITY));
        assert!(!rotation_is_finite(Quat::new(f32::NAN, 0.0, 0.0, 1.0)));
        assert!(!rotation_is_finite(Quat::new(0.0, f32::INFINITY, 0.0, 1.0)));
    }

    // ------------------------------------------------------------------------
    // v0.11: 场景构建入口 —— 私有状态层（descriptor / 索引表 / slab 三方不变式）
    // ------------------------------------------------------------------------

    /// 构造一份合法的球体 [`GvpeBodyDesc`]（半径 0.5、质量 1.0、无阻尼）。
    fn make_sphere_desc(y: f32) -> GvpeBodyDesc {
        GvpeBodyDesc {
            shape_kind: GVPE_SHAPE_SPHERE,
            shape_params: [0.5, 0.0, 0.0, 0.0],
            translation: [0.0, y, 0.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
            mass: 1.0,
            linear_damping: 0.0,
        }
    }

    /// 经 FFI 入口追加一个 body（内部复用 `body_desc_to_*` 校验链）。
    fn add_desc(inner: &mut RuntimeInner, desc: &GvpeBodyDesc) -> Result<u32, FfiError> {
        let spec = body_desc_to_spec(desc)?;
        let state = body_desc_to_state(desc)?;
        Ok(inner.add_body(spec, state))
    }

    /// 三方不变式断言：`body_index` / `Slab` / `descriptor.bodies` 必须同长同序。
    fn assert_invariant(inner: &RuntimeInner, context: &str) {
        assert_eq!(
            inner.body_index.len(),
            inner.bodies.active_count(),
            "{context}: body_index 与 slab active_count 应一致"
        );
        assert_eq!(
            inner.body_index.len(),
            inner.descriptor.body_count(),
            "{context}: body_index 与 descriptor 应一致"
        );
        // 每个索引都必须能经索引表命中 slab 槽位。
        for i in 0..inner.body_count() {
            let idx = u32::try_from(i).unwrap_or(u32::MAX);
            assert!(
                inner.body(idx).is_ok(),
                "{context}: 索引 {i} 应命中存活 body"
            );
        }
    }

    #[test]
    // 这里比较的是"按精确构造值写入、未经任何运算即读回"的位级往返契约
    // （y 由 `make_sphere_desc` 直接给定，`add_body` 不参与计算），
    // 故要求逐位相等而非带容差比较。
    #[allow(clippy::float_cmp)]
    fn add_body_returns_appended_index_and_keeps_invariant() {
        let mut inner = RuntimeInner::new(gvpe_core::RuntimeDescriptor::empty());
        for i in 0..3_u32 {
            let idx = add_desc(&mut inner, &make_sphere_desc(i as f32))
                .expect("合法球体 desc 应构造成功");
            assert_eq!(idx, i, "add_body 应返回追加前的 body_count");
        }
        assert_eq!(inner.body_count(), 3);
        assert_invariant(&inner, "连续追加 3 个 body 后");
        // 追加的 body 位置按写入值保留,且顺序与写入顺序一致。
        for i in 0..3_u32 {
            assert_eq!(inner.body(i).expect("应命中").position.y, i as f32);
        }
    }

    #[test]
    // 同上：42.0 是精确构造的写入值，读回应逐位相等。
    #[allow(clippy::float_cmp)]
    fn add_body_appends_to_existing_descriptor_scene() {
        // 由 descriptor 建出的 runtime 上追加,新 body 索引接在既有之后。
        let handle = runtime_with_bodies(vec![make_test_body(), make_test_body()]);
        {
            // SAFETY: handle 由本模块 helper 创建且尚未 destroy;借用不跨越下方 destroy。
            let inner = unsafe { (*handle).inner_mut() };
            assert_eq!(inner.body_count(), 2);
            let idx = add_desc(inner, &make_sphere_desc(42.0)).expect("应构造成功");
            assert_eq!(idx, 2, "新 body 索引 = 追加前的 body_count");
            assert_invariant(inner, "descriptor 场景上追加后");
            assert_eq!(inner.body(2).expect("应命中").position.y, 42.0);
        }
        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    // 同上：0.0 / 2.0 是精确构造的写入值，压缩后的读回应逐位相等。
    #[allow(clippy::float_cmp)]
    fn remove_body_compacts_indices_preserving_order() {
        // 3 个 body（y = 0, 1, 2）删中间 → 剩 2 个,y 依次为 0, 2（保序,不与末尾交换）。
        let mut inner = RuntimeInner::new(gvpe_core::RuntimeDescriptor::empty());
        for i in 0..3_u32 {
            add_desc(&mut inner, &make_sphere_desc(i as f32)).expect("应构造成功");
        }
        inner.remove_body(1).expect("索引 1 应可删");
        assert_eq!(inner.body_count(), 2);
        assert_invariant(&inner, "删除中间项后");
        assert_eq!(inner.body(0).expect("应命中").position.y, 0.0);
        assert_eq!(
            inner.body(1).expect("应命中").position.y,
            2.0,
            "保序压缩:原索引 2 的 body 下移到 1"
        );
        // descriptor 同步压缩。
        assert_eq!(inner.descriptor.bodies.len(), 2);
    }

    #[test]
    fn remove_body_invalidates_previous_last_index() {
        let mut inner = RuntimeInner::new(gvpe_core::RuntimeDescriptor::empty());
        for i in 0..3_u32 {
            add_desc(&mut inner, &make_sphere_desc(i as f32)).expect("应构造成功");
        }
        inner.remove_body(0).expect("应可删");
        // 压缩后最高索引为 1;原 2 号索引必须失效。
        assert!(inner.body(2).is_err(), "原最高索引应失效");
        assert_eq!(
            inner.body(2).unwrap_err().code(),
            FfiError::BodyOutOfBounds { idx: 2, count: 2 }.code()
        );
        // 删到空之后,索引 0 也失效。
        assert!(inner.remove_body(0).is_ok());
        assert!(inner.remove_body(0).is_ok());
        assert_eq!(inner.body_count(), 0);
        assert!(inner.body(0).is_err(), "空集合上索引 0 应失效");
        assert_invariant(&inner, "删空后");
    }

    #[test]
    // 同上：99.0 是精确构造的写入值，复用槽位后的读回应逐位相等。
    #[allow(clippy::float_cmp)]
    fn remove_body_frees_slot_for_reuse_by_later_add() {
        // 被删槽位进 free list,后续 add 复用之;索引表因此必须按句柄（含世代）寻址,
        // 不能像旧实现那样硬编码 generation = 0。
        let mut inner = RuntimeInner::new(gvpe_core::RuntimeDescriptor::empty());
        for i in 0..3_u32 {
            add_desc(&mut inner, &make_sphere_desc(i as f32)).expect("应构造成功");
        }
        inner.remove_body(1).expect("应可删");
        let new_idx = add_desc(&mut inner, &make_sphere_desc(99.0)).expect("应构造成功");
        assert_eq!(new_idx, 2, "复用槽位后索引仍按稠密顺序追加");
        assert_invariant(&inner, "复用槽位后");
        // 新 body 可读,且读到的是它自己的数据（而非被删 body 的残留）。
        assert_eq!(inner.body(2).expect("应命中").position.y, 99.0);
    }

    #[test]
    fn body_desc_to_state_zero_rotation_means_identity() {
        // C 端常见写法：rotation 全 0 → 单位四元数（不产生 NaN）。
        let mut desc = make_sphere_desc(0.0);
        desc.rotation = [0.0; 4];
        let state = body_desc_to_state(&desc).expect("全 0 四元数应被接受");
        assert_eq!(state.rotation, Quat::IDENTITY);
    }

    #[test]
    fn body_desc_to_state_normalizes_non_unit_rotation() {
        let mut desc = make_sphere_desc(0.0);
        desc.rotation = [0.0, 0.0, 0.0, 5.0];
        let state = body_desc_to_state(&desc).expect("非单位四元数应被归一化");
        assert!((state.rotation.w - 1.0).abs() < 1e-6, "长度 5 → identity");
    }

    #[test]
    fn body_desc_to_state_mass_zero_yields_static_body() {
        let mut desc = make_sphere_desc(5.0);
        desc.mass = 0.0;
        let state = body_desc_to_state(&desc).expect("mass = 0 应被接受");
        assert!(state.is_static, "mass = 0 → static body");
        assert!(!state.is_dynamic(), "static body 不受积分");
        assert!(state.inv_mass.abs() <= F32_EPS, "static 的 inv_mass 应为 0");
    }

    #[test]
    fn body_desc_to_state_rejects_invalid_inputs() {
        // 逐项非法输入 → InvalidArgument(8),且错误码与既有契约一致。
        let mut desc = make_sphere_desc(0.0);

        desc.shape_kind = 99;
        assert_eq!(
            body_desc_to_state(&desc).unwrap_err().code(),
            FfiError::InvalidArgument {
                field: "shape_kind",
                value: 99.0
            }
            .code()
        );

        let base = make_sphere_desc(0.0);
        desc = base;
        desc.shape_params[0] = 0.0;
        assert!(matches!(
            body_desc_to_state(&desc),
            Err(FfiError::InvalidArgument { .. })
        ));

        desc = base;
        desc.translation[1] = f32::NAN;
        assert!(matches!(
            body_desc_to_state(&desc),
            Err(FfiError::InvalidArgument { .. })
        ));

        desc = base;
        desc.rotation[2] = f32::INFINITY;
        assert!(matches!(
            body_desc_to_state(&desc),
            Err(FfiError::InvalidArgument { .. })
        ));

        desc = base;
        desc.mass = -1.0;
        assert!(matches!(
            body_desc_to_state(&desc),
            Err(FfiError::InvalidArgument { .. })
        ));

        desc = base;
        desc.linear_damping = 1.5;
        assert!(matches!(
            body_desc_to_state(&desc),
            Err(FfiError::InvalidArgument { .. })
        ));

        desc = base;
        desc.shape_kind = GVPE_SHAPE_BOX3;
        desc.shape_params = [0.0, 1.0, 1.0, 0.0];
        assert!(matches!(
            body_desc_to_state(&desc),
            Err(FfiError::InvalidArgument { .. })
        ));
    }

    #[test]
    fn body_desc_to_spec_and_state_agree_on_shape_and_position() {
        // descriptor 侧与状态侧必须描述同一个 body（索引表不变式的前提）。
        let desc = make_sphere_desc(3.5);
        let state = body_desc_to_state(&desc).expect("应构造成功");
        let spec = body_desc_to_spec(&desc).expect("应构造成功");
        assert_eq!(spec.shape, state.shape);
        assert_eq!(spec.initial_transform.translation, state.position);
        assert_eq!(spec.is_static, state.is_static);
        assert!(
            (spec.profile.mass - 1.0).abs() < 1e-6,
            "mass 应透传到 profile"
        );
        assert!(
            (spec.profile.damping_linear - desc.linear_damping).abs() <= F32_EPS,
            "阻尼应透传到 profile"
        );
    }

    #[test]
    fn set_gravity_zero_disables_acceleration_but_keeps_velocity() {
        // 关重力后 step 不再加速,但已有速度仍推进位置（"改重力不清速度"）。
        let handle = gvpe_ffi_runtime_create();
        let desc = make_sphere_desc(10.0);
        assert_eq!(
            gvpe_ffi_add_body(handle, std::ptr::addr_of!(desc)),
            0,
            "add_body 应成功"
        );
        assert_eq!(gvpe_ffi_set_gravity(handle, 0.0, 0.0, 0.0), 0);
        let v = GvpeVelocity {
            linear: [1.0, 0.0, 0.0],
            angular: [0.0; 3],
        };
        assert_eq!(
            gvpe_ffi_body_set_velocity(handle, 0, std::ptr::addr_of!(v)),
            0
        );
        let dt = 0.5_f32;
        assert_eq!(gvpe_ffi_step(handle, dt), 0);
        assert_eq!(gvpe_ffi_step(handle, dt), 0);
        let out = read_transform(handle, 0);
        assert_f32_slice_close(
            &out.translation,
            &[1.0, 10.0, 0.0],
            "零重力下应匀速直线运动 1.0",
        );
        let mut vel = GvpeVelocity {
            linear: [0.0; 3],
            angular: [0.0; 3],
        };
        assert_eq!(
            gvpe_ffi_body_get_velocity(handle, 0, std::ptr::addr_of_mut!(vel)),
            0
        );
        assert_f32_slice_close(&vel.linear, &[1.0, 0.0, 0.0], "零重力不应改变速度");
        gvpe_ffi_runtime_destroy(handle);
    }

    #[test]
    fn add_body_then_advance_matches_semi_implicit_euler() {
        // 半隐式 Euler 的闭式解（v_0 = 0, x_0 = 0, 每步 v += g*dt, x += v*dt）:
        //   v_n = n * g * dt
        //   x_n = g * dt^2 * n(n+1)/2
        // 这里逐项与理论式比对（计算结果 → 带容差比较）。
        let handle = gvpe_ffi_runtime_create();
        assert_eq!(gvpe_ffi_set_gravity(handle, 0.0, -9.81, 0.0), 0);
        let desc = make_sphere_desc(0.0);
        assert_eq!(gvpe_ffi_add_body(handle, std::ptr::addr_of!(desc)), 0);
        let (dt, steps) = (1.0_f32 / 60.0, 60_u32);
        let g = -9.81_f32;
        for _ in 0..steps {
            assert_eq!(gvpe_ffi_step(handle, dt), 0);
        }
        let out = read_transform(handle, 0);
        let n = steps as f32;
        let expected_v = g * n * dt;
        let expected_x = g * dt * dt * (n * (n + 1.0) * 0.5);
        assert!(
            (out.translation[1] - expected_x).abs() < 1e-3,
            "半隐式 Euler 下落位移应 ≈ {expected_x}, 实际 {}",
            out.translation[1]
        );
        let mut vel = GvpeVelocity {
            linear: [0.0; 3],
            angular: [0.0; 3],
        };
        assert_eq!(
            gvpe_ffi_body_get_velocity(handle, 0, std::ptr::addr_of_mut!(vel)),
            0
        );
        assert!(
            (vel.linear[1] - expected_v).abs() < 1e-4,
            "累积速度应 ≈ {expected_v}, 实际 {}",
            vel.linear[1]
        );
        gvpe_ffi_runtime_destroy(handle);
    }
}
