# gvpe-it 集成测试设计书

> 适用版本: gvpe-it v0.1.0 / Physis v0.9 skeleton + v0.10 物理 IT 第 2 阶段
> 维护: 架构师（Mavis 接手 agent per DEC-008）
> 最后更新: 2026-10-02
> 关联文档: [`MOCK_TEST_DESIGN.md`](./MOCK_TEST_DESIGN.md)（姊妹工程 `gvpe-mock`，见 §3.3 维护规范）

---

## 1. 目的

`gvpe-it` 是 Physis 物理引擎的**跨 crate 集成测试工程**。它和 `gvpe-mock` 互补:

- `gvpe-mock` 测 **C ABI 表面契约**（错误码矩阵 / 边界输入 / 5 入口行为）—— 外部视角。
- `gvpe-it` 测 **crate 间集成正确性**（数据流 / 类型转换 / 数值不变量）—— 内部视角。

具体目标:

1. **跨 crate 数据流一致性**: `gvpe-math` (Vec3/Quat/Transform) → `gvpe-core`
   (BodySpec/RuntimeDescriptor) → `gvpe-ffi` (GvpeTransform/C ABI 出口)。
   验证 3 crate 之间的类型转换 / 字段布局 / 数值精度无信息丢失。
2. **集成路径端到端**: 走真实公共 API（不走 `gvpe_ffi_runtime_create` + manual
   descriptor 注入），构造 `RuntimeDescriptor` → 透传 FFI → 读回数据,确认跨 crate
   边界无副作用 / 内存泄漏 / 类型错配。
3. **byte layout 一致性**: `GvpeTransform` (C ABI 侧) 与 `gvpe-ffi_body_get_transform`
   写入的字节序严格一致（C 端依赖此契约做 DllImport）。
4. **不变量**: body_count 守恒 / get_transform 返回值与初始 spec 数值一致 /
   `Quat::from_euler_ypr` 与 FFI 端 `rotation[4]` 字节序一致。

---

## 2. 范围

### 2.1 涉及的 crate

**第 1 阶段**（`math` / `core` / `ffi` 数据流）:

| crate | 角色 | 在 IT 中如何用 |
| ----- | ---- | -------------- |
| `gvpe-math` | 基础数学（Vec3 / Quat / Mat3 / Transform / Aabb） | 构造原始数值 |
| `gvpe-core` | 场景构建（BodySpec / RuntimeDescriptor / PhysicsProfile） | 装填 descriptor |
| `gvpe-ffi`  | C ABI 出口（GvpeRuntime / GvpeTransform / 5 extern "C"）| 读回 transform / 步进 |
| `gvpe-it`   | IT 工程自身（fixture / scenario / invariant helper）      | 提供 builder + 不变量断言 |

**第 2 阶段**（v0.10 / T7，物理量集成）:

| crate | 角色 | 在 IT 中如何用 |
| ----- | ---- | -------------- |
| `gvpe-dynamics` | 刚体动力学（`DynamicsWorld` / `RigidBodyState` / `TimeStepper`） | 多 body 自由落体推进，位置比对半隐式 Euler 闭式解 |
| `gvpe-collision` | 碰撞检测（`broad_phase` / `gjk` / `epa` / `ContactManifold`） | 球-球接触点 / 穿透深度比对解析值 |
| `gvpe-solver` | 约束求解（`Solver` / `Island` / `ConstraintRow` / `BodySlab`） | 接触残差逐次下降、冲量符号与库仑锥 |
| `gvpe-it` | IT 工程自身（`physics_fixture` / `physics_scenario` / `invariant`） | 物理场景 spec + 运行时封装 + 不变量断言 |

第 2 阶段**不进 FFI**——直接对物理 crate 的公共类型做跨 crate 调用，与第 1 阶段的
C ABI 路径互补（见 §3.2）。

### 2.2 覆盖的集成路径

**第 1 阶段**:

| 路径 | 用例 |
| ---- | ---- |
| `math::Vec3` → `core::InitialTransform.translation` | case_it_01 |
| `math::Quat` → `core::InitialTransform.rotation_yaw_pitch_roll` | case_it_01 |
| `core::RuntimeDescriptor` → `ffi::GvpeRuntime::with_descriptor` | case_it_02 ~ 06 |
| `ffi::GvpeTransform.translation` ← FFI 读回 | case_it_02, 05, 06 |
| `ffi::GvpeTransform.rotation` (x,y,z,w 序) ← FFI 读回 | case_it_05 |
| `ffi::body_count` 跨 crate 返回 `i32` | case_it_03, 04, 06, 09 |
| `ffi::step` 跨 crate 推进 (无物理 v0.9) | case_it_03, 04, 06, 09 |
| 错误码契约 (NullHandle / BodyOutOfBounds / Unknown) 跨 crate 一致 | case_it_03 |
| byte layout: `GvpeTransform` size/align/offset | case_it_05 |
| random fixture 跨调用确定性 (ChaCha8 seed) | case_it_08 |

**第 2 阶段**:

| 路径 | 用例 |
| ---- | ---- |
| `physics_fixture::FreeFallSpec` → `dynamics::DynamicsWorld` 多 body spawn + step | case_it_10 ~ 15 |
| `dynamics::RigidBodyState` 位置 → 半隐式 Euler 闭式解 `g·dt²·n(n+1)/2` | case_it_10, 11, 12, 13 |
| `dynamics::DynamicsWorld::step` 非法 dt → `DynamicsError::InvalidTimeStep` | case_it_14 |
| `collision::Aabb` → `broad_phase` (SAP) 球对重叠判定 | case_it_16, 17 |
| `collision::Shape` → `gjk` 分离距离 / `Intersect` 判定 | case_it_18, 19 |
| `collision::Shape` → `epa` 穿透深度 == 解析值 `r_a + r_b - d` | case_it_20 |
| `collision::PenetrationInfo` → `ContactManifold` / `ContactPoint` 字段语义 | case_it_21, 22 |
| `solver::ConstraintRow` 布局 `[normal, t1, t2]` → `Solver::solve` 残差 | case_it_23, 24 |
| `solver` 法向冲量单边约束 (`lambda >= 0`) | case_it_25 |
| `solver::friction` 库仑 box 边界 == `±mu·\|lambda_n\|` | case_it_26 |
| `solver::sleep` 门控对残差轨迹的影响 | case_it_27 |

### 2.3 不覆盖

- **C 端 native 调用**: 那是 `gvpe-unity` / `gvpe-unreal` / `gvpe-godot` binding crate 的活。
- **错误码矩阵**: 已由 `gvpe-mock` 覆盖,本工程只做"跨 crate 错误码透传"的最小验证。
- **v0.9 skeleton FFI `step` 的物理推进**: `gvpe-ffi` 的 `step` 在 v0.9 只递增计数器,
  真正的物理量在第 2 阶段**绕过 FFI**、直接测 `gvpe-dynamics`（T10「RuntimeInner 重构」
  + T11「gvpe-dynamics 集成 step」落地后,再把物理量断言接回 FFI 路径）。
- **碰撞形状全集**: 第 2 阶段只做球-球对。Box / Capsule / ConvexHull 的 IT 留到
  `gvpe-shape` 与 `gvpe-collision` 的 `ShapeDesc` 适配器落地后。
- **多 island 跨体约束求解**: `gvpe-dynamics` v0.3 每个 body 自成一个 island
  （case_it_15 锚定该事实），真正的 island formation / merge 属 v0.4+ 范围。
- **并发 / 线程安全**: v0.9 skeleton 不内置锁,本工程不重复测。

---

## 3. 测试架构

### 3.1 crate 结构

