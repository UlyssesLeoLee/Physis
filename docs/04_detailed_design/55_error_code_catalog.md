# 错误码目录（Error Code Catalog）

> **用途**：所有 crate 的错误类型、错误码、触发条件、恢复建议、FFI 映射的**权威登记表**。
> **对应工作流步骤**：44 クラス設計、50 エラー処理設計 → `28_workflow.md` §10.4 步 44/50。
> **关联**：`GVPE-DOC-17` §13（错误模型总览）；`GVPE-DOC-10`（C ABI 错误码）；`GVPE-DOC-26` §18.8（`thiserror` 选型）；`GVPE-DOC-27` §9.2（I 类 QA 项）；`MOCK_TEST_DESIGN.md` §2.2 错误码矩阵。

## 0. 元数据

| 字段 | 取值 |
|---|---|
| 文档编号 | GVPE-DOC-55 |
| 文档类型 | 詳細設計書 |
| 版本 | v0.3 (per 2026-10-05 §55-error-catalog 修订：v0.13 C ABI 接帧循环) |
| 状态 | Draft → Review-pending |
| 适用阶段 | MVP / 详细设计 / 集成期 |
| 上游文档 | `GVPE-DOC-17` §13, `GVPE-DOC-10`, `GVPE-DOC-26` §18.8 |
| 下游文档 | 各 crate 实现、`gvpe-ffi` 头文件生成、`gvpe-mock` 错误码回归 |
| 编写者 | Mavis 接手 agent per DEC-008 |
| 审批者 | 架构师（Mavis 接手 agent per DEC-008）（per 2026-08-26 08:40 JST 代签新规） |

## 1. 修订历史

| 版本 | 日期 | 修订人 | 审批 | 摘要 |
|---|---|---|---|---|
| v0.1 | 2026-08-21 | — | — | 初版：13 个 crate 错误码登记表（gvpe-runtime 0x000A + gvpe-ffi 0x000B 等） |
| **v0.2** | **2026-09-19** | **Mavis 接手 agent per DEC-008** | **架构师（Mavis 接手 agent per DEC-008）** | **修订：(1) §2.10 重写 `gvpe-ffi` 段，对齐实际 7 变体 + 错误码 1~7（实测 `crates/gvpe-ffi/src/lib.rs:76-127`）；(2) §2.14 新增"mock feature 错误码注入"段（4 钩子 + 4 错误码路径）；(3) §0/§10 元数据 + 修订历史 + 审批栏** |
| **v0.3** | **2026-10-05** | **Mavis 接手 agent per DEC-008** | **架构师（Mavis 接手 agent per DEC-008）** | **修订：(1) §2.10 错误码空间 1~7 → **1~10**，补 `InvalidArgument(8)` / `ShapeUnsupported(9)` / `StepFailed(10)` 三行（实测 `crates/gvpe-ffi/src/lib.rs` 的 `FfiError::code()`）；(2) §2.12 登记 v0.13 `gvpe_ffi_step_world` 落地后 `RuntimeError` 5 变体 → 4 个 C 端码的实际映射表，并说明本表 `0x000A_00xx` 的 `u32` 码空间在 C ABI 上未被使用；(3) §2.10 错误码分配规则补"只可追加不可重编号"+ 锁定它的守护测试名** |
| **v0.4** | **2026-10-06** | **Mavis 接手 agent per DEC-008** | **架构师（Mavis 接手 agent per DEC-008）** | **追加（v0.4 之前的修订行原文一律保留，未做任何改写）**：§2.12 追加 v0.14 关节变体（`InvalidJoint` / `JointBodyNotFound` / `JointNotFound`）到 C 端码的映射表。三者全部归入既有的码 `8`（参数被拒），**不新开码** —— 码空间仍为 `1..=10`，`tests/scene.rs` 的 `error_code_constants_match_ffi_error_codes` 无需改动。原「5 个变体 → 4 个码」的结论**在追加后仍成立**（8 个变体 → 仍只有 4~5 个码被使用） |

## 1. 错误模型总览

### 1.1 错误传递模式

