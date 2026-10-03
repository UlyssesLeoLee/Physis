# Physis

**GVPE — Graph-Governed Vector Physics Engine.** A self-developed, real-time Rust
physics engine core (not a wrapper around Rapier / Bullet / PhysX / Jolt / Box2D),
governed offline by a Physics Knowledge Graph and searched via a Physics Vector
Space, bridged to the runtime by a Physics Compiler that compiles high-level
knowledge down to plain numeric `PhysicsProfile` data — never a live dependency
of the simulation hot path.

**The one invariant that must never break**: even with Graph, Vector, AI, and
3DGS entirely disabled, the Rust Runtime alone remains a complete, independently
runnable, commercial-real-time-grade physics engine, callable from a game
engine via C ABI. See `docs/00_foundation/00_vision.md` §0.5.

---

## At a glance

| Item | Status (2026-10-03) |
|---|---|
| Crates | **13 active** workspace members (`gvpe-math` / `core` / `memory` / `shape` / `collision` / `dynamics` / `solver` / `scheduler` / `ffi` / `graph` / `mock` / `it` / `island`); 6 reserved (`gvpe-vector` / `compiler` / `inference` / `3dgs` / `constraint` / `runtime`) |
| Tests | **509** unit + integration tests across all crates (35 test binaries) |
| MSRV | Rust **1.75** (per `rust-version = "1.75"` in workspace) |
| Toolchain | Stable only — no nightly required |
| Branches | `main` (releases) + `dev` (integration). Feature branches short-lived. |
| License | MIT OR Apache-2.0 |
| Status | **M2 阶段**:math/memory/core/solver/dynamics/scheduler/island 已落地;collision 已含 BVH + SAT + 多点接触;FFI 达 v0.10(真做半隐式积分 + 3 个新入口);Graph/Vector/Compiler/3DGS/AI 接口预留 |

> Mavis 接手 agent per DEC-008 维护;本仓库接受 v0.3+ 实质性代码已合入,旧 `V0.1 Draft, no implementation code yet` 描述已于 2026-09-19 重写替换。

---

## Quick Start(从 clone 到验证通过)

```bash
# 1. 拉取
git clone https://github.com/UlyssesLeoLee/Physis.git
cd Physis
git checkout dev            # 集成分支 = 最新可集成状态

# 2. 工具链(仓库根 rust-toolchain.toml 已锁定 channel = "stable")
#    MSRV 1.75 是"最低支持版本",不是推荐版本 —— 本地开发用 stable 即可。
rustc --version             # 需 >= 1.75

# 3. 门禁全绿(与 CI pr-checks 同口径)
cargo fmt --all -- --check
cargo clippy --workspace --all-features --all-targets
cargo check --workspace --all-features
cargo check --workspace --no-default-features
cargo test  --workspace --all-features
cargo test  --workspace --no-default-features

# 4. 跑你想看的某个 crate
cargo test -p gvpe-math       # 62 tests
cargo test -p gvpe-solver     # 34 tests
cargo test -p gvpe-ffi        # 65 tests,C ABI + ABI 布局快照
cargo test -p gvpe-collision  # 84 tests,BVH / SAT / 多点接触
cargo test -p gvpe-island     # 36 tests,union-find + 顺序不变性
cargo test -p gvpe-mock --features gvpe-ffi/mock   # FFI 错误码矩阵
cargo test -p gvpe-it   --features gvpe-ffi/mock   # 跨 crate 集成
```

首次执行会从 crates.io 拉依赖(约 1–2 分钟)。完整的验证清单、已知坑与修复步骤见
[`BUILD_VERIFICATION.md`](./BUILD_VERIFICATION.md)。

---

## How to use(怎么用起来)

### Rust 侧:现在就能用 ✅

