# Unsafe 块清单（Unsafe Inventory）

> **用途**：GVPE 所有 `unsafe` 块的权威登记——位置、不变式、miri 验证、review 要求。
> **对应工作流步骤**：44 クラス設計、45 ロジック設計 → `28_workflow.md` §10.4 步 44/45。
> **关联**：`GVPE-DOC-17` §1-§2（核心类型与分配器）；`GVPE-DOC-26` §26.7（FFI）；`GVPE-DOC-57` §5（unsafe 政策）；`58_data_layout_atlas.md`（POD）；`38_code_review_checklist.md`（review）。

## 0. 元数据

| 字段 | 取值 |
|---|---|
| 文档编号 | GVPE-DOC-62 |
| 文档类型 | 詳細設計書 |
| 版本 | v0.1 |
| 状态 | Draft |
| 适用阶段 | MVP / 实施期 |
| 上游文档 | `GVPE-DOC-17`, `GVPE-DOC-26` §26.7, `GVPE-DOC-57` §5 |
| 下游文档 | 实施期 / `38_code_review_checklist.md` |

## 1. 总原则（重申）

详见 `57_coding_standards.md` §5：

- **最小化**：能用 safe Rust 表达**不**用 `unsafe`；
- **集中**：尽量将 `unsafe` 集中到 `gvpe-memory` / `gvpe-ffi`；
- **审计**：每个 `unsafe` 必须有 `// SAFETY:` 注释 + miri 验证；
- **禁项**：`transmute` / `mem::uninitialized` / 裸指针生命周期 / 绕过借用。

## 2. unsafe 块清单（按 crate 分类）

> 每个 `unsafe` 块登记。MVP 实施期如有新增，**必须**更新本文件。

### 2.1 `gvpe-memory`

#### 2.1.1 `Arena::alloc`（裸指针写入）

```rust
unsafe {
    write_and_borrow(&self.buf, offset, val)
}
```

- **位置**：`src/memory/arena.rs:alloc`；
- **不变式**：
  - `offset + size_of::<T>() <= self.buf.len()`（由调用前 assert 保证）；
  - `offset` 已对齐 `align_of::<T>()`（由 `align_up` 保证）；
  - 写入值不会 panic（要求 `T: Copy` 或手动处理 `Drop`）；
- **miri 验证**：`cargo +nightly miri test gvpe-memory` ✅；
- **Review 要求**：1 名 crate 维护者 + 1 名架构师；
- **未来重构**：评估用 `MaybeUninit::write` 替代裸指针。

#### 2.1.2 `Pool<T>::get_unchecked`

```rust
unsafe {
    &*self.slots[idx].as_ptr()
}
```

- **位置**：`src/memory/pool.rs:get_unchecked`；
- **不变式**：
  - `idx < self.slots.len()`（由调用方保证）；
  - `self.slots[idx].is_some()`（已 acquire）；
- **miri 验证**：✅；
- **Review 要求**：1 名 crate 维护者；
- **未来重构**：改用 `Option<T>` 安全访问。

#### 2.1.3 `Slab<T>::get_unchecked`（同 Pool）

类似 `Pool::get_unchecked`。

### 2.2 `gvpe-ffi`

#### 2.2.1 `extern "C"` 函数体内裸指针解引用

```rust
#[no_mangle]
pub extern "C" fn gvpe_step(rt: *mut Runtime, dt: f32) -> u32 {
    if rt.is_null() { return GVPE_E_NULL; }
    let runtime = unsafe { &*rt };
    // ...
}
```

- **位置**：所有 `extern "C"` 函数入口；
- **不变式**：
  - `rt` 非 null（`is_null()` 提前检查）；
  - `rt` 由 `gvpe_create_runtime` 返回（保证指向有效 `Runtime`）；
  - 集成方**不**在 step 期间 free `rt`（集成方文档明确）；
- **miri 验证**：✅（所有 FFI 函数）；
- **Review 要求**：架构师 + 1 名 FFI 维护者；
- **未来重构**：考虑 `NonNull<Runtime>` 包装。

#### 2.2.2 `catch_unwind` 跨边界（UB 风险）

```rust
let result = std::panic::catch_unwind(|| {
    // ... actual logic
});
```

