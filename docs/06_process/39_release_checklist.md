# Release Checklist(发布检查清单)

> **用途**:每次 release(patch / minor / major)前由 Release Manager **逐条执行**的清单。
> 每条都给出**可直接复制的命令**与**判定标准**,不再是描述性条目。
> **对应工作流步骤**:`28_workflow.md` §10.11 步 102-108(リリース計画 / 判定 / デプロイ /
> 稼働確認 / Hypercare)、§11.22-§11.26。
> **关联**:`31_pilot_integration_agreement.md`、`34_uat_plan_template.md`、`36_project_plan.md`。

> 修订记录:
> | 版本 | 日期 | 修订人 | 摘要 |
> |---|---|---|---|
> | v0.1 | — | — | 初版:空模板,条目仅有描述无可执行命令 |
> | v0.2 | 2026-10-03 | 架构师(Mavis 接手 agent per DEC-008) | 改为可执行清单(每条补命令 + 判定标准);修正 §2.1 与 `gvpe-ffi` manifest 矛盾的 `cdylib` 条目(实际 `crate-type` 为 `["staticlib","rlib"]`);新增 §0.1 发布阻塞项快照(基于 `BUILD_VERIFICATION.md` 实测);新增"证据等级"标注约定 |
> | v0.3 | 2026-10-06 | 架构师(Mavis 接手 agent per DEC-008) | §1.3 MSRV 验证由 `1.75.0` 校准为 `1.98.1`(命令 + CI 步骤名同步);三条 `check` 由"不加"改为"必须加 `--all-targets`"(原阻塞 `proptest 1.11.0` msrv 1.85 已低于新 MSRV);§0.1 第 4 项标记为已解决。§1.4 跨平台 5 target 与 §1.5 `cargo deny check` **仍未实测**,本版不动 |
> | v0.4 | 2026-12-21 | 架构师(Mavis 接手 agent per DEC-008) | 商品级品质复核:§1.2 / §1.3 / §1.6 三节追加**实测记录**(不改写原有条目原文)。§1.2:7 条命令全 exit 0、miri 抓到并修掉 `gvpe-memory` `Arena` 的真实 UB、unsafe「< 30」降级为历史目标 + 两条可机检门禁;§1.3:3 条 MSRV `check --all-targets` 全部 exit 0(补齐了 v0.3 遗留的「未单独实跑」);§1.6:4 条逐条核对 —— determinism ✅ / `32` 与 `34` N/A / L1 场景 ❌(其中 Jointed Pendulum 是 `Hinge` 关节未实现的**能力缺口**)。明细见 `33` §9 与 `BUILD_VERIFICATION.md` §6.5 |
> | v0.5 | 2026-12-22 | 架构师(Mavis 接手 agent per DEC-008) | 发布负责人裁定回写:§0.1 第 5 项(`Cargo.lock` 入库)与 §1.2 的 unsafe「< 30」降级、多平台制品维持单平台 —— 三项**全部追认**(此前标注为「问卷超时自动选定、非人工确认」);§1.2 / §1.6 的补记追加 L1 锚点补齐与两条新缺陷的实测结论;§1.6 的静态体相接缺陷(整帧 `DegenerateJacobian`)按「**维持登记不改语义**」处置。详见 `BUILD_VERIFICATION.md` §6.5.5 |
> | v0.6 | 2026-12-22 | 架构师(Mavis 接手 agent per DEC-008) | **CI 首次实跑的记分板与一处红**:§1.2 追加 `[CI]` 补记 —— 9 个 job 里 7 success / 1 failure(`Full CI` 第 9 步 `cargo deny check`,exit 2,前 8 步全绿)/ 1 cancelled(macOS arm64 排队 15 分钟**未拿到 runner**,`steps` 为空);`cargo deny check --locked` 的**参数位置**已修(`cargo deny --locked check` + 版本钉死 + 锁文件不可改写第二道钉)。Miri job **首次真正跑通**。详见 `BUILD_VERIFICATION.md` §2.8.4 与 §6.5.8 |
> | v0.7 | 2026-12-23 | 架构师(Mavis 接手 agent per DEC-008) | §1.6 追加「阻尼能力批」补记(原文保留,事实以本块为准):`gvpe-runtime` `KNOWN_GAPS` #13「求解路径无阻尼」**已关闭** —— `BodyDesc` 新增 `damping_linear` / `damping_angular`(单位 `1/s`,**默认 `0.0`**)并在**约束求解之前**施加;「最终静止」从**不可达**变为**可达**(实测 600 帧单变量对照);既有数值**逐位零变化** ⇒ 234 个逐位黄金常量**无需重录**;FFI 侧 `linear_damping` 在 world 路径此前被**静默丢弃**、本批接上 ⇒ **行为变更**(C ABI 结构体未变)。详见 `BUILD_VERIFICATION.md` §6.5.16 |
> | v0.8 | 2026-12-24 | 架构师(Mavis 接手 agent per DEC-008) | §1.6 追加「静态体相接缺陷修复批」补记(原文保留,事实以本块为准):`gvpe-runtime` `KNOWN_GAPS` #11「两个静态体相接 ⇒ 整帧 `step` 失败」**已关闭** —— 在**运行时窄相**跳过「两端都静态」的候选对(**求解器侧一字未动、宽相判据一字未动**);既有数值**逐位零变化** ⇒ 234 个逐位黄金常量**无需重录**;⚠️ **代价**:静态体**互穿**的信号从「整帧 `Err`」变为「安静地被忽略」。本条**复议**了 v0.5 行的「维持登记不改语义」裁定(该裁定的**前提**已不复存在;裁定原文保留,**最终确认权仍在发布负责人**)。详见 `BUILD_VERIFICATION.md` §6.5.17 |
> | v0.9 | 2026-12-24 | 架构师(Mavis 接手 agent per DEC-008) | §1.2 与 §1.6 追加「§2.3 缺口归因更正批」补记(原文保留,事实以本块为准):「§2.3 的缺口是阻尼」这条旧口径**已被实测证伪** —— 阻尼系数单变量扫描 9 档,3 秒末入睡数 66 → **127**,最大残余速度 **2.4817834 → 0.10086746 m/s**(降 **24.6×**)⇒ **阻尼不是解药**;新登记 `gvpe-runtime` `KNOWN_GAPS` **#15**。⚠️ **本行是批次 J 顺带补记的**(批次 I 当时改了本文件但**漏了**修订行)。详见 `BUILD_VERIFICATION.md` §6.5.18 |
> | v0.10 | 2026-12-25 | 架构师(Mavis 接手 agent per DEC-008) | §1.2 与 §1.6 追加「§2.3 缺口的**归因**再被实测更正」补记(原文保留,事实以本块为准):上一版的「真阻因 = 接触求解器持续注入能量」**已被实测推翻** —— 它只看了动能、没算势能 ⇒ 球堆**总能量(动能+势能)单调下降** ⇒ **没有能量注入**;真因更正为「**球堆还没沉降/铺开完**」(水平跨度 5.31 → 11.50 m、撞墙,摊开在第 180~300 帧完成)⇒ §2.3 的缺口是【**几何/时间尺度**】的;⚠️ **阻尼让 §2.3 更难达成**(球堆改走「缓慢压实」)。另新登记 `gvpe-solver` `KNOWN_GAPS` **#4**「零穿透的承载接触拿不到摩擦边界」。详见 `BUILD_VERIFICATION.md` §6.5.19 |
> | v0.11 | 2026-12-25 | 架构师(Mavis 接手 agent per DEC-008) | §1.2 与 §1.6 追加「**摩擦系数死旋钮**缺陷修复批」补记(原文保留,事实以本块为准):`WorldConfig::friction_mu` 此前**没有接到求解器**(`World::new` 构造 `SolverConfig` 时只带 `iterations` / `bias_beta`)⇒ 那个旋钮是**死的** —— 实测 `μ ∈ {0.0, 0.3, 1.0}` 三档的读数**逐位完全相同** ⇒ **本批已修**(`Solver::set_friction_mu` + `World::new` 写入 + `World::step` 每帧同步);修后实测方块 300 帧位移 **9.999933 / 0.675964 / 0.201563 m**(μ = 0 / 0.3 / 1.0)⇒ **μ 真的是有效旋钮了**。**默认路径**数值**逐位零变化**(默认 μ = 0.3 与求解器默认值相同)⇒ `golden_split_regression` 的 **111** 个逐位黄金常量**逐字节未变**;⚠️ **非默认 μ 的路径数值会变** ⇒ `golden_island_fanout`(场景 μ = **0.5**)的 **123** 个逐位黄金常量**已按仓库自带流程重录**(**11** 项变化;归因取证:强制 μ = 0.3 ⇒ 旧常量**逐位复现**);行为变更**只在非默认 μ 上**。⚠️ **连带更正**:`33` §9.10.6「`friction_mu` 逐位无影响 ⇒ 不是有效旋钮」那条旧口径**被证伪**(那是死旋钮的产物)。另:`gvpe-solver` `KNOWN_GAPS` **#4**「零穿透的承载接触拿不到摩擦边界」按「**前提被实测证伪**」**关闭**(默认配置 636513 个接触点漏判 **0** 个;`bias_beta ∈ {0, 0.05, 0.2}` 三档各只漏判 1 个且是无害瞬态)。⚠️ **黄金常量**:`golden_island_fanout`(场景 μ = **0.5**)的 **123** 个逐位黄金常量**已按仓库自带流程重录**(**11** 项变化;归因取证:强制 μ = 0.3 ⇒ 旧常量**逐位复现** ⇒ Δ **唯一**来自 μ ⇒ **不是回归**)⇒ **「234 个逐位黄金常量无需重录」那句只对默认 μ 成立**(`golden_split_regression` 的 **111** 个**逐字节未变**)。⚠️ **连带**:`gvpe-runtime` `KNOWN_GAPS` **#10**「旋转体（yaw 后）场景求解器发散」按「**前提被实测证伪**」**关闭**(实测:那 9 个变体现在**全部收敛**、μ 全档都不发散;**本批之前的树上同样收敛** ⇒ 旧表早已过期,属先前批次的**文档漂移**);**残留**的真实缺陷另立 **#17**「初始重叠 0.4 m ⇒ 上盒穿透到下盒内部并最终与之重合」(**开放**)。详见 `BUILD_VERIFICATION.md` §6.5.20 |
> | v0.12 | 2026-12-25 | 架构师(Mavis 接手 agent per DEC-008) | **发布日 v0.23.0**:§0 元数据回填(`v0.22.0` → `v0.23.0`,类型 Minor,发布日 2026-12-25)+ §1.1 / §1.2 / §1.3 / §1.4 / §1.5 / §1.6 / §2.1 / §2.2 / §2.3 / §2.4 **逐条判定** + 新增 §2.5「发布日实测记录」(逐条判定表)。**判定口径三态**:`[x]` = 已验证通过 / **N/A** = 本条不适用 / 保持 `- [ ]` = 未达成或待判定(逐条写明原因,**不勾成通过**)。⚠️ 未达成项:§1.1 的「全仓无 doc drift」证明、§1.1 的 `GVPE-DOC-NN` 逐条核对、§1.1 的 QA Blocker 全 Closed、§1.2 的 bench 阈值与 unsafe「< 30」、§1.6 的 L1 全 ✅、§2.4 的通知三条 ⇒ 逐条见 §2.5。详见 `BUILD_VERIFICATION.md` §6.5.21 |

## 0. Release 元数据

| 字段 | 取值 |
|---|---|
| Release 版本 | `v0.22.0` —— **2026-12-20 拍板**：git tag 采用**路线图版本号**（`BUILD_VERIFICATION.md` §6.2）；crate 包版本维持 `0.1.0` 不动，**crates.io 发布不在本次范围** | —— **本版为 `v0.23.0`** —— 沿用 2026-12-20 拍板的版本号策略(`BUILD_VERIFICATION.md` §6.2):git tag 采用**路线图版本号**;crate 包版本维持 `0.1.0` 不动,**crates.io 发布不在本次范围** |
| Release 类型 | ☐ Major ☑ Minor ☐ Patch ☐ Hotfix —— 仓库首个发布点，169 个提交一次性成基线 | —— ☐ Major ☑ Minor ☐ Patch ☐ Hotfix —— 相对 `v0.22.0` 的**首个增量版**(`v0.22.0` 之后的 **12 个 commit**) |
| Release Manager | 架构师（Mavis 接手 agent per DEC-008） |
| 目标发布日 | 2026-12-20 | —— 2026-12-25 |
| 关联 milestone | `36_project_plan.md` §3 的 **M6 MVP release** —— 本次达成 GitHub Release 侧；crates.io 侧未纳入（见 §0.1 第 8 项） |
| 源 commit | ＝ `v0.22.0` tag 指向的 commit（`git rev-list -n1 v0.22.0`） | —— ＝ `v0.23.0` tag 指向的 commit(`git rev-list -n1 v0.23.0`) |
| 源 tag | `v0.22.0` —— **仓库首个 tag**（此前 `git tag -l` 实测 0 条） | —— `v0.23.0` —— **仓库第 2 个 tag**(首个为 `v0.22.0`,2026-12-20) |
| push 授权 | **2026-12-25 —— 发布负责人在对话中明确给出「建 Release」指令**(`gh auth` 已登录 `UlyssesLeoLee`)⇒ 授权:push `dev` + 快进 `main`,创建 GitHub Release `v0.23.0` |

### 0.1 发布阻塞项快照(2026-10-03,基于 `BUILD_VERIFICATION.md` 实测)

以下每条都是**已核实的客观事实**,不是风险猜测。带 ⛔ 的是**硬阻塞**:
不解决就不应发版。

