#ifndef GVPE_FFI_INCLUDE_GVPE_H
#define GVPE_FFI_INCLUDE_GVPE_H

#pragma once

/* 由 cbindgen 自动生成，请勿手工编辑（per 26_tech_selection.md）。
 * 重新生成：crates/gvpe-ffi/ 下执行
 *   cbindgen --config cbindgen.toml --crate gvpe-ffi -o include/gvpe.h
 */

#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>

/**
 * 成功（无错误）。
 *
 * 注意:`0` 既是成功码,也是 [`FfiError::code`] 的保留值 ——
 * [`FfiError`] 的所有变体都映射到 `1..=9`,不占用 `0`。
 */
#define GVPE_OK 0

/**
 * 句柄或必需指针为 null（[`FfiError::NullHandle`],错误码 `1`）。
 */
#define GVPE_ERR_NULL_HANDLE 1

/**
 * 句柄已销毁 / 无效（[`FfiError::DanglingHandle`],错误码 `2`）。
 */
#define GVPE_ERR_DANGLING_HANDLE 2

/**
 * Runtime 为空（无 body）（[`FfiError::EmptyRuntime`],错误码 `3`）。
 */
#define GVPE_ERR_EMPTY_RUNTIME 3

/**
 * body 索引越界（[`FfiError::BodyOutOfBounds`],错误码 `4`）。
 */
#define GVPE_ERR_BODY_OUT_OF_BOUNDS 4

/**
 * `gvpe-core` 错误透传（[`FfiError::Core`],错误码 `5`）。
 */
#define GVPE_ERR_CORE 5

/**
 * 边界 panic 被捕获（[`FfiError::Panic`],错误码 `6`）。
 */
#define GVPE_ERR_PANIC 6

/**
 * 未知 / 兜底错误（[`FfiError::Unknown`],错误码 `7`）。
 */
#define GVPE_ERR_UNKNOWN 7

/**
 * 参数非法（[`FfiError::InvalidArgument`],错误码 `8`）。
 */
#define GVPE_ERR_INVALID_ARGUMENT 8

/**
 * 形状不被窄相位支持（[`FfiError::ShapeUnsupported`],错误码 `9`）。
 */
#define GVPE_ERR_SHAPE_UNSUPPORTED 9

/**
 * [`GvpeStepParams::flags`] 位:子步内应用重力（默认关）。
 *
 * 关时所有 dynamic body 不受重力,只按现有速度积分。
 */
#define GVPE_STEP_FLAG_APPLY_GRAVITY (1 << 0)

/**
 * [`GvpeStepParams::flags`] 位:子步内应用 profile 线性阻尼（默认关）。
 */
#define GVPE_STEP_FLAG_APPLY_DAMPING (1 << 1)

/**
 * [`GvpeBodyDesc::shape_kind`] 值:球体（[`ShapeDesc::Sphere`]）。
 */
#define GVPE_SHAPE_SPHERE 0

/**
 * [`GvpeBodyDesc::shape_kind`] 值:轴对齐盒（[`ShapeDesc::Box3`]）。
 */
#define GVPE_SHAPE_BOX3 1

/**
 * [`GvpeBodyDesc::shape_kind`] 值:平面（[`ShapeDesc::Plane`];窄相位
 * [`gvpe_ffi_collision_query`] 不支持,见 [`FfiError::ShapeUnsupported`]）。
 */
#define GVPE_SHAPE_PLANE 2

/**
 * Runtime opaque 句柄（C ABI 端类型 = `GvpeRuntime*`）。
 *
 * C 端不可解引用,只能传回 destroy / step / query 系列函数。
 *
 * 布局不变式:单字段 `#[repr(C)]` 结构体与其唯一字段（裸指针）逐位同布局,
 * 因此各 `#[no_mangle]` 入口的 `*mut GvpeRuntime` ABI 与等价于 `*mut ()`
 * 的写法一致;该不变式由 `tests/scene.rs` 的
 * `gvpe_runtime_handle_layout_is_one_pointer` 测试守护。
 */
