# 模块依赖矩阵（Module Dependency Matrix）

> **用途**：17 个 crate 的完整依赖图、各 crate 职责、允许/禁止的依赖关系、编译期不变式。
> **对应工作流步骤**：42 プログラム構造設計、43 モジュール設計 → `28_workflow.md` §10.4 步 42/43。
> **关联**：`GVPE-DOC-04` §4.1-§4.3（crate map + 依赖方向）；`GVPE-DOC-26` §26.6（crate 拓扑）；`28_workflow.md` §10.4 步 42/43。
>
> **crate 数量口径（2026-10-24 澄清）**：本文件描述的是**目标拓扑**（17 个 crate），
> 其中 `gvpe-vector` / `gvpe-compiler` / `gvpe-inference` / `gvpe-3dgs` 四个
> **尚未落地**（见 `Cargo.toml` 里被注释掉的 workspace 成员）。
> **当前实际落地 15 个 crate**（`crates/` 下）+ 1 个工具层 crate（`tools/gvpe-trace`，
> 不参与仿真空间，见 `docs/07_traceability/TRACEABILITY.md`）。
> 「17」与「15」不是矛盾，是**目标 vs 现状**两个口径；引用本文件谈现状时以
> `Cargo.toml` 为准。

## 0. 元数据

| 字段 | 取值 |
|---|---|
| 文档编号 | GVPE-DOC-60 |
| 文档类型 | 詳細設計書 |
| 版本 | v0.1 |
| 状态 | Draft |
| 适用阶段 | MVP / 实施期 |
| 上游文档 | `GVPE-DOC-04` §4.1-§4.3 |
| 下游文档 | 实施期 / CI `cargo tree` 验证（`AC-02`） |

## 1. 总体原则

### 1.1 三大空间映射

| 空间 | crates | 数据面 |
|---|---|---|
| **仿真空间**（Data Plane） | `gvpe-math`, `gvpe-core`, `gvpe-memory`, `gvpe-shape`, `gvpe-collision`, `gvpe-dynamics`, `gvpe-constraint`, `gvpe-solver`, `gvpe-island`, `gvpe-scheduler`, `gvpe-runtime`, `gvpe-ffi`, `gvpe-mock`, `gvpe-it` | 实时热路径 |
| **向量空间** | `gvpe-vector` | 1-30Hz / 事件触发 |
| **图谱空间** | `gvpe-graph`, `gvpe-compiler`, `gvpe-inference`, `gvpe-3dgs` | 离线 / 低频 |
| **工具层**（不进仿真空间） | `gvpe-trace` | 离线：设计文档 ↔ 代码 ↔ 测试 的追踪闭环门禁 |

### 1.2 依赖方向（机械可验证，`AC-02`）

```text
        gvpe-graph / gvpe-vector / gvpe-inference / gvpe-3dgs
                              │
                              ▼
                        gvpe-compiler
                              │
                              ▼
   gvpe-math ← gvpe-core ← gvpe-memory ← gvpe-shape ← gvpe-collision ← gvpe-dynamics
        ← gvpe-constraint ← gvpe-solver ← gvpe-island ← gvpe-scheduler ← gvpe-runtime ← gvpe-ffi
```

- 箭头表示"被依赖"；
- **无**箭头可向上指（编译期 + CI 阻断）；
- 唯一例外：`gvpe-compiler` 可同时依赖 Graph/Vector 和 Runtime 侧（用于 `PhysicsProfile` POD 类型）。

## 2. 完整 crate 依赖矩阵

| From ↓ / To → | math | core | memory | shape | collision | dynamics | constraint | solver | island | scheduler | runtime | ffi | vector | graph | compiler | inference | 3dgs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| **math** | — | | | | | | | | | | | | | | | | |
| **core** | ✓ | — | | | | | | | | | | | | | | | |
| **memory** | | ✓ | — | | | | | | | | | | | | | | |
| **shape** | ✓ | | | — | | | | | | | | | | | | | |
| **collision** | | | ✓ | ✓ | — | | | | | | | | | | | | |
| **dynamics** | | | | | ✓ | — | | | | | | | | | | | |
| **constraint** | | | | | | ✓ | — | | | | | | | | | | |
| **solver** | | | | | | | ✓ | — | | | | | | | | | |
| **island** | | | | | | | | ✓ | — | | | | | | | | |
| **scheduler** | | | | | | | | | | — | | | | | | | |
| **runtime** | | | | | | | | ✓ | ✓ | ✓ | — | | | | | | |
| **ffi** | | | | | | | | | | | ✓ | — | | | | | |
| **vector** | | | | | | | | | | | | | — | | | | |
| **graph** | | | | | | | | | | | | | | — | | | |
| **compiler** | | ✓ | | | | | | | | | | | (opt) | (opt) | — | | |
| **inference** | | | | | | | | | | | | | ✓ | ✓ | | — | |
| **3dgs** | | | | | | | | | | | | | | | | | — |