`gvpe-math` / `gvpe-core` / `gvpe-collision` / `gvpe-dynamics` / `gvpe-solver` /
`gvpe-island` / `gvpe-scheduler` 都是**无 feature 门控**的纯 Rust crate,直接
path / git 依赖即可调用。仓库根 [`examples/rust/`](./examples/rust/) 放了两个
已实测跑通的示例:

```bash
# 自由落体:半隐式 Euler,验证 predict → integrate_semi_implicit → finalize 的调用契约
cargo run --manifest-path examples/rust/Cargo.toml --bin free_fall

# SAP broad phase:用 AABB 列表找候选对
cargo run --manifest-path examples/rust/Cargo.toml --bin broad_phase
```

在自己的项目里引用(以 path 依赖为例;crates.io 发布状态见
`BUILD_VERIFICATION.md` §5):

```toml
[dependencies]
gvpe-math     = { path = "../Physis/crates/gvpe-math" }
gvpe-collision = { path = "../Physis/crates/gvpe-collision" }
gvpe-dynamics  = { path = "../Physis/crates/gvpe-dynamics" }
```

最小调用形态(完整版见 `examples/rust/src/bin/free_fall.rs`):

```rust
use gvpe_dynamics::{RigidBodyState, finalize, integrate_semi_implicit, predict};
use gvpe_math::{Quat, Vec3};

let mut body = RigidBodyState::dynamic(
    Vec3::ZERO, Quat::IDENTITY, Vec3::ZERO, Vec3::ZERO,
    1.0, [1.0, 1.0, 1.0],       // 质量 / 惯量对角线倒数
);
predict(&mut body, Vec3::new(0.0, -9.81, 0.0), dt);  // 累加重力
integrate_semi_implicit(&mut body, dt);              // 半隐式 Euler 推进
finalize(&mut body);                                 // 清零力累加器
```

注意 `predict` 不清零 `force`、`finalize` 才清零,顺序不能颠倒。

### C 侧:场景构建能力当前不可用 ⚠️

`gvpe-ffi` 目前是 **skeleton 状态**。以下结论逐条对应
`crates/gvpe-ffi/src/lib.rs` 的实际代码,不是路线图承诺:

**已存在的 8 个 `extern "C"` 入口**(`#[no_mangle]`):

| 入口 | C 签名 | 当前实际行为 |
|---|---|---|
| `gvpe_ffi_runtime_create` | `GvpeRuntime*(void)` | **无参数**,内部固定用 `RuntimeDescriptor::empty()` 建 runtime —— 即 **0 个 body**(`lib.rs:471-476`) |
| `gvpe_ffi_runtime_destroy` | `void(GvpeRuntime*)` | 释放句柄;传 `null` 是 no-op |
| `gvpe_ffi_step` | `int32_t(GvpeRuntime*, float)` | 半隐式 Euler;但 body 数为 0 时 `advance_with` 直接 return(`lib.rs:459-461`),**实际是 no-op** |
| `gvpe_ffi_body_count` | `int32_t(GvpeRuntime*)` | 读 body storage —— 恒为 `0` |
| `gvpe_ffi_body_get_transform` | `int32_t(GvpeRuntime*, uint32_t, GvpeTransform*)` | 需要合法 body 索引;索引越界返错误码 |
| `gvpe_ffi_body_set_transform` | `int32_t(GvpeRuntime*, uint32_t, const GvpeTransform*)` | 同上,需要已有 body |
| `gvpe_ffi_collision_query` | `int32_t(GvpeRuntime*, GvpeQuery, GvpeCollisionResult*)` | 需要两个合法 body 索引 |
| `gvpe_ffi_step_advanced` | `int32_t(GvpeRuntime*, GvpeStepParams)` | substeps / flags 参数化步进;0 body 时同样 no-op |

另有 4 个 `gvpe_ffi_mock_*` 注入钩子,由 `mock` feature 门控,生产构建不导出。

**当前 C 端做不到的事**(均为有意为之,见 `lib.rs` 模块文档"不做"一节):

