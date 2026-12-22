# 典型游戏场景库（Typical Game Scenarios）

> **用途**：与集成方对齐的"GVPE 必跑"真实游戏场景库；用于功能 / 场景 / 性能 / 集成测试。
> **对应工作流步骤**：`28_workflow.md` §10.8 步 79（シナリオ試験）、§10.9 步 93（業務シナリオ試験）、`31_pilot_integration_agreement.md`、`32_system_test_spec_template.md`。
> **关联**：`GVPE-DOC-14`（性能预算）、`GVPE-DOC-15`（测试策略）。

## 0. 元数据

| 字段 | 取值 |
|---|---|
| 库版本 | v0.1 |
| 适用阶段 | MVP / 集成测试 / 性能基线 |
| 适用集成方 | Unity / Unreal / Godot / 自研 |
| 关联设计文档 | `GVPE-DOC-14`, `GVPE-DOC-15` |

## 1. 场景分级

| 等级 | 含义 | 测试必跑 |
|---|---|---|
| **L1 核心** | 任何 MVP release 必跑 | ✅ |
| **L2 推荐** | 性能 / 集成测试必跑 | ✅ |
| **L3 扩展** | 集成方可选 / 专项测试 | 选跑 |

## 2. L1 核心场景

### 2.1 Single Sphere Drop（单球下落）

- **描述**：1 个 sphere 从 10m 高度静止释放，受重力下落至地面。
- **数量**：1 body。
- **期望**：落到地面静止；sleeping 触发。
- **性能目标**：1000 Hz trivial（不在性能基线）。
- **关联**：`R-FR-002` 求解器 MVP 范围。

### 2.2 Box Stack（箱子堆叠）

- **描述**：10 个 box 垂直堆叠（每层 1 个 box），最低层静止。
- **数量**：10 body。
- **期望**：稳定 5 秒无滑动 / 穿透。
- **性能目标**：≥ 60 Hz（中端 PC）。
- **关联**：`R-FR-002`, `R-PERF-001`。

### 2.3 Sphere Pile（球堆）

- **描述**：500 个 sphere 随机位置落入容器，形成堆。
- **数量**：500 body。
- **期望**：稳定 3 秒；broad phase 有效剪枝。
- **性能目标**：≥ 60 Hz（中端 PC），≥ 30 Hz（低端 PC）。
- **关联**：`R-PERF-001`。

### 2.4 Jointed Pendulum（关节摆）

- **描述**：2 段 box 用 hinge joint 连接，从水平位置释放。
- **数量**：3 body（2 段 + 锚）。
- **期望**：摆动符合单摆物理；最终静止。
- **关联**：`R-FR-002` 关节。

### 2.5 Sleeping Validation（睡眠验证）

- **描述**：1000 个 sphere 静止 5 秒，验证 sleeping 触发后 step 耗时下降。
- **数量**：1000 body。
- **期望**：前 1 秒正常求解；1 秒后 sleeping；step 耗时下降 80%+。
- **关联**：`R-FR-002` sleeping，`QA-I-03`。

## 3. L2 推荐场景

### 3.1 Tower of Pisa（比萨斜塔）

- **描述**：20 层 box 堆叠，每层偏移 5%，形成斜塔。
- **数量**：20 body。
- **期望**：稳定（与现实一致）。
- **挑战**：接触流形稳定性。
- **关联**：`QA-I-02` 接触流形。

### 3.2 Bullet Through Wall（子弹穿薄板）

- **描述**：高速 sphere 撞向薄 box，验证 CCD 触发。
- **数量**：2 body。
- **期望**：CCD 触发，碰撞检测到，无穿透。
- **关联**：`D-18` CCD，`QA-I-04`。

### 3.3 Rope Bridge（绳桥）

- **描述**：100 段 rope 模拟绳桥，重物放中间。
- **数量**：100+ body。
- **期望**：绳子下垂符合物理；性能可接受。
- **关联**：`D-19` XPBD 软体（Gen 2）。