```
crates/gvpe-it/
├── Cargo.toml                # workspace member,依赖 gvpe-math + gvpe-core + gvpe-ffi(mock)
│                             #   + gvpe-dynamics + gvpe-collision + gvpe-solver(第 2 阶段)
├── src/
│   ├── lib.rs                # 公开 API 文档(两阶段)
│   ├── fixture.rs            # IntegrationFixture + SingleBodyGoldenValues + random_50()
│   ├── scenario.rs           # StepScenario (RAII 包装) + transforms_approx_eq
│   ├── physics_fixture.rs    # 第 2 阶段:FreeFallSpec / SpherePairSpec / ContactChainSpec
│   ├── physics_scenario.rs   # 第 2 阶段:FreeFallScenario / SpherePairScenario / SolverConvergenceScenario
│   └── invariant.rs          # InvariantChecker (builder 模式) + InvariantFailure
├── tests/
│   ├── cross_crate.rs        # 第 1 阶段 9 个集成测试用例 (case_it_01 ~ case_it_09)
│   └── physics_crate.rs      # 第 2 阶段 18 个集成测试用例 (case_it_10 ~ case_it_27)
└── scripts/
    └── run_it_tests.ps1      # PowerShell 跑测脚本
```

三段式抽象（两阶段共用）:

```
fixture(纯数据 spec)  →  scenario(运行时封装)  →  invariant(断言聚合)
```

- `physics_fixture::*Spec` 只描述场景（重力 / 球对 / 接触链），全部带**解析参考值**；
- `physics_scenario::*Scenario` 持有真实 `DynamicsWorld` / `BodySlab` + `Island`，
  提供"步进 / 求解 N 次 → 读回物理量"的封装；
- `InvariantChecker` 第 2 阶段新增 `check_scalar_*` / `check_unit_vector` /
  `check_monotonic_decreasing` 等断言（见 `src/invariant.rs` 模块级 doc 的两阶段对照表）。

### 3.2 与 `gvpe-mock` 的角色分工

| 维度 | `gvpe-mock` | `gvpe-it` |
| ---- | ----------- | --------- |
| 测试对象 | C ABI 表面契约 | 内部 crate 集成 |
| 视角 | 外部（C 端集成方） | 内部（Rust 集成方） |
| 错误码覆盖 | 7 错误码全矩阵 (case_07 + case_13) | 跨 crate 透传最小验证 (case_it_03) |
| 数据流覆盖 | 不测,只测契约 | 测 math+core+ffi 数值一致性 |
| 物理量覆盖 | 不测（v0.9 skeleton `step` 无物理） | 第 2 阶段测 dynamics/collision/solver 解析值 |
| 依赖的 feature | `gvpe-ffi/mock` | `gvpe-ffi/mock` + 3 个物理 crate |
| 用例来源 | `mock` feature 钩子 | 真实公共 API |
| 跑测脚本 | `run_mock_tests.ps1` | `run_it_tests.ps1` |

### 3.3 IT ↔ MOCK 文档联动维护规范（T6）

两份设计书是姊妹工程，**互补不重叠**。改动任一方时按下表同步。

#### 3.3.1 边界定义

| 问题 | 归属 | 判据 |
|------|------|------|
| 这条断言在验证**错误码 / C ABI 契约**吗？ | → `MOCK_TEST_DESIGN.md` | 断言对象是 `extern "C"` 入口返回值 / 注入钩子 |
| 这条断言在验证**crate 间数据流 / 物理量**吗？ | → 本文档 | 断言对象是跨 crate 的类型转换、数值一致性或物理不变量 |
| 两边都像？ | **拆成两条** | 契约侧归 mock，数值侧归 it；不要在一边重复另一边的用例 |

#### 3.3.2 什么时候改哪个文档

| 触发场景 | 改哪边 |
|---------|-------|
| 新增 / 修改 `extern "C"` 入口、错误码、mock 注入钩子 | `MOCK_TEST_DESIGN.md` §2.1 / §2.2 / §6.2 |
| 新增 / 修改跨 crate 数据流用例（math/core/ffi） | 本文档 §2.2 第 1 阶段表 + §4.1 ~ 4.9 |
| 新增 / 修改物理量用例（dynamics/collision/solver） | 本文档 §2.2 第 2 阶段表 + §4.10 |
| `gvpe-ffi` 入口行为变化、影响错误码可达性 | **两边都改**：mock §2.2 错误码表 + 本文档 §6 缺口表 |
| CI job 增删（`it-tests`） | 本文档 §7（CI 集成） |
| 跑测脚本参数变化 | 改对应那份的 §5.2（`run_it_tests.ps1` / `run_mock_tests.ps1` 互不引用） |
| 两份文档的用例编号体系 | 各自独立（it 用 `case_it_NN`、mock 用 `case_NN`），**不**互相编号 |

