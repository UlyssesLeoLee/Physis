# 5D 追踪闭环落地 WBS（Work Breakdown Structure）

> **用途**：把「以 Universal GemArc 5D Design Atlas v10.0 方法论改进 GVPE」这一轮产出的
> **可执行待办**分解为 work package / work item / 子任务，指派到人、估时、挂依赖、挂证据。
>
> **对应工作流步骤**：
> - 132 WBS 管理 → `28_workflow.md` §11.41
> - 131 プロジェクト計画 → §11.1 / `36_project_plan.md` §3
>
> **关联**：`51_wbs_template.md`（本文件遵循其层级/状态/风险/签字约定）；
> `docs/07_traceability/5D_TUNING_REPORT.md`（本 WBS 的全部证据来源）；
> `27_qa_register.md`（既有风险登记，本 WBS 不重复登记风险，只引用其 ID）。

---

## 0. WBS 元数据

| 字段 | 取值 |
|---|---|
| 文档编号 | GVPE-DOC-65 |
| 文档类型 | プロジェクト管理文書（WBS 实例） |
| WBS 编号 | `WBS-001` |
| 关联项目 / Phase | Phase 1 稳态化 —— 5D 追踪闭环落地与质量基线修复 |
| 周期 | 2026-10-24 ~ 2027-01（参考，按 owner 并行；**未做承诺**） |
| 维护人 | Mavis（接手 agent，临时代签） |
| 最后更新 | 2026-12-03（对抗审查修正；见 `docs/07_traceability/5D_TUNING_REPORT.md` §11） |
| 基线 commit | `18038fe`（分支 `tune/5d-traceability`，基于 `dev` @ `7bab166`） |
| 状态汇总 | 已完成 1 个 work package 的初版落地；对抗审查关闭 2 条红测试；其余 6 个待启动 |

## 1. 开工前置决策（D 系列）

> 这三项**不是**待办，是**拍板项**。未拍板前，1.1 / 1.2 / 1.6 的相关 work item 不启动。
> 每项给出推荐 + 备选，由 Ulysses 选。

| ID | 决策 | 选项 | 推荐 | 影响面 |
|---|---|---|---|---|
| D-01 | 新增的**工具层 crate**（`tools/gvpe-trace`）与**因果实验台**（`crates/gvpe-it/src/causal.rs`）是否保留在本分支 | 1. 保留（推荐）<br>2. 只保留缺陷修复，撤掉工具与实验台 | **1** | 选 2 则 1.1.1 简化为「只 cherry-pick 文档与缺陷修复」，1.5 整包作废 |
| D-02 | 3 个**先于本轮存在**的失败测试在哪个车道修 | 1. 并入各自 crate 的 `reg-*` 车道（推荐）<br>2. 本车道另开分支修 | **1** | 选 1 则 1.2 整包移交，本 WBS 只保留 1.2.4 的守护测试要求 + 1.6.1 的对齐动作 |
| D-03 | CI 里**生成物 diff**（追踪矩阵 / 文档索引）是阻断还是告警 | 1. 维持阻断（推荐）<br>2. 降为告警 | **1** | 选 2 则 1.1.2 作废，1.1.4 的「矩阵可能与代码脱节」风险升为 R-05 未缓解 |

**D-03 状态（2026-12-14 追加，不改写上表）**：**尚未获 Ulysses 明确答复** —— 2026-12-14 的
问卷 60 秒超时**自动选中**了「维持阻断（推荐）」，**不作为已拍板**，本 WBS 不据此改状态。
上表「影响面」里关于 1.1.4 的那半句已过时（1.1.4 已 🟢 Done），但「选 2 则 R-05 未缓解」仍成立。
现行事实与建议条文已写入 `28_workflow.md` §11.41 的
「生成物 diff 策略（**草案 · 待 Ulysses 拍板 D-03**）」小节；**1.1.2 因此仍为 ☐ Not Started**。

**D-03 拍板结果（2026-12-14 追加，不改写上表与上一段）**：D-03 选 **1. 维持阻断** —— 由 Mavis
**代行拍板**（依据 2026-09-08 15:19 JST 授权「所有需要 Ulysses 拍板的事都交给 Mavis」）。
上一段「尚未获 Ulysses 明确答复 / 不作为已拍板」记录的是**问卷超时自动选中**那一次，
本条**不是**把它追认为用户答复，而是**独立的一次代拍板**；若 Ulysses 事后改选「降为告警」，
按上表影响面与 `28_workflow.md` §11.41 末尾的回退路径处理，本条随之作废。
定案条文与理由见 `28_workflow.md` §11.41 的「D-03 拍板结果与上一小节转正」小节。

**D-03 追认（2026-12-17 追加，不改写上表与上面两段）**：Ulysses 于 2026-12-17 明确回复
「按照你的推荐即可」，而 D-03 的推荐项即 **1. 维持阻断** —— 本条据此把上一条的
「Mavis **代行**拍板」转为**已获 Ulysses 追认**，D-03 终态 = **维持阻断**，1.1.2 的 🟢 Done 成立。
若 Ulysses 日后改选「降为告警」，仍按上表影响面与 `28_workflow.md` §11.41 末尾的回退路径处理。

**D-02 事实记录（2026-12-16 追加，不改写上表）**：上表把 D-02 记为「推荐 1（并入 `reg-*` 车道）」，
但**实际执行结果与推荐不同**，如实记录如下（Mavis 代拍板记录事实，依据 2026-09-08 15:19 JST 授权）：

- 1.2.1–1.2.3 **是在本车道修的**，不是移交车道：1.2.2 / 1.2.3 经对抗审查确认是**测试侧断言写错**
  （引擎未改）；1.2.1 是 `narrow_phase` 的标准 closest-point 重写（Ericson §5.1）+ CI 回归固化。
- **未出现两份互相冲突的修复**：实测四条车道（`reg-collision` / `reg-solver` / `reg-runtime` /
  `reg-foundation`）的 tip **全部已被 `dev` 包含**（`git branch --contains`），无未合入的车道工作；
  车道时代对 `narrow_phase.rs` / `epa.rs` 的改动（如 `9e2b8c9` 的 EPA 初始多面体播种）在 `dev` 上完好，
  本车道的改动是在其**之上**叠加（`epa.rs` +37/−2、`narrow_phase.rs` 重写），未回退车道结论。
- 上表「影响面」里「选 1 则 1.2 整包移交」因此**未发生**；1.2.4 的守护测试与 1.6.1 的对齐动作照常落地。

**决策理由（各一条）**：
- D-01 选 1：这两个东西是「门禁」与「实验」两个能力的**载体**，撤掉之后本轮就只剩
  一次性清理，方法论并未沉淀；而它们各自有自证（变异测试 13 例 / 因果实验台 5 例）。
- D-02 选 1：三条缺陷分别落在 `gvpe-collision` / `gvpe-constraint` / `gvpe-dynamics`，
  与既有 `reg-collision` / `reg-solver` / `reg-runtime` 车道**同文件**，本车道插手会
  产生两份互相冲突的修复（`dev` 工作树里已有 `reg-collision` 车道的未提交改动）。
- D-03 选 1：这道 diff 是「生成物不可能与代码悄悄脱节」的**唯一**保障；摩擦用本地
  hook 缓解（R-05），而不是拿掉保障。

---

## 2. WBS 层级（与 `51_wbs_template.md` §1 的差异说明）

| 层级 | 模板定义 | 本 WBS | 说明 |
|---|---|---|---|
| L1 | 项目 / Phase | Phase 1 稳态化 | — |
| L2 | crate（work package） | **工作流包** | 本阶段的工作是「方法论落地 + 质量基线修复」，不新增 crate；crate 分解仍以 `36_project_plan.md` §3 的 M2/M3/M4 里程碑为准 |
| L3 | 模块 / 任务（work item） | 具体任务 | — |
| L4 | 子任务（可选） | §6 的三条缺陷分解 | — |

> **通用 MVP WBS（按 crate 分解，per `51_wbs_template.md` §3）在本仓仍是空白** ——
> 本仓至今只有模板、没有实例。该缺口登记为 1.6.4。
>
> **不在本 WBS 范围内**：`27_qa_register.md` 里 95 个登记条目中的 89 条 Open /
> 6 条 Deferred（既有 backlog），由 QA 登记册 + GitHub Issue 管理
> （工作流步骤 134/135），本 WBS 只在 §8 引用其 ID。

---

## 3. L1 项目分解

| L1 ID | 名称 | 周期（参考） | Owner | 状态 |
|---|---|---|---|---|
| 1 | Phase 1 稳态化 · 5D 追踪闭环落地与质量基线修复 | 2026-10 ~ 2027-01 | 项目负责人 | 🟡 In Progress |

**关键交付**：追踪闭环门禁常驻 CI 且有变异自证；工作区零 error 级追踪缺陷；
3 条先于本轮存在的物理正确性缺陷闭环；需求层（1D）追踪接通；文档体系统一。

---

## 4. L2 work package 分解

| L1 | L2 ID | 名称 | Owner | 估时 | 实际 | 状态 | 依赖 |
|---|---|---|---|---|---|---|---|
| 1 | 1.1 | 门禁与 CI 收口 | 构建维护者 | 2 周 | | 🟡 In Progress | D-01, D-03 |
| 1 | 1.2 | 物理正确性基线（3 条既有失败） | 各 crate 负责人 | 6 周 | | ☐ Not Started | D-02 |
| 1 | 1.3 | 追踪层级下探（需求 ID / AC 可验证化） | 架构师 | 8.5 周 | | ☐ Not Started | 1.1 |
| 1 | 1.4 | 文档体系统一 | 文档维护者 | 9.5 周 | | ☐ Not Started | 1.1 |
| 1 | 1.5 | 5D 方法论能力补全 | 架构师 | 6.5 周 | | ☐ Not Started | 1.4.1 |
| 1 | 1.6 | 车道合并与治理 | 项目负责人 | 4 周 | | 🟡 In Progress | D-01, D-02 |

**估时口径**：单位 = 周（0.5 周粒度），**参考估计、未做承诺**；各包由不同 owner 并行，
墙钟 ≈ 14~16 周（Phase 1 窗口 T0+6 ~ T0+12 月内可容纳）。

---

## 5. L3 work item 分解

> 每条都带**证据锚点**（取证位置 / 报告章节 / QA ID），避免「待办」变成无法核对的散文。

### 5.1 门禁与 CI 收口（Owner: 构建维护者）