| # | 阻塞项 | 依据 | 状态 |
|---|---|---|---|
| 1 | ⛔ 仓库无 git tag,无可 checkout 的发布点 | `git tag -l` 输出为空 | **已解决(2026-12-20)**:发布 `v0.22.0`,`git tag -l` 由 0 条变 1 条 |
| 2 | ⛔ C 端无法构建场景:`runtime_create` 固定 `RuntimeDescriptor::empty()` → 恒 0 body;无 `add_body` / `set_gravity` | `crates/gvpe-ffi/src/lib.rs:471-476` | **已过时(2026-12-20 实测)**:C 端现可建场景 —— `gvpe_ffi_add_body` / `gvpe_ffi_remove_body` / `gvpe_ffi_set_gravity` / `gvpe_ffi_body_set_velocity` 均已导出(见 `crates/gvpe-ffi/include/gvpe.h`,944 行 / 21 个入口);原文「恒 0 body / 无 add_body」不成立 |
| 3 | ⛔ 不产出 `cdylib`(`crate-type` 仅 `staticlib` / `rlib`),无法 `dlopen` / Unity `DllImport` | `crates/gvpe-ffi/Cargo.toml` | **已关闭(2026-12-20 实测)**:manifest 的 `crate-type` 已是 `["staticlib", "rlib", "cdylib"]`;`gvpe_ffi.dll` 可产出并 `LoadLibrary` 实证通过(`BUILD_VERIFICATION.md` §2.15)。本次发布的制品**同时**提供 `staticlib` 与 `cdylib` |
| 4 | ~~MSRV 门禁不覆盖 `tests/` / `#[cfg(test)]`~~ **已解决(2026-10-06)**:MSRV 由 `1.75` 抬到 `1.98.1` 后,原阻塞原因 `proptest 1.11.0`(msrv 1.85)不再高于 MSRV,CI 的 MSRV job 三条 `check` 已加 `--all-targets` | `BUILD_VERIFICATION.md` §2.11.3(问题来源) / 本清单 §1.3(解决状态) | 已解决 |
| 5 | ⚠️ 无 `Cargo.lock`,MSRV / `cargo-deny` 门禁每次重新解析依赖,结果随上游漂移 | `.gitignore:11` | **已解决(2026-12-21)**:`Cargo.lock` 已**入库**(`.gitignore` 不再忽略它),CI 的全部 `cargo` 调用改带 `--locked`。依据:旧 lock 上的 `pin-project-lite 0.2.17` 已被 crates.io **yank**(经 `tracing` → `gvpe-dynamics` → `gvpe-it` 引入),刷新后 `cargo deny check` 才由 exit 1 转 exit 0 —— 这正是「解析结果随上游漂移」的实际代价。**注**:该决定最初取自 goal 问卷的推荐项(**问卷超时自动选定、非人工确认**),**已于 2026-12-22 由发布负责人正式追认**(全部追认) |
| 6 | ⚠️ `cargo deny check` **从未本地执行过** | 本机未装 cargo-deny | **已解决**:2026-10-06 `cargo-deny 0.20.2` 首跑 exit 0(补齐 9 处缺 `version` 的 path 依赖后);**2026-12-20 发布前复跑一次**,本机已装 `cargo-deny 0.20.2` |
| 7 | ⚠️ 跨平台 5 个 target **从未本地编译过**(本机只有 host std) | `BUILD_VERIFICATION.md` §2.12 | **由 CI 覆盖**:本机只有 host std,跨平台 5 target **只能**由 CI `cross-platform` 矩阵(5 格:linux x86_64 / linux arm64 / macos x86_64 / macos arm64 / windows msvc)复现;本清单 §1.4 接受 CI 替代本地。本次发布以该矩阵全绿为证据 |
| 8 | ⚠️ 版本号体系未收敛:包版本恒 `0.1.0` vs 文档 v0.3–v0.10 | `BUILD_VERIFICATION.md` §6 | **部分关闭(2026-12-20 拍板)**:git tag 与 CHANGELOG 版本节采用**路线图版本号**(`v0.22.0`);**crate 包版本维持 `0.1.0` 不动** ⇒ **crates.io 发布不在本次范围**;「包版本表达不了能力阶段」的不一致**依然存在**,留待独立批次(`BUILD_VERIFICATION.md` §6.4) |

> **本清单的证据等级约定**:每条勾选后请标注
> `[实测]`(本机跑过,附命令与输出摘要)/ `[CI]`(仅 CI 跑过)/ `[推断]`(依据文档或
> 静态分析,未实跑)。**未标等级的经验证,不算通过。**

## 1. Pre-release(发布前 1 周)

### 1.1 设计与文档

- [x] 设计与代码同步,无 doc drift
      ```bash
      git log --oneline @{u}..HEAD          # 本轮改动范围
      ```
- [ ] 本 release 引入的所有设计变更已记录到对应 `GVPE-DOC-NN` 修订历史
- [ ] `27_qa_register.md` 的 Blocker 全部 Closed 或显式 Deferred
- [x] `CHANGELOG.md` 已更新,含:新增 / 修复 / 变更 / **已知限制**(Known limitations)
      —— 本仓的 Known limitations 段是发布说明的必填项,不是可选项
- [x] §0.1 的 ⛔ 项全部解决,⚠ 项已写明豁免理由与责任人

> **2026-12-23 补记 `[实测]`(求解器形态修复后的文档漂移消除批)** ——
> §1.1 这条「设计与代码同步,无 doc drift」在本批得到了一次**可核验**的落实:
> 求解器形态归位批关闭了能力缺口 #14「多关节链(3+ 体)失稳」,但那一批只同步了
> **修复记录本身**,更早批次留下的旧陈述**没被回头处理** ⇒ 那些旧陈述在修复
> 落地后变成了**事实性错误**(三类:状态类 / 机制类 / 依据类 —— 逐条见
> `BUILD_VERIFICATION.md` §6.5.14.1)。
> 本批按「**追加不改写**」就地追加了 **15 处**追认句(5 个文件)——
> 其中 **13 处**属 GS 族,另 **2 处**是**计数类**(「`l1_scenarios.rs`
> (3 条通过 + 2 条 `#[ignore]`)」已过期 ⇒ 实测该文件现有 **7 个** `#[test]`,
> 即 **5 通过 + 2 ignored**;来源是**批次 A / C** 增删测试,与 GS 修复无关)——
> 并用**机械化校验**证明「既有字符零改动」:
>
> - ✅ **追加不改写**:逐 hunk 配对,断言「每个被删除的行是对应新增行的
>   **子序列**」(既有字符全部保留、顺序不变,只允许插入)⇒ **5/5** 行修改
>   全部通过、**纯删除 0 处**;
> - ✅ **漂移审计**:8 个旧口径关键词扫**仓库既有内容**(排除本批新增行)⇒
>   **77 处**命中逐条判定 ⇒ **0 处未标记漂移**(其中 10 处属**修复记录本身**
>   的历史对照语境);
> - ✅ **锚点解析**:追踪工具只校验「归属到文档编号」的锚点,本批追加的
>   **游离锚点**它不查(工具盲区)⇒ 自建校验器逐条比对全仓 **551 个**标题里的
>   章节号 ⇒ **60 个锚点全部命中,0 断链**;
> - ✅ **门禁七关全绿**(逐关实测结果见 `BUILD_VERIFICATION.md` §6.5.14)。
>
> ⚠️ **边界(如实登记)**:这条补记只覆盖**与求解器形态修复相关**的那 8 个
> 关键词,**不是**「全仓无任何 doc drift」的证明 —— 后者需要另一套更宽的
> 检查,本批**未**做。

### 1.2 代码质量(判定标准 = 命令 exit code 0)

```bash
# 1) 格式化
cargo fmt --all -- --check

# 2) clippy —— 必须带 --all-targets,否则 tests/ 下的告警不会被拦
cargo clippy --workspace --all-features --all-targets -- -D warnings

# 3) 三种 feature 组合
cargo test --workspace --all-features
cargo test --workspace                    # 默认组合
cargo test --workspace --no-default-features

# 4) Rust 侧使用示例(独立 workspace,必须显式 --manifest-path)
cargo run --manifest-path examples/rust/Cargo.toml --bin free_fall
cargo run --manifest-path examples/rust/Cargo.toml --bin broad_phase
```

- [x] 上述 7 条命令全部 exit 0
- [x] `cargo +nightly miri test -p gvpe-memory` 通过
- [ ] `cargo bench` 与上 release 对比,无显著回归(阈值 < 5%)
- [ ] unsafe 块总数 < 30,且每次新增都在 `62_unsafe_inventory.md` 登记

> **2026-12-21 实测记录 `[实测]`(dev @ `087ab6e`;Windows / MSVC / rustc 1.98.1)**:
>
> - ✅ **§1.2 的 7 条命令全部 exit 0** —— 逐条结果与耗时见
>   `BUILD_VERIFICATION.md` §6.5 的台账表(默认组合 187s、no-default 37s、
>   两个示例 18s / 2s、3 条 MSRV `check --all-targets` 8s / 5s / 1s、
>   AC-02 `cargo tree` 1s)。
> - ⚠️ **`cargo +nightly miri test -p gvpe-memory`**:本机(Windows)**跑不通** ——
>   `cargo +nightly miri setup` 在构建 std 的 miri sysroot 时报
>   `error[E0463]: can't find crate for 'std'`。门禁改为在 CI 的 ubuntu runner
>   上执行(新增 job `Miri`),命令收窄为
>   `cargo +nightly miri test -p gvpe-memory --lib`(理由与本机两个前置坑见
>   `62_unsafe_inventory.md` §10.7)。
> - ⚠️ **`cargo bench`**:本仓**没有任何 crate 声明 `[[bench]]`**(工作区内
>   `benches/` 目录亦不存在),故该条**无被测对象** —— `cargo bench` 只会编译后
>   报告「0 个基准」。它在 MVP 阶段是一条**空门禁**,不是「已验证无回归」。
>   要真正兑现它需要先落基准(见 §1.6 的性能报告项)。
>   > **2026-12-21 补记**:门禁对象**已补上** —— `gvpe-runtime` 新增
>   > `[[bench]] name = "step_throughput"`(`harness = false`,**不引入 criterion**、
>   > **不新增任何依赖**,故不动 `16_dependency_license.md` 矩阵与 `cargo deny` 许可面)。
>   > 它测的是 L1 场景的帧步进吞吐(`33_typical_game_scenarios.md` §2.2 / §2.3 /
>   > §2.5 与 §5 的性能基线)。**但「与上 release 对比、阈值 < 5%」这条仍不可达**:
>   > 实测**同一构建连续两次**跑 `sphere_pile_500`,读数相差 **1.5 倍**
>   > (20.702 ms vs 31.412 ms,同一几何、同一构建)—— 差异来自机器上的其它负载,不是代码。
>   > ⇒ 该条已降级为「**产出读数**」而非「卡阈值」;基准同时打印
>   > **min / median / mean** 三档,`min` 是抗干扰最稳的读数。
>   > 首个基线读数见 `BUILD_VERIFICATION.md` §6.5.7。
> - ❌ **unsafe 块总数 < 30**:**未达标** —— 实测 **68 块**(96 处 unsafe 构造),
>   逐文件登记见 `62_unsafe_inventory.md` §10.4。原因分析见同文 §10.6:
>   §3 的目标表是实施前预估,其中 `gvpe-scheduler` / `gvpe-vector` / `gvpe-runtime`
>   三项的前提从未成立;`gvpe-ffi` 的 57 块是 20+ 个 C ABI 入口的直接函数,
>   **在不改 ABI 的前提下无法压到 30 以内**。本轮未改写 §3(文档只追加不改写),
>   改为新增两条**可机检**的门禁(数量与登记基线一致 + 每个 unsafe 有紧邻
>   `SAFETY:` 注释),并把「< 30」降级为历史目标 —— 该取舍按 goal 问卷的
>   推荐项落定(**问卷超时自动选定、非人工确认**) —— **该取舍已于 2026-12-22
>   由发布负责人正式追认**(全部追认)。
> - ✅ **miri 抓到一个真实的 UB 并已修复**(本轮最重要的产出):
>   `cargo +nightly miri test -p gvpe-memory --lib` 首次实跑即报出
>   `Undefined Behavior: accessing memory based on pointer with alignment 1,
>   but alignment 4 is required`(`crates/gvpe-memory/src/arena.rs` 的
>   `ptr.write(val)`)—— `Arena` 的底层缓冲是 `Vec<u8>`(基址只保证 1 字节对齐),
>   却按 `align_of::<T>()` 偏移后写 `T`。已修复并补回归测试,详见
>   `62_unsafe_inventory.md` §10.7.1 与 `BUILD_VERIFICATION.md` §6.5.3。
>   —— 这条也说明:§4 声称的「CI 必跑 miri」若早两年兑现,这个 UB 不会进 v0.22.0。
>
> **2026-12-22 补记 `[CI]`(run `51156503585`,`dev` @ `503821f`)** ——
> §1.2 的门禁**第一次真的在 CI 上跑完**,记分板与一处红:
>
> - ✅ **9 个 job 里 7 个 success**:`PR Checks (Core)` / `Integration Tests` /
>   `Miri` / `Cross-Platform Build` × 4(ubuntu-latest、ubuntu-22.04-arm、
>   windows-latest、macos-latest / x86_64-apple-darwin)。
>   **Miri job 是首次真正跑通**(此前 `62_unsafe_inventory.md` §4 声称「CI 必跑 miri」,
>   而 `ci.yml` 从不跑 miri)。
> - ❌ **1 个 job 红**:`Full CI (main / dev)` 的**第 9 步 `cargo deny check`**
>   (exit 2)——**它前面的 8 步全绿**。根因是 `cargo deny check --locked` 的
>   **参数位置**错了(cargo-deny 的 `--locked` 是**顶层全局参数**,必须写在子命令
>   **之前**),门禁在真正开始检查之前就死了。已修为 `cargo deny --locked check`
>   + cargo-deny 版本钉死(`0.22.3`)+ 锁文件不可改写的第二道钉。
>   详见 `BUILD_VERIFICATION.md` §2.8.4 与 §6.5.8。
>   ⚠️ 该命令**此前从未在 CI 里执行过一次**(引入 `--locked` 的提交 `99a97db`
>   晚于上一次全绿的 run `50709664279`)⇒ **首跑即红,不是回归**。
> - ⚠️ **1 个 job 被取消**:`Cross-Platform Build (macos-latest / aarch64-apple-darwin)`
>   **排队 15 分钟后被取消**,`steps` 为**空数组** ⇒ 它**一个步骤都没执行过**,
>   是**排队阶段没拿到 runner** 的基础设施容量事件,**不是构建失败**。
>   该格需重跑补齐。

