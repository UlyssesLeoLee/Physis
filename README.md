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

| Item | Status (2026-10-06) |
|---|---|
| Crates | **15 active** workspace members (`gvpe-math` / `core` / `memory` / `shape` / `collision` / `dynamics` / `constraint` / `solver` / `scheduler` / `island` / `runtime` / `ffi` / `mock` / `it` / `graph`); 4 reserved (`gvpe-vector` / `gvpe-compiler` / `gvpe-inference` / `gvpe-3dgs`) |
| Tests | **847** tests total = **837** unit + integration + **10** doc-test (**31** test binaries = 16 lib unit + 15 integration,另 15 个 doc-test target) |
| Artifacts | `gvpe_ffi.dll` (cdylib, `LoadLibrary` / `DllImport`) + `gvpe_ffi.lib` (staticlib) + `libgvpe_ffi.rlib` — 实测见 `BUILD_VERIFICATION.md` §2.15 |
| MSRV | Rust **1.98.1** (per `rust-version = "1.98.1"` in workspace;2026-10-06 由 1.75 上调,理由与证据见 `BUILD_VERIFICATION.md` §2.11) |
| Toolchain | Stable only — no nightly required(`rust-toolchain.toml` 钉死 `1.98.1`) |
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

# 2. 工具链(仓库根 rust-toolchain.toml 已钉死 channel = "1.98.1")
#    自 2026-10-06 起,MSRV 声明 / 实际构建 / CI 门禁验证三者都是 1.98.1,
#    不再存在"声明低于实际"的落差 —— 装 stable 最新版反而可能低于 MSRV。
rustc --version             # 需 >= 1.98.1

# 3. 门禁全绿(与 CI pr-checks 同口径)
cargo fmt --all -- --check
cargo clippy --workspace --all-features --all-targets
cargo check --workspace --all-features
cargo check --workspace --no-default-features
cargo test  --workspace --all-features
cargo test  --workspace --no-default-features

# 4. 跑你想看的某个 crate(测试数为 --all-features 实测值)
cargo test -p gvpe-math       # 62 tests
cargo test -p gvpe-solver     # 46 tests,含 111 常量逐位黄金回归
cargo test -p gvpe-runtime    # 65 tests,帧循环 + 解析窄相 + 守恒律 + 关节 + 按岛 fan-out(含 123 常量逐位 golden)
cargo test -p gvpe-constraint # 90 tests,流形/关节 → 约束行 + warm-start(接触 + 关节)
cargo test -p gvpe-ffi        # 161 tests,C ABI + 布局快照 + 场景构建 + 帧循环 + 关节 + cdylib 守护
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

`gvpe-math` / `gvpe-core` / `gvpe-collision` / `gvpe-dynamics` / `gvpe-constraint` /
`gvpe-solver` / `gvpe-island` / `gvpe-scheduler` / **`gvpe-runtime`** 都是
**无 feature 门控**的纯 Rust crate,直接 path / git 依赖即可调用。

**要跑完整物理(宽相 → 窄相 → 接触约束 → 求解 → 写回),用 `gvpe-runtime`**:

```rust
use gvpe_math::Vec3;
use gvpe_runtime::{BodyDesc, World, WorldConfig};

let mut world = World::new(WorldConfig::default());
world.add_body(BodyDesc::cube(Vec3::new(0.0, -0.5, 0.0), 0.5, 0.0))?;   // 静态地面
let ball = world.add_body(BodyDesc::sphere(Vec3::new(0.0, 3.0, 0.0), 0.5, 1.0))?;
for _ in 0..240 {
    world.step(1.0 / 60.0)?;
}
```

仓库根 [`examples/rust/`](./examples/rust/) 放了两个已实测跑通的示例:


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
gvpe-runtime   = { path = "../Physis/crates/gvpe-runtime" }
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

### C 侧:场景可构建 + 完整帧循环已接入 ✅

`gvpe-ffi` 自 v0.11 起已能**从 C 端构建场景**(增删 body / 改重力 / 注入速度),
自 v0.13 起可**从 C 端跑完整帧循环**(宽相 → 窄相 → 约束行 → 求解 → 写回)。
头文件 `crates/gvpe-ffi/include/gvpe.h` 由 cbindgen **生成并提交**(不用 build.rs),
由 `tests/scene.rs` 的布局守护测试守门。以下结论逐条对应
`crates/gvpe-ffi/src/lib.rs` 的实际代码,不是路线图承诺:

**15 个生产 `extern "C"` 入口**(`#[no_mangle]`):

| 入口 | C 签名 | 当前实际行为 |
|---|---|---|
| `gvpe_ffi_runtime_create` | `GvpeRuntime*(void)` | 创建空 runtime(0 body) |
| `gvpe_ffi_runtime_destroy` | `void(GvpeRuntime*)` | 释放句柄;传 `null` 是 no-op |
| `gvpe_ffi_add_body` | `int32_t(GvpeRuntime*, const GvpeBodyDesc*)` | 追加 body(v0.11 新增),返回 0 |
| `gvpe_ffi_remove_body` | `int32_t(GvpeRuntime*, uint32_t)` | 删 body 并**保序压缩**索引(v0.11 新增) |
| `gvpe_ffi_set_gravity` | `int32_t(GvpeRuntime*, float, float, float)` | 改重力(v0.11 新增) |
| `gvpe_ffi_body_set_velocity` | `int32_t(GvpeRuntime*, uint32_t, GvpeVelocity)` | 注入线/角速度(v0.11 新增) |
| `gvpe_ffi_body_get_velocity` | `int32_t(GvpeRuntime*, uint32_t, GvpeVelocity*)` | 读出线/角速度(v0.11 新增) |
| `gvpe_ffi_step` | `int32_t(GvpeRuntime*, float)` | 半隐式 Euler;0 body 时 no-op。**无碰撞响应**(见下) |
| `gvpe_ffi_step_advanced` | `int32_t(GvpeRuntime*, const GvpeStepParams*)` | substeps / flags 参数化步进;同样无碰撞响应 |
| `gvpe_ffi_body_count` | `int32_t(GvpeRuntime*)` | 读 body storage |
| `gvpe_ffi_body_get_transform` | `int32_t(GvpeRuntime*, uint32_t, GvpeTransform*)` | 需要合法 body 索引;越界返错误码 |
| `gvpe_ffi_body_set_transform` | `int32_t(GvpeRuntime*, uint32_t, const GvpeTransform*)` | 同上,teleport 只改位姿 |
| `gvpe_ffi_collision_query` | `int32_t(GvpeRuntime*, const GvpeQuery*, GvpeCollisionResult*)` | 只读窄相查询,不参与 `step` 推进 |
| **`gvpe_ffi_step_world`** | `int32_t(GvpeRuntime*, const GvpeWorldStepParams*, GvpeWorldStepStats*)` | **v0.13 新增**:完整帧循环,含碰撞响应 / 摩擦 / 堆叠 / 入睡 |
| **`gvpe_ffi_body_set_inertia`** | `int32_t(GvpeRuntime*, uint32_t, const float*)` | **v0.13 新增**:覆盖主轴对齐对角惯量(3 个 f32) |

另有 4 个 `gvpe_ffi_mock_*` 注入钩子,由 `mock` feature 门控,生产构建不导出。

**`gvpe_ffi_step` 与 `gvpe_ffi_step_world` 的分工**:两者共用同一份 body 状态存储,
交替调用合法。`step` / `step_advanced` 走 FFI 层自己的半隐式 Euler 积分
(`BodyState::integrate`),**不含碰撞响应**,好处是 `dt` 恒定语义、结果可与解析解
逐分量对拍(`gvpe-ffi/examples/demo.c` 第一段就是这个校验);
`step_world` 委托给 `gvpe_runtime::World::step`,跑真正的接触求解。
v0.13 没有改 `step` 的语义 —— 它的解析解契约已被 `gvpe-it` 的 `case_it_06`
锁定,改语义等于破坏已发布的数值行为。

`step_world` 的两个上限常量(`GVPE_MAX_WORLD_SUBSTEPS = 64` /
`GVPE_MAX_WORLD_ITERATIONS = 256`)是**接口侧的输入护栏**:子步数与迭代数都线性
放大单帧求解开销,不设上限则 C 端误传 `UINT32_MAX` 会跑满宿主 CPU。
`iterations` 不设"自动"值,因为接触刚度是场景相关的(堆叠层数、接触数量、
求解顺序都影响所需迭代数),由引擎侧按自己的资产调更可控。

