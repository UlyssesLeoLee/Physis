# GVPE 5D 调优报告 — 用 Universal GemArc 5D Design Atlas v10.0 审并改进本仓代码

> 手写报告（**非**生成物）。生成物是同目录下的 `TRACEABILITY.md`。
>
> 2026-10-24 · 执行者：Mavis（接手 agent）· 分支 `tune/5d-traceability`（基于 `dev` @ `7bab166`）

---

## 0. 一句话结论

以 v10 图集的 5D 方法论（canonical model / 维度继承链 / traceability 矩阵 /
确定性事件引擎 / 4 道机器门禁 + 变异测试）审 GVPE 后：

- **新增 1 个门禁工具**（`tools/gvpe-trace`，9 条规则），把「设计文档 ↔ 代码 ↔ 测试」
  的连通性从**散文约定**变成**机器可校验**；
- **实测发现并修复 76 处真实缺陷**（61 处断链 + 2 处编号撞号 + 12 处章节失锚 +
  1 处 CI 红灯），门禁从 70 个 error 收敛到 **0**；
- **新增 5D 因果实验台**（`crates/gvpe-it/src/causal.rs`），首次把
  「改了 X 会怎样」变成可执行、可定位的实验；
- 门禁本身**以变异测试自证有效**（13/13，含真实仓库金丝雀），不是「测试通过」
  当作「测试有效」。

**遗留的红**：本分支有 **3 个测试仍为红**，全部**先于本轮存在**（`dev` HEAD
自带）：GJK 在「凸包 × 盒 重叠」上判分离而 SAT 专路判重叠（两条窄相路径结论
相反，§4A.2）、关节 warm-start 冲量**错位一位**（§4A.3）、自由落体线速度偏离
闭式解约 50.5 倍（§4A.4）。三条都属其他车道的在制品范围，本轮**如实落档未
越界修改**。本轮修掉了同批里的第 4 条（Euler 断言写错，§4A.1）。

**本轮自身的验证状态**：`gvpe-trace` 39 个测试（26 单测 + 13 变异自证）全绿；
`gvpe-it` 61 个测试全绿（含 5 个因果实验台用例）；`gvpe-trace check` **0 error**；
本轮**新增/改动**的 crate 在 `cargo clippy -p gvpe-trace -p gvpe-it --all-features
--all-targets -- -D warnings` 下**零告警**（工作区其余 crate 的 clippy 状态
未被本轮改动触及）。

---

## 1. 目标与范围

### 1.1 「当前的代码」指什么

本仓根目录 `D:\Physis` 处于 **detached HEAD**（`bf5e3fd`），那是 5D 图集 v10.0
的提交线，**不是**引擎本体。引擎本体（GVPE，Rust 物理引擎）的活跃开发在
**`dev` 分支**：

| 证据 | 值 |
|---|---|
| `git branch -vv` | `dev 7bab166 [origin/dev: ahead 125]` |
| `dev` 工作树 | `C:/Users/leo19/orca/workspaces/Physis/dev`（被其他 worktree 检出） |
| `dev` 规模 | 15 个 crate / 130 个 `.rs` / 2 126 KB |
| detached HEAD 规模 | 78 个 `.rs` / 579 KB（`main` 基点 `72ac7a8`） |
| `dev` 最近提交 | `merge(v0.22-reg-runtime)` / `merge(v0.22-reg-solver)` / `merge(v0.22-reg-foundation)` |

因此本轮工作的对象是 **`dev` 分支的 GVPE 本体**，不是图集自身。

### 1.2 隔离

仓库已有 4 个 v0.22 回归 worktree（`reg-collision` / `reg-foundation` /
`reg-runtime` / `reg-solver`）在跑。为避免与在制品重叠，本轮另开车道：

- 分支 `tune/5d-traceability`（从 `dev` 切出）
- 工作树 `D:\Physis\.worktrees\tune-5d`

**未改动** `main` / `dev` / 任何既有 worktree，**未 push**。

---

## 2. 方法论对位：v10 有什么，GVPE 缺什么

v10 图集的方法论内核与 GVPE 现状的逐项对位：

| v10 方法论要素 | GVPE 现状（审计前） | 本轮处置 |
|---|---|---|
| **canonical model**（单一真源） | 65 份设计文档全是手写 Markdown；`KNOWN_GAPS` 表散在 7 个 crate 的 `lib.rs` 文档注释里，**3 种异质格式**、状态词不统一 | 缺口表补齐 `gvpe-ffi`（见 §4.3）；「单一真源」的完整改造**未做**（见 §7） |
| **traceability 矩阵**（真 ID、双向、可机检） | `GVPE-DOC-xx` 编号体系已存在，118 处代码引用；但**从未被机器检查**。编号撞号、链接失效、章节失锚全靠人工评审偶然发现 | **新增 `gvpe-trace` 门禁 + 追踪矩阵生成器**（§3） |
| **维度继承链**（1D→5D 可导航） | 无 | 未做（见 §7） |
| **确定性事件引擎** | GVPE 的**强项**：DEC-006 无条件确定性、逐位 golden 回归、proptest | 保持；新增因果实验台把确定性变成**可对比的实验**（§5） |
| **5D 因果实验**（A/B 分支 + 首分歧定位） | **完全没有**。所有「改了 X 会更稳 / 可能改变结果」都是散文 | **新增因果实验台**（§5） |
| **机器门禁 + 变异测试** | CI 有 8+ 道门禁（fmt / clippy / MSRV×3 / test×2 / deny / tree×2 / cross-platform），**全在查「代码是否正确」，没有一道在查「文档与代码是否还对得上」** | **新增 1 道追踪门禁 + 变异自证**（§3、§6） |

---

## 3. 交付物 A：`tools/gvpe-trace` — 5D 追踪闭环门禁

### 3.1 位置与形态

新增 workspace 成员 `tools/gvpe-trace`（**工具层**，不参与仿真空间，不进
AC-02 检查范围），零外部依赖（仅 `std`），编译 ~3 s。

```
tools/gvpe-trace/
  src/model.rs      数据模型 + 9 条规则定义
  src/doc_index.rs  文档索引（编号 ↔ 文件 ↔ 章节号）
  src/scan.rs       引用扫描（全称 / 简称 / 链接 / 章节锚点）
  src/rules.rs      规则判定
  src/fix.rs        失效路径的自动修复规划与落盘
  src/report.rs     追踪矩阵（Markdown / JSON）+ 文档索引渲染
  src/main.rs       CLI
  tests/gate_mutation.rs  门禁自证（13 个用例）
```

### 3.2 9 条规则

| 规则 | 名称 | 级别 | 含义 |
|---|---|---|---|
| T1 | `dangling-doc-id` | error | 代码引用了现行世代不存在的文档编号 |
| T2 | `duplicate-doc-id` | error | 现行世代同一编号对应多个文件 → 引用无法唯一定位 |
| T3 | `broken-anchor-link` | error | 链接目标不存在，或目标编号与引用编号不符 |
| T4 | `missing-section` | error | 引用的 `§N.M` 在目标文档无对应标题 |
| T5 | `archive-id-leak` | error | 编号只在归档世代存在 → 现行代码指向了已归档文档 |
| T6 | `orphan-doc` | warning | 设计类文档从未被任何实现代码引用 |
| T7 | `id-case-inconsistency` | warning | 同一编号出现大小写不一致的写法 |
| T8 | `archive-id-collision` | warning | 同一编号跨世代撞号 |
| T9 | `broken-doc-path` | error | 反引号里写的 `docs/...md` 路径不存在 |
| T10 | `broken-markdown-link` | error | Markdown 相对链接（`[文字](目标.md)`）的目标不存在 |

> **T10 是 2026-12-03 对抗审查新增的**（§11.1 F-5）：T3 只认**带编号**的链接、
> T9 只认**反引号**里的路径，而「文字是文件名、目标在圆括号里」的链接
> （绝大多数文档链接都是这种）**两道规则都看不见**。
> 实测：本工具**自己生成的** `docs/README.md` 里 66 条链接全部是死链，
> 而门禁当时报「0 error」。

### 3.3 三个「不好做但必须做对」的判定

**① 编号的三种写法。** 本仓的文档编号在代码/文档里有三种形式，工具必须都认：
全称 `GVPE-DOC-07`；简称 `D-07`（**只在反引号内**——这是本仓区分「文档号
`D-02`」与「QA 条目号 `QA-D-02`」的判别依据，后者从不加反引号）；
链接式 `[`GVPE-DOC-07`](...)`（额外携带目标路径，可唯一定位）。

**② 章节锚点的归属。** 一行里常有多个 ID 与多个 `§` 锚点。归属规则是
**「就近且中间无句读」**：ID 与锚点之间出现句号 / 分号 / 表格竖线，锚点就
**不再**属于那个 ID。典型场景是 QA 登记册的一行里先引 ID、讲一整句、最后才说
「见 §14」——那个 §14 讲的是**本文件**的章节。没有这条规则，本仓一半以上的
`§` 引用都会被误挂。

**③ 章节号的层级推导。** 文档用 `#### A. 物理知识图谱` 这种字母子标题，
代码里引的是 `§6.1.A`。索引器按标题层级把字母标题拼到父级章节号上
（`### 6.1` + `#### A.` → `6.1.A`），锚点才可机检。

### 3.4 CLI

```bash
cargo run -p gvpe-trace -- check        # 门禁：有 error 级发现则退出码 1
cargo run -p gvpe-trace -- report       # 生成 docs/07_traceability/TRACEABILITY.md
cargo run -p gvpe-trace -- index        # 生成 docs/README.md（文档索引）
cargo run -p gvpe-trace -- matrix       # JSON 追踪矩阵
cargo run -p gvpe-trace -- fix-paths    # 规划失效路径修复（默认预览）
cargo run -p gvpe-trace -- fix-paths --apply
```

`fix-paths` 的修复依据是**文件名唯一性**（失效路径的末段文件名在 `docs/` 下
恰好对应一个真实文件），候选集**排除归档世代**——归档件不是有效目标，否则
`docs/README.md` 会被误映射到 `docs/archive/README.md`（这个误判在开发中
真实发生过一次，被修掉）。

---

## 4. 交付物 B：实测发现并修复的缺陷

以下每一条都有**取证位置**与**复验方式**。修复前门禁报 70 个 error，修复后 0。

### 4.1 追踪链断裂（61 处）

**症状**：文档重组进分类子目录（`docs/00_foundation/` … `docs/06_process/`）后，
**交叉引用里的路径从未跟着更新**。

**取证**（修复前，61 处）：`docs/01_architecture/03_graph_schema.md:187`
写着 `docs/00_vision.md`（实际在 `docs/00_foundation/00_vision.md`）、
`docs/00_vision/16_dependency_license.md`（实际在 `docs/03_cross_cutting/`）、
`docs/02_modules/17_detailed_design.md`（实际在 `docs/04_detailed_design/`）……

**修复**：`gvpe-trace fix-paths --apply` 按文件名唯一性机械修复 **24 条路径**
（改动 17 份文档 / 56 处），其余 3 条人工处理（见 §4.5）。

**复验**：T9 从 61 → 0。

### 4.2 编号撞号（2 组，已改号）

**症状**：`GVPE-DOC-13` 与 `GVPE-DOC-21` 各自对应**两份**现行文档，两份文档
的元数据表都自报同一个编号。

| 编号 | 撞号的两份文档 | 实际被引用的含义（统计） |
|---|---|---|
| 13 | `13_v0.8_api_surface.md` / `13_3dgs_future_design.md` | 几乎全部引用指向 **3dgs**（`00_vision` / `01_requirements` / `03_graph_schema` / `04_architecture` / `11_vector_design` / `22_vector_detailed_design` / `26_tech_selection` / `28_workflow`） |
| 21 | `21_shape_basic_design.md` / `21_graph_compiler_detailed_design.md` | 文档引用指向 **graph_compiler**（`02_physics_ontology` / `23_energy_wave` / `24_fluid_fem` / `26_tech_selection` / `27_qa_register` / `28_workflow`），**代码**引用指向 **shape_basic**（`gvpe-shape` 4 处） |

**危害是实打实的**：`gvpe-shape/src/lib.rs:3` 写「依据 `GVPE-DOC-21` §1（基础
shape 详细设计）」，而 `27_qa_register.md:141` 写「`GVPE-DOC-21` §2 关闭了
`ONT-ISS-001`（graph write guard）」——**同一个编号指向两份毫不相干的文档**。
任何「按编号查文档」的工具（含本仓自己的 `28_workflow.md` 文档索引表）都只能
二选一。

**修复**：以 `28_workflow.md` 的**官方索引表**为准（`GVPE-DOC-13` = 3dgs、
`GVPE-DOC-21` = graph_compiler），把两份「占用」编号的文档改号：

- `13_v0.8_api_surface.md` → `63_v0.8_api_surface.md`（GVPE-DOC-63）
- `21_shape_basic_design.md` → `64_shape_basic_design.md`（GVPE-DOC-64）

并同步更新全部引用（`gvpe-shape` 4 处代码注释 + `v0.10_development_plan.md` 6 处）。

**复验**：T2 从 2 → 0；编号总数从 63（去重后）→ 65（去重后），**与文件数一致**。

### 4.3 章节锚点失锚（12 处）

`§N.M` 形式的引用指向目标文档里**不存在**的标题。逐条核验后全部为真缺陷：

| 位置 | 原引用 | 修正 | 理由 |
|---|---|---|---|
| `crates/gvpe-graph/src/lib.rs:21` | `GVPE-DOC-03` §5.3 | §5 前提与约束第 3 条 | 「持久层选型待定」在 §5 前提与约束 |
| `crates/gvpe-memory/src/lib.rs:20` | `GVPE-DOC-08` §2.3 | §2 数据模型 | §2.3 不存在；Slab 释放语义在 §2 |
| `crates/gvpe-memory/src/slab.rs:3` | `GVPE-DOC-08` §2.3 | §8.2 | §8.2 分配策略表含 Slab 条目 |
| `docs/03_cross_cutting/14_performance_budget.md:128` | `GVPE-DOC-15` §15.4 | §13.1 | 基准套件落点在测试层级表 |
| `docs/03_cross_cutting/27_qa_register.md:140` | `GVPE-DOC-11` §11.6（×2） | §11.1 | doc 11 正文只到 §11.5 |
| `docs/03_cross_cutting/27_qa_register.md:236` | `GVPE-DOC-15` §15 | §13.1 | 同上 |
| `docs/03_cross_cutting/27_qa_register.md:152` | `GVPE-DOC-17` §17.3 | §3.2 | doc 17 的 SAP 在 §3.2（该行末列本就写 `D-17 §3.2`） |
| `docs/03_cross_cutting/27_qa_register.md:112` | `GVPE-DOC-17` §18 | （去掉章节号） | doc 17 无 §18 |
| `docs/03_cross_cutting/27_qa_register.md:143` | `GVPE-DOC-17` §18 | （去掉章节号） | 同上 |
| `docs/06_process/28_workflow.md:922` | `D-11 §11.6` | `D-11 §11.1` | 同 doc 11 |
| `docs/06_process/28_workflow.md:406` | 流程定义 §11.35 | 加「本文件」标记 | 该 §11.35 指工作流自身（该章节存在） |

**根因**：本仓各设计文档**正文的章节编号体系互不统一** —— doc 15 用 13.x、
doc 17 用 1–14、doc 02 用 1–26、doc 19 用 19.x、doc 26 用 18.x。引用方
（QA 登记册）有时写「`GVPE-DOC-17` §17.3」（全局章号），有时写
「`GVPE-DOC-17` §3.2」（文档内章号），**同一份文件里两种写法混用**。
本轮只把**引用侧**改到指向真实章节；**编号体系统一**未做（见 §7）。

**复验**：T4 从 12 → 0。

### 4.4 代码 / CI 层的真实缺陷

| # | 缺陷 | 取证 | 修复 |
|---|---|---|---|
| 1 | **CI 必红**：`constraint_rows_regression.rs` 有未使用导入（`JointLambdas` / `build_contact_rows_into` / `build_joint_rows_into`）与未使用变量 `a`。CI 的 `RUSTFLAGS: "-D warnings"` + `clippy --all-targets` 会直接失败 | `cargo clippy -p gvpe-constraint --all-features --all-targets` → 2 warnings | 删除 3 个未使用导入；`a` → `_a` |
| 2 | **AC-02 门禁清单漂移**：PR job 只查 3 个 crate，full job 查 13 个但**漏了 `gvpe-constraint` 与 `gvpe-runtime`** —— 这两个 crate 当时违反 AC-02（依赖 Graph/Vector/…）CI 也不会报 | `.github/workflows/ci.yml:115-120` 与 `:213-217` 的硬编码 `-p` 列表 | 清单**改为从 `Cargo.toml` 的 workspace 成员自动派生**（`sed`+`grep`+`[ -f crates/$c/Cargo.toml ]` 过滤未落地成员），排除图谱空间与 `tools/`。手维护清单不可能再漂移 |
| 3 | **缺口登记悬空**：`gvpe-ffi/src/lib.rs:664` 写「见本文件末尾 `KNOWN_GAPS` #1」，但该文件**根本没有 KNOWN_GAPS 表** | `grep KNOWN_GAPS crates/gvpe-ffi/src/lib.rs` → 仅此 1 处 | 补齐 `gvpe-ffi` 的 `KNOWN_GAPS` 表（5 条，全部有实现/文档依据） |
| 4 | **缺口登记失真**：`gvpe-runtime` KNOWN_GAPS #1 称「**未覆盖**：C ABI 侧尚无关节入口（`gvpe-ffi` 本批未动）」，但 `gvpe_ffi_add_joint` / `gvpe_ffi_remove_joint` / `gvpe_ffi_joint_count` **已完整实现**（含 kind 归一化与参数校验） | `crates/gvpe-ffi/src/lib.rs` 的 `pub extern "C" fn gvpe_ffi_add_joint` 实现体 | 改为「C ABI 侧已有关节入口，但批量读写与预热冲量导入未覆盖（见 `gvpe-ffi` `KNOWN_GAPS` #4）」 |
| 5 | **陈旧事实**：`gvpe-ffi` 文档称「现有 13 个入口」，实际 18 个；且 `## 不做（per ROADMAP.md §2.3）` 指向仓库里**不存在**的 `ROADMAP.md`（路线图实际在仓库根 `README.md` §Roadmap） | `grep '^pub extern "C" fn ' crates/gvpe-ffi/src/lib.rs` → 18；`ROADMAP.md` 在仓库根不存在 | 13 → 18；`ROADMAP.md §2.3` → 仓库根 `README.md` §Roadmap（`gvpe-ffi` 与 `v0.10_development_plan.md` 各一处） |
| 6 | **口径混淆**：`60_module_dependency_matrix.md` 声明「17 个 crate」，而 workspace 实际 15 个 + 1 工具 crate；文中还列了 4 个不存在的 crate | `Cargo.toml` workspace 成员 vs 文档 §1.1 / §3 | 加「**目标拓扑 17 vs 现状 15+1**」的口径澄清段；不改正文设计（那 4 个 crate 是 post-MVP 预留） |

### 4.5 3 处需人工判断的路径
| 失效路径 | 处置 |
|---|---|
| `docs/README.md` | **新建**（工具生成）：`cargo run -p gvpe-trace -- index` 产出按分类目录分组的文档索引，含「代码引用数」列与未引用标记 |
| `docs/ROADMAP.md` | **改指**仓库根 `README.md` §Roadmap（路线图实际在那里） |
| `docs/06_process/66_faq.md` | **新建**：10 条集成方高频问题，答案全部来自本仓代码与文档并注明出处（`gvpe-it/src/scenario.rs` 的「v0.9 缺 `gvpe_ffi_add_body`」、`WorldConfig::warm_start` 的实测结论、`deterministic` 是占位开关、C ABI 关节入口现状、关节行每子步从零构建、无 CCD、配置旋钮默认值、发散守卫 / 限速、确定性守护测试位置、文档索引位置）。**2026-12-14 追加：原文件名 `FAQ.md`（无编号、不进追踪索引）已改名为 `66_faq.md`（WBS 1.4.5），本行路径随之更新** |

---

## 4A. 审计中撞见的**既有**缺陷（先于本轮存在）

`dev` HEAD（`7bab166`）本身就带着 **3 个失败测试**，`cargo test --workspace
--all-features` 在 `dev` 上就是红的。本轮处理：一条修掉（明确的测试断言笔误），
两条**不动**（属其他车道在制品 / 数值算法级改动），如实落档。