- **crate 内部**：`Result<T, E>` + 具体错误枚举（`thiserror` derive）；
- **crate 边界**：将具体错误类型转换为 `gvpe-core` 定义的统一错误类型（`RuntimeError` / `CompileError` / `ShapeError` 等）；
- **FFI 边界**（`gvpe-ffi`）：错误枚举 → C `u32` 错误码（`GVPE_E_*`）；
- **panic**：核心 crate 视为 bug；FFI 边界 `catch_unwind` 转为 `GVPE_E_PANIC`。

### 1.2 错误码分配规则

- 错误码 = `u32`；
- 0 = 成功（`GVPE_OK`）；
- 错误码高 16 位 = crate 标识（与 `04_architecture.md` §4.1 拓扑一致）；
- 低 16 位 = crate 内错误序号；
- 例：`GVPE_E_SOLVER_NO_CONVERGE = 0x0007_0001`（crate 7 = `gvpe-solver` 的 1 号错误）。

## 2. 错误类型与错误码

### 2.1 `gvpe-core`（crate 标识 0x0002）

| 错误类型 | 错误码 | 触发条件 | 恢复建议 | FFI 错误名 |
|---|---|---|---|---|
| `HandleError::Stale` | `0x0002_0001` | handle 引用已 free 的资源 | 重新获取 handle | `GVPE_E_INVALID_HANDLE` |
| `HandleError::Invalid` | `0x0002_0002` | handle 编码非法 | 重新获取 handle | `GVPE_E_INVALID_HANDLE` |
| `ProfileError::MissingField` | `0x0002_0010` | `PhysicsProfile` 必填字段缺失 | 重新构造 | `GVPE_E_INVALID_PROFILE` |
| `ProfileError::InconsistentField` | `0x0002_0011` | 字段值违反不变式（如 mass ≤ 0 + 静态） | 重新构造 | `GVPE_E_INVALID_PROFILE` |
| `DescriptorError::Empty` | `0x0002_0020` | `RuntimeDescriptor` 无 body | 添加 body | `GVPE_E_EMPTY_DESCRIPTOR` |
| `DescriptorError::ShapeConflict` | `0x0002_0021` | shape 引用与 profile 冲突 | 修正 | `GVPE_E_INVALID_DESCRIPTOR` |
| `LodError::NotSupported` | `0x0002_0030` | MVP 仅 LOD0，请求其他 LOD | 改用 LOD0 | `GVPE_E_NOT_SUPPORTED` |

### 2.2 `gvpe-memory`（crate 标识 0x0003）

| 错误类型 | 错误码 | 触发条件 | 恢复建议 | FFI 错误名 |
|---|---|---|---|---|
| `ArenaError::Overflow` | `0x0003_0001` | arena 预分配耗尽 | 调大 arena | `GVPE_E_OUT_OF_MEMORY` |
| `PoolError::Exhausted` | `0x0003_0002` | pool 满 | 调大 pool | `GVPE_E_OUT_OF_MEMORY` |
| `PoolError::InvalidIndex` | `0x0003_0003` | 索引越界或 double-free | 重新获取 | `GVPE_E_INVALID_INDEX` |
| `SlabError::GenerationMismatch` | `0x0003_0004` | slab 世代不匹配（use-after-free） | 重新获取 | `GVPE_E_INVALID_HANDLE` |

### 2.3 `gvpe-shape`（crate 标识 0x0004）

| 错误类型 | 错误码 | 触发条件 | 恢复建议 | FFI 错误名 |
|---|---|---|---|---|
| `ShapeError::Unsupported` | `0x0004_0001` | shape 类型未实现（如 MVP 中 ConvexHull） | 改用支持 shape | `GVPE_E_NOT_SUPPORTED` |
| `ShapeError::Degenerate` | `0x0004_0002` | shape 参数退化（如 half_extent = 0） | 修正 shape | `GVPE_E_INVALID_SHAPE` |
| `ShapeError::NaN` | `0x0004_0003` | shape 参数含 NaN | 修正 shape | `GVPE_E_INVALID_SHAPE` |

### 2.4 `gvpe-collision`（crate 标识 0x0005）