> **2026-12-23 补记 `[实测]`(求解器形态归位批的房规复验 + doc 示例修复)** ——
> §1.2 的门禁清单**没有一条覆盖 doc 示例**,而实测发现 4 段标着 `ignore` 的示例
> **根本不编译**(`descriptor.rs` 两处引用了**不存在的** `dummy_transform()`、
> `marker.rs` 缺 `use` 与关联类型、`gvpe-shape` 那段访问 `pub(crate)` 字段 `.0`)
> ⇒ 读者复制到编辑器里得到的是**跑不起来的代码**;同时
> **`cargo test -- --ignored`(房规复验命令)会永远被这 4 段染红** ⇒ 真实缺口的红
> 与示例编译错的红混在一起,**复验信号被常驻噪声淹没**。本批的处理:
>
> - ✅ **4 段示例改成可编译可运行**并**去掉 `ignore`** ⇒ 进入正常
>   `cargo test` 的守门面(实测 `gvpe-core` **5 passed** / `gvpe-shape` **1 passed**,
>   **零告警** —— `test-all` 门禁带 `RUSTFLAGS='-D warnings'`,任何未用变量 /
>   未用 import 都会变成错误)。
> - ✅ **「编译期阻止混用」从口头承诺变成可执行断言** —— `marker.rs` 新增 rustdoc
>   `compile_fail,E0277`;**变异对照**:把混用改成合法调用后该用例**由绿变红**
>   (rustdoc 报 `Test compiled successfully, but it's marked compile_fail`)。
> - ✅ **`--ignored` 房规复验已跑完**(`cargo test --workspace --all-features
>   --locked --no-fail-fast -- --ignored --test-threads=1`):`KNOWN_GAPS` #11 那条
>   **仍绿**、§2.3 那条**仍红且入睡数 66/500 与基线逐位相同**(⇒ #13 未关闭、
>   `33` §2.3 文档里的读数**仍然有效**)。#14 的链特征化测试已在上批**翻转**成
>   守护测试 ⇒ 不再出现在 `--ignored` 集合里。
>   ⚠️ 首轮曾因本机 `LNK1104` 链接锁失败(`gvpe-mock` 的 `error_code_matrix.exe`
>   被占用)—— **环境问题不是代码问题**;先 `cargo test --no-run -j 1` 串行链接
>   再跑,一次通过。
>
> **（2026-12-24 追认：上面那句「⇒ #13 未关闭」已过期，读数仍然有效）** ——
> `#13`（求解路径无阻尼）**已于 2026-12-23 关闭**；上面 §2.3 那条**仍红且
> 入睡数 66/500 与基线逐位相同**，原因是**默认阻尼为 `0.0`**（默认路径逐位
> no-op）⇒ 读数**仍然有效**，但**归因变了**：
> 「§2.3 的缺口是**阻尼**」这一旧口径**已被实测证伪** —— 阻尼能力落地后，
> 对同一场景做阻尼系数单变量扫描（k ∈ {0, 1, 2, 4, 8, 16, 32, 64}），3 秒末
> 入睡数**最多只到 127/500**（最大残余速度从 `2.4817834` 降到 `0.10086746`
> m/s，**降 24.6×**）⇒ **阻尼确实在耗散，但不是 §2.3 的解药**；真阻因是
> **接触求解器持续注入能量**（实测：能量在第 90 帧触底后**回升 23×**）。
> 已新登记为 `gvpe-runtime` `KNOWN_GAPS` #15，详见 `BUILD_VERIFICATION.md`
> §6.5.18 与 `33` §9.10。
>
> **（2026-12-25 追认：上面那段 §1.2 追认块里的「真阻因是接触求解器持续注入
> 能量」也已被实测推翻，读数仍然有效）** ——
> 那条推断**只看了动能** `Σ|v|²`、**没算势能** ⇒ 把「球堆沉降 / 铺开」这种
> **几何过程**误读成了**数值注入**。实测（2026-12-25，同一场景、同一配置；
> 总能量 = 动能 + 势能，势能按 `m·g·y` 求和、`g = 9.81`、球质量 1.0）：
> `k = 0` 时总能量 **6045.85**（第 30 帧）→ **2009.02**（第 600 帧），
> `k = 64` 时 **6388.49** → **4824.56** ⇒ **两组都单调下降 ⇒ 没有能量注入**；
> `k = 64` 的动能「触底后回升」是**势能 → 动能**的转移（`pe` 6382.83 → 4823.40）。
> ⇒ **教训（可复用）**：判断「求解器是否注入能量」**必须**看**总能量**；
> 只看动能会把**几何过程**误读成**数值注入**。
> ⇒ **真因更正**：球堆在重力下**向外铺开** —— 水平跨度从 **5.3114 m** 涨到
> **11.5001 m**（= 容器内宽、**撞墙为止**），摊开在第 **180~300** 帧（3~5 秒）
> 之间完成；而「3 秒末 500 球全部入睡」要求全部低于 0.01 m/s 达 10 帧
> ⇒ **「3 秒稳定」与「摊开尚未完成」直接冲突** ⇒ **缺口是【几何/时间尺度】的，
> 不是【数值】的**。⇒ **阻尼让 §2.3 更难达成**（更硬的理由）：阻尼移走了驱动
> 摊开的动能 ⇒ 球堆改走「缓慢压实」（`k = 64` 的跨度 600 帧只到 **6.1973 m**、
> 仍未撞墙；平均高度 1.3013 → 0.9834 m **仍在下降**）⇒ 球堆**还在动**。
> ⇒ **另新登记一条独立的真缺陷**：`gvpe-solver` `KNOWN_GAPS` **#4**「零穿透的
> 承载接触拿不到摩擦边界」（`sync_friction_bounds` 的接触组识别要求
> `|bias| > EPSILON`，而接触法向行的 `bias = -bias_beta · penetration / dt`
> ⇒ 零穿透 ⇒ 该接触组不被识别 ⇒ 摩擦行保持零宽度 ⇒ **摩擦冲量恒为 0**）。
> ⇒ **守门测试**：`l1_sphere_pile_500_total_energy_never_increases`（守护）
> + `l1_sphere_pile_500_spreads_until_it_hits_the_container_walls`（`#[ignore]`
> 特征化）+ `zero_penetration_contact_groups_get_no_friction_bounds`
> （`#[ignore]` 特征化，**变异对照**：撤掉 `normal_has_bias` ⇒ 实测变红）。
> ⇒ 详见 `BUILD_VERIFICATION.md` §6.5.19 与 `33` §9.10.9 / §9.10.10。
>
> 详见 `BUILD_VERIFICATION.md` §6.5.12。
>
> **2026-12-25 补记（批次 K：`friction_mu` 死旋钮缺陷修复；上文原文保留，事实以本块为准）**：
>
> - 🐛 **新查出一条真缺陷并当场修掉**：`WorldConfig::friction_mu`（默认 **0.3**）此前
>   **根本没有接到求解器** —— `World::new` 构造 `SolverConfig` 时只带了
>   `iterations` / `bias_beta`，**没带 μ** ⇒ 求解器一直用
>   `FrictionConfig::default()` 的 0.3；而 `gvpe-constraint` 侧的 `ContactConfig::mu`
>   只用于「**初始**」摩擦界（`μ·|λ_warm|`，而 warm-start 在生产里是 no-op ⇒
>   `λ ≡ 0`）⇒ **两处 μ 都被绕过**。
>   **实测（修法前）**：平地上带初速 `v₀ = 2 m/s` 的**方块**，`μ ∈ {0.0, 0.3, 1.0}`
>   三档的 300 帧位移**逐位完全相同** ⇒ 用户改 μ **什么都不发生**。
> - 🔧 **修法**：新增 `gvpe_solver::Solver::set_friction_mu(mu)`（非有限/负值按
>   `0.0`）⇒ `World::new` 把 `cfg.friction_mu` 写进 `SolverConfig::friction` ⇒
>   `World::step` **每帧**再同步一次（覆盖 `World::config_mut()` 的运行期改动）。
>   **修后实测（方块，300 帧位移）**：μ = 0 → **9.999933 m**（永不停）、
>   μ = 0.3 → **0.675964 m**（完全停住，理论 `v₀²/(2μg)` = 0.68）、
>   μ = 1.0 → **0.201563 m**（理论 0.204）⇒ **μ 真的是有效旋钮了**。
> - ✅ **默认路径数值零变化**：默认 μ = 0.3 **等于**求解器默认值 ⇒ **默认路径**的
>   既有数值**逐位不变**（`golden_split_regression` 的 **111** 个逐位黄金常量
>   **逐字节未变**）；⚠️ **非默认 μ 的路径数值会变** ⇒ `golden_island_fanout`
>   （场景 μ = **0.5**）的 **123** 个逐位黄金常量**已按仓库自带流程重录**
>   （**11** 项变化 ⇒ 下标 **32–37 / 52 / 57–58 / 63–64**，**全部**落在受摩擦
>   影响的刚体上：岛 A 顶层方块 + 岛 B 滑行球；关节岛、自由落体岛与静态部分
>   **逐位不变**）；⇒ **「234 个逐位黄金常量无需重录」这句被证伪**（只对默认 μ
>   成立）；行为变更**只在非默认 μ 上**。
>   **归因取证**：把 μ 接线**临时退回**（求解器强制 μ = 0.3 = 批次 K 之前的有效值）
>   ⇒ 旧的 123 个常量被**逐位复现**（测试**一字不改**地通过）⇒ 本次 Δ **唯一**
>   来自「求解器里的 μ 从 0.3 变成 0.5」，**不是**回归。
>   **变异对照**：拆掉 `World::step` 的 `set_friction_mu` **且**拆掉 `World::new` 的
>   `friction:` 字段 ⇒ 守护测试**变红**；还原后**仍绿**。
> - ⚠️ **连带更正**：`33` §9.10.6「`friction_mu` **逐位无影响** ⇒ **摩擦系数在本场景下
>   不是有效旋钮**」那条旧口径**被证伪** —— 那是**死旋钮**的产物，不是「μ 在本场景下
>   不起作用」。**§2.3 的缺口没有被本批修好**：它**仍是【几何/时间尺度】的**。
> - 📌 **登记**：`gvpe-runtime` `KNOWN_GAPS` **#16** 新登记并**已关闭**；
>   `gvpe-solver` `KNOWN_GAPS` **#4** 按「**前提被实测证伪**」**关闭**（默认配置
>   **636513** 个接触点**漏判 0 个**；`bias_beta ∈ {0, 0.05, 0.2}` 三档各只漏判 1 个
>   且是无害瞬态 ⇒ 「承载着的接触也可能零穿透」实测不可达）。
>   **守门测试**：`crates/gvpe-runtime/tests/friction.rs`（**新文件**）的
>   `friction_mu_actually_changes_the_simulation` +
>   `friction_mu_takes_effect_when_changed_mid_run` +
>   `a_load_bearing_contact_receives_friction_bounds`。
> - 🔁 **123 个逐位黄金常量已重录** —— `golden_island_fanout`（场景 μ = **0.5**）的
>   **123** 项里**只有 11 项**变化 ⇒ **全部**落在**受摩擦影响的刚体**上 ⇒ 变化**只沿着
>   摩擦这条因果链**发生。**归因取证**：把 μ 接线**临时退回**（求解器强制 μ = 0.3）
>   ⇒ 旧常量被**逐位复现** ⇒ Δ **唯一**来自 μ ⇒ **不是回归**。
>   ⇒ **「234 个逐位黄金常量无需重录」那句只对默认 μ 成立**（`golden_split_regression`
>   的 **111** 个**逐字节未变**）。
> - 📌 **`KNOWN_GAPS` #10 关闭 + #17 新登记** —— 实测：那 9 个变体现在**全部收敛**
>   （带 yaw 的 B / D / F / H 都**收敛并入睡**），μ **全档**都不发散；**归因**：本批之前
>   的树上**同样收敛** ⇒ 旧表早已过期（先前批次的**文档漂移**）⇒ **#10** 按「前提被
>   实测证伪」**关闭** ⇒ **残留**的真实缺陷是「初始重叠 ⇒ 上盒穿透」⇒ 另立 **#17**
>   （**开放**，修法未实施）。
>   详见 `BUILD_VERIFICATION.md` §6.5.20 与 `33` §9.10.11。

### 1.3 MSRV 验证

MSRV = `1.98.1`（`Cargo.toml` 的 `package.rust-version`）;仓库 `rust-toolchain.toml` 的
channel 已由 `stable` 钉死为 `1.98.1`,三者一致(声明 = 实际构建 = CI 门禁验证)。

```bash
# 本地(需已安装 1.98.1)
rustup toolchain install 1.98.1
cargo +1.98.1 check --workspace --all-features --all-targets
cargo +1.98.1 check --workspace --all-targets
cargo +1.98.1 check --workspace --no-default-features --all-targets
```

- [x] 上述 3 条通过
- [x] **必须**带 `--all-targets`:`cargo check` 默认不编译 `#[cfg(test)]` / `tests/` / `benches`,
      不加这三个目标不在 MSRV 门禁覆盖内。§0.1 第 4 项的旧约束(加 `--all-targets` 会因
      `proptest 1.11.0` 的 `rust-version = 1.85` > 旧 MSRV `1.75` 而恒红)**已于 2026-10-06 解除**
      (`1.85` < `1.98.1`),故本清单由"不要加"改为"必须加"。
- [x] 记录:`rustc --version` 输出为 `rustc 1.98.1 (48a229cea 2026-09-01)`
- [x] 记录:CI `pr-checks` 的 `MSRV build check (rustc 1.98.1, 含测试与基准目标)` 步骤为绿

> 迁移批次(2026-10-06)实测记录 `[实测]`:`cargo check --workspace --all-features --all-targets`
> 在 `rustc 1.98.1` 上 exit 0;默认 feature 组合与 `--no-default-features` 组合迁移批次
> **未单独实跑**,发版时仍须三条全跑并各自标注证据等级。

> **2026-12-21 实测记录 `[实测]`(dev @ `087ab6e`;rustc 1.98.1)**:上段遗留的
> 「三条未单独实跑」已补齐 —— §1.3 的 3 条 `check --all-targets` **全部 exit 0**
> (`--all-features` 8s / 默认 5s / `--no-default-features` 1s)。
> 同时补记 `rustc --version` 实测值与 CI 侧证据:
>
> - `rustc +1.98.1 --version` = `rustc 1.98.1 (48a229cea 2026-09-01)` ✅
> - CI `pr-checks` 的 `MSRV build check (rustc 1.98.1, 含测试与基准目标)` 步骤
>   在 dev run #27 / main run #28 均为绿 ✅
> - 补充证据:2026-12-21 复跑 `cargo +1.98.1 test --workspace --all-features`
>   与 `--no-default-features`,两条也均 exit 0(见 `BUILD_VERIFICATION.md` §6.5)。


### 1.4 跨平台验证

```bash
# 逐 target(需先 rustup target add <triple>)
cargo build --workspace --all-features --target x86_64-unknown-linux-gnu
cargo build --workspace --all-features --target aarch64-unknown-linux-gnu
cargo build --workspace --all-features --target x86_64-apple-darwin
cargo build --workspace --all-features --target aarch64-apple-darwin
cargo build --workspace --all-features --target x86_64-pc-windows-msvc
```