- **位置**：所有 `extern "C"` 函数；
- **不变式**：
  - `panic::catch_unwind` 在 release build 中**不**捕获 unwind（panic 仍是 abort）—— **不**，catch_unwind 在 release 也捕获 unwind，但要求 `[profile.release] panic = "abort"` 让 catch 失败后变 abort；
  - 实际策略：`gvpe-ffi` 用 `panic = "abort"`，catch_unwind 退化为只接住某些 panic 类型；
- **miri 验证**：不适用（`catch_unwind` 与 miri 兼容性有限）；
- **Review 要求**：架构师 + FFI 维护者；
- **风险**：跨 `extern "C"` 边界的栈展开本身是 UB；推荐所有 `extern "C"` 函数都用 `catch_unwind` 包裹 + `panic = "abort"` 兜底。

#### 2.2.3 `bytemuck::Pod` 派生

```rust
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct BodyHandle { ... }
```

- **位置**：所有 `#[repr(C)]` POD 类型；
- **不变式**：`bytemuck::Pod` 派生要求类型无 padding、所有字段为 `Pod`、布局确定；
- **miri 验证**：✅（通过 `cargo +nightly miri test` 验证 `bytes_of` / `from_bytes`）；
- **Review 要求**：每次新增 `#[repr(C)]` 类型时；
- **测试**：`58_data_layout_atlas.md` §5 的 `test_layouts` 必须通过。
  **（2026-12-25 追认 `[实测]`）**:该 `test_layouts` **在仓库里不存在** —— 实测全工作区
  `cargo test --workspace --all-features -- --list` 的输出里**没有**它 ⇒ 这条「必须通过」
  **无法判定**。等价的断言在 `size_and_alignment` / `abi_snapshot` 两个过滤器下(见
  `58_data_layout_atlas.md` §5 的 2026-12-25 追认)。原文**保留**。

### 2.3 `gvpe-scheduler`

#### 2.3.1 work-stealing 队列（lock-free）

```rust
unsafe {
    // 基于 crossbeam-deque 或自研 Chase-Lev work-stealing deque
    self.local_stealers[other].steal()
}
```

- **位置**：`src/scheduler/worker.rs:find_work`；
- **不变式**：
  - Chase-Lev 算法的安全性证明（论文 + 实现匹配）；
  - `Acquire` / `Release` 内存顺序正确；
- **miri 验证**：✅（重点验证）；
- **Review 要求**：架构师 + 1 名并发专家 + 1 名 scheduler 维护者；
- **未来重构**：评估 `crossbeam-deque` 替代自研（许可证审查通过后）；
- **测试**：长时间 fuzz + miri + 多线程 unit test。

### 2.4 `gvpe-vector`

#### 2.4.1 SIMD intrinsics（`target_feature`）

```rust
#[target_feature(enable = "avx2")]
unsafe fn simd_dot_avx2(a: &[f32], b: &[f32]) -> f32 {
    // AVX2 intrinsics
}
```

- **位置**：`src/vector/simd.rs`（vendor intrinsics 实现）；
- **不变式**：
  - 调用方已确认 CPU 支持（`is_x86_feature_detected!`）；
  - 数组长度对齐 8（AVX2）；
- **miri 验证**：✅；
- **Review 要求**：架构师 + 性能负责人；
- **未来重构**：评估 `core::simd`（nightly）替代 vendor intrinsics。

### 2.5 `gvpe-runtime`

#### 2.5.1 `MaybeUninit` 用法

```rust
let mut buf: [MaybeUninit<ConstraintRow>; 1024] = unsafe {
    MaybeUninit::uninit().assume_init()
};
```

- **位置**：`src/runtime/scratch.rs`；
- **不变式**：所有 `MaybeUninit<T>` 在使用前必须 `assume_init` / 写入；
- **miri 验证**：✅；
- **Review 要求**：1 名 crate 维护者；
- **未来重构**：评估 `array_init` crate（需审查许可证）。

## 3. 总体统计

| 类别 | 数量（MVP 目标） |
|---|---|
| 总 `unsafe` 块 | < 30 |
| `gvpe-memory` | 3-5 |
| `gvpe-ffi` | 5-10 |
| `gvpe-scheduler` | 3-5 |
| `gvpe-vector` (SIMD) | 5-10 |
| `gvpe-runtime` (MaybeUninit) | 1-3 |
| 其他 | 1-3 |