typedef struct GvpeRuntime {
    /**
     * 指向 runtime 内部状态的裸指针。**C 端不要读取此字段** ——
     * 句柄语义上是不透明的。
     */
    void *inner;
} GvpeRuntime;

/**
 * 跨 FFI 边界的 transform 描述（translation + rotation）。
 *
 * C 端定义:
 * ```c
 * typedef struct {
 *     float translation[3];
 *     float rotation[4];  // quaternion (x, y, z, w)
 * } GvpeTransform;
 * ```
 *
 * 字段顺序与 [`gvpe_math::Transform`] 一致（translation 在前,rotation 在后）,
 * 但 v0.9 skeleton 单独定义 FFI struct 而非直接 re-export `Transform`:
 * - `Transform` 16 字节对齐（`Quat` 对齐）会增加 C 端 padding 复杂度;
 * - FFI struct 显式 `align(4)` 与 C 端 `float[3]` / `float[4]` 数组布局一致。
 */
typedef struct GvpeTransform {
    /**
     * translation xyz（世界坐标,米）。
     */
    float translation[3];
    /**
     * rotation xyzw（单位四元数;`rotation_w` 在 `translation[2]` 之后第 16 字节起始）。
     */
    float rotation[4];
} GvpeTransform;

/**
 * 窄相位碰撞查询请求（T14: [`gvpe_ffi_collision_query`] 的输入）。
 *
 * C 端定义:
 * ```c
 * typedef struct {
 *     uint32_t body_a;
 *     uint32_t body_b;
 * } GvpeQuery;
 * ```
 *
 * 布局:`2 × u32` = 8 字节,4 字节对齐,无 padding。
 */
typedef struct GvpeQuery {
    /**
     * 查询体 A 的 FFI body 索引（`0 <= idx < body_count`）。
     */
    uint32_t body_a;
    /**
     * 查询体 B 的 FFI body 索引。
     */
    uint32_t body_b;
} GvpeQuery;

/**
 * 窄相位碰撞查询结果（T14: [`gvpe_ffi_collision_query`] 的输出）。
 *
 * C 端定义:
 * ```c
 * typedef struct {
 *     int32_t  intersecting;   // 0 = 分离, 1 = 相交
 *     float    distance;       // 分离时的表面间距（相交时为 0）
 *     float    normal[3];      // 单位法向 a -> b（相交时来自 EPA 穿透法向）
 *     float    penetration;    // 穿透深度（>= 0; 分离时为 0）
 * } GvpeCollisionResult;
 * ```
 *
 * 布局:`int32_t + f32 + [f32;3] + f32` = 4+4+12+4 = 24 字节,4 字节对齐。
 */
typedef struct GvpeCollisionResult {
    /**
     * 是否相交（`0` = 分离 / `1` = 相交）。
     */
    int32_t intersecting;
    /**
     * 分离时的表面最近距离（`>= 0`;相交时为 `0.0`）。
     */
    float distance;
    /**
     * 单位法向 `a -> b`（相交时为 EPA 穿透法向）。
     */
    float normal[3];
    /**
     * 穿透深度（`>= 0`;分离时为 `0.0`）。
     */
    float penetration;
} GvpeCollisionResult;

/**
 * 参数化步进请求（T14: [`gvpe_ffi_step_advanced`] 的输入）。
 *
 * C 端定义:
 * ```c
 * typedef struct {
 *     float    dt;
 *     uint32_t substeps;   // 必须 >= 1
 *     uint32_t flags;      // 位标志, 见 GVPE_STEP_FLAG_*
 * } GvpeStepParams;
 * ```
 *
 * 布局:`f32 + u32 + u32` = 12 字节,4 字节对齐。
 */