| 错误类型 | 错误码 | 触发条件 | 恢复建议 | FFI 错误名 |
|---|---|---|---|---|
| `BroadPhaseError::TooManyPairs` | `0x0005_0001` | broad phase 输出对数超阈值 | 调阈值 / 减少 body | `GVPE_E_TOO_MANY` |
| `NarrowPhaseError::Numerical` | `0x0005_0010` | SAT/GJK 数值不收敛 | 调整 tolerance | `GVPE_E_NUMERICAL` |
| `ManifoldError::Empty` | `0x0005_0020` | 应有接触但 manifold 为空 | 调整 skin width | `GVPE_E_NO_CONTACT` |
| `CcdError::MaxIterations` | `0x0005_0030` | conservative advancement 达到最大迭代 | 调大 max iter | `GVPE_E_TOO_MANY` |

### 2.5 `gvpe-dynamics`（crate 标识 0x0006）

| 错误类型 | 错误码 | 触发条件 | 恢复建议 | FFI 错误名 |
|---|---|---|---|---|
| `BodyError::InvalidMass` | `0x0006_0001` | mass ≤ 0 且非 static | 修正 profile | `GVPE_E_INVALID_PROFILE` |
| `BodyError::InvalidInertia` | `0x0006_0002` | inertia tensor 退化 | 修正 profile | `GVPE_E_INVALID_PROFILE` |
| `IntegrateError::NaN` | `0x0006_0010` | 积分后产生 NaN | 报错（视为 bug） | `GVPE_E_INTERNAL` |
| `IntegrateError::Inf` | `0x0006_0011` | 积分后产生 Inf | 报错（视为 bug） | `GVPE_E_INTERNAL` |

### 2.6 `gvpe-solver`（crate 标识 0x0007）

| 错误类型 | 错误码 | 触发条件 | 恢复建议 | FFI 错误名 |
|---|---|---|---|---|
| `ConstraintError::Degenerate` | `0x0007_0001` | constraint 退化（mass=0 + 静态） | 修正 | `GVPE_E_INVALID_PROFILE` |
| `SolverError::NoConverge` | `0x0007_0010` | 迭代达到上限仍未收敛 | 增 iter / 减小 dt | `GVPE_E_NOT_CONVERGE` |
| `SolverError::Numerical` | `0x0007_0011` | 求解过程数值异常 | 报 bug | `GVPE_E_NUMERICAL` |
| `SleepError::InconsistentState` | `0x0007_0020` | sleep 状态机不一致 | 报 bug | `GVPE_E_INTERNAL` |

### 2.7 `gvpe-island`（crate 标识 0x0008）

| 错误类型 | 错误码 | 触发条件 | 恢复建议 | FFI 错误名 |
|---|---|---|---|---|
| `IslandError::Overflow` | `0x0008_0001` | 岛数 / 大小超阈值 | 调阈值 | `GVPE_E_TOO_MANY` |

### 2.8 `gvpe-scheduler`（crate 标识 0x0009）

| 错误类型 | 错误码 | 触发条件 | 恢复建议 | FFI 错误名 |
|---|---|---|---|---|
| `JobError::Invalid` | `0x0009_0001` | job 句柄无效 | 重新提交 | `GVPE_E_INVALID_HANDLE` |
| `SchedulerError::Shutdown` | `0x0009_0010` | scheduler 已关闭 | 重新初始化 | `GVPE_E_SHUTDOWN` |

### 2.9 `gvpe-runtime`（crate 标识 0x000A）

| 错误类型 | 错误码 | 触发条件 | 恢复建议 | FFI 错误名 |
|---|---|---|---|---|
| `RuntimeError::NotInit` | `0x000A_0001` | 未初始化 | 初始化 | `GVPE_E_NOT_INIT` |
| `RuntimeError::AlreadyInit` | `0x000A_0002` | 已初始化重复 init | 先 destroy | `GVPE_E_ALREADY_INIT` |
| `RuntimeError::StepFailed` | `0x000A_0010` | 内部 step 失败（聚合自下层） | 查更具体错误 | `GVPE_E_STEP_FAILED` |
| `RuntimeError::AbiMismatch` | `0x000A_0020` | 集成方 ABI 版本不匹配 | 升级 GVPE | `GVPE_E_ABI_MISMATCH` |