> **本轮改动未引入任何失败**：本轮对 `crates/gvpe-constraint/tests/
> constraint_rows_regression.rs` 的改动只有「删 3 个 clippy 判定为未使用的导入」
> 与「另一个测试里的 `a` → `_a`」（`cargo clippy` 原报 `unused_imports` /
> `unused_variables`），不涉及失败用例所调用的任何符号；`gvpe-dynamics` 与
> `gvpe-collision` 的失败用例所在文件本轮只改了断言表达式与诊断消息。

### 4A.1 已修：凸包 Euler 特征数断言写错

`crates/gvpe-collision/tests/narrow_phase_regression.rs` 的
`convex_hull_is_a_closed_surface_with_euler_characteristic_two` 断言
`v + 2 == e + f`（实测 `10 == 30` → 红）。但闭合凸曲面的 Euler 公式是
`V - E + F = 2`，实测 `8 - 18 + 12 = 2` ✓ —— **几何是对的，断言写错了**。

修复：改为 `v as i64 - e as i64 + f as i64 == 2`。

> 注：`dev` 工作树里另有一份**未提交**的同款修改（属于 `reg-collision` 车道），
> 内容与本修复一致，合并不会冲突。

### 4A.2 未修：GJK 在「凸包 × 盒 重叠」上判分离，而 SAT 路径判重叠

**症状**（实测，带诊断信息的断言输出）：

```
sat_convex_hull_box_matches_gjk_epa_on_overlapping_cube_and_box
  兜底路径的 GJK 必须判相交，实测 Separated { distance: 1.5,
    normal_a_to_b: Vec3 { x: -0.33333334, y: 0.6666667, z: 0.6666667 } }
```

**关键矛盾**：同一对几何体，**SAT 专路**（`sat_convex_hull_box`）报
`Overlapping` 且深度与 EPA 一致（该断言通过），**GJK 兜底路**却报 `Separated`。
两条窄相路径对同一对形状**结论相反**。

**观察到的线索**：
- 返回的 `distance = 1.5` 恰是**两形状中心距**（OBB 中心 x=1.5，凸包中心在原点），
  说明 GJK 的搜索**几乎没有推进**就终止了；
- `narrow_phase.rs:153-158` 的「support 点已在单纯形内 → 判分离」早退分支
  疑似有缺陷：标准 GJK 里 support 点重复恰恰意味着**原点在单纯形内**（即相交），
  直接返回 `Separated` 会把相交判成分离；
- `narrow_phase.rs:186` 迭代上限也是「保守返回分离」。

**为什么本轮不修**：
1. 该文件属 `reg-collision` 车道（`D:\Physis\.worktrees\reg-collision`），
   `dev` 工作树里已有该车道**未提交**的诊断性改动（给断言消息补上实际返回值）——
   本轮把同一处诊断也补进了本分支（内容一致，合并不冲突），但**不重复实现**它的修复；
2. 修 GJK 需要逐行核对 `do_simplex` 的单纯形退化处理与终止判据，属于数值
   算法级改动；**在没有独立验证的情况下改它，比留着它更危险**。

**影响面**：只在「点云凸包 × 盒」且走 GJK/EPA 兜底路时触发；SAT 专路优先，
故窄相主路径不受影响。但这确实是一条**两条路径结论相反**的真实缺陷。

**建议**：单开一条车道（或并入 `reg-collision`）复现并修 `narrow_phase.rs` 的
GJK 早退分支；修完应补一条「SAT 与 GJK 对同一对形状结论一致」的守护测试。

### 4A.3 未修：关节 warm-start 冲量错位（实际 5，期望 4）

**症状**（实测）：

```
crates/gvpe-constraint/tests/constraint_rows_regression.rs:67
  known_gap_duplicate_joint_specs_share_one_warm_start_key
  后写入的冲量胜出: 实际 5，期望 4，容差 0.000001
```

**含义**：该用例往 `JointWarmStartCache` 连写两条**内容相同**的关节规格，
先写 `[1,2,3]`、再写 `[4,5,6]`。按「后写入胜出」，每个关节行读到的 `lambda`
应是**最后写入那条的第 0 个分量 = 4.0**；实测读到的是 **5.0** —— 即**第 1 个
分量**。这是**分量错位一位**的迹象，不是精度问题。

**为什么本轮不修**：它在 `gvpe-constraint` 车道（`D:\Physis\.worktrees\
reg-collision` 之外的约束层）内，且修复需要先判定「错位」发生在
**缓存写入**、**键→行映射**还是**行→lambda 分量**哪一层 —— 这需要专门的
复现与守护用例，超出本轮（追踪方法论）范围。

**建议**：单开车道，用一条最小用例钉住「键 → 行 → lambda 分量」的对应关系。

### 4A.4 未修：自由落体线速度严重偏离闭式解（实际 -495.40，期望 -9.81）

**症状**（实测）：

```
crates/gvpe-dynamics/tests/timestepper_regression.rs:58
  free_fall_matches_discrete_semi_implicit_closed_form
  第 N 步的线速度: 实际 -495.4049，期望 -9.809999，容差 0.001
```

**含义**：半隐式 Euler 的闭式解是 `v_n = n·g·dt`。期望值 `-9.81`（= `g·dt`，
即第 1 步），实测 `-495.40`，**约为期望的 50.5 倍**，且方向一致。量级差得
这么大，指向**步长累乘 / 步数**层面（例如把 `dt` 当成了累计时间、或步数用了
不同的约定），而不是浮点精度。

**为什么本轮不修**：`gvpe-dynamics` 属 `reg-solver` / `reg-runtime` 车道范围，
且这是**物理数值正确性**问题 —— 在没有独立推导闭式解并逐位核对之前动手，
风险大于收益。

**建议**：单开车道，先用「1 步 / 2 步 / N 步」的闭式解逐位对照定位偏差来源。

---

## 4B. 自审（self-review）中发现并修掉的问题

交付前的自审（按「假设自己写错了」逐条透镜）发现 3 处问题，全部当场修掉：

| # | 问题 | 性质 | 处置 |
|---|---|---|---|
| 1 | **CI 的 AC-02 检查丢了 feature 组合覆盖**。旧 PR job 用 `--no-default-features` 查 3 个 crate，新实现只查默认 feature 集 —— 覆盖**回退**了（`--no-default-features` 在检出能力上是默认集的子集，但它覆盖了「另一个 feature 组合」这一维度） | 真回退 | 改为 `--all-features`：比默认集**更严**，能抓出被可选 feature 藏起来的依赖。已实测：当前树上无误报（exit 0），且 grep 对真实的 `gvpe-graph` 行确实命中 |
| 2 | **`60_module_dependency_matrix.md` §8.1 仍写着旧的硬编码 crate 清单** —— 正是本轮修掉的那类漂移。同一件事当时有**三份互不相同的清单**（本文档 / PR job / full job） | 文档↔实现漂移 | §8.1 改写为与实现**逐字一致**的派生脚本，并说明派生规则与 `--all-features` 的理由 |
| 3 | **本轮新增的 `gvpe-it → gvpe-runtime` 依赖边没被记录进模块依赖矩阵**（在一部专门讲追踪的提交里引入追踪漂移） | 自相矛盾 | §3 补 `gvpe-mock` / `gvpe-it` 行；§2 表后补「表外补充」段，逐条列出 `gvpe-mock` / `gvpe-it` / `gvpe-trace` 的实际依赖边（含本次新增的那条及其引入原因） |

自审还做了这些**实证**（不是"看一遍觉得没问题"）：

- **CI 片段真跑一遍**：用 Git Bash 实际执行了本轮写进 `ci.yml` 的两段 shell
  ——AC-02 清单派生出 **14 个 crate**（含旧硬编码清单漏掉的 `gvpe-constraint`
  与 `gvpe-runtime`）、当前树无误报、grep 对真 `gvpe-graph` 行确实命中；
  `gvpe-trace` 那一段（gate + 两次 diff）也实跑通过：
  `REPORT DIFF: OK` / `INDEX DIFF: OK`。
- **生成物无机器特定内容**：全量扫描 `TRACEABILITY.md` / `docs/README.md`，
  绝对路径 / 盘符 / `/tmp/` 命中数 **0** —— 否则 CI 的 diff 会在别的机器上
  恒红。
- **FAQ 事实抽查**：`warm_start_toggle_does_not_change_results` 确实存在于
  `crates/gvpe-runtime/src/tests.rs:756`；两个 golden 测试文件确实存在。
- **无调试残留**：新代码里 `dbg!` / `TODO` / `todo!` / `unimplemented!` 命中 0
  （`XXX` 的命中是占位符判定逻辑本身，`eprintln!` 的命中是 CLI 错误输出）。

---


---

## 5. 交付物 C：5D 因果实验台

### 5.1 为什么需要

「把 X 改了会怎样？」是 5D 体系里因果实验的核心问法。在本仓历史里，这类问题
一直被**散文**回答：「改 X 会更稳 / 更软 / 可能改变结果」——没有可执行的观测
手段，于是「改不改」变成了口味之争。

### 5.2 形态

`crates/gvpe-it/src/causal.rs`（~400 行）：

- `Scenario` —— 只描述**初值**（位置 / 形状 / 质量），不描述运动；
- `compare(scenario, baseline, variant, dt, frames)` —— 同一场景、两组
  `WorldConfig`、同样帧数，**逐帧逐体**比较；
- `DivergenceReport` —— **首个分歧帧**、**首个分歧 body**、最大位置 / 线速度 /
  角速度偏差、是否**逐位完全一致**、分歧采样。

逐位比较用 `f32::to_bits()`（能区分 `0.0` 与 `-0.0`），不是容差比较 —— 容差
比较会把「浮点末位不同」判成一致，从而掩盖真正的分歧。

### 5.3 实测结论（5 个测试全绿）

| 实验 | 结论 |
|---|---|
| 同配置 vs 同配置 | 逐位一致（阴性对照） |
| `warm_start: true` vs `false`（240 帧） | **逐位完全一致** —— 这把 `WorldConfig::warm_start` 文档里「本字段不改变任何求解结果」那句断言**实测**了一遍。测试写成绊线：一旦 warm-start 真的开始生效，测试会红，那正是需要重新走一次拍板的信号 |
| `substeps: 1` vs `2`（60 帧） | **分歧**，且能**定位**首个分歧帧（不是只给「有差异」） |
| `max_speed: None` vs `Some(1.0)`（120 帧） | **分歧** —— 把「限速会静默改变动量」这句文档断言量化出来 |

---

## 6. 交付物 D：门禁自证（变异测试）

**「测试通过」不等于「测试有效」。** 一条永远返回 PASS 的规则也能让「所有测试
通过」成立。因此 `tools/gvpe-trace/tests/gate_mutation.rs` 对每条规则**注入一个
已知缺陷**，断言门禁确实变红：

- **合成仓库**：9 条规则各一个用例 + 1 个**阴性对照**（干净仓库必须 0 error，
  否则「能报错」可能只是「什么都报」）；
- **反向用例**：占位符路径（`docs/reviews/<评审类型>/DR-XXX.md`）不得被判为
  断链；
- **真实仓库金丝雀**：把本仓真实内容复制到临时目录，注入一个悬空编号
  （`GVPE-DOC-4242`），断言门禁变红 —— 证明规则在真实文档密度下同样有效；
- **真实仓库现状断言**：真实内容必须 0 error —— 这条让「门禁全绿」有意义。

**结果：13/13 通过**（加上库内 26 个单测，共 39 个）。

---

## 7. 交付物 E：CI 接入

`.github/workflows/ci.yml` 的 `pr-checks` job 新增一道门禁：

```yaml
- name: 5D 追踪闭环门禁 (gvpe-trace)
  run: |
    cargo run -p gvpe-trace -- check --repo .
    cargo run -p gvpe-trace -- report --repo . --out /tmp/TRACEABILITY.md
    diff -u docs/07_traceability/TRACEABILITY.md /tmp/TRACEABILITY.md || exit 1
    cargo run -p gvpe-trace -- index --repo . --out /tmp/README.md
    diff -u docs/README.md /tmp/README.md || exit 1
```

两道 diff 让**入库的生成物不可能与代码悄悄脱节**（手改矩阵会被 diff 出来）。

它补的是 CI 里的空缺：原有 8 道门禁全在查「代码是否正确」，**没有一道在查
「文档与代码是否还对得上」**。

---

## 8. 遗留与未做（诚实清单）

| 项 | 状态 | 原因 |
|---|---|---|
| 设计文档**正文章节编号体系统一** | **未做** | 影响 10+ 份文档的正文重编号。本轮只把引用侧改到指向真实章节 |
| `KNOWN_GAPS` 缺口登记的**单一真源** | **未做** | 现状是 8 个 crate 各一张表、3 种异质格式（`gvpe-island` 无状态列、`gvpe-dynamics` 是无状态编号列表）。本轮只补齐了缺失的 `gvpe-ffi` 表并修正了一条失真声明 |
| 需求 ID（`GVPE-FR-*` / `GVPE-NFR-*`）的**代码侧引用覆盖率** | **仍为 2/20 = 10%** | 1D→5D 的需求层断链。本轮工具只覆盖「文档 ID ↔ 代码」这一层；需求 ID 体系是更大的工程 |
| `AC-01` ~ `AC-04` 的**可验证化** | **未做** | AC-03 指向的 `gvpe-compiler` crate 不存在；AC-04 是纯文档评审 |
| **维度继承链**（1D→2D→3D→4D→5D 可导航） | **未做** | v10 的核心交互能力，GVPE 侧需要一个前端才有意义 |
| 归档世代（`docs/archive/`，13 份）与现行世代的**编号撞号** | **仅警告，未消除** | 13 个编号跨世代重号。门禁把它报成 T8 warning；消除它需要给归档件改号或引入世代前缀，是一次独立的归档治理 |
| T6 孤立文档（20 份设计文档无代码引用） | **仅警告** | 多数是 post-MVP 设计与过程文档（如 `59_algorithm_pseudocode_atlas.md` 自述「用类 Python 伪代码，不直接可执行」）。需要产品/架构判定哪些该落到代码 |
| `docs/07_traceability/TRACEABILITY.md` 的**生成物入版本控制** | 已入库，且 CI 用 diff 守住 | — |
| **GJK 在「凸包 × 盒 重叠」上判分离**（先于本轮存在的真实缺陷） | **未修，已落档** | 属 `reg-collision` 车道在制品；数值算法级改动不宜在无独立验证时动手（§4A.2） |
| **关节 warm-start 冲量错位一位**（先于本轮存在） | **未修，已落档** | 属 `gvpe-constraint` 车道；需先定位错位发生在写入 / 键→行映射 / 行→分量哪一层（§4A.3） |
| **自由落体线速度偏离闭式解 50.5 倍**（先于本轮存在） | **未修，已落档** | 属 `gvpe-dynamics` 车道；物理数值正确性问题需独立推导闭式解后动手（§4A.4） |

---

## 9. 复现命令

```bash
cd D:\Physis\.worktrees\tune-5d
$env:PATH = 'C:\Users\leo19\AppData\Local\Codex\cargo-1.99.0\bin;' + $env:PATH

# 门禁（0 error → 退出码 0）
cargo run -p gvpe-trace -- check --repo .

# 门禁自证（39 个测试）
cargo test -p gvpe-trace

# 因果实验台（5 个测试）
cargo test -p gvpe-it causal

# 全量
cargo clippy --workspace --all-features --all-targets -- -D warnings
cargo test --workspace --all-features
```

---

## 10. 与 v10 图集的关系

本轮**没有**改动 v10 图集本身（它在 `docs/atlas-v10` 分支上，与 `dev` 无交集）。
本轮做的是**把 v10 的方法论落到 GVPE 上**：

| v10 概念 | 本轮在 GVPE 的落地 |
|---|---|
| traceability 矩阵（真 ID、双向、机检） | `gvpe-trace` 的 9 条规则 + 生成的 `TRACEABILITY.md` |
| 4 道机器门禁 | 新增第 9 道（追踪闭环）+ 变异自证 |
| 变异测试（门禁必须能失败） | `tests/gate_mutation.rs` 13 个用例 + 真实仓库金丝雀 |
| 5D 因果实验 | `crates/gvpe-it/src/causal.rs` |
| 确定性纪律 | 逐位比较（`f32::to_bits()`），沿用 DEC-006 |
| canonical model（单一真源） | 部分落地（生成物 + CI diff），缺口登记的单一真源**未做** |
| 维度继承链 | **未做** |

---

## 11. 对抗审查修正记录（2026-12-03）

> **本节是追加，不是改写。** 上面的 §0 ~ §10 保留 2026-10-24 当时的原始记录
> 与结论；本节记录 2026-12-03 一次**独立对抗审查**对它的复核结果。
> 凡是被本节推翻的判断，原文**不改**（保留原始叙事），只在这里标注纠正 ——
> 否则后来的人无法分辨「当初就是这么想的」与「后来才想明白的」。

### 11.1 审查方式

| 维度 | 做法 |
|---|---|
| 独立性 | 2 名只读 verifier 独立复核（规则自洽性 / 因果实验台与 CI 接线），互不参照 |
| 复核口径 | 每条结论都回到**一次资料**（源码 / 生成物 / 实测输出）确认，不采信报告叙述 |
| 复现环境 | 独立 `CARGO_TARGET_DIR`（避开共享缓存的锁竞争与**陈旧二进制假绿**） |

### 11.2 发现与处置