- ✓ = 直接依赖（依 `Cargo.toml`）；
- (opt) = 可选依赖（feature-gated）；
- 空 = 无直接依赖（可能间接依赖，须 `cargo tree` 验证）。

> **表外补充（2026-10-24）**：上表按「目标拓扑」的 17 crate 建模，未列
> `gvpe-mock` / `gvpe-it`（集成测试工具链）与 `gvpe-trace`（工具层门禁）。
> 它们的实际依赖边：
>
> - `gvpe-mock` → `gvpe-ffi`（`mock` feature）、`gvpe-core`、`gvpe-math`
> - `gvpe-it` → `gvpe-core`、`gvpe-math`、`gvpe-ffi`（`mock` feature）、
>   `gvpe-solver`、`gvpe-dynamics`、`gvpe-collision`、**`gvpe-runtime`**
>   （2026-10-24 为 5D 因果实验台 `causal.rs` 引入：需要帧循环入口
>   `World::step` 与 `WorldConfig` 旋钮）
> - `gvpe-trace` → **无 workspace 内依赖**（零外部依赖，仅 `std`）——
>   工具层，不参与仿真空间，故不受 AC-02 约束
>
> 这三条边同样受 AC-02 约束（`gvpe-mock` / `gvpe-it` 均在 §8.1 的自动派生
> 清单内）。

## 3. 各 crate 职责

| Crate | 职责 | 关键类型 | 不允许 |
|---|---|---|---|
| `gvpe-math` | 向量 / 四元数 / 矩阵 / 几何 | `Vec3`, `Quat`, `Mat3`, `Transform`, `Aabb` | 任何其他 GVPE crate |
| `gvpe-core` | 句柄 / `PhysicsProfile` / `RuntimeDescriptor` / 错误类型 | `BodyHandle`, `PhysicsProfile`, `RuntimeDescriptor`, `RuntimeError` | gvpe-graph / gvpe-vector / gvpe-compiler / gvpe-inference / gvpe-3dgs |
| `gvpe-memory` | arena / pool / slab 分配器 | `Arena`, `Pool<T>`, `Slab<T>` | gvpe-graph / gvpe-vector / ... |
| `gvpe-shape` | 形状描述 | `ShapeDesc` (enum), `Sphere`, `Box3`, `Plane`, `Capsule`, `ConvexHull`, `TriangleMesh`, `Heightfield`, `Compound` | ... |
| `gvpe-collision` | broad + narrow phase | `broad_phase_sap`, `narrow_phase_sat`, `ContactManifold` | ... |
| `gvpe-dynamics` | rigid body 状态 / 积分 | `BodyStateSoA`, `integrate_*` | ... |
| `gvpe-constraint` | ConstraintRow + 关节分解 | `ConstraintRow`, `JointRow` | ... |
| `gvpe-solver` | SI / PGS / XPBD 求解 | `Solver`, `solve_si`, `solve_xpbd` | ... |
| `gvpe-island` | Union-Find + island 拆分 | `IslandUF`, `Island` | ... |
| `gvpe-scheduler` | work-stealing 任务调度 | `Scheduler`, `JobDag`, `JobNode` | ... |
| `gvpe-runtime` | 帧循环 / 生命周期 | `World::step` / `BodyDesc` / `ShapeSpec` / `StepStats` | ... |
| `gvpe-ffi` | C ABI 表面 | `extern "C"` 函数 / `#[repr(C)]` 类型 | ... |
| `gvpe-mock` | C ABI 契约 mock 钩子 | mock feature 下的 4 个钩子 | ... |
| `gvpe-it` | 跨 crate 集成测试 + 5D 因果实验台 | `InvariantChecker` / `causal::compare` | ... |
| `gvpe-vector` | Physics Signature 多向量空间 | `VectorIndex`, `PhysicsSignature` | gvpe-solver 等实时 crate（`VEC-001`） |
| `gvpe-graph` | 物理知识图谱存储 | `GraphStore`, `NodeKind` (closed enum) | 实时 crate（`GPH-003`） |
| `gvpe-compiler` | Graph/Vector → `PhysicsProfile` 编译 | `PhysicsCompiler` trait, `compile()` | （唯一可跨空间依赖的 crate） |
| `gvpe-inference` | 假设生成 + 参数优化 | （post-MVP，仅接口） | ... |
| `gvpe-3dgs` | 3DGS observation 摄入 | （post-MVP，仅接口） | ... |