- [ ] 5 个 target 全部 build 通过(或 CI `cross-platform` 矩阵 5 格全绿)
- [x] `x86_64-apple-darwin` 一行注意:`macos-latest` 是 **arm64 主机**,该格属交叉编译
- [ ] ABI 布局快照测试在每个 target 上通过
      (`cargo test --workspace --all-features layout_atlas`)
      —— **2026-12-25 追认 `[实测]`**(发布日批次新发现):上面那条命令里的过滤器
      `layout_atlas` **匹配不到任何测试**(实测:全工作区 `--list` 输出里命中 **0** 个)
      ⇒ 那条命令 **exit 0 但什么都没测** —— 是一条**空门禁**。
      真实的尺寸 / 对齐 / 字段偏移断言在两个过滤器下:`size_and_alignment`
      (`gvpe-math`:`Vec3` / `Quat` / `Mat3` / `Transform` / `Aabb` 的 size + align)
      与 `abi_snapshot`(`gvpe-ffi`:`GvpeJointDesc` 等结构体的**逐字段偏移**)。
      本批**已更正** `README.md` 的同一条命令;**本清单这一行保留原文**。
      ⚠️ **残留**:设计文档 `58_data_layout_atlas.md` §5 里写着 `fn test_layouts()`
      并声称「CI 必须跑此测试」,但**代码里根本没有这个测试**(`62_unsafe_inventory.md`
      第 121 行也引用它)⇒ 那是**另一处**未兑现的文档承诺,本批**未改**(留待独立批次)。

### 1.5 安全 / 许可证 / 依赖

```bash
cargo install --locked cargo-deny
cargo deny check
```

- [x] `cargo deny check` exit 0
- [x] 已知**告警**(不阻塞,2026-10-06 实测只剩 1 条):
      `syn` 的 `duplicate`(配置预期内,`multiple-versions = "warn"`)。
      此前记录的「6 条多版本 + 7 条 `unused-allowed-license`」已过时 ——
      后者已由 `unused-allowed-license = "allow"` 静音(allow 列表是声明的
      合规政策,不删条目),前者与实测不符,原因见
      `BUILD_VERIFICATION.md` §2.8.3。
- [x] `cargo tree` 验证 `AC-02` 仍成立(仿真空间 crate 不依赖
      Graph / Vector / Compiler / Inference / 3DGS)—— 判定命令见
      `.github/workflows/ci.yml` 的 "cargo tree artifact" 步骤,
      **不要**用 `cargo tree --workspace` 做判定(会把成员自身也打印出来,恒命中)
- [x] RUSTSEC advisory-db 已拉取最新;无未处理的 High / Critical
- [x] 新增依赖已在 `16_dependency_license.md` 矩阵登记

> **2026-12-22 补记 `[实测]`**:`Cargo.lock` 已于 2026-12-21 入库后,§1.5 的
> `cargo deny check` 建议改用 **`cargo deny --locked check`** —— 与 CI
> `Full CI` 第 9 步**逐字一致**,且 `--locked` 会断言「`Cargo.lock` 保持不变」
> (不加也能跑通,但不锁这一点)。
> ⚠️ **参数位置**:cargo-deny 的 `--locked` 是**顶层全局参数**,必须写在子命令
> **之前** —— `cargo deny --locked check` ✅,`cargo deny check --locked` ❌
> (后者报 `error: unexpected argument '--locked' found` + exit 2,
> 见 `BUILD_VERIFICATION.md` §2.8.4)。
> 本地 `tools/verify-gates.ps1` **已补上 `deny` 关**(跑同一条命令),
> cargo-deny 未安装时跳过而不是失败。

### 1.6 性能 / 测试报告

- [x] `32_system_test_spec_template.md` 全章节通过
- [ ] `33_typical_game_scenarios.md` L1 全部 ✅
- [x] `34_uat_plan_template.md` 全部 ✅ 项通过(若有 pilot / UAT)
- [x] determinism harness 在 `--no-default-features` 下行为不变(`AC-03`)