| L2 | L3 ID | 名称 | 估时 | 实际 | 状态 | 依赖 | 证据锚点 |
|---|---|---|---|---|---|---|---|
| 1.1 | 1.1.1 | 把 `tune/5d-traceability` 合入 `dev`（含真实 CI 首跑记录） | 0.5 周 | | 🟢 Done | D-01 | commit `18038fe`。**2026-12-12：合入已完成** —— 实测 `dev` == `tune/5d-traceability` == `4857aad`（`rev-list --left-right --count` = `0 0`），两个工作树均干净；由人执行（丢弃 dev 工作树两份未提交改动 + `merge --ff-only`）。**「真实 CI 首跑记录」仍未做** —— `dev` 领先 `origin/dev` 139 个提交，未 push。**2026-12-14：两半均已闭合** —— 首跑 run 49173299479 暴露的两个缺陷已修复（`9379061`），修复后复跑 run **49294685792** 8 个 job 全绿，本条转 🟢 Done（此前「仍未做 / 未 push」的记录自本条起作废，原文保留） |
| 1.1 | 1.1.2 | 定案生成物 diff 的阻断/告警策略并写进 `28_workflow.md` §11.41 | 0.5 周 | | 🟢 Done | D-03 | 工作流步骤 132。**2026-12-14：已定案** —— D-03 选 **1. 维持阻断**（Mavis 代行拍板，理由与回退路径见 §1 的「D-03 拍板结果」与 `28_workflow.md` §11.41「D-03 拍板结果与上一小节转正」）；§11.41 原草案小节的建议条文转为定案。配套新增 `.cargo/config.toml` 的 `cargo trace-report` / `cargo trace-index`（实测 `ALIAS_REPORT_EXIT=0` / `ALIAS_INDEX_EXIT=0`，重生成后零漂移）；**R-05 为「部分缓解」** —— alias 不自动执行、pre-commit 未安装，CI 阻断仍是最后兜底 |
| 1.1 | 1.1.3 | **把 AC-02 派生清单固化成脚本级回归**（现仅手工验证过，无测试锁住） | 0.5 周 | | 🟢 Done | 1.1.1 | `ci.yml` 的 `SIM_CRATES` 派生片段。**2026-12-14：已落地** —— 新增 `tools/gvpe-trace/tests/ac02_sim_crates.rs`（6 条用例）：派生范围与 `crates/` 磁盘现状一致、历史漏检点 `gvpe-constraint` / `gvpe-runtime` 必须在范围内、清单层不得声明被禁依赖、`ci.yml` 两个 job 的派生/执法锚点仍存在、判定器正向对照。**变异对照实测会红**（详见 `5D_TUNING_REPORT.md` §12.11） |
| 1.1 | 1.1.4 | 确认新增 workspace 成员不影响 `cargo deny` / cross-platform / MSRV 三个 job | 0.5 周 | | 🟢 Done | 1.1.1 | `ci.yml` 三个 job。**2026-12-14：已由真实 CI 实证** —— run **49294685792** 中 `Full CI` 的 `cargo deny check` ✅、`Cross-Platform Build` × 5 ✅、`PR Checks (Core)` 的 `MSRV build check (rustc 1.98.1, 含测试与基准目标)` ✅，新增成员 `tools/gvpe-trace` 在树内且未影响这三个 job（详见 `5D_TUNING_REPORT.md` §12.10） |

### 5.2 物理正确性基线（Owner: 各 crate 负责人）

| L2 | L3 ID | 名称 | 估时 | 实际 | 状态 | 依赖 | 证据锚点 |
|---|---|---|---|---|---|---|---|
| 1.2 | 1.2.1 | GJK 在「点云凸包 × 盒 重叠」上判分离，而 SAT 专路判重叠 —— 两条窄相路径结论相反 | 2 周 | 1 周 | 🟢 Done | D-02 | `crates/gvpe-collision/src/narrow_phase.rs`；§6.1；**2026-12-03 实测机制见 `5D_TUNING_REPORT.md` §11.3**；**2026-12-10 已修（标准 closest-point 重写）见 §12.2** |
| 1.2 | 1.2.2 | 关节 warm-start 冲量**错位一位**（实测 5，期望 4） | 1.5 周 | 0.5 周 | 🟢 Done | D-02 | `crates/gvpe-constraint/tests/constraint_rows_regression.rs`；§6.2。**2026-12-03 对抗审查结论：引擎映射正确，错的是断言本身**（逐行期望 4.0/5.0/6.0）→ 已修，25/25 绿 |
| 1.2 | 1.2.3 | 自由落体线速度偏离闭式解约 **50.5 倍** | 1.5 周 | 0.5 周 | 🟢 Done | D-02 | `crates/gvpe-dynamics/tests/timestepper_regression.rs`；§6.3。**2026-12-03 对抗审查结论：引擎正确，测试漏了 `finalize`**（50.5 = (N+1)/2 是三角数累加的指纹）→ 已修，26/26 绿 |
| 1.2 | 1.2.4 | 三条修完后补齐守护测试：① SAT 与 GJK 结论一致 ② 键→行→lambda 分量对应 ③ N 步闭式解逐位对照 | 1 周 | 0.5 周 | 🟢 Done | 1.2.1, 1.2.2, 1.2.3 | 本报告 §4A。**2026-12-03：②③ 已随两条修正一并落地（断言即守护）；① 仍待 1.2.1**。**2026-12-10：① 随 1.2.1 修复转绿（`sat_convex_hull_box_matches_gjk_epa_on_overlapping_cube_and_box`）；「随机形状对 proptest」仍缺，见 6.1.4**。**2026-12-11：随机形状对 proptest 已补齐（`sat_gjk_differential_proptest.rs`），6.1.4 关闭** |

### 5.3 追踪层级下探（Owner: 架构师 / QA 负责人）

| L2 | L3 ID | 名称 | 估时 | 实际 | 状态 | 依赖 | 证据锚点 |
|---|---|---|---|---|---|---|---|
| 1.3 | 1.3.1 | 需求 ID（`GVPE-FR-*` / `NFR` / `GPH` / `VEC` / `PERF` / `LIC`）代码侧引用覆盖率 2/20 → ≥ 60% | 3 周 | | 🟡 In Progress | — | `docs/00_foundation/01_requirements.md` §6-§7。**2026-12-18 追加：三层基线实测完成 + 判定标准定案，本行转 🟡 In Progress** —— 需求 ID 全集实测 **20 条**（`GVPE-FR-001~008` 8、`GVPE-NFR-001~004` 4、`GVPE-GPH-001~003` 3、`GVPE-VEC-001~002` 2、`GVPE-PERF-001~002` 2、`GVPE-LIC-001` 1）。按三层分别实测：① **需求→设计文档**（`docs/` 现行文档，排除 `archive/` 与 `01_requirements.md` 自身）：**20/20 = 100%**；② **需求→实现代码**（`crates/**` 非测试 `.rs`）：**2/20 = 10%**，与本行原写的「2/20」一致；③ **需求→测试代码**（`crates/**/tests/*.rs` 与 `src/tests.rs`）：**0/20 = 0%**。**更关键的是 ② 的两处命中全部是注释 / 元数据**：`gvpe-ffi/src/lib.rs:93` 与 `gvpe-graph/src/lib.rs:9` 都是 `//!` 文档注释（另有 `cbindgen.toml:4` 与 `gvpe-graph/Cargo.toml:8` 两处非 `.rs` 命中）—— **没有任何一处出现在可执行代码或测试断言里**。**判定标准（Mavis 代拍板）**：覆盖率必须**分三层计、不合并成单一数字**；且「引用」≠「实现」—— 只出现在 `//!` 注释 / `Cargo.toml` / `cbindgen.toml` 里的命中只能算「已标注」。**因此本行原目标「→ ≥ 60%」若按字面执行，等于在源码注释里补 ID 提及造出假覆盖；该口径需修订**（回退路径：若认为「标注即覆盖」才是本仓口径，改标准即可，本节三层实测数字不变）。弱链接另记：`GVPE-GPH-002` 只在 `21_graph_compiler_detailed_design.md:245` 一处、`GVPE-NFR-004` 只在 `26_tech_selection.md:572` 一处。**本行仍 🟡 In Progress**（基线与标准已定，未达原目标、且原目标口径待修订）。详见 `5D_TUNING_REPORT.md` §12.32。**2026-12-19 追加：原目标口径已修订 —— 改为三层分列各自设目标、测试层优先**（Mavis 代拍板；依据 2026-12-19 问卷推荐项，**该问卷为超时自动选中、非用户确认**，用户可随时改）：本行标题的「2/20 → ≥ 60%」**作废**，替换为三条约束 —— ① 覆盖率**按三层分列各自计**，不合并成单一数字；② **测试层为第一优先**（基线 0/20，是唯一同时卡住 1.3.2 与 1.3.5 的一环）；③ **只认可执行断言锚点**：`//!` 文档注释 / `Cargo.toml` / `cbindgen.toml` 里的需求 ID 一律计为「已标注」，**不计入任何一层的分子**（否则在注释里补 ID 就能把数字做上去）。**具体百分比阈值本轮不设** —— 凭空定数会重蹈「≥ 60%」的覆辙；阈值待 1.3.2 的回放 harness 落地、能实测「一条需求被测过」之后再按实测设定。**本行仍 🟡 In Progress。** 详见 `5D_TUNING_REPORT.md` §12.35 |
| 1.3 | 1.3.2 | AC-01 可验证化：落地「同 seed N 体场景两次运行」回放 harness | 2 周 | | ☐ Not Started | 1.3.1 | `docs/00_foundation/01_requirements.md` §9 |
| 1.3 | 1.3.3 | AC-02 覆盖面补记：派生清单已覆盖全部仿真空间 crate | 0.5 周 | | 🟢 Done | 1.1.3 | 本报告 §4.4 第 2 条。**2026-12-14：已实测补记** —— 按 `ci.yml:142-145` 派生逻辑本地复算：workspace `crates/*` 成员 19（4 个未落地）、`crates/` 磁盘 15、派生结果 **14**、磁盘仿真空间 **14**，**漏 0 / 多 0**；未落地的 `gvpe-vector` / `gvpe-compiler` / `gvpe-inference` / `gvpe-3dgs` 恰好全在排除名单内。详见 `5D_TUNING_REPORT.md` §12.13 第 1 条 |
| 1.3 | 1.3.4 | AC-03 / AC-04 处置：AC-03 指向不存在的 `gvpe-compiler` → 改指或显式 Deferred；AC-04 判定逻辑脚本化 | 1 周 | | 🟢 Done | — | `docs/03_cross_cutting/27_qa_register.md` §9。**2026-12-14：调查完成、处置待拍板** —— AC-03 不可验证（`gvpe-compiler` 磁盘上不存在，而 `21_graph_compiler_detailed_design.md:396` 却写 `Requirements satisfied: … AC-03`）；AC-04 当前不触发 High 门槛（`02_physics_ontology.md:92` 记 `ONT-ISS-001` 为 Medium），但 `ONT-ISS-001` 编号跨两份文档撞号，脚本化前须先解决。详见 §12.13 第 2–3 条。**2026-12-14 追加：AC-03 子项已处置** —— Mavis 代拍板：AC-03 显式 **Deferred**（复活条件：`gvpe-compiler` 落地 + `15_testing_strategy.md` §13.5 对照测试通过）；`21_graph_compiler_detailed_design.md` 追加 §21.7 口径更正 —— 实测 `gvpe-compiler` 未落地，且 `gvpe-graph` 的 `GraphError` 无 `BulkStateWriteRejected`、全 crate 无 `write_state_batch`，故原句 `Requirements satisfied: … AC-03, closes ONT-ISS-001` 只能读作设计意图；`01_requirements.md` §9 表下追加同口径注记。**AC-04 仍待** `ONT-ISS-001` 编号撞号解决后才能脚本化 ⇒ 本行保持 🟡 In Progress。详见 `5D_TUNING_REPORT.md` §12.21。**2026-12-16 追加：AC-04 子项已脚本化，本行转 🟢 Done** —— 复核发现所谓「`ONT-ISS-001` 编号撞号」是**记录错误**：全仓 `ONT-ISS-001` 指向**同一个** issue（Graph Node vs Runtime State 写入守卫的落实差距），语义唯一；真正撞号的是**文档号** `GVPE-DOC-21`，且已在 `docs/07_traceability/5D_TUNING_REPORT.md` §4.2 改号修复（`21_shape_basic_design.md` → `64_shape_basic_design.md`）⇒ AC-04 脚本化**无前置阻塞**。新增 `tools/gvpe-trace/tests/ac04_ontology_review.rs`（**10 条用例，实测 10/10 绿**）：① 真实文档当前通过 AC-04；② §Review 登记表与 `**ONT-ISS-XXX**` 详情块的编号集合必须一致；③ 正向对照（High + 未关闭必须判出；Medium + 未关闭、High + 已关闭**不得**判出；严重度大小写不敏感）；④ 术语表 / 正文提及不得被当成登记。详见 `5D_TUNING_REPORT.md` §12.25 |
| 1.3 | 1.3.5 | `gvpe-trace` 扩展需求层规则（T10 需求 ID / T11 AC 覆盖），把追踪门禁从「文档层」下探到「需求层」 | 2 周 | | ☐ Not Started | 1.3.1, 1.3.2 | `tools/gvpe-trace/src/rules.rs`。**2026-12-14 追加：行内写的规则编号已撞号** —— 实测 `model.rs` 的 `Rule::code()` 只到 **T10**，且 **T10 已被 `BrokenMarkdownLink`（相对链接失效）占用**；**T11 目前空闲**。按字面实现会覆盖既有 T10 的语义，实际可用编号是 **T11（需求 ID）/ T12（AC 覆盖）**。另：`rules.rs` 要求每条规则可实证失败，落地时必须同时补变异金丝雀（本行未写）。详见 `5D_TUNING_REPORT.md` §12.19。**2026-12-19 追加：需求层基线已可一条命令复现，但门禁规则仍未落地** —— 新增只读模块 `tools/gvpe-trace/src/req_coverage.rs` 与子命令 `gvpe-trace req-coverage`（与 `known-gaps` 同规格：不产出 `Finding`、不改门禁判定、不改两份生成物）；口径按 §12.35 第 3 条实现，每层命中拆成**代码**与**注释**两桶、**只有代码桶计入分子**，`.toml` 元数据单独成桶且永不计入分子。**首次实测抓到本工具自己造的假覆盖**（实现层一度报 3/20，5 条命中全部来自本模块自己的单测夹具与文档示例），已排除本工具自身 `src/` 并把内联 `#[cfg(test)]` 区域改判为测试层。修正后读数与 §12.32 的更正结论完全吻合：设计 20/20（100%）、实现 **0/20**、测试 **0/20**。**本行仍 ☐ Not Started** —— T11 / T12 门禁规则与其变异金丝雀尚未实现，基线可复现不等于门禁已下探到需求层。详见 `5D_TUNING_REPORT.md` §12.37 |