### 2.10 `gvpe-ffi`（crate 标识 0x000B）

> 实际实现对齐 `crates/gvpe-ffi/src/lib.rs` 的 `FfiError` enum + `code()` 方法。
> C ABI 端仅传 `i32`（由 `FfiError::code()` 派生），非 0 = 错误码。
> **错误码空间: 1~10**（`0` = 成功 `GVPE_OK`）；其中 `1~7` 是 v0.10 起的
> C 端硬契约，`10` 为 v0.13 新增（`8` / `9` 的引入批次见 git 历史，本表不追改）。

| 错误类型 | 错误码 (`i32`) | 触发条件 | 恢复建议 | FFI 错误名 |
|---|---|---|---|---|
| `FfiError::NullHandle` | **1** | 句柄为空指针（`*mut GvpeRuntime` 为 null 或已 free） | 集成方重新 `gvpe_ffi_runtime_create` | `GVPE_E_NULL` |
| `FfiError::DanglingHandle` | **2** | 句柄指向已销毁的 `RuntimeInner`；v0.9 skeleton 用 `mock_mark_destroyed` 注入，v0.10+ 改真 `Slab` generation 校验 | 重新创建句柄 | `GVPE_E_DANGLING_HANDLE` |
| `FfiError::EmptyRuntime` | **3** | Runtime 内无 body；v0.9 默认允许，mock `strict_empty_once` 可触发严格模式 | 添加 body or 接受空场景 | `GVPE_E_EMPTY_RUNTIME` |
| `FfiError::BodyOutOfBounds { idx, count }` | **4** | body 索引越界（`idx >= count`） | 检查 body_count 后再调 | `GVPE_E_BODY_OUT_OF_BOUNDS` |
| `FfiError::Core(CoreError)` | **5** | 透传 `gvpe-core` 错误（如 `CoreError::DescriptorEmpty` / `BodyIndexOutOfBounds` 等） | 按具体 CoreError 处理 | `GVPE_E_CORE` |
| `FfiError::Panic` | **6** | `catch_unwind` 捕获到边界 panic（mock 钩子注入 or 真实 bug） | 报 bug；集成方建议 abort 进程 | `GVPE_E_PANIC` |
| `FfiError::Unknown` | **7** | 兜底错误（dt 校验失败 / NaN dt / 负 dt / usize → u32 转换失败 / buffer 长度不足等） | 修正参数 | `GVPE_E_UNKNOWN` |
| `FfiError::InvalidArgument { field, value }` | **8**（v0.11 新增） | 参数越界 / 非有限 / 为 0（`substeps == 0`、`NaN` / `Inf` / 负 `dt`、越界的 `substeps` / `iterations`、负惯量分量等） | 按 `field` 定位修正 | `GVPE_E_INVALID_ARGUMENT` |
| `FfiError::ShapeUnsupported` | **9**（v0.11 新增） | 形状种类不被窄相支持（`Plane`） | 换用闭合形状 | `GVPE_E_SHAPE_UNSUPPORTED` |
| `FfiError::StepFailed(String)` | **10**（v0.13 新增） | 帧循环内部步骤失败（`gvpe_runtime::RuntimeError::StepFailed`，携带求解器 `Display` 文本） | 查求解器层；减小 `dt` / 增 `iterations` | `GVPE_E_STEP_FAILED` |

**错误码分配规则**: 顺序由 `FfiError::code()` `match` 决定。**新增变体必须同步更新 `code()`**，否则 C 端拿到的 i32 不在已登记范围内。既有码**只可追加不可重编号** —— `tests/scene.rs` 的 `error_code_constants_match_ffi_error_codes` 同时锁定「常量 ↔ `code()`」与「码值 1..=10 逐个钉死」两件事。

**`DanglingHandle` 临时实现说明**: v0.9 skeleton 不实现真 generation 校验；改用 `RuntimeInner.mock_mark_destroyed`（仅 `#[cfg(feature = "mock")]`）模拟。v0.10+ 集成 `Slab<BodyState>` 后改真 generation 字段；届时 `mock_mark_destroyed` 字段退出。