#### 3.3.3 一致性检查

两份文档任一被修改后，必须核对：

1. 本文 §3.2 分工表与 mock 文档 §1 的差异表描述一致（无相互矛盾的职责声明）；
2. 两边的 CI 集成小节（本文 §7 / mock §7）指向**同一个** workflow 文件
   `.github/workflows/ci.yml` 的实际 job 名，不各自维护一份会漂移的副本；
3. 两边的"不覆盖"小节不重叠——若一边写了"由对方覆盖"，另一边必须真的覆盖了。

---

## 4. 用例设计

### 4.1 case_it_01: math → core 数据流

```
Vec3(2.5, -1.5, 4.0) → BodySpec::initial_transform.translation
Quat::from_euler_ypr(0.5, 0, 0) → BodySpec::initial_transform.rotation_yaw_pitch_roll
```

断言: `core 读回的 translation == math 原始值` (ε=1e-6) / `YPR 数组一致`。

### 4.2 case_it_02: core → ffi 数据流

```
RuntimeDescriptor → GvpeRuntime::with_descriptor
gvpe_ffi_body_get_transform(0) → GvpeTransform
比对金标准 SingleBodyGoldenValues.transform_ffi
```

### 4.3 case_it_03: ffi 错误码透传

```
step(1/60) → 0
body_count → 1
get_transform(99) → Err(4)  // BodyOutOfBounds
step(NaN) → 7  // Unknown
```

### 4.4 case_it_04: 50 body 随机 fixture 数值不变量

```
IntegrationFixture::random_50() → 50 body
50 次 step 全部成功
50 body translation/rotation 全部 finite
```

### 4.5 case_it_05: byte layout 一致性

```
assert_eq!(size_of::<GvpeTransform>(), 28)  // 3+4 f32, 4-byte align, no padding
assert_eq!(align_of::<GvpeTransform>(), 4)
assert_eq!(rotation 字段偏移, 12)
非零 YPR → get_transform 读回的 rotation[4] 字节序 == (x, y, z, w)
```

### 4.6 case_it_06: 端到端 round-trip

```
5 body descriptor → 10 次 step → 5 body get_transform 全部有限 + translation == 期望
body_count 守恒
```

### 4.7 case_it_07: golden values 自洽性

```
SingleBodyGoldenValues 内 5 元组互相一致(transform_ffi.translation == translation_math.x 等)
```

### 4.8 case_it_08: random fixture 跨调用确定性

```
random_50() 调用两次 → body[0] translation.x 一致 + YPR 一致
```

### 4.9 case_it_09: step 推进后 body_count 守恒

```
10 body → 1000 次 step → body_count 仍 = 10 (v0.9 skeleton step 不增删 body)
```

### 4.10 第 2 阶段: 物理 crate 集成 (case_it_10 ~ case_it_27)

全部用例在 `tests/physics_crate.rs`,统一走 `physics_fixture` (spec) →
`physics_scenario` (运行时) → `invariant` (断言) 三段式。
断言对象是**解析闭式解 / 解析参考值**,不是"上一次跑出来的数字"。

#### 4.10.1 `gvpe-dynamics` — 自由落体 (case_it_10 ~ 15)

半隐式 Euler 闭式解（推导见 `physics_fixture::analytic_free_fall_drop`）:

```
v_k   = k · g · dt
y_n   = y_0 + g · dt² · n(n+1) / 2
```

前提:线 / 角阻尼均为 0（fixture 默认),使上式成立。

| 用例 | 场景 | 断言 |
| ---- | ---- | ---- |
| case_it_10 | 3 body / 60 步 / dt=1/60 | 各 body `y == y_0 + drop`,X/Z 恒 0 |
| case_it_11 | 质量 0.5 / 1 / 2 / 10 各跑一遍 | 位移与质量无关（`F = m·g → a = g`) |
| case_it_12 | 3 body 间距 2.0 | 相对间距在 60 步后保持 2.0（ε=1e-4) |
| case_it_13 | 1 body 采样 11 个时刻 | 速率单调不减;`|v_1| == g·dt`、`|v_10| == 10·g·dt`、方向恒 -Y |
| case_it_14 | dt = 0 / -0.01 / NaN | 三者均返 `DynamicsError::InvalidTimeStep`;body 状态未被改动 |
| case_it_15 | 4 body | `island_count == body_count == 4`（v0.3 MVP 每 body 自成一 island) |