## 4. 禁止依赖（编译期 + CI 阻断）

### 4.1 核心 crate 禁止依赖（`NFR-003` / `AC-02`）

`gvpe-core`, `gvpe-collision`, `gvpe-dynamics`, `gvpe-constraint`, `gvpe-solver`, `gvpe-island`, `gvpe-scheduler`, `gvpe-runtime` **不**允许依赖：

```text
gvpe-graph, gvpe-vector, gvpe-compiler, gvpe-inference, gvpe-3dgs
```

### 4.2 仿真 crate 禁止依赖

任何仿真空间 crate（§3 表中前 12 行）**不**允许依赖：

```text
gvpe-vector, gvpe-graph, gvpe-compiler, gvpe-inference, gvpe-3dgs
```

（理由：仿真空间必须是 hot-path self-contained，不允许任何 inference 引用）

### 4.3 异步运行时禁止（`26_tech_selection.md` §26.6.3）

任何 crate **不**允许依赖：

```text
tokio, async-std, smol, embassy
```

### 4.4 物理引擎核心禁止（`PROHIBIT-01` / `02`）

任何 crate **不**允许依赖：

```text
rapier, rapier3d, rapier2d, bullet, bullet-rs, physx, physx-rs, jolt, jolt-rs, box2d, nphysics, parry
```

### 4.5 ML 推理禁止（`PROHIBIT-05`）

任何 crate **不**允许依赖：

```text
tch, candle-core, candle-nn, burn, ort, tract
```

### 4.6 数学核心（`PROHIBIT-01` 推论）

仿真空间 crate **不**允许依赖：

```text
glam, nalgebra, cgmath, ultraviolet
```

（`gvpe-math` 自研；详见 `26_tech_selection.md` §26.5.2）

### 4.7 `parking_lot` / `crossbeam` 核心禁止

仿真空间 crate **不**允许依赖：

```text
parking_lot, crossbeam-channel, crossbeam-queue
```

（详见 `26_tech_selection.md` §26.6.2）

## 5. 允许但有条件（feature-gated）

| 依赖 | 允许于 | 条件 |
|---|---|---|
| `tracing` | 所有 crate | 必须 `tracing-event` / `tracing-perf` feature |
| `bytemuck` | 仿真空间 crate | 仅用于 `#[derive(Pod)]` 派生 |
| `thiserror` | 所有 crate | 必用（替代 `anyhow`） |
| `criterion`（dev-dep） | 所有 crate | 仅 `dev-dependencies` |
| `proptest`（dev-dep） | 所有 crate | 仅 `dev-dependencies` |
| `cbindgen`（build-dep） | `gvpe-ffi` | 仅 `build-dependencies` |

## 6. 允许的间接依赖

通过 `gvpe-core` 间接获得（不需在 `Cargo.toml` 显式声明）：

| 间接依赖 | 来源 | 范围 |
|---|---|---|
| `bytemuck` | 仿真空间 crate 用于 POD 派生 | 显式声明 |
| `tracing` | feature-gated | 显式声明 |
| `thiserror` | 所有 crate | 显式声明 |

## 7. 编译期不变式（Rust 类型系统强制）

```rust
// gvpe-runtime 不能直接导入 gvpe-graph 类型
// 通过 PhantomData / 私有字段表达"无图依赖"
pub struct Runtime {
    _phantom: PhantomData<()>,  // 防止自动 derive Send / Sync 时引入图类型
    // ...
}
```