### 5.4 文档体系统一（Owner: 文档维护者 / 架构师）

| L2 | L3 ID | 名称 | 估时 | 实际 | 状态 | 依赖 | 证据锚点 |
|---|---|---|---|---|---|---|---|
| 1.4 | 1.4.1 | 各设计文档**正文章节编号体系统一**（现 doc 15 用 13.x、doc 17 用 1–14、doc 02 用 1–26、doc 19 用 19.x、doc 26 用 18.x 混用） | 3 周 | | 🟡 In Progress | — | 本报告 §4.3 根因段。**2026-12-16 追加：基线已实测重定，原描述三条不成立** —— 对全部现行文档（`docs/` 递归排除 `archive/`，实测 73 个 `.md`）逐份量 H2 / H3 编号形态：`doc 15 用 13.x` **不成立**（`### 13.x` 对应的 `## 13.` 确实存在，自洽）；`doc 17 用 1–14` **不成立**（H3 前缀 1,2,3,4,5,7,8,10 全在 H2 `0..14` 内）；`doc 02 用 1–26` **不成立**（H2 实测 `0..12`，27 个 H3 全非 `N.M` 形态）；`doc 19 用 19.x` 与 `doc 26 用 18.x` **成立**。真实异构是**两套编号体系并存且层级不一致**：模板章节统一 `## 0..N`；正文章节在 `18`/`19`/`20`/`21` 四份是 `## <文档号>.M`（**H2 层**，与模板章节同级混用），在 `22`/`23`/`24`/`25` 四份是 `### <文档号>.M`（**H3 层**），`26` 同形但用历史号 `### 18.M`。零散形态另计：`37_pr_template.md` / `IT_TEST_DESIGN.md` / `MOCK_TEST_DESIGN.md` / `TRACEABILITY.md` 从 1 起编；`66_faq.md` / `README.md` 完全无编号；`01`/`02`/`03`/`17`/`41`/报告的 H3 混用无编号。**风险面**：`27_qa_register.md` 有 20+ 行 `D-26` 的 `18.x` 锚点，重编号必须同批改引用（T4 是安全网，当前 0 error）。**本轮未改任何编号**，剩余工作量远小于原估 3 周 —— 待拍板的只有「正文章节统一用哪一套」，涉及 9 份文档（18–26）。详见 `5D_TUNING_REPORT.md` §12.27。**2026-12-18 追加：层级统一已执行（首批），本行转 🟡 In Progress** —— 按「保留文档号前缀、只统一层级」执行：`18`/`19`/`20`/`21` 四份的正文章节由 `## <文档号>.M`（H2，与模板章节同级混用）下沉为 `### <文档号>.M`（H3），其下的 `### <文档号>.M.K` 相应下沉为 `#### <文档号>.M.K`；合计 H2→H3 共 26 处、H3→H4 共 7 处。改后 `18`–`26` 九份的正文章节**层级完全一致**（均为 `### <文档号>.M`，挂在 `## 14. 正文` / `## 13. 正文` 之下）。**章节号集合不变**（工具按标题文本取号、与层级无关），故 `gvpe-trace check` 仍 0 error / 33 warning、引用数 117 / 978 不变、T4 无新增。顺带修掉一处**重号缺陷**：`26_tech_selection.md` 原第 449 行 `#### 18.8.2 风险与缓解` 挂在 `### 18.9 日志与追踪（评估）` 之下、与第 426 行 `#### 18.8.2 候选与拒绝` **同号**，已改为 `#### 18.9.2`（全仓仅 `deny.toml` 引用 `18.8.2`，指的是第 426 行那一条，不受影响）。**仍未做**：`26` 的正文章节仍用历史号 `18.x`（与文档 18 撞号 —— 实测显式指向 doc 26 的 `18.x` 引用共 **129 处、跨 24 个文件**，其中 `27_qa_register.md` **51 处**，原估「20+ 行」偏小）；零散形态（从 1 起编 / 完全无编号 / H3 混用无编号）另计。详见 `5D_TUNING_REPORT.md` §12.30。**2026-12-18 追加：doc 26 历史号已改（第二批），`18.x` → `26.x`** —— `26_tech_selection.md` 自身 **53 个标题**（H3 16 + H4 37）与 **61 处 `§18.x` + 3 处裸 `§18`** 全部改为 `26.x`；另 **22 个文件、111 行**的显式指向 doc 26 的引用同批改写（`27_qa_register.md` 32 行、`28_workflow.md` 18 行、`deny.toml` 11 行、`57_coding_standards.md` 7 行、`60_module_dependency_matrix.md` 7 行，其余分散）。改写规则：**只在含 doc 26 标识（`26_tech_selection` / `GVPE-DOC-26` / `D-26` / `26号文書`）的行上改** —— 实测全仓**没有任何一行同时出现 doc 26 与 doc 18 的标识**，故按行改写机械安全。**未动**：`docs/archive/`（另一世代）、`tools/gvpe-trace/src/scan.rs`（3 处单测夹具 + 3 处模块文档 + 1 处注释）、`gvpe-constraint` 的 11 处（全部是 `GVPE-DOC-18` 的 `18.x`，属 doc 18）。**T4 双向安全网实测生效**：改完首跑报 **1 个 missing-section**，定位到本行历史叙述里的三处锚点（改号后失效）；按「追加不改写」不能改历史句子的断言，已把这三处的 `§` 去掉（数字与含义不变），使其不再是活锚点。**唯一需人工判的一处**：`47_kt_plan_template.md:45` 用的是不带 `.md` 的 `26_tech_selection`，已按同一规则改写。**本行仍 🟡 In Progress**（剩零散形态：从 1 起编 / 完全无编号 / H3 混用无编号）。详见 `5D_TUNING_REPORT.md` §12.33 |
| 1.4 | 1.4.2 | `KNOWN_GAPS` 缺口登记**单一真源**（现 8 个 crate 各一张表、3 种异质格式、状态词不统一） | 3 周 | | 🟡 In Progress | — | `crates/gvpe-runtime/src/lib.rs` 等 8 处。**2026-12-14：盘点完成、统一方案待拍板** —— 实测 9 个 crate 有登记（collision / constraint / dynamics / ffi / graph / island / runtime / scheduler / solver）、**6 个没有**（core / it / math / memory / mock / shape，今天无法区分「没缺口」与「没登记」）；格式 **4 种**（A 4 栏带状态 / B 列名异构 / C island 无状态列 / D 列表型）；状态词 **4 种以上**，且 `gvpe-solver` 的「**已修**」落在 `gvpe-collision` 自声明词表之外。**后果：没有任何工具能回答「还剩多少开放缺口」。** 详见 `5D_TUNING_REPORT.md` §12.16。**2026-12-14 追加：盘点已可一条命令复现** —— 新增只读子命令 `cargo run -p gvpe-trace -- known-gaps`（不产出 `Finding`、不改生成物）；**实测状态词是 7 种而非「4 种以上」** —— 开放 / 部分关闭 / 已关闭 / 已修 / **占位** / **明确不做** / **能力已落地 / 接线被上游阻塞**，后三种**根本不是状态**却被放进状态列；条目合计 **65** 条。详见 §12.18。**2026-12-14 追加：方案已定 + 工具校验已落地** —— Mavis 代拍板：单一真源 = 各 crate 自己的 `src/lib.rs` 小节（不抽到 `docs/` 单文件）；规范 4 栏表头（`#` / `缺口` / `状态` / `说明`）；状态词表 = 开放 / 部分关闭 / 已关闭 / 明确不做 —— `已修` / `占位` / `能力已落地` / `接线被上游阻塞` **不是状态**，须移出状态列写进「说明」；无登记的 crate **不补空表**（工具无法区分「没有缺口」与「没登记」，替它写「（无）」等于凭空断言）。`known-gaps` 新增 `audit()` / `render_audit()` 与 7 条单测（lib 测试 31 → 38），仍只读、不产出 `Finding`、不改生成物。**实测 16 条不合规项 / 13 个 crate，只有 `gvpe-collision` 与 `gvpe-runtime` 完全合规**。剩余 = 按清单逐 crate 归一化（内容工作）⇒ 本行保持 🟡 In Progress。详见 `5D_TUNING_REPORT.md` §12.22。**2026-12-16 追加：规范修订 —— 表头规则由「精确 4 栏」放宽为「含 `#` / `缺口` / `状态` 三列必需列，允许附加列」**（Mavis 代拍板）：上一条写的「规范 4 栏表头」会把 `gvpe-ffi`（「现状 / 证据」+「计划」）与 `gvpe-solver`（「实测证据」）的附加列判为不合规，而那些列承载**不可丢的证据与计划**，强行并成 4 栏会丢信息；`gvpe-island` 的路线图表**确实缺「缺口」与「状态」两列**，仍报不合规。工具侧：`CANONICAL_HEADER` / `normalize_header()` 删除，新增 `REQUIRED_COLUMNS`；`HeaderNotCanonical` + `NoStatusColumn` 合并为 `MissingRequiredColumn`；**表形态识别由「表头以 `\| # \|` 开头」改为「以 `\|` 开头且下一行是分隔行」**（否则缺 `#` 列的表会被误判成「非表格形态」，修法指向错的一侧）；`render_audit()` 的细节内嵌原始表头（含 `\|`）改为转义（原先会把审计表自己的单元格撑破）。单测 lib 38 → 40，含**逐列正向对照**（少任何一列都必须判出）。**实测不合规项 16 → 13**（6 无登记 + 3 非表格 + 1 表头缺必需列 + 3 状态词），`gvpe-ffi` / `gvpe-solver` 不再被报；15 crate / 9 有登记 / 65 条不变。**本行仍 🟡 In Progress** —— 规范与工具已修订完，剩下是逐 crate 归一化的内容工作。详见 `5D_TUNING_REPORT.md` §12.26。**2026-12-17 追加：内容归一化首批（2 条改、1 条不猜）** —— §12.26 审计报出的 3 条越界状态词逐条查证据：`gvpe-solver` #2 的 `**已修**` → `**已关闭**`（同文件已写「2026-10-06 已关闭」，括号内容移进「实测证据」列）；`gvpe-constraint` #10 的 `**能力已落地 / 接线被上游阻塞**` → `**部分关闭**`（说明列写明「能力已落地 + 接线随上游拍板冻结」，原措辞移进「说明」列）；`gvpe-constraint` #9 的 `**占位**` **不改** —— 该 feature 是无条件确定性的占位开关，是否需要真开关取决于未来是否引入并行 / 非确定性路径，现有文档给不出判定，按「缺标比错标安全」不猜。**实测不合规项 13 → 11**（1 状态词待拍板 + 6 无登记 + 3 非表格 + 1 表头缺必需列）；15 crate / 9 有登记 / 65 条不变。**本行仍 🟡 In Progress**。详见 `5D_TUNING_REPORT.md` §12.28。**2026-12-18 追加：第二批 —— 3 个 crate 的非表格形态 / 缺列已归一化** —— `gvpe-dynamics`（9 条编号列表 → 规范表，状态全部 `**开放**`）、`gvpe-scheduler`（5 条项目符号 → 规范表，状态全部 `**开放**`）、`gvpe-island`（表头补 `缺口` + `状态` 两列，8 行状态全部 `**开放**`；原 `维度` 列表头改名为 `缺口`，**单元格内容逐字未动**）。状态词全部可从原文直接推出（「未做 / 留 v0.4+ / 待拍板 / v0.10 → v0.11 待补」），**无一条是猜的**。**实测不合规项 11 → 8**。登记条目合计 65 → 62：`dynamics` #7 原有的 3 个子项在列表形态下各算一条，入表后并成 1 行，三条原文都在「说明」列，**信息未丢**。**`gvpe-graph` 未改** —— 其 4 条是「per commit body DDD Review 必查项」，其中 2 条是**有理由的设计选择**（如「节点 / 边 trait 不要求 `bytemuck::Pod`」给了理由），源文本不给状态词，强行入表等于替内容做断言，按「缺标比错标安全」留给 crate 负责人。**本行仍 🟡 In Progress**。详见 `5D_TUNING_REPORT.md` §12.31 |
| 1.4 | 1.4.3 | 归档世代编号撞号治理（13 个编号跨世代重号：T8） | 1.5 周 | | ☐ Not Started | 1.4.1 | `docs/archive/` 13 份 `NN_PRE_*.md` |
| 1.4 | 1.4.4 | T6 孤立文档 20 份逐份定性：该落代码 / 该归档 / 该豁免 | 1.5 周 | | ☐ Not Started | 1.4.2 | `gvpe-trace` T6 报告 |
| 1.4 | 1.4.5 | `docs/06_process/66_faq.md` 纳入编号体系（原 `FAQ.md` 无编号、不进追踪索引） | 0.5 周 | | 🟢 Done | — | **2026-12-14：已完成** —— 无编号的 `FAQ.md` 已 `git mv` 为 `docs/06_process/66_faq.md`（保留文件历史）。编号选择有实测依据：先试 `55_faq.md` → 门禁 **T2 duplicate-doc-id = 1**（与 `04_detailed_design/55_error_code_catalog.md` 撞号）；改用 `66`（现行世代 0–65 已全占用、归档世代无 66）后 **T2 = 0**。同步更新 `43_hypercare_plan_template.md` 与 `5D_TUNING_REPORT.md` §4.5 的路径引用 —— 否则 **T9 broken-doc-path** 会红。详见 `5D_TUNING_REPORT.md` §12.14 |