#### 4.10.2 `gvpe-collision` — 球-球接触 (case_it_16 ~ 22)

| 用例 | 场景 | 断言 |
| ---- | ---- | ---- |
| case_it_16 | r=1,心距 1.5 | `broad_phase` 产出 `(0, 1)` |
| case_it_17 | 心距 5.0 / 相切 2.0 | 分离时无对;相切时 AABB 闭区间判定仍重叠 |
| case_it_18 | r=1,心距 5.0 | `gjk` 返 `Separated{distance: 3.0}`、法向单位长度且沿 +X |
| case_it_19 | 心距 0.5 / 1.0 / 1.5 | 三者均返 `Intersect` |
| case_it_20 | 心距 1.5 / 1.0 | `epa` 穿透深度 == 解析值 `r_a + r_b - d` = 0.5 / 1.0（ε=0.15),法向单位长度 |
| case_it_21 | 心距 1.5 | 流形单点;法向单位长度;穿透深度 `>= 0`;各分量 finite |
| case_it_22 | r=1,心距 1.5 | 接触点 `|contact - center_a| == r_a`(ε=0.2),沿法向分量为正 |

#### 4.10.3 `gvpe-solver` — 迭代收敛 (case_it_23 ~ 27)

残差定义:单个法向行 `r = |J·v + bias|`,用 `gvpe_solver::j_dot_v` 在当前 body 速度上求值。
`bias = -beta · penetration / dt < 0`（`penetration > 0` 是前提,否则
`Solver::sync_friction_bounds` 的 `[normal, t1, t2]` 三元组启发式会跳过该接触组)。

驱动方式:把 `SolverConfig::iterations` 设为 1,反复调 `Solver::solve`,每调一次记一个残差
—— 等价于把求解器的 N 次内部 sweep 拆成可观测的单步,但走的是**真实 `Solver`**
（含 warm-start / 摩擦 box 同步 / 积分 / sleep tick),不是 IT 复刻的 SI 循环。

| 用例 | 场景 | 断言 |
| ---- | ---- | ---- |
| case_it_23 | 3 body 垂直堆叠 = 2 接触 = 6 行 | 残差序列单调不增;首项 == 1.2;末项 `< 首项 / 2` |
| case_it_24 | 2 body,手动设相反初速 | 求解前法向相对速度 `< 0`(靠近),求解后 `>= 0`(分离) |
| case_it_25 | 3 body 堆叠,连解 8 次 | 各接触法向冲量 `lambda >= 0`（单边约束 `lower = 0`)且 finite |
| case_it_26 | 2 body | 摩擦行边界从 `(0, 0)` 被同步为 `±mu·\|lambda_n\|`;摩擦冲量落在锥内 |
| case_it_27 | 3 body 堆叠,连解 20 次 | 全部 body 未转入 `Sleeping`（场景关 sleep 门控);位置 / 速度 finite |

> **sleep 门控说明**: `Solver::solve` 末会 tick sleep,默认 10 帧低速即转 `Sleeping`
> 并清零速度。残差收敛期间 body 速度趋近 0,若不关门控,`Solver::integrate` 会提前跳过
> body 并污染残差轨迹。故 `SolverConvergenceScenario` 把
> `SleepConfig::frames_below_to_sleep` 设为 `u32::MAX`,case_it_27 专门锚定该配置生效。

---

## 5. 跑测流程

### 5.1 命令行

```bash
cargo test -p gvpe-it
```

### 5.2 PowerShell 包装

```powershell
pwsh ./crates/gvpe-it/scripts/run_it_tests.ps1
pwsh ./crates/gvpe-it/scripts/run_it_tests.ps1 -NoBuild
pwsh ./crates/gvpe-it/scripts/run_it_tests.ps1 -AllFeatures
```

脚本行为同 `run_mock_tests.ps1`（`cmd.exe /c` 包装 + `--no-fail-fast` 在 `--` 前 + 退出码透传）。