typedef struct GvpeStepParams {
    /**
     * 总时间步长（秒）;内部按 `substeps` 均分为 `dt / substeps`。
     */
    float dt;
    /**
     * 子步数（必须 `>= 1`;`0` 返 [`FfiError::InvalidArgument`]）。
     */
    uint32_t substeps;
    /**
     * 位标志（[`GVPE_STEP_FLAG_APPLY_GRAVITY`] / [`GVPE_STEP_FLAG_APPLY_DAMPING`]）。
     */
    uint32_t flags;
} GvpeStepParams;

/**
 * 跨 FFI 边界的 body 描述（[`gvpe_ffi_add_body`] 的输入）。
 *
 * C 端定义:
 * ```c
 * #define GVPE_SHAPE_SPHERE 0u
 * #define GVPE_SHAPE_BOX3   1u
 * #define GVPE_SHAPE_PLANE  2u
 *
 * typedef struct {
 *     uint32_t shape_kind;       // GVPE_SHAPE_*
 *     float    shape_params[4];  // sphere: [r, -, -, -]
 *                                // box3:   [hx, hy, hz, -]
 *                                // plane:  [nx, ny, nz, offset]
 *     float    translation[3];   // 世界坐标初始位置(米)
 *     float    rotation[4];      // 初始四元数 xyzw;全 0 视为单位四元数
 *     float    mass;             // kg;<= 0 → static body
 *     float    linear_damping;   // 线性阻尼系数,须 ∈ [0, 1]
 * } GvpeBodyDesc;
 * ```
 *
 * 布局:`u32 + [f32;4] + [f32;3] + [f32;4] + f32 + f32`
 * = `4+16+12+16+4+4` = 56 字节,4 字节对齐,无 padding。
 *
 * `shape_params` 是**打平的可选参数槽**（不是 union,保证 `Pod` 无效位）:
 * 各 kind 只读前若干个分量,其余分量被忽略。
 * 初始线速度 / 角速度**不**在本结构体内 —— 用
 * [`gvpe_ffi_body_set_velocity`] 注入（[`BodySpec`] 亦不携带初速度字段）。
 */
typedef struct GvpeBodyDesc {
    /**
     * 形状种类（[`GVPE_SHAPE_SPHERE`] / [`GVPE_SHAPE_BOX3`] / [`GVPE_SHAPE_PLANE`]）。
     */
    uint32_t shape_kind;
    /**
     * 形状参数槽（按 `shape_kind` 解释,见类型文档）。
     */
    float shape_params[4];
    /**
     * 世界坐标初始位置（米）。
     */
    float translation[3];
    /**
     * 初始旋转四元数 `xyzw`（全 0 → 单位四元数;非单位四元数会被归一化）。
     */
    float rotation[4];
    /**
     * 质量（kg）;`<= 0.0` 表示 static body（不受重力 / 积分影响）。
     */
    float mass;
    /**
     * 线速度阻尼系数,须落在 `[0, 1]`;`0.0` = 无阻尼。
     */
    float linear_damping;
} GvpeBodyDesc;

/**
 * 跨 FFI 边界的速度（[`gvpe_ffi_body_set_velocity`] 的输入 /
 * [`gvpe_ffi_body_get_velocity`] 的输出）。
 *
 * C 端定义:
 * ```c
 * typedef struct {
 *     float linear[3];   // 线速度(米/秒,世界系)
 *     float angular[3];  // 角速度(弧度/秒,世界系)
 * } GvpeVelocity;
 * ```
 *
 * 布局:`[f32;3] + [f32;3]` = 24 字节,4 字节对齐,无 padding。
 */
typedef struct GvpeVelocity {
    /**
     * 线速度（米/秒,世界系）。
     */
    float linear[3];
    /**
     * 角速度（弧度/秒,世界系）。
     */
    float angular[3];
} GvpeVelocity;