### 5.5 5D 方法论能力补全（Owner: 架构师 / QA 负责人）

| L2 | L3 ID | 名称 | 估时 | 实际 | 状态 | 依赖 | 证据锚点 |
|---|---|---|---|---|---|---|---|
| 1.5 | 1.5.1 | **维度继承链**（1D→5D 可导航）—— 需先有前端载体才能落地，做 spike 评估可行性 | 2 周 | | ⏸ Deferred | 1.4.1 | 本报告 §8 遗留表 |
| 1.5 | 1.5.2 | 因果实验台扩展：多 body 差异定位、参数批量扫描 | 2 周 | | ☐ Not Started | — | `crates/gvpe-it/src/causal.rs` |
| 1.5 | 1.5.3 | 因果实验台接入 `gvpe-it` 回归套件：参数变更 → 自动出对照报告 | 1.5 周 | | ☐ Not Started | 1.5.2 | `crates/gvpe-it/src/lib.rs` |
| 1.5 | 1.5.4 | 5D 追踪门禁推广到 `examples/` 与 CI 其余 workflow | 1 周 | | ⏸ Deferred | 1.1.1 | `ci.yml` 其余 job。**2026-12-14：调查完成、处置待拍板** —— 仓库只有 **1 个 workflow**（`ci.yml`）4 个 job；5D 门禁在 `pr-checks`（`:107-116`）且该 job **无 `if:`**，push main/dev 与 PR 都会跑 ⇒「push 覆盖」已达成，给 `full-ci` 再加只是重复。`examples/rust` 是**独立 workspace**、CI 已显式跑两个 bin（`:121-124`）；实测 `examples/` 下 **0 处** `GVPE-DOC` / `docs/` / `§` 引用 ⇒ 今天纳入扫描**零收益**；且 `gvpe-trace` 的 `Config::at()` 固定 `code_roots = ["crates"]`、CLI 无覆盖参数，纳入必须**改工具代码**。建议暂不改工具，改为登记触发条件。详见 `5D_TUNING_REPORT.md` §12.17。**2026-12-14 追加：处置已定（Mavis 代拍板）—— 不推广 + 登记触发条件，本行转 ⏸ Deferred**（推广动作本身**未做**，不是「已完成」）。触发条件（任一满足即重新评估并新开 work item）：① `examples/` 下出现第一处 `GVPE-DOC` / `docs/` / `§` 引用；② 仓库新增第二个 workflow，或 `pr-checks` 被加上 `if:` 使 push 不再覆盖；③ `gvpe-trace` 因其它原因必须改 `Config::at()`（届时顺带加 `code_roots` 覆盖参数）。详见 `5D_TUNING_REPORT.md` §12.23 |

### 5.6 车道合并与治理（Owner: 项目负责人 / 文档维护者）