### 5.3 退出码语义

- `0`: 全部 PASS。
- 非 0: 至少 1 个用例 FAIL/ERROR。详见 `build_gvpe_it.log`。

---

## 6. 已知缺口 (Known Gaps)

| 缺口项 | 状态 | 后续动作 |
| ------ | ---- | -------- |
| 物理量断言只覆盖 3 个 crate、3 类场景 | ⏳ 部分关闭（2026-10-02） | 第 2 阶段已覆盖 `dynamics` 自由落体 / `collision` 球对 / `solver` 堆叠;旋转自由度、Box / Capsule 形状、多 island 跨体约束仍未覆盖 |
| 物理量断言**未接回 FFI 路径** | ⏳ 待 T10 / T11 | `gvpe-ffi` 的 `step` 仍是 v0.9 计数器;`RuntimeInner` 接入 `gvpe-dynamics` 后,把 case_it_10 ~ 15 的位置断言改走 `gvpe_ffi_body_get_transform` 读回 |
| 跨 crate 错误码全矩阵回归 (7 码) | ✅ 由 `gvpe-mock` 覆盖 | 本工程仅做最小透传验证 (case_it_03) |
| C 端 native 跨语言集成 | ⏳ N/A | `gvpe-unity` / `gvpe-unreal` / `gvpe-godot` binding crate 范围 |
| 并发 / 线程安全 | ⏳ 待补 | v0.9 skeleton 不内置锁,留 v0.10+ |
| 动量守恒 / 能量有界 | ⏳ 待补 | 第 2 阶段只锚定单体重力解析解;多体相互作用（碰撞 → 求解 → 积分整链）需 `gvpe-runtime` 串起来后才可测 |

---

## 7. CI 集成

已落地 —— `.github/workflows/ci.yml` 的 `it-tests` job(2026-10-02,替代本节早前的
"建议"草案)。该 job 与 `gvpe-mock` 同跑,与 `pr-checks` 的全量
`cargo test --workspace` 分离,失败时能直接定位到 IT / mock 层。

```yaml
# .github/workflows/ci.yml（实际内容节选）
it-tests:
  name: Integration Tests (gvpe-it + gvpe-mock)
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - name: Install Rust toolchain
      uses: dtolnay/rust-toolchain@stable
    - name: Cache cargo registry
      uses: Swatinem/rust-cache@v2
    - name: Cross-crate integration tests
      run: cargo test -p gvpe-it -p gvpe-mock --all-features
```

要点:

- `gvpe-mock` 与 `gvpe-it` 均以 `features = ["mock"]` 依赖 `gvpe-ffi`
  （见各自 `Cargo.toml`),故该命令**无需**额外 `--features gvpe-ffi/mock`。
- 该 job 无 `if:` 门控,每次 push / PR 到 `main` 或 `dev` 都跑。
- `full-ci` / `cross-platform` 两个重检查 job 由 `if: github.ref == 'refs/heads/main'
  || github.ref == 'refs/heads/dev'` 门控（集成分支名为 `dev`）。

---

## 8. 修订历史

| 版本 | 日期       | 修订人                                      | 审批                                    | 摘要                                              |
| ---- | ---------- | ------------------------------------------- | --------------------------------------- | ------------------------------------------------- |
| v0.1 | 2026-09-01 | Ulysses                                     | 架构师（Mavis 接手 agent per DEC-008）  | 初版: 跨 crate 数据流 / byte layout / 9 个集成用例 (case_it_01~09) + PowerShell 跑测脚本 + 设计书 |
| v0.2 | 2026-10-02 | Ulysses                                     | 架构师（Mavis 接手 agent per DEC-008）  | 第 2 阶段物理 IT (T7): 新增 `physics_fixture` / `physics_scenario` 两模块 + `tests/physics_crate.rs` 18 个用例 (case_it_10~27),覆盖 `gvpe-dynamics` 自由落体 / `gvpe-collision` 球对 / `gvpe-solver` 堆叠收敛;§3.3 新增 IT↔MOCK 联动维护规范 (T6);§7 CI 段由"建议"改为已落地的 `it-tests` job |