### 2.11 `gvpe-ffi` mock feature 错误码注入（crate 标识 0x000B，仅 `#[cfg(feature = "mock")]`）

> 仅在 `cargo test --features gvpe-ffi/mock` 或 `gvpe-mock` / `gvpe-it` 跑测时启用。
> **生产构建不可见**（mock feature 不启用 → 字段 + 钩子函数 + `check_mock_flags` 全部不编译）。

| 钩子函数（`extern "C"`） | 触发的错误码 | 用例 (mock) | 备注 |
|---|---|---|---|
| `gvpe_ffi_mock_mark_destroyed(handle)` | `DanglingHandle(2)` | case_09 | 一次性置 `mock_mark_destroyed = true`；下次 FFI 入口返 2 |
| `gvpe_ffi_mock_strict_empty_once(handle)` | `EmptyRuntime(3)` | case_10 | 仅 `step` 入口；一次性 `mock_strict_empty_once = true` |
| `gvpe_ffi_mock_inject_core_error(handle, code)` | `Core(5)` | case_11 | `mock_inject_core_error = Some(code)`；一次性消费 |
| `gvpe_ffi_mock_panic_on_next(handle)` | `Panic(6)` | case_12 | `mock_panic_on_next = true`；下次 FFI 入口在 `catch_unwind` 闭包内 `panic!()` |

**实现路径**:
- 字段存储：`RuntimeInner.mock_mark_destroyed` / `mock_inject_core_error` / `mock_panic_on_next` / `mock_strict_empty_once`（`crates/gvpe-ffi/src/lib.rs:166-176`）
- 检查函数：`check_mock_flags(inner: &mut RuntimeInner) -> Option<FfiError>`（`crates/gvpe-ffi/src/lib.rs:242-259`）
- 调用顺序：3 个 FFI 入口（`step` / `body_count` / `body_get_transform`）在 `NullHandle` 检查之后、`DescriptorEmpty` 等业务检查之前，**先**调 `check_mock_flags`。

详见 [`docs/MOCK_TEST_DESIGN.md`](../MOCK_TEST_DESIGN.md) §6 v0.9 错误码可达性推导 + 钩子设计。

### 2.12 `gvpe-runtime`（crate 标识 0x000A）

| 错误类型 | 错误码 | 触发条件 | 恢复建议 | FFI 错误名 |
|---|---|---|---|---|
| `RuntimeError::NotInit` | `0x000A_0001` | 未初始化 | 初始化 | `GVPE_E_NOT_INIT` |
| `RuntimeError::AlreadyInit` | `0x000A_0002` | 已初始化重复 init | 先 destroy | `GVPE_E_ALREADY_INIT` |
| `RuntimeError::StepFailed` | `0x000A_0010` | 内部 step 失败（聚合自下层） | 查更具体错误 | `GVPE_E_STEP_FAILED` |
| `RuntimeError::AbiMismatch` | `0x000A_0020` | 集成方 ABI 版本不匹配 | 升级 GVPE | `GVPE_E_ABI_MISMATCH` |