| L2 | L3 ID | 名称 | 估时 | 实际 | 状态 | 依赖 | 证据锚点 |
|---|---|---|---|---|---|---|---|
| 1.6 | 1.6.1 | 与 `reg-collision` / `reg-solver` / `reg-runtime` 三条车道**对齐** 1.2.1–1.2.3（避免两份互相冲突的修复） | 0.5 周 | | 🟢 Done | D-02 | `dev` 工作树里 `reg-collision` 车道的未提交改动。**2026-12-16：对齐盘点完成** —— ① 旧阻塞已消失：`dev` 工作树**干净**，四条车道（collision / solver / runtime / foundation）的 tip **全部已被 `dev` 包含**（`git branch --contains`），无未合入车道工作；② 车道时代对 `narrow_phase.rs` / `epa.rs` 的改动（如 `9e2b8c9` EPA 播种）在 `dev` 上完好，本车道改动是**叠加**而非回退；③ **未发现两份互相冲突的修复**；④ 盘点顺带抓出一条**过期的跨车道记录**：`gvpe-runtime` 的 `KNOWN_GAPS` #9 仍称 GJK 分离距离是坏量，而它引用的 `cross.cross(ab)` 已 0 处命中、`do_line` 已被 `reduce_simplex` 替换，且 `gjk_epa_ci_regressions.rs:174-183` 断言 GJK 分离距离 == 独立暴力真值（绿）—— 已在两处**追加**口径更正（不改写原行）。详见 `5D_TUNING_REPORT.md` §12.24 |
| 1.6 | 1.6.2 | 归档世代 `04_PRE_Traceability_Matrix.md`（PRE 时代的追踪矩阵）的处置决议：改号 / 保留并显式隔离 | 1 周 | | ☐ Not Started | 1.4.3 | `docs/archive/04_PRE_Traceability_Matrix.md` |
| 1.6 | 1.6.3 | 本 WBS 实例登记进 `28_workflow.md` §11.41 与文档索引 | 0.5 周 | | 🟢 Done | — | `28_workflow.md` §11.41 |
| 1.6 | 1.6.4 | **通用 MVP WBS 实例化**（按 crate 分解，per `51_wbs_template.md` §3）—— 本仓至今只有模板 | 2 周 | | ☐ Not Started | 1.6.1 | `docs/06_process/51_wbs_template.md` |

---

## 6. L4 子任务（3 条既有物理缺陷的分解）

### 6.1 GJK 凸包 × 盒 判分离（1.2.1，Owner `gvpe-collision` 负责人）

| L4 | 名称 | 估时 | 状态 | 要点 |
|---|---|---|---|---|
| 6.1.1 | 复现并固化「同一对形状，SAT 判重叠而 GJK 判分离」 | 0.5 周 | 🟢 Done | 固定点云 + OBB 参数，写成可复现断言（`narrow_phase_regression.rs` 已在，`dev` 继承） |
| 6.1.2 | 定位：**原假设已被实测推翻** —— 早退分支（support 点重复 → 判分离）**从未触发**；真实机制是**方向振荡 + 迭代上限兜底** | 0.5 周 | 🟢 Done | 2026-12-03 插桩轨迹：方向在 `(-0.5,1,1)` ↔ `(15,10,10)` 之间振荡；根因在 `do_triangle` 的区域判定（原点恰落在三角形平面上 ⇒ 退化到顶点 A ⇒ 方向回到 `-a`）。附带：`do_line` 的方向长度被放大 `|ab|²` 倍 ⇒ 报出的距离失真。详见 `5D_TUNING_REPORT.md` §11.3 |
| 6.1.3 | 修：按标准 GJK 的**进度判据**与区域分类修正 `do_triangle` / `do_line` + 补 `do_simplex` 单纯形退化用例 | 1 周 | 🟢 Done | 禁止在无独立推导时改数值算法；修完必须跑 SAT↔GJK 差分 + 随机形状对 proptest。**2026-12-10：整段重写为 Ericson §5.1 的显式最近点求解**（四面体补齐第 4 个面、面朝向由对顶点决定、终止判据改标准进展量、距离取 `|v|`）；另补 4 条独立判据守护（重心坐标法交叉验证 / 绕向无关 / 暴力枚举 / 端点钳制）。守护用例当场抓出「近退化三角形面区域解落在三角形外」的数值缺陷并已修（面解与三边最优解取小） |
| 6.1.4 | 守：新增「SAT 与 GJK 对同一对形状结论一致」守护测试 + 随机形状对 proptest | 0.5 周 | 🟢 Done | 钉住两条路径不得再分叉；**且必须能捕捉「振荡」**（旧断言只看结论，看不到收敛过程）。**2026-12-10：差分守护（`sat_convex_hull_box_matches_gjk_epa_on_overlapping_cube_and_box`）随修复转绿；「随机形状对 proptest」仍未做**。**2026-12-11：随机形状对 proptest 已落地**（`crates/gvpe-collision/tests/sat_gjk_differential_proptest.rs`，256 cases），并经**变异对照**证实对重写前的 GJK 会红；有效样本率与反例见 `5D_TUNING_REPORT.md` §12.6。**2026-12-13：本条 proptest 在真实 CI run 49173299479 上抓到两个与平台无关的库缺陷（GJK 退化四面体误判相交 / EPA 浅穿透种子失败），均已修复并固化为 `gjk_epa_ci_regressions.rs`（含独立真值判定器）；本地「全绿」是种子运气，见 §12.8** |

### 6.2 关节 warm-start 冲量错位（1.2.2，Owner `gvpe-constraint` 负责人）

| L4 | 名称 | 估时 | 状态 | 要点 |
|---|---|---|---|---|
| 6.2.1 | 定位层级：缓存写入 / 键→行映射 / 行→lambda 分量 | 0.5 周 | 🟢 Done | **2026-12-03 结论：三层都没错**。`apply_joint_warm_start` 按 `r.lambda = lambdas.warm_lambda(index)` 逐行对齐（`warm_start.rs:544-546`）；同文件**已通过**的对照测试正是逐行断言（1.0/2.0/3.0） |
| 6.2.2 | 修 + 最小用例钉住「键 → 行 → lambda 分量」对应关系 | 1 周 | 🟢 Done | **误诊**：断言写成「所有行都等于 4.0」⇒ 第 1 行读到 5.0 被当成「错位一位」。已改为逐行期望（4.0/5.0/6.0 × 2 关节）。**引擎未改** |
| 6.2.3 | 守：重复规格共享键的场景守护测试 | 0.5 周 | 🟢 Done | 已在原用例内（`known_gap_duplicate_joint_specs_share_one_warm_start_key`，25/25 绿） |

### 6.3 自由落体线速度偏离闭式解（1.2.3，Owner `gvpe-dynamics` 负责人）

| L4 | 名称 | 估时 | 状态 | 要点 |
|---|---|---|---|---|
| 6.3.1 | 逐位对照 1 / 2 / N 步闭式解，定位偏差来源 | 0.5 周 | 🟢 Done | **2026-12-03 结论：不是引擎问题**。力是累加语义、清零是 `finalize` 的职责；漏掉 `finalize` ⇒ `v_N = g·dt·N(N+1)/2` = `5050 × (−0.0981)` = **−495.4049**（与实测逐位相同），比值 **50.5 = (N+1)/2** 即三角数累加的指纹 |
| 6.3.2 | 修积分器或修正闭式解约定 | 1 周 | 🟢 Done | 测试补上 `finalize(&mut body)`（与 `DynamicsWorld::step` 主循环同序）。**引擎未改** |
| 6.3.3 | 守：N 步逐位闭式解回归 | 0.5 周 | 🟢 Done | 原用例即守护（26/26 绿） |

---

## 7. 进度跟踪

| 状态 | 含义 |
|---|---|
| ☐ Not Started | 未开始 |
| 🟡 In Progress | 进行中 |
| 🟢 Done | 完成 |
| 🔴 Blocked | 阻塞 |
| ⏸ Deferred | 推迟 |

**现行状态快照（2026-12-16）** —— 本节下方各「基线」小节是**历史记录**，按「追加不改写」纪律原样保留；
读状态请以本快照与 §5 的 L3 表为准：

| 状态 | work item |
|---|---|
| 🟢 Done | 1.1.1 / 1.1.2 / 1.1.3 / 1.1.4 / 1.2.1 / 1.2.2 / 1.2.3 / 1.2.4 / 1.3.3 / 1.3.4 / 1.4.5 / 1.6.1 / 1.6.3 |
| 🟡 In Progress | 1.4.2 |
| ⏸ Deferred | 1.5.1 / 1.5.4 |
| ☐ Not Started | 1.3.1 / 1.3.2 / 1.3.5 / 1.4.1 / 1.4.3 / 1.4.4 / 1.5.2 / 1.5.3 / 1.6.2 / 1.6.4 |

**下方历史基线里的「🔴 1.1.1 阻塞于 D-01」与「🔴 1.1.1（合入 `dev`）仍未做」已过时** ——
1.1.1 现为 🟢 Done（见 §5.1 行，以及 `5D_TUNING_REPORT.md` §12.5 的 2026-12-12 更正与 §12.9 第 4 条）；
原文保留不改写。**注意**：`5D_TUNING_REPORT.md` §12.5 里「push 未做」一行**仍然成立** ——
`dev` 领先 `origin/dev` 16 个提交，尚未 push。

**2026-12-17 追加：上段「push 未做」已过时** —— `dev` 的 22 个提交**已 push** 到 `origin/dev`
（`9379061..077b0b9`，实测 `git rev-list --left-right --count origin/dev...dev` = `0 0`）；
真实 CI run **50135420932**（head `077b0b9`，event `push`）**8 个 job 全绿**。
原文保留不改写。**本快照自此起「push 未做」不再成立。**

**2026-12-18 追加：上表「☐ Not Started」里的 1.4.1 已转 🟡 In Progress** —— 层级统一首批已执行
（`18`–`21` 正文下沉到 H3），1.4.1 尚未 Done（剩 doc 26 的历史号与零散形态）。上表原文保留不改写。

**2026-12-18 追加：上表「☐ Not Started」里的 1.3.1 已转 🟡 In Progress** —— 三层基线已实测
（设计 20/20、实现 2/20、测试 0/20）+ 判定标准已定；1.3.1 尚未 Done（原 ≥60% 目标口径待修订）。
上表原文保留不改写。

**2026-12-19 追加：1.4.1 剩余项实测收敛（4 类）+ 一处规则盲区已修** —— 上一条把「零散形态」记为
「从 1 起编 / 完全无编号 / H3 混用无编号」，实测后**两条不成立**：`66_faq.md` 并非无编号，而是 `## Q1：`～`## Q10：`
（Q 前缀 + 全角冒号）；`01` / `02` / `03` 的 H3 **没有**无编号标题。收敛后的剩余项为
① 3 个真正无编号的 H3（`02_physics_ontology.md` 的 `### Review — …`、`17_detailed_design.md` 的 `### 目次`、
`41_design_review_template.md` 的 `### 评审人最低配置`）；② 1 个起编差异（`37` / `IT` / `MOCK` 从 1 起编、无 `0.` 章）；
③ 1 个体系决策（`66_faq.md` 的 `Q` 前缀是否统一为数字编号，**待拍板**）；④ 2 个生成物（`TRACEABILITY.md` 与
`docs/README.md`，文件头明写「不要手工编辑」，属 `tools/gvpe-trace/src/` 工具侧，**文档侧不可改**）。
另修掉一处**改写规则与 T4 的共同盲区**：`27_qa_register.md:249` 的「26 号文档第 18.15 节」**不带 `§`**，
两条机制都抓不到，已改为「第 26.15 节」（已核实 `26_tech_selection.md:590` 确有 `### 26.15 附录：选型变更流程`）；
双向扫描实测 17 处 / 5 个文件，其余全是历史叙述或 `scan.rs` 夹具，**真正的漏改只有这 1 处**。
**本行仍 🟡 In Progress。** 详见 `5D_TUNING_REPORT.md` §12.34。