### 3.4 Character Ragdoll（角色布娃娃）

- **描述**：人形布娃娃 ~15 段关节，跌落。
- **数量**：15 body + ~14 joint。
- **期望**：关节不脱开；布娃娃跌落自然。
- **关联**：`R-FR-002` 关节。

### 3.5 Newton Cradle（牛顿摆）

- **描述**：5 个 sphere 排列成牛顿摆，1 个拉起释放。
- **数量**：5 body。
- **期望**：动量守恒（近似），左右交替摆动。
- **关联**：求解器正确性。

### 3.6 Domino Chain（多米诺）

- **描述**：100 个 box 等距排列，1 个推倒触发链式。
- **数量**：100 body。
- **期望**：链式倒伏；性能稳定。
- **挑战**：长时间仿真稳定性。

### 3.7 Stress Test 10K Bodies（1 万 body 压力）

- **描述**：10000 个 sphere 紧密堆叠。
- **数量**：10000 body。
- **期望**：不 OOM，broad phase 剪枝有效。
- **性能目标**：≥ 30 Hz（高端 PC）。
- **关联**：`QA-P-01` MVP 性能基线。

### 3.8 Mass Range Test（质量范围）

- **描述**：1 个极重 body（1e6 kg）+ 1 个极轻 body（1e-3 kg）相邻。
- **数量**：2 body。
- **期望**：数值稳定，无 NaN。
- **关联**：`QA-I-02` 数值稳定性。

## 4. L3 扩展场景

### 4.1 Destruction（破坏）

- **描述**：1 个 box 网格在冲击下碎成 ~50 个 fragment。
- **关联**：post-MVP（XPBD + 复杂形状）。

### 4.2 Soft Body Deformation（软体形变）

- **描述**：软体球落地形变恢复。
- **关联**：`D-19` XPBD 软体（Gen 2）。

### 4.3 Vehicle（载具）

- **描述**：4 轮车 + 悬挂关节。
- **关联**：raycast vehicle（post-MVP）。

### 4.4 Cloth Simulation（布料）

- **描述**：布料飘动。
- **关联**：`D-19` XPBD cloth。

### 4.5 Conveyor Belt（传送带）

- **描述**：摩擦驱动的运动平台。
- **关联**：friction model 边界。

## 5. 性能数字基线

> 与 `GVPE-DOC-14` 对齐；具体数字由集成方机器规格决定。

| 场景 | 中端 PC | 高端 PC | 备注 |
|---|---|---|---|
| Box stack 10 | 60 Hz | 60 Hz | L1 |
| Sphere pile 500 | 60 Hz | 120 Hz | L1 |
| 关节布娃娃 15 | 60 Hz | 120 Hz | L2 |
| 1 万 body 压力 | 30 Hz | 60 Hz | L2 |
| 100 万 body 极端 | N/A | 10 Hz | L3，stretch goal |

## 6. 集成方场景对齐流程

1. GVPE 提供 L1 场景库作为必跑；
2. 集成方基于自己的游戏项目添加 L2 / L3 场景；
3. 集成方签字确认场景 + 性能目标（`31_pilot_integration_agreement.md` §3）；
4. 双方共同维护场景库，集成方特化场景脱敏后进入公开版。

## 7. 关联

- `28_workflow.md` §10.8 步 79
- `31_pilot_integration_agreement.md` §1.1
- `32_system_test_spec_template.md` §3
- `34_uat_plan_template.md` §3
- `GVPE-DOC-14`（性能预算）
- `GVPE-DOC-15`（测试策略）

## 8. 审批

| 角色 | 姓名 | 签字 | 日期 |
|---|---|---|---|
| 编写 | — | | |
| 评审 | | | |
| 批准 | | | |

## 9. L1 场景锚点实测表(2026-12-21 追加)