```rust
// gvpe-ffi 仅依赖 gvpe-runtime（不直接依赖 gvpe-core 之外的内部）
// gvpe-ffi/Cargo.toml:
// gvpe-ffi = ["dep:gvpe-runtime", "dep:gvpe-core"]  // 允许
// gvpe-ffi = ["dep:gvpe-solver"]  // 禁止（应通过 gvpe-runtime 间接）
```

> **v0.13 实测状态**：`gvpe-ffi` 的 `Cargo.toml` 实际声明 6 个 crate 依赖
> —— `gvpe-core` / `gvpe-math` / `gvpe-memory` / `gvpe-collision` /
> `gvpe-runtime` /（`bytemuck` + `thiserror` 两个第三方）。其中
> `gvpe-collision` 是 v0.10 为 `gvpe_ffi_collision_query` 引入的（窄相只读
> 查询），`gvpe-runtime` 是 v0.13 为 `gvpe_ffi_step_world` 引入的。
> `gvpe-solver` **未被直接依赖** —— 求解器类型不进入 FFI 公开类型图
> （`FfiError::StepFailed(String)` 只带 `Display` 文本），
> `gvpe-runtime` 也为此补了 `World::is_sleeping(index) -> Option<bool>`
> 以免 `gvpe-ffi` 为拿一个 bool 而依赖 `gvpe-solver`。

## 8. CI 验证

### 8.1 `cargo tree` 阻断（`AC-02`）

crate 清单**从 `Cargo.toml` 的 workspace 成员自动派生**，不再手维护 ——
手维护清单已经漂移过三次（本文件、PR job、full job 各一份且互不相同），
漏掉的 crate 违反 AC-02 时 CI 不会报。

```bash
SIM_CRATES=$(sed -n '/^\[workspace\]/,/^]/p' Cargo.toml \
  | grep -oE '"crates/[a-z0-9_-]+"' | tr -d '"' | sed 's|^crates/||' \
  | grep -Ev '^gvpe-(graph|vector|compiler|inference|3dgs)$' \
  | while read -r c; do [ -f "crates/$c/Cargo.toml" ] && printf -- '-p %s ' "$c"; done)
cargo tree --all-features $SIM_CRATES \
  | grep -E 'gvpe-(graph|vector|compiler|inference|3dgs)' \
  && { echo "AC-02 violation"; exit 1; } || echo "AC-02 OK"
```

- 派生规则：workspace 成员里位于 `crates/` 下的、且不属于图谱空间的 crate
  （`gvpe-graph` 自身是被禁依赖方；`tools/` 下的是工具层，不参与仿真空间）；
- `--all-features` 比默认 feature 集**更严**：能抓出被可选 feature 藏起来的依赖。

CI 必跑（依 `28_workflow.md` §11.2 + `39_release_checklist.md` §1.5）。

### 8.2 `cargo deny` 阻断

```toml
# deny.toml
[bans]
multiple-versions = "deny"
deny = [
    # 物理引擎（PROHIBIT-01）
    { crate = "rapier*" },
    { crate = "bullet*" },
    # ... 完整列表见 26_tech_selection.md §26.13
]

[advisories]
yanked = "deny"
unmaintained = "warn"
```

### 8.3 私有 API 检查

```rust
// 每个 crate 入口：明确公共 API 表面
#![doc(hidden)]  // 隐藏所有未文档化项
// 或在 CI 跑：
// cargo public-api -- deny-list-file=docs/api_deny_list.txt
```

## 9. 变更管理

- 任何 crate 拓扑变化 → 走 `42_change_request_form.md`；
- 任何新增依赖 → 走 `26_tech_selection.md` §26.15 流程；
- 重大依赖变化（新增一级依赖）→ 架构师 + 许可证负责人双签。

## 10. 关联

- `GVPE-DOC-04` §4.1-§4.3（crate map + 依赖方向）
- `GVPE-DOC-26` §26.6（crate 拓扑 + 拒绝清单）
- `55_error_code_catalog.md`（错误类型布局）
- `28_workflow.md` §10.4 步 42/43

## 11. 审批

| 角色 | 姓名 | 签字 | 日期 |
|---|---|---|---|
| 编写 | — | | |
| 评审 | | | |
| 批准 | | | |