> **当前状态（2026-10-04 更新）**：`gvpe-runtime` crate 已**落地并激活**
> （v0.12 批，`crates/gvpe-runtime/`，commit `3df5604`）。此前本段标注的
> 「在 workspace `[members]` 中注释掉，功能由 `gvpe-ffi::RuntimeInner` +
> `GvpeRuntime` 内嵌实现替代」**已不再成立** —— 帧循环现在是独立的库层。
>
> 实际变体与本表的对应关系（以 `crates/gvpe-runtime/src/error.rs` 为准）：
>
> | 本表变体 | 落地情况 |
> |---|---|
> | `StepFailed`（`0x000A_0010`） | **保留**，由 `RuntimeError::StepFailed(SolverError)` 承载，包一层下层错误以定位到具体原因 |
> | `NotInit` / `AlreadyInit` / `AbiMismatch` | **不适用** —— 本 crate 不持有全局单例，也无跨边界 ABI 版本协商；调用方持有 `World` 值，生命周期由值语义保证 |
> | （本表无对应行） | `BodyOutOfBounds` / `InvalidShape` / `InvalidTimeStep` / `BodyCountOverflow` —— 调用方可直接改参数修正的错误，不需要独立 ABI 错误码 |
>
> `RuntimeError` 只实现 `PartialEq` 不实现 `Eq`：`InvalidTimeStep` 携带 `f32`
> （`dt` 原值须带进错误信息才有诊断价值），而 `f32` 不满足 `Eq` 的全等语义。
>
> **v0.13 更新（`gvpe_ffi_step_world` 落地）**：本段的 5 个变体现在有
> C 端可达路径，`gvpe-ffi` 侧的实际映射见
> `crates/gvpe-ffi/src/lib.rs` 的 `map_runtime_error`：
>
> | `RuntimeError` 变体 | → `FfiError` | C 端错误码 | 丢失的信息 |
> |---|---|---|---|
> | `BodyOutOfBounds { index, count }` | `BodyOutOfBounds { idx, count }` | 4 | 无（字段同名透传） |
> | `InvalidTimeStep { dt }` | `InvalidArgument { field: "dt", .. }` | 8 | 无 |
> | `InvalidShape(_)` | `ShapeUnsupported` | 9 | 变体内 `&'static str` 说明文本 |
> | `BodyCountOverflow { count, .. }` | `InvalidArgument { field: "body_count", .. }` | 8 | `max` 上界 |
> | `StepFailed(SolverError)` | `StepFailed(String)` | **10**（v0.13 新增） | 无（`Display` 文本整体带过） |
>
> 即 **5 个变体收敛到 4 个码**，而非本表原设计的「逐变体预留 `0x000A_00xx`」。
> 理由：C 端处理逻辑只区分「**参数被拒**」（复用既有 `4` / `8` / `9`）与
> 「**求解器内部失败**」（新增 `10`）两类，逐变体开码会让 C 端多出语义重叠
> 的分支而无实际处理差异。本表 `0x000A_00xx` 的 `u32` 码空间在 C ABI 上
> **未被使用** —— C 端只见 `FfiError::code()` 派生的 `i32`。
>
> **v0.14 追加（关节接入，2026-10-06）**：`RuntimeError` 新增 3 个关节相关变体，
> 三者**全部归入既有的码 `8`（参数被拒）**，不新开码 —— 与上面声明的两类划分
> 一致，且**当前 C ABI 虽已有 `gvpe_ffi_add_joint` / `remove_joint` /
> `joint_count` 三个入口，但这些分支只能由 Rust 侧调用触发**，开新码会登记
> 一批 C 端实际走不到的语义重叠分支。上表原文保留，下表为追加：
>
> | `RuntimeError` 变体（v0.14 新增） | → `FfiError` | C 端错误码 | 丢失的信息 |
> |---|---|---|---|
> | `InvalidJoint(&'static str)` | `InvalidArgument { field: "joint", value: NaN }` | 8（复用） | 变体内 `&'static str` 原因文本（与 `InvalidShape` 同一先例）。`value` 用 `NaN` 占位：规格错误没有单一标量可展示，`0.0` 会读成「取值为零」 |
> | `JointBodyNotFound { index, generation }` | `InvalidArgument { field: "joint_body", .. }` | 8（复用） | `generation`（代际是 Rust 侧防「静默错绑」机制，C 端无从构造该状态） |
> | `JointNotFound { id, count }` | `InvalidArgument { field: "joint_id", .. }` | 8（复用） | `count` |
>
> 即变体数 **5 → 8**，码空间**不变**（仍为 `1..=10`），故
> `tests/scene.rs` 的 `error_code_constants_match_ffi_error_codes`
> （锁定「常量 ↔ `code()`」与码值 `1..=10`）**无需改动**。


### 2.13 `gvpe-compiler`（crate 标识 0x000D）

| 错误类型 | 错误码 | 触发条件 | 恢复建议 | FFI 错误名 |
|---|---|---|---|---|
| `CompileError::UnsupportedModel` | `0x000D_0001` | 模型未实现（如 Fluid / FEM MVP） | 改用支持模型 | `GVPE_E_NOT_SUPPORTED` |
| `CompileError::InvalidGraph` | `0x000D_0002` | 图结构违反不变式 | 修正图 | `GVPE_E_INVALID_GRAPH` |
| `CompileError::Validation` | `0x000D_0003` | 验证失败 | 修正 | `GVPE_E_VALIDATION` |