| ID | 级别 | 发现 | 证据 | 处置 |
|---|---|---|---|---|
| F-1 | **CRITICAL** | **入库的追踪矩阵是 Windows 生成的**（316 个 `\` / 145 行），而 CI 在 `ubuntu-latest` 上重新生成后逐行不同 ⇒ `diff -u` **每次必红** | `report.rs:182` 用 `entry.path.display()`（平台原生分隔符），而同文件的反向矩阵却做了 `.replace('\\', "/")`；`docs/07_traceability/TRACEABILITY.md` 实测 316 个反斜杠、0 个正斜杠路径 | 新增 `model::slash_path()`，**所有进入生成物的路径**统一走它；`rules.rs` 14 处 `.display()` 全部替换；重新生成两份生成物（反斜杠计数 316 → **0**） |
| F-2 | **HIGH** | **生成的文档索引里 66 条链接全是死链**：把仓库根相对路径写进了位于 `docs/` 的文件 | `docs/README.md` 实测：66 条 `](docs/...)` 链接，相对 `docs/` 解析后指向 `docs/docs/...`（不存在） | 生成器改为输出**相对于索引自身所在目录**的路径；实测 67 条 `.md` 链接**全部可解析** |
| F-3 | **HIGH** | **`cargo fmt --all -- --check` 失败** ⇒ CI 的 format 门禁必红 | 本轮**新增/改动**的 `tools/gvpe-trace/src/*.rs`（7 个文件）+ `crates/gvpe-it/src/causal.rs` + `crates/gvpe-constraint/tests/constraint_rows_regression.rs` 全部未过 rustfmt | `cargo fmt --all`；实测 fmt 差异数 **0** |
| F-4 | **CRITICAL** | **因果实验台的 warm-start 绊线是「恒真」的**：场景是**单球自由落体**，而 warm-start 只作用于**接触行** ⇒ 零接触 ⇒ 开关开/关必然逐位相同，**与 warm-start 是否生效无关** | `gvpe-runtime/src/world.rs:1621` 的 warm 缓存只喂给 `ContactConstraint::build_with_warm_start`；运行时自己的守卫测试（`gvpe-runtime/src/tests.rs:756`）用**地面 + 3 球堆叠**，并明写「接触持续存在 ⇒ 缓存必然命中，**否则本测试证明不了任何事**」 | 实验台新增 `RunStats`（累计接触数 / warm 命中数）与 `run_with_stats()`；绊线场景改为**有接触**的堆叠，并**先验证前提**（接触数 > 0、命中数 > 0、关闭侧命中数 == 0）再下结论；另加**阴性对照**（同一场景下 `max_speed` 变化必须被检出） |
| F-5 | **HIGH** | **门禁对「断链」有一整类盲区**：T3 只认带编号的链接、T9 只认反引号里的路径 ⇒ 形如 `[文字](目标.md)` 的链接**两道规则都看不见** | 实测：门禁在含 66 条死链的树上报「**0 error**」 | 新增 **T10 `broken-markdown-link`**（error）+ 3 个合成用例 + 1 个真实仓库金丝雀；变异自证 13 → **17** |
| F-6 | **MEDIUM** | **变异自证的量具本身有缺陷**：`copy_repo_content` 只复制 `docs/` 与 `crates/`，**不复制仓库根的 `.md`** ⇒ 指向根的链接（`../../BUILD_VERIFICATION.md`）在副本里不存在 ⇒ 「真实仓库是干净的」断言会因**量具缺陷**而红 | 首次跑 T10 时报出 2 条断链，逐条核对后确认两个目标**在真实仓库里都存在** | `copy_repo_content` 补上仓库根 `.md` |
| F-7 | **MEDIUM** | **§4A.4「自由落体偏离闭式解 50.5 倍」是误诊**：那是**测试漏了 `finalize`**，不是引擎的数值问题 | 力是**累加**语义（`F += m·g`），清零是 `finalize` 的职责（`DynamicsWorld::step` 主循环即 `predict → integrate → finalize → validate`）。漏掉 `finalize` 时速度 = `g·dt·N(N+1)/2` = `5050 × (−0.0981)` = **−495.4049**，与实测值**逐位相同**；比值 **50.5 = (N+1)/2**（N=100）正是三角数累加的指纹 | 测试补上 `finalize(&mut body)`；`gvpe-dynamics` 该套件 **26/26 绿**。**引擎未改** |
| F-8 | **MEDIUM** | **§4A.3「关节 warm-start 冲量错位一位」也是误诊**：引擎的映射是对的，错的是断言本身 | `apply_joint_warm_start`（`warm_start.rs:544-546`）按 `r.lambda = lambdas.warm_lambda(index)` **逐行对齐**；同一文件里**已通过**的对照测试正是逐行断言（1.0 / 2.0 / 3.0）。失败的用例却断言「所有行都等于 4.0」⇒ 第 1 行读到 5.0 时被当成「错位一位」 | 断言改为逐行期望（4.0 / 5.0 / 6.0 × 2 个关节）；`gvpe-constraint` 该套件 **25/25 绿**。**引擎未改** |
| F-9 | **LOW** | 变异自证的「量具污染被测物」风险：T10 用例必须作用在**临时副本**上 | `tests/gate_mutation.rs` 的 `copy_repo_content` 只写临时目录 | 已满足，无需处置 |

### 11.3 仍然遗留的 1 条（且原诊断需要改写）

| 项 | 内容 |
|---|---|
| 症状 | `sat_convex_hull_box_matches_gjk_epa_on_overlapping_cube_and_box` 仍红：GJK 兜底路判 `Separated { distance: 1.5 }`，而 SAT 专路判 `Overlapping`（深度 0.5） |
| **原诊断（§4A.2）已被实测推翻** | 原文怀疑「support 点已在单纯形内 → 判分离」的早退分支。**实测该分支从未触发**（插桩打印证明：每次迭代都走的是收敛判定） |
| **实测到的真实机制** | GJK 的搜索方向在 **`(-0.5, 1, 1)` ↔ `(15, 10, 10)` 之间来回振荡**，直到 `MAX_ITERATIONS` 用尽，才由 `narrow_phase.rs:186` 的「保守返回分离」兜底。根因在 `do_triangle` 的 voronoi 区域判定：本例中原点**恰好落在**三角形 abc 所在平面上（`abc·ao = 0`），区域分类退化到「顶点 A」⇒ 方向回到 `-a` ⇒ 与上一轮完全相同 ⇒ 无限振荡 |
| 附带发现 | `do_line` 的方向是 `cross.cross(ab)`，它与正确方向**平行但长度放大了 `|ab|²` 倍**（本例 34 倍）⇒ `closest_dist` 被放大 ⇒ 报出的距离 1.5 也不是真实间距 |
| 处置 | **本轮不改数值算法**。依据本仓纪律「无独立推导不改数值路径」，且该缺陷属 `reg-collision` 车道（D-02 决策项，推荐并入该车道）。已把上述**实测机制**（可复现的插桩轨迹）交给该车道，替换掉原先的猜测性定位 |
| 验收要求（不变） | 「SAT 与 GJK 对同一对形状结论一致」守护测试 + 随机形状对 proptest |

### 11.4 复核后的状态

| 项 | 修正前 | 修正后 |
|---|---|---|
| 失败测试 | 3 | **1**（仅 GJK，且已交出可复现机制） |
| `cargo fmt --all -- --check` | 红 | **绿**（差异 0） |
| `cargo clippy`（本分支触及的 crate：gvpe-trace / gvpe-it / gvpe-constraint / gvpe-dynamics） | 红 | **绿**（exit 0） |
| `cargo clippy --workspace --all-features --all-targets -- -D warnings`（**全工作区**） | 红 | **仍红** —— 但**先于本轮存在**：告警集中在 `gvpe-math` / `gvpe-core` / `gvpe-memory` 的**未被本轮触及**的文件（`len_zero` / `suboptimal_flops` / `ref_as_ptr`）。这些属 `reg-*` 车道在制品范围（`dev` 工作树里已有 `gvpe-memory` 的未提交修复），本轮**不越界处理**。**注意**：原 §0 写的「`gvpe-it` clippy 零告警」是**不准确**的 —— `gvpe-it` 自己的 `physics_scenario.rs` / `physics_crate.rs` 也有先于本轮存在的告警，本轮已就地修掉 |
| `cargo test --workspace --all-features` | 3 红 | **1 红** |
| `gvpe-trace check` | 0 error / 33 warning | **0 error / 33 warning**（10 条规则） |
| 生成物与平台无关性 | **不成立**（316 个 `\`） | **成立**（0 个 `\`；两条 diff 在 Linux 上也一致） |
| 门禁盲区 | 断链整类漏 | **T10 补上**（含变异自证 + 真实仓库金丝雀） |
| 因果实验台绊线 | **恒真** | **有前提、有对照**（接触数/命中数先验 + 阴性对照） |

---

## 12. 商业化收口（2026-12-10）

> 本节同样是**追加**。§0 ~ §11 保持原貌；本节记录 2026-12-10 一轮以
> 「门禁全绿可发布」为口径的收口工作，以及它对 §11.3 / §11.4 的纠正。

### 12.1 验收发现：§11 的「原文不改」声明当时**不成立**（已恢复）

`03bbc2a` 对本文件的改动是 **78 增 / 14 删**，而 §11 开头写的是
「本节是追加，不是改写……原文不改（保留原始叙事）」—— 两者**自相矛盾**。
被就地改写的 7 处：

| 位置 | 原文（2026-10-24） | 被改写成 |
|---|---|---|
| §0 门禁工具 | `9 条规则` | `10 条规则` |
| §0 变异自证 | `13/13` | `17/17` |
| §0「遗留的红」整段 | 3 条红（§4A.2 / §4A.3 / §4A.4） | 1 条红 + 另两条「被证明是断言写错」 |
| §0 验证状态 | `39 个测试（26 单测 + 13 变异自证）` | `43 个测试（26 单测 + 17 变异自证）` |
| §3.1 目录注释 | `数据模型 + 9 条规则定义` | `+ 10 条规则定义` |
| §3.2 标题 | `### 3.2 9 条规则` | `### 3.2 10 条规则` |
| §6 / §7 / §10 | `13/13` / `39 个测试` / `9 条规则` / `13 个用例` | `17/17` / `43 个测试` / `10 条规则` / `17 个用例` |

**处置**：按「报告修正必须追加而非改写」的纪律，把这 7 处**恢复为 2026-10-24 原文**，
使 §11 的声明成立；对应纠正全部留在 §11.2 / §11.3 / §11.4 与本节。
（§3.2 表格里新增的 T10 行与说明是**新增**，保留。）

### 12.2 唯一红测试已关闭（纠正 §11.3 / §11.4）

§11.3 记录的是「本轮不改数值算法，只交出实测机制」。2026-12-10 起按
「商业化不能带着判错分离的窄相」**直接修**：

| 项 | 内容 |
|---|---|
| 症状 | `sat_convex_hull_box_matches_gjk_epa_on_overlapping_cube_and_box`：GJK 判 `Separated { distance: 1.5 }`，SAT 专路判 `Overlapping`（深度 0.5） |
| §11.3 已定位的机制（成立） | 原点恰在三角形平面上 ⇒ `do_triangle` 区域分类退化到顶点 A ⇒ 方向回到 `-a` ⇒ 振荡到 `MAX_ITERATIONS` 兜底；`do_line` 方向被放大 `|ab|²` 倍 |
| **本轮补充发现的两处** | ① 四面体**只检查 3 个面（漏 `BCD`）** ⇒ 原点在 `BCD` 面外侧时误判相交；② 面法向**不按对顶点归一朝向** ⇒ 顶点绕向一变，区域分类整体反向 |
| 新实现 | Christer Ericson《Real-Time Collision Detection》§5.1.2 / §5.1.5 / §5.1.6 的显式最近点：线段 / 三角形 / 四面体都返回最近点 `v` 与支撑子集；四面体逐面用「原点与对顶点是否分处平面两侧」判定（**朝向由对顶点决定，与绕向无关**）；终止判据用标准进展量 `|v|² - w·v`，距离取 `|v|` |
| 数值保护（守护用例抓出） | **近**退化三角形（分母极小但未触发退化阈值）上，重心坐标会跑出 `[0, 1]`，面区域的解落在三角形**外**、比边上的最近点更远。三角形上离原点最近的点必然是「面区域解」与「三条边上的最近点」里更近的那个 ⇒ 两者取小。这是守护用例 `triangle_closest_point_matches_brute_force_including_degenerate` 在改用 `mul_add` 后**实际报红**才暴露的，实现与测试互相纠错 |
| 守护 | 4 条**独立判据**用例（不重复实现里的判据）：四面体「原点在内」与**重心坐标法**交叉验证（2000 例）；绕向无关性（3 种重排 × 500 例）；三角形最近点与暴力枚举一致（含共线 / 重合退化）；线段端点钳制与退化 |
| 实测 | 该测试转绿；`cargo +1.98.1 test --workspace --all-features` **0 红**（原 1 红） |

### 12.3 全工作区 clippy 清零（纠正 §11.4「仍红」）

§11.4 记录全工作区 `-D warnings` 仍红。2026-12-10 清零，共 22 条：

| 文件 | 处置 |
|---|---|
| `gvpe-collision/src/narrow_phase.rs` | 3 处 `suboptimal_flops` 改 `mul_add`（voronoi 区域判定的行列式式子）；测试内 1 处 `mul_add` + 1 处 if 表达式写法 |
| `gvpe-collision/tests/narrow_phase_regression.rs` | unused `i1` / `i2`；`usize` → `i64` 改 `i64::try_from`；`len() >= 1` 改 `!is_empty()`；解析深度参考值改 `mul_add` |
| `gvpe-math/tests/mat3_matrix_product.rs` | `mat` 改 `const fn` |
| `gvpe-math/tests/integration_math_invariants.rs` | 两处教科书展开式**显式豁免** `suboptimal_flops` —— 断言的是「公式长什么样」，容差远大于融合乘加的末位差 |
| `gvpe-memory/tests/integration_allocator_limits.rs` | `p as *const T` 改 `std::ptr::from_ref(p)`（与 `dev` 工作树里那份未提交修复**逐字节一致**，blob `6d85000`） |
| `gvpe-runtime/tests/known_gap_rotated_body_instability.rs` | 单变量对照表显式豁免 `float_cmp` —— 表里是字面量常量，「必须严格相等」正是该测试要守护的东西 |

实测：`cargo +1.98.1 clippy --workspace --all-features --all-targets -- -D warnings` → **exit 0**；
`cargo +1.98.1 fmt --all -- --check` → **exit 0**；
`RUSTFLAGS="-D warnings" cargo +1.98.1 test --workspace --all-features` → **exit 0（0 红）**
（CI 的 `env.RUSTFLAGS: "-D warnings"` 是全局的，测试编译的 rustc 告警同样会红，故按同一口径复验）。

### 12.4 工具链保真度（新增提醒）

主检出 `D:\Physis`（detached 在 atlas v10 提交线）的 `rust-toolchain.toml` 仍是**旧版
`channel = "stable"`**，而 `dev` / 本分支钉的是 `1.98.1`。任何在主检出 cwd 下跑的
`cargo` 都会落到 **stable**（rustup 按 **cwd** 解析 toolchain，而不是按 `--manifest-path`）。
因此本轮全部验证都显式写 `+1.98.1`。**凡是要复现门禁结论的命令，都必须带 `+1.98.1`**，
否则验证的是另一个编译器。

### 12.5 仍未做（如实）

| 项 | 状态 |
|---|---|
| 合入 `dev` | **未做**。`dev` 工作树里另一个会话遗留 2 个未提交文件（静置 7 天，无进程在跑）；本轮**不 stash / 不代提交 / 不动他人工作树**。已实测：本分支是 `dev` 的后代（可快进）。**两份未提交文件的当前关系**（2026-12-10 提交后实测）：`crates/gvpe-memory/tests/integration_allocator_limits.rs` 与本分支**逐字节一致**（同为 `6d85000`）；`crates/gvpe-collision/tests/narrow_phase_regression.rs` **已不一致** —— `dev` 未提交的是 `04be73e`，本分支在本轮 clippy 清理后是 `3dfc1f9`（在 `04be73e` 基础上又修了 unused `i1`/`i2`、`usize`→`i64` 改 `try_from`、`len() >= 1` 改 `!is_empty()`、解析深度改 `mul_add`）。因此 `git merge --ff-only` 仍会被「local changes would be overwritten」拒绝，且这次**不是**无损覆盖：需要先由人决定如何处置 `dev` 工作树那两份未提交改动 |
| 真实 Linux runner 上的 CI | **未实跑**（未 push）。CI 步骤与生成物一致性由本地 `+1.98.1` 实测 + 源码推得 |
| push | **未做**（未获指令） |

**2026-12-12 更正（追加，不改写上表）**：上表「合入 `dev`」一行**已作废** —— 实测
`dev` == `tune/5d-traceability` == `4857aad`
（`rev-list --left-right --count dev...tune/5d-traceability` = `0 0`），两个工作树均干净。
合入由人执行（丢弃 dev 工作树那两份未提交改动 + `merge --ff-only`），**不是 agent 自动执行**。
`push` 与「真实 Linux runner 上的 CI」两行**仍然成立**：`dev` 领先 `origin/dev` 139 个提交，
未 push；workflow 仅在 `push` / `pull_request` 到 `main` / `dev` 时触发。

附一条自我更正：本轮曾把 dev 未提交内容导出为
`D:\Physis\.worktrees\dev-uncommitted-20261211.patch` 并称「零丢失备份」—— 该补丁
**实际不可用**（PowerShell `Out-File` 把 LF 改写为 CRLF，`git apply --reverse --check` 报
`patch does not apply`）。合入完成后它已无用途，且删除被本地安全策略拦下（`mavis-trash`
不可用），需人工清理。

### 12.6 WBS 6.1.4「随机形状对 proptest」已补齐（2026-12-11）

§12.2 关闭了唯一红测试，但当时的守护只有**一个固定参数**的差分用例
（`sat_convex_hull_box_matches_gjk_epa_on_overlapping_cube_and_box`）。固定用例只能证明
「这一对形状没分叉」，证明不了「换一对形状也不分叉」—— 6.1.4 的另一半（随机形状对）
当时**仍未做**（见 §12.5 之前一版的 WBS 状态）。本轮补齐。

**落地内容**

- 新增 `crates/gvpe-collision/tests/sat_gjk_differential_proptest.rs`：随机点云凸包
  （8..=16 点，`[-1.5, 1.5]³`）× 随机旋转盒（半尺寸 `[0.2, 1.0]³`，随机轴 + 随机角），
  256 cases。断言两条：① SAT 与 GJK 对「**是否重叠**」的布尔结论必须一致；
  ② GJK 判重叠时 EPA 必须产出**有限、正深度、单位法向**的穿透信息。
  边界带 `|margin| < 1e-3` 跳过（两条路径容差不同，恰好相切时的差异是容差噪声而非分叉）。
- `crates/gvpe-collision/Cargo.toml` 新增 `[dev-dependencies] proptest = { workspace = true }`
  —— **工作区既有依赖**（`gvpe-island` 已在用），不新增外部依赖、不改发行物依赖树；
  proptest 1.12.0 声明 `rust-version = 1.85` < MSRV 1.98.1，不影响 MSRV 门禁。

**这条守护不是空转（实测）**

用一次性探针（512 例、固定种子，**已删除、不入库**）量化四类出口：

| 出口 | 计数 |
|---|---|
| 退化 hull（`status != Full`） | 0 |
| SAT 专路返 `None` | 0 |
| 落在容差带 `|margin| < 1e-3` | 3 |
| **真正进入布尔一致性断言** | **509 / 512** |

进入断言的样本里 SAT 判重叠 263 / 判分离 249，GJK 判重叠 261 / 判分离 248 —— **两侧均衡**，
不存在「全是分离 ⇒ 断言退化成单边」；GJK 判重叠的 261 例中 EPA 返 `None` 的为 **0**。

**变异对照：它对重写前的 GJK 确实会红**

把 `crates/gvpe-collision/src/narrow_phase.rs` 临时回退到 `5b06ab0^`（标准 closest-point
重写**之前**的实现）后跑同一条守护 → **FAILED**，失败的正是布尔分叉断言：

```
SAT = Overlapping { penetration: 0.2, ... }（margin = 0.2）
GJK = Separated  { distance: 0.34641016, ... }
```

即旧实现把一对 SAT 判重叠的形状误报成分离 —— 与 §11.3 / §4A.2 记录的缺陷**同一类**。
proptest 把反例收缩到 8 点最小输入（原点重复 5 点 + `(0.433,0,0)` + `(0,0,1.382)` +
`(0,1.254,0)`；盒 `center = 原点` / `half = 0.2` / 单位旋转）。回退已用
`git checkout HEAD -- crates/gvpe-collision/src/narrow_phase.rs` 撤销，工作树已复原。

该最小反例由 proptest 落盘为
`crates/gvpe-collision/tests/sat_gjk_differential_proptest.proptest-regressions`，
**一并入库**：此后每次运行都先重放这条历史反例，再生成新样本。

**门禁复跑**（`cargo +1.98.1`，独立 `CARGO_TARGET_DIR`）

`cargo fmt --all -- --check` → **exit 0**；
`cargo clippy --workspace --all-features --all-targets -- -D warnings` → **exit 0**
（新文件命中 1 条 `missing_const_for_fn`，已把 `split_sat` 改为 `const fn`，未加 `allow`）；
`RUSTFLAGS="-D warnings" cargo test --workspace --all-features` → **exit 0（0 红）**
（新守护在带反例种子文件的情况下通过）；
`gvpe-trace check` → **0 error / 33 warning**（与 §12.3 同口径，未新增 error）；
两份生成物重新生成后与入库版**逐字节一致**（`TRACEABILITY.md` / `docs/README.md` 两条 diff 均 exit 0）。

### 12.7 CI 门禁覆盖核对（2026-12-12）

§12.6 及之前的门禁结论全部是**本地**实测。本节逐条核对 `.github/workflows/ci.yml`
里的门禁与本地已复现的对应关系，并补跑了两道此前未在本地跑过的门禁。

**1. PR job 的 clippy 步骤没写 `-- -D warnings`（只靠全局 `env.RUSTFLAGS`）—— 实测确实是 deny 的，不是缺口**

变异实验：临时在 `sat_gjk_differential_proptest.rs` 植入 `let empty = v.len() == 0;`
（`clippy::len_zero`，属 style 组、默认 warn），按 **PR job 口径**跑
（`cargo clippy --workspace --all-features --all-targets`，只带全局 `RUSTFLAGS="-D warnings"`）
→ **exit 101**，报 `error: length comparison to zero`
（`help: to override -D warnings add #[allow(clippy::len_zero)]`）。
即全局 `RUSTFLAGS` 对 clippy lint 同样生效，PR 门禁不会漏放告警。
探针已用 `git checkout HEAD --` 撤销，工作树干净。

**2. AC-02 依赖方向门禁本地复跑绿**

按 ci.yml 的同一套派生规则（从 `Cargo.toml` 的 workspace 成员派生，排除
`gvpe-graph / vector / compiler / inference / 3dgs`）得到 **14 个**仿真空间 crate，
`cargo tree --all-features -p …` 输出 175 行，**未命中任何被禁依赖**。

**3. `cargo deny check`（full job 的依赖审计）本地首跑是红的 —— 与本轮改动无关**

锁文件钉住了已被 yank 的 `pin-project-lite 0.2.17`
（链路 `pin-project-lite ← tracing 0.1.44 ← gvpe-dynamics`）⇒ `advisories FAILED`。
本仓**不提交 `Cargo.lock`**（`.gitignore` 第 1 行），这正是 ci.yml 注释里预告的
「解析结果随时间漂移，依赖侧被 yank 时本步可能突然变红」。
按 deny 提示 `cargo update -p pin-project-lite` → **0.2.19** 后
**advisories / bans / licenses / sources 四项全 ok**。
新锁下复验：`fmt --check` exit 0、`clippy -D warnings` exit 0、
`test --workspace --all-features`（`RUSTFLAGS="-D warnings"`）exit 0。

**3b. 新锁下把其余门禁也补齐复验（避免「只验了一半」）**

`test --workspace --no-default-features` → **exit 0**；
MSRV 三组合 `check --all-targets`（`--all-features` / 默认 / `--no-default-features`）
→ **三个全 exit 0**；`examples/rust` 两二进制（`free_fall` / `broad_phase`，独立 target 目录）
→ **两个全 exit 0**；`gvpe-trace check` → **0 error / 33 warning**；
两份生成物重新生成后 diff → **两条均 exit 0**。

本轮新增的 `proptest` dev-dep **未改变依赖图**：`gvpe-island` 早已以同一
`proptest = { workspace = true }` 引入，解析版本同为 1.12.0；`deny.toml` 也已为
proptest 的传递链（`rand` / `fastrand`）留了说明。

**4. CI 触发条件（影响「真实 CI 未实跑」这一遗留项的解法）**

workflow 只在 `push` / `pull_request` 到 `main` / `dev` 时触发 ——
**单独 push 本分支不会触发任何 job**，必须走「PR → `dev`」才会跑 `pr-checks`。

**仍未在本地复现的门禁**：cross-platform 矩阵（5 个 target 的 build + smoke test）
与 Linux runner 本身。

### 12.8 真实 CI 实跑抓到两个**新**缺陷并已修复（2026-12-13）

本节**不改写** §12.6 / §12.7 的任何结论，只追加「真实 CI 与本地结论不一致」这一新事实
及其处理。

**1. 事件：`dev` push 后真实 CI 首次实跑，2 个 job 红**

`dev`（`bdd4ffd`）push 到 `origin/dev`（140 个提交，纯快进 `3e2cf93..bdd4ffd`）后
触发 run **49173299479**。8 个 job 中 **6 绿 2 红**：

| job | 结论 | 失败步骤 |
|---|---|---|
| `Integration Tests (gvpe-it + gvpe-mock)` | ✅ success | — |
| `Cross-Platform Build (ubuntu-latest / x86_64)` | ✅ success | — |
| `Cross-Platform Build (windows-latest / x86_64-msvc)` | ✅ success | — |
| `PR Checks (Core)` | ✅ success | — |
| `Full CI (main / dev)` | ❌ failure | `Test (all combinations)` |
| `Cross-Platform Build (ubuntu-22.04-arm / aarch64)` | ❌ failure | `Test (smoke)` |

两个失败**都是同一个测试** `sat_gjk_differential_proptest`（§12.6 新增的那条），
但失败模式不同：

- x86_64：`GJK 判重叠但 EPA 未产出穿透信息`
- aarch64：`SAT 与 GJK 结论分叉`（SAT `Separated{distance: 0.13188404}` vs GJK `Intersect`）

**2. 自我更正：§12.6 的「256 cases 全绿」是本地种子运气，不是守护失效**

§12.6 记录的本地 256 cases 全绿 + 变异对照**成立**，但它只证明「当时那批随机种子
没踩到缺陷」。proptest 每次运行用**新的随机种子**，CI 的 Linux runner 换了种子就踩到了。
用 proptest 报出的 **minimal failing input**（shrink 后的最小反例）在本地 Windows 上
可**确定性复现**两个失败 —— 因此这不是平台差异，是**与平台无关的库缺陷**。

**3. 根因（两个，都是数值路径）**

**D1 — GJK 退化四面体误判相交**（`narrow_phase::reduce_simplex`）

`reduce_simplex` 的 `size == 4` 分支逐面调 `origin_outside_of_plane` 判定原点是否在
面外侧，四个面都「不外排」就判原点在四面体内（⇒ `Intersect`）。但该判据
（`sign_origin * sign_d < 0.0`）**没有退化保护**：四点**共面**时对顶点 `d` 也在该平面上，
`sign_d ≈ 0`，于是 `sign_origin * sign_d ≈ 0` 不满足 `< 0`，四个面**一致判「不外排」**
⇒ 误报 `Intersect`。

实测（诊断打印终止单纯形）：`|6V| / (|e1|·|e2|·|e3|) = 1.87e-10`（共面），
四个面的 `sign_d` 分别为 `1.2e-7 / -2.6e-9 / -1.8e-9 / 2.7e-7`，全部 ≈ 0。
`closest_on_triangle` 早已有近退化保护（§12.2 配套），**四面体这一层漏了**。

**D2 — EPA 种子余量要求在浅穿透下无法满足**（`epa::contains_origin_strict`）

`contains_origin_strict` 要求原点对每个面满足 `n·(0 - p) ≤ -tol`，`tol = 1e-4 × scale`。
浅穿透时原点离 Minkowski 差边界极近：实测穿透 `0.0555` 时原点距 face 0 仅 `2.48e-4`，
而 `tol ≈ 3.5e-4` ⇒ 该面判「不满足」⇒ 所有候选种子全被判非法 ⇒ `epa` 返回 `None`。
即 **GJK 已判定原点在该四面体内，EPA 却因余量不足拒绝了 GJK 自己的见证四面体**。

**4. 判「谁对」用了独立真值判定，不让库的两条路径互相投票**

新增的回归文件内置**不依赖 `sat_*` / `gjk` / `epa`** 的暴力分离轴判定：候选轴 =
盒 3 轴 ∪ 凸包面法向 ∪（凸包边 × 盒轴），逐轴用**解析**投影区间算间隙，
`max gap > 0` ⇒ 分离（该 gap 是分离距离的下界，且该轴集对「凸包 × 盒」完备）。
断言因此是**三方一致**：独立暴力 ⇔ SAT ⇔ GJK（+ EPA）。

判定结果：

| case | 独立暴力真值 | SAT | GJK（修复前 → 后） | EPA（修复前 → 后） |
|---|---|---|---|---|
| aarch64 分叉 | 分离 `0.13188404` | `Separated 0.13188404` | `Intersect` ❌ → `Separated 0.13188389` ✅ | — |
| x86_64 EPA-None | 重叠 `-0.05550611` | `Overlapping 0.05550611` | `Intersect` ✅（本就正确） | `None` ❌ → `penetration 0.055506106` ✅ |

修复后 GJK 距离与独立暴力差 `1.5e-7`，EPA 穿透深度与 SAT 差 `4e-9`。

**5. 修复**

- **D1**：`reduce_simplex` 的 `size == 4` 分支新增退化保护 —— 先算
  `|6V| / (|e1||e2||e3|)`，低于 `TETRA_DEGENERATE_REL_EPS = 1e-6` 即判共面；
  退化时**跳过**平面外排判定，改为在四个三角面上取最近点（方向保守，不产生假相交）。
  阈值选取依据：实测共面样本 `1.87e-10`、真四面体样本 `2.2e-2`，中间隔 8 个数量级。
- **D2**：`contains_origin_strict` 抽出 `contains_origin_with_rel_tol(pts, rel_tol)`
  公共实现，新增余量 = 0 的 `contains_origin_inclusive`；`epa_with_outcome` 在
  **严格种子全部构造失败后**（原本就返回 `None` 的分支）才回退到「GJK 见证四面体 +
  inclusive 复核」。既有成功路径**逐字未改**，因此不改变任何原本能算出结果的输入。
  安全性由 D1 保证：GJK 返回 `Intersect` 且 `size == 4` 时该四面体必非共面。

**6. 回归固化**

- 新增 `crates/gvpe-collision/tests/gjk_epa_ci_regressions.rs`：两个最小反例 +
  内置独立真值判定器，断言三方一致（不是两两一致）。
- 两条 CI 反例种子追加进 `sat_gjk_differential_proptest.proptest-regressions`
  （`cc 9b94692…` / `cc ae39c4a0…`），使 proptest 每次运行先重放这两个 case。

**6b. 变异对照：证明新回归测试**真的**会红（2026-12-13）**

「测试通过」不等于「测试有效」。把 `epa.rs` / `narrow_phase.rs` 暂存后**回退到修复前**
（`bdd4ffd`）再跑新回归文件，两个用例**都 FAILED**，且失败信息精确指向缺陷本身：

```
ci_49173299479_coplanar: 独立判定分离（gap = 0.13188404），但 GJK = Intersect
                         —— 退化四面体误判相交
ci_49173299479_epa_none: GJK 判重叠但 EPA 未产出穿透信息
test result: FAILED. 0 passed; 2 failed
```

回退已撤销（`git stash pop`），修复后复跑该文件 → **2 passed**。
注意这里回退的是**修复前**（`bdd4ffd`），与 §12.8 第 3 条里「回退到 `5b06ab0^`」的
责任归属对照是两件不同的事：前者验证守护有效，后者判定缺陷是否由本轮重写引入。

**7. 本节仍未做**

真实 CI 的**再次实跑**（验证修复后 8 个 job 全绿）需在本次修复 push 之后；
cross-platform 5 target 矩阵仍只有 CI 能覆盖。

### 12.9 真实 CI 复跑：8 个 job 全绿（2026-12-14）

本节**不改写** §12.6 / §12.7 / §12.8 的任何结论，只追加「修复已在真实 runner 上验证」这一新事实。
§12.8 第 7 条「本节仍未做」的记录自本节起**作废**（原文保留）。

**1. 事件**

修复提交 `9379061`（§12.8 的 D1 + D2 + 回归固化）经 `merge --ff-only` 合入 `dev` 后，
`dev` push 到 `origin/dev`（纯快进 `bdd4ffd..9379061`，push 后
`rev-list --left-right --count origin/dev...dev` = `0 0`），触发 run **49294685792**
（`headSha=9379061a3105754f5712499798802929c293fe02`）。

**2. 结果：8 个 job 全绿（总结论 `success`）**

| job | 结论 | 首跑（run 49173299479）对应结论 |
|---|---|---|
| `PR Checks (Core)` | ✅ success | ✅ |
| `Full CI (main / dev)` | ✅ success | ❌ `Test (all combinations)` 失败 |
| `Integration Tests (gvpe-it + gvpe-mock)` | ✅ success | ✅ |
| `Cross-Platform Build (macos-latest / aarch64-apple-darwin)` | ✅ success | — |
| `Cross-Platform Build (macos-latest / x86_64-apple-darwin)` | ✅ success | — |
| `Cross-Platform Build (ubuntu-22.04-arm / aarch64-unknown-linux-gnu)` | ✅ success | ❌ `Test (smoke)` 失败 |
| `Cross-Platform Build (windows-latest / x86_64-pc-windows-msvc)` | ✅ success | ✅ |
| `Cross-Platform Build (ubuntu-latest / x86_64-unknown-linux-gnu)` | ✅ success | ✅ |

首跑的两个红点**均已转绿**：`Full CI` 的 `Test (all combinations)` 与
`ubuntu-22.04-arm` 的 `Test (smoke)`。`Full CI` 后续的 `cargo deny check` 与
`cargo tree artifact (full)` 亦为 success。

**3. 这条复跑证明了什么、没证明什么**

- **证明了**：§12.8 的 D1 / D2 修复在真实 Linux runner（x86_64 与 aarch64）上生效，
  且 `sat_gjk_differential_proptest.proptest-regressions` 里新增的两条反例种子
  （`cc 9b94692…` / `cc ae39c4a0…`）每次运行都被重放且不再失败。
- **证明了**：cross-platform 5 target 矩阵（含本地无法复现的 macOS × 2）在修复后全部通过
  `Build` + `Test (smoke)`。
- **没有证明**：proptest 的随机种子每次运行都不同，因此「本次全绿」不等于
  「任意种子都全绿」。§12.8 第 2 条的自我更正仍然成立 —— 本次能全绿，靠的是
  **已把两个最小反例固化成常驻种子**，而不是靠运气。
- **没有覆盖**：本地 Windows 上的 `no-default-features` / MSRV 三组合 / examples /
  `cargo deny` 等门禁（§12.8 之前的本地记录）仍只是本地证据；CI 的 `PR Checks (Core)`
  已覆盖 `Test (PR — no default features)` / MSRV build / 5D 追踪门禁 / Examples，
  两侧结论一致。

**4. WBS 影响**

`65_wbs_5d_baseline.md` 的 **1.1.1 由 🟡 部分转 🟢 Done**（合入 + 真实 CI 记录两半均闭合），
并新增「真实 CI 复跑（2026-12-14）」小节。本次状态变更**不新增 §8 风险**；
`27_qa_register.md` 按其 §2 口径无需更新。

### 12.10 WBS 1.1.4 证据闭合；1.1.3 / 1.1.2 仍未做（2026-12-14）

本节**不改写** §12.6 ~ §12.9 的任何结论，只追加 1.1 剩余三条的核查结果。

**1. 1.1.4 → 🟢 Done（同一个 run 实证）**

WBS 1.1.4 是「确认新增 workspace 成员不影响 `cargo deny` / cross-platform / MSRV 三个 job」。
run **49294685792** 里这三项都是 success：

| job / step | 结论 |
|---|---|
| `Full CI (main / dev)` → `cargo deny check` | ✅ success |
| `Cross-Platform Build` × 5（macOS aarch64 / macOS x86_64 / ubuntu-22.04-arm / windows-msvc / ubuntu x86_64） | ✅ success |
| `PR Checks (Core)` → `MSRV build check (rustc 1.98.1, 含测试与基准目标)` | ✅ success |

本轮新增的 workspace 成员 `tools/gvpe-trace` 在树内，且未影响这三个 job。WBS 1.1.4 转 🟢 Done。

**2. 1.1.3 仍未做（保持 ☐ Not Started）**

`ci.yml` 的 AC-02 清单**已经**是从 `Cargo.toml` workspace 成员自动派生
（`ci.yml:142-152` 与 `:243-252`：`sed` + `grep` 派生、排除图谱空间与 `tools/`、
`--all-features`、grep 命中被禁 crate 即 `exit 1`），比 WBS 写这条时的「仅手工验证」强得多。
但**派生规则本身没有任何脚本级回归锁住** —— 一旦有人改坏 grep 模式或派生片段，
门禁会静默失效而无人发现（历史上手维护清单就漏过 `gvpe-constraint` 与 `gvpe-runtime`）。
因此 1.1.3「固化成脚本级回归」**仍未做**。

**3. 1.1.2 仍待 D-03 拍板**

生成物 diff 维持阻断还是降为告警，属方向选择，未自行决定；1.1.2 保持 ☐ Not Started。

### 12.11 WBS 1.1.3 落地：AC-02 派生清单的脚本级回归（2026-12-14）

本节**不改写** §12.6 ~ §12.10 的任何结论；§12.10 第 2 条「1.1.3 仍未做」自本节起**作废**（原文保留）。

**1. 交付物**

新增 `tools/gvpe-trace/tests/ac02_sim_crates.rs`（6 条用例，纯 `std`，只读仓库文件，
不改 `ci.yml` 行为、不建临时目录、不跑 cargo 子进程）：

| 用例 | 锁住什么 |
|---|---|
| `derived_scope_covers_every_sim_crate_on_disk` | 派生范围与 `crates/` 磁盘现状一致：每个真实存在的仿真 crate 都在检查范围内，图谱空间 crate 不在 |
| `historically_missed_crates_are_in_scope` | 历史漂移点 `gvpe-constraint` / `gvpe-runtime` 必须在范围内 |
| `no_sim_crate_declares_a_forbidden_dependency` | 清单层不得声明被禁依赖（含 `optional`、子表写法、`package = "..."` 重命名写法） |
| `ci_workflow_still_derives_and_enforces_ac02_in_both_jobs` | `ci.yml` 两个 job 的派生片段与执法锚点仍存在（7 条整句锚点） |
| `detector_fires_on_injected_violations` | 判定器正向对照：注入 5 种违规写法必须被判出，干净清单必须零命中 |
| `derivation_excludes_forbidden_and_missing_members` | 派生规则的两个过滤（排除图谱空间、要求 `crates/<c>/Cargo.toml` 存在） |

**2. 变异对照：这条守卫真的会被打红**

- **变异 A（破坏 `ci.yml` 锚点）**：把 PR job 的 `cargo tree --all-features $SIM_CRATES | tee …`
  改成 `$SIM_CRATES_MUTANT` → 守卫 **FAILED**（`出现 0 次，期望 1 次`）。
- **变异 B（注入被禁依赖）**：往 `crates/gvpe-solver/Cargo.toml` 的 `[dependencies]` 注入
  `gvpe-graph` → 守卫 **FAILED**，信息精确指向
  `crates/gvpe-solver/Cargo.toml 声明了被禁依赖 gvpe-graph`。
- 两次变异均已还原（`git checkout --`），还原后复跑 **6 passed**。

**3. 一次自我更正：短锚点会被变异吞掉**

第一版锚点用的是短前缀 `cargo tree --all-features $SIM_CRATES`（期望 3 次）。
做变异 A 时把该行改成 `$SIM_CRATES_MUTANT`，**守卫仍然全绿** —— 前缀匹配把变异吞掉了。
随后把锚点全部收紧为「只有这条门禁才会写出的整句」（带 `| tee artifacts/…`、
`| grep -E 'gvpe-(graph|vector|compiler|inference|3dgs)'; then`、`| while read -r c; do … done)`
等后半句），变异 A 才转红。**这条教训已写进测试文件注释**：断言要指向机制独有的那句话。

**4. 门禁与状态**

`fmt --check` exit 0；`clippy -p gvpe-trace --all-features --all-targets -- -D warnings` exit 0；
`test -p gvpe-trace --all-features` 全绿（26 lib + 6 ac02 + 17 gate_mutation）。
WBS **1.1.3 转 🟢 Done**；1.1.2 仍待 D-03 拍板。

**5. 工作区级复验（2026-12-14，追加）**

上面第 4 条是包级验证；CI 跑的是**工作区级**门禁，故在 `f228bca` 上补跑了一遍：

- `clippy --workspace --all-features --all-targets -- -D warnings` → `WS_CLIPPY_EXIT=0`
- `test --workspace --all-features --no-fail-fast`（`RUSTFLAGS="-D warnings"`）→ `WS_TEST_EXIT=0`
  （含 `gvpe-collision` 133 / 8 / **2（本轮 CI 反例回归）** / 24 / 1 proptest、
  `gvpe-trace` 26 + **6 ac02** + 17 gate_mutation、以及全部 doc-tests）

### 12.12 D-03 代拍板「维持阻断」+ 生成物重生成 alias；WBS 1.1.2 转 🟢 Done（2026-12-14）

**1. 拍板**

D-03 选 **1. 维持阻断**。拍板主体是 **Mavis 代行**（依据 2026-09-08 15:19 JST 用户授权
「所有需要 Ulysses 拍板的事都交给 Mavis」）。**必须说清的口径**：12-14 那次问卷的 60 秒超时
自动选中**不作为授权**，本条不是把它追认为用户答复，而是一次独立的代拍板；若 Ulysses 事后改选
「降为告警」，按 `28_workflow.md` §11.41 末尾的回退路径处理，本条随之作废。

理由三条：这道逐字节 diff 是「生成物不可能与代码悄悄脱节」的唯一保障；摩擦已实测很低
（`TRACE_DIFF_EXIT=0` / `INDEX_DIFF_EXIT=0`，未见误报）；降级是难以回退的信任损失。

**2. 落地**

- `28_workflow.md` §11.41 新增「D-03 拍板结果与上一小节转正」小节（原草案小节原文保留、草案标记作废，
  建议条文转为定案）。
- `65_wbs_5d_baseline.md`：§1 追加「D-03 拍板结果」、1.1.2 行转 🟢 Done、§7 追加状态条目、
  §8 的 **R-05 改为「部分缓解」**。
- `.cargo/config.toml` 新增 `[alias]`：`cargo trace-report` / `cargo trace-index`。

**3. alias 实测（不是「写了就算」）**

在仓库根执行两个 alias：

- `cargo trace-report` → `已生成 docs/07_traceability/TRACEABILITY.md（0 error / 33 warning）`，
  `ALIAS_REPORT_EXIT=0`
- `cargo trace-index` → `已生成 docs/README.md`，`ALIAS_INDEX_EXIT=0`
- 重生成后 `git status --short` **只显示 `.cargo/config.toml` 自身** —— 两份生成物与入库版本
  逐字节一致，**零漂移**。

**4. 没有缓解到位的部分（如实记录）**

R-05 只能记为**部分缓解**：alias 降低摩擦但**不会自动执行**，pre-commit hook **未安装**，
「忘记重生成」仍可能发生。CI 的阻断因此是最后一道兜底，**不得移除**。
若要把 R-05 记为「已缓解」，需要另做 pre-commit hook 并实测它能拦住一次故意漏重生成的提交 ——
本轮**没有做**。

**5. 门禁复验**

本节改动涉及 `.cargo/config.toml`（新增 `[alias]`，不影响任何构建/测试语义）与三份文档，
改动后复跑：`gvpe-trace check`（0 error / 33 warning）与生成物逐字节比对（见第 3 条，零漂移）。
`fmt` / `clippy` / `test` 未受影响（无 Rust 源码改动）。

### 12.13 WBS 1.3.3 证据闭合（AC-02 派生清单覆盖面）+ 1.3.4 调查（2026-12-14）

**1. 1.3.3：派生清单确实覆盖全部仿真空间 crate（实测，非引用）**

按 `ci.yml:142-145` 的派生逻辑在本地逐字复算（PowerShell 等价实现）：

| 项 | 数量 | 说明 |
|---|---|---|
| `Cargo.toml` `[workspace]` 里的 `crates/*` 成员 | 19 | 含 4 个未落地成员 |
| `crates/` 磁盘目录 | 15 | 14 仿真空间 + `gvpe-graph` |
| 派生结果（排除图谱空间 + 要求 `crates/$c/Cargo.toml` 存在） | **14** | 见下 |
| 磁盘上的仿真空间 crate | **14** | — |
| 派生**漏掉**的 | **0** | — |
| 派生**多出**的 | **0** | — |

派生清单：`gvpe-collision gvpe-constraint gvpe-core gvpe-dynamics gvpe-ffi gvpe-island
gvpe-it gvpe-math gvpe-memory gvpe-mock gvpe-runtime gvpe-scheduler gvpe-shape gvpe-solver`

未落地的 4 个 workspace 成员 = `gvpe-vector` / `gvpe-compiler` / `gvpe-inference` / `gvpe-3dgs`
—— **恰好全在排除名单里**，因此「成员声明了但没落地」不会让派生漏掉任何已落地的仿真 crate。

结论：§4.4 第 2 条记的「PR job 只查 3 个、full job 漏 `gvpe-constraint` / `gvpe-runtime`」已由自动派生
根治，且覆盖面可机械复核；1.1.3 的 `ac02_sim_crates.rs` 把这条规则锁成常驻回归。
**WBS 1.3.3 转 🟢 Done。**

**2. 1.3.4 调查：AC-03 / AC-04 的现状事实（本节未改任何验收标准）**

**AC-03**（`01_requirements.md:164`）要求「从 Graph 经 Compiler 编译出的 `PhysicsProfile` 与手工构造的
同形 `PhysicsProfile` 产生逐字节一致的运行时行为」。

- 事实 A：`gvpe-compiler` 在 `Cargo.toml` 的 workspace 成员里，但**磁盘上不存在**（`crates/` 的 15 个
  目录中没有它），属 post-MVP 预留。
- 事实 B：`docs/04_detailed_design/21_graph_compiler_detailed_design.md:396` 却写着
  `Requirements satisfied: GVPE-GPH-001/002/003, GVPE-FR-003, AC-03, closes ONT-ISS-001.` ——
  **文档声称满足 AC-03，而承载它的 crate 尚未落地**。这是又一条「文档声称 ≠ 仓库现状」。
- 推论：AC-03 在 MVP 阶段**不可验证**（没有 compiler 就没有对照物）—— 既不是「已通过」也不是「已失败」。

**AC-04**（`01_requirements.md:165`）要求「本体评审中不能残留任何 High 严重度未解决 `ONT-ISS-*`」。

- 事实 C：`02_physics_ontology.md:92` 已给出等价判定 `AC-ONT-02`，并写明当前 `ONT-ISS-001`
  严重度为 **Medium**（即当前不触发 AC-04 的 High 门槛）。
- 事实 D：`27_qa_register.md:141`（QA-D-04，Blocker，Open）指出 11 类本体混淆中**只有** ONT-ISS-001
  在代码层有 guard，其余 10 类仅逐项审过。
- 事实 E：本报告已记录 `ONT-ISS-001` **同一编号指向两份不相干文档**（`03_graph_schema.md` 与
  `21_graph_compiler_detailed_design.md` 各自的语境），会直接影响「按编号判定」的脚本化。
  - **2026-12-16 更正（追加，不改写上一条）**：上一条**不成立**。逐处复核全仓 `ONT-ISS-001`
    的每一处引用（`02_physics_ontology.md` §Review / `AC-ONT-02` 条目 / `AC-ONT-04` 条目、`03_graph_schema.md`
    §1 与追踪表、`21_graph_compiler_detailed_design.md` §21.3 / §21.6、`15_testing_strategy.md`
    §13.4、`27_qa_register.md` QA-D-04），**指向的是同一个 issue**（Graph Node vs Runtime State
    写入守卫的落实差距），语义唯一；代码侧 0 处引用。真正撞号的是**文档号** `GVPE-DOC-21`
    （`21_shape_basic_design.md` 与 `21_graph_compiler_detailed_design.md`），且已在 §4.2 改号修复。
    因此 **AC-04 的脚本化没有前置阻塞**（见 §12.25）。

**3. 处置建议（本轮未执行）**

- AC-03：建议**显式 Deferred** + 写明复活条件（`gvpe-compiler` 落地 + 一条「编译产物 vs 手工构造」
  对照测试）；并建议修正 `21_graph_compiler_detailed_design.md:396` 的 `Requirements satisfied: … AC-03`
  措辞 —— crate 未落地时这句是不实陈述。**这两处都要动验收/设计文档口径，不自行决定。**
- AC-04：判定逻辑可脚本化（扫 `02_physics_ontology.md` §Review 的 ONT-ISS 表，断言无 High 未关闭），
  但**必须先解决事实 E 的编号撞号**，否则脚本会按编号取到错误目标。
- 因此 **1.3.4 记为 🟡 In Progress**（调查完成，处置待拍板）。

### 12.14 WBS 1.4.5：`FAQ.md` 纳入编号体系（2026-12-14）

**1. 做了什么**

无编号的 `FAQ.md`（`gvpe-trace` 的 `parse_doc_id` 只认 `NN_` 前缀，因此它**从不进追踪索引**）
已 `git mv` 为 `docs/06_process/66_faq.md`，文件历史保留。同步更新两处路径引用：
`43_hypercare_plan_template.md` 与本报告 §4.5。

**2. 编号不是随手挑的 —— 两次门禁实测**

| 尝试 | 门禁结果 | 原因 |
|---|---|---|
| `55_faq.md` | **T2 duplicate-doc-id = 1**（3 error） | 与 `04_detailed_design/55_error_code_catalog.md` 撞号 |
| `66_faq.md` | **T2 = 0** | 现行世代 0–65 已全占用；归档世代编号为 1–12、14，无 66（不新增 T8） |

实测编号占用：现行世代 `0…65` 全满，归档世代 `1…12, 14`。

**3. 改名会连带触发 T9（实测）**

改名前 `T9 broken-doc-path = 0`。改名后第一轮 **T9 = 2**，第二轮 **T9 = 1** —— 剩下的那一条是
WBS 1.4.5 行里我自己写的「`git mv` 旧全路径」表述：反引号里的旧路径在仓库中已不存在，
门禁照样判红。改成只写文件名后归零。

**结论**：1.4.5 转 🟢 Done；现行世代文档数 66 → **67**（编号去重后同为 67，无重号）；
T6 orphan-doc 仍为 20（未因新增编号文档而增加）。

### 12.15 本地门禁固化为可复现脚本 `tools/verify-gates.ps1`（2026-12-14）

**1. 为什么做**

此前多轮审核反复指出同一条：**门禁结论只存在于某次会话的终端输出里，第三方无法一条命令复现**。
本节把本地门禁固化成脚本，让「本地全绿」这句话变成**任何人可重跑的事实**，而不是我的转述。

**2. 脚本做什么**

`tools/verify-gates.ps1` 顺序执行 6 道门禁（**不并发** —— 并发 cargo 会抢 package cache 锁并触发
`Parent-death guardian target registration timed out`）：

`fmt` → `clippy --workspace --all-features --all-targets -D warnings` →
`test --workspace --all-features`（`RUSTFLAGS="-D warnings"`）→
`test --workspace --no-default-features` → `gvpe-trace check` →
重生成 `TRACEABILITY.md` / `docs/README.md` 并与入库版本**逐字节比对**（写临时目录，**不覆盖入库文件**）。

要点：显式钉工具链（`+1.98.1`，因为 rustup 按 cwd 解析 `rust-toolchain.toml`，陈旧主检出会落到旧版）、
可选独立 `CARGO_TARGET_DIR`、`-Skip` 可跳门禁、失败时回放日志尾部、结尾明说
**cross-platform 5 target 矩阵（含 macOS）本地无法复现、只能由 CI 覆盖**。

**3. 全量实测（一次跑完 6 道）**

| 门禁 | exit | 耗时 |
|---|---|---|
| fmt | 0 | 2s |
| clippy | 0 | 27s |
| test-all | 0 | 60s |
| test-nodef | 0 | 251s |
| trace | 0 | 3s |
| artifacts | 0 | 4s |

`trace`：合计 **0 error / 33 warning**；`artifacts`：
`TRACEABILITY.md` 逐字节一致（`CC817E681F7C`）、`docs/README.md` 逐字节一致（`B09C47D25212`）。
两轮 workspace 测试均含 `ac02_sim_crates` 6 条与 `gate_mutation` 17 条金丝雀，全部 `ok`。

**4. 脚本自身踩过的两个坑（都写进了注释）**

- `pwsh -File script.ps1 -Skip a,b,c` 会把参数绑成**单个元素** `"a,b,c"`，跳过逻辑全部失效 → 统一按逗号拆分。
- `$tc = if (...) { @("+1.98.1") }` 会被 PowerShell 管道**解包成标量字符串**，
  随后 `@tc` splat 把参数拆坏，cargo 报 `invalid toolchain name ''` → 改用 `@( if ... )` 包一层。
- 另：输出改为**原生重定向到日志文件**。rustfmt 在 stable 上会为每个 crate 刷一串
  "unstable features are only available in nightly" 警告，直接打终端会把结论淹掉；
  而给长 cargo 接管道正是本项目两次误判「卡死」的根因。

**5. 诚实边界**

- 第 3 条的全量结果来自**日志处理修改之前**的脚本版本（门禁命令完全相同）；
  修改后复跑了 `fmt` / `trace` / `artifacts` 三道（exit 全 0）验证新版可用，`clippy` / `test` 未重跑。
- 本脚本**不等于 CI**：MSRV job、cross-platform 5 target、`cargo deny check` 仍只能由 CI 覆盖。

### 12.16 WBS 1.4.2 盘点：`KNOWN_GAPS` 缺口登记的现状（2026-12-14）

**1. 覆盖面**

有登记的 9 个 crate：`gvpe-collision` / `gvpe-constraint` / `gvpe-dynamics` / `gvpe-ffi` / `gvpe-graph` /
`gvpe-island` / `gvpe-runtime` / `gvpe-scheduler` / `gvpe-solver`。
**没有**登记的 6 个：`gvpe-core` / `gvpe-it` / `gvpe-math` / `gvpe-memory` / `gvpe-mock` / `gvpe-shape`
—— 今天**无法区分「没有缺口」与「没登记」**。

**2. 四种格式并存**

| 格式 | crate | 表头 / 形态 |
|---|---|---|
| A 表格 4 栏带状态 | collision / constraint / runtime | `\| # \| 缺口 \| 状态 \| 说明 \|` |
| B 表格但列名异构 | solver / ffi | solver 第 4 列是「实测证据」；ffi 是 5 栏（多「计划」） |
| C 表格**无状态列** | island | `\| # \| 维度 \| v0.10 现状 \| v0.11 候选 \|` |
| D 非表格 | dynamics / graph / scheduler | dynamics 9 条编号 + 3 条项目符号；graph 4 条；scheduler 5 条 |

条目数：collision 9 / constraint 9 / runtime 10 / island 8 / ffi 5 / solver 3。

**3. 状态词不统一，而且违反了自己声明的词表**

`gvpe-collision` 显式写着「状态取值：**已关闭** / **部分关闭** / **开放**」，但
`gvpe-solver` 用的是**词表外**的「**已修**」；`gvpe-runtime` #7 用「已知并接受的现状」（非加粗状态词）；
`gvpe-island` **完全没有状态词**。

**4. 后果：今天没有任何工具能回答「还剩多少开放缺口」**

格式 4 种、状态词 4 种以上、island 无状态列、6 个 crate 无登记。WBS 1.4.4（T6 孤立文档逐份定性）与
1.3.x 的需求层下探都会撞上同一堵墙 —— 缺口数据既不能汇总，也不能机检。

**5. 建议的最小统一（本轮未执行）**

统一为 4 栏 `| # | 缺口 | 状态 | 证据 |`；状态词收敛为 {开放, 部分关闭, 已关闭}；
island 补状态列；solver 的「已修」改成「已关闭」；三个列表型改成同款表格；
再给 `gvpe-trace` 加一条**只读**规则（有条目就必须有表、状态词必须落在集合内）。
这些全是 doc comment 改动，不影响编译语义，但必须复跑门禁（T9 / T10 会扫反引号路径）。

**6. 待拍板：单一真源放在哪**

- ① **各 crate 表保留为真源 + 工具校验**（改动小、离代码近，漂移由门禁兜住）—— 我倾向这个；
- ② 抽到 `docs/` 下单一文件（真源唯一，但与代码距离变远，仍要靠门禁防漂移）。

**WBS 1.4.2 因此记为 🟡 In Progress**：盘点完成，统一方案待拍板。

### 12.17 WBS 1.5.4 影响面调查：门禁推广到 `examples/` 与 CI 其余 workflow（2026-12-14）

**1. 「CI 其余 workflow」这一半，当前几乎没有对象**

- 仓库只有 **1 个 workflow**（`.github/workflows/ci.yml`），4 个 job：
  `pr-checks`（**无 `if:`**）、`it-tests`（无 `if:`）、`full-ci`（`if: main|dev`）、
  `cross-platform`（`if: main|dev`）。
- 5D 门禁在 `pr-checks`（`ci.yml:107-116`）。因为 `pr-checks` **没有 `if:` 限制**，
  push 到 `main` / `dev` 与 PR **都会跑** —— 也就是说「push 覆盖」这一半**已经达成**。
- 给 `full-ci` 再加一遍是**重复同一检查**；唯一收益是失败时能独立定位到全量 job。

**2. 「`examples/`」这一半，今天零收益**

- `examples/rust` 是**独立 workspace**（自带 `[workspace]` 表与自己的 `Cargo.lock`），
  不属于主 workspace；CI 已在 `pr-checks` 显式跑两个 bin（`ci.yml:121-124`）。
- 实测 `examples/` 下 **0 处** `GVPE-DOC` / `docs/` / `§` 引用 —— 今天把 examples 纳入追踪扫描
  **不会给矩阵增加任何一条引用**。
- 而且**不是配置能解决的**：`gvpe-trace` 的 `Config::at()` 用默认 `code_roots = ["crates"]`、
  `doc_root = "docs"`，CLI **没有**覆盖这两个值的参数 ⇒ 要纳入必须**改工具代码**
  （`tools/gvpe-trace/src/lib.rs` 的 `Config` / `main.rs` 的参数解析），并补回归测试。

**3. 结论与建议（本轮未改任何代码）**

1.5.4 应当**拆开看**：

- 「CI 其余 workflow」：对象只有 1 个 workflow，且 push 已被 `pr-checks` 覆盖 ⇒ 现状**已达成**，
  再加只是重复；除非明确要「full-ci 独立失败定位」，否则不值得。
- 「`examples/`」：**当前零收益**，收益在将来（examples 一旦开始引用设计文档，就能被自动追踪）。
  建议**暂不改工具**，改为登记**触发条件**：当 `examples/` 出现第一处 `GVPE-DOC` 引用时，
  再给 `gvpe-trace` 加可配置 code root 并纳入门禁。

**WBS 1.5.4 因此记为 🟡 In Progress**（调查完成，处置待拍板）。

### 12.18 `gvpe-trace known-gaps`：把 1.4.2 的盘点变成一条命令（2026-12-14）

**1. 做了什么**

新增**只读**子命令 `cargo run -p gvpe-trace -- known-gaps`（`tools/gvpe-trace/src/known_gaps.rs`
+ `main.rs` 分派 + 5 条单元测试）。它**不产出 `Finding`**，因此：

- 不进入 `check` 的 error / warning 计数；
- **不改变** `TRACEABILITY.md` 与 `docs/README.md` 两份生成物。

**2. 实测输出**

| crate | 形态 | 条目 | 状态词 |
|---|---|---|---|
| `gvpe-collision` | 表格（带状态列） | 9 | 已关闭×2, 开放×3, 部分关闭×4 |
| `gvpe-constraint` | 表格（带状态列） | 9 | 占位×1, 开放×3, 明确不做×1, 能力已落地 / 接线被上游阻塞×1, 部分关闭×3 |
| `gvpe-core` | 无登记 | 0 | — |
| `gvpe-dynamics` | 列表（编号 9 / 符号 3） | 12 | — |
| `gvpe-ffi` | 表格（带状态列） | 5 | 开放×3, 明确不做×1, 部分关闭×1 |
| `gvpe-graph` | 列表（编号 0 / 符号 4） | 4 | — |
| `gvpe-island` | 表格（**无状态列**） | 8 | — |
| `gvpe-it` / `gvpe-math` / `gvpe-memory` / `gvpe-mock` / `gvpe-shape` | 无登记 | 0 | — |
| `gvpe-runtime` | 表格（带状态列） | 10 | 已关闭×1, 开放×8, 部分关闭×1 |
| `gvpe-scheduler` | 列表（编号 0 / 符号 5） | 5 | — |
| `gvpe-solver` | 表格（带状态列） | 3 | 已修×1, 开放×2 |

合计：**15 个 crate，9 个有登记、6 个没有；登记条目合计 65 条。**

**3. 自我更正（对 §12.16）**

§12.16 写的是「状态词 4 种以上」，实测是 **7 种**：开放 / 部分关闭 / 已关闭 / **已修** /
**占位** / **明确不做** / **能力已落地 / 接线被上游阻塞**。后三种**根本不是状态**，
却被放进了「状态」列 —— 问题比「词表不统一」更严重：**状态列里混进了非状态语义**。
条目合计 65 条（§12.16 只给了各 crate 的分项，没有合计）。

**4. 为什么不做成门禁规则**

`rules.rs` 的硬规矩是「每条规则必须可实证失败」，而且**「哪种格式是对的」尚未拍板** ——
现在把它变成 error 等于替拍板。做成只读报表：结论可复现，但不预设答案。

**5. 验证**

`fmt --check` exit 0；`clippy -p gvpe-trace --all-features --all-targets -D warnings` exit 0；
`test -p gvpe-trace --all-features` 全绿（**31 lib**（含 5 条新单测）+ 6 ac02 + 17 gate_mutation）。

### 12.19 WBS 1.3.5 行内的规则编号已撞号（2026-12-14）

WBS 1.3.5 写的是「`gvpe-trace` 扩展需求层规则（**T10** 需求 ID / **T11** AC 覆盖）」，但实测
`tools/gvpe-trace/src/model.rs` 的 `Rule::code()` 只到 **T10**，且 **T10 已被
`BrokenMarkdownLink`（相对链接失效）占用**；**T11 目前空闲**。

也就是说：**按字面实现会覆盖既有 T10 的语义**。实际可用编号是 **T11（需求 ID）/ T12（AC 覆盖）**。

另外 `rules.rs` 的硬规矩是「每条规则必须可实证失败」（`tests/gate_mutation.rs` 要有对应金丝雀），
1.3.5 落地时必须同时补两条变异用例 —— 这一条 WBS 行里没写，已一并追加。

### 12.20 修掉全仓唯一一处编码损坏（`hull.rs`，2026-12-14）

**1. 定位**

全仓扫描 `*.rs` / `*.md` / `*.toml` 的 U+FFFD（替换字符）：**只有
`crates/gvpe-collision/src/hull.rs` 一处**，第 35 行的文档注释里两段、合计 **6 个** U+FFFD：

> `（面半空间表<FFFD><FFFD><FFFD> = 多面体表<FFFD><FFFD><FFFD>，对凸包`

**2. 关键证据：历史里没有干净版本，不能「还原」**

`git log --follow -- crates/gvpe-collision/src/hull.rs` 只有**一个**提交 `f77fe64`，
而该提交里的 blob **本身就带这 6 个 U+FFFD**（实测 `blob has U+FFFD = true`）。
也就是说损坏发生在**写进仓库的那一刻**，仓库里从来不存在可对照的原文。

**3. 处置：等价改写，不冒充还原**

按「缺标比错标安全」，**不猜原字**。改为语义等价、无歧义的表述：

> `（凸多面体 = 其面半空间之交，对凸包紧致有界集成立）`

改后全仓 U+FFFD 计数 **6 → 0**；行尾未被改动（改前改后都是纯 LF、557 行）。
**这不是「还原了原文」** —— 原文已不可考，这里只保证读者看到的是一句正确的话。

**4. 影响面**

纯文档注释改动，不触碰任何数值路径；`gvpe-collision` 的 fmt / clippy / 测试在改动后复跑。

### 12.21 WBS 1.3.4：AC-03 显式 Deferred + 设计文档口径更正（2026-12-14）

**1. 处置（Mavis 代拍板）**

§12.13 第 3 条当时写的是「这两处都要动验收/设计文档口径，**不自行决定**」。本轮按
2026-09-08 15:19 JST 授权（「所有需要 Ulysses 拍板的事都交给 Mavis」）由 Mavis 代行拍板：

- **AC-03 显式 Deferred**。复活条件（两条同时满足）：
  1. `gvpe-compiler` 落地并纳入 workspace；
  2. `15_testing_strategy.md` §13.5 的「编译产物 vs 手工构造同形 `PhysicsProfile`」对照测试存在并通过。
- `21_graph_compiler_detailed_design.md` **追加 §21.7 口径更正**（原句保留，不改写）。
- `01_requirements.md` §9 表下**追加注记**（AC 表四条一字未改）。

**2. 顺手查出的第二条「文档声称 ≠ 仓库现状」**

原句除了 `AC-03` 还写了 `closes ONT-ISS-001`。实测 `crates/gvpe-graph/src/error.rs` 的 `GraphError`
只有 6 个结构性变体（`UnknownNode` / `UnknownEdge` / `UnknownEndpoint` / `DuplicateNode` /
`DuplicateEdge` / `ZeroMaxDepth`），**没有** `BulkStateWriteRejected`；全 crate 也**没有**
`write_state_batch` ⇒ §21.3 描述的写入守卫**尚未在代码中实现**，`closes ONT-ISS-001` 与 `AC-03`
一样只能读作设计意图。

**3. 1.3.4 为什么仍是 🟡 In Progress**

AC-03 子项已闭环；**AC-04 的脚本化仍被 `ONT-ISS-001` 编号撞号阻塞**（§12.13 事实 E：同一编号在
`03_graph_schema.md` 与 `21_graph_compiler_detailed_design.md` 各自的语境里指向不同对象）。
脚本按编号取目标会取错，因此必须先解撞号再脚本化。

- **2026-12-16 更正（追加，不改写上一段）**：上一段的阻塞**不存在** —— 事实 E 已被复核推翻
  （见 §12.13 事实 E 的 2026-12-16 更正与 §12.25）。AC-04 已脚本化，**1.3.4 转 🟢 Done**。

### 12.22 WBS 1.4.2：规范定稿 + `known-gaps` 审计（2026-12-14）

**1. 拍板（Mavis 代拍板，依据 2026-09-08 15:19 JST 授权）**

- **单一真源 = 各 crate 自己的 `src/lib.rs` 小节**（就近原则，**不**抽到 `docs/` 单文件）。
- **形态 = 规范 4 栏表格** `| # | 缺口 | 状态 | 说明 |`。
- **状态词表 = 开放 / 部分关闭 / 已关闭 / 明确不做**（四个词）。

两条边界：

- `已修` / `占位` / `能力已落地` / `接线被上游阻塞` **不是状态**，必须移出状态列、写进「说明」。
- 没有登记小节的 crate **不补空表**：工具无法区分「没有缺口」与「没登记」，
  替它写「（无）」等于凭空断言 —— 一律报为不合规，由该 crate 的负责人补。

**2. 工具校验落地**

`tools/gvpe-trace/src/known_gaps.rs` 新增 `CANONICAL_HEADER` / `CANONICAL_STATUSES` /
`ViolationKind` / `Violation` / `audit()` / `render_audit()` + **7 条单测**（lib 测试 31 → 38）。
仍**只读**：不产出 `Finding`、不改两份生成物 —— `rules.rs` 要求每条门禁规则可实证失败并配变异金丝雀，
本审计尚未补金丝雀，所以先做成报表。

**3. 实测审计结果（一条命令可复现）**

`cargo run -p gvpe-trace -- known-gaps --repo <repo>` → 合计 **16 条不合规项**，涉及 **13 个 crate**；
**只有 `gvpe-collision` 与 `gvpe-runtime` 完全合规**。

| 种类 | 条数 | crate |
|---|---|---|
| 无登记小节 | 6 | `core` / `it` / `math` / `memory` / `mock` / `shape` |
| 非表格形态 | 3 | `dynamics`（编号 9 + 符号 3）/ `graph`（符号 4）/ `scheduler`（符号 5） |
| 表头非规范 4 栏 | 3 | `ffi`（多出「现状 / 证据」+「计划」两栏）/ `island`（`维度` / `v0.10 现状` / `v0.11 候选`）/ `solver`（「实测证据」） |
| 无状态列 | 1 | `island` |
| 状态词不在词表内 | 3 | `constraint`（`占位`×1、`能力已落地 / 接线被上游阻塞`×1）/ `solver`（`已修`×1） |

**4. 1.4.2 为什么仍是 🟡 In Progress**

方案与校验都已落地；**剩下的是按清单逐 crate 归一化** —— 那是内容工作（65 条登记要逐条判状态），
不是工具工作。归一化完成后本行才能转 Done。审计的采集范围也写明了：**只覆盖加粗状态词**，
未加粗的写法不在范围内。

### 12.23 WBS 1.5.4：不推广 + 登记触发条件（2026-12-14）

**1. 处置（Mavis 代拍板）**

§12.17 的调查结论是「建议暂不改工具，改为登记触发条件」。本轮按 2026-09-08 15:19 JST 授权由 Mavis
代行拍板：**不推广 + 登记触发条件**，WBS 1.5.4 由 🟡 In Progress 转 **⏸ Deferred**。

**推广动作本身没有做** —— 本行不是「已完成」，而是「按现状不值得做，且已写明何时该重做」。

**2. 触发条件（任一满足即重新评估并新开 work item）**

1. `examples/` 下出现**第一处** `GVPE-DOC` / `docs/` / `§` 引用（今天实测为 0 处，纳入扫描零收益）。
2. 仓库新增**第二个 workflow**，或 `pr-checks` 被加上 `if:` 条件使 push 不再覆盖门禁
   （今天 `ci.yml` 是唯一 workflow，且 `pr-checks` 无 `if:` ⇒ push 覆盖已达成）。
3. `gvpe-trace` 因其它原因必须改 `Config::at()` —— 届时顺带加 `code_roots` 覆盖参数
   （今天 `code_roots` 固定为 `["crates"]`、CLI 无覆盖参数，纳入 `examples/` 必须改工具代码）。

**3. 状态口径**

同一轮问卷里「登记触发条件」是 60 秒超时**自动选中**（`explicitUserConfirmation=false`），
本节据此按 Mavis 代拍板落地，**不记为用户答复**。

### 12.24 WBS 1.6.1：车道对齐盘点 + 一条过期的跨车道记录（2026-12-16）

**1. 旧阻塞已消失**

WBS 1.6.1 的证据列原本写着「`dev` 工作树里 `reg-collision` 车道的未提交改动」。实测该工作树**已干净**，
四条车道分支的 tip **全部已被 `dev` 包含**（`git branch --contains`）：

| 车道 | tip | 已包含于 |
|---|---|---|
| `test/v0.22-reg-collision` | `3e769c7` | `dev` / `tune/5d-traceability` |
| `test/v0.22-reg-solver` | `64115bb` | `dev` / `tune/5d-traceability` |
| `test/v0.22-reg-runtime` | `7d7845b` | `dev` / `tune/5d-traceability` |
| `test/v0.22-reg-foundation` | `7e26b12` | `dev` / `tune/5d-traceability` |

`rev-list --left-right --count dev...<lane>` 四条全部是「dev 独有 / 车道独有 = 0」。

**2. 有没有「两份互相冲突的修复」—— 没有**

- 车道时代对 `narrow_phase.rs` / `epa.rs` 的改动只有 4 个提交，其中真正改引擎的是
  `9e2b8c9`（EPA 初始多面体改用 GJK 终止单纯形播种）与 `76d2c67`（clippy 收敛里的 1 处真改）。
  `dev` 的 `epa.rs` **仍含播种逻辑**（模块文档与代码都在），本车道在其之上只做了 **+37/−2**。
- 车道自身（`fca9329` 之后）的改动落在 `gvpe-math/src/mat3.rs`（`Mat3::mul_mat3` 修正）、
  `gvpe-solver/tests/known_gap_inertia_diagonal_only.rs`、`gvpe-runtime` 的 #10 登记与守护用例、
  以及若干测试侧 clippy 豁免 —— 与 1.2.1–1.2.3 的修复面**不重叠**。
- 1.2.2 / 1.2.3 经对抗审查确认是**测试侧断言写错**（引擎未改），1.2.1 是 `narrow_phase` 的
  标准 closest-point 重写 —— 三者都在本车道完成，D-02 表里「选 1 则 1.2 整包移交」**未发生**
  （已在 WBS §1 追加「D-02 事实记录」）。

**3. 顺带抓出的一条过期跨车道记录（本次的实际发现）**

`gvpe-runtime` 的 `KNOWN_GAPS` #9 仍写着「GJK 对点云凸包的**距离读数是坏的**」，并引用
`narrow_phase.rs:281` 的 `*direction = cross.cross(ab)`。实测：

- 该表达式在当前 `narrow_phase.rs` 里 **0 处命中**；`do_line` 已被 1.2.1 的 `reduce_simplex`
  （Ericson §5.1）整体替换，`Separated` 的 `distance` 取**最近点长度**（`narrow_phase.rs:247-251`）。
- `crates/gvpe-collision/tests/gjk_epa_ci_regressions.rs:174-183` 对 `ConvexHull × Box` 的分离情形
  断言 **GJK 分离距离 == 独立暴力真值（容差 1e-5）**，且该回归在 `dev` 上**绿**。
  #9 记录的 `Separated { distance: 608.4279 }` 是重写**之前**的读数。

处置：按「追加不改写」，在 `gvpe-runtime/src/lib.rs`（新增「#9 口径更正」小节）与
`gvpe-collision/src/tests_v020.rs`（同一条实测注记）两处**追加**更正，原行保留。
**未宣告已验证的部分**：`ConvexHull × Sphere` / `ConvexHull × ConvexHull` 两条组合的分离距离
没有独立真值断言（现有回归只覆盖 hull × box）—— 机制上读数与形状无关，但按「缺标比错标安全」，
这两条组合**不据此宣告已验证**。

**4. 状态**

**1.6.1 转 🟢 Done**；WBS §7 同步追加「现行状态快照（2026-12-16）」，明确下方历史基线小节里的
「🔴 1.1.1 阻塞 / 仍未做」**已过时**（原文保留），并保留「push 未做」这一仍然成立的事实。

### 12.25 WBS 1.3.4：AC-04 判定脚本化 + 纠正一条「编号撞号」旧记录（2026-12-16）

**1. 阻塞是记录错误，不是事实**

§12.13 事实 E 与 §12.21 第 3 条都写着「AC-04 的脚本化被 `ONT-ISS-001` 编号撞号阻塞」。逐处复核：

- 全仓 `ONT-ISS-001` 的每一处引用 —— `02_physics_ontology.md`（§Review 表第 11 行 / `AC-ONT-02` 条目 /
  `AC-ONT-04` 条目 / 写入守卫段）、`03_graph_schema.md`（§1 与追踪表）、`21_graph_compiler_detailed_design.md`
  （§21.3 / §21.6）、`15_testing_strategy.md`（§13.4 等）、`27_qa_register.md`（QA-D-04）——
  **指向的是同一个 issue**：Graph Node vs Runtime State 写入守卫的落实差距。语义唯一；代码侧 **0 处**引用。
- 真正撞号的是**文档号** `GVPE-DOC-21`（`21_shape_basic_design.md` 与 `21_graph_compiler_detailed_design.md`），
  且**已在 §4.2 改号修复**（`21_shape_basic_design.md` → `64_shape_basic_design.md`，T2 由 2 → 0）。

结论：AC-04 脚本化**没有前置阻塞**。两处旧结论已按「追加不改写」追加更正（§12.13 事实 E、§12.21 第 3 条）。

**2. 落地的判定器**

新增 `tools/gvpe-trace/tests/ac04_ontology_review.rs`（纯 `std`、只读仓库文件，**10 条用例，实测 10/10 绿**）：

1. 真实 `02_physics_ontology.md` 当前**通过** AC-04（每次测试重新解析，不靠记忆）；
2. §Review 登记表与 `**ONT-ISS-XXX**` 详情块的**编号集合必须一致** —— 有登记无详情块、有详情块未登记、
   详情块没写「严重度」，都要报出；
3. **正向对照**（判定器不是恒真）：High + 未关闭**必须**判出；Medium + 未关闭、High + 已关闭**不得**判出；
   严重度大小写不敏感；
4. 术语表（如「`ONT-ISS` 编号前缀（如 `ONT-ISS-001`）」）与正文提及**不得**被当成登记。

**3. 状态**

**1.3.4 转 🟢 Done**：AC-03 显式 Deferred（§12.21）+ AC-04 判定已脚本化（本节）。
WBS §7「现行状态快照」与 `CHANGELOG.md` 同步更新（CHANGELOG 里 2026-12-14 那条「编号撞号需先解决」
同样按追加方式更正）。

### 12.26 WBS 1.4.2：规范修订 —— 表头规则由「精确 4 栏」放宽为「含三列必需列」（2026-12-16）

**1. 上一节 §12.22 第 1 条的表头规则被本节推翻（原句保留，不改写）**

§12.22 定稿写的是「形态 = 规范 4 栏表格 `| # | 缺口 | 状态 | 说明 |`」，并据此把 3 个 crate 判为
「表头非规范 4 栏」。逐例复核后，**这条规则本身需要修订**：

| crate | 当时被判 | 复核结论 |
|---|---|---|
| `gvpe-ffi` | 多出「现状 / 证据」+「计划」两栏 | 附加列承载**证据与计划**，强行并成 4 栏会**丢信息** |
| `gvpe-solver` | 多出「实测证据」一栏 | 同上 |
| `gvpe-island` | `维度` / `v0.10 现状` / `v0.11 候选` | 是 v0.10 → v0.11 路线图表，**确实缺「缺口」与「状态」两列**，仍应报不合规 |

规范要回答的问题只有「还剩多少开放缺口」，为此只需要「有状态列 + 状态词在词表内」。
把「精确等于 4 栏」放宽为「**含 `#` / `缺口` / `状态` 三列必需列，允许附加列**」，
去掉的是**会逼人丢信息**的约束，保留的是判定所需的最小集。（Mavis 代拍板，依据 2026-09-08 15:19 JST 授权。）

**2. 工具改动（`tools/gvpe-trace/src/known_gaps.rs`）**

- 删除 `CANONICAL_HEADER` 与 `normalize_header()`；新增 `pub const REQUIRED_COLUMNS: [&str; 3] = ["#", "缺口", "状态"]`。
- `ViolationKind`：`HeaderNotCanonical` + `NoStatusColumn` **合并**为 `MissingRequiredColumn`
  （标签「表头缺必需列」），detail 形如「缺列：… ；实际表头：…」。
- **表形态识别同批修正**：原先靠「表头以 `| # |` 开头」判定表形态，导致**缺 `#` 列的表被误判成
  「非表格形态」** —— 修法被指向错的一侧。改为「以 `|` 开头且下一行是分隔行」。
- **渲染缺陷**：`render_audit()` 的细节内嵌原始表头（含 `|`），原先不转义会**把审计表自己的单元格撑破**；
  改为走 `report::escape_pipes`（提为 `pub(crate)`）。

**3. 测试（lib 38 → 40）**

- 附加列表头 → **合规**（原「异构表头必报」用例被本节推翻，改写为 `extra_columns_are_allowed_and_not_reported`）；
- 缺「状态」列 → **恰好一条** `MissingRequiredColumn`，且 detail 必须点名缺的列 + 实际表头；
- **逐列正向对照** `every_required_column_is_guarded`：少 `#` / `缺口` / `状态` **任何一列**都必须被判出
  —— 否则等于只守住了「状态」列；
- 审计表渲染转义（`audit_detail_pipes_are_escaped_in_the_rendered_table`）。

**4. 实测（一条命令可复现）**

`cargo run -p gvpe-trace -- known-gaps --repo <repo>` → **13 条不合规项**（上一节记的是 16 条，
本节不修改该数字，只在此标注其口径已被修订）。

| 种类 | 条数 | crate |
|---|---|---|
| 无登记小节 | 6 | `core` / `it` / `math` / `memory` / `mock` / `shape` |
| 非表格形态 | 3 | `dynamics`（编号 9 + 符号 3）/ `graph`（符号 4）/ `scheduler`（符号 5） |
| 表头缺必需列 | 1 | `island`（缺「缺口」与「状态」） |
| 状态词不在词表内 | 3 | `constraint`（`占位`×1、`能力已落地 / 接线被上游阻塞`×1）/ `solver`（`已修`×1） |

`gvpe-ffi` 与 `gvpe-solver` 因附加列合规而不再被报；crate 数与条目合计不变（15 个 crate / 9 个有登记 / 65 条）。

**5. 状态**

**1.4.2 仍 🟡 In Progress**：规范侧与工具侧已修订完，**剩下的是逐 crate 归一化的内容工作**
（65 条登记逐条判状态 + 6 个无登记 crate 由负责人补），不是工具工作。

**6. 顺带更正一处过期数字（追加，不改写 §12.5）**

§12.5 的 2026-12-12 更正里写「`dev` 领先 `origin/dev` 139 个提交」，该数字**已过时**：
本批提交前实测 `git rev-list --left-right --count origin/dev...dev` = `0 18`（`dev` tip = `a902e24`），
本批提交并 ff-merge 后为 **19** 个。原文保留不改写；**「push 未做」这一事实仍然成立**。

### 12.27 WBS 1.4.1：实测重定基线 —— 原描述大半不成立，真实异构是另一回事（2026-12-16）

**1. 为什么重定基线**

WBS 1.4.1 的名称写的是「各设计文档**正文章节编号体系统一**（现 doc 15 用 13.x、doc 17 用 1–14、
doc 02 用 1–26、doc 19 用 19.x、doc 26 用 18.x 混用）」，估时 3 周。本轮对**全部现行文档**（`docs/` 递归、
排除 `archive/`，实测 73 个 `.md`，其中设计文档 67 份与非设计文档 6 份）逐份量了 H2 / H3 的编号形态，
结论是**原描述里五条有三条不成立**，而真正的异构是另一回事。

**2. 原描述逐条核对**

| 原描述 | 实测 | 结论 |
|---|---|---|
| doc 15 用 13.x | H2 前缀 `0..14`（含 `13`），H3 前缀 `6, 13` —— `### 13.x` 对应的 `## 13.` 确实存在 | **不成立**（自洽，非混用） |
| doc 17 用 1–14 | H2 前缀 `0..14`，H3 前缀 `1,2,3,4,5,7,8,10` 全部落在 H2 之内 | **不成立**（自洽） |
| doc 02 用 1–26 | H2 前缀实测 `0..12`；27 个 H3 **全部不是 `N.M` 形态** | **不成立** |
| doc 19 用 19.x | H2 前缀 `0..14` **外加 `19`**：`## 19.1` ~ `## 19.7` 与 `## 0..14` **同为 H2 层** | **成立** |
| doc 26 用 18.x | H2 前缀只有 `0..13`，H3 前缀 `7,8,9,18` —— `### 18.M` 在 H2 中**无对应章节** | **成立** |

**3. 真实的异构形态（两套编号体系并存，且层级不一致）**

- **模板章节**统一是 `## 0. 文档元数据` / `## 1. 修订历史` / `## 2. 文档目的` / … 的 `0..N` 连续编号。
- **正文章节**另起一套，且落点分两种：
  - `18` / `19` / `20` / `21` 四份：正文章节是 **`## <文档号>.M`（H2 层）**，与模板章节**同级混用**
    （例：`18_joints_ccd_design.md` 的 `## 18.4 求解器集成` / `## 18.5 CCD` / `## 18.6 欠 … 的测试夹具`）。
  - `22` / `23` / `24` / `25` 四份：正文章节是 **`### <文档号>.M`（H3 层）**，H2 只有 `0..14`；
    `26_tech_selection.md` 同形但用 **`### 18.M`**（历史号，不是文档号 26）。
- **其余零散形态**：`37_pr_template.md` / `IT_TEST_DESIGN.md` / `MOCK_TEST_DESIGN.md` / `TRACEABILITY.md`
  从 `1` 起编（无 `0`）；`66_faq.md` / `README.md` **完全无编号**；`5D_TUNING_REPORT.md` 15 个 H2 里 2 个无编号；
  `01` / `02` / `03` / `17` / `41` / 本报告的 H3 **混用无编号与编号**。

**4. 重编号的风险面（为什么本轮只定基线、不动手）**

`27_qa_register.md` 与 `26_tech_selection.md` 自身有**大量** `D-26` 的 `18.x` / `18.x` 形式的锚点引用
（实测仅 `27_qa_register.md` 就有 20+ 行）。改这些文档的章节号必须**同批**改引用，
否则 T4 missing-section 会红 —— 好消息是 T4 正是这件事的安全网（当前 **0 error**）。

**5. 状态**

**1.4.1 仍 ☐ Not Started**（本轮只做基线重定，**未改任何文档的编号**）。
按实测，剩余工作量远小于原估 3 周：真正要决策的只有一件事 —— **正文章节统一用哪一套**
（模板 `0..N` 连续续编，还是保留「文档号.M」但统一到同一层级），涉及 9 份文档（18–26）；
其余零散形态（从 1 起编 / 完全无编号 / H3 混用）是独立的小项。**决策待拍板后再执行。**

### 12.28 WBS 1.4.2：内容归一化首批 —— 3 条越界状态词逐条判，2 条改、1 条不猜（2026-12-17）

**1. 范围**

§12.26 的审计报出 3 条「状态词不在词表内」。本轮逐条查证据后**只改有证据的两条**，
第三条按「缺标比错标安全」**不猜**。改动全部是**文档注释**，不触碰任何数值路径。

**2. 逐条处置**

| 位置 | 原状态列 | 处置 | 依据 |
|---|---|---|---|
| `gvpe-solver` #2 睡眠体行 λ 无界累积 | `**已修**（2026-10-06，惰性行短路）` | → `**已关闭**`，括号内容移进「实测证据」列 | 同文件「### #2 的根因与修法（2026-10-06 已关闭）」已如此表述 |
| `gvpe-constraint` #10 关节 warm-start 未接入求解路径 | `**能力已落地 / 接线被上游阻塞**（2026-10-06 更新）` | → `**部分关闭**`，原措辞与日期移进「说明」列开头 | 说明列写明「能力已落地 + 接线随上游拍板冻结」＝ 部分关闭 |
| `gvpe-constraint` #9 `deterministic` feature | `**占位**` | **不改** | 该 feature 是**无条件确定性**的占位开关（`Cargo.toml` 注释与 `gvpe-island` #7 都这么写）；是否需要真开关取决于未来是否引入并行 / 非确定性路径，现有文档给不出判定 |

**3. 实测（一条命令可复现）**

`cargo run -p gvpe-trace -- known-gaps --repo <repo>` → **11 条不合规项**（§12.26 记的是 13 条，
本节不修改该数字，只标注口径变化）。构成：

| 种类 | 条数 | crate |
|---|---|---|
| 状态词不在词表内 | 1 | `constraint`（`占位`×1 —— 即上面第 3 行，**待拍板**） |
| 无登记小节 | 6 | `core` / `it` / `math` / `memory` / `mock` / `shape` |
| 非表格形态 | 3 | `dynamics`（编号 9 + 符号 3）/ `graph`（符号 4）/ `scheduler`（符号 5） |
| 表头缺必需列 | 1 | `island`（缺「缺口」与「状态」） |

条目合计与 crate 分布不变（15 crate / 9 有登记 / 65 条）。

**4. 剩余工作的性质（不再是工具问题）**

- **1 条待拍板**：`gvpe-constraint` #9 的状态词。
- **6 个无登记 crate**：工具刻意**不补空表**（无法区分「没有缺口」与「没登记」），必须由该 crate 负责人补。
- **3 个列表型 + 1 个缺列**：把既有列表 / 路线图表改写成规范表格 —— 逐条判状态的内容工作。
- **1.4.2 仍 🟡 In Progress**。

**5. 顺带更正一处过期数字（追加，不改写 §12.26）**

§12.26 第 6 条写「本批提交并 ff-merge 后为 **19** 个」，该数字在 `0f53d62`（1.4.1 基线重定）合入后**已过时**：
该批合入后实测 `git rev-list --left-right --count origin/dev...dev` = `0 20`（`dev` tip = `0f53d62`），
本批 `1d4f9e2` 提交并 ff-merge 后为 **21** 个。原文保留不改写；**「push 未做」这一事实仍然成立**。

### 12.29 push 已做 + 真实 CI 复跑 8 job 全绿；D-03 获追认（2026-12-17）

**1. push**

`dev` 的 22 个提交已 push 到 `origin/dev`：`9379061..077b0b9`（快进，无重写）。
实测 `git rev-list --left-right --count origin/dev...dev` = `0 0`，`dev` 与 `origin/dev` 完全同步，
两个工作树均干净。此前各节里所有「push 未做 / 尚未 push」的记录**自本节起过时**
（原文按「追加不改写」纪律保留）。

**2. 真实 CI 复跑结果**

run **50135420932**（head `077b0b9`，event `push`，2026-12-17 19:13 UTC）—— **8 个 job 全绿**：

| job | 结论 |
|---|---|
| `PR Checks (Core)` | ✅ success |
| `Full CI (main / dev)` | ✅ success |
| `Integration Tests (gvpe-it + gvpe-mock)` | ✅ success |
| `Cross-Platform Build (ubuntu-latest / x86_64-unknown-linux-gnu)` | ✅ success |
| `Cross-Platform Build (ubuntu-22.04-arm / aarch64-unknown-linux-gnu)` | ✅ success |
| `Cross-Platform Build (macos-latest / x86_64-apple-darwin)` | ✅ success |
| `Cross-Platform Build (macos-latest / aarch64-apple-darwin)` | ✅ success |
| `Cross-Platform Build (windows-latest / x86_64-pc-windows-msvc)` | ✅ success |

**3. 这次复跑覆盖了什么**

这 22 个提交里包含：1.6.1 车道对齐盘点（§12.24）、AC-04 判定脚本化（§12.25）、
1.4.2 known-gaps 规范修订（§12.26，含工具侧 `REQUIRED_COLUMNS` 重构与单测 38 → 40）、
1.4.1 基线实测重定（§12.27）、1.4.2 内容归一化首批（§12.28）。
因此本节同时是**这五项的 CI 侧证据** —— 本地 6 道门禁（fmt / clippy / test-all / test-nodef / trace / artifacts）
与真实 CI 8 个 job **均全绿**，两侧无分歧。

**4. 覆盖不到的部分（如实记录）**

本地无法复现、只能由 CI 覆盖的三类检查，本节是它们的**首次在合并后 dev 上的实证**：
cross-platform 5 target 矩阵（含 macOS x86_64 / arm64）、MSRV build check、`cargo deny check`。
本次三者均 ✅。

**5. D-03 获追认**

Ulysses 于 2026-12-17 明确回复「按照你的推荐即可」，D-03 的推荐项即 **1. 维持阻断**。
D-03 由「Mavis 代行拍板」转为**已获追认**，终态 = **维持阻断**；`65_wbs_5d_baseline.md` 的 1.1.2（🟢 Done）成立。
若日后改选「降为告警」，回退路径仍按 `28_workflow.md` §11.41 末尾处理。

**6. 仍未闭合（不因本节而变）**

- 1.4.1 编号统一方向**仍未执行**（本轮未改任何章节编号）。
- 1.4.2 仍 🟡 In Progress（剩 1 条状态词待判 + 6 个无登记 crate + 3 个列表型 + 1 个缺列）。
- 1.3.1 / 1.3.2 / 1.3.5 / 1.4.3 / 1.4.4 / 1.5.2 / 1.5.3 / 1.6.2 / 1.6.4 仍 ☐ Not Started。

### 12.30 WBS 1.4.1：层级统一首批 + 修掉一处重号缺陷（2026-12-18）

**1. 执行的方向**

按「**保留文档号前缀、只统一层级**」执行（§12.27 记的待拍板项之一；本次由 Mavis 代行拍板，
依据 2026-09-08 15:19 JST 授权）。**未改任何章节号。**

**2. 改了什么**

| 文档 | H2→H3 | H3→H4 |
|---|---|---|
| `18_joints_ccd_design.md` | 6 | 3 |
| `19_softbody_xpbd_design.md` | 7 | 4 |
| `20_shape_advanced_design.md` | 6 | 0 |
| `21_graph_compiler_detailed_design.md` | 7 | 0 |
| **合计** | **26** | **7** |

改后 `18`–`26` 九份的正文章节**层级完全一致**：均为 `### <文档号>.M`，
挂在 `## 14. 正文` 之下（`26` 是 `## 13. 正文`）。`22`–`26` 本来就是 H3，未改。

**3. 为什么章节号集合不变（这是本批能安全落地的前提）**

`tools/gvpe-trace/src/doc_index.rs` 的 `extract_sections()` 按**标题文本**取号（`heading_section`），
与 `#` 的个数无关；`rules.rs` 的 `section_exists()` 也只做字符串比对。
因此纯层级下沉对 T4（missing-section）**零影响** —— 实测 `gvpe-trace check` 仍 **0 error / 33 warning**，
引用数 **代码 117 / 文档 978** 不变，生成物 `TRACEABILITY.md` 与 `docs/README.md` 重生成后**逐字节无 diff**。

**4. 顺带修掉的重号缺陷**

`26_tech_selection.md` 第 449 行原为 `#### 18.8.2 风险与缓解`，挂在 `### 18.9 日志与追踪（评估）` 之下，
与第 426 行 `#### 18.8.2 候选与拒绝` **同号**。已改为 `#### 18.9.2`。

判定依据：其父标题是 `### 18.9`，同父的上一条是 `#### 18.9.1 决策`，故它是 18.9 的第二个子节 ——
这是**从结构推导**，不是猜。全仓唯一引用该号的是 `deny.toml:97`
（`GVPE-DOC-26` 的 `18.8.2` —— 错误处理 / 核心 crate 拒绝），指的是第 426 行那一条，不受影响。

**为什么工具没报**：`extract_sections()` 对章节号**去重**，重号被静默吞掉；T4 只查「引用的章节存不存在」，
不查「同一号是否出现两次」。**这本身是一条工具盲区**，记在此处，未在本批修工具。

**5. 仍未做（1.4.1 仍 🟡 In Progress）**

- doc 26 的正文章节仍用**历史号 `18.x`**，与文档 18 的 `18.x` 撞号。实测显式指向 doc 26 的 `18.x` 引用共
  **129 处、跨 24 个文件**（`27_qa_register.md` 51、`28_workflow.md` 17、`deny.toml` 11、
  `60_module_dependency_matrix.md` 7、`57_coding_standards.md` 7，其余分散）。
  §12.27 里估的「20+ 行」偏小，以本节实测为准。改号必须**同批改引用**；T4 是双向安全网
  （漏改 → missing-section，错改 → 指向不存在的章节），但**裸锚点**（无文档绑定的 `§`）不在网内，需人工扫。
- 零散形态另计：`37_pr_template.md` / `IT_TEST_DESIGN.md` / `MOCK_TEST_DESIGN.md` / `TRACEABILITY.md` 从 1 起编；
  `66_faq.md` / `README.md` 完全无编号；`01` / `02` / `03` / `17` / `41` 与本报告的 H3 混用无编号。

### 12.31 WBS 1.4.2：内容归一化第二批（3 个 crate 入表）+ 一条新风险 R-07（2026-12-18）

**1. 改了什么**

| crate | 原形态 | 处置 |
|---|---|---|
| `gvpe-dynamics` | 编号列表 9 条（其中 #7 带 3 个子项） | 改为规范表（`#` / `缺口` / `状态` / `说明`），9 行，状态全部 `**开放**` |
| `gvpe-scheduler` | 项目符号 5 条 | 改为规范表，5 行，状态全部 `**开放**` |
| `gvpe-island` | 表格但**缺「缺口」与「状态」两列** | 表头改为 `#` / `缺口` / `状态` / `v0.10 现状` / `v0.11 候选`，8 行状态全部 `**开放**` |

`gvpe-island` 的原 `维度` 列表头改名为 `缺口`，**单元格内容逐字未动** —— 这是表头归一化，不是内容改写。

**2. 状态词怎么定的（无一条是猜的）**

三处状态全部可从原文直接推出：

- `gvpe-dynamics`：9 条分别是「无 design doc **待 DDD Review 拍板**」「算法选型为**草案**」「v0.4+ **评估**」
  「**未做** miri」「**未做**性能基准」「feature 实质效果**留 v0.4+ 实测**」「**未覆盖**」「**留 v0.4+**」「**未提供**」。
- `gvpe-scheduler`：5 条是「**留 v0.4+**」「顺序执行（MVP）」「**草案**，未实施」「**未做**」「**未做**」。
- `gvpe-island`：小节标题本身就是「v0.10 → v0.11 **待补**」，每行都是「现状 → 候选」。

即：全部落在「尚未做」这一档 ⇒ `**开放**`。

**3. 实测（一条命令可复现）**

`cargo run -p gvpe-trace -- known-gaps --repo <repo>` → **不合规项 11 → 8**：

| 种类 | 条数 | crate |
|---|---|---|
| 状态词不在词表内 | 1 | `constraint`（`占位`×1 —— 仍待拍板） |
| 无登记小节 | 6 | `core` / `it` / `math` / `memory` / `mock` / `shape` |
| 非表格形态 | 1 | `graph`（项目符号 4 条） |

**登记条目合计 65 → 62** —— 这个变化必须说清：`dynamics` #7 的 3 个子项在**列表形态**下各算一条，
入表后并成 1 行；三条原文（「高速穿透未覆盖 / 数值爆炸未覆盖 / 大力冲击仅覆盖恒定力」）
**都在「说明」列里，信息没有丢**，只是计数口径从「符号条目」变成「表格行」。

**4. 为什么 `gvpe-graph` 不改**

它的 4 条标题是「已知缺口（per commit body DDD Review **必查项**）」，逐条看：

| 条目 | 能否推导状态 |
|---|---|
| 容器实现选 `Vec` 而非 `petgraph` | 可 —— `graph.rs` 写了理由 + **未来升级路径**（10³ 阈值换 `HashMap`）⇒ `开放` |
| 节点 / 边 trait **不**要求 `bytemuck::Pod` | **不可** —— 给了理由（PKG 高语义、非热路径 POD），是**有理由的设计选择**，源文本不给状态词 |
| 不提供 Cypher 类查询语言（不在 MVP 范围） | 可 —— 范围声明 ⇒ `明确不做` |
| 与未来 `gvpe-collision` / `gvpe-scheduler` 集成的 trait 预留 | **不可** —— 「预留已做、集成未发生」在四个词里没有明确归属 |

四条里两条不可推导，而表格**要求**每行都有规范状态词。强行入表等于替内容做断言，
按「缺标比错标安全」**不改**，留给 crate 负责人补齐。

**5. 新风险 R-07：验证机磁盘空间耗尽导致门禁假红**

本批首次全量门禁 **3 绿 3 红**：

| 门禁 | 退出码 | 现象 |
|---|---|---|
| `fmt` / `clippy` / `test-all` | 0 | 绿 |
| `test-nodef` | 101 | `could not exec the linker link.exe` / `指定不存在的设备。 (os error 433)` / `linking with link.exe failed: exit code: 0xc0000006` |
| `trace` | 101 | `error: manifest path ... does not exist` |
| `artifacts` | 1 | 同上 |

**根因不是代码**：实测 **D 盘只剩 1.89 GB** 自由空间。`D:\Physis\.worktrees` 下的 `.target-*`
构建缓存合计约 **22 GB**（`.target-1981` 5.15 / `.target-kg` 3.12 / `.target-ac04` 2.94 /
`.target-clippy2` 2.54 / …），分属不同会话与车道 —— **一个都没有动**。

**处置**：改用**另一块盘上的全新独立 target 目录**（`E:\Temp\gvpe-target-149`，E 盘余 344 GB）重跑全量 6 道门禁：

| 门禁 | 退出码 | 秒 |
|---|---|---|
| `fmt` | 0 | 5 |
| `clippy` | 0 | 62 |
| `test-all` | 0 | 483 |
| `test-nodef` | 0 | 491 |
| `trace` | 0 | 1 |
| `artifacts` | 0 | 1 |

**6/6 全绿**，证明上一轮三道红纯属环境。已登记为 `65_wbs_5d_baseline.md` §8 的 **R-07**，
缓解措施写明三条：验证前先看目标盘剩余空间；空间不足时换盘用全新独立 target 目录；
**不得**为腾空间删除其它会话 / 车道的 `.target-*`。

**6. 状态**

1.4.2 仍 🟡 In Progress：剩 1 条状态词待拍板（`gvpe-constraint` #9 的 `占位`）、
6 个无登记 crate、`gvpe-graph` 的列表形态。

### 12.32 WBS 1.3.1：需求覆盖率三层基线实测 —— 原「≥60%」目标会造出假覆盖（2026-12-18）

**1. 需求 ID 全集（实测 20 条）**

从 `docs/00_foundation/01_requirements.md` 正则抽取 `GVPE-(FR|NFR|GPH|VEC|PERF|LIC)-\d{3}` 去重：

| 前缀 | 条数 | 编号 |
|---|---|---|
| `GVPE-FR` | 8 | `001`–`008` |
| `GVPE-NFR` | 4 | `001`–`004` |
| `GVPE-GPH` | 3 | `001`–`003` |
| `GVPE-VEC` | 2 | `001`–`002` |
| `GVPE-PERF` | 2 | `001`–`002` |
| `GVPE-LIC` | 1 | `001` |
| **合计** | **20** | |

**2. 三层覆盖率（分开量，不合并）**

| 层 | 口径 | 命中 | 覆盖率 |
|---|---|---|---|
| 需求 → 设计文档 | `docs/` 现行文档，**排除** `archive/` 与 `01_requirements.md` 自身 | 20 / 20 | **100%** |
| 需求 → 实现代码 | `crates/**` 非测试 `.rs` | 2 / 20 | **10%** |
| 需求 → 测试代码 | `crates/**/tests/*.rs` 与 `src/tests.rs` | 0 / 20 | **0%** |

实现侧 2/20 与 WBS 1.3.1 行原本写的「2/20」一致 —— **WBS 的基线数字成立**。

**3. 但那 2 处命中不是「实现」**

| 位置 | 原文 | 性质 |
|---|---|---|
| `crates/gvpe-ffi/src/lib.rs:93` | `//! （per \`GVPE-FR-008\` + \`26_tech_selection.md\` §"FFI 头生成"）。` | `//!` 文档注释 |
| `crates/gvpe-graph/src/lib.rs:9` | `//! - **禁止热路径查询**（GVPE-GPH-003）：本 crate 是离线 / 编译器阶段使用，` | `//!` 文档注释 |
| `crates/gvpe-ffi/cbindgen.toml:4` | `# - \`GVPE-FR-008\`（C ABI 表面须可被 Unity / Unreal / Godot 消费）` | 构建元数据 |
| `crates/gvpe-graph/Cargo.toml:8` | `description = "... (GVPE-GPH-003)."` | 包描述元数据 |

**四处全部是注释 / 元数据，没有任何一处出现在可执行代码或测试断言里。**
即：按「已实现」口径，需求 → 实现 **0/20**。

**4. 判定标准（Mavis 代拍板，依据 2026-09-08 15:19 JST 授权）**

1. 覆盖率**分三层计**，不合并成单一数字 —— 三层的工程含义不同，合并会掩盖最差的一层。
2. **「引用」≠「实现」**：只出现在 `//!` 文档注释 / `Cargo.toml` / `cbindgen.toml` 里的命中，
   只能算「已标注」，不能算「已实现」。

**5. 由此得出的结论：原目标口径需修订**

WBS 1.3.1 原文写的是「代码侧引用覆盖率 2/20 → **≥ 60%**」。按字面执行，
达成方式就是在源码注释里补需求 ID 提及 —— **这会造出假覆盖**：注释里写了 ID，
既不表示该需求被实现，也不表示它被测过。**本节不把 1.3.1 记为 Done，也不动手补注释。**

回退路径：若认为「标注即覆盖」才是本仓口径，改判定标准即可 —— **本节三层实测数字不变**，
只有「实现」那一列的解读会变。

**6. 弱链接（设计侧虽 100%，但有两条只挂在一处）**

| ID | 唯一出现位置 |
|---|---|
| `GVPE-GPH-002` | `21_graph_compiler_detailed_design.md:245` |
| `GVPE-NFR-004` | `26_tech_selection.md:572` |

**7. 最严重的一环是测试侧 0/20**

需求 → 测试的锚点**一个都没有**。这直接卡住下游两项：1.3.2（AC-01 可验证化）与
1.3.5（`gvpe-trace` 下探到需求层）。**先补测试侧锚点，再谈实现侧。**

**8. 状态**

1.3.1 转 🟡 In Progress：基线与判定标准已定；**未达原目标，且原目标口径待修订**。
把三层基线做成 `gvpe-trace` 的只读子命令（使基线可一条命令复现）**不在本节范围**，
属 1.3.5 的工具扩展。

### 12.33 WBS 1.4.1：doc 26 历史号 `18.x` → `26.x`（第二批）（2026-12-18）

**1. 为什么改**

`26_tech_selection.md` 的正文章节用**历史号 `18.x`**，与 `18_joints_ccd_design.md` 的 `18.x` **撞号**。
工具侧不受影响（`extract_sections()` 按文档分别取号，T4 逐文档解析），但对人读是实打实的歧义：
同一个 `18.x` 在两份文档里指完全不同的内容。

**2. 改写范围（实测）**

| 对象 | 数量 |
|---|---|
| doc 26 自身标题 | **53**（H3 16 + H4 37） |
| doc 26 自身锚点 | **64**（`18.x` 形式 61 + 裸 `18` 形式 3） |
| 其它文件里显式指向 doc 26 的引用 | **111 行 / 22 个文件** |

引用改写按文件分布（前列）：`27_qa_register.md` 32 行、`28_workflow.md` 18 行、`deny.toml` 11 行、
`57_coding_standards.md` 7 行、`60_module_dependency_matrix.md` 7 行、`62_unsafe_inventory.md` 4 行、
`61_performance_engineering.md` 4 行、`55_error_code_catalog.md` 4 行，其余分散。

**3. 改写规则与它的安全性**

规则：**只在含 doc 26 标识（`26_tech_selection` / `GVPE-DOC-26` / `D-26` / `26号文書`）的行上**
把 `18.x` 改写为 `26.x`。

安全性依据是**实测**而非假设：全仓**没有任何一行同时出现 doc 26 标识与 doc 18 标识**
（`18_joints_ccd_design` / `GVPE-DOC-18` / `D-18` / `18号文書`）。因此按行改写不会误伤 doc 18 的引用。

**4. 明确未动的部分**

| 对象 | 原因 |
|---|---|
| `docs/archive/` | 另一世代，不参与现行编号 |
| `tools/gvpe-trace/src/scan.rs` | 7 处：3 处**单测夹具**（合成文档，改了会动测试断言）+ 3 处模块文档 + 1 处注释 |
| `crates/gvpe-constraint/**` | 11 处全部是 `GVPE-DOC-18` 的 `18.x`，属 doc 18 |

**唯一需要人工判读的一处**：`47_kt_plan_template.md:45` 写的是不带 `.md` 的 `26_tech_selection`，
按同一规则改写（`18.13` → `26.13`、裸 `18` → `26`）。

**5. T4 双向安全网实测生效（这是本批最有价值的部分）**

改完首跑 `gvpe-trace check` 报 **1 个 error / 33 warning** —— T4 missing-section 命中
`65_wbs_5d_baseline.md`，原因是本报告与 WBS 里**描述改号前状态的历史叙述**含 `D-26` 的 `18.x` 锚点，
改号后这些锚点指向不存在的章节。

处置：按「追加不改写」纪律**不能改写历史句子**，于是把这几处的章节锚点前缀去掉、**保留数字与含义**
（即 `D-26` 的 `18.x` 不再写成带锚点前缀的形式）。历史信息不变，只是不再断言一个活锚点。
改后 T4 归零。

**这同时验证了 §12.30 记的那条判断**：T4 对「漏改」和「错改」都是双向可检的，
但**只覆盖带文档绑定的锚点** —— 本次唯一的漏网候选正是靠「无一行同时含两个标识」这条实测排除的。

**6. 过程中修掉的两处自身失误（如实记录）**

1. 批量改写用了 `File.WriteAllLines`，把 22 个文件的 **LF 改成了 CRLF**，并给原本无行尾换行的文件**加了行尾换行**。
   已用 git 的 `\ No newline at end of file` 标记逐文件校正回原状 —— 校正后 `git diff` 平衡（插入数 = 删除数），
   且所有 `+` 行都含 `26`，无夹带改动。
2. 第一版误把 WBS / 报告里**描述改号前状态的历史叙述**一并改写（违反追加不改写）。已 `git checkout` 还原到 HEAD，
   再按第 5 节的方式处理。

**7. 状态**

1.4.1 仍 🟡 In Progress：doc 26 历史号已消。**本节初稿对「零散形态」的描述已被 §12.34 实测更正** ——
初稿把 `66_faq.md` 记为「完全无编号」、把 `01` / `02` / `03` 记为「H3 混用无编号」，**两处均不成立**；
剩余项见 §12.34 第 4 节。

### 12.34 WBS 1.4.1：「零散形态」描述的实测更正 + 一处规则盲区（2026-12-19）

**1. 为什么要重测**

§12.33 第 7 节的初稿描述了 1.4.1 剩余的「零散形态」，其中两条断言在重测后**不成立**。
§12.33 是本批**未提交**初稿，故其第 7 节按实测**就地改正**（见该节），不产生「先提交再更正」的修订历史；
已提交的 §12.27 / §12.30 原文一律保留。

**2. 标题编号形态实测**

正则：`^#{2,4}\s+(\d+(\.\d+)*\.?|Q\d+|ADR-\d+|[A-Z]\.)\s`

| 文档 | H2 带编号 / 总数 | H3 带编号 / 总数 | 真正无编号 |
|---|---|---|---|
| `01_requirements.md` | 13 / 13 | 24 / 24 | 0 |
| `02_physics_ontology.md` | 13 / 13 | 26 / 27 | 1（`### Review — Ontology Review (mandatory before this baseline is accepted)`） |
| `03_graph_schema.md` | 21 / 21 | 10 / 10 | 0 |
| `17_detailed_design.md` | 29 / 29 | 31 / 32 | 1（`### 目次`） |
| `41_design_review_template.md` | 8 / 8 | 4 / 5 | 1（`### 评审人最低配置`） |
| `37_pr_template.md` | 13 / 13 | — | 0 |
| `IT_TEST_DESIGN.md` | 8 / 8 | 19 / 19 | 0 |
| `MOCK_TEST_DESIGN.md` | 9 / 9 | 29 / 29 | 0 |
| `5D_TUNING_REPORT.md` | 13 / 15 | 51 / 55 | 0（未匹配的是 `## 4A.` / `## 4B.` / `### 4A.1`–`4A.4` 体系，正则未覆盖） |
| `66_faq.md` | 0 / 10 | — | 0（实为 `## Q1：`～`## Q10：`，Q 前缀 + 全角冒号，正则未覆盖） |
| `TRACEABILITY.md` | 6 / 6 | 0 / 2（`### T6 orphan-doc` / `### T8 archive-id-collision`） | 生成物 |
| `docs/README.md` | 0 / 8（全为目录名） | — | 生成物 |

**3. 自身失误（如实记录）**

第一版正则**漏了编号后的尾点**，`## 0. 文档元数据` 这类标题不匹配，导致所有 H2 被记成「编号 0」。
已修正正则后重量，上表是修正后的读数。

**4. 结论：1.4.1 剩余项收敛为 4 类**

1. **3 个真正无编号的 H3**：`02_physics_ontology.md` 的 `### Review — …`、`17_detailed_design.md` 的 `### 目次`、
   `41_design_review_template.md` 的 `### 评审人最低配置`。
2. **1 个起编差异**：`37_pr_template.md` / `IT_TEST_DESIGN.md` / `MOCK_TEST_DESIGN.md` 从 1 起编，无 `0.` 章。
3. **1 个体系决策**：`66_faq.md` 用 `Q1`–`Q10` 前缀，是否统一为数字编号需拍板。
4. **2 个生成物**：`TRACEABILITY.md` 与 `docs/README.md` —— 文件头均明写「本文件由 `gvpe-trace` 生成……**不要手工编辑**」，
   属 `tools/gvpe-trace/src/` 工具侧，**文档侧不可改**。

即：初稿的「`66_faq.md` 完全无编号」**不成立**；「`01` / `02` / `03` 的 H3 混用无编号」**缩为 0 个**
（真正无编号 H3 合计 3 个，分布在 `02` / `17` / `41`）；「本报告 H3 混用无编号」**不成立**。

**5. 一处真实漏改 —— 改写规则与 T4 的共同盲区**

§12.33 第 3 节的规则是「在含 doc 26 标识的行上把 `18.x` 改写为 `26.x`」，T4 安全网也**只检查带 `§` 的锚点**。
二者共同的盲区是**不带 `§` 的自然语言引用**：

`docs/03_cross_cutting/27_qa_register.md:249` 原文写「26 号文档第 **18.15** 节给出的变更流程」—— 不带 `§`，
故两条机制都抓不到。已改为「第 26.15 节」，并核实 `26_tech_selection.md:590` 确有 `### 26.15 附录：选型变更流程`。

双向扫描（同一行同时含 doc 26 标识与 `\b18\b`）实测 **17 处 / 5 个文件**：`CHANGELOG.md` 1、
`tools/gvpe-trace/src/scan.rs` 3、`5D_TUNING_REPORT.md` 7、`65_wbs_5d_baseline.md` 4、`27_qa_register.md` 2
（其中 1 处是 `QA-I-18` 误报）。除已修的这 1 处外，其余全是历史叙述或 `scan.rs` 的模块文档 / 单测夹具，
按既定决策不动。**真正的漏改只有 1 处。**

**6. 本批 Rust 改动面**

仅文档注释，**无可执行代码变更**：`crates/gvpe-math/src/lib.rs`（2 行 `//!`，章节号 `18.5` → `26.5`）、
`crates/gvpe-memory/src/lib.rs`（1 行 `//!`，章节号 `18.6.2` → `26.6.2`）。
（本节按 §12.33 第 5 节的纪律**不写带 `§` 的锚点**：改号后 `18.x` 已不存在，活锚点会触发 T4。）

**7. 一条过期快照的更正**

验收反馈里「`tune/5d-traceability` = `4d2e097`、领先 `dev` 13 个提交、工作树 clean」**已过期**。
2026-12-19 现场实测：`HEAD` = `6c7e7c5`，`git rev-list --left-right --count dev...tune/5d-traceability` = `0 0`
（与 `dev` 完全同步），工作树 26 个文件未提交；`crates/gvpe-collision/tests/` 下**无**残留临时探针文件
（现存 `bvh_scratch_reuse.rs` / `gjk_epa_ci_regressions.rs` / `narrow_phase_regression.rs` /
`sat_gjk_differential_proptest.rs` 及其 `proptest-regressions` 种子）。

**8. 门禁状态（诚实口径）**

- `fmt` `exit=0`、`clippy` `exit=0` —— 有效，因其后无任何文件被改动。
- `trace` / `artifacts` —— 本节与 §12.33 第 7 节的编辑使 23:42 那批生成物**再次过期**，须在提交前重跑。
- `test-all` —— 首轮 `LNK1104` 已取证为环境性（E 盘 292.78 GB 空闲；同名 `.pdb` / `.d` 与多数 `.rcgu.o`
  时间戳为上一批遗留；同一测试在 `--no-default-features` 下 0:24:50 链接成功）。第二轮 `exit=1` 但
  `test-all.log` / `test-nodef.log` / `gates-156.log` **全部 0 字节**，失败原因不可见。
  本轮改用全新独立 target 目录 `E:\Temp\gvpe-target-157` 重跑，结论以该次为准；
  **在拿到可观测输出前，test-all 既不作「通过」也不作「证伪」的断言。**

### 12.35 WBS 1.3.1：原目标口径作废 —— 改为三层分列、测试层优先（2026-12-19）

**1. 来源标注（先说清楚这不是谁拍的）**

本节口径来自 2026-12-19 的一次问卷，**该问卷超时自动选中推荐项，不是用户确认**
（`responseSource = automatic_timeout`，`explicitUserConfirmation = false`）。按既有授权（2026-09-08 15:19 JST
第 6 次强化「Mavis 全权代 Ulysses 决策」）Mavis 据此代拍板落档；**用户随时可以推翻**，推翻时本节按「追加不改写」
加一节更正即可。用户可改的两个决定是：① 1.3.1 目标口径怎么改；② 本批做完后主攻哪条 WBS 线。

**2. 作废的口径**

WBS 1.3.1 行标题原写「需求 ID 代码侧引用覆盖率 **2/20 → ≥ 60%**」。§12.32 已实测证明：按字面执行，
达成方式就是在源码注释里补需求 ID 提及 —— **那会造出假覆盖**（注释里写了 ID，既不表示该需求被实现，
也不表示它被测过）。**该口径自本节起作废。**

**3. 替换成的三条约束**

1. 覆盖率**按三层分列各自计**，不合并成单一数字 —— 三层工程含义不同，合并会掩盖最差的一层。
2. **测试层为第一优先**。基线是 0/20，且它是**唯一同时卡住两条下游**的一环：
   1.3.2（AC-01 可验证化）与 1.3.5（`gvpe-trace` 下探到需求层）都以它为前置。
3. **只认可执行断言锚点**：`//!` 文档注释 / `Cargo.toml` / `cbindgen.toml` 里的需求 ID 一律计为「已标注」，
   **不计入任何一层的分子**。这一条是防假覆盖的硬闸 —— 没有它，「覆盖率」这个数字随时可以被注释做上去。

**4. 本轮刻意不设百分比阈值**

新口径没有写「测试层 → ≥ X%」。理由：凭空的百分比会重蹈「≥ 60%」的覆辙 —— 那正是本节要废掉的东西。
**阈值待 1.3.2 的回放 harness 落地、能实测「一条需求确实被测过」之后再按实测设定。**
在此之前，1.3.1 的可交付物是**三层基线数字 + 三条约束**，不是某个百分比。

**5. 由此确定的下一步主攻方向**

同一次问卷的第二问同样为**自动选中**：本批（doc 26 改号 + §12.34 + 本节）提交后，
主攻**补需求→测试锚点**，以解锁 1.3.2 与 1.3.5。这是当前唯一能同时推动两条下游的入口。
备选（先收 1.4.1 / 1.4.2 的纯文档治理）见效快但不解锁任何下游，故未采纳。

**6. 状态**

1.3.1 仍 🟡 In Progress：基线、三条约束、下一步方向已定；**阈值未定，测试层仍 0/20**。

### 12.36 「分母不是 20」—— 五条需求今天不可能有可执行锚点（2026-12-19）

**1. 为什么补这一节**

§12.35 决定不设百分比阈值。本节给出该决定的**第二条独立理由**：
「需求 → 测试 0/20」这个分母本身不成立 —— 其中一部分需求的**约束对象在今天根本不存在**，
给它们写测试锚点不是「补覆盖」，而是**凭空断言一个尚不存在的实现**（违反「缺标比错标安全」）。

**2. 实测：四个计划中的 crate 目录不存在**

`Cargo.toml` 的 `workspace.members` 里 `gvpe-vector` / `gvpe-compiler` / `gvpe-inference` / `gvpe-3dgs`
四行**被注释掉**（注释写明「全部 17 个 crate 计划在 M2-M4 里程碑逐步加入」）；实测
`crates/` 下只有 **15 个 crate**（collision / constraint / core / dynamics / ffi / graph / island /
it / math / memory / mock / runtime / scheduler / shape / solver），上述四个**目录不存在**。

**3. 因此今天不可能有可执行锚点的需求**

| 需求 | 约束对象 | 结论 |
|---|---|---|
| `GVPE-FR-006` | 多向量物理签名 —— 签名类型在 `gvpe-vector` | 无实现可测 |
| `GVPE-VEC-001` | 向量检索频率 1–30 Hz / 事件触发 | 无实现可测 |
| `GVPE-VEC-002` | 三类签名 type-level distinct | 无实现可测 |
| `GVPE-NFR-004` / `GVPE-LIC-001` | 图 / 向量数据库的许可证审查矩阵 | 依赖尚未选定，审查对象不存在 |

**这 5 条不是「还没写测试」，而是「被测对象还没出生」。** 把它们算进分母，会让任何百分比都失真；
把它们排除出分母，又会让「分母是多少」变成一个需要解释的口径。**两种做法都说明：现在设阈值是错的。**

**4. 本节明确不做的断言**

本节**不**逐条判定其余 15 条需求「今天是否已有可执行锚点」—— 那需要逐条读测试断言并判读
「这条测试是否真的验证了这条需求」，属下一批（补需求→测试锚点）的范围。
本节只断言一条**可机械验证的事实**：四个 crate 目录不存在。

**5. 对下一批范围的影响**

下一批（补需求→测试锚点）**不应**以「20 条全部锚定」为目标。合乎证据的做法是：
先对**约束对象已存在**的需求逐条判读现有测试是否真的验证了它，再决定是「加锚点」还是「补测试」。
任何一条需求的锚点，指向的必须是一条**可执行断言**，不是注释。

### 12.37 `req-coverage` 落地 + 更正一条已被证伪的 LNK1104 断言（2026-12-19）

**1. 落地内容**

§12.32 写明「把三层基线做成 `gvpe-trace` 只读子命令不在本节范围，属 1.3.5 的工具扩展」。
本节落地了那个扩展：新增模块 `tools/gvpe-trace/src/req_coverage.rs` 与只读子命令

```text
cargo run -p gvpe-trace -- req-coverage --repo <path>
```

与 `known-gaps` 同规格：**不产出 `Finding`、不改门禁判定、不改两份生成物**。
口径按 §12.35 第 3 条实现 —— 每层命中拆成**代码**与**注释**两桶，**只有代码桶计入分子**；
`.toml` 包元数据单独成桶、永不计入任何一层的分子。`gvpe-trace` lib 单测 40 → 50。

**2. 首次实测抓到本工具自己造的假覆盖（必须记）**

第一版跑出来「需求 → 实现 **3/20**」。逐条看代码桶明细，5 条命中**全部来自
`req_coverage.rs` 自己的单测夹具与文档示例**（`GVPE-FR-001` 等字符串；**首版文件**的行号是
524 / 561 / 569，本节定稿时文件已改动，行号已失效）——
抽单元测试必然要写形如需求 ID 的字符串，于是本工具把自己造成的命中算进了分子。
**这正是 §12.35 要防的假覆盖，而且是工具自己造出来的。**

两处修法：

1. **排除本工具自身的实现目录**（`EXCLUDED_PREFIXES = ["tools/gvpe-trace/src/"]`），
   理由写进模块文档；`tools/gvpe-trace/tests/` **不排除**（那里的集成测试是真实锚点）。
2. **内联 `#[cfg(test)]` 区域改判为测试层**（`cfg_test_flags`）：此前只看路径
   （`tests/` 目录或 `tests.rs` 文件名），会把 `src/*.rs` 里的内联测试模块算成「实现」。
   只认**顶格**的 `#[cfg(test)]`，且一旦进入持续到文件末尾；方向是**少报实现分子**，不会造假实现覆盖。

**3. 修正后的读数与 §12.32 的更正结论完全吻合**

| 层 | 命中 | 覆盖率 |
|---|---|---|
| 需求 → 设计 | 20 / 20 | 100% |
| 需求 → 实现 | **0 / 20** | 0% |
| 需求 → 测试 | **0 / 20** | 0% |

实现·注释桶恰好命中 `GVPE-FR-008` 与 `GVPE-GPH-003`（即 §12.32 记的那两处 `//!` 文档注释），
元数据桶同为这两条（`gvpe-ffi/cbindgen.toml` 与 `gvpe-graph/Cargo.toml`）。
**§12.32 的三层基线自此从「手工实测」变成一条命令可复现。**

**4. 更正：§12.34 第 8 节与提交 `3e2b9cc` 里那条「LNK1104 已钉死」的断言不成立**

`3e2b9cc` 的 commit message 与 §12.34 第 8 节写了「LNK1104 由此**钉死**为 `gvpe-target-149` 里的
stale 产物」。**本批实测证伪了这条**：

- 同一次会话里，`LNK1104` 在**全新的 `E:\Temp\gvpe-target-157`** 上再次出现
  （`gvpe_trace-3b1c0da19bced391.exe`），而该二进制此前在**同一目录**成功构建并运行过；
- **未改任何源码**重跑同一条命令，链接成功、测试全绿（`TEST_EXIT=0`）。

因此正确的表述是：**`LNK1104` 是间歇性环境故障**（输出 `.exe` 上的瞬时文件锁），
**换 target 目录不能预防，重试即可恢复**。已提交的原文按「追加不改写」保留，由本节更正。
可保留的结论只有一条：LNK1104 **不是**代码回归 —— 同一份源码重跑即绿。