> MVP 启动前应稳定在 < 30 个 `unsafe` 块；超出需架构师 review。

## 4. miri 验证矩阵

| Crate | miri 测试 | CI 必跑 |
|---|---|---|
| `gvpe-memory` | ✅ | ✅ |
| `gvpe-ffi` | ✅ | ✅ |
| `gvpe-scheduler` | ✅ | ✅ |
| `gvpe-vector` (SIMD) | ✅ | ✅ |
| `gvpe-runtime` | ✅ | ✅ |
| 其他 | （按需） | |

CI 步骤（`26_tech_selection.md` §26.12.1 / 9）：

```bash
cargo +nightly miri test -p gvpe-memory
cargo +nightly miri test -p gvpe-ffi
cargo +nightly miri test -p gvpe-scheduler
cargo +nightly miri test -p gvpe-vector --features simd
cargo +nightly miri test -p gvpe-runtime
```

## 5. review 要求矩阵

| 类别 | 强制 reviewer 数 | 强制角色 |
|---|---|---|
| `gvpe-memory` unsafe | 2 | crate 维护者 + 架构师 |
| `gvpe-ffi` unsafe | 2 | 架构师 + FFI 维护者 |
| `gvpe-scheduler` unsafe | 3 | 架构师 + 并发专家 + scheduler 维护者 |
| SIMD intrinsics | 2 | 架构师 + 性能负责人 |
| `MaybeUninit` 用法 | 1 | crate 维护者 |
| `bytemuck::Pod` 派生 | 1 | crate 维护者 |

详见 `38_code_review_checklist.md`。

## 6. 未来重构 / 优化计划

| 计划 | 优先级 | 触发条件 |
|---|---|---|
| 评估 `crossbeam-deque` 替代自研 work-stealing | Medium | 许可证审查通过 + 性能对比不劣于自研 |
| 评估 `core::simd` 替代 vendor intrinsics | Low | `core::simd` 稳定 + 性能持平 |
| 评估 `array_init` crate | Low | 许可证审查通过 |
| `NonNull<Runtime>` 包装 FFI 句柄 | Medium | 维护期重审 |

## 7. 变更管理

- 新增 `unsafe` 块：
  - 更新本文件（添加行）；
  - 走 `42_change_request_form.md`（影响 ABI / 性能时）；
  - 双 reviewer + miri 验证（`38_code_review_checklist.md` §3）；
- 删除 `unsafe` 块：
  - 更新本文件（删除行 + 注明删除原因）；
  - 必须有替换的 safe 实现 + 性能对比。

## 8. 关联

- `GVPE-DOC-17`（详细设计）
- `GVPE-DOC-26` §26.7（FFI 边界）
- `GVPE-DOC-57` §5（unsafe 政策）
- `58_data_layout_atlas.md`（POD 派生）
- `38_code_review_checklist.md`（review 要求）
- `28_workflow.md` §10.4 步 44/45

## 9. 审批

| 角色 | 姓名 | 签字 | 日期 |
|---|---|---|---|
| 编写 | — | | |
| 评审 | | | |
| 批准 | | | |

## 10. 实测基线与逐条登记(2026-12-21 补录)

> **状态更新(2026-12-21)**:本文 §2 / §3 / §4 写于 MVP 实施之前,**未随实现更新**。
> 本节按当日实测补录,并把「登记」从人工约定变成 CI 可执行门禁。
> §2 / §3 / §4 原文**保留不改**(仓库规矩:文档只追加不改写)。

### 10.1 为什么必须补录

2026-12-21 的实测发现,本文与仓库现实**双向脱节**:

| 方向 | 事实 | 证据 |
|---|---|---|
| 登记了不存在的 unsafe | §2 的 9 条里有 **4 条在代码里根本不存在**(2 个 crate 未落地 / 2 处 API 已被 safe 实现取代) | §10.5 对照表 |
| 存在但没登记 | 代码里**真实存在 96 处 unsafe 构造,本文一条都没登记** | §10.3 实测表 |
| 数量目标未达标 | §3 的「总 unsafe 块 < 30」,实测是 **68 块** | §10.3 实测表 |
| 验证承诺未兑现 | §4「miri 测试 ✅ / CI 必跑 ✅」整列 ✅ —— `ci.yml` **从不跑 miri** | §10.7 |