#ifdef __cplusplus
extern "C" {
#endif // __cplusplus

/**
 * 创建 runtime;返非空指针 = 成功,`null` = 失败（含 panic 捕获）。
 *
 * C 端签名: `GvpeRuntime* gvpe_ffi_runtime_create(void);`
 *
 * 失败原因（v0.9 skeleton）: 内存分配失败 / panic（实际仅理论存在,
 * `Box::new` 在 1.x 默认不返回 null,OOM 时会直接 abort）;返 `null`
 * 仅为防御性约定。
 */
struct GvpeRuntime *gvpe_ffi_runtime_create(void);

/**
 * 销毁 runtime;句柄为 `null` 时 no-op,不 panic。
 *
 * C 端签名: `void gvpe_ffi_runtime_destroy(GvpeRuntime* handle);`
 *
 * **double-free UB 责任**: 本函数假设 `handle` 来自 [`gvpe_ffi_runtime_create`]
 * 且未被 destroy 两次;C 端需自行保证（典型做法: 销毁后立即将句柄置 `null`）。
 */
void gvpe_ffi_runtime_destroy(struct GvpeRuntime *handle);

/**
 * 单步推进;返 `0` = 成功,非 0 = 错误码。
 *
 * C 端签名: `int32_t gvpe_ffi_step(GvpeRuntime* handle, float dt);`
 *
 * **v0.10 行为（T11）**: 对全部 dynamic body 走半隐式（symplectic）Euler,
 * 真的改写 body state（位置 / 线速度）:
 * `v += gravity * dt; x += v * dt`。此后
 * [`gvpe_ffi_body_get_transform`] 读到的是**积分后**的 transform。
 * `dt == 0.0` 是合法 no-op（不推进状态,仅计数 +1）—— 与既有契约一致。
 * static body 不受积分影响。
 *
 * **solver / 接触约束接入留 v0.11**: 本函数**不做** body 间碰撞响应,
 * [`gvpe_ffi_collision_query`] 是独立的只读查询入口。
 *
 * 错误码:
 * - `1` (`NullHandle`): handle 为 null。
 * - `7` (`Unknown`): dt 为负或 NaN（既有契约）。
 * - `6` (`Panic`): 内部 panic 被 catch。
 */
int32_t gvpe_ffi_step(struct GvpeRuntime *handle, float dt);

/**
 * body 数量;返 `>= 0` = 数量,`< 0` = 错误码的绝对值。
 *
 * C 端签名: `int32_t gvpe_ffi_body_count(GvpeRuntime* handle);`
 *
 * v0.10 起读 **body state storage**（`Slab::active_count`）而非 descriptor。
 *
 * 错误码（C 端按需取负或与 0 比较均可）:
 * - `1` (`NullHandle`): handle 为 null。
 * - `7` (`Unknown`): body 数量超出 `i32` 范围（实际不可能,`usize` ≤ `i32::MAX`）。
 * - `6` (`Panic`): 内部 panic。
 */
int32_t gvpe_ffi_body_count(struct GvpeRuntime *handle);

/**
 * 获取 body 当前 transform;成功填 `out` 并返 `0`,失败返错误码。
 *
 * C 端签名:
 * ```c
 * int32_t gvpe_ffi_body_get_transform(
 *     GvpeRuntime* handle, uint32_t body_idx, GvpeTransform* out
 * );
 * ```
 *
 * **v0.10 行为（T10/T11）**: 读 body state storage,因此返回的是
 * [`gvpe_ffi_step`] 积分**之后**的位置 / 旋转（不再是 `initial_transform`）。
 * 零步时等价于 `initial_transform`（storage 构造时由其灌入）。
 *
 * 错误码:
 * - `1` (`NullHandle`): handle 或 `out` 为 null。
 * - `4` (`BodyOutOfBounds`): `body_idx >= body_count()`。
 * - `6` (`Panic`): 内部 panic。
 */
int32_t gvpe_ffi_body_get_transform(struct GvpeRuntime *handle,
                                    uint32_t body_idx,
                                    struct GvpeTransform *out);

/**
 * 写 body 的位置 / 旋转（teleport）;成功返 `0`,失败返错误码。
 *
 * C 端签名:
 * ```c
 * int32_t gvpe_ffi_body_set_transform(
 *     GvpeRuntime* handle, uint32_t body_idx, const GvpeTransform* transform
 * );
 * ```
 *
 * **v0.10 行为（T14）**: 直接改写 body state storage 中的
 * `position` / `rotation`;线速度 / 角速度**保持不变**
 * （teleport 只改位姿,不动速度 —— 与引擎侧 teleport 语义一致）。
 * 旋转四元数会被归一化;非有限分量（`NaN` / `Inf`）退化为单位四元数。
 * 后续 [`gvpe_ffi_step`] 会从新位姿继续积分。
 *
 * 错误码:
 * - `1` (`NullHandle`): handle 或 `transform` 为 null。
 * - `4` (`BodyOutOfBounds`): `body_idx >= body_count()`。
 * - `6` (`Panic`): 内部 panic。
 */
int32_t gvpe_ffi_body_set_transform(struct GvpeRuntime *handle,
                                    uint32_t body_idx,
                                    const struct GvpeTransform *transform);

/**
 * 两个 body 之间的窄相位碰撞查询（GJK 距离 + EPA 穿透深度）。
 *
 * C 端签名:
 * ```c
 * int32_t gvpe_ffi_collision_query(
 *     GvpeRuntime* handle, const GvpeQuery* query, GvpeCollisionResult* out
 * );
 * ```
 *
 * **v0.10 行为（T14）**: 读 body state storage 中两个 body 的**当前**位姿,
 * 构造 [`CollisionShape`] 后走 `gvpe-collision` 的 `gjk` / `epa`:
 * - `gjk` 返分离 → `intersecting = 0`,填 `distance` + `normal`。
 * - `gjk` 返相交 → `intersecting = 1`,填 `penetration` + EPA 法向
 *   （EPA 未收敛时 `penetration = 0.0` 且 `normal` 为零向量）。
 *
 * **这是只读查询入口**: 本函数**不**参与 [`gvpe_ffi_step`] 的推进
 * （body 间碰撞响应留 v0.11 solver / contact 阶段）。
 *
 * 支持形状:[`ShapeDesc::Sphere`] / [`ShapeDesc::Box3`];
 * [`ShapeDesc::Plane`] 返 `9`（[`FfiError::ShapeUnsupported`]）——
 * 非闭合体不适用 GJK / EPA。
 *
 * 错误码:
 * - `1` (`NullHandle`): handle / `query` / `out` 任一为 null。
 * - `4` (`BodyOutOfBounds`): `body_a` 或 `body_b` 越界。
 * - `9` (`ShapeUnsupported`): 任一体形状不被窄相位支持。
 * - `6` (`Panic`): 内部 panic。
 */
int32_t gvpe_ffi_collision_query(struct GvpeRuntime *handle,
                                 const struct GvpeQuery *query,
                                 struct GvpeCollisionResult *out);

/**
 * 带 substeps / flags 的参数化步进;成功返 `0`,失败返错误码。
 *
 * C 端签名:
 * ```c
 * int32_t gvpe_ffi_step_advanced(
 *     GvpeRuntime* handle, const GvpeStepParams* params
 * );
 * ```
 *
 * **v0.10 行为（T14）**: 把总 `dt` 均分成 `substeps` 个子步依次积分
 * （每个子步 `dt / substeps`）,比单次 [`gvpe_ffi_step`] 在大步长下更稳。
 * `flags` 位控制:
 * - [`GVPE_STEP_FLAG_APPLY_GRAVITY`] — 子步内施加重力（默认**关**;
 *   与 [`gvpe_ffi_step`] 恒施加重力不同,故默认关以免与该入口行为混淆）。
 * - [`GVPE_STEP_FLAG_APPLY_DAMPING`] — 子步内应用线性阻尼（默认关）。
 *
 * 未知 flag 位被忽略（向前兼容:新增位不破坏旧 C 端）。
 * `step_count` 按**子步数**递增（本函数一次调用最多加 `substeps`）。
 *
 * 错误码:
 * - `1` (`NullHandle`): handle 或 `params` 为 null。
 * - `8` (`InvalidArgument`): `substeps == 0`,或 `dt` 为 `NaN` / `Inf` / 负数。
 * - `6` (`Panic`): 内部 panic。
 */
int32_t gvpe_ffi_step_advanced(struct GvpeRuntime *handle, const struct GvpeStepParams *params);

/**
 * 追加一个 body;成功返 `0`,失败返错误码。
 *
 * C 端签名:
 * ```c
 * int32_t gvpe_ffi_add_body(GvpeRuntime* handle, const GvpeBodyDesc* desc);
 * ```
 *
 * **追加语义**:新 body 的 FFI 索引 = 调用前的
 * [`gvpe_ffi_body_count`] 返回值（只在尾部追加,不重排既有索引）。
 *
 * **新 body 的状态**取自 `desc`（形状 / 初始位姿 / 质量 / 阻尼）,
 * 线速度与角速度初始化为 0 —— 需要初速度时紧随其后调
 * [`gvpe_ffi_body_set_velocity`]。`mass <= 0.0` 的 body 为 static
 * （不受 [`gvpe_ffi_step`] 的重力 / 积分影响）。
 *
 * 校验失败时**不**改动 runtime（原子失败）:descriptor 与 body 存储在
 * [`body_desc_to_spec`] / [`body_desc_to_state`] 全部成功之后才写入。
 *
 * 错误码:
 * - `1` (`NullHandle`): handle 或 `desc` 为 null。
 * - `8` (`InvalidArgument`): `shape_kind` 未知、`shape_params` 非正 /
 *   非有限、`translation` / `rotation` 含 `NaN` / `Inf`、`mass` 为 `NaN` /
 *   负数、`linear_damping` 非有限或不在 `[0, 1]`。
 * - `6` (`Panic`): 内部 panic。
 */
int32_t gvpe_ffi_add_body(struct GvpeRuntime *handle, const struct GvpeBodyDesc *desc);

/**
 * 移除一个 body;成功返 `0`,失败返错误码。
 *
 * C 端签名:
 * ```c
 * int32_t gvpe_ffi_remove_body(GvpeRuntime* handle, uint32_t body_idx);
 * ```
 *
 * **保序压缩语义**（C 端易踩坑点,务必照此使用）:
 * - `body_idx` 是**当前存活集合上的稠密 0 基索引**,合法区间
 *   `0 .. gvpe_ffi_body_count()`;
 * - 删除后原索引 `> body_idx` 的 body **各自下移一格**（`body_idx` 号位
 *   变成原来的 `body_idx + 1` 号 body）;
 * - 新的最高索引为 `body_count() - 1`,原 `body_count()` 索引**立即失效**
 *   （后续访问返 `4`）;
 * - 被删 body 的存储槽位可能被后续 [`gvpe_ffi_add_body`] 复用,因此
 *   **索引不承诺跨集合变更稳定** —— 需要稳定标识时由 C 侧维护
 *   `id → index` 映射,并在每次 add / remove 后重建。
 *
 * 移除是 `O(n)` 内存搬移,属**建场景期**操作,不是每帧热路径。
 * 被移除的 body 不再参与 [`gvpe_ffi_step`] 与
 * [`gvpe_ffi_collision_query`]。
 *
 * 错误码:
 * - `1` (`NullHandle`): handle 为 null。
 * - `4` (`BodyOutOfBounds`): `body_idx >= body_count()`。
 * - `6` (`Panic`): 内部 panic。
 */
int32_t gvpe_ffi_remove_body(struct GvpeRuntime *handle, uint32_t body_idx);

/**
 * 改写场景重力（影响**之后**的 [`gvpe_ffi_step`] / [`gvpe_ffi_step_advanced`]）;
 * 成功返 `0`,失败返错误码。
 *
 * C 端签名:
 * ```c
 * int32_t gvpe_ffi_set_gravity(GvpeRuntime* handle, float gx, float gy, float gz);
 * ```
 *
 * 单位为 `m/s²`。不改写 body 已有速度 —— 已积累的下落速度保持不变
 * （与真实引擎"改重力不清速度"一致）。static body 不受重力影响。
 * [`gvpe_ffi_runtime_create`] 建出的 runtime 默认重力为 `(0, -9.81, 0)`
 * （见 [`gvpe_core::RuntimeDescriptor::empty`]）,本入口用于覆盖它
 * （如设为 `(0, 0, 0)` 关重力,或用于无阻尼自由落体的数值实验）。
 *
 * 错误码:
 * - `1` (`NullHandle`): handle 为 null。
 * - `8` (`InvalidArgument`): `gx` / `gy` / `gz` 任一为 `NaN` / `Inf`
 *   （字段名报为 `gravity.x` / `gravity.y` / `gravity.z`）。
 * - `6` (`Panic`): 内部 panic。
 */
int32_t gvpe_ffi_set_gravity(struct GvpeRuntime *handle, float gx, float gy, float gz);

/**
 * 写 body 的线速度 / 角速度;成功返 `0`,失败返错误码。
 *
 * C 端签名:
 * ```c
 * int32_t gvpe_ffi_body_set_velocity(
 *     GvpeRuntime* handle, uint32_t body_idx, const GvpeVelocity* velocity
 * );
 * ```
 *
 * 与 [`gvpe_ffi_body_set_transform`] 的"teleport"语义一样,本入口**只
 * 写速度、不动位姿**。注入初速度是让 C 端能搭出真实场景（如抛体、
 * 旋转陀螺）的必要入口 —— [`GvpeBodyDesc`] 与
 * [`gvpe_core::BodySpec`] 均不携带初速度字段。
 *
 * static body（`mass <= 0`）允许写入速度,但 [`gvpe_ffi_step`] 的积分器
 * 对 static body 是 no-op,故该速度不会被使用。
 *
 * 错误码:
 * - `1` (`NullHandle`): handle 或 `velocity` 为 null。
 * - `4` (`BodyOutOfBounds`): `body_idx >= body_count()`。
 * - `8` (`InvalidArgument`): `linear` / `angular` 任一分量为 `NaN` /
 *   `Inf`（字段名报为 `linear.x` … / `angular.z`）。
 * - `6` (`Panic`): 内部 panic。
 */
int32_t gvpe_ffi_body_set_velocity(struct GvpeRuntime *handle,
                                   uint32_t body_idx,
                                   const struct GvpeVelocity *velocity);

/**
 * 读 body 的线速度 / 角速度;成功填 `out_velocity` 并返 `0`,失败返错误码。
 *
 * C 端签名:
 * ```c
 * int32_t gvpe_ffi_body_get_velocity(
 *     GvpeRuntime* handle, uint32_t body_idx, GvpeVelocity* out_velocity
 * );
 * ```
 *
 * 读的是 body 状态存储中的**当前**速度,含 [`gvpe_ffi_step`] 累计的重力
 * 累积项 —— 自由落体第 `n` 步后应读到 `v_n = g * n * dt`。
 * 与 [`gvpe_ffi_body_get_transform`] 一致:失败时**不触碰** `out_velocity`。
 *
 * 错误码:
 * - `1` (`NullHandle`): handle 或 `out_velocity` 为 null。
 * - `4` (`BodyOutOfBounds`): `body_idx >= body_count()`。
 * - `6` (`Panic`): 内部 panic。
 */
int32_t gvpe_ffi_body_get_velocity(struct GvpeRuntime *handle,
                                   uint32_t body_idx,
                                   struct GvpeVelocity *out_velocity);

#ifdef __cplusplus
}  // extern "C"
#endif  // __cplusplus

#endif  /* GVPE_FFI_INCLUDE_GVPE_H */