**当前基线（2026-10-24）**：
- 🟢 `18038fe` 已提交（分支 `tune/5d-traceability`，未 push）：门禁工具 9 条规则 + 变异自证 13 例、
  追踪缺陷 76 处修复、因果实验台 5 例、CI 接入、生成物入库。
- 🟡 1.1 / 1.6 在推进；1.2~1.5 待 D-01~D-03 拍板后启动。
- 🔴 1.1.1 阻塞于 D-01（合入 `dev` 需要拍板范围）。

**对抗审查后的基线（2026-12-03）**（详见 `docs/07_traceability/5D_TUNING_REPORT.md` §11）：
- 🟢 **1.2.2 / 1.2.3 / 1.2.4（②③）/ 6.2.\* / 6.3.\* 关闭** —— 两条红测试经复核是
  **测试侧断言写错**（引擎本身正确），已就地修正，两个套件 25/25 与 26/26 全绿。
- 🟡 **1.2.1 定位完成**（6.1.1 / 6.1.2 Done）：原诊断被实测推翻，真实机制已给出
  （方向振荡 + 迭代上限兜底，根因在 `do_triangle` 区域判定）。**修与守护仍待 6.1.3 / 6.1.4**。
- 🟢 **门禁从 9 条规则扩到 10 条**（新增 T10 断链检测）+ 变异自证 13 → 17 例；
  **修掉 2 个会让 CI 必红的缺陷**（生成物含平台原生路径分隔符；新文件未过 rustfmt）；
  **因果实验台的 warm-start 绊线从「恒真」改为「有前提、有对照」**。
- 🔴 失败测试由 **3 条降为 1 条**（仅 GJK，已交出可复现机制）。
- 🔴 **1.1.1（合入 `dev`）暂缓**：2026-12-03 实测，`dev` 工作树里有**别的会话正在作业**
  （两个文件在 1 分钟前刚被改动，且有 cargo / git 进程在跑），
  `git merge` 会以「local changes would be overwritten」拒绝。
  **该工作树的未提交改动不是本轮的在制品，不应由本轮代为 stash / 提交 / 丢弃。**
  待其空闲后执行（**已实测为快进、可无冲突**）：
  `git -C <dev 工作树> merge --ff-only tune/5d-traceability`
  （`dev` 是 `tune/5d-traceability` 的祖先；dev 工作树里未提交的
  `crates/gvpe-collision/tests/narrow_phase_regression.rs` 与本分支版本**逐字节相同**
  （同为 blob `04be73e`），`crates/gvpe-memory/tests/integration_allocator_limits.rs`
  本分支未触及 ⇒ 两者都不构成冲突源）。

**商业化收口后的基线（2026-12-10）**（详见 `docs/07_traceability/5D_TUNING_REPORT.md` §12）：
- 🟢 **1.2.1 / 6.1.3 关闭** —— GJK 单纯形求解整段重写为 Ericson §5.1 的显式最近点
  （四面体补齐第 4 个面、面朝向由对顶点决定、终止判据改标准进展量、距离取 `|v|`），
  唯一红测试转绿；配套 4 条独立判据守护，并当场抓出并修掉「近退化三角形面区域解落在
  三角形外」的数值缺陷。
- 🟢 **全工作区 `cargo clippy --workspace --all-features --all-targets -- -D warnings`
  清零**（22 条，见 §12.3）；`cargo fmt --all -- --check` 绿；`gvpe-trace check`
  0 error / 33 warning；两份生成物重新生成后逐字节一致。
- 🟢 **6.1.4「随机形状对 proptest」已补齐（2026-12-11）** —— `sat_gjk_differential_proptest.rs`；
  有效样本率 509/512、变异对照证实对重写前 GJK 会红，详见 `5D_TUNING_REPORT.md` §12.6。
  （此前记录的「仍缺」状态自本条起作废；2026-12-10 的差分守护结论不变。）
- 🔴 **1.1.1（合入 `dev`）仍未做** —— `dev` 工作树里那份未提交改动属于另一个已静置的
  会话；本轮**不 stash / 不代提交 / 不丢弃**。已实测：本分支是 `dev` 的后代（可快进）；
  `crates/gvpe-memory/tests/integration_allocator_limits.rs` 与本分支**逐字节一致**
  （`6d85000`），但 `crates/gvpe-collision/tests/narrow_phase_regression.rs` 在本轮 clippy
  清理后**已不一致**（`dev` 未提交 `04be73e` vs 本分支 `3dfc1f9`）⇒ 合并前需先由人决定
  如何处置 `dev` 工作树那两份未提交改动。
- ⚠️ **工具链保真度**：主检出 `D:\Physis` 的 `rust-toolchain.toml` 仍是旧版
  `channel = "stable"`；rustup 按 **cwd** 解析工具链 ⇒ 复现门禁结论必须显式 `+1.98.1`。

**合入后的基线（2026-12-12）**：
- 🟢 **1.1.1 的「合入」半边已完成** —— 实测 `dev` == `tune/5d-traceability` == `4857aad`
  （`rev-list --left-right --count dev...tune/5d-traceability` = `0 0`），两个工作树均干净。
  合入由人执行（丢弃 dev 工作树两份未提交改动 + `merge --ff-only`），**不是 agent 自动执行**。
  此前两条「🔴 1.1.1 暂缓 / 仍未做」记录自本条起作废（原文保留，不改写）。
- 🟢 **CI 门禁覆盖核对**见 `5D_TUNING_REPORT.md` §12.7（PR job clippy deny 经变异验证非缺口、
  AC-02 本地绿、`cargo deny` 修 yanked `pin-project-lite` 后四项全 ok）。
- 🔴 **1.1.1 的「真实 CI 首跑记录」半边仍未做** —— `dev` 领先 `origin/dev` **139 个提交**，
  未 push；workflow 仅在 `push` / `pull_request` 到 `main` / `dev` 时触发。

**真实 CI 首跑（2026-12-13）**：
- 🟢 **push 已完成** —— `dev`（`bdd4ffd`）→ `origin/dev`，纯快进 `3e2cf93..bdd4ffd`（140 个提交，
  `rev-list --left-right --count origin/dev...dev` = `0 0`）。上一条「未 push」的记录自本条起
  **作废**（原文保留，不改写）。
- 🟢 **1.1.1 的「真实 CI 首跑记录」半边已做** —— run **49173299479**，8 个 job 中 **6 绿 2 红**：
  `Integration Tests` / `PR Checks (Core)` / `x86_64-unknown-linux-gnu` / `windows-msvc` 绿；
  `Full CI (main / dev)` 与 `ubuntu-22.04-arm` 红，**两个失败同出一条**
  `sat_gjk_differential_proptest`。
- 🔴 **首跑暴露两个与平台无关的库缺陷，已定位并修复，但修复后 CI 尚未复跑** ——
  GJK 退化四面体误判相交 / EPA 浅穿透种子过严；根因、独立真值判定、修复与回归固化见
  `5D_TUNING_REPORT.md` §12.8。**1.1.1 因此仍不能转 🟢 Done** —— 需修复后再 push 一次、
  确认 8 个 job 全绿。
- 🟡 此前「本地门禁全绿」的结论**口径需要修正**：本地全绿只代表「当时那批 proptest 随机种子
  没踩到缺陷」，真实 CI 换种子即暴露（见 §12.8 第 2 条自我更正）。

**真实 CI 复跑（2026-12-14）**：
- 🟢 **修复后再次 push 已完成** —— `dev`（`9379061`）→ `origin/dev`，纯快进 `bdd4ffd..9379061`
  （`rev-list --left-right --count origin/dev...dev` = `0 0`）。上一条「修复后 CI 尚未复跑 /
  1.1.1 仍不能转 🟢 Done」的记录自本条起**作废**（原文保留，不改写）。
- 🟢 **run 49294685792（`headSha=9379061a3105…`）8 个 job 全绿**，总结论 `success`：
  `PR Checks (Core)` / `Full CI (main / dev)` / `Integration Tests (gvpe-it + gvpe-mock)` /
  `Cross-Platform Build` × 5（`macos aarch64` / `macos x86_64` / `ubuntu-22.04-arm` /
  `windows-msvc` / `ubuntu x86_64`）。首跑两个红点均已转绿：
  `Full CI` 的 `Test (all combinations)` 与 `ubuntu-22.04-arm` 的 `Test (smoke)`。
- 🟢 **1.1.1 转 🟢 Done** —— 「合入」与「真实 CI 首跑记录」两半均已闭合，且修复已在真实 runner 上验证。
  详细记录见 `5D_TUNING_REPORT.md` §12.9。
- 本条状态变更**不新增 §8 风险**：`R-02`（数值算法改动风险）仍适用且未关闭；
  `27_qa_register.md` 按其 §2「详细 bug 列表属实施期 issue tracker 范畴，本文件不登记」无需更新。
- 🟢 **1.1.4 同步转 🟢 Done** —— 「新增 workspace 成员不影响 `cargo deny` / cross-platform / MSRV
  三个 job」由同一个 run **49294685792** 实证（`cargo deny check` / `Cross-Platform Build` × 5 /
  `MSRV build check` 全 success，`tools/gvpe-trace` 在树内）。详见 §12.10。
- ☐ **1.1.3 仍未做** —— `ci.yml` 的 AC-02 清单已改为从 workspace 成员自动派生（`ci.yml:142-152`、
  `:243-252`，`--all-features` + grep 命中即 `exit 1`），但**派生规则本身没有脚本级回归锁住**，
  仍可能被改坏而无人发现；1.1.3 的 ☐ Not Started 保持不变。
- ☐ **1.1.2 仍待 D-03 拍板** —— 生成物 diff 维持阻断还是降为告警，属方向选择，未自行决定。
- 🟢 **1.1.3 同步转 🟢 Done**（本条上一行「1.1.3 仍未做」自本条起**作废**，原文保留）——
  新增 `tools/gvpe-trace/tests/ac02_sim_crates.rs`（6 条用例）锁住派生规则与执法锚点；
  **变异对照实测会红**（第一版短锚点被变异吞掉，已收紧为整句锚点）。详见 §12.11。
  该守卫**只读仓库文件、不改 `ci.yml` 行为**，因此 CI 语义未变。