> 这不是笔误,是**文档长期无人维护**的累积结果:§2 里写的
> `Pool::get_unchecked` / `Slab::get_unchecked` 是设计阶段的 API 草案,
> 实现时被改成了 safe 版本;`gvpe-vector` 整个 crate 从未落地。
> 但 §4 的「CI 必跑」是把**尚未接线的能力**写成了**已具备的能力**——
> 这一条比数量偏差更危险,因为它会让读者以为 miri 在守着 unsafe。

### 10.2 统计口径(与工具实现完全一致)

- **范围**:workspace 成员里位于 `crates/` 下的 crate 的 `src/**`;
  排除 `tests.rs` 与 `tests/` 目录(测试里的 unsafe 不计入产品代码)。
- **三类构造**:`unsafe { }` 块 / `unsafe fn` / `unsafe impl`(`unsafe trait` 本仓为 0)。
- **工具**:`tools/check-unsafe-inventory.mjs`(Node,跨平台;ubuntu / macOS / Windows 都能跑)。
- **复现**:

  ```bash
  node tools/check-unsafe-inventory.mjs --repo .
  ```

  退出码 0 = 与本节登记一致且每个 unsafe 都有 SAFETY 注释;1 = 不一致。

> **为什么不登记行号**:补注释会整体下移行号,登记行号等于给文档制造
> 「每次改代码都要重排文档」的负担,文档随即腐化。登记口径改为
> **文件 + 构造类别 + 数量 + 不变式分类**,行号由工具在需要时现场给出,
> 数量由工具与基线块比对 —— 既可机检,又不会随注释插入而失效。

### 10.3 实测基线(2026-12-21,dev @ `087ab6e`)