> **用途**:本节把 §2 的 L1 五场景逐条对应到**仓库里真实存在的可执行锚点**
> (测试函数 / 示例二进制),并标出**哪些还没被覆盖、为什么**。
> §2 的原文**一字未改** —— 本节是**追加**的实测台账,不改写已提交的章节。
>
> **实测口径**:在 `dev` @ `99a97db`(Windows / MSVC / rustc 1.98.1)上,
> 逐一检索仓库内的测试函数名与示例二进制,再实跑其中两组 determinism 锚点
> (见 `39_release_checklist.md` §1.6 的实测记录)。凡标「实测」的锚点,
> 均附实跑的通过/失败计数。

### 9.1 先澄清两个 ✅ 的语义

本文件里有**两处** ✅,含义完全不同,**不可混用**:

| 位置 | 语义 | 现状 |
|---|---|---|
| §1 场景分级表的「测试必跑」列 | **必跑性** —— 「这个场景属于必跑范围」 | 已有标记(L1 / L2 = ✅) |
| §2 各场景内的状态 | **执行结果** —— 「这个场景已经跑过并通过」 | **一个都没有** |

§2 的每个场景只有「描述 / 数量 / 期望 / 性能目标 / 关联」五个字段,
**没有执行状态字段**,因此「`33` L1 全部 ✅」这条清单项在文档层面
**无法判定** —— 它缺的不是勾选,是**状态列本身**。

### 9.2 逐场景锚点对照