- 🟢 **1.1.2 转 🟢 Done**（本节上方「1.1.2 仍待 D-03 拍板」自本条起**作废**，原文保留）——
  D-03 选 **1. 维持阻断**，由 Mavis **代行拍板**（依据 2026-09-08 15:19 JST 授权）；理由、回退路径与
  定案条文见 §1「D-03 拍板结果」与 `28_workflow.md` §11.41「D-03 拍板结果与上一小节转正」。
  配套新增 `cargo trace-report` / `cargo trace-index`（实测 `ALIAS_REPORT_EXIT=0` /
  `ALIAS_INDEX_EXIT=0`，重生成后生成物零漂移）。**§8 的 R-05 同步改为「部分缓解」** ——
  alias 不自动执行、pre-commit 未安装，CI 阻断仍是最后兜底。详见 §12.12。
  **本条不是把 12-14 那次问卷的超时自动选中追认为用户答复**，而是一次独立的代拍板。
- 🟢 **1.3.3 转 🟢 Done** —— AC-02 派生清单覆盖面已实测补记：派生 **14** == 磁盘仿真空间 **14**，
  漏 0 / 多 0；未落地的 4 个成员全在排除名单内。详见 §12.13 第 1 条。
- 🟡 **1.3.4 转 🟡 In Progress** —— 调查完成、**处置待拍板**：AC-03 因 `gvpe-compiler` 未落地而
  不可验证（且 `21_graph_compiler_detailed_design.md:396` 声称 `Requirements satisfied: … AC-03`）；
  AC-04 当前不触发 High 门槛，但 `ONT-ISS-001` 编号撞号需先解决才能脚本化。
  **本轮未改任何验收标准。** 详见 §12.13 第 2–3 条。
- 🧱 **基础设施补强（不改任何 work item 状态）** —— 新增 `tools/verify-gates.ps1`：
  一条命令复现本地 6 道门禁（fmt / clippy / test × 2 / `gvpe-trace check` / 生成物逐字节比对）。
  全量实测 **6/6 exit 0**（2s / 27s / 60s / 251s / 3s / 4s），生成物与入库版本逐字节一致。
  **它不等于 CI**：MSRV job、cross-platform 5 target、`cargo deny check` 仍只能由 CI 覆盖。
  详见 `5D_TUNING_REPORT.md` §12.15。
- 🟡 **1.4.2 转 🟡 In Progress** —— `KNOWN_GAPS` 盘点完成、统一方案待拍板：9 个 crate 有登记 / 6 个没有，
  格式 4 种、状态词 4 种以上（`gvpe-solver` 的「已修」落在 `gvpe-collision` 自声明词表之外、
  `gvpe-island` 无状态列）。**今天没有任何工具能回答「还剩多少开放缺口」。**
  详见 `5D_TUNING_REPORT.md` §12.16。**本轮未改任何 crate 源码或文档注释。**
- 🧱 **1.4.2 盘点可复现化（2026-12-14 追加）** —— 新增只读子命令
  `cargo run -p gvpe-trace -- known-gaps`（`tools/gvpe-trace/src/known_gaps.rs` + 5 条单测；
  **不产出 `Finding`、不改两份生成物**）。**自我更正**：状态词实测 **7 种**（不是「4 种以上」），
  其中「占位」「明确不做」「能力已落地 / 接线被上游阻塞」**根本不是状态**却被放进状态列；
  条目合计 **65** 条。详见 `5D_TUNING_REPORT.md` §12.18。
- 🟡 **1.5.4 转 🟡 In Progress** —— 影响面调查完成、处置待拍板：仓库只有 1 个 workflow，
  门禁所在的 `pr-checks` 无 `if:` ⇒ push 覆盖**已达成**，给 `full-ci` 再加只是重复；
  `examples/` 今天 **0 处**文档引用，纳入扫描**零收益**，且 `gvpe-trace` 的 `code_roots`
  固定为 `crates`、CLI 无覆盖参数 ⇒ 纳入必须改工具代码。
  建议暂不改工具，改为登记触发条件。详见 `5D_TUNING_REPORT.md` §12.17。**本轮未改任何代码。**
- 🟡 **1.3.4 的 AC-03 子项已处置（2026-12-14 追加，本行状态仍 🟡）** —— Mavis 代拍板：
  AC-03 显式 **Deferred**（复活条件：`gvpe-compiler` 落地 + `15_testing_strategy.md` §13.5 对照测试通过）；
  `21_graph_compiler_detailed_design.md` 追加 §21.7 口径更正、`01_requirements.md` §9 表下追加注记
  （两处都是**追加**，原句与 AC 表四条一字未改）。**顺手查出第二条「文档声称 ≠ 仓库现状」**：
  原句还写了 `closes ONT-ISS-001`，而 `gvpe-graph` 的 `GraphError` 无 `BulkStateWriteRejected`、
  全 crate 无 `write_state_batch` ⇒ 写入守卫尚未实现。**AC-04 脚本化仍被 `ONT-ISS-001` 编号撞号阻塞。**
  详见 `5D_TUNING_REPORT.md` §12.21。
- 🟡 **1.4.2 方案定稿 + 工具校验落地（2026-12-14 追加，本行状态仍 🟡）** —— 单一真源 = 各 crate
  自己的 `src/lib.rs` 小节；规范 4 栏表头 + 状态词表（开放 / 部分关闭 / 已关闭 / 明确不做）；
  `known-gaps` 新增审计（`audit()` / `render_audit()` + 7 条单测，仍只读、不产出 `Finding`）。
  **实测 16 条不合规项 / 13 个 crate，仅 `gvpe-collision` 与 `gvpe-runtime` 完全合规**；
  剩余为按清单逐 crate 归一化的内容工作。详见 `5D_TUNING_REPORT.md` §12.22。
- ⏸ **1.5.4 转 ⏸ Deferred（Mavis 代拍板）** —— 处置 = **不推广 + 登记触发条件**；推广动作本身**未做**。
  触发条件（任一满足即重新评估并新开 work item）：① `examples/` 出现第一处 `GVPE-DOC` / `docs/` / `§` 引用；
  ② 仓库新增第二个 workflow，或 `pr-checks` 被加上 `if:` 使 push 不再覆盖；
  ③ `gvpe-trace` 因其它原因必须改 `Config::at()`（顺带加 `code_roots` 覆盖参数）。
  详见 `5D_TUNING_REPORT.md` §12.23。**本条不是用户答复** —— 同一轮问卷的三项均为 60 秒超时自动选中。
- 🟢 **1.6.1 转 🟢 Done（2026-12-16）** —— 车道对齐盘点完成：四条车道 tip 全部已被 `dev` 包含、
  `dev` 工作树干净（旧阻塞已消失）、车道时代对 `narrow_phase.rs` / `epa.rs` 的改动在 `dev` 上完好、
  **未发现两份互相冲突的修复**。盘点顺带抓出**一条过期的跨车道记录**：`gvpe-runtime` 的
  `KNOWN_GAPS` #9 仍称 GJK 分离距离是坏量，而它引用的 `cross.cross(ab)` 已 0 处命中、
  `do_line` 已被 `reduce_simplex` 替换，且 `gjk_epa_ci_regressions.rs:174-183` 断言
  GJK 分离距离 == 独立暴力真值（绿）—— 已在 `gvpe-runtime` 与 `gvpe-collision/src/tests_v020.rs`
  两处**追加**口径更正（不改写原行）。同轮追加 §1「D-02 事实记录」与本节「现行状态快照」。
  详见 `5D_TUNING_REPORT.md` §12.24。
- 🟢 **1.3.4 转 🟢 Done（2026-12-16）** —— AC-03 已显式 Deferred（见 §12.21）；**AC-04 判定逻辑已脚本化**：
  新增 `tools/gvpe-trace/tests/ac04_ontology_review.rs`（10 条用例，实测 10/10 绿）。
  复核同时**纠正一条旧记录**：所谓「`ONT-ISS-001` 编号撞号」并不存在 —— 全仓 `ONT-ISS-001` 指向
  同一个 issue（Graph Node vs Runtime State 写入守卫），真正撞号的是**文档号** `GVPE-DOC-21`，
  且已在报告 §4.2 改号修复 ⇒ AC-04 脚本化**没有前置阻塞**。
  详见 `5D_TUNING_REPORT.md` §12.25。
- 🟡 **1.4.2 规范修订（2026-12-16 追加，本行状态仍 🟡）** —— 表头规则由「精确 4 栏」放宽为
  「含 `#` / `缺口` / `状态` 三列必需列，允许附加列」（Mavis 代拍板）：`gvpe-ffi` / `gvpe-solver` 的附加列
  承载不可丢的证据与计划，强行并成 4 栏会丢信息；`gvpe-island` 的路线图表确实缺两列，仍报不合规。
  工具侧 `REQUIRED_COLUMNS` 取代 `CANONICAL_HEADER`、`MissingRequiredColumn` 取代两个旧变体、
  表形态识别改为按分隔行判定（修正「缺 `#` 列的表被误判成非表格」）、审计表细节转义竖线；
  单测 lib 38 → 40（含逐列正向对照）。**实测不合规项 16 → 13**。剩余仍是逐 crate 归一化的内容工作。
  详见 `5D_TUNING_REPORT.md` §12.26。
- ℹ️ **快照数字更正（2026-12-16 追加）** —— 本节「现行状态快照」里「`dev` 领先 `origin/dev` 16 个提交」
  这一数字**已过时**：本批提交前实测为 **18** 个（`git rev-list --left-right --count origin/dev...dev` = `0 18`，
  `dev` tip = `a902e24`），本批提交并 ff-merge 后为 **19** 个。原文保留不改写。**「push 未做」这一事实仍然成立。**
- ☐ **1.4.1 基线重定（2026-12-16 追加，本行状态仍 ☐）** —— 对全部现行文档实测 H2 / H3 编号形态：
  原描述五条里**三条不成立**（doc 15 / doc 17 / doc 02），只有 `doc 19 用 19.x` 与 `doc 26 用 18.x` 成立。
  真实异构是**两套体系并存且层级不一致** —— 模板章节 `## 0..N`；正文章节在 18–21 是 `## <文档号>.M`（H2 层），
  在 22–25 是 `### <文档号>.M`（H3 层），26 用历史号 `### 18.M`。**本轮未改任何编号**；
  剩余工作量远小于原估 3 周，待拍板的只有「正文章节统一用哪一套」（涉及 9 份文档）。
  详见 `5D_TUNING_REPORT.md` §12.27。