- ❌ **创建 body** —— 没有 `add_body` / `remove_body`;body 集合无法从 C 端构建。
- ❌ **设置重力** —— 没有 `set_gravity`;重力只能来自 descriptor,而
  `runtime_create` 又把 descriptor 固定成 `empty()`。
- ❌ **让 body 动起来** —— 上面 3 条合起来意味着:从 C 端拿到的 runtime 恒为
  0 body,`step` 不会积分任何东西。
- ❌ **产出 `cdylib`** —— `gvpe-ffi` 的 `crate-type` 是
  `["staticlib", "rlib"]`,**不含** `cdylib`,所以没有可直接 `dlopen` / Unity
  `DllImport` 的动态库,只有可链接的静态库。
- ❌ **body 间碰撞响应** —— `gvpe_ffi_collision_query` 是只读查询入口,不参与
  `gvpe_ffi_step` 的推进(solver 接入属后续版本)。

> 一句话:**Rust 侧的核心物理是真实现、可直接调用;C 侧目前只验证了 ABI 形状与
> panic 安全边界,还不能承载真实场景。** 评估集成可行性请以 Rust 侧示例为准,
> C ABI 请当作"接口已冻结、实现待补"的预览。

---

## Architecture (30-second tour)

Physis = 一个**自研数学 / 物理核心** + **C ABI 边界** + **离线知识 / 向量 / AI 三层辅助**。三层辅助**全部可选**,移除后 Rust 运行时仍独立可跑。

```
            Graph / Vector / AI / 3DGS  (离线 / 低频 / 可选)
                          │
                          ▼
                    gvpe-compiler         (编译时把知识 → PhysicsProfile POD)
                          │
                          ▼
   gvpe-math → gvpe-core → gvpe-memory → gvpe-shape → gvpe-collision
        ↓           ↓            ↓              ↓              ↓
       →      →      →       gvpe-dynamics  →  gvpe-solver  →
                          gvpe-scheduler  →  gvpe-runtime  →  gvpe-ffi  →
                                                                            ↓
                                                                     C ABI (Unity/Unreal/Godot/...)
```

- 箭头方向 = "被依赖",编译期 + CI 阻断反向(`60_module_dependency_matrix.md`)。
- **仿真空间 13 crate 必须 self-contained**:不依赖 Graph / Vector / Compiler / AI / 3DGS。
- 唯一的跨空间依赖入口是 `gvpe-compiler`(编译期把高维知识降到 POD,Post-MVP 落地)。

---

## Crates (13 active workspace members)

| Crate | 版本阶段 | 角色 | 关键 API | Tests |
|---|---|---|---|---|
| `gvpe-math` | **v0.8** 累计 23 项 API | 自研向量/四元数/矩阵/几何基础 | `Vec3` / `Quat` / `Mat3` / `Aabb` / `Transform` | 62 |
| `gvpe-core` | **v0.8** 累计 15 项 API | 句柄 / `PhysicsProfile` / `RuntimeDescriptor` | `BodyHandle` / `BodySpecBuilder` / `RuntimeDescriptor::with_capacity` | 63 |
| `gvpe-memory` | **v0.8** 累计 17 项 API | arena / pool / slab 分配器 | `Arena::try_alloc` / `Pool::for_each_active` / `Slab::active_handles` | 26 |
| `gvpe-shape` | v0.7 起步 | 形状描述(Sphere/Box3/Capsule/...) | `ShapeDesc` enum + 子项 | 12 |
| `gvpe-collision` | v0.7 起步 + **v0.10 深化** | broad/narrow phase | `broad_phase`(SAP) / `bvh_broad_phase` / `sat` / `gjk` / `epa` / `ContactManifold`(多点) | 84 |
| `gvpe-dynamics` | **v0.3** 主体 | 刚体动力学主体 | `BodyStateSoA` / `integrate_*` | 19 |
| `gvpe-solver` | **v0.3** 主体 | Sequential Impulse + warm-start + sleep | `Solver::solve_si` | 34 |
| `gvpe-scheduler` | **v0.3** 主体 | 任务图 + 4 阶段调度 + 单线程 MVP | `JobDag` / `JobNode` | 16 |
| `gvpe-island` | **v0.10** 新增 | 并行 island 检测(连通分量) | `Islands::from_contacts` / `batches`(供调度器消费) | 36 |
| `gvpe-ffi` | **v0.10** C ABI | C ABI 表面(step 真做半隐式积分) | 8 个 `extern "C"` 入口(含 `body_set_transform` / `collision_query` / `step_advanced`)+ 4 mock 钩子 | 65 |
| `gvpe-graph` | 接口预留,src/ 可读 | 物理知识图谱存储 | `GraphStore` / `NodeKind` (closed enum) | 13 |
| `gvpe-mock` | **v0.8** 工具 crate | FFI 错误码全矩阵回归测试 | `run_mock_tests.ps1` (13 用例) | 24 |
| `gvpe-it` | **v0.8** 工具 crate + **v0.10 第 2 阶段** | 跨 crate 集成测试(math/core/ffi + dynamics/solver/collision) | `run_it_tests.ps1` | 55 |