<!-- unsafe-inventory-baseline
     generated_by : tools/check-unsafe-inventory.mjs
     measured_at  : 2026-12-21
     measured_on  : Windows 11 / rustc 1.98.1 (MSVC)
     scope        : workspace members under crates/ → src/** (excluding tests.rs and tests/)
     unsafe_blocks=68 unsafe_fns=8 unsafe_impls=20
-->

| 类别 | 实测 | 本文原登记 | 分布 |
|---|---|---|---|
| `unsafe` 块 | **68** | 3(其中 2 处 API 已不存在) | `gvpe-ffi` 57 / `gvpe-memory` 8 / `gvpe-it` 3 |
| `unsafe fn` | **8** | 0 | `gvpe-ffi` 7 / `gvpe-it` 1 |
| `unsafe impl` | **20** | 0 | `gvpe-math` 10 / `gvpe-core` 8 / `gvpe-memory` 2 |
| **合计** | **96** | 3 | — |

> 上表的「实测」= 工具在 dev @ `087ab6e` + 本轮修复之后的输出;基线块是工具
> 比对用的机读副本。两者不一致时工具 exit 1。
>
> **与 2026-12-21 修复前的差异(69 → 68)**:修复 `Arena` 的 UB(§10.7.1)时,
> `Arena::capacity()` 改为读**结构体字段**(`self.capacity`),不再从 `Vec<u8>` 的
> `capacity()` 反推;同时新增一处 `Arena::base_ptr()`(基址对齐保证),
> 而 `Debug::fmt` 仍需读一次底层 `Vec` 的原始容量(打印 padding 开销)⇒
> 净变化 **-1**。
> 这是**减少** unsafe 的改动,方向与 §10.6 的建议一致。

### 10.4 逐条登记(文件 × 数量 × 不变式分类)

**不变式分类**

| 类别 | 适用范围 | 不变式 | 评审要求 |
|---|---|---|---|
| **A** FFI 句柄解引用 | `gvpe-ffi` 的 `extern "C"` 入口 | 句柄非空(入口已 `is_null()` 拦截) + 来自 `gvpe_ffi_runtime_create` 的 `Box::into_raw` + 未被 destroy 两次 + 调用期间调用方不并发 free;转换点集中在 `GvpeRuntime::{inner_mut, inner_ref, inner_raw}` 三个 `unsafe fn` | 架构师 + FFI 维护者 |
| **B** FFI 出参写入 | `gvpe-ffi` 的 `*out = …` | 调用方保证出参非空、指向足够大的可写内存、且在调用返回前保持有效(写入前均已 `is_null()` 拦截) | 架构师 + FFI 维护者 |
| **C** Arena 裸指针读写 | `gvpe-memory/src/arena.rs` | `offset + size_of::<T>() <= capacity`(由 `reserve_aligned` 保证)+ `offset` 已按 `align_of::<T>()` 对齐 + 写入的 `T` 不 panic + **单线程访问**(Arena 为线程局部) | crate 维护者 + 架构师 |
| **D** IT 层 scenario 构造 | `gvpe-it/src/scenario.rs` | `RuntimeDescriptor` 引用在其被消费期间有效,且描述的是合法 runtime | crate 维护者 |
| **E** `bytemuck::Pod` / `Zeroable` | `gvpe-math` / `gvpe-core` 的 `#[repr(C)]` 类型 | `Pod`:类型 `#[repr(C)]`、字段均为 `Pod`、**无 padding** ⇒ 任意位模式都是合法值;`Zeroable`:全零位模式是合法值 | crate 维护者(每次新增 `#[repr(C)]` 类型时) |
| **F** `Send` / `Sync` | `gvpe-memory/src/arena.rs` | `Arena` 只在线程局部使用(每个 worker 一个),内部可变状态不跨线程共享 | crate 维护者 + 架构师 |

**逐文件登记**

| 文件 | 构造 | 数量 | 分类 |
|---|---|---|---|
| `crates/gvpe-ffi/src/lib.rs` | `unsafe` 块 | 57 | A / B |
| `crates/gvpe-ffi/src/lib.rs` | `unsafe fn` | 7 | A |
| `crates/gvpe-memory/src/arena.rs` | `unsafe` 块 | 8 | C |
| `crates/gvpe-memory/src/arena.rs` | `unsafe impl` | 2 | F |
| `crates/gvpe-it/src/scenario.rs` | `unsafe` 块 | 3 | D |
| `crates/gvpe-it/src/scenario.rs` | `unsafe fn` | 1 | D |
| `crates/gvpe-math/src/vec3.rs` | `unsafe impl` | 2 | E |
| `crates/gvpe-math/src/transform.rs` | `unsafe impl` | 2 | E |
| `crates/gvpe-math/src/quat.rs` | `unsafe impl` | 2 | E |
| `crates/gvpe-math/src/mat3.rs` | `unsafe impl` | 2 | E |
| `crates/gvpe-math/src/aabb.rs` | `unsafe impl` | 2 | E |
| `crates/gvpe-core/src/handle.rs` | `unsafe impl` | 6 | E |
| `crates/gvpe-core/src/profile.rs` | `unsafe impl` | 2 | E |
| **合计** | | **96** | |

> `gvpe-scheduler`、`gvpe-runtime`、`gvpe-collision`、`gvpe-constraint`、
> `gvpe-dynamics`、`gvpe-shape`、`gvpe-solver`、`gvpe-island`、`gvpe-graph`
> 实测 **0 处 unsafe**(全 safe 实现)—— 这一条同样是登记事实:
> §2.3 / §2.5 描述的 lock-free 队列与 `MaybeUninit` 用法**从未落地**。

### 10.5 §2 原文条目与现实的逐条对照

| §2 条目 | 原文位置 | 实测结论 |
|---|---|---|
| 2.1.1 `Arena::alloc`（裸指针写入） | `src/memory/arena.rs:alloc` | **机制属实,位置与实现细节已变**:实际在 `crates/gvpe-memory/src/arena.rs`;原文引用的 `write_and_borrow(&self.buf, offset, val)` 这个函数**在代码里不存在**,实际实现是 `reserve_aligned::<T>()` + 裸指针写入 |
| 2.1.2 `Pool<T>::get_unchecked` | `src/memory/pool.rs` | **不存在**:`crates/gvpe-memory/src/pool.rs` 实测 **0 处 unsafe**,`get_unchecked` 已改为 safe API |
| 2.1.3 `Slab<T>::get_unchecked` | 同上 | **不存在**:`crates/gvpe-memory/src/slab.rs` 实测 **0 处 unsafe** |
| 2.2.1 `extern "C"` 裸指针解引用 | 所有 `extern "C"` 入口 | **成立**,但原文未给数量:实测 `gvpe-ffi` 共 **57 块** + 7 个 `unsafe fn` |
| 2.2.2 `catch_unwind` 跨边界 | 所有 `extern "C"` | **成立** |
| 2.2.3 `bytemuck::Pod` 派生 | 所有 `#[repr(C)]` POD | **成立**:实测 **18 个** `Pod`/`Zeroable` 派生(`gvpe-math` 10 + `gvpe-core` 8) |
| 2.3.1 work-stealing 队列（lock-free） | `src/scheduler/worker.rs` | **不存在**:`crates/gvpe-scheduler/` 实测 **0 处 unsafe**,没有自研 Chase-Lev 实现 |
| 2.4.1 SIMD intrinsics（`target_feature`） | `src/vector/simd.rs` | **不存在**:`crates/gvpe-vector/` **整个 crate 未落地**(workspace 里没有这个目录) |
| 2.5.1 `MaybeUninit` 用法 | `src/runtime/scratch.rs` | **不存在**:`crates/gvpe-runtime/` 实测 **0 处 unsafe**(帧循环只做值类型搬运与 `Vec` 缓冲复用) |

### 10.6 §3「总 unsafe 块 < 30」的偏差:事实、原因与处置建议

**事实**:实测 68 块,超出 §3 目标 2.3 倍。

**原因**(逐条实测,不是推测):

1. §3 的目标表是**实施前的预估**,按 crate 给出区间
   （`gvpe-memory` 3-5 / `gvpe-ffi` 5-10 / `gvpe-scheduler` 3-5 /
   `gvpe-vector` 5-10 / `gvpe-runtime` 1-3）。其中 `gvpe-scheduler`、
   `gvpe-vector`、`gvpe-runtime` 三项**预估的前提从未成立**（见 §10.5）。
2. `gvpe-ffi` 的实际规模远超预估:对外 C ABI 落地了 **20+ 个 `extern "C"` 入口**,
   每个入口至少 2 处裸指针解引用（句柄 → `&mut GvpeRuntime` → `&mut RuntimeInner`）,
   再叠加出参写入 ⇒ 57 块是 **ABI 面的直接函数**，不是编码风格问题。
3. 「用 `NonNull<Runtime>` 包装」可以把解引用**收敛到一处**（§2.2.1 的
   「未来重构」建议),但**不会减少 unsafe 的条数** —— 裸指针到引用的转换
   本身就需要 unsafe。故「把 68 降到 30」在当前 ABI 形态下不是一个
   可以靠编码风格达成的目标。

**处置建议**(待发布负责人裁定,本节不单方面改写 §3):

- §3 的「< 30」作为 **MVP 阶段的历史目标**保留,不删除;
- 改为下列**可机检**的约束作为实际门禁:
  1. **数量不增长**:unsafe 数量必须与 §10.3 基线一致,新增必须先登记
     （`tools/check-unsafe-inventory.mjs` 已把这条变成 CI 步骤);
  2. **注释覆盖**:每个 unsafe 必须有紧邻的 `// SAFETY:` 注释
     （clippy `undocumented_unsafe_blocks`,已进 CI);
  3. **不得扩散**:§10.4 已登记为 0 unsafe 的 crate 不得新增 unsafe
     （由第 1 条的基线比对自动覆盖）;
  4. **收敛方向**(非门禁,作为重构方向):把 FFI 的解引用收敛到
     `inner_mut`/`inner_ref` 三个转换点,减少每个入口的重复 unsafe 表达式。

> 也就是说:「< 30」被**降级为历史目标**,取代它的是一条能真正拦住
> 「改了 unsafe 却没登记 / 没写不变式」的机器门禁。
>
> **状态更新(2026-12-21)**:上述取舍按 goal 问卷的推荐项落定 ——
> 该取舍最初**问卷超时自动选定,非人工确认**,**已于 2026-12-22 由发布负责人
> 正式追认**(全部追认)。

### 10.7 §4 miri 矩阵的真实状态

**原文声称**:`gvpe-memory` / `gvpe-ffi` / `gvpe-scheduler` / `gvpe-vector` /
`gvpe-runtime` 五个 crate「miri 测试 ✅ / CI 必跑 ✅」。

**实测结论**:

| 原文条目 | 实测结论 |
|---|---|
| 「CI 必跑 ✅」（整列） | **不成立**:2026-12-21 通读 `.github/workflows/ci.yml` 全文,**没有任何 miri 步骤**;该列是未兑现的承诺 |
| `gvpe-vector` (SIMD) | crate 未落地,无从跑 miri |
| `gvpe-scheduler` / `gvpe-runtime` | 实测 **0 处 unsafe**,不需要 miri |
| `gvpe-memory` | **有 unsafe**(8 块),是真正需要 miri 的目标 |
| `gvpe-ffi` | **有 unsafe**(57 块 + 7 fn),是真正需要 miri 的目标 |

### 10.7.1 miri 首次实跑抓到的东西:`Arena` 的**真实 UB**

**这是本节最有价值的一条** —— §4 声称「CI 必跑 miri」若是早两年兑现,
这个 bug 不会进 v0.22.0。

**miri 报告原文**(miri / rustc `1.103.0-nightly`,Linux 容器内):

```
running 22 tests
error: Undefined Behavior: accessing memory based on pointer with alignment 1, but alignment 4 is required
  --> crates/gvpe-memory/src/arena.rs:68:13
   |
68 |             ptr.write(val);
   |             ^^^^^^^^^^^^^^ Undefined Behavior occurred here
   = note: this is on thread `tests::arena_al`
   = note: stack backtrace:
           0: arena::Arena::alloc::<i32>
               at crates/gvpe-memory/src/arena.rs:68:13: 68:27
           1: tests::arena_alloc_and_reset
               at crates/gvpe-memory/src/tests.rs:16:23: 16:41
```

**根因**:`Arena` 的底层缓冲是 `Vec<u8>` —— 元素类型 `u8` 的对齐是 **1**,
而 `Vec<u8>` 的基址**只保证 1 字节对齐**。旧实现(`reserve_aligned`)按
`align_of::<T>()` 对**缓冲区偏移**做对齐,得到的是「**相对偏移**对齐」的地址;
但 `ptr.write(val)` 写的是 `*mut T`,Rust 要求该指针的**绝对地址**满足
`align_of::<T>()`。两者不是一回事:基址自身可能只对齐到 1,于是
`base + offset` 同样可能不满足 4 / 8 / 16 的对齐要求 ⇒
**往未对齐的地址写 `T` 是未定义行为**。

**为什么既有测试没查出来**:既有断言 `arena_allocations_honor_type_alignment`
比较的是**相对第一个分配地址的偏移**(`p_u64 - base`)。整个缓冲区一起错位时,
相对量照样「对齐」—— 它验证的是**内部布局自洽**,不是**绝对地址合规**。

**修法**:构造时多分配 `ARENA_MAX_ALIGN - 1`(15)字节,把可用区起点**推进到
`ARENA_MAX_ALIGN`(= 16 = `align_of::<u128>()`)的整数倍地址**上;
此后「偏移按 `align` 对齐」才等价于「绝对地址按 `align` 对齐」
(`align` 是 2 的幂且 `align <= 16` ⇒ `align | 16`)。
`align_of::<T>() > 16` 的类型显式返回 `ArenaError::UnsupportedAlignment`
—— 而不是悄悄交出一个未对齐的地址。

**新增回归测试**:`arena_absolute_addresses_meet_alignment_requirement`
(直接断言**绝对地址**)与 `arena_rejects_alignment_beyond_max`。

**修复后的复验 `[实测]`**:同一环境(Linux 容器 + nightly `1.103.0-nightly`)
重跑 `cargo +nightly miri test -p gvpe-memory --lib` ⇒
**exit 0,22 passed / 0 failed**;UB 报告消失。

**影响面**:`Arena` 目前**只被 `gvpe-memory` 自己的测试使用** ——
`gvpe-island` / `gvpe-collision` 的 `KNOWN_GAPS` 都明写「未接
`gvpe-memory::Arena`」,生产代码里没有消费者。所以这是**潜伏的 UB**
(常见分配器恰好返回 16 字节对齐的块,因而**不会显形**),
但按 Rust 抽象机它**已经是 UB**,换分配器实现或换链接器就可能变成真问题。

**本机(Windows)实跑 miri 的结论 `[实测]`**:

- `cargo +nightly miri setup` 在 Windows 上**无法完成**:构建 std 的 miri
  sysroot 时,`std` / `test` / `compiler_builtins` 的 build script 报
  `error[E0463]: can't find crate for 'std'`（`x86_64-pc-windows-msvc` 目标
  的预编译 std 在 miri 的 dummy sysroot 下不可见）。
- 另有两个前置坑,已定位并记录:
  1. `miri.exe` 直接运行会以 `0xC0000135`(STATUS_DLL_NOT_FOUND) 退出 ——
     `rustc_driver-*.dll` 在 `lib/rustlib/<target>/lib/` 而不在 `bin/`,
     需把该目录加入 `PATH`;
  2. nightly 的 `rust-src` 组件**必须装全** —— 只带 compiler 源码的
     残缺安装会让 `cargo miri setup` 报
     `does not seem to be a rust library source folder: 'std/Cargo.toml' not found`。

**因此,miri 门禁改为在 CI 的 ubuntu runner 上执行**（新增 job `Miri`）,
命令为 `cargo +nightly miri test -p gvpe-memory --lib`:

- `--lib` 是必要的:`proptest` 只出现在 `tests/proptest_allocator.rs`
  (独立集成测试目标),proptest 在 miri 下是数量级灾难;而 `--lib` 跑的
  `src/tests.rs` 才是**真正执行 unsafe 块**的那批(arena 的裸指针写入、
  游标读写);
- 该 job 内覆盖 `RUSTFLAGS=""` —— 全局 `RUSTFLAGS="-D warnings"` 会让
  `cargo miri setup` 构建 std sysroot 时把 std 自身的 warning 变成错误。

### 10.8 新增门禁(2026-12-21)

| 门禁 | 位置 | 拦什么 |
|---|---|---|
| `node tools/check-unsafe-inventory.mjs --repo .` | `.github/workflows/ci.yml` 的 `pr-checks` 与 `full-ci` | unsafe 数量与本节基线不一致(改了没登记 / 登记了已删的);某个 unsafe 上文 8 行内没有 `SAFETY:` |
| `cargo clippy --workspace --all-features --all-targets -- -D clippy::undocumented_unsafe_blocks -D clippy::missing_safety_doc` | 同上 | unsafe 块 / `unsafe fn` / `unsafe impl` **紧邻上一行**没有 `SAFETY:` 注释;public unsafe fn 缺 `# Safety` 文档节 |
| `cargo +nightly miri test -p gvpe-memory --lib` | 新增 job `Miri`(ubuntu) | unsafe 代码里的未定义行为(越界、悬垂指针、别名违规) |

> 两个 clippy lint 属于 clippy 的 **restriction 组,默认是 allow**,
> 所以全局的 `RUSTFLAGS="-D warnings"` **拦不住**它们 —— 必须显式 `-D`。
> 这一点是 2026-12-21 才确认的;此前「所有 unsafe 块均有 SAFETY 注释」
> 这句声明(`crates/gvpe-ffi/src/lib.rs` 文件头)在代码里**并不成立**
> —— clippy 实测报出 **54 处**缺注释的 unsafe。

### 10.9 变更管理(追加:实测与门禁部分)

- 新增 `unsafe` 块时,**必须**同时做三件事:
  1. 在 §10.4 的逐文件表里登记(文件 + 数量 + 分类);
  2. 在源码里写紧邻的 `// SAFETY:` 注释,写明**该处**的不变式;
  3. 跑 `node tools/check-unsafe-inventory.mjs --repo .` 并同步
     §10.3 的基线块 —— CI 会替你拦下漏做的那一步。
- 删除 `unsafe` 块时:登记表减数 + 基线块减数,两者必须同时改,
  否则门禁会红(这是**故意的**:它要求改动是可追溯的)。