- 🟡 **1.4.2 内容归一化首批（2026-12-17 追加，本行状态仍 🟡）** —— §12.26 审计的 3 条越界状态词逐条判：
  `gvpe-solver` #2 `**已修**` → `**已关闭**`；`gvpe-constraint` #10 → `**部分关闭**`；
  `gvpe-constraint` #9 `**占位**` **不改**（无条件确定性的占位开关，是否需要真开关取决于未来是否引入并行 /
  非确定性路径，现有文档给不出判定）。**实测不合规项 13 → 11**。
  详见 `5D_TUNING_REPORT.md` §12.28。
- ℹ️ **快照数字再更正（2026-12-17 追加）** —— 上面「快照数字更正（2026-12-16 追加）」里写
  「本批提交并 ff-merge 后为 **19** 个」，该数字在 `0f53d62`（1.4.1 基线重定）合入后**已过时**：
  该批合入后实测 `git rev-list --left-right --count origin/dev...dev` = `0 20`（`dev` tip = `0f53d62`），
  本批 `1d4f9e2` 提交并 ff-merge 后为 **21** 个。原文保留不改写。**「push 未做」这一事实仍然成立。**
- 🟢 **push 已做 + 真实 CI 复跑 8 job 全绿（2026-12-17 追加）** —— `dev` 的 22 个提交已 push 到
  `origin/dev`（`9379061..077b0b9`），实测 `rev-list --left-right --count origin/dev...dev` = `0 0`；
  真实 CI run **50135420932**（head `077b0b9`）**8 个 job 全绿**（`PR Checks (Core)` / `Full CI (main / dev)` /
  `Integration Tests (gvpe-it + gvpe-mock)` / `Cross-Platform Build` × 5，含 macOS x86_64 与 arm64、Windows、Linux x86_64 与 arm64）。
  本批起「push 未做」不再成立。详见 `5D_TUNING_REPORT.md` §12.29。
- 🟢 **D-03 获追认（2026-12-17 追加）** —— Ulysses 明确回复「按照你的推荐即可」，推荐项即
  **1. 维持阻断**；D-03 由「Mavis 代行拍板」转为**已获追认**，1.1.2 的 🟢 Done 成立（见 §1）。
- 🟡 **1.4.1 层级统一首批（2026-12-18 追加，本行转 🟡 In Progress）** —— `18`/`19`/`20`/`21` 四份的
  正文章节由 `## <文档号>.M` 下沉为 `### <文档号>.M`（H2→H3 共 26 处），其下的 `### <文档号>.M.K`
  下沉为 `#### <文档号>.M.K`（H3→H4 共 7 处）；改后 `18`–`26` 九份正文层级完全一致。
  顺带修掉 `26_tech_selection.md` 一处**重号缺陷**（第 449 行 `#### 18.8.2` → `#### 18.9.2`）。
  **章节号集合不变**，`gvpe-trace check` 仍 0 error / 33 warning、引用数 117 / 978 不变。
  **仍未做**：doc 26 正文章节仍用历史号 `18.x`（显式引用 129 处 / 24 个文件，其中 `27_qa_register.md` 51 处）；
  零散形态另计。详见 `5D_TUNING_REPORT.md` §12.30。
- 🟡 **1.4.2 内容归一化第二批（2026-12-18 追加，本行状态仍 🟡）** —— `gvpe-dynamics`（9 条编号列表）、
  `gvpe-scheduler`（5 条项目符号）改为规范表，`gvpe-island` 表头补 `缺口` + `状态` 两列（8 行）；
  状态词全部可从原文直接推出，无一条是猜的。**实测不合规项 11 → 8**；登记条目 65 → 62
  （`dynamics` #7 的 3 个子项并成 1 行，原文都在「说明」列，信息未丢）。
  **`gvpe-graph` 未改**（4 条中 2 条源文本不给状态词）。详见 `5D_TUNING_REPORT.md` §12.31。
- 🔴 **新风险 R-07：验证机磁盘空间耗尽（2026-12-18 追加）** —— 本批首次全量门禁 **3 绿 3 红**：
  `test-nodef` 报 `could not exec the linker link.exe` / `指定不存在的设备。 (os error 433)` /
  `exit code: 0xc0000006`，随后 `trace` / `artifacts` 报 `manifest path ... does not exist`。
  实测根因是 **D 盘只剩 1.89 GB**（`D:\Physis\.worktrees` 下 `.target-*` 构建缓存合计约 22 GB，
  分属不同会话 / 车道，**一个都没动**）。改用 E 盘全新独立 target 目录（`E:\Temp\gvpe-target-149`）
  重跑后 **6/6 全绿**，证明三道红与代码无关。已登记为 R-07。详见 `5D_TUNING_REPORT.md` §12.31。
- 🟡 **1.3.1 三层基线实测 + 判定标准定案（2026-12-18 追加，本行转 🟡 In Progress）** ——
  需求 ID 全集 **20 条**。实测：**需求→设计文档 20/20 = 100%**、**需求→实现代码 2/20 = 10%**、
  **需求→测试代码 0/20 = 0%**；且实现侧那 2 处命中**全部是 `//!` 注释 / 清单元数据**，
  没有一处出现在可执行代码或测试断言里。**判定标准（Mavis 代拍板）**：覆盖率分三层计、不合并成单一数字；
  「引用」≠「实现」。**原目标「→ ≥ 60%」按字面执行会造出假覆盖，口径需修订。**
  详见 `5D_TUNING_REPORT.md` §12.32。
- 🟡 **1.4.1 doc 26 历史号改号（2026-12-18 追加，本行状态仍 🟡）** —— `26_tech_selection.md` 的
  `18.x` → `26.x`：自身 53 个标题 + 64 处锚点，另 22 个文件 111 行引用同批改写。
  改写规则按行限定在含 doc 26 标识的行上（实测全仓无一行同时含 doc 26 与 doc 18 标识）。
  **未动** `docs/archive/`、`tools/gvpe-trace/src/scan.rs`（单测夹具）、`gvpe-constraint` 的 11 处 doc 18 引用。
  **T4 双向安全网实测生效**：首跑抓出 1 个 missing-section（历史叙述里的失效锚点），已按
  「不改写历史句子」的原则去掉 `§` 保留数字。详见 `5D_TUNING_REPORT.md` §12.33。

更新频率：每周（周会时）。**每条状态变更必须同时更新 §8 的风险与 `27_qa_register.md`**。

---

## 8. 风险与依赖

> 风险登记在 `27_qa_register.md`（工作流步骤 135）；本表只列**本 WBS 特有**的风险。

| 风险 / 依赖 | 描述 | 影响 | 缓解 |
|---|---|---|---|
| R-01 | **共享 `CARGO_TARGET_DIR` 锁竞争** —— 本轮实测 `cargo test` 因等锁 600s 超时（非测试失败） | 构建与验证吞吐 | 每车道独立 target 目录，或验证串行化 |
| R-02 | **数值算法改动风险**（GJK 早退语义、积分器步长） | 可能引入静默的物理行为变化 | 先写 characterization 测试再改；无独立推导不改数值路径 |
| R-03 | 文档编号体系统一影响 10+ 份文档正文重编号 | 大范围 diff、合并冲突 | 分批做，每批由 5D 追踪门禁守回归 |
| R-04 | 1.3.1 依赖「哪些需求算已实现」的判定标准先行 | 覆盖率目标无法度量 | 先就 MVP 子集达成一致，再扩面 |
| R-05 | CI 生成物 diff 阻断 → 开发者改代码不改生成物 → 绕过门禁 | 门禁形同虚设 | 本地 pre-commit hook 或 cargo alias 自动重生成。**2026-12-14 追加：现状为「部分缓解」** —— D-03 定案维持阻断，并新增 `cargo trace-report` / `cargo trace-index` 两个 alias（实测可用、重生成零漂移）；但 alias **不会自动执行**、pre-commit hook **未安装**，「忘记重生成」仍可能发生，CI 阻断是最后兜底，**不得移除** |
| R-06 | 需求层追踪（1.3）会把门禁从「文档层」推到「需求层」，可能一次性爆出大量 error | 门禁瞬红、难以落地 | 先在报告模式跑一轮，按结果分级升 error |
| R-07 | **验证机磁盘空间耗尽** —— 2026-12-18 实测 D 盘只剩 **1.89 GB**（`D:\Physis\.worktrees` 下 `.target-*` 构建缓存合计约 **22 GB**，分属不同会话 / 车道），`test-nodef` 链接失败（`os error 433` / `0xc0000006`）、随后 `trace` / `artifacts` 读不到 manifest | **门禁假红**：3 道红与代码无关，易被误判为回归 | ① 验证前先看目标盘剩余空间；② 空间不足时改用**另一块盘上的全新独立 target 目录**（本轮用 `E:\Temp\gvpe-target-149`，6/6 全绿）；③ **不得**为腾空间删除其它会话 / 车道的 `.target-*`（属他人缓存） |
| 依赖 | 1.2.x 依赖 `reg-*` 车道结论 | 1.2 整包 | D-02 拍板 |
| 依赖 | 1.5.1 依赖 1.4.1（章节编号先统一，锚点导航才有意义） | 1.5.1 推迟 | 已标 ⏸ Deferred |

---

## 9. 关联

- `51_wbs_template.md`（本文件遵循的模板）
- `28_workflow.md` §11.41（工作流步骤 132 WBS 管理）
- `36_project_plan.md` §3（M0–M6 里程碑与 Phase 划分）
- `27_qa_register.md`（既有风险与问题登记；本 WBS 不重复登记）
- `docs/07_traceability/5D_TUNING_REPORT.md`（本 WBS 全部 L3 条目的证据来源）
- `docs/07_traceability/TRACEABILITY.md`（机器生成的追踪矩阵）
- `50_status_report_template.md`（状态报告）
- `49_meeting_notes_template.md`（周会纪要）

---

## 10. 维护

- 工具：GitHub Projects（或等价）+ 本文件；
- 更新：每周（周会时同步 §5 / §6 / §7 状态列）；
- 评审：每月（与月会同步），重点看 D 系列决策是否需要重开；
- 变更本 WBS 须走 `42_change_request_form.md`（工作流步骤 136 变更管理）。

---

## 11. 签字

| 角色 | 姓名 | 签字 | 日期 |
|---|---|---|---|
| 维护人 | Mavis（接手 agent，临时代签） | 代签 | 2026-10-24 |
| 项目负责人 | | | |
| 架构师 | | | |
| QA 负责人 | | | |
| 构建维护者 | | | |