| L1 场景 | 仓库内的可执行锚点 | 覆盖到哪一步 | 判定 |
|---|---|---|---|
| §2.1 Single Sphere Drop<br>(1 body,落到地面静止,sleeping 触发) | `gvpe-it/tests/physics_crate.rs::case_it_10_multi_body_free_fall_matches_analytic`(多体自由落体 vs 闭式解)、`case_it_11_free_fall_independent_of_mass`、`case_it_12_free_fall_preserves_relative_spacing`、`case_it_13_free_fall_speed_increases_monotonically`、`case_it_14_free_fall_rejects_invalid_dt`;`gvpe-it/src/physics_fixture.rs::analytic_free_fall_drop`(闭式解基准);`examples/rust/src/bin/free_fall.rs`(半隐式 Euler 闭式解) | 覆盖「自由落体的位置 / 速度」;**未覆盖**「落到地面静止」与「sleeping 触发」 | ⚠️ **部分有锚点** |
| §2.2 Box Stack 10<br>(10 box 垂直堆叠,稳定 5 秒无滑动/穿透) | `gvpe-runtime/tests/golden_island_fanout.rs` 的**岛 A**:静态地面 + **两层**堆叠方块(顶层从 0.2 m 空隙落下),含入睡断言 | 覆盖「堆叠 + 入睡」,**规模是 2 层而非 10 box**;「稳定 5 秒无滑动/穿透」无断言 | ❌ **规模不符** |
| §2.3 Sphere Pile 500<br>(500 sphere 随机落入容器成堆,稳定 3 秒) | `gvpe-it/tests/cross_crate.rs::case_it_04_random_50_body_invariants`、`case_it_08_random_50_deterministic_across_calls`(均 **50** body);`gvpe-it/tests/physics_crate.rs::case_it_16_broad_phase_detects_overlapping_spheres` / `case_it_17_broad_phase_ignores_separated_spheres`;`examples/rust/src/bin/broad_phase.rs`(3 个 AABB) | 覆盖「随机多体的不变量 + broad phase 剪枝」,**规模是 50 而非 500**;「成堆后稳定 3 秒」无断言 | ❌ **规模不符** |
| §2.4 Jointed Pendulum<br>(**2 段 box 用 hinge joint** 连接,从水平位置释放) | —— | **无锚点,且当前不可实现**:`gvpe-constraint` 的 `JointKind` 只有 `Point` / `Distance` / `Fixed` 三个变体,**`Hinge` 尚未实现**(`gvpe-constraint` 的 `KNOWN_GAPS` #3.1 明列「`Hinge` / `Slider` / 限位行 / 破坏性留 v0.12」) | ❌ **能力缺口**(不是缺测试,是缺功能) |
| §2.5 Sleeping Validation 1000<br>(1000 sphere 静止 5 秒,验证 step 耗时下降 80%+) | `gvpe-solver/src/tests.rs::sleep_transitions_after_n_frames`、`sleep_counter_resets_when_velocity_exceeds_threshold`、`static_body_never_sleeps`、`wake_up_sleeping_body`、`sleep_state_machine_is_deterministic`;`gvpe-runtime/src/tests.rs::sleeping_body_has_exactly_zero_jitter`、`force_does_not_accumulate_while_sleeping` | 只有**单元级**的 sleeping 状态机断言;**「1000 body」「耗时下降 80%+」两项均无任何测试** | ❌ **无锚点** |

### 9.3 顺带查出的一条:§5 性能基线表无实测来源

§5「性能数字基线」给出的数字(Box stack 10 → 60 Hz、Sphere pile 500 → 60/120 Hz 等)
**没有任何实测来源** —— 且工作区内**没有任何 crate 声明 `[[bench]]`**,
`cargo bench` 无被测对象(见 `39_release_checklist.md` §1.2 的实测记录)。
⇒ 这些数字目前只能当作**集成方的目标值**,不能当作 GVPE 自己的**实测值**;
集成方签字时须知道这一区别。

### 9.4 补齐这些缺口需要什么(给后续批次用)

按「缺口类型」分三类,处置路径完全不同 —— **不要混作一谈**:

| 类型 | 涉及场景 | 补齐所需 | 难度 |
|---|---|---|---|
| **功能未落地** | §2.4 Jointed Pendulum | 先在 `gvpe-constraint` 实现 `Hinge`(1 条角度行 + 限位行),再写场景测试 | 高 —— `JointRow` 数据表示需按 `GVPE-DOC-18` §18.1 扩展 |
| **规模未达标** | §2.2 Box Stack 10 / §2.3 Sphere Pile 500 | **只需加测试**,不改产品代码:把既有 `gvpe-runtime` / `gvpe-it` 的多体场景放大到 10 / 500 body 规模并加稳定性断言 | 低 —— 但需先确认 500 body 的**性能**是否达标(与 §9.3 同一个问题) |
| **指标未实现** | §2.5 Sleeping Validation | 需**基准设施**:先落 `[[bench]]`(或等价的计时 harness),才能断言「耗时下降 80%+」 | 中 —— 与 §1.2 的 `cargo bench` 空门禁是同一件事,建议**合并成一个专项** |

### 9.5 与其它文档的关系

- `39_release_checklist.md` §1.6 —— 本节是那条清单项「`33` L1 全部 ✅」的**证据来源**;
- `BUILD_VERIFICATION.md` §6.5.4 —— 本节结论在总台账中的位置;
- `gvpe-constraint` 的 `KNOWN_GAPS` #3.1 —— §2.4 能力缺口的登记处;
- `28_workflow.md` 步 79(シナリオ試験,标「⚠️ 待补:需与集成方对齐典型场景」)——
  本节把「对齐」的第一步(把 L1 场景变成可执行锚点)做了,**与集成方签字对齐**仍待办。

### 9.6 L1 场景锚点补齐记录(2026-12-21 追加)

> §9.2 的表记的是**补齐前**的状态。本节记的是**补齐后**的状态 ——
> §9.2 原文不改写,两份对照着读。
>
> **本节新增的产物**:
>
> - `crates/gvpe-runtime/tests/l1_scenarios.rs` —— L1 场景的可执行锚点
>   (3 条通过 + 2 条 `#[ignore]`);
> - `crates/gvpe-runtime/benches/step_throughput.rs` + `gvpe-runtime/Cargo.toml`
>   的 `[[bench]]` —— 帧步进吞吐基准(`harness = false`,**不引入任何新依赖**)。

#### 9.6.1 逐场景:补齐前 → 补齐后

| L1 场景 | §9.2 记录的状态 | 补齐后的状态 | 锚点 |
|---|---|---|---|
| §2.1 Single Sphere Drop | ⚠️ 部分有锚点 | 不变(本轮未动) | `gvpe-it` 的 `case_it_10..14` |
| §2.2 Box Stack 10 | ❌ 规模不符(2 层) | ✅ **达标** | `l1_box_stack_10_is_stable_for_five_seconds` |
| §2.3 Sphere Pile 500 | ❌ 规模不符(50 body) | ⚠️ **兑现一半**:剪枝 ✅ / 数值健康 ✅ / **「稳定 3 秒」❌** | `l1_sphere_pile_500_prunes_and_stays_healthy`(+ `#[ignore]` 的 `..._is_stable_for_three_seconds`) |
| §2.4 Jointed Pendulum | ❌ 能力缺口(`Hinge` 未实现) | **不变**(本轮未动) | —— |
| §2.5 Sleeping Validation 1000 | ❌ 无锚点 | ⚠️ **部分兑现**:确定性部分有锚点,**「耗时下降 80%+」实测不成立** | 基准 `sleeping_step_cost` + §9.6.3 |

#### 9.6.2 §2.2 Box Stack 10:实测读数

`l1_box_stack_10_is_stable_for_five_seconds` —— 10 层堆叠、600 帧 @ `dt = 1/120`
(= 5 秒)、配置与既有 `gvpe-runtime` 的 4 盒堆叠测试**完全相同**
(`substeps = 8` / `iterations = 16`),只把规模从 4 层扩到 10 层:

| 量 | 实测 | 理论 | 判据 |
|---|---|---|---|
| 静止高度误差 | `-8.2e-5`(底层)→ `-4.52e-4`(顶层) | `0` | 每层 `< 1e-3` |
| 水平漂移 | `0` | `0` | `< 1e-6` |
| 入睡 | **10/10 层 `Sleeping`** | 全部 | 逐层 `== Sleeping` |
| 竖直速度 | `0` | `0` | 逐位 |

误差**随层数单调增长**是顺序冲量求解器的典型形态(信息逐层向上传递),
顶层 0.45 mm ⇒ **§2.2 的「稳定 5 秒无滑动 / 穿透」达标**。

#### 9.6.3 §2.5 Sleeping Validation:「耗时下降 80%+」实测不成立

**机制**:睡眠只跳过**积分** —— `gvpe-solver` 的 `Solver::integrate` 整段跳过
`Sleeping` 的体。**宽相 / 窄相 / 建行 / 求解全部照常执行**
(`World::substep` 的管线对所有体一视同仁,没有任何按睡眠状态过滤的环节)。

**实测**(release profile,本机 i7-13700F 单线程,500 body,同一个世界前后对比):

| 阶段 | 入睡体数 | 单帧耗时 min / median / mean | Hz(median) |
|---|---|---|---|
| 醒着 | 66 / 500 | 11.016 / 19.524 / 28.029 ms | 51.2 |
| 入睡后 | 96 / 500 | 11.008 / 20.347 / 27.467 ms | 49.1 |

⇒ **min 读数几乎不变**(11.016 → 11.008 ms,−0.1%);**median 反而升 4.2%**
(19.524 → 20.347 ms)。而 §2.5 的期望是「**下降 80%+**」⇒ **差距不是几个百分点,
是方向都反了**。

**为什么连降都没降**:睡眠只跳过**积分** —— `gvpe-solver` 的 `Solver::integrate`
整段跳过 `Sleeping` 的体。**宽相 / 窄相 / 建行 / 求解全部照常执行**
(`World::substep` 的管线对所有体一视同仁,没有任何按睡眠状态过滤的环节)。
省下的那点积分成本,又被「球堆得更密 ⇒ 接触更多 ⇒ 更慢」整个吃掉 ——
这正是 median 反而上升的原因。

⇒ 要让这条期望成立,需要的是**按睡眠状态过滤掉体**(宽相不参与、窄相不参与、
不建行、不入岛),那是**架构级改动**,不是调参能解决的。

#### 9.6.4 §5 性能基线表 vs 实测

**基准**:`cargo +1.98.1 bench -p gvpe-runtime --bench step_throughput --locked`
(release profile、单线程、本机 = 13th Gen Intel Core i7-13700F / 16 核 24 线程 /
31.8 GB RAM / Windows 11 专业版)。

> **读数口径的重要限定**:本批实测期间**本机同时有另一个项目的 cargo 构建在跑**
> (实测可见 `E:\ClaudeTemp\cargo-argfile.*` 的 rustc 进程与多个 `cargo test` /
> `cargo check` 进程)。同一构建**连续两次**跑 `sphere_pile_500`,读数相差
> **1.5 倍**(20.702 ms vs 31.412 ms,同一几何、同一构建)—— 差异来自机器上的其它负载,**不是代码**。
> ⇒ 上表的读数是**受干扰环境下的读数**,`min` 一列相对更可信;
> 要取干净的基线,须在**独占机器**上重跑。

| 场景 | §5 文档目标(中端 PC) | §5 文档目标(高端 PC) | 实测 median | 实测 min | 实测 Hz(median) |
|---|---|---|---|---|---|
| Box stack 10 | 60 Hz | 60 Hz | 0.263 ms | 0.145 ms | **3800.8** |
| Sphere pile 500 | 60 Hz | 120 Hz | 19.089 ms | 12.115 ms | **52.4** |
| Sphere pile 1000(参照) | — | — | 43.520 ms | 28.383 ms | **23.0** |

**怎么读这张表**(别把它读成「达标 / 不达标」):

- **「中端 PC / 高端 PC」在仓库里没有定义** —— 没有 CPU 型号、没有内存、
  没有「什么档次算中端」的判据。因此「60 Hz 对应中端 PC」这个目标**无法判定**,
  因为**没有可对照的基准机**。上表给的是**读数与差距**,不是裁决。
- 在一台 i7-13700F 上,Sphere pile 500 实测 **52.4 Hz**:比 60 Hz 低 13%,
  比 30 Hz 高 75%。**换句话说,「中端 PC」若接近本机水平,这条就是达标的**。
- L2 的「1 万 body 压力 → 30 Hz」:本机 **1000 body 只有 23.0 Hz**,
  ⇒ **1 万 body 必然远低于 30 Hz**。这一条**不是「待验证」,而是已知达不到**。

#### 9.6.5 顺带查出的两条真缺陷

| # | 现象 | 根因 | 现状 |
|---|---|---|---|
| A | **两个静态体恰好相接 ⇒ 整帧 `step` 失败**(`Err(StepFailed(DegenerateJacobian))`) | `gvpe-collision` 宽相 AABB 判据**包含式**(相切即算重叠)⇒ 产出候选对 ⇒ 窄相产流形 ⇒ 产接触行;而 `gvpe-solver` 对「两端都静态」**刻意不短路**,`effective_mass = 0` ⇒ 按设计报错 | 已登记 `gvpe-runtime` `KNOWN_GAPS` #11;特征化测试(`#[ignore]`)+ 可用绕法守护测试各一条。**修法三选一需拍板**,本轮未实施 |
| B | **500 body 规模下 `substeps = 1` 数值爆炸** | 单子步下接触求解不足 ⇒ 初始接触把球弹飞 | 实测 415/500 个球沉到地面以下、最大穿透 **20.26 m**、最大速度 **33.3 m/s**;`substeps = 4` 与 `8` 均零穿透、零发散回滚。⇒ **子步数是这个规模下的稳定性下限**,不是调参口味 |

缺陷 A 的**使用面影响**值得单独强调:「地面由两块方砖拼成」「容器由四块板拼成」
「两个静态挡板并排」——这些**完全正常**的场景会让仿真**直接停摆**,
而错误消息「约束 Jacobian 退化」完全没指向真正的成因。
可用绕法:静态体之间**留缝**(实测 0.2 m 间隙 ⇒ 180 帧全正常)。