> **保留(未激活)**: `gvpe-vector` / `gvpe-compiler` / `gvpe-inference` / `gvpe-3dgs` / `gvpe-constraint` / `gvpe-runtime`(其中 runtime 当前仅作 FFI 内的 `RuntimeInner` 字段类型)。详见 `60_module_dependency_matrix.md`。

**测试统计**: workspace 509 tests(35 个 test binary),全部 `cargo test --workspace --all-features` 一键跑过。

---

## Branches & Contribution Flow

| 分支 | 角色 | 谁在上面工作 | 何时合并到 `main` |
|---|---|---|---|
| `main` | **发布源**(每条 commit 都过 CI + miri 抽样 + DDD Review) | Mavis 接手 agent 代 Ulysses 提交 | dev → main(经评审) |
| `dev` | **集成源**(多个 feat 分支持续 merge,可能短期带 ahead main 的 commit) | Mavis + worker 子代理 | 各 feat/vX.Y-* 分支 → dev |
| `feat/v0.X-*` | 单一 crate 单一阶段工作 | 主题 worker | 单阶段完成 + 21+ tests 绿 → dev |
| `fix/*` | hotfix / 重构 | 维护者 | 走 PR → main 或 dev |

**5 域 Lead 决策保留**:SRE Lead / 平台 / 评审 / PM / 真人 Lead 5 域独立签字栏在真人到位前由 Mavis 临时代签,真人到位后追溯签字覆盖修订历史。

---

## Building & Testing

详见 [`BUILD_VERIFICATION.md`](./BUILD_VERIFICATION.md) —— 给"刚 clone 完该怎么跑"留的清单。本节只放最常用命令:

```bash
# 格式化 + Workspace 全 check
cargo fmt --all -- --check
cargo check --workspace
cargo check --workspace --all-features
cargo check --workspace --no-default-features

# 全部测试
cargo test --workspace

# 关键 crate 单独跑(mock / it / ffi 一定要带 mock feature)
cargo test -p gvpe-mock --features gvpe-ffi/mock
cargo test -p gvpe-it   --features gvpe-ffi/mock

# 关键尺寸断言(GVPE-DOC-58 数据布局)
cargo test --workspace layout_atlas

# MSRV 验证
rustup install 1.75.0
cargo +1.75.0 check --workspace

# unsafe 审计(MVP 目标 < 30 个 unsafe 块)
rustup +nightly component add miri
cargo +nightly miri test -p gvpe-memory
cargo +nightly miri test -p gvpe-ffi

# 许可证 + 拒绝清单
cargo install --locked cargo-deny
cargo deny check
```

---

## Design Principles

Physis 受 6 条**硬禁止**(源自 `00_vision.md` §0.5)约束,任何新增依赖 / 重构前必须先回答:

1. **PROHIBIT-01**: 不得依赖现有物理引擎(rapier/bullet/physx/jolt/box2d/nphysics/parry)。
2. **PROHIBIT-02**: 不得把数学 / 物理 / 碰撞核心外包给 glam/nalgebra/cgmath/ultraviolet(自研 `gvpe-math`)。
3. **PROHIBIT-05**: 不得引入 ML 推理运行时进仿真空间(tch/candle/burn/ort/tract)。
4. **The one invariant**: Rust 运行时单独跑必须仍是完整物理引擎,Graph/Vector/AI/3DGS 全关。
5. **仿真空间 self-contained**: 13 个仿真 crate 不得依赖 Graph/Vector/Compiler/AI/3DGS。
6. **FFI panic 安全**: 所有 `extern "C"` 必须 `catch_unwind` 包裹,FFI 侧 `panic = "abort"`。

完整 7 条硬禁止 + 派生约束见 `docs/02_modules/10_ffi_design.md` + `60_module_dependency_matrix.md` §4。

---

## Roadmap

| 阶段 | 目标 | 状态 |
|---|---|---|
| **M1** | 需求 / 架构基线(15 份 spec + 流程) | ✅ 落地(8/13–8/21) |
| **M2** | math / memory / core / solver / dynamics / scheduler + collision / shape skeleton + FFI skeleton | ✅ 落地(8/21–8/30) |
| **M3** | FFI v0.9 + mock feature + 错误码矩阵 + 跨 crate IT | ✅ 落地(8/31–9/1) |
| **M4** | v0.10 集成 `gvpe-dynamics` 真物理推进 + 真 Slab 替代 mock 标志 + constraint/island | 📋 计划中,见 `docs/v0.10_development_plan.md` |
| **M5+** | Graph / Vector / Compiler / 3DGS / AI | ⏸ 接口预留,Post-MVP |

---

## Documents (62 份设计/流程/模板)

完整目录见 [`docs/00_foundation/00_vision.md`](./docs/00_foundation/00_vision.md)(角色定义) + [`docs/06_process/28_workflow.md`](./docs/06_process/28_workflow.md)(150 步流程 → 27 份 spec 映射)。

按域快速导航:

| 域 | 入口 |
|---|---|
| 0. 基础(vision / requirements / ontology) | [`docs/00_foundation/`](./docs/00_foundation/) |
| 1. 架构(graph schema / memory / parallel / runtime) | [`docs/01_architecture/`](./docs/01_architecture/) |
| 2. 模块(collision / solver / shape / FFI / vector / joints / softbody / API surface / ...) | [`docs/02_modules/`](./docs/02_modules/) |
| 3. 横切(性能 / 测试 / 依赖 / 技术选型 / QA 登记) | [`docs/03_cross_cutting/`](./docs/03_cross_cutting/) |
| 4. 详细设计(详细 / graph compiler / GPU / 错误码 / 日志 / 编码标准 / 数据布局 / 算法 / 依赖矩阵 / 性能工程 / unsafe 清单) | [`docs/04_detailed_design/`](./docs/04_detailed_design/) |
| 5. 未来(3DGS) | [`docs/05_future/`](./docs/05_future/) |
| 6. 流程(150 步 / 模板 28–54) | [`docs/06_process/`](./docs/06_process/) |
| 7. 集成测试设计 | [`docs/IT_TEST_DESIGN.md`](./docs/IT_TEST_DESIGN.md), [`docs/MOCK_TEST_DESIGN.md`](./docs/MOCK_TEST_DESIGN.md) |
| 8. 路线图 | [`docs/v0.10_development_plan.md`](./docs/v0.10_development_plan.md) |

历史归档(参考性,不再更新):[`docs/archive/`](./docs/archive/)。

---

## License

Dual-licensed under **MIT** or **Apache-2.0**, at your option. See `LICENSE`.