**C 端做不到的事**(逐条有依据):

- ✅ **关节 / 铰链 —— v0.14 起已支持**。`gvpe_ffi_add_joint` /
  `gvpe_ffi_remove_joint` / `gvpe_ffi_joint_count` 三个入口 + `GvpeJointDesc`
  POD;支持球窝(`GVPE_JOINT_POINT`)/ 距离(`GVPE_JOINT_DISTANCE`)/
  固定(`GVPE_JOINT_FIXED`)三种。锚点是 **body 局部系**坐标,随物体自转。
  关节 id 单调递增、**绝不复用**,可长期挂在游戏对象上。
  关节行**追加在接触行之后**,并作为 union-find 的边参与物理岛构建 →
  刚性相连的两体必落进同一岛。**残留**:~~关节的 warm-start 未接~~ —— **v0.15 起
  能力已落地**(`JointKey` + `JointWarmStartCache` + `build_joint_rows_into_with_warm`),
  但**尚未接入 `gvpe-runtime` 求解路径**,生产仍走冷启动(`KNOWN_GAPS` #10)。
  ~~`GvpeWorldStepStats` 没有独立的关节行数字段~~ —— **v0.15 起已补上**:
  该 POD 尾部追加了 `joint_rows` / `joints_skipped`(36 → 44 字节,原有 9 个
  字段偏移逐字节不变)。⚠️ `joint_rows` 与 `constraint_rows` 是**重叠**的两个数,
  **不能相加** —— 接触行数 = `constraint_rows - joint_rows`。
- ✅ **`cdylib`** —— **v0.15 起已支持**。`crate-type` 为
  `["staticlib", "rlib", "cdylib"]`,产出 `gvpe_ffi.dll`,实测导出 18 个
  `gvpe_ffi_*` 符号且**零非预期符号泄漏**,并经 `LoadLibrary` + `GetProcAddress`
  端到端实证通过。**分发注意**:该 DLL 链**共享** CRT,目标机需装
  VC++ 2015-2022 Redistributable。详见 `BUILD_VERIFICATION.md` §2.15。
- ❌ **`Plane` 形状的窄相** —— `gvpe_ffi_collision_query` 对 `Plane` 返
  `ShapeUnsupported(9)`;窄相不支持非闭合形状。(`step_world` 不报错,
  把它映射成零体积球:参与积分不参与碰撞。)

> 一句话:**Rust 侧的核心物理是真实现、可直接调用;C 侧自 v0.13 起同样能跑
> 完整帧循环(碰撞响应 / 摩擦 / 堆叠 / 入睡),自 v0.14 起还能挂关节,
> 且解析解对拍入口 `step` 保持不变。**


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
- **仿真空间 15 crate 必须 self-contained**:不依赖 Graph / Vector / Compiler / AI / 3DGS。
- 唯一的跨空间依赖入口是 `gvpe-compiler`(编译期把高维知识降到 POD,Post-MVP 落地)。

---

## Crates (15 active workspace members)

测试数为 `--all-features` 下**实测**逐 crate 统计(2026-12-25;上表 15 个仿真 crate
合计 **1128** = unit+integration **1112** + doc-test **16**;另有工具层 crate
`gvpe-trace` **86** ⇒ workspace 合计 **1214** passed / 4 ignored / 0 failed,
**57** 个 test 可执行体),非估算。

> **2026-12-23 计数同步**:上一版(2026-10-07)登记的是 **847**(837 + 10),
> 期间新增了 `Hinge` 关节、求解器形态归位、doc 示例修复等批次 ⇒ 计数已陈旧。
> 本次按**实测**刷新,并把新旧对照记进 `BUILD_VERIFICATION.md` §6.5.15
> (旧值**原文保留**在 §6.5.15 的对照表里)。**逐 crate 数字的归属口径**:
> 集成测试的二进制名由**测试文件名**决定、不含 crate 名 ⇒ 解析时用
> 「`tests/*.rs` 文件名词干 → crate」映射,实测 **54 个 stem 互不重复**
> ⇒ 归属唯一、无歧义。
>
> **2026-12-24 计数同步(批次 G:阻尼能力)**:上表 **1193 → 1204**(+11 = 
> `gvpe-solver` +4、`gvpe-runtime` +6、`gvpe-ffi` +1);测试可执行体 **55 → 56**
> (新测试文件 `crates/gvpe-runtime/tests/damping.rs`)。新旧对照见
> `BUILD_VERIFICATION.md` §6.5.16.6;**旧值 `1193` 在该节的对照表里原文保留**。
>
> **2026-12-24 计数同步(批次 H:静态体相接缺陷修复)**:上表 **1204 → 1208**
> (+4,全部在 `gvpe-runtime`:`static_bodies_touching_each_other_abort_the_frame`
> 的特征化测试**翻转**成守护测试并**改名** ⇒ 由 ignored 变 passed;另新增 3 条
> —— `overlapping_static_bodies_no_longer_abort_the_frame` /
> `static_dynamic_contacts_still_work_while_static_pairs_are_filtered` /
> `static_dynamic_contacts_are_not_filtered`);测试可执行体 **56 → 56**(新测试
> 都在既有文件 `crates/gvpe-runtime/tests/l1_scenarios.rs` 里);
> **`ignored` 2 → 1**、`failed` 仍是 **0**。新旧对照见
> `BUILD_VERIFICATION.md` §6.5.17.7;**旧值 `1204 / 2 ignored` 在该节的对照表里
> 原文保留**。
>
> **2026-12-24 计数同步(批次 I:§2.3 缺口归因更正)**:上表 **1208 → 1209**
> (+1 passed);**`ignored` 1 → 2**。本批新增 **2** 条测试(都在既有文件
> `crates/gvpe-runtime/tests/l1_scenarios.rs` 里)——
> `l1_sphere_pile_500_damping_reduces_residual_velocity`(**守护测试**,计入
> passed)+ `l1_sphere_pile_500_damping_alone_does_not_reach_stable_three_seconds`
> (**`#[ignore]` 特征化测试**,计入 ignored)⇒ 故 **`passed` 只 +1**、**`ignored` +1**;
> `gvpe-runtime` **106 → 107**;测试可执行体 **56 → 56**(没新测试文件);
> **`failed` 仍是 0**。新旧对照见 `BUILD_VERIFICATION.md` §6.5.18.6;
> **旧值 `1208 / 1 ignored` 在该节的对照表里原文保留**。
>
> **2026-12-25 计数同步(批次 J:§2.3 缺口的**归因**再被实测更正)**:上表
> **1209 → 1210**(+1 passed);**`ignored` 2 → 4**。本批新增 **3** 条测试
> (都在既有文件里,**没新测试文件**)——
> `l1_sphere_pile_500_total_energy_never_increases`(**守护测试**,计入
> passed)+ `l1_sphere_pile_500_spreads_until_it_hits_the_container_walls`
> (**`#[ignore]` 特征化测试**,计入 ignored)+
> `zero_penetration_contact_groups_get_no_friction_bounds`
> (**`#[ignore]` 白盒特征化测试**,住在 `crates/gvpe-solver/src/solver.rs` 的
> `friction_group_tests` 模块里,计入 ignored)⇒ 故 **`passed` 只 +1**、
> **`ignored` +2**;`gvpe-runtime` **107 → 108**;**`gvpe-solver` 63 → 63 不变**
> (它那条新测试带 `#[ignore]` ⇒ **不计入 passed**);15 仿真 crate
> unit+integration **1107 → 1108**;doc-test 段 **16 → 16**;
> 测试可执行体 **56 → 56**;**`failed` 仍是 0**。新旧对照见
> `BUILD_VERIFICATION.md` §6.5.19.6;
> **旧值 `1209 / 2 ignored` 在该节的对照表里原文保留**。
>
> **2026-12-25 计数同步(批次 K:`friction_mu` 死旋钮缺陷修复)**:上表
> **1210 → 1214**(+4 passed);**`ignored` 4 → 4 不变**、**`failed` 仍是 0**。
> 本批新增 **4** 条测试,全是**守护测试**、全部计入 passed:
> ① 新测试文件 `crates/gvpe-runtime/tests/friction.rs` 里的
> `friction_mu_actually_changes_the_simulation` +
> `friction_mu_takes_effect_when_changed_mid_run` +
> `a_load_bearing_contact_receives_friction_bounds`;
> ② `crates/gvpe-runtime/tests/known_gap_rotated_body_instability.rs` 里的
> `yaw_variants_also_converge_to_resting_stack`(钉住 `KNOWN_GAPS` #10 的发散
> **不再复现**)。
> ⇒ 故 **`passed` +4**、**`ignored` 不变**;
> `gvpe-runtime` **108 → 112**;15 仿真 crate unit+integration **1108 → 1112**;
> doc-test 段 **16 → 16**;测试可执行体 **56 → 57**。
> ⚠️ **黄金常量**:`golden_island_fanout` 的 **123** 个逐位黄金常量**已重录**
> (**11** 项变化)—— 详见 `BUILD_VERIFICATION.md` §6.5.20.6;
> **旧值 `1210 / 4 ignored` 在该节的对照表里原文保留**。

| Crate | 版本阶段 | 角色 | 关键 API | Tests |
|---|---|---|---|---|
| `gvpe-math` | **v0.8** 累计 23 项 API | 自研向量/四元数/矩阵/几何基础 | `Vec3` / `Quat` / `Mat3` / `Aabb` / `Transform` | 97 |
| `gvpe-core` | **v0.8** 累计 15 项 API | 句柄 / `PhysicsProfile` / `RuntimeDescriptor` | `BodyHandle` / `BodySpecBuilder` / `RuntimeDescriptor::with_capacity` | 75 |
| `gvpe-memory` | **v0.8** 累计 17 项 API | arena / pool / slab 分配器 | `Arena::try_alloc` / `Pool::for_each_active` / `Slab::active_handles` | 47 |
| `gvpe-shape` | v0.7 起步 | 形状描述(Sphere/Box3/Capsule/...) | `ShapeDesc` enum + 子项 | 29 |
| `gvpe-collision` | v0.7 起步 + **v0.10 深化** + **v0.18/19/20 凸包原语** | broad/narrow phase | `broad_phase`(SAP) / `bvh_broad_phase` / `sat_*` / `gjk` / `epa` / `clip_box_box_manifold` / **`convex_hull`** / **`sat_convex_hull_box`** / **`manifold_convex_hull_box`** | 168 |
| `gvpe-dynamics` | **v0.3** 主体 | 刚体动力学主体 | `BodyStateSoA` / `integrate_*` | 45 |
| `gvpe-constraint` | **v0.11 新增** + **v0.15 关节 warm-start** | 接触/关节 → `ConstraintRow` 翻译层 + warm-start 缓存 | `build_frame_rows` / `build_joint_rows_into_with_warm` / `canonicalize_manifolds` / `WarmStartCache` / `JointKey` | 122 |
| `gvpe-solver` | **v0.3** 主体 + **v0.12 修 3 缺陷** + **v0.15 拆出 `solve_rows` / `integrate_and_sleep`** | Sequential Impulse + warm-start + sleep | `Solver::solve` / `Solver::solve_rows` / `Solver::integrate_and_sleep` / `BodySlab` / `Solver::set_dt` | 63 |
| `gvpe-island` | **v0.10** 新增 | 并行 island 检测(连通分量) | `Islands::from_contacts` / `batches`(供调度器消费) | 36 |
| `gvpe-scheduler` | **v0.3** 主体 | 任务图 + 4 阶段调度 + 单线程 MVP | `JobDag` / `JobNode` | 26 |
| `gvpe-runtime` | **v0.12 新增** + **v0.14 接入关节** + **v0.15 按岛 fan-out** + **v0.21 凸包窄相接入** | 帧循环:宽相→窄相→约束行(含关节)→**按岛求解**→写回 | `World::step` / `World::add_joint` / `World::partition_rows_by_island` / `RowPartition::bucket_rows_iter_mut` / `BodyDesc` / `ShapeSpec` / `StepStats` / **`narrow::narrow_phase`**(v0.21 接 `ConvexHull × Box`) | 112 |
| `gvpe-ffi` | **v0.10** C ABI + **v0.11 场景构建** + **v0.13 帧循环** + **v0.14 关节入口** + **v0.15 cdylib / 关节行统计** | C ABI 表面 | **18** 个 `extern "C"` 入口 + 4 mock 钩子;头文件 `include/gvpe.h`(cbindgen 生成并提交);产物 `gvpe_ffi.dll` + `gvpe_ffi.lib` + `libgvpe_ffi.rlib` | 166 |
| `gvpe-graph` | 接口预留,src/ 可读 | 物理知识图谱存储 | `GraphStore` / `NodeKind` (closed enum) | 41 |
| `gvpe-mock` | **v0.8** 工具 crate | FFI 错误码全矩阵回归测试 | `run_mock_tests.ps1` (13 用例) | 24 |
| `gvpe-it` | **v0.8** 工具 crate + **v0.10 第 2 阶段** | 跨 crate 集成测试 | `run_it_tests.ps1` | 61 |

> **保留(未激活)**: `gvpe-vector` / `gvpe-compiler` / `gvpe-inference` / `gvpe-3dgs`
> (4 个)。`gvpe-constraint` / `gvpe-island` / `gvpe-runtime` **已于 v0.10–v0.12
> 落地并激活**,不再属于本清单。详见 `60_module_dependency_matrix.md`。

**测试统计**: workspace **1214 tests**(`cargo test --workspace --all-features` 下 **1214 passed**、**0 failed**、**4 ignored**,**57** 个 test 可执行体 + **16** 个 doc-test 段,实测 2026-12-25)
在 `--no-default-features` 组合下**同日实测同样是 1214 passed / 0 failed / 4 ignored** ⇒ 2026-10-07 记录的「本轮未跑、旧值 772 待补」(工具链突发故障见 `BUILD_VERIFICATION.md` §2.19)**已补齐**,两组合现已**逐位一致**,**不要**把两组合的差额当成回退。逐 crate 实测见上表
最后一列,合计与 workspace 总数逐位一致。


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
# ⚠️ 2026-12-25 实测更正:原写的 `cargo test --workspace layout_atlas` **命中 0 个测试**
cargo test --workspace size_and_alignment   # gvpe-math 的 size / align 断言
cargo test --workspace abi_snapshot       # gvpe-ffi 的 C ABI 字段偏移快照

# MSRV 验证(与 CI pr-checks 的 MSRV job 同口径:三条都带 --all-targets)
rustup install 1.98.1
cargo +1.98.1 check --workspace --all-targets
cargo +1.98.1 check --workspace --all-features --all-targets
cargo +1.98.1 check --workspace --no-default-features --all-targets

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
5. **仿真空间 self-contained**: 15 个仿真 crate 不得依赖 Graph/Vector/Compiler/AI/3DGS。
6. **FFI panic 安全**: 所有 `extern "C"` 必须 `catch_unwind` 包裹,FFI 侧 `panic = "abort"`。

完整 7 条硬禁止 + 派生约束见 `docs/02_modules/10_ffi_design.md` + `60_module_dependency_matrix.md` §4。

---

## Roadmap

| 阶段 | 目标 | 状态 |
|---|---|---|
| **M1** | 需求 / 架构基线(15 份 spec + 流程) | ✅ 落地(8/13–8/21) |
| **M2** | math / memory / core / solver / dynamics / scheduler + collision / shape skeleton + FFI skeleton | ✅ 落地(8/21–8/30) |
| **M3** | FFI v0.9 + mock feature + 错误码矩阵 + 跨 crate IT | ✅ 落地(8/31–9/1) |
| **M4** | v0.10 集成 `gvpe-dynamics` 真物理推进 + 真 Slab 替代 mock 标志 + constraint/island | ✅ 落地(v0.10 批,509 tests) |
| **M4.5** | v0.11 FFI 场景构建 + C 头文件 + `gvpe-constraint` + MSRV/发布流程 | ✅ 落地(v0.11 批,636 tests) |
| **M4.6** | v0.12 `gvpe-runtime` 帧循环(碰撞响应闭环)+ 3 个求解器缺陷修复 | ✅ 落地(679 tests) |
| **M4.7** | v0.13 C ABI 接帧循环(`gvpe_ffi_step_world`)+ 修默认惯量失稳缺陷 | ✅ 落地(700 tests) |
| **M4.8** | v0.14 关节接入帧循环(关闭 `KNOWN_GAPS` #1)+ 关节 C ABI 入口 + 修岛统计失真 / 头文件嵌套注释两处真缺陷 | ✅ 落地(722 tests) |
| **M4.9** | v0.15 岛级并行第四步:`gvpe-runtime` **按岛 fan-out 接入帧循环**(123 常量逐位 golden;`KNOWN_GAPS` #2 仍开放,缺的是线程)+ `cdylib` 产物 + 关节 POD 统计 + 修特性并集编译失败 | ✅ 落地(772 tests) |
| **M5** | Graph / Vector / Compiler / 3DGS / AI | ⏸ 接口预留,Post-MVP |

**尚未达到商业产品标准的已知项**(逐条均有依据,见 `docs/v0.10_development_plan.md`):

- ~~跨平台 5 个 target / `cargo deny check` 两项门禁从未实测~~ —— **状态更新(2026-10-06):
  两项均已首次本地实跑**。`cargo deny check`(0.20.2)exit 0,四项
  `advisories / bans / licenses / sources` 全 ok;跨平台 5 个 target 的
  `cargo check --workspace --all-features --all-targets` 全部 exit 0、零告警。
  **边界**:跨平台本地只到 `check`(不链接),覆盖面**小于** CI 在原生 OS 上的
  `cargo build` + `cargo test`,首次 CI 结果仍待回填。详见
  `BUILD_VERIFICATION.md` §2.8.3 / §2.12;
- MSRV 门禁已于 2026-10-06 在 1.98.1 上本地
  实测通过(`cargo check --workspace --all-features --all-targets` exit 0,含
  `proptest 1.11.0` 的测试目标),详见 `BUILD_VERIFICATION.md` §2.11.4;
- 无 CCD,大 `dt` 下可穿透(护栏只保证不发散,不保证不穿透);
- `ConvexHull` 参与的接触仍走 GJK + EPA,该路径**实测法向不可靠**;
- 岛级并行未启用(求解器吃的是单个大 `Island`,岛划分目前只用于统计)。
  —— **进度(2026-10-06)**:第一步已落地。`World::partition_rows_by_island`
  产出按岛稳定分区的约束行(每岛一桶、含空岛),并以类型不变量 + 构造期断言
  证明「不丢不重 / 桶内逐位忠实 / 两端点同岛」;并诚实报告
  `order_preserved` 标志(「拼接 == 输入行序」只在输入已分组时成立)。
  **求解路径一字未改,该方法无任何生产调用方** —— 逐岛调 `Solver::solve` 是错的,
  它内部的 `integrate` / `tick_sleep` / `flush_scratch` 都遍历整个 `BodySlab`,
  逐岛调会让每个 body 被积分 N 次并抹掉其他岛的累积冲量。
  **本项仍开放**;另有一条实测发现:同一场景下「各岛独立求解」要复现串行结果,
  前提不只是岛互不相交,还要求**归并按岛号升序串行**执行,不能「谁先算完谁先写」。
- 惯量仅对角(`inv_inertia_diag`),无完整惯量张量;
- 无 `cdylib` 产物 —— **状态更新(2026-10-06):此项已关闭。** `crate-type` 已加
  `cdylib`,`gvpe_ffi.dll` 首次构建成功,`dumpbin /EXPORTS` 实测导出 18 个
  `gvpe_ffi_*` 符号且零非预期符号泄漏,并经 `LoadLibrary` + `GetProcAddress`
  端到端实证通过(Unity `DllImport` / Unreal 动态加载路径已通)。**残留**:该 DLL
  链**共享** CRT,目标机需装 VC++ 2015-2022 Redistributable;且 stable 不支持
  per-package `panic = "abort"`,`catch_unwind` 的逐路径覆盖度**尚未审计**。
  详见 `BUILD_VERIFICATION.md` §2.15;
- 从未发布过任何版本(仓库无 tag)。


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