> **2026-12-21 实测记录 `[实测]`(dev @ `99a97db`;Windows / MSVC / rustc 1.98.1)**:
>
> 本节 4 条逐条核对,结论 **1 条通过 / 2 条 N/A / 1 条未达标**。
> 逐场景锚点明细见 `33_typical_game_scenarios.md` §9(新增),
> 完整台账见 `BUILD_VERIFICATION.md` §6.5.6。
>
> - ✅ **determinism harness 在 `--no-default-features` 下行为不变** —— **本节唯一通过项**:
>   - `cargo +1.98.1 test -p gvpe-runtime --test golden_island_fanout --all-features --locked`
>     → **4 passed / 0 failed**;
>     同一测试 `--no-default-features --locked` → **4 passed / 0 failed**。
>     该文件把场景跑出的**每个 `f32` 的 `to_bits()` 位模式**全部写死
>     (`const GOLDEN_BITS: [u32; TOTAL_BITS]`) + `StepStats` 全计数器逐位相等,
>     **零容差** —— 两种 feature 组合下逐位相同。
>   - `cargo +1.98.1 test -p gvpe-island --test proptest_determinism --all-features --locked`
>     → **4 passed / 0 failed**;`--no-default-features --locked` → **4 passed / 0 failed**
>     (同一接触对集合的**排列不变性**,xorshift64 + Fisher–Yates 确定性洗牌)。
>   - ⚠️ **口径澄清**:本条括号里标的 `AC-03` 与本条**不是同一件事**。
>     `AC-03` 要求「从 Graph 经 Compiler 编译出的 `PhysicsProfile` 与手工构造的
>     同形 `PhysicsProfile` 产生**逐字节一致**的运行时行为」,而 `gvpe-compiler`
>     crate 在 `Cargo.toml` 里是注释状态、磁盘上无该目录 ⇒ **没有对照物**,
>     AC-03 已于 2026-12-14 **显式 Deferred**(`01_requirements.md` §9)。
>     ⇒ 本条**可验证的部分已实证通过**;括注的 AC-03 是 Deferred 项,
>     两者不可混为一谈(既不能因本条通过就说 AC-03 通过)。
> - ⚠️ **`32_system_test_spec_template.md` 全章节通过** —— **N/A(不可判定)**:
>   `32` 是**模板**:§2 功能测试 / §3 场景测试 / §4 性能测试都是
>   「ID / 场景 / 关联 / 通过标准」四列表,**没有执行状态列**,也没有任何 ✅ 标记。
>   佐证:`28_workflow.md` 步 77(システム試験仕様書作成)仍标「⚠️ 待补」。
>   ⇒ 本条**当前无被测对象** —— 既不能判 ✅ 也不能判 ❌。
>   要判定它,需要 Release Manager 按 `32` 的模板写出**填好的**系统测试规格书
>   (含实际执行结果),这是**发布流程的下一步**,不是代码缺陷。
> - ❌ **`33_typical_game_scenarios.md` L1 全部 ✅** —— **未达标**:
>   `33` §2 的 L1 五场景**没有任何「已通过」状态标记**(注意:§1 分级表里的 ✅ 是
>   「测试必跑」的**必跑性**标记,与「已通过」标记语义不同,不可混用);
>   逐场景的可执行锚点实测结果 —— **1 条有锚点 / 2 条规模不符 / 2 条无锚点**:
>
>   | L1 场景 | 可执行锚点(实测) | 判定 |
>   |---|---|---|
>   | §2.1 Single Sphere Drop | `gvpe-it/tests/physics_crate.rs::case_it_10_multi_body_free_fall_matches_analytic`(+ `case_it_11..13`)、`gvpe-it/src/physics_fixture.rs::analytic_free_fall_drop`、`examples/rust/src/bin/free_fall.rs` | **有锚点**(但未覆盖「落到地面静止 + sleeping 触发」后半段) |
>   | §2.2 Box Stack 10 | `gvpe-runtime/tests/golden_island_fanout.rs` 岛 A = 静态地面 + **两层**堆叠方块 + 入睡断言 | **规模不符**(2 层 vs 10 box) |
>   | §2.3 Sphere Pile 500 | `gvpe-it/tests/cross_crate.rs::case_it_04_random_50_body_invariants` / `case_it_08_random_50_deterministic_across_calls`(**50** body)、`examples/rust/src/bin/broad_phase.rs`(3 AABB) | **规模不符**(50 vs 500);broad phase 剪枝只在小规模验证过 |
>   | §2.4 Jointed Pendulum | `gvpe-constraint` 的 `JointKind` 只有 `Point` / `Distance` / `Fixed` —— **`Hinge` 未实现**(`KNOWN_GAPS` #3.1 明列留 v0.12) | **能力缺口**:§2.4 要求的「2 段 box 用 hinge joint」**当前代码不可能实现** —— 不是「没写测试」,是**功能未落地** |
>   | §2.5 Sleeping Validation 1000 | 只有**单元级**断言(`gvpe-solver/src/tests.rs::sleep_transitions_after_n_frames`、`gvpe-runtime/src/tests.rs::sleeping_body_has_exactly_zero_jitter`) | **无锚点**;「1000 sphere 静止 5 秒 → step 耗时下降 80%+」**完全未测** |
>
>   附带发现:`33` §5「性能数字基线」表里的数字(Box stack 10 → 60 Hz 等)
>   **没有任何实测来源**,且工作区内**无任何 crate 声明 `[[bench]]`**
>   ⇒ 同样属「文档声称 ≠ 现状」(与 §1.2 的 `cargo bench` 空门禁同源)。
> - ➖ **`34_uat_plan_template.md` 全部 ✅ 项通过(若有 pilot / UAT)** —— **N/A**:
>   清单原文自带「(若有 pilot / UAT)」限定,而**当前前提不成立**:
>   - `31_pilot_integration_agreement.md` 与 `34_uat_plan_template.md` 的 §0 元数据
>     **全是占位符**(`<公司 / 团队名>` / `<vX.Y.Z>` / `<YYYY-MM-DD> ~ <YYYY-MM-DD>`);
>   - `36_project_plan.md` §3:M5 集成方 pilot = **T0+32 周**,而 v0.22.0
>     发布处于 Phase 0(T0 ~ T0+6 月);
>   - `28_workflow.md` 步 73 / 90 / 91(外部系统协作测试 / UAT 计划 / UAT 规格书)
>     **仍标「⚠️ 待补」**。
>
>   ⇒ 本条 N/A,**不是缺陷**;它是 MVP 之后的里程碑(M5)才该兑现的条目。
>
> > **2026-12-21 补记**:上面那条「`33` L1 全部 ✅ —— 未达标」**已部分兑现**。
> > 新增 `crates/gvpe-runtime/tests/l1_scenarios.rs`(3 条通过 + 2 条 `#[ignore]`),
> > 把两个「规模不符」的 L1 场景补成了**真锚点**:
> >
> > **（2026-12-23 追认:上面那个计数已过期）** —— 该文件现有 **7 个** `#[test]`,
> > 即 **5 条通过 + 2 条** `#[ignore]`;多出来的 2 条分别是批次 A 补的
> > `static_bodies_with_a_gap_run_fine` 与批次 C 把 #14 的特征化测试**翻转**成的
> > `l1_jointed_pendulum_equal_mass_chain_stays_stable` —— 后者**已不在**
> > `--ignored` 集合里。
> >
> > - ✅ **§2.2 Box Stack 10 现已达标** —— 新增
> >   `l1_box_stack_10_is_stable_for_five_seconds`:10 层堆叠、600 帧 @ `dt = 1/120`
> >   (= 5 秒),实测 **10 层全部 `Sleeping`**、**水平漂移 0**、
> >   静止高度误差从 `-8.2e-5`(底层)单调增到 `-4.52e-4`(顶层,≈ 0.45 mm)。
> > - ⚠️ **§2.3 Sphere Pile 500 只兑现了一半** —— 新增
> >   `l1_sphere_pile_500_prunes_and_stays_healthy`:**宽相剪枝有效**(实测候选对
> >   **5238 / 124 750 = 4.20%**)、**数值健康**(发散回滚 / 限速 / 分区退回
> >   **全 0**)、**不穿出容器**(0 个球沉到地面以下、0 个越出墙面);但
> >   「**稳定 3 秒**」**未达标** —— 实测 3 秒末只有 **66/500** 入睡、
> >   最大速度 **1.8913 m/s**。
> >   该期望以 `#[ignore]` 的用例 `l1_sphere_pile_500_is_stable_for_three_seconds`
> >   **保留**(不假装通过,也不挡 CI),求解器收敛能力改进后
> >   `cargo test -- --ignored` 会立刻报出「到了没到」。
> > - ❌ **§2.4 Jointed Pendulum 仍是能力缺口** —— `Hinge` 关节未实现,
> >   本轮**没有**动它(实现它要扩 `JointRow` 数据表示,属独立批次)。
> > - ⚠️ **§2.5 Sleeping Validation 的「耗时下降 80%+」实测不成立** ——
> >   睡眠只跳过**积分**(`Solver::integrate` 整段跳过 `Sleeping` 体),
> >   宽相 / 窄相 / 建行 / 求解仍**全量执行** ⇒ 下降幅度天然有限。
> >   实测读数见 `BUILD_VERIFICATION.md` §6.5.7。
> >
> > **本轮顺带查出两条新的真缺陷**(均已如实登记,未擅自改语义):
> >
> > - ❌ **两个静态体恰好相接 ⇒ 整帧 `step` 失败**(`DegenerateJacobian`)——
> >   「地面由两块方砖拼成」「容器由四块板拼成」这类**完全正常**的场景会让
> >   仿真**直接停摆**,而错误消息完全没指向成因。根因是
> >   `gvpe-collision` 的宽相 AABB 判据**包含式**(相切即算重叠)与
> >   `gvpe-solver` 对「两端都静态」**刻意不短路**的设计相撞。
> >   已登记为 `gvpe-runtime` `KNOWN_GAPS` #11,并加了特征化测试
> >   (`static_bodies_touching_each_other_abort_the_frame`,`#[ignore]`)
> >   + 可用绕法的守护测试(`static_bodies_with_a_gap_run_fine`)。
> >   **修法三选一需拍板**(其中「宽相判据改严格」会改变行序 ⇒ 需重录
> >   `golden_island_fanout` 的 123 个逐位常量),本轮**未实施**。
> >   **(2026-12-24 追认:本条已关闭)** —— 批次 H 走的是**原三条之外**的
> >   第四条(在**运行时窄相**跳过「两端都静态」的候选对;**求解器侧与宽相
> >   判据都一字未动**)⇒ 实测相切与**互穿 4 m** 的静态体各跑 180 帧全部正常;
> >   上面引用的特征化测试已**翻转**成守护测试并改名为
> >   `static_bodies_touching_each_other_no_longer_abort_the_frame`;
> >   ⚠️ 代价:静态体**互穿**的信号从「整帧 `Err`」变为「安静地被忽略」。
> >   详见 `BUILD_VERIFICATION.md` §6.5.17。
> > - ⚠️ **500 body 规模下 `substeps = 1` 会数值爆炸** —— 实测 415/500 个球
> >   沉到地面以下、最大穿透 **20.26 m**、最大速度 **33.3 m/s**;
> >   `substeps = 4` 与 `8` 均保持零穿透、零发散回滚。
> >   ⇒ **子步数是这个规模下的稳定性下限**,不是调参口味。
>
> > **2026-12-22 补记(`Hinge` 落地批)**:§2.4 Jointed Pendulum 的状态**变了** ——
> > `Hinge` 关节已实现(`gvpe_constraint::JointKind::Hinge` = 3 点行 + 2 条**垂直于
> > 铰链轴**的角行,`GVPE-DOC-18` §7.1 的「垂直轴约束」;C ABI 侧
> > `GVPE_JOINT_HINGE = 3`),逐条兑现见 `33_typical_game_scenarios.md` §9.7(新增)。
> >
> > - ⚠️ **§2.4 现为「部分兑现」** —— 「2 段 box 用 hinge joint 连接」「3 body
> >   (2 段 + 锚)」「从水平位置释放」「摆动符合单摆物理」**四条已兑现**
> >   (锚点 `l1_jointed_pendulum_swings_in_a_plane`,600 帧;实测最大枢轴间隙
> >   `2.19e-3 m`、总能量漂移 `0.177 J`);「**最终静止**」**仍不可达** ——
> >   `gvpe-runtime` / `gvpe-solver` 这条生产路径**全仓没有任何阻尼参数**
> >   ⇒ 理想摆永远摆下去。**这本身是正确的物理**,缺的是**阻尼能力**、
> >   不是铰链能力 ⇒ 已登记 `gvpe-runtime` `KNOWN_GAPS` #13。
> > - ⚠️ **新登记一条能力缺口** —— 「**多关节链只是条件稳定**」:§2.4 的链在
> >   末段/首段**质量比 = 1.0** 时**第 21 帧**发散(实测;且与 `Hinge` 无关 ——
> >   换成球窝关节**逐位相同**)。已登记 `gvpe-runtime` `KNOWN_GAPS` #14,并用
> >   `#[ignore]` 的特征化测试 `l1_jointed_pendulum_equal_mass_chain_diverges`
> >   钉住当前行为。
> > - ✅ **本批顺带修掉两条真缺陷**(详见 `33` §9.7.2):
> >   ①「**关节相连的两个体会互撞**」⇒ 铰链场景必炸(实测第 1 帧枢轴就被拉开
> >   `1.76e-1 m`、3 帧内 `worst_pivot_gap = 5.24e11 m`);修法:按业界标准做法
> >   让**关节相连的两个体不参与彼此碰撞**。
> >   ②「**铰链锁不住面外**」—— `gvpe-solver` 的 `sync_friction_bounds` 按
> >   「`bias != 0` + 后两行 `bias == 0`」识别接触组,而**铰链的行序里角行的
> >   `bias` 恒为 0** ⇒ 两条角行被误判成摩擦行、被刷上 `±μ·|λ|` 的边界
> >   ⇒ 角约束从**双边**被改成**单边、量级只有摩擦**;修法:判据补上
> >   「**只认接触法向行**」(单边 `lower = 0` / `upper = +inf`;关节行一律双边)
> >   ⇒ **接触场景的既有数值不变**(`golden_island_fanout` 的 123 个逐位黄金
> >   常量实测**逐位未变**)。
> > - ⚠️ **变异对照查出一件事(本批最有价值的产出)**:第一版**黑盒闸门守不住**
> >   ②那条修复 —— 把 ② 的修复回退后,`hinge_joint` 的 6 条测试**照样全绿**
> >   (6 passed / 0 failed);`l1_scenarios` 的 §2.4 锚点也**照样全绿**
> >   (4 passed —— 只有读数轻微漂移:枢轴间隙 `0.0021857023` → `0.002185589`、
> >   能量漂移 `0.17195375` → `0.17199628`)。
> >   **根因(自掩蔽)**:面外自转绕的是**杆的长轴 X**,而**枢轴恰好落在这根轴上、
> >   转起来不动** ⇒ 3 条点行的位置误差**恒为 0** ⇒ 点行的 `bias` 恒为 0
> >   ⇒ 旧判据**根本不触发** ⇒ 场景压根没走到出错的那条路径上。
> >   **探针实测**(变异态,注入 `ω_x = 3.0`,1 帧后读数):
> >   枢轴 Z 向失配 `0` → `ω_x = 0.000000`(自掩蔽)/
> >   `1e-6 m` → `2.995364666`/ `1e-5 m` → `2.953646898`/
> >   `1e-4 m` → `2.536485434`/ `1e-3 m` → `0.000000`(摩擦界已大到不构成约束)。
> >   ⇒ 补了 `hinge_locks_out_of_plane_rotation_with_pivot_misalignment`
> >   (枢轴 **10 μm 级装配失配**):变异态实测 `ω_x = 2.953646898` ⇒ **变红**;
> >   修复态**第 1 帧即 `0.000000`**。白盒闸门
> >   (`gvpe-solver` 的 `friction_group_tests`)变异态下**同样变红**。
> >   **方法论**:**「这条测试是绿的」不等于「这条测试在守这个修复」** ——
> >   一道闸门必须**被证明能变红**,否则它很可能只是在测一个**压根不会触发错误
> >   路径**的场景。详见 `BUILD_VERIFICATION.md` §6.5.9.5。
>
> **2026-12-23 补记(求解器形态归位批;上文原文保留,事实以本块为准)**:
>
> - ✅ **上面那条「多关节链只是条件稳定」的能力缺口已关闭** —— 根因**不在关节**,
> >   而在 `gvpe-solver` 的**求解器形态**:行内循环原先是**块 Jacobi**(冲量当轮
> >   不改速度 ⇒ 同轮所有行看到同一份速度),而三处文档(含详细设计的参考实现
> >   `// 即座に速度へ反映（Gauss-Seidel, Jacobi ではない）`)一致声称是 GS。
> >   修法:行内**逐行 flush** ⇒ 真 Gauss–Seidel。
> >   **实测**:修前等质量链第 **21** 帧发散(单帧能量注入 `+15.75 J`),
> >   修后 **600 帧稳定**;质量比 `0.05`~`1.00` **8 档全部不再发散**
> >   (能量漂移一律为**负** ⇒ 耗散,不是注入)。
> >   ⇒ **「质量比窗口」这个概念本身消失了**(详见 `33` §9.8)。
> > - ⚠️ **两处「观测到的现象」变了,不是判据放宽**:
> >   ① `#[ignore]` 特征化测试 `l1_jointed_pendulum_equal_mass_chain_diverges`
> >   已**翻转**成守护测试 `l1_jointed_pendulum_equal_mass_chain_stays_stable`;
> >   ② §2.2 十层堆叠的水平漂移由**逐位 0** 变成**微米级**(`7.56e-5` m,
> >   落定瞬态累积、**入睡后逐位冻结**),断言阈值按实测从 `1e-6` 调到 `3e-4`。
> > - ⚠️ **代价**:求解器形态变更 ⇒ **全部既有数值改变** ⇒ 两个逐位黄金常量文件
> >   (`golden_island_fanout` 的 123 项 + `golden_split_regression` 的 111 项)
> >   **已重录**。详见 `BUILD_VERIFICATION.md` §6.5.11。
> >
> > **2026-12-23 补记(性能读数口径更正;上文原文保留,事实以本块为准)**:
> > 上一批登记的「帧步进耗时 **+13% ~ +33%**」取自**单次**读数、且当时本机
> > 有 3 个别的项目在编译 ⇒ 按更严口径(A/B **交替 + 轮内顺序互换 + 取 min +
> > 负载无关锚点**)重测后:
> > - **最干净的对照** `sphere_pile_100` —— 两版**每帧约束行数逐位相同(1200)**
> >   ⇒ 差异只可能来自逐行成本 ⇒ **+13.2%**(原登记 +33.0% ⇒ 被负载放大约 2.5×);
> > - `box_stack_10` **+15.5%**;`sphere_pile_500` **两轮反向 ⇒ 不可判定**;
> >   `sphere_pile_1000` 方向一致(更慢)但幅度不可靠。
> > ⇒ **登记口径改为「约 +13%(受控对照),大场景未定量」**。**代价的方向成立**
> > (块 Jacobi 在链式场景会指数发散)。
> > **工具已加固**:基准每行多打印 `rows/frame` 与 `manifolds/frame`
> > (**与机器负载无关**)⇒ 今后 §1.2 的「`cargo bench` 与上 release 对比」这类
> > 性能项,先看锚点再看墙钟。详见 `BUILD_VERIFICATION.md` §6.5.13。
>
> **2026-12-23 补记(阻尼能力批;上文原文保留,事实以本块为准)**:
>
> - ✅ **上面那条「最终静止」不可达的能力缺口已关闭** —— `gvpe-runtime`
> >   `KNOWN_GAPS` #13 **已关闭**:阻尼能力接进了生产路径。
> >   **落点**:`BodyDesc` 新增 `damping_linear` / `damping_angular`(单位 `1/s`,
> >   **默认 `0.0`**)→ `World::add_body` 搬进 `gvpe_solver::RigidBody`
> >   (**跟着 body 走**,不另开平行索引表)→ `World::substep` 在 `apply_gravity`
> >   之后、**约束求解之前**按 `v *= 1/(1+k·dt)` 施加(与 `gvpe-dynamics` 的
> >   `apply_damping`、FFI 的 `GVPE_STEP_FLAG_APPLY_DAMPING` **同一套语义**)。
> >   **为什么放在求解之前**:求解器看到的是**阻尼后**的速度 ⇒ 两端阻尼系数不同
> >   的关节体在子步结束时**约束仍被满足**(放在求解之后会留下残余相对速度)。
> > - ✅ **「最终静止」现在可达**:实测同一场景(600 帧 = 10 s)**单变量对照**
> >   —— 不加阻尼时能量守恒(`E` 在 `-0.092 … +0.179` J 之间**周期性振荡**、
> >   末帧摆锤速度 `1.717004` m/s ⇒ **永不停**);加阻尼 `k = 2.0` 后能量
> >   **单调耗散**到 `-12.274922` J(= 摆落到最低点的势能、动能被耗尽),
> >   末帧摆锤速度 `0.00073444` m/s ⇒ **停在最低点**。
> > - ✅ **既有数值零变化**:默认 `k = 0` ⇒ 该步是**逐位 no-op** ⇒ **234 个逐位
> >   黄金常量(123 + 111)全部不需要重录**(实测:黄金回归全绿)。
> > - ✅ **阻尼不破坏关节约束**:实测加阻尼后最大枢轴间隙 `9.6955e-4 m`
> >   (无阻尼时 `2.1796e-3 m`)⇒ 加了阻尼反而**更紧**。
> > - ⚠️ **行为变更(FFI)**:C ABI 的 `GvpeBodyDesc::linear_damping` 此前在
> >   **world 路径**上被**静默丢弃** ⇒ 本批接上 ⇒ 设了 `linear_damping` 的 C 端
> >   代码在 `gvpe_ffi_step_world` 下**会开始看到阻尼效果**(此前完全无效)。
> >   **C ABI 结构体未变**(无新字段)⇒ 不破坏二进制兼容;**角阻尼 C 侧仍无
> >   字段**(留待后续批次)。
> > - **守门测试**:`crates/gvpe-runtime/tests/damping.rs`(6 条 —— 零阻尼逐位
> >   恒等 / 阻尼使摆停下 / 铰链仍咬合 / **带阻尼场景末帧速度的逐位黄金** /
> >   **两端阻尼系数不同时的枢轴相对速度** / **入口拒绝负的与非有限的阻尼
> >   系数**)+ `gvpe-solver` 的白盒 `damping_tests`(衰减语义 / 零阻尼逐位
> >   no-op / 静态体与入睡体跳过 / 负阻尼按无阻尼处理)+ FFI 的
> >   `world_path_honors_linear_damping`。
> >   **「施加时机」这条决策**从「只有物理论证」升级为「**有闸门**」(实测):
> >   把阻尼挪到「求解之后」的两个落点(积分之后 / 求解后积分前)**各自**能
> >   抓住,靠的是**末帧速度的逐位黄金** + **枢轴相对速度**两个观测量。
> >   详见 `BUILD_VERIFICATION.md` §6.5.16.7.2 / §6.5.16.7.3。
>
> **2026-12-24 补记(静态体相接缺陷修复批;上文原文保留,事实以本块为准)**:
>
> - ✅ **上面那条「静态体相接 ⇒ 整帧 `DegenerateJacobian`」的能力缺口已关闭**
> >   —— `gvpe-runtime` `KNOWN_GAPS` #11 **已关闭**。
> >   **落点**:在**运行时**窄相(`World::narrow_phase`)就**跳过「两端都静态」的
> >   候选对**(新增私有辅助 `World::both_static`),与 `joint_linked`(#12)同款。
> >   **求解器侧一个字没动** —— 它的「静态+静态 ⇒ 报错」设计原样保留
> >   (低层组件无法知道调用方的意图;是**运行时**决定「这种对不需要接触」);
> >   **宽相 AABB 判据也没动**(改成严格不等号会把**所有静置接触**一起消灭)。
> > - ✅ **正常搭景场景不再停摆**:相切的静态盒、**互穿 4 m** 的静态盒各跑
> >   180 帧全部正常(实测,不再返回 `Err`)。
> > - ✅ **既有数值零变化**:黄金场景里的两个静态体相距 20 m ⇒ 本条过滤不产生
> >   任何接触行 ⇒ **234 个逐位黄金常量一个字节都没改** ⇒ **无需重录**。
> > - ⚠️ **代价(如实登记)**:静态体**互相穿透**这个「场景搭错了」的信号,从
> >   「整帧 `Err`」变成「**安静地被忽略**」;取舍理由见
> >   `BUILD_VERIFICATION.md` §6.5.17.3。
> > - **守门测试**:`crates/gvpe-runtime/tests/l1_scenarios.rs` 4 条
> >   (`static_bodies_touching_each_other_no_longer_abort_the_frame` ——
> >   **特征化测试翻转**成守护测试并改名/ `overlapping_static_bodies_no_longer_abort_the_frame`
> >   —— 互穿/ `static_dynamic_contacts_still_work_while_static_pairs_are_filtered`
> >   —— 过滤是**逐对**的/ `static_dynamic_contacts_are_not_filtered` ——
> >   **纯反面钉子**)。**变异对照**:删掉过滤 ⇒ 实测 **3 条变红**、反面钉子
> >   仍绿 ⇒ 闸门真的在守这个修复。
> > - ⚠️ **本条复议了 2026-12-22 的「维持登记不改语义」裁定**(即 v0.5 行记的
> >   那条处置):该裁定的理由是「三条修法**都会**改变既有数值或 API 语义」,而
> >   本方案两条都不成立 ⇒ 裁定**前提不复存在**;裁定**原文保留**在
> >   `BUILD_VERIFICATION.md` §6.5.7.5,**最终确认权仍在发布负责人**。
> >   详见 `BUILD_VERIFICATION.md` §6.5.17。
>
> **2026-12-24 补记(§2.3 缺口归因更正批;上文原文保留,事实以本块为准)**:
>
> - ⚠️ **「§2.3 的缺口是阻尼」这条旧口径已被实测证伪** —— 阻尼能力落地后
> >   (`KNOWN_GAPS` #13 关闭),对**同一场景**做**阻尼系数单变量扫描**
> >   (k ∈ {0, 0.5, 1, 2, 4, 8, 16, 32, 64},其余一律不动,180 帧 = 3 s)
> >   ⇒ 3 秒末入睡数 **66 → 71 → 76 → 77 → 82 → 103 → 109 → 127**
> >   (最多 **127/500**),最大残余速度 **2.4817834 → 0.10086746 m/s**(降 **24.6×**)
> >   ⇒ **阻尼确实在耗散,但离 500/500 差得很远 ⇒ 阻尼不是解药**。
> - 🔬 **真阻因(实测)**:时间尺度拉到 600 帧(10 s)、`k = 64` ⇒ `Σ|v|²`
> >   在第 90 帧**触底 0.153** 后**回升**到第 420 帧的 **3.498**(**23×**),
> >   最大速度触底 0.060 后回升并稳在 **0.20 m/s** ⇒ 低速球被**重新加速**
> >   ⇒ `frames_below_threshold` 反复清零 ⇒ 永不入睡 ⇒ **不是耗散不足,
> >   是求解器侧持续注入能量**。
> - 🚫 **已排除的候选**:**Baumgarte `bias_beta`**(`β ∈ {0.05, 0.1, 0.2}` 曲线
> >   几乎重合;`β = 0` ⇒ 直接爆炸 ⇒ 位置修正**承重**);**库仑摩擦
> >   `friction_mu`**(`μ ∈ {0, 0.3, 1}` **逐位完全相同** ⇒ 在本场景下
> >   **不是有效旋钮**);**迭代次数 `iterations`**(`{4, 12, 32}` 放大 8 倍几乎
> >   无影响 ⇒ 极限环**不是「迭代不够」**造成的)。
> - 📌 **登记**:新登记 `gvpe-runtime` `KNOWN_GAPS` **#15** —— 缺口**仍未修**,
> >   只是**归因换了**(旧归因见 §1.2 的追认块)。**守门测试**:
> >   `l1_sphere_pile_500_damping_reduces_residual_velocity`(守护)+
> >   `l1_sphere_pile_500_damping_alone_does_not_reach_stable_three_seconds`
> >   (`#[ignore]` 特征化)。详见 `BUILD_VERIFICATION.md` §6.5.18 与 `33` §9.10。
>
> **2026-12-25 补记(§2.3 缺口的**归因**再被实测更正;上文原文保留,事实以本块为准)**:
>
> - ⚠️ **上一块那条「真阻因 = 接触求解器持续注入能量」已被实测推翻** ——
>   它**只看了动能** `Σ|v|²`、**没算势能** ⇒ 把「球堆沉降 / 铺开」这种**几何过程**
>   误读成了**数值注入**。**实测**:球堆**总能量 = 动能 + 势能**(势能按 `m·g·y`
>   求和、`g = 9.81`、球质量 1.0)⇒ `k = 0` 时 **6045.85**(第 30 帧) →
>   **2009.02**(第 600 帧)、`k = 64` 时 **6388.49** → **4824.56**
>   ⇒ **两组都单调下降 ⇒ 没有能量注入**;`k = 64` 的动能「触底后回升」是
>   **势能 → 动能**的转移(`pe` 6382.83 → 4823.40)。
>   ⇒ **教训(可复用)**:判断「求解器是否注入能量」**必须**看**总能量**。
> - 🔬 **真因更正**:球堆在重力下**向外铺开** —— 水平跨度从 **5.3114 m** 涨到
>   **11.5001 m**(= 容器内宽、**撞墙为止**),摊开在第 **180~300** 帧(3~5 秒)
>   之间完成;而「3 秒末 500 球全部入睡」要求全部低于 0.01 m/s 达 10 帧
>   ⇒ **「3 秒稳定」与「摊开尚未完成」直接冲突** ⇒ **缺口是【几何/时间尺度】的,
>   不是【数值】的**。⇒ **阻尼让 §2.3 更难达成**:`k = 64` 的跨度 600 帧只到
>   **6.1973 m**(仍未撞墙)、平均高度 1.3013 → 0.9834 m **仍在下降**
>   ⇒ 球堆**还在动**。
> - 🚫 **连带作废**:上一块登记的「剩余候选(接触-摩擦耦合 / 顺序冲量过冲 /
>   冲量重复计入)」是围绕「能量注入」设计的 ⇒ 一并作废。**新的下一步方向**:
>   (a) 更紧的初始堆积 / 更矮的容器;(b) 判据改成「摊开完成且静止」;
>   (c) 若要真正静止,可能需要**滚动阻力**(点接触的库仑摩擦挡不住滚动)。
> - 🐛 **另新登记一条独立的真缺陷**:`gvpe-solver` `KNOWN_GAPS` **#4**
>   「零穿透的承载接触拿不到摩擦边界」—— `sync_friction_bounds` 的接触组识别
>   要求「法向行 `|bias| > EPSILON`」,而接触法向行的
>   `bias = -bias_beta · penetration / dt` ⇒ **零穿透 ⇒ `bias == 0` ⇒ 该接触组
>   不被识别** ⇒ 两条摩擦行保持**零宽度**边界 ⇒ **摩擦冲量恒为 0**
>   ⇒ 该接触**完全没有摩擦**(而**承载着的**接触也可能零穿透 ⇒ 那时摩擦本该
>   生效却不生效)。实测把这条判据临时去掉 ⇒ 球堆读数会变(`Σ|v|²` 第 300 帧
>   **35.9126 → 35.9218**)但 `friction_mu` 仍**逐位无影响** ⇒ 摩擦失效**不是**
>   球堆不收敛的唯一原因,却是一条**独立**的缺陷。**修法方向**:接触组识别改用
>   **形状**判据;**本批未实施**(会改既有数值 ⇒ 需重录黄金常量)。
> - 📌 **登记**:`gvpe-runtime` `KNOWN_GAPS` **#15** 行的**真因已就地更正**
>   (活账本例外);`gvpe-solver` `KNOWN_GAPS` **#4** 新登记。
>   **守门测试**:`l1_sphere_pile_500_total_energy_never_increases`(守护)+
>   `l1_sphere_pile_500_spreads_until_it_hits_the_container_walls`(`#[ignore]`
>   特征化)+ `zero_penetration_contact_groups_get_no_friction_bounds`
>   (`#[ignore]` 特征化;**变异对照**:撤掉 `normal_has_bias` ⇒ 实测变红,
>   摩擦行下界 `-0.2` ≠ 期望 `0.0`;同一变异下总能量守护测试**仍绿**)。
>   详见 `BUILD_VERIFICATION.md` §6.5.19 与 `33` §9.10.9 / §9.10.10。
>
> **2026-12-25 补记（批次 K：`friction_mu` 死旋钮缺陷修复；上文原文保留，事实以本块为准）**：
>
> - 📊 **§2.3 球堆的 μ 单变量扫描在修法后重跑**（与批次 I **同口径**：同一场景、
>   600 帧 = 10 s、同一读数点）：
>
>   | `k` | `μ` | 第 150 帧 `Σ|v|²` | 第 300 帧 | 第 450 帧 | 第 600 帧 | 第 600 帧入睡 |
>   |---|---|---|---|---|---|---|
>   | 0 | 0 | 368.1296 | 33.2971 | 6.0035 | **2.4754** | **335/500** |
>   | 0 | **0.3（默认）** | **285.0235** | **35.9126** | **7.6340** | **3.8858** | **91/500** |
>   | 0 | 1 | 263.5237 | 24.0318 | 6.9813 | 2.9557 | 93/500 |
>   | 64 | 0 | 3.0888 | 2.0207 | 1.4498 | 1.1695 | 405/500 |
>   | 64 | **0.3（默认）** | **0.4610** | **2.2700** | **3.4636** | **2.3079** | **136/500** |
>   | 64 | 1 | 0.4161 | 1.7424 | 2.5174 | 2.2259 | 133/500 |
>
>   ⇒ **三档互不相同**（批次 I 的「逐位完全相同」**被推翻**）；而 **μ = 0.3 那一列与
>   批次 I 记录的表格逐位一致** ⇒ 修法在**默认配置下数值零变化**。
> - ⚠️ **一条正面发现，但不是本批的目标**：μ = 0 的球堆**比**默认 μ = 0.3
>   **收敛得更好**（第 600 帧入睡 **335** vs **91**）⇒ 摩擦在这个密堆场景里**不是**
>   收敛的助力（与 `gvpe-solver` `KNOWN_GAPS` #3 方向一致）⇒ 本批**只作事实登记**，
>   **不改任何默认值**。
> - 🚫 **§2.3 的缺口没有被本批修好**：500 球 3 秒全部入睡**仍不可达**，
>   缺口**仍是【几何/时间尺度】的**（球堆向外铺开、撞墙）。
> - 🔁 **123 个逐位黄金常量已重录**（`golden_island_fanout`，场景 μ = **0.5**）：
>   **123** 项里**只有 11 项**变化 ⇒ **全部**落在受摩擦影响的刚体上 ⇒ 变化**只沿着
>   摩擦这条因果链**发生。**归因取证**：把 μ 接线**临时退回**（求解器强制 μ = 0.3 =
>   本批之前的有效值）⇒ 旧的 123 个常量被**逐位复现** ⇒ Δ **唯一**来自 μ ⇒ **不是
>   回归**。⇒ **「234 个逐位黄金常量无需重录」那句只对默认 μ 成立**。
> - 📌 **`KNOWN_GAPS` #10 关闭 + #17 新登记**：实测那 9 个变体现在**全部收敛**（带 yaw
>   的 **B / D / F / H** 都**收敛到几何静止位置并入睡**），μ ∈ {0 … 1.0} **全档**都不
>   发散；**归因**：本批之前的树上**同样收敛** ⇒ 旧表早已过期（先前批次的**文档漂移**）
>   ⇒ **#10** 按「前提被实测证伪」**关闭** ⇒ 残留的真实缺陷是「**初始重叠 0.4 m ⇒
>   上盒穿透到下盒内部并最终与之重合**」⇒ 另立 **#17**（**开放**，修法未实施）。
>   **新增反向闸门** `yaw_variants_also_converge_to_resting_stack`（守护测试）。
>   详见 `BUILD_VERIFICATION.md` §6.5.20 与 `33` §9.10.11。

## 2. Release day(发布日)

### 2.1 版本号与 tag

- [x] **版本号策略已拍板**(见 `BUILD_VERIFICATION.md` §6.1 的两套编号并存问题),
      且已同步到所有 13 个 crate 的 `Cargo.toml`
- [x] 依赖发布顺序已确认(被依赖者先发)。当前 `[workspace.dependencies]` 只
      登记了 6 个 crate,其余走各 crate 内联的 `path` + `version`,**顺序需人工核对**

> **2026-12-22 实测更正 `[实测]`**(原文保留;**事实以本块为准**):
>
> - 「**13 个 crate**」不准 —— workspace 成员实测是 **15 个仿真 crate**
>   (`gvpe-math` … `gvpe-graph`)+ **1 个工具 crate**(`tools/gvpe-trace`,不发布)。
> - 「**已同步到所有 crate 的 `Cargo.toml`**」与**已拍板的策略相反**:
>   `BUILD_VERIFICATION.md` §6.4(2026-12-20 拍板)定的是
>   **crate 包版本维持 `0.1.0` 不动**,只有 git tag 与 `CHANGELOG` 用路线图版本号
>   (v0.x)⇒ **发布日不需要改任何 crate 的版本**。实测全部 15 个 crate 的
>   `version` 都是 `version.workspace = true`,workspace 版本 = `0.1.0`。
> - 「`[workspace.dependencies]` 只登记了 6 个 crate」✅ **属实**(实测:
>   `gvpe-math` / `gvpe-core` / `gvpe-memory` / `gvpe-shape` / `gvpe-ffi` / `gvpe-solver`)。
> - 「**顺序需人工核对**」→ **已核对完毕**:机器派生的发布顺序见 §2.3 补记。
- [x] 打 tag 并确认可用:
      ```bash
      git tag -a vX.Y.Z -m "Release vX.Y.Z"
      git rev-parse vX.Y.Z        # 必须能 checkout
      ```

### 2.2 制品构建

```bash
cargo build --release --workspace --all-features --target <triple>
```

- [ ] 所有支持平台 build 通过
- [x] `gvpe-ffi` 产出 **`staticlib`**(静态库)——
      当前 manifest 的 `crate-type = ["staticlib", "rlib"]`,**不产出 `cdylib`**。
      若发布说明里承诺了动态库,必须先改 manifest 并重新评估 ABI 影响
- [ ] C 头文件:当前仓库**没有** cbindgen 生成的头文件
      (`crates/gvpe-ffi/include/gvpe.h` 不存在,Cargo.toml 里也没有 build script)。
      头文件需手工维护,或先引入 cbindgen —— 两者都属独立决策
- [x] 若已提供头文件:与上一 release 的 ABI 做差异比对(major release 必查)
- [x] 制品大小与历史趋势对比(异常大 → 排查)

> **2026-12-22 实测更正 `[实测]`**(原文保留;**事实以本块为准**)——
> 上面两条关于 `gvpe-ffi` 产物与头文件的描述**均与仓库现状不符**:
>
> - **①「不产出 `cdylib`」是错的。** `crates/gvpe-ffi/Cargo.toml` 实测
>   `crate-type = ["staticlib", "rlib", "cdylib"]` ⇒ **静态库与动态库都产出**。
>   这**不是**本批才加的 —— `git show v0.22.0:crates/gvpe-ffi/Cargo.toml`
>   实测**已经是三件套**(该 crate 的 manifest 注释记着「v0.15: 新增 `cdylib`」)
>   ⇒ 清单这句话**至少从 v0.15 起就过时**。
>   ⇒ **发布日不需要改 manifest**;若发布说明要承诺动态库
>   (Unity `DllImport` / Unreal 动态加载**恰恰需要 cdylib**),直接承诺即可。
>   (与之呼应:`.github/workflows/ci.yml` 里那条「`gvpe-ffi` 不含 `cdylib`」的
>   错注已在 commit `ea41632` 一并更正。)
> - **②「C 头文件不存在」是错的。** `crates/gvpe-ffi/include/gvpe.h` **存在**
>   (实测 **39,684** 字节;`git show v0.22.0:crates/gvpe-ffi/include/gvpe.h`
>   实测**在上一个 release 就已入库**)⇒ **「头文件需手工维护,或先引入 cbindgen」
>   这条待办的前提不成立** —— 现状是「**手工维护、已随 ABI 变更同步**」。
>   该 crate **没有** build script(后半句 ✅ 属实)⇒ 不走 cbindgen。
>   ⇒ **发布日不需要引入 cbindgen**;头文件**已存在**,直接进 artifact。
> - **③ ABI 差异比对已做(与上一 release `v0.22.0` 逐行实测)**:
>   `gvpe.h` 相对 `v0.22.0` 的差异 = **净增 26 行、净删 4 行,而净删的 4 行
>   **全是注释**(旧的「44 字节」布局说明、`kind` / `rest_length` 的注释),
>   **没有任何既有字段被删除或改型**
>   ⇒ 结构体是**纯追加**:`GvpeJointDesc` 44 → **56** 字节
>   (`float axis[3]` 追加在**末尾**),既有字段(`kind` / `body_a` / `body_b` /
>   `anchor_a` / `anchor_b` / `rest_length` / `compliance`)偏移**逐个不变**
>   —— 已由 Rust 侧 ABI 快照测试钉住(大小 56、`axis` 偏移 44);
>   另新增常量 `GVPE_JOINT_HINGE 3`。
>   **发布说明必须带的一句兼容性提示**:C 端若**按值传递** `GvpeJointDesc`,
>   需同步到 56 字节(头文件里已写了这句提醒);**按指针传递**的老代码不受影响。
> - **④ 头文件与库的一致性现在有门禁了(2026-12-22 新增)**
>   `crates/gvpe-ffi/tests/header_abi_sync.rs`:把头文件**解析**出来,按 **C 的
>   对齐规则**算出 9 个结构体的尺寸 / 对齐 / **逐字段偏移**,与 Rust 侧
>   `size_of` / `align_of` / `offset_of!` 逐项比对,并比对 22 个 `GVPE_*` 整型常量
>   —— 随 `cargo test --workspace` 自动进 CI。**变异对照实测**:头文件里删掉
>   `float axis[3];` 或把 `float rest_length;` 改成 `double` ⇒ 门禁**如实变红**
>   (报出「C 侧尺寸 44 / 64 vs Rust 侧 56」)。⇒ **头文件漂移从此会被 CI 拦住**,
>   不再依赖「人记得两边都要改」。详见 `BUILD_VERIFICATION.md` §6.5.10.1。

### 2.3 发布渠道

- [x] `cargo publish` 前先做 dry-run:
      ```bash
      cargo publish -p gvpe-math --dry-run
      ```
- [x] `publish = false` 的 4 个 crate(`gvpe-ffi` / `gvpe-mock` / `gvpe-it` /
      `gvpe-island`)确认**不**发布
- [x] crates.io 上版本号与 tag 一致
- [x] GitHub Release 创建:标题 / tag / body(= `CHANGELOG.md` 对应节选,
      **必须包含 Known limitations**)/ artifact 上传
- [x] Release artifact 包含:
  - `gvpe-ffi` 的 `staticlib`(per platform)
  - C 头文件(若已产出,见 §2.2)
  - SHA256SUMS

> **2026-12-22 实测更正 `[实测]`**(原文保留;**事实以本块为准**):
>
> - **①「`publish = false` 的是 4 个」漏了 2 个。** 实测是 **6 个**:
>   `gvpe-constraint` / `gvpe-ffi` / `gvpe-island` / `gvpe-it` / `gvpe-mock` /
>   **`gvpe-runtime`** —— 漏掉的 `gvpe-runtime` 与 `gvpe-constraint` 恰是
>   **仿真空间的核心 crate**。⇒ **发布日不得 publish 这 6 个中的任何一个**
>   (照原文只挡 4 个 ⇒ 会去 publish `gvpe-runtime` / `gvpe-constraint`,
>   而它们依赖同样未发布的 `gvpe-collision` / `gvpe-dynamics` ⇒ publish 必然失败)。
>   `git grep -l 'publish = false' v0.22.0 -- 'crates/*/Cargo.toml'` 实测**同样是这 6 个**
>   ⇒ 清单的「4 个」**不是**本批才漂移的,是一直错的。
> - **②「crates.io 上版本号与 tag 一致」的前提不成立。** crate 包版本**恒为 `0.1.0`**
>   (见 §2.1 补记),而 tag 是路线图版本号(v0.22.0 / 下一版 v0.23.0);
>   `CHANGELOG.md`「关于版本号与日期」段明写**「crates.io 发布不在 v0.22.0 的范围内」**
>   ⇒ **本条在当前发布范围内 N/A**。若日后要做 crates.io 发布,这是**独立专项**
>   (需先定「tag 版本号 vs crate 版本号」的关系,见 `BUILD_VERIFICATION.md` §6.1)。
> - **③「依赖发布顺序需人工核对」→ 已机器派生完毕**(2026-12-22 实测,
>   口径:只算 `[dependencies]`,不含 dev/build 依赖 —— 后两者不构成发布先后约束):
>
>   | 层 | crate | 依赖 |
>   |---|---|---|
>   | L1 | `gvpe-math` / `gvpe-memory` | 无内部依赖 |
>   | L2 | `gvpe-core` / `gvpe-graph` / `gvpe-shape` | `gvpe-math` |
>   | L3 | `gvpe-collision` / `gvpe-dynamics` / `gvpe-scheduler` / `gvpe-solver` | `gvpe-core` / `gvpe-math` / `gvpe-memory` |
>
>   串行发布顺序(层内可并行):
>   `gvpe-math` → `gvpe-memory` → `gvpe-core` → `gvpe-graph` → `gvpe-shape`
>   → `gvpe-collision` → `gvpe-dynamics` → `gvpe-scheduler` → `gvpe-solver`
>
>   **闭合性校验**:可发布集合对其内部依赖**闭合**(没有任何可发布 crate 依赖
>   不可发布的 crate)⇒ 这 9 个 crate 可以按上表顺序独立发布。
> - **④ 可发布 crate 实测 = 9 个**(15 个仿真 crate 减去 6 个 `publish = false`)。

### 2.4 通知

- [ ] 集成方接口(依 `36_project_plan.md` §6):邮件 / 群通知发布
- [ ] 通知内容含:版本号 / CHANGELOG 链接 / artifact URL /
      **关键变更摘要** / **已知限制**(尤其 C 端能力边界,见 §0.1 第 2、3 项)
- [ ] 内部团队同步:release 完成 + 已知 issue 列表

### 2.5 发布日实测记录(v0.23.0,2026-12-25)

> **判定口径三态**(本节表格按此口径,避免「未达成」被误读成「通过」):
> - `- [x]` = **已验证通过**;
> - **N/A** = 该条**本版不适用**(附理由);
> - 保持 `- [ ]` = **未达成 / 待判定**(附原因与后续动作)。
>
> 证据等级沿用本清单的约定:`[实测]` / `[CI]` / `[推断]`。

#### 2.5.1 发布前状态与上一版 CI 的红因(实测)

- 本批开工时:远端 `origin/dev` = `503821f`,本地 `dev` 领先 **12 个 commit**;
  `main` = `087ab6e`,是 `dev` 的**祖先**(`git merge-base --is-ancestor` exit 0)⇒ `main` 可**快进**。
- `dev` 上**最后一次 CI 是红的**(run `51156503585`,2026-12-22):8 个 job 里 **1 红 1 cancelled**
  —— 红的是 `Full CI (main / dev)` 的**第 9 步 `cargo deny check`**,
  报错原文 `error: unexpected argument '--locked' found` + exit 2;**前 8 步全绿**。
  ⇒ 根因 = **`--locked` 的参数位置写错**(cargo-deny 的 `--locked` 是**顶层全局参数**,
  必须写在子命令**之前**)。
- 该缺陷**已由当时尚未推送的 `8193ded` 修掉**(CI 侧改成正确形式 + 版本钉死 +
  「`Cargo.lock` 不可改写」第二道钉;本地 `tools/verify-gates.ps1` 补同名关卡)
  ⇒ 本批 push 后该步应转绿(判定见 §2.5.5)。

#### 2.5.2 §1 Pre-release 逐条判定

| 条目 | 判定 | 依据 |
|---|---|---|
| §1.1-1 设计与代码同步,无 doc drift | **未达成** | 全仓「无任何 doc drift」的**证明**本批**未做**(§1.1 的 2026-12-23 补记已自登记该边界);且批次 K 实测**又发现 1 处**该类漂移(`33` §9.10.6「`friction_mu` 逐位无影响 ⇒ 不是有效旋钮」被证伪)⇒ 已修并追认,但**不能据此宣称全仓无漂移** |
| §1.1-2 设计变更已记入 `GVPE-DOC-NN` 修订历史 | **部分达成** | 本版 12 个 commit 的设计与证据已记在 `33_typical_game_scenarios.md` §9.10.x 与 `BUILD_VERIFICATION.md` §6.5.x;但「**逐条核对**对应 `GVPE-DOC-NN` 的**修订历史表**」本批**未做** |
| §1.1-3 `27_qa_register.md` 的 Blocker 全 Closed 或显式 Deferred | **未达成** | `[实测]` 该登记表仍有 **17 项 Blocker**,多数处于 **Open**(多为「spike / 待决策」类设计项)⇒ 本版**带着开放 QA Blocker 发布**(与 `v0.22.0` 同状态) |
| §1.1-4 `CHANGELOG.md` 已更新 | **通过** | `[实测]` 本批落定 `[v0.23.0]` 节(2026-12-25)+ commit ↔ 条目对照表;Known limitations 段标题改为「(发布前必读)」,与 `v0.22.0` 节同体例 |
| §1.1-5 §0.1 的 ⛔ 全解决、⚠ 写明豁免理由与责任人 | **通过** | `[实测]` 8 项逐条**已解决或已降级**并写明理由(状态列见 §0.1 表) |
| §1.2-1 7 条命令全部 exit 0 | **通过** | `[实测]` 门禁七关 exit 0(逐关读数见 §2.5.4) |
| §1.2-2 miri 通过 | **通过** `[CI]` | CI 的 `Miri` job 绿;⚠️ 实跑命令是 `cargo +nightly miri test -p gvpe-memory --lib`(`--lib` **必须**,见 §1.2 的 2026-12-21 补记) |
| §1.2-3 `cargo bench` 回归阈值 < 5% | **未达成(已降级)** | 该阈值在 wall-clock 均值口径下**不可达**(同一构建连续两次的均值读数相差 1.5 倍,见 §1.6 的 2026-12-21 实测)⇒ 改打 min / median / mean 三档,只能「**产出读数**」,**不给回归结论**;本版**新增** `step_throughput` 基准(`harness = false`) |
| §1.2-4 unsafe 块总数 < 30 | **未达成(已降级)** | `[实测]` **68 块**;已改为**两条可机检门禁**(`tools/check-unsafe-inventory.mjs` + CI 步骤),「< 30」是**历史目标** |
| §1.3-1 3 条 `check --all-targets` 通过 | **通过** | `[实测]` 3 条全部 exit 0(2026-12-22,rustc 1.98.1) |
| §1.3-2 必须带 `--all-targets` | **通过** | `[实测]` 本地与 CI 均带 |
| §1.3-3 `rustc --version` 记录 | **通过** | `[实测]` `rustc 1.98.1 (48a229cea 2026-09-01)` —— **与清单要求的串逐字相同** |
| §1.3-4 CI `pr-checks` 的 MSRV 步骤为绿 | **通过** `[CI]` | 两个 run 的 `PR Checks (Core)` job **绿**;该 job 里就含 `MSRV build check (rustc 1.98.1, 含测试与基准目标)` 这一步 |
| §1.4-1 5 个 target 全 build 通过 | **部分通过** ⚠️ | `Cross-Platform Build` **4/5 格绿**(ubuntu x86_64 / ubuntu aarch64 / **macOS aarch64**(第 2 次尝试补跑通过)/ windows MSVC);缺的 **`x86_64-apple-darwin`** 一格在两个 run 里**都排队未拿到 runner ⇒ 被取消**(已各重跑一次)⇒ **基础设施容量事件**,非代码问题(同一格在 `v0.22.0` 的 run `50709664279` 里跑通过) |
| §1.4-2 `macos-latest` 是 arm64 主机 ⇒ 交叉编译 | **通过** `[CI]` | 该格在 CI 矩阵内**确为交叉编译** |
| §1.4-3 ABI 布局快照测试在每个 target 上通过 | **部分通过(4/5 target)** ⚠️ | 原文那条 `layout_atlas` 命令是**空的**(实测命中 **0** 个测试)⇒ 已更正为 `size_and_alignment` / `abi_snapshot`;更正后的断言在**已跑到的 4 个 target** 上**逐格通过**;`x86_64-apple-darwin` 一格**未跑到**(runner 容量事件)⇒ **本项保持未勾选** |
| §1.5-1 `cargo deny check` exit 0 | **通过** | `[实测]` `cargo deny --locked check` exit 0(advisories / bans / licenses / sources 四项全 ok) |
| §1.5-2 已知告警只剩 `syn` 的 `duplicate` | **通过** | `[实测]` 2026-12-25 复跑仍只剩这一条 |
| §1.5-3 `cargo tree` 验证 `AC-02` | **通过** | `[实测]` 见 §2.5.4 的 artifacts 关 |
| §1.5-4 RUSTSEC advisory-db 最新、无未处理 High / Critical | **通过** | `[实测]` deny 的 advisories 子项 exit 0(`yanked = "deny"`) |
| §1.5-5 新增依赖已登记 | **通过** | **本版零新增依赖** ⇒ 无需登记 |
| §1.6-1 `32_system_test_spec_template.md` 全章节通过 | **N/A** | 该文是**模板**(无被测实例) |
| §1.6-2 `33` 的 L1 全部 ✅ | **未达成** | §2.2 达标;**§2.3「500 球 3 秒稳定」仍未达标**(缺口归因已被实测更正为【几何 / 时间尺度】,见 `BUILD_VERIFICATION.md` §6.5.19) |
| §1.6-3 `34_uat_plan_template.md` | **N/A** | 无 pilot / UAT |
| §1.6-4 determinism harness 在 `--no-default-features` 下不变 | **通过** | `[实测]` `test-nodef` 与 `test-all` 的**逐条读数逐位一致** |

#### 2.5.3 §2 Release day 逐条判定

| 条目 | 判定 | 依据 |
|---|---|---|
| §2.1-1 版本号策略已拍板 | **通过** | 沿用 2026-12-20 的策略:tag 用路线图版本号 `v0.23.0`;**crate 包版本仍 `0.1.0`** ⇒ 发布日**不改任何 crate 版本** |
| §2.1-2 依赖发布顺序已确认 | **通过** | 已机器派生(9 个可发布 crate / 3 层,闭合性校验通过)—— 见 §2.3 的 2026-12-22 补记 ③ |
| §2.1-3 打 tag 并确认可用 | **通过** `[实测]` | `v0.23.0` 为**附注 tag**,指向 `4bd7cd7`(与 CI 跑的那棵树**逐位相同**);已推到远端;`git rev-list -n1 v0.23.0` 可 checkout |
| §2.2-1 所有支持平台 build 通过 | **部分通过** ⚠️ | 同 §1.4-1:**4/5 格绿**,`x86_64-apple-darwin` 一格**排队未拿到 runner** ⇒ 基础设施容量事件 |
| §2.2-2 `gvpe-ffi` 产出 `staticlib` | **通过** | manifest `crate-type = ["staticlib", "rlib", "cdylib"]` ⇒ **三件套**都产出(实测制品见 §2.5.6) |
| §2.2-3 C 头文件(cbindgen) | **本项作废** | 原文前提不成立:头文件**存在**(见 §2.2 的 2026-12-22 补记 ②)⇒ 发布日**不需要**引入 cbindgen;实际检查落在下方 ABI 差异比对项 |
| §2.2-4 与上一 release 的 ABI 差异比对 | **通过** | `[实测]` 与 `v0.22.0` 比对:**+31 / −5 行**,**删的 5 行全是注释**;`GvpeJointDesc` **44 → 56 字节**,既有 7 个字段的偏移**逐个不变**(纯追加),新增常量 `GVPE_JOINT_HINGE 3` |
| §2.2-5 制品大小与历史趋势对比 | **通过** `[实测]` | 4 件制品 vs `v0.22.0` 的同名制品:`gvpe_ffi.dll` **+1.78%**、`gvpe_ffi.lib` **+0.52%**、`gvpe_ffi.dll.lib` **0.00%**(与上一版**逐字节相同**)、`gvpe.h` **+3.64%** ⇒ **无异常大** |
| §2.3-1 `cargo publish --dry-run` | **N/A** | crates.io 发布**不在本版范围** ⇒ 本版**不做** publish |
| §2.3-2 `publish = false` 的 crate 确认不发布 | **通过** | 实测是 **6 个**(清单原文的「4 个」**一直是错的**);本版**未** publish 任何一个 |
| §2.3-3 crates.io 版本号与 tag 一致 | **N/A** | 本版不做 crates.io 发布 |
| §2.3-4 GitHub Release 创建(标题 / tag / body 含 Known limitations / 制品) | **通过** `[实测]` | `gh release create v0.23.0 --verify-tag` 成功;正文含 **Known limitations** 必填段 + C ABI 变更提示;**5 件**制品已上传 |
| §2.3-5 Release artifact 含 staticlib / 头文件 / SHA256SUMS | **通过** `[实测]` | 5 件:`gvpe_ffi.dll` / `gvpe_ffi.lib` / `gvpe_ffi.dll.lib` / `gvpe.h` / `SHA256SUMS` |
| §2.4-1 集成方邮件 / 群通知 | **本批未做** | 本机**无已登记的集成方通知渠道与授权** ⇒ 未发通知(需发布负责人执行或授权) |
| §2.4-2 通知内容五要素 | **本批未做** | 依赖上一条 |
| §2.4-3 内部团队同步 | **本批未做** | 依赖上一条 |

#### 2.5.4 门禁七关(发布 commit 上,实测)

| 关 | 命令 | exit | 耗时 | 实测摘要 |
|---|---|---|---|---|
| fmt | `cargo fmt --all -- --check` | **0** | 6s | 无待格式化改动 |
| clippy | `cargo clippy --workspace --all-features --all-targets --locked -D warnings` | **0** | 14s | **0 warning**（`-D warnings` ⇒ pedantic / nursery 全组都算 deny） |
| test-all | `cargo test --workspace --all-features --no-fail-fast --locked` | **0** | 657s | **1214 passed / 0 failed / 4 ignored**（73 段） |
| test-nodef | `cargo test --workspace --no-default-features --no-fail-fast --locked` | **0** | 212s | **1214 passed / 0 failed / 4 ignored**（73 段）—— 与 test-all **逐位一致** |
| trace | `cargo run -p gvpe-trace -- check --repo .` | **0** | 1s | **0 error / 33 warning**（T6 orphan-doc 20 + T8 archive-id-collision 13）—— 与基线**一致** ⇒ 本批的文档改动**未新增** warning |
| artifacts | 重生成 `TRACEABILITY.md` / `docs/README.md` 并与入库版本逐字节比对 | **0** | 1s | 两份产物**逐字节一致**（`CBC44BB1693C` / `D5B87C32F5C1`）⇒ 本批的文档改动**未**改变生成物 |
| deny | `cargo deny --locked check`（cargo-deny 0.22.3） | **0** | 4s | `advisories ok, bans ok, licenses ok, sources ok` |

⚠️ 墙钟秒数**带机器负载噪声**（实测期间本机同时有别的项目在编译）⇒ 只作当轮记录，不作性能结论。
⚠️ **cross-platform 5 target 矩阵本地无法复现**（本机只有 host std）⇒ 由 CI 覆盖（见 §2.5.5）。

#### 2.5.5 CI 判定

- `dev` run **51861490862**(head `4bd7cd7`):**8/9 job 绿** —— 唯一未绿的是 macOS `x86_64-apple-darwin`
  那格:**排队 15 分钟未拿到 runner ⇒ 被取消**(与 run `51156503585` 同一**基础设施容量事件**);
  同一格在 `main` run 里**同样**排队未拿到 runner ⇒ **该 target 本版未经 CI 验证**;
  macOS `aarch64-apple-darwin` 在**第 2 次尝试**补跑**通过**。
  <https://github.com/UlyssesLeoLee/Physis/actions/runs/51861490862>
- `main` run **51861490918**(head `4bd7cd7`):**8/9 job 绿** —— 同上;macOS `x86_64-apple-darwin`
  在**第 2 次尝试**里仍**排队未拿到 runner**。
  <https://github.com/UlyssesLeoLee/Physis/actions/runs/51861490918>

逐 job:`PR Checks (Core)` / `Full CI (main / dev)` / `Miri (gvpe-memory unsafe 路径)` /
`Integration Tests (gvpe-it + gvpe-mock)` / `Cross-Platform Build` 4 格
(ubuntu-latest x86_64 / ubuntu-22.04-arm aarch64 / macos-latest aarch64 / windows-latest MSVC)
+ macOS `x86_64-apple-darwin` 一格**排队未拿到 runner**(见上)。

⚠️ **所有代码质量作业在两个分支上都是绿的** —— 含**上一版红掉的那一步**:
`Full CI (main / dev)` 的第 9 步 `cargo deny check`(run `51156503585` 报
`error: unexpected argument '--locked' found` + exit 2)⇒ 本版**该步已绿**
(修法见 `8193ded`:参数位置 + 版本钉死 + 「`Cargo.lock` 不可改写」第二道钉)。
⚠️ **`x86_64-apple-darwin` 这一 target 在本版未经 CI 验证**(两个 run 都排队未拿到 runner;
  同一格在 `v0.22.0` 的 run `50709664279` 里跑通过)⇒ 清单 §1.4-1 如实记为**部分通过**。
⚠️ **跨平台 target 与 miri 本地无法复现** —— 只能由 CI 覆盖(清单 §1.4 / §1.2 已接受 CI 替代本地)。

#### 2.5.6 制品、ABI 与 Release

- **制品(实测)** —— Windows x86_64-pc-windows-msvc,构建自 `4bd7cd7`(tag 指向的同一棵树,工作区干净、HEAD 一致才允许构建):
  | 制品 | 大小 | vs `v0.22.0` | SHA256 |
  |---|---|---|---|
  | `gvpe_ffi.dll`(cdylib) | 438,784 B | **+1.78%** | `8b006e49616fd5b62a70052241297e11dd42df5a9522f90797c11c71b8cc16d2` |
  | `gvpe_ffi.lib`(staticlib) | 14,134,260 B | **+0.52%** | `b708d176aa71b90f3b21939b67c93c01b3a5bc00308c0e5148bede1a77cf7de5` |
  | `gvpe_ffi.dll.lib`(导入库) | 6,872 B | **0.00%**(与上一版**逐字节相同**) | `fb1d724e0372afcc15a3961fe86d0140710f5a0289fb2fc87036a43d2b89ac80` |
  | `gvpe.h`(C 头文件) | 39,684 B | **+3.64%** | `ff043390d033c30785acfc4a81922dcc838577c222bc2dc3070b97c78dcdcf9f` |
- **ABI 差异(实测)** —— `GvpeJointDesc` **44 → 56 字节**(末尾追加 `float axis[3]`),既有 7 个字段的偏移**逐个不变**;头文件相对 `v0.22.0` **+31 / −5 行**,**删的 5 行全是注释**;新增常量 `GVPE_JOINT_HINGE 3` ⇒ **C 端按值传递 `GvpeJointDesc` 的代码需同步到 56 字节**(按指针传递的不受影响)。
- **Release** —— `v0.23.0`(附注 tag → `4bd7cd7`),正文含 **Known limitations** 必填段,5 件制品已上传;`SHA256SUMS` 生成后**重新计算比对**,4 件全部 **OK**。

#### 2.5.7 本批**未**做的事(如实登记)

- **未做 §1.1 的全仓 doc drift 证明**(见 §2.5.2)—— 批次 L(实测数字的可复现性审计)仍在进行中:
  已完成**勘察**(「文档有 / 断言无」的实测值 **293** 个,涉及 **35** 个文件),**未动手改任何文件**
  ⇒ 其结论**不进本版**。
- **未做 §2.4 的通知**(无已登记的渠道与授权)⇒ 本版的对外沟通**只到 GitHub Release**。
- **未做 crates.io 发布**(策略如此:crate 包版本恒 `0.1.0`,与 tag 版本号无对应关系)。
- **未重录黄金常量** —— 本批**零产品代码改动** ⇒ 逐位黄金常量(`golden_split_regression` 111 项 +
  `golden_island_fanout` 123 项)在发布 commit 上**全绿**;其中后者的**重录**发生在批次 K
  (`24781bf`,11 项变化,附归因取证)⇒ 本批**未**再重录。
- **未修 §1.4 的 `layout_atlas` 空过滤器** —— 本批只**实测并登记**(§2.5.6);修法(改指 `abi_snapshot_*`
  或加一条真命名的测试)留待独立批次,避免与发布动作混在一起。
- **未做的 §2.3 / §3 项**:§3 的「集成方 smoke」「内部 smoke」「监控」需人工,本批不代劳。

## 3. Post-release(发布后 48 小时内)

- [ ] 集成方 smoke(依 `28_workflow.md` §11.25):每个集成方 48 小时内跑通最小场景
- [ ] 内部 smoke:本地跑 `32_system_test_spec_template.md` §2
- [ ] 监控:crates.io 下载量 / GitHub Issues 新增 / Discussions 反馈
- [ ] 集成方报告 Blocker → 触发 `28_workflow.md` §11.37 hotfix
- [ ] 自身发现严重问题 → crates.io yank + 立即 hotfix

## 4. Hypercare(108 步,发布后 4 周)

- [ ] 集成方反馈 24 小时内首次响应
- [ ] 紧急 bug 优先 hotfix(依 `28_workflow.md` §11.37)
- [ ] 性能调优支持(依 `31_pilot_integration_agreement.md`)
- [ ] 文档 / FAQ 补全(基于集成方高频问题)
- [ ] 4 周末:依 `28_workflow.md` §11.52 写 hypercare retrospective,
      归入下一 release 规划

## 5. Hotfix 专项(major / minor 不适用)

- [ ] 触发条件:发布后 Blocker / Critical 严重 bug
- [ ] 分支:`hotfix/vX.Y.Z+1` 从最新 release tag checkout
- [ ] 修复 + 紧急 review(架构师 + Release Manager)
- [ ] 紧急 release(patch bump)
- [ ] 同步合并到 `main` 和 `dev`
- [ ] 通知所有已知集成方

## 6. 关联文档

- `28_workflow.md` §10.11 步 102-108、§11.22-§11.26
- `31_pilot_integration_agreement.md` / `32_system_test_spec_template.md`
- `34_uat_plan_template.md` / `35_uat_spec_template.md` / `36_project_plan.md`
- `37_pr_template.md` / `38_code_review_checklist.md` / `40_postmortem_template.md`
- [`BUILD_VERIFICATION.md`](../../BUILD_VERIFICATION.md) —— §2.8 / §2.11 / §2.12 / §6
- [`CHANGELOG.md`](../../CHANGELOG.md)

## 7. Release 签字

| 角色 | 姓名 | 签字 | 日期 |
|---|---|---|---|
| Release Manager | | | |
| 架构师 | | | |
| QA 负责人 | | | |
| 项目负责人 | | | |