> **当前状态**: `gvpe-compiler` crate 在 workspace `[members]` 中**注释掉**。本段为预留表。

### 2.14 `gvpe-vector`（crate 标识 0x000E）

| 错误类型 | 错误码 | 触发条件 | 恢复建议 | FFI 错误名 |
|---|---|---|---|---|
| `VectorError::Empty` | `0x000E_0001` | index 空 | 添加数据 | `GVPE_E_EMPTY` |
| `VectorError::DimensionMismatch` | `0x000E_0002` | query 与 index 维度不匹配 | 修正 | `GVPE_E_INVALID_QUERY` |
| `VectorError::TypeMismatch` | `0x000E_0003` | 跨类型签名比较（`VEC-002` 防护） | 修正 | `GVPE_E_TYPE_MISMATCH` |

> **当前状态**: `gvpe-vector` crate 在 workspace `[members]` 中**注释掉**。本段为预留表。

### 2.15 通用错误码

| 错误码 | 含义 |
|---|---|
| `0x0000_0000` (`GVPE_OK`) | 成功 |
| `0x0001_0001` (`GVPE_E_INVALID_ARG`) | 通用非法参数 |
| `0x0001_0002` (`GVPE_E_OUT_OF_MEMORY`) | 通用 OOM |
| `0x0001_0003` (`GVPE_E_INTERNAL`) | 通用内部错误（视为 bug） |
| `0x0001_0004` (`GVPE_E_NOT_SUPPORTED`) | 通用不支持 |
| `0x0001_0005` (`GVPE_E_PANIC`) | panic 跨 FFI 边界 |
| `0x0001_0006` (`GVPE_E_NULL`) | NULL 指针 |

## 3. FFI 错误传递协议

### 3.1 函数返回错误码

```c
// gvpe 风格：u32 返回码
uint32_t gvpe_step(gvpe_runtime_t rt, float dt);  // 0 = OK, non-zero = error code
```

### 3.2 详细错误信息（可选）

```c
typedef struct {
    uint32_t code;
    uint32_t line;           // 触发位置（编译期固定）
    const char* file;        // 触发文件（编译期固定）
    const char* message;     // 静态字符串
} gvpe_error_t;

void gvpe_get_last_error(gvpe_runtime_t rt, gvpe_error_t* out);
```

- 集成方可在 step 后调 `gvpe_get_last_error` 获取详细；
- 错误字符串为 **静态常量**，集成方**不**释放；
- 多线程场景：每个 thread 独立的 last-error buffer。

### 3.3 panic 边界

```rust
#[no_mangle]
pub extern "C" fn gvpe_step(rt: *mut Runtime, dt: f32) -> u32 {
    std::panic::catch_unwind(|| {
        // ... actual step
    }).unwrap_or(GVPE_E_PANIC)
}
```

- **所有** `extern "C"` 函数必须用 `catch_unwind` 包裹；
- 详见 `17_detailed_design.md` §10 + `10_ffi_design.md`。

## 4. 错误处理最佳实践

- **crate 内部**：`Result<T, E>` + `?` + `thiserror::Error`；
- **不**在核心 crate 使用 `anyhow`（与 `26_tech_selection.md` §18.8 一致）；
- **不**在核心 crate 使用 `unwrap` / `expect`（除非有充分理由并 `// SAFETY:` 注释）；
- **错误信息** 应可定位（包含字段名 / 索引 / 数值等）；
- **集成方文档**：所有 `GVPE_E_*` 错误码在头文件 doc 中说明。

## 5. 关联

- `GVPE-DOC-17` §13（错误模型总览）
- `GVPE-DOC-10`（C ABI 错误传递）
- `GVPE-DOC-26` §18.8（`thiserror` 选型）
- `28_workflow.md` §10.4 步 50（エラー処理設計）

## 6. 审批

| 角色 | 姓名 | 签字 | 日期 |
|---|---|---|---|
| 编写 | — | | |
| 评审 | | | |
| 批准 | | | |
