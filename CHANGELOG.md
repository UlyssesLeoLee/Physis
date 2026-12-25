# Changelog

本文件记录 Physis(GVPE)所有值得注意的变更。

格式遵循 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/),
版本号遵循 [语义化版本](https://semver.org/lang/zh-CN/)。

## 关于版本号与日期(重要)

- **2026-12-20 起本仓库开始用 git tag 作为发布点**。首个发布版本为 `v0.22.0`
  （路线图版本号）。此前 `git tag -l` 实测输出为空，故"尚无已发布版本"的状态到此结束。
- 版本号策略（`BUILD_VERIFICATION.md` §6.2 记录的两套编号并存问题）**已于 2026-12-20 拍板**：
  **git tag 与本文件的版本节采用路线图版本号**（v0.x）；**crate 包版本维持 `0.1.0` 不动**。
  —— 由此，**crates.io 发布不在 v0.22.0 的范围内**；`cargo install gvpe-math` 装到的仍是
  `0.1.0`，与文档所述能力阶段不一致的问题**依然存在**，留待独立批次处理。
- 本文件**不预填发布日期与发布版本号**；版本号只在发布当天随 tag 一并落定并回填。
- 条目内容取自 git 提交历史,括号内为 commit 短 sha 便于追溯。

## [Unreleased] — 待发布

> v0.23.0 之后的新变更写入本节。

## [v0.23.0] - 2026-12-25

> 本版 = `v0.22.0`（2026-12-20）之后的 **12 个 commit**（`8193ded` … `24781bf`）。
> 本节条目**未**逐条内嵌 commit 短 sha ⇒ 下表集中登记「commit ↔ 条目」对照，
> 便于按 commit 追溯每一条变更（仓规见本文件头部「条目内容取自 git 提交历史」）。

| commit | 摘要 | 本节条目 |
|---|---|---|
| `8193ded` | CI 的 `cargo deny check` **参数位置**修掉（CI 首跑即红的真缺陷） | Fixed |
| `ea41632` | `Hinge` 铰链关节落地 + 修两条真缺陷（关节相连体互撞 / 关节行被误判成摩擦行） | Added / Fixed |
| `b300bea` | 发布日清单 §2 的五处「文档声称 ≠ 现状」更正 + 头文件 ↔ ABI 一致性门禁 | Fixed |
| `bc62bd4` | 行内块 Jacobi → 真 Gauss–Seidel（关闭「多关节链(3+ 体)失稳」） | Fixed |
| `2061761` | 4 段 doc 示例从「画出来」变成「真能跑」+ 房规复验记录 | Fixed |
| `90a6628` | 性能读数口径收紧（`+13% ~ +33%` → 「约 +13%」）+ 基准加负载无关锚点 | Changed |
| `334f6dc` | 消除文档漂移 —— 15 处追认句 + 测试计数按实测刷新 | Fixed |
| `bd1ffdc` | 生产路径接入阻尼（关闭「求解路径无阻尼」） | Fixed |
| `aa85eb0` | 窄相跳过「两端都静态」的候选对（关闭「静态体相接 ⇒ 整帧 step 失败」） | Fixed |
| `cb54e63` | §2.3「500 球 3 秒稳定」缺口的**归因**被实测更正（证伪「缺的是阻尼」） | Fixed |
| `2666a00` | 推翻批次 I 的「能量注入」结论 + 新登记 `gvpe-solver` `KNOWN_GAPS` #4 | Fixed / Changed |
| `24781bf` | 把 `friction_mu` 接到求解器（关闭「死旋钮」）+ 重录 123 个逐位黄金常量 + 连带关闭 `KNOWN_GAPS` #10 | Fixed / Changed |

### Added

- **L1 核心场景的可执行锚点** `crates/gvpe-runtime/tests/l1_scenarios.rs`
  (3 条通过 + 2 条 `#[ignore]`)。`33_typical_game_scenarios.md` §2 的 5 个 L1
  场景此前**没有一个**被完整覆盖,本轮把两个「只差规模」的场景补成了真锚点:
  - **§2.2 Box Stack 10 达标** —— `l1_box_stack_10_is_stable_for_five_seconds`:
    10 层堆叠、600 帧 @ `dt = 1/120`(5 秒),实测 **10/10 层 `Sleeping`**、
    水平漂移 **0**、静止高度误差 `-8.2e-5`(底层)→ `-4.52e-4`(顶层 ≈ 0.45 mm)。
    配置与既有 4 盒堆叠测试**完全相同**,只把规模从 4 层扩到 10 层。
  - **§2.3 Sphere Pile 500 兑现一半** —— `l1_sphere_pile_500_prunes_and_stays_healthy`:
    宽相剪枝有效(实测候选对 **5238 / 124 750 = 4.20%**)、数值健康
    (发散回滚 / 限速 / 分区退回**全 0**)、不穿出容器、无 `NaN`。
    但「**稳定 3 秒**」**未达标**(3 秒末仅 **66/500** 入睡、最大速度 1.8913 m/s),
    该期望以 `#[ignore]` 的用例**保留** —— 不假装通过,也不挡 CI;
    求解器收敛能力改进后 `cargo test -- --ignored` 会立刻报出「到了没到」。
- **帧步进吞吐基准** `crates/gvpe-runtime/benches/step_throughput.rs` +
  `gvpe-runtime/Cargo.toml` 的 `[[bench]]`(`harness = false`)。
  在此之前,整个 workspace **没有任何 crate 声明 `[[bench]]`** ⇒
  `39_release_checklist.md` §1.2 的「`cargo bench` 与上 release 对比」是**空门禁**。
  `harness = false` 是因为 cargo 内置 bench harness 的 `#[bench]` 只在 nightly 可用,
  而本仓工具链钉死在 stable `1.98.1`;**不引入 criterion、不新增任何依赖**
  ⇒ 不动 `16_dependency_license.md` 矩阵、不给 `cargo deny` 增加许可面。
  每项打印 **min / median / mean** 三档。
- **unsafe 清单一致性校验器** `tools/check-unsafe-inventory.mjs`(Node,跨平台)。
  按固定口径(workspace 成员的 `crates/*/src/**`,排除 `tests.rs` 与 `tests/`)
  枚举 `unsafe` 块 / `unsafe fn` / `unsafe impl`,与
  `docs/04_detailed_design/62_unsafe_inventory.md` 里的机读基线块比对,
  并检查每个 unsafe 上文 8 行内是否有 `SAFETY:` 注释;不一致即 exit 1。
- **CI 新增门禁**(`pr-checks` 与 `full-ci` 各一份):
  `cargo clippy --workspace --all-features --all-targets -- -D clippy::undocumented_unsafe_blocks -D clippy::missing_safety_doc`
  + `node tools/check-unsafe-inventory.mjs --repo .`。
  这两个 clippy lint 属 **restriction 组、默认 allow**,全局的
  `RUSTFLAGS="-D warnings"` 拦不住它们,必须显式 `-D`。
- **CI 新增 job `Miri`**(ubuntu,仅 main / dev):`cargo +nightly miri test -p gvpe-memory --lib`。
  此前 `62_unsafe_inventory.md` §4 声称「CI 必跑 miri」,但 `ci.yml` 从不跑 miri。
- **本地门禁新增 `deny` 关** `tools/verify-gates.ps1`:跑 `cargo deny --locked check`
  —— 与 CI `Full CI` 第 9 步**同一条命令**。此前本地门禁**没有**这一关,
  而 CI 那条命令的**参数位置**写错了(见下方 Fixed 段)⇒ push 前
  **没有任何一道本地门禁能发现它**。
  cargo-deny 未安装时**跳过**而不是失败(工具缺失 ≠ 门禁红,但会打印清楚);
  并带第二道钉 `git diff --exit-code -- Cargo.lock`。
  **变异对照实测**:把该关的命令改回错写法后重跑,门禁如实报 `deny = 2`、脚本 exit 1
  ⇒ 这一关确实能拦住它要拦的那类缺陷。
- `62_unsafe_inventory.md` **追加 §10**:实测基线(块 68 / `unsafe fn` 8 / `unsafe impl` 20)、
  逐文件登记与不变式分类(A–F 六类)、§2 原文 9 条与现实的逐条对照表、
  §3「< 30」偏差的原因分析与替代门禁建议、§4 miri 矩阵的真实状态、
  miri 抓到的 `Arena` UB 全文与修法。
- **`Hinge` 铰链关节**(v0.23 新增)—— `33_typical_game_scenarios.md` §2.4
  Jointed Pendulum 的**能力缺口**关闭:
  - `gvpe_constraint::JointKind::Hinge` = **3 条点行 + 2 条垂直于铰链轴的角行**
    —— 角行原语本就支持**任意轴** ⇒ **未改求解器**。
    铰链轴在 **body A 局部系**(随 body A 旋转 = 标准关节语义);
    零向量 / 非有限即退化(`MIN_AXIS_LEN_SQ = 1e-12`),
    runtime `add_joint` 报 `RuntimeError::InvalidJoint`。
    `JointKind::Hinge` **追加在枚举末尾**(变体顺序是契约)⇒ 既有黄金常量不受影响。
  - C ABI:`GVPE_JOINT_HINGE = 3`;`GvpeJointDesc` 的 `axis: [f32;3]`
    **追加在末尾** ⇒ 结构体 **44 → 56 字节**,**既有字段偏移逐个不变**
    ⇒ 既有 C 集成方的源码与二进制布局不受影响。
  - **不做角度限位**(限位角需要相对朝向才能算)⇒ 登记为已知限制。
- **关节相连的两个体不参与彼此碰撞**(业界标准做法:PhysX `disableCollision` /
  Bullet `noCollisionConnected`)。此前端对端相连的两段 box 在枢轴处**必然互相
  穿模** ⇒ 「接触禁止穿透」与「关节要求锚点重合」在枢轴处是**互相矛盾**的两条
  约束 ⇒ 求解器来回拉扯 ⇒ 场景发散。
  **实测**:修前 §2.4 场景**第 1 帧**就把枢轴拉开 `1.76e-1 m`、3 帧内
  `worst_pivot_gap = 5.24e11 m`;修后同一场景 `contact_manifolds = 0`、
  枢轴间隙稳定在 `8.5e-4 m`、摆动正常。用 `Point` 关节替换**逐位相同**
  ⇒ 真因是接触、不是铰链角行。
- **`crates/gvpe-runtime/tests/hinge_joint.rs`**(7 条)—— 铰链的**三条语义承诺**
  (锁住面外两个角自由度 / 放开绕轴那一个 / 枢轴始终重合)+
  关节相连体不互撞及其生命周期(删关节后恢复碰撞)+ 正向对照。
- **`crates/gvpe-runtime/tests/l1_scenarios.rs` 的 §2.4 正锚点**
  `l1_jointed_pendulum_swings_in_a_plane`(600 帧):实测最大枢轴间隙
  `0.0021857023 m`、**面外偏移与面外角速度恒 `0`**、总能量漂移 `0.172 J`
  (锚点口径 `|E(t) - E(0)|`)、`contact_manifolds = 0`、发散回滚与限速**全 0**。
- **C 头文件 ↔ Rust ABI 的一致性门禁** `crates/gvpe-ffi/tests/header_abi_sync.rs`
  (4 条,随 `cargo test --workspace` **自动进 CI**,无需新增 CI 步骤)。
  `include/gvpe.h` 是**手工维护**的(该 crate **没有** build script、**不走**
  cbindgen)⇒ 此前**没有任何机制**保证它与 Rust 侧不漂移:既有的 `tests/abi.rs`
  钉的是**Rust 侧**的布局快照,**头文件那一侧完全没被钉** —— 两边各钉各的,
  中间那段没人管。
  本门禁把头文件**解析**出来,按 **C 的对齐规则**算出 9 个结构体的
  尺寸 / 对齐 / **逐字段偏移**,与 Rust 侧 `size_of` / `align_of` / `offset_of!`
  逐项比对(**字段名与顺序也必须两侧逐个相同**),并比对 **22 个** `GVPE_*`
  整型常量(含 `(1 << n)` 形态的 flag);另有一条**解析器自身的非空洞检查**
  —— 否则解析器一旦因头文件格式变化而悄悄返回空集,比对会空洞地全绿。
  **为什么值得**:头文件是 **C / C# / Unity / Unreal 集成方唯一的 ABI 依据**;
  两侧不一致的症状是**运行时的内存踩踏**(C 端按 44 字节写、库按 56 字节读),
  而这类问题在 **Rust 侧的所有测试里全绿**,只在真实集成时才炸。
  **变异对照实测**:头文件里删掉 `float axis[3];` ⇒ 报「C 侧 **44** vs Rust 侧 **56**」;
  把 `float rest_length;` 改成 `double rest_length;`(**字段数不变**)⇒ 报
  「C 侧 **64** vs Rust 侧 **56**」⇒ 它抓的**不只是字段数**,是真的按 C 对齐规则在算布局。

### Fixed

- **求解器形态修复后的文档漂移消除** —— 求解器形态归位批关闭了能力缺口 #14
  「多关节链(3+ 体)失稳」,但那一批只同步了**修复记录本身**,更早批次留下的
  旧陈述**没被回头处理** ⇒ 那些旧陈述在写下时是当时正确的,GS 修复落地后却
  变成了**事实性错误**:状态类(「#14 —— **开放**」「多关节链只是条件稳定」)、
  机制类(「等质量那一档由 `#[ignore]` 特征化测试钉住当前行为」—— 那条测试
  **已翻转**成守护测试,`--ignored` 集合里已经没有它)、
  依据类(「锚点取 `m2/m1 = 0.5` 是因为落在稳定窗口中部」—— **「稳定窗口」
  这个概念本身不存在了**)。
  同类问题还有**计数类**的:「`l1_scenarios.rs`(3 条通过 + 2 条 `#[ignore]`)」
  已过期 ⇒ 实测该文件现有 **7 个** `#[test]`(即 **5 通过 + 2 ignored**);
  这一条的来源是**批次 A / C** 增删测试,与 GS 修复无关。
  本批按「**追加不改写**」就地追加 **15 处**追认句(5 个文件),并用
  **机械化校验**证明「既有字符零改动」(逐 hunk 断言「删除行 ⊆ 新增行
  (子序列)」⇒ 5/5 行修改全部通过、纯删除 0 处);另做全仓**漂移审计**
  (8 个旧口径关键词扫**既有内容**、**77 处**命中逐条判定)⇒ **0 处未标记漂移**。
  逐条见 `BUILD_VERIFICATION.md` §6.5.14。
- **4 段 doc 示例从「画出来」变成「真能跑」** —— `crates/gvpe-core/src/descriptor.rs`
  (2 处)、`crates/gvpe-core/src/marker.rs`、`crates/gvpe-shape/src/shape.rs`。
  这 4 段此前标着 `ignore` 且**从不编译**:实测报 `E0422 InitialTransform` /
  `E0433 BodySpec` / `E0425 dummy_transform`(引用了一个**根本不存在的函数**)/
  `E0405 PkqEntity`,而 `gvpe-shape` 那段还访问了 `ShapeHandle` 的**私有字段**
  `.0`(`pub(crate)`)⇒ 读者复制到编辑器里得到的是**跑不起来的代码**。
  本批把它们改写为**可编译可运行**的示例并**去掉 `ignore`** ⇒ 进入正常
  `cargo test` 的守门面;`marker.rs` 里「编译期阻止混用」这句口头承诺另用 rustdoc
  `compile_fail,E0277` 钉成**可执行断言**(实测变异:改成合法调用后该用例
  **由绿变红**)。
  **连带效果**:房规复验命令 `cargo test -- --ignored` 不再被这 4 段的常驻编译错
  淹没 ⇒ 剩下唯一的红是**已登记**的能力缺口 #13(实测入睡数 **66/500**,
  与基线逐位相同 ⇒ §2.3 文档里的读数仍然有效)。
  归属:`git show --stat bc62bd4` 显示求解器那一批**未触碰** `gvpe-core` /
  `gvpe-shape` ⇒ 这 4 段的失败**先于**该批存在,不是它的回归。
  **(2026-12-24 追认:上面那句「剩下的红是能力缺口 #13」已过期)** —— `#13`
  (求解路径无阻尼)已于 2026-12-23 **关闭**;§2.3 那条**至今仍红**、读数
  **66/500** 仍**逐位有效**,但**归因已更正** —— 不再是「无阻尼」,而是
  **接触求解器的残余抖动**(实测:阻尼系数单变量扫描最多只到 **127/500**)
  ⇒ 现登记为 `KNOWN_GAPS` **#15**,详见 `BUILD_VERIFICATION.md` §6.5.18 与
  `33` §9.10。

- **求解器形态:行内「块 Jacobi」→ 真 Gauss–Seidel** —— 关闭 `gvpe-runtime`
  `KNOWN_GAPS` #14「多关节链(3+ 体)失稳」。
  **根因**:`gvpe-solver` 的 `solve_rows` 行内循环里,一行解出来的冲量**只累加进
  scratch、当轮不改速度** ⇒ 同一轮迭代里**所有行看到同一份速度** ⇒ 这是
  **块 Jacobi**。而**三处文档一致地声称是 GS**:
  `docs/04_detailed_design/17_detailed_design.md` §6 参考实现明写
  `apply_impulse(state, &rows[i], applied);   // 即座に速度へ反映（Gauss-Seidel, Jacobi ではない）`,
  `gvpe-solver` 与 `gvpe-runtime` 的模块文档也都写着「按行序做 Gauss–Seidel 扫描
  (行序即语义)」⇒ **三处文档一致,只有实现是 Jacobi**。
  **触发路径**:链上「中间体同时被两组关节行耦合」,同轮里两组的修正按同一份
  (过时的)速度各算各的 ⇒ 互相打架 ⇒ 振荡发散。2 体关节、单杆单摆不耦合 ⇒ 一直稳定。
  **实测(唯一变量 = 行内是否逐行 flush)**:修前等质量链第 **21** 帧发散、第 **22** 帧
  单帧能量注入 **+15.75 J**、两个枢轴间隙从 `1.2e-3` 跳到 `1.1e-1`(其后逐帧 ×5~10
  指数增长),角速度每帧近乎翻号(周期 ≈ 2 帧);`guard_rollbacks` / `speed_clamps`
  **全程 0** ⇒ 能量由**求解器自身**注入、不是守卫的副作用。修后同一场景 **600 帧
  稳定**:最坏能量漂移 `+0.082 J`、最大枢轴间隙 `4.3e-3 m`、无守卫回滚。
  **修法**:新增 `Solver::flush_row_bodies` —— 行内逐行把本行两个 body 的待施加冲量
  **立刻**落到速度上(语义与「整轮 flush 全部成员」**逐位等价**,代价 O(1));
  每轮开头的整轮 flush 保留(复位成员标记 + 维持「无行 body 的 `-0.0`」既有口径)。
  **代价**:全部既有数值改变 ⇒ `golden_island_fanout` 的 **123 个逐位黄金常量已重录**
  (其中 **11 项**变化;其余 112 项逐位不变)。
  **变异对照**:删掉行内的 `flush_row_bodies` 调用 ⇒ 白盒
  `later_row_sees_impulse_applied_by_earlier_row` **红**(实测 `v_y = 2.0`,块 Jacobi
  会让两行的冲量翻倍)、黑盒 `l1_jointed_pendulum_equal_mass_chain_stays_stable` **红**
  (链又发散)、黄金逐位比较 **红** ⇒ 三道闸门**都能变红**。
  **新增守护测试**:白盒 `gvpe-solver::flush_scope_tests::later_row_sees_impulse_applied_by_earlier_row`
  (最小可证形式:两行同一对体,第 2 行必须看到第 1 行已施加的冲量)+
  黑盒 `l1_scenarios::l1_jointed_pendulum_equal_mass_chain_stays_stable`
  (原 `#[ignore]` 特征化测试**翻转**成守护测试)。
  **两处测试的观测量更正(不是把判据放宽到通过)**:
  (a) `gvpe-ffi` `set_inertia_measurably_changes_spin_response` 原来测**末帧** `ω_z`
  —— 旧读数里 `I = 1.0` 的 `30.70` 是**角冲量过冲**的产物(块 Jacobi 形态的
  副产品),真 GS 下这个过冲**消失**、两档末帧都趋近 0 ⇒ 末帧这个观测量不再敏感;
  改测**落地后第 25 帧**(判据是**耗散速率**:同样大小的摩擦力矩作用在更大的 `I`
  上,角速度变化更小),实测 `0.048253` vs `1.560115` ⇒ 差值 **1.5119**,
  阈值 `1.0` 仍有约 **50%** 余量。
  (b) `gvpe-runtime` `unconnected_touching_bodies_still_collide` 原来查**第 30 帧**的
  `contact_manifolds` —— 这条测的是**静态性质**(关节过滤没误杀无关体),却查了
  **动态**帧 ⇒ 悄悄变成了「接触多快把两体推开」的度量;真 GS 下接触解得更干脆、
  两体 30 帧内已被推开 ⇒ 末帧本就不该有流形 ⇒ 改查**第 0 帧**(两体初始重叠
  `0.1 m`,由构造保证)。
  (c) `gvpe-runtime` `l1_box_stack_10_is_stable_for_five_seconds` 的水平漂移阈值
  `1e-6` → **`3e-4`**(按实测重定):修前漂移是逐位 `0`,真 GS 下是**微米级**的
  落定瞬态残余(顶层实测 `7.5608e-5` m,随层高单调增长,**入睡后逐位冻结**)
  ⇒ 新阈值是实测最大值的 4.0× 余量,仍比「厘米级滑动」小 33×。
  **10/10 入睡与高度误差两条未变**。
  **代价:帧步进耗时 +13% ~ +33%**(实测 `cargo bench -p gvpe-runtime --bench
  step_throughput`,release,取 `min`:`box_stack_10` `0.140 → 0.159` ms、
  `sphere_pile_500` `8.634 → 10.605` ms、`sphere_pile_1000` `22.318 → 28.387` ms;
  本机同时有 3 个别的项目在编译、读数带噪声)。这是**正确性的必要代价**
  (块 Jacobi 在链式场景会指数发散),留下的优化空间(去掉冗余的整轮 flush /
  改成 Box2D 式就地施加)记为**独立批次**。
  详见 `BUILD_VERIFICATION.md` §6.5.11。
  > **2026-12-23 口径更正(上一行的「+13% ~ +33%」原文保留,事实以本块为准)**:
  > 该区间**过宽**。按 A/B **交替 + 轮内顺序互换 + 取 min + 负载无关锚点**
  > (`rows/frame`)重测后:
  > - **最干净的对照** `sphere_pile_100` —— 两版**每帧约束行数逐位相同(1200)**,
  >   ⇒ 差异只可能来自逐行成本 ⇒ **+13.2%**(原登记 +33.0% ⇒ 被负载放大约 2.5×);
  > - `box_stack_10` **+15.5%**(两轮同向,超底噪);
  > - `sphere_pile_500` **两轮反向 ⇒ 不可判定**;`sphere_pile_1000` 方向一致(更慢)
  >   但幅度不可靠(那组读数取自负载波动最大的时段)。
  > ⇒ **登记口径改为「约 +13%(受控对照),大场景未定量」**。
  > **代价的方向成立**(块 Jacobi 在链式场景会指数发散,这是正确性的必要代价),
  > 但**幅度以本块为准**。工具侧已加固:基准每行现多打印 `rows/frame` 与
  > `manifolds/frame`(与机器负载无关),今后性能对比不再只看墙钟。
  > 详见 `BUILD_VERIFICATION.md` §6.5.13。
- **`gvpe-memory` 的 `Arena` 存在真实的未定义行为(UB)** —— 由本轮新接线的
  miri 门禁首次实跑抓出:
  `error: Undefined Behavior: accessing memory based on pointer with alignment 1,
  but alignment 4 is required`(出错点 `crates/gvpe-memory/src/arena.rs` 的
  `ptr.write(val)`)。
  **根因**:底层缓冲是 `Vec<u8>`(元素对齐 1),基址**只保证 1 字节对齐**;
  旧实现只按「缓冲区偏移」对齐,得到的是**相对偏移**对齐的地址,而
  `ptr.write::<T>()` 要求的是**绝对地址**对齐 ⇒ 往未对齐地址写 `T` 是 UB。
  既有测试查不出是因为它比较的是**相对第一个分配的偏移**(`p_u64 - base`)——
  整个缓冲区一起错位时,相对量照样「对齐」。
  **修法**:构造时多分配 15 字节,把可用区起点推进到 16 字节
  (`align_of::<u128>()`)对齐的地址上;`align_of::<T>() > 16` 的类型显式返回
  新增的 `ArenaError::UnsupportedAlignment`。新增两条回归测试
  (绝对地址对齐 + 超限报错)。修后 unsafe 块数 69 → **68**。
  **影响面**:`Arena` 目前只被 `gvpe-memory` 自己的测试使用
  (`gvpe-island` / `gvpe-collision` 的 `KNOWN_GAPS` 明写「未接 `Arena`」),
  属**潜伏的 UB** —— 常见分配器恰好返回 16 字节对齐的块因而不会显形。
- **补齐 54 处缺 `// SAFETY:` 注释的 unsafe**(clippy `undocumented_unsafe_blocks` 实测):
  `gvpe-ffi` 23 / `gvpe-core` 6 / `gvpe-math` 5 / `gvpe-memory` 4 / `gvpe-it` 3 /
  测试目标 13。每处按该处真实不变式逐条撰写,并给 public `unsafe fn`
  补 `# Safety` 文档节。
  —— `crates/gvpe-ffi/src/lib.rs` 文件头那句「所有 `unsafe` 块均有
  `// SAFETY:` 注释」此前**并不成立**,现已成立。
- **`.gitattributes` 补 `*.html` / `*.mjs` / `*.js` / `*.css` / `*.ts` → `text eol=lf`**:
  v9.0 图集自检(`tools/verify-atlas.mjs`)按**字节数**比对交付物,
  而这些扩展名此前没有换行符规则,Windows 检出为 CRLF ⇒ 字节数偏大 ⇒
  自检在 Windows 上**恒 FAIL 2 项(C3)**,而 CI 在 Linux / macOS 上一直绿。
  补规则后本机自检 **RESULT: PASS(全部校验通过)**。
- **CI 的 `cargo deny check` 步骤此前是坏的 —— 首次实跑即红(2026-12-22)**:
  `cargo deny check --locked` 的**参数位置**错了。cargo-deny 的 `--locked` 是
  **顶层全局参数**(help 文案原文 “Assert that `Cargo.lock` will remain unchanged.”)，
  必须写在子命令**之前**;写成 `check --locked` 会被 clap 当成 `check` 自己的参数 ⇒
  `error: unexpected argument '--locked' found` + **exit 2** ——
  门禁在**真正开始检查之前**就死了。触发场景:CI run `51156503585`
  (`Full CI (main / dev)` 的第 9 步;**前 8 步全绿**)。
  **修法**:`cargo deny --locked check`;同时把 cargo-deny 版本**钉死**为 `0.22.3`
  (原写法 `cargo install --locked cargo-deny` 装的是「当时最新」,工具版本随上游发版
  漂移 ⇒ 同一份 `Cargo.lock` 在不同时间可能得到不同结论;**只冻结检查器、不冻结数据** ——
  advisory-db 仍每次实时拉取 ⇒ 新出现的 RUSTSEC advisory 照样命中);
  再加一道与工具版本无关的钉:`git diff --exit-code -- Cargo.lock`。
  本地复现:错写法 exit 2(与 CI 日志同一类错误),修法 exit 0
  (`advisories ok, bans ok, licenses ok, sources ok`)—— 且在**与 CI 同一个
  cargo-deny 0.22.3** 上复现同样 exit 0 ⇒ 修法在 CI 实际使用的那版工具上
  已端到端验证通过。
  详见 `BUILD_VERIFICATION.md` §2.8.4。
- **`gvpe-solver` 把关节行误判成摩擦行 ⇒ 铰链锁不住面外**(2026-12-22 实测):
  `sync_friction_bounds` 的旧判据只有「`rows[i].bias != 0` 且后两行
  `bias == 0`」,**不检查那三行是不是同一个接触组**。而铰链的行序
  `[点行 X, 点行 Y, 点行 Z, 角行 u, 角行 v]` 里**角行的 `bias` 恒为 0**
  ⇒ 两条角行被误判成摩擦行、被刷上 `±μ·|λ|` 的边界 ⇒ 角约束从**双边**
  (`[-inf, +inf]`)被偷偷改成**单边、量级只有摩擦**
  ⇒ **铰链的全部意义(锁住面外两个角自由度)落空**。
  **修法**:判据补上「**只认接触法向行**」—— 接触法向行是**单边**的
  (`lower = 0` / `upper = +inf`,见 `ConstraintRow::contact_normal`),
  而**关节行一律双边** ⇒ 接触场景的既有数值**不变**
  (123 个逐位黄金常量实测未变)。
  **实测**:修前面外自转 `ω_x = 3.0 rad/s` 被留下(≈ `3.0`),
  修后**第 1 帧**即 `0.000000`。
  **白盒回归**:`gvpe-solver` 的 `friction_group_tests`(关节行**永不**被当成
  接触组 + 正向对照:真正的接触组仍要刷摩擦界);
  **黑盒回归**:`hinge_locks_out_of_plane_rotation_with_pivot_misalignment`
  (枢轴 10 μm 级装配失配)—— **变异对照实测**:回退修复后它**变红**
  (`ω_x = 2.953646898`),修复后**第 1 帧即 `0.000000`**。
- **`.github/workflows/ci.yml` 的过时错注**:原注释写「`gvpe-ffi` 不含 `cdylib`」,
  与 `crate-type = ["staticlib", "rlib", "cdylib"]` 不符 ⇒ 已改为准确表述
  (含 `cdylib` —— Unity `DllImport` / Unreal 动态加载需要的产物)。
- **发布日清单 §2 的五处陈述与仓库现状不符**(2026-12-22 实测):
  `39_release_checklist.md` 的 §2「Release day」是**发布当天真正会照着做的那一节**
  ⇒ 里面的陈述不是描述而是**可执行指令**,过时的话会引向**错误动作**。
  实测查出 5 处不符,且其中 3 处**不是本批才漂移的**(`git show v0.22.0` 实测
  在上个 release 就已经是错的):
  ① 「`gvpe-ffi` **不产出 `cdylib`**」—— 实测 `crate-type = ["staticlib", "rlib", "cdylib"]`,
  且 `v0.22.0` 时**已经是三件套** ⇒ 动态库**早就有** ⇒ 发布日**不需要改 manifest**
  (照原文会去动 ABI),而 Unity `DllImport` / Unreal 动态加载**恰恰需要 cdylib**
  ⇒ 不承诺等于少发一件制品;
  ② 「C 头文件 `include/gvpe.h` **不存在**」—— 实测**存在**(39,684 字节,
  上个 release 就已入库)⇒ **不需要**引入 cbindgen,头文件**直接进 artifact**
  (而 §2.3 自己又写着「artifact 包含 C 头文件」⇒ 清单原本自相矛盾);
  ③ 「`publish = false` 的是 **4 个** crate」—— 实测 **6 个**,漏掉的
  **`gvpe-runtime`** 与 **`gvpe-constraint`** 恰是**仿真空间的核心 crate**
  ⇒ 照原文会误去 publish 它们;
  ④ 「版本号**已同步到所有 13 个 crate** 的 `Cargo.toml`」—— 实测 **15 个**仿真 crate,
  且已拍板的策略是「**crate 包版本维持 `0.1.0` 不动**」⇒ 发布日**不需要改版本**;
  ⑤ 「crates.io 上版本号与 tag 一致」—— **前提不成立**
  (crates.io 发布不在当前版本范围内,见本文件「关于版本号与日期」)。
  另**补上清单里两处「需人工核对 / 待办」的空缺**:crates.io 发布顺序改为
  **机器派生**(9 个可发布 crate、3 层、含闭合性校验)、
  「与上一 release 的 ABI 差异」改为**逐行实测结论**(相对 `v0.22.0` 是
  **纯追加**:`GvpeJointDesc` 44 → 56 字节,既有字段偏移**逐个不变**,
  净删的 4 行**全是注释**)。
  清单原文**一律保留**,更正以**追加块**写明「**事实以本块为准**」。
- **求解路径无阻尼 ⇒ 理想摆「最终静止」不可达**(2026-12-23 落地,关闭
  `gvpe-runtime` `KNOWN_GAPS` #13):`gvpe-runtime` / `gvpe-solver` 这条生产路径
  此前**全仓没有任何阻尼参数**(`BodyDesc` 无阻尼字段、`World::step` 不施加阻尼)
  ⇒ §2.4 的理想摆**永远摆下去**。**缺的是阻尼能力,不是铰链能力** ——
  `gvpe-dynamics` 的 `apply_damping` 与 FFI 的 `GVPE_STEP_FLAG_APPLY_DAMPING`
  走的是**另一条**积分路径(FFI 侧的 `BodyState::integrate`),**不经过关节求解器**
  ⇒ 有关节的场景根本用不上它们。
  **修法**:`BodyDesc` 新增 `damping_linear` / `damping_angular`(单位 `1/s`,
  **默认 `0.0`**)→ `World::add_body` 把它搬进 `gvpe_solver::RigidBody`
  (**跟着 body 走**,不另开平行索引表)→ `World::substep` 在 `apply_gravity`
  之后、**约束求解之前**调 `gvpe_solver::Solver::apply_damping`(衰减
  `v *= 1/(1+k·dt)`,与 `gvpe-dynamics` / FFI **同一套语义**)。
  **为什么放在求解之前**:求解器看到的是**阻尼后**的速度 ⇒ 两端阻尼系数不同的
  关节体在子步结束时**约束仍被满足**(放在求解之后会留下残余相对速度,要到
  下一子步才补得回来)。
  **既有数值零变化**:默认 `k = 0` ⇒ 该步是**逐位 no-op** ⇒ **234 个逐位黄金
  常量(123 + 111)全部不需要重录**(实测:黄金回归全绿)。
  **实测(单变量对照,§2.4 同参场景 600 帧)**:不加阻尼时能量守恒(`E` 在
  `-0.092 … +0.179` J 之间周期性振荡、末帧摆锤速度 `1.717004` m/s ⇒ 永不停);
  加阻尼 `k = 2.0` 后能量**单调耗散**到 `-12.274922` J(= 落到最低点的势能、
  动能被耗尽)、末帧摆锤速度 `0.00073444` m/s ⇒ **停在最低点**;最大枢轴间隙
  `9.6955e-4 m`(无阻尼时 `2.1796e-3 m`)⇒ 阻尼**不破坏**关节约束。
  **守门测试**:`crates/gvpe-runtime/tests/damping.rs`(6 条 —— 零阻尼逐位恒等 /
  阻尼使摆停下 / 铰链仍咬合 / **带阻尼场景末帧速度的逐位黄金** /
  **两端阻尼系数不同时的枢轴相对速度** / **入口拒绝负的与非有限的阻尼系数**)
  + `gvpe-solver` 的白盒 `damping_tests`(衰减语义 / 零阻尼逐位 no-op /
  静态体与入睡体跳过 / 负阻尼按无阻尼处理)+ FFI 的
  `world_path_honors_linear_damping`。
  **「施加时机」这条决策有闸门(实测,不是物理论证)**:把阻尼从「约束求解之前」
  挪到「之后」有两个落点 —— ①挪到**积分之后**:位置间隙**逐位不变**(抓不到)
  但枢轴相对速度从 `0.020928219` 涨到 `0.053793713`(抓到);②挪到**求解后、
  积分前**:枢轴相对速度几乎不变(抓不到)但位置间隙变了 1.18 倍(抓到)。
  ⇒ **末帧速度的位模式两个都抓得住** ⇒ 已钉成逐位黄金常量。
  **入口校验**:负的 / 非有限的阻尼系数在 `World::add_body` 处报
  `RuntimeError::InvalidShape`(求解器侧的守卫是 `k > 0.0` ⇒ 负值会被**静默
  当成无阻尼** = 「用户以为设上了、实际没设」)。
  ⚠️ **行为变更(FFI)**:C ABI 的 `GvpeBodyDesc::linear_damping` 此前在 **world
  路径**上被**静默丢弃**(`BodyState` 带着它,但没搬进 world 的 body)⇒ 本批
  接上 ⇒ 设了该字段的 C 端代码在 `gvpe_ffi_step_world` 下**会开始看到阻尼
  效果**(此前完全无效)。**C ABI 结构体未变**(无新字段)⇒ 不破坏二进制兼容;
  **角阻尼 C 侧仍无字段**(留待后续批次)。

- **两个静态体相接 ⇒ 整帧 `step` 失败**(`Err(StepFailed(DegenerateJacobian))`)(2026-12-24
  落地,关闭 `gvpe-runtime` `KNOWN_GAPS` #11):两块静态盒摆成**恰好相切**或
  **互相重叠**时,`World::step` 在**第 0 帧**返回 `Err` ⇒「地面由两块方砖拼成」
  「容器由四块板拼成」「L 形墙用两块拼」这类**完全正常**的场景会让仿真
  **直接停摆**,而错误消息「约束 Jacobian 退化」完全没有指向真正的成因。
  **根因(两处设计相撞)**:① `gvpe-collision` 的宽相 AABB 判据是**包含式**的
  ⇒ 相切即算重叠 ⇒ 进候选对 ⇒ 窄相产流形 ⇒ 产接触行;② `gvpe-solver` 的
  `solve_row` 对「**两端都静态**」的行**刻意不走惰性短路** ⇒
  `effective_mass = 0` ⇒ 按其设计报 `DegenerateJacobian`。
  **修法**:在**运行时**窄相(`gvpe-runtime` 的 `World::narrow_phase`)就**跳过
  「两端都静态」的候选对**(新增私有辅助 `World::both_static`),与
  `joint_linked`(#12 的修法)同款。**求解器侧一个字没动** —— 它的
  「静态+静态 ⇒ 报错」设计原样保留(低层组件无法知道调用方的意图;是
  **运行时**决定「这种对不需要接触」)。
  **既有数值零变化**:黄金场景里的两个静态体相距 20 m ⇒ 本条过滤不产生任何
  接触行 ⇒ **234 个逐位黄金常量一个字节都没改**(实测黄金回归全绿)、
  **无需重录**。
  **守门测试**:`crates/gvpe-runtime/tests/l1_scenarios.rs` 4 条 ——
  `static_bodies_touching_each_other_no_longer_abort_the_frame`
  (**特征化测试翻转**成守护测试并改名,同仓内先例)/
  `overlapping_static_bodies_no_longer_abort_the_frame`(**互穿** 4 m)/
  `static_dynamic_contacts_still_work_while_static_pairs_are_filtered`
  (过滤是**逐对**的:静态-动态接触照常产生)/
  `static_dynamic_contacts_are_not_filtered`(**纯反面钉子**:钉「过滤没有过头」)。
  **变异对照**:删掉窄相里的过滤 ⇒ 实测 **3 条变红**、纯反面钉子仍绿 ⇒
  闸门真的在守这个修复(而不是在测一个空场景)。
  ⚠️ **代价(如实登记)**:静态体**互相穿透**这个「场景搭错了」的信号,从
  「整帧 `Err`」变成「**安静地被忽略**」(取舍理由见
  `BUILD_VERIFICATION.md` §6.5.17.3)。
  **这一条复议了 2026-12-22 的「维持登记不改语义」裁定** —— 该裁定的理由是
  「三条修法**都会**改变既有数值或 API 语义」,而本方案两条都不成立 ⇒
  裁定**前提不复存在**;裁定原文保留在 `BUILD_VERIFICATION.md` §6.5.7.5,
  **最终确认权仍在发布负责人**。
- **§2.3「500 球 3 秒稳定」的缺口归因被实测更正**:不是无阻尼,是接触求解器的
  残余抖动(2026-12-24 实测)。仓库此前把这条缺口归因于「**无阻尼**」
  (`BUILD_VERIFICATION.md` §6.5.12.6 / §6.5.12.1 / `39_release_checklist.md` §1.2
  —— 注:该用例 `#[ignore]` 原因所指向的 `33` §9.6 **只记录「兑现一半」,本身并未把
  缺口归因于阻尼**);批次 G 把阻尼接进生产路径之后,这个假设**必须被实测检验** ——
  检验结果是**否定的**。
  **证伪实测(单一变量 = 球的阻尼系数,其余一律不动,180 帧 = 3 s)**:入睡数
  **66(k=0) → 71 → 76 → 77 → 82 → 103 → 109 → 127(k=64)**,最大残余速度
  **2.4817834 → 0.10086746 m/s**(降 **24.6×**)⇒ **阻尼确实在耗散,但离
  500/500 差得很远 ⇒ 阻尼不是解药**。
  **真阻因(实测)**:600 帧(10 s)、`k = 64` 的时间序列里 `Σ|v|²` 在第 90 帧
  **触底 0.153** 后**回升**到第 420 帧的 **3.498**(23×),最大速度触底 0.060
  后回升并稳在 **0.20 m/s**;低于入睡阈值(0.01 m/s)的球数也从 143 回升到 190
  ⇒ 低速球被**重新加速** ⇒ `frames_below_threshold` 反复清零 ⇒ 永不入睡
  ⇒ **不是耗散不足,是求解器侧的残余抖动**。
  **已排除的候选**:Baumgarte `bias_beta`(默认 0.2)—— `β ∈ {0.05, 0.1, 0.2}`
  三档在 `k = 64` 下曲线**几乎重合**(逐档相差 **< 15%**)⇒ **位置修正不是
  注入源**;而 `β = 0` ⇒ 穿透无从纠正 ⇒ 直接**爆炸**(600 帧末 `Σ|v|²` =
  **369425**、最大速度 **41.93 m/s**、**0/500** 入睡)⇒ 位置修正本身是
  **承重**的,不能靠关掉它来「消抖」。
  **又排除一个候选**:库仑摩擦系数 `friction_mu`(默认 0.3)—— `μ ∈ {0, 0.3, 1}`
  在 `k ∈ {0, 64}` 下 600 帧读数**逐位完全相同**(入睡数、`Σ|v|²`、最大速度
  全部一致)⇒ **摩擦系数在本场景下不是有效旋钮** ⇒ 候选「接触-摩擦耦合」降级;
  本批**未**区分「摩擦界 `μ·λ_n` 恒为 0」与「摩擦行未参与求解」(需白盒读数)。
  **又排除一个候选**:迭代次数 `iterations`(默认 12)—— `iterations ∈ {4, 12, 32}`
  在 `k = 64` 下第 600 帧的 `Σ|v|²` 是 **2.4060 / 2.3079 / 2.2764**、入睡数
  **135 / 136 / 138**(放大 8 倍几乎无影响)⇒ **极限环不是「迭代不够」造成的**;
  正面信息:第 150 帧的 `Σ|v|²` 随迭代次数**单调下降**(0.5813 → 0.4610 →
  0.4382)⇒ 迭代**确实在收敛接触求解**,只是收敛到**同一个能量的极限环**
  ⇒ 该极限环是**结构性的**。
  **新登记**:`gvpe-runtime` `KNOWN_GAPS` **#15**(球堆不收敛),并给出下一步的
  候选方向(接触-摩擦耦合 / 顺序冲量过冲 / 冲量重复计入)。
  **守门测试**:`crates/gvpe-runtime/tests/l1_scenarios.rs` 的
  `l1_sphere_pile_500_damping_reduces_residual_velocity`(守护测试,钉「阻尼确实
  生效」;**变异对照**:撤掉 `Solver::apply_damping` 的调用 ⇒ 变红)+
  `l1_sphere_pile_500_damping_alone_does_not_reach_stable_three_seconds`
  (`#[ignore]` 特征化测试,钉「阻尼不是解药」+「能量触底后回升」)。
  ⚠️ **本批未改任何产品代码** —— 产出是**把一条口头假设换成实测结论**
  (旧口径按「追加不改写」保留 + 追认)。
- **上面那条「§2.3 缺口的真阻因是求解器侧持续注入能量」的归因,已被后续实测推翻**
  (2026-12-25 实测更正;上文原文保留,事实以本条为准)。它**只看了动能** `Σ|v|²`、
  **没算势能** ⇒ 把「球堆沉降 / 铺开」这种**几何过程**误读成了**数值注入**。
  **实测**:球堆的**总能量 = 动能 + 势能**(势能按 `m·g·y` 求和、`g = 9.81`、
  球质量 1.0)⇒ `k = 0` 时 **6045.85**(第 30 帧) → **2009.02**(第 600 帧)、
  `k = 64` 时 **6388.49** → **4824.56**,**两组都单调下降** ⇒ **没有能量注入**;
  `k = 64` 的动能「触底后回升」是**势能 → 动能**的转移(`pe` 6382.83 → 4823.40)。
  **教训(可复用)**:判断「求解器是否注入能量」**必须**看**总能量**。
  **真因更正**:球堆在重力下**向外铺开** —— 水平跨度从 **5.3114 m** 涨到
  **11.5001 m**(= 容器内宽、**撞墙为止**),摊开在第 **180~300** 帧(3~5 秒)之间完成;
  而「3 秒末 500 球全部入睡」要求全部低于 0.01 m/s 达 10 帧
  ⇒ **「3 秒稳定」与「摊开尚未完成」直接冲突** ⇒ **缺口是【几何/时间尺度】的,
  不是【数值】的**。**阻尼让 §2.3 更难达成**(更硬的理由):阻尼移走了驱动摊开的动能
  ⇒ 球堆改走「缓慢压实」(`k = 64` 的跨度 600 帧只到 6.1973 m、仍未撞墙;平均高度
  1.3013 → 0.9834 m **仍在下降**)⇒ 球堆**还在动**。
  **连带作废**:上一条登记的「剩余候选(接触-摩擦耦合 / 顺序冲量过冲 / 冲量重复计入)」
  是围绕「能量注入」设计的 ⇒ 一并作废;**新的下一步方向**:
  (a) 更紧的初始堆积 / 更矮的容器(缩短铺开距离);(b) 判据改成「摊开完成且静止」;
  (c) 若要真正静止,可能需要**滚动阻力**(点接触的库仑摩擦挡不住滚动)。
  **另新登记一条独立的真缺陷**:`gvpe-solver` `KNOWN_GAPS` **#4**「零穿透的承载接触
  拿不到摩擦边界」—— `sync_friction_bounds` 的接触组识别要求「法向行 `|bias| > EPSILON`」,
  而接触法向行的 `bias = -bias_beta · penetration / dt` ⇒ **零穿透 ⇒ `bias == 0` ⇒
  该接触组不被识别** ⇒ 两条摩擦行保持**零宽度**边界(`lower = upper = 0`)
  ⇒ **摩擦冲量恒为 0** ⇒ 该接触**完全没有摩擦**(而**承载着的**接触也可能零穿透
  ⇒ 那时摩擦本该生效却不生效)。实测把这条判据临时去掉 ⇒ 球堆读数会变
  (`Σ|v|²` 第 300 帧 **35.9126 → 35.9218**)但 `friction_mu` 仍**逐位无影响**
  ⇒ 摩擦失效**不是**球堆不收敛的唯一原因,却是一条**独立**的缺陷。
  **修法方向**:接触组识别改用**形状**判据(接触法向行是**单边**的、关节行是**双边**的)
  ⇒ `bias != 0` 这条旧启发式可去掉;**本批未实施**(会改既有数值 ⇒ 需重录黄金常量)。
  **守门测试**:`crates/gvpe-runtime/tests/l1_scenarios.rs` 的
  `l1_sphere_pile_500_total_energy_never_increases`(**守护测试**;钉「总能量单调下降」
  **且**「动能确实回升」两件事)+ `l1_sphere_pile_500_spreads_until_it_hits_the_container_walls`
  (`#[ignore]` 特征化测试,钉「球堆会铺开到撞墙」);
  `crates/gvpe-solver/src/solver.rs` 的
  `zero_penetration_contact_groups_get_no_friction_bounds`(`#[ignore]` 特征化测试,
  钉「零穿透接触组拿不到摩擦边界」;**变异对照**:撤掉 `normal_has_bias` 条件 ⇒ **变红**
  (实测摩擦行下界 `-0.2` ≠ 期望 `0.0`),而同一变异下总能量守护测试**仍绿**)。
  ⚠️ **本批同样未改任何产品代码** —— 产出是**更正一条已被推翻的归因** + 新登记一条
  真缺陷(旧口径按「追加不改写」保留 + 追认)。详见 `BUILD_VERIFICATION.md` §6.5.19
  与 `33` §9.10.9 / §9.10.10。
- **`WorldConfig::friction_mu` 是死旋钮** —— 改了 μ,仿真一点都不变(2026-12-25 实测
  并修复)。`World::new` 构造 `SolverConfig` 时只带了 `iterations` / `bias_beta`,
  **没带 μ** ⇒ 求解器一直用 `FrictionConfig::default()` 的 0.3;而
  `gvpe-constraint` 侧的 `ContactConfig::mu` 只用于「**初始**」摩擦界
  (`μ·|λ_warm|`,而 warm-start 在生产里是 no-op ⇒ `λ ≡ 0`)⇒ **两处 μ 都被绕过**。
  **实测(修法前)**:平地上带初速 `v₀ = 2 m/s` 的**方块**,`μ ∈ {0.0, 0.3, 1.0}`
  三档的 300 帧位移**逐位完全相同** ⇒ 用户改 μ **什么都不发生**。
  **修法**:新增 `gvpe_solver::Solver::set_friction_mu(mu)`(非有限/负值按 `0.0`)⇒
  `World::new` 把 `cfg.friction_mu` 写进 `SolverConfig::friction` ⇒ `World::step`
  **每帧**再同步一次(覆盖 `World::config_mut()` 的运行期改动)。
  **修后实测(方块,300 帧位移)**:μ = 0 → **9.999933 m**(永不停)、μ = 0.3 →
  **0.675964 m**(完全停住,理论 `v₀²/(2μg)` = 0.68)、μ = 1.0 → **0.201563 m**
  (理论 0.204)⇒ **μ 真的是有效旋钮了**。
  **数值变化只发生在非默认 μ 上**:默认 μ = 0.3 **等于**求解器默认值 ⇒ **默认路径**
  的既有数值**逐位不变**(`golden_split_regression` 的 **111** 个逐位黄金常量
  **逐字节未变**);**非默认 μ 的路径数值会变** ⇒ `golden_island_fanout`(场景
  μ = **0.5**)的 **123** 个逐位黄金常量**已重录**(**11** 项变化,下标 32–37 /
  52 / 57–58 / 63–64 ⇒ **全部**落在受摩擦影响的刚体上)⇒ **「234 个逐位黄金常量
  无需重录」这句被证伪**(只对默认 μ 成立);行为变更**只在非默认 μ 上**。
  **守门测试**(新文件 `crates/gvpe-runtime/tests/friction.rs`):
  `friction_mu_actually_changes_the_simulation`(方块位移随 μ 单调变小)、
  `friction_mu_takes_effect_when_changed_mid_run`(运行期改 μ 立即生效)、
  `a_load_bearing_contact_receives_friction_bounds`(黑盒:承载接触**拿到了**
  摩擦界 ⇒ 球被摩擦**转成滚动**;`μ = 0` 对照组**逐位**保持 `v₀ = 2.0 m/s`、零自转)。
  **变异对照**:拆掉 `World::step` 的 `set_friction_mu` **且**拆掉 `World::new` 的
  `friction:` 字段 ⇒ 守护测试**变红**;还原后**仍绿**。
  ⚠️ **连带更正**:上面那条「`friction_mu` **逐位无影响** ⇒ **摩擦系数在本场景下
  不是有效旋钮**」**已被实测证伪** —— 那是**死旋钮**的产物,不是「μ 在本场景下
  不起作用」。准确的说法是「`friction_mu` 当时**根本没接到求解器**」。
  (旧口径按「追加不改写」保留 + 追认;详见 `33` §9.10.11。)
- **`gvpe-solver` `KNOWN_GAPS` #4「零穿透的承载接触拿不到摩擦边界」按「前提被
  实测证伪」关闭** —— 那条缺口的**代码机制**是真的(`sync_friction_bounds` 认接触组
  要求法向行 `|bias| > EPSILON`,而 `bias = -bias_beta · penetration / dt` ⇒ 零穿透
  即 `bias == 0` ⇒ 该接触组不被识别 ⇒ 摩擦行保持**零宽度**边界 ⇒ 摩擦冲量恒 0),
  但它依赖的**前提**「**承载着的**接触也可能零穿透」**实测不可达**(识别阈值
  `EPSILON·dt/bias_beta` = **2.484e-9 m**):静止球稳态穿透 **8.3240867e-4 m**;
  §2.3 的 500 球堆 300 帧 × 4 子步累计 **636513** 个接触点、**漏判 0 个**、
  穿透**精确为 0** 的 **0** 个;`bias_beta ∈ {0, 0.05, 0.2}` 三档各 80 个接触点
  每档只**漏判 1 个**,且那 1 个是接触刚创建、λ 尚未累积的瞬态 ⇒ 无害;
  `bias_beta = 0` 时球**不是**停在零穿透上 ⇒ 「缩小到 `bias_beta = 0`」这条路
  也**被证伪**。⇒ 机制仍在代码里,但**无可复现的用户可见影响** ⇒ 关闭。
  **新的守护测试**钉住真正该守住的不变量(「承载着的接触拿得到摩擦界」,见上一条)。
- **§2.3 球堆的 μ 单变量扫描在修法后重跑**(与批次 I **同口径**:同一场景、
  600 帧、同一读数点):`k = 0` 第 600 帧 `Σ|v|²` = **2.4754 / 3.8858 / 2.9557**
  (μ = 0 / 0.3 / 1)、入睡 **335 / 91 / 93**;`k = 64` 第 600 帧 `Σ|v|²` =
  **1.1695 / 2.3079 / 2.2259**、入睡 **405 / 136 / 133** ⇒ **三档互不相同**。
  而 **μ = 0.3(默认)那一列与批次 I 记录的表格逐位一致** ⇒ 修法在默认配置下
  **数值零变化**。⚠️ **一条正面发现,但它不是本批的目标**:μ = 0 的球堆**比**默认
  μ = 0.3 **收敛得更好**(第 600 帧入睡 335 vs 91)⇒ 摩擦在这个密堆场景里**不是**
  收敛的助力(与 `gvpe-solver` `KNOWN_GAPS` #3「摩擦 box 与法向 λ 不同步」方向
  一致)⇒ 本批**只作事实登记**,不改任何默认值。
  ⚠️ **§2.3 的缺口没有被本批修好**:500 球 3 秒全部入睡**仍不可达**,缺口**仍是
  【几何/时间尺度】的**(球堆向外铺开、撞墙)。详见 `33` §9.10.11 与
  `BUILD_VERIFICATION.md` §6.5.20。
> - **123 个逐位黄金常量已重录** —— `golden_island_fanout`(场景 μ = **0.5**)的
>   **123** 项里**只有 11 项**变化(下标 **32–37 / 52 / 57–58 / 63–64**)⇒ **全部**
>   落在**受摩擦影响的刚体**上(岛 A 的顶层方块 + 岛 B 的滑行球);关节岛、自由落体岛
>   与静态部分**逐位不变** ⇒ 变化**只沿着摩擦这条因果链**发生。**归因取证**:把 μ
>   接线**临时退回**(求解器强制 μ = 0.3 = 本批之前的有效值)⇒ 旧的 123 个常量被
>   **逐位复现**(测试**一字不改**地通过)⇒ Δ **唯一**来自「求解器里的 μ 从 0.3 变成
>   0.5」⇒ **不是回归**,是修缺陷的预期后果。⇒ 「234 个逐位黄金常量无需重录」那句
>   **只对默认 μ 成立**(`golden_split_regression` 的 **111** 个**逐字节未变**)。
> - **`gvpe-runtime` `KNOWN_GAPS` #10「旋转体（yaw 后）场景求解器发散」按「前提被
>   实测证伪」关闭** —— 实测:该 characterization 的 9 个变体现在**全部收敛**,带 yaw 的
>   **B / D / F / H** 都**收敛到几何静止位置并入睡**(旧表记的是 B `top.y` = 22.88920 /
>   D = 446.65247 / F = 4.1946e9 / H = 2351.95605 全部不睡);μ ∈ {0, 0.1, 0.2, 0.3,
>   0.4, 0.5, 0.7, 1.0} **全档**都不发散。**归因**:把 `world.rs` **逐字**换回本批
>   之前的版本实测**同样收敛** ⇒ **不是本批修 μ 造成的**,旧表在**本批之前就已过期**
>   (先前批次遗留的**文档漂移**)⇒ 关闭。**新增反向闸门**:
>   `yaw_variants_also_converge_to_resting_stack`(守护测试)钉住「带 yaw 的变体必须收敛
>   并入睡」。⚠️ **不覆盖的范围**:别的配置上是否复现,**本批未证明**。
> - **新登记 `gvpe-runtime` `KNOWN_GAPS` #17「初始重叠 0.4 m ⇒ 上盒穿透到下盒内部并
>   最终与之重合」** —— 实测:初始重叠 0.4 m 的堆叠,上盒**一路下沉**,2400 帧后 E 的
>   `top.y` = **0.39916** ≈ 下盒的 **0.39915**(完全重合)、G 的 `top.y` = **0.29916**
>   (比下盒还低、盒底穿过地面);240 / 600 / 1200 帧**都不入睡** ⇒ **与 yaw 无关**
>   (E/G 都复现)⇒ 驱动力是**初始重叠本身** ⇒ 这是 #10 关闭后**残留**的真实缺陷
>   ⇒ **修法未实施**。

### Changed

- **`Cargo.lock` 改为入库**,CI 的全部 `cargo` 调用改带 `--locked`
  (含 3 条 MSRV `check`、clippy、两组 `cargo test`、`cargo tree`、
  `cargo deny check`、两个 Rust 示例、`gvpe-trace`、跨平台 build/test、
  以及新增的 Miri job);`tools/verify-gates.ps1` 本地门禁同步加 `--locked`。
  依据:旧 lock 上的 `pin-project-lite 0.2.17` 已被 crates.io **yank**
  (经 `tracing` → `gvpe-dynamics` → `gvpe-it` 引入),刷新后 `cargo deny check`
  才由 exit 1 转 exit 0 —— 这正是「解析结果随上游漂移」的实际代价。
  **注**:该决定最初取自 goal 问卷的推荐项(**问卷超时自动选定、
  非人工确认**),**已于 2026-12-22 由发布负责人正式追认**(全部追认)。
- `39_release_checklist.md` §1.2 / §1.3 **追加 2026-12-21 实测记录**:
  §1.2 的 7 条命令全部 exit 0(默认组合 187s、`--no-default-features` 37s、
  两个 Rust 示例 18s / 2s、3 条 MSRV `check --all-targets` 8s / 5s / 1s、
  AC-02 `cargo tree` 1s);§1.3 遗留的「默认组合与 `--no-default-features` 未单独实跑」
  已补齐。
- `39_release_checklist.md` §1.6 **追加 2026-12-21 实测记录**:4 条逐条核对 ——
  determinism ✅ 通过(`golden_island_fanout` 与 `proptest_determinism`
  在 `--all-features` / `--no-default-features` 下**各 4 passed / 0 failed**,
  逐位零容差)/ `32` 与 `34` ➖ N/A / L1 场景 ❌ 未达标。
  连带在 `33_typical_game_scenarios.md` **追加 §9**(L1 场景锚点实测表):
  把 §2 的 5 个 L1 场景逐条对应到仓库内真实存在的测试函数与示例二进制,
  并标出哪些未覆盖、为什么。`BUILD_VERIFICATION.md` 追加 §6.5.6 收录总台账。
  **口径澄清**:§1.6 第 4 条括号里标的 `AC-03` 与该条**不是同一件事** ——
  AC-03 需要尚未落地的 `gvpe-compiler`,已于 2026-12-14 **显式 Deferred**;
  本条可验证的部分(两种 feature 组合下 determinism 行为不变)已实证通过。
- `33_typical_game_scenarios.md` **追加 §9.6**(L1 场景锚点补齐记录):
  §9.2 记的是**补齐前**状态,§9.6 记**补齐后**状态,两份对照着读。
  含逐场景的「补齐前 → 补齐后」对照表、§2.2 的实测读数表、
  §2.5 的入睡前后耗时对比(min 基本不变、median 反升 4.2%)、
  §5 性能基线表 vs 实测的对照
  (含「中端 PC 没有定义 ⇒ 无法判定」的口径说明)、以及本轮查出的两条真缺陷。
- `39_release_checklist.md` §1.2 / §1.6 **追加 2026-12-21 补记**:
  §1.2 —— `cargo bench` 门禁的对象已补上(`[[bench]] step_throughput`),
  并说明「阈值 < 5%」为何不可达;§1.6 —— L1 场景锚点补齐的兑现情况
  (§2.2 达标 / §2.3 兑现一半 / §2.4 仍是能力缺口 / §2.5 指标不成立),
  以及本轮查出的两条真缺陷。
- `BUILD_VERIFICATION.md` **追加 §6.5.7**:L1 锚点补齐与基准设施落地的总台账
  (基准三档统计口径、首个基线读数表、两条新缺陷的根因与三条修法评估)。
- `gvpe-runtime` `KNOWN_GAPS` **追加 #11**(两个静态体相接 ⇒ 整帧失败),
  `gvpe-collision` **追加**「宽相 AABB 判据是包含式的」小节与
  `#7` 的口径更正(「工作区内无任何 crate 用 `[[bench]]`」已过时)。
- **发布负责人裁定回写(2026-12-22)**:
  - **三项此前「问卷超时自动选定、非人工确认」的策略全部追认** ——
    `Cargo.lock` 入库 + CI `--locked`、unsafe「< 30」降级为历史目标
    (改以「数量与登记基线一致 + SAFETY 注释全覆盖」为实际门禁)、
    多平台制品维持 Windows x86_64-msvc 单平台。
    各文档中「待发布负责人追认」的标注已改为「已于 2026-12-22 正式追认」。
  - **静态体相接 ⇒ 整帧失败**(上表 KNOWN_GAPS #11)按「**维持登记不改语义**」处置:
    **不动**宽相 AABB 判据、**不动** `gvpe-solver` 对「两端都静态」刻意不短路的
    设计;缺陷保留在 `gvpe-runtime` `KNOWN_GAPS` #11,由特征化测试
    (`static_bodies_touching_each_other_abort_the_frame`,`#[ignore]`)钉住当前行为,
    由守护测试(`static_bodies_with_a_gap_run_fine`)钉住可用绕法(静态体留 0.2 m 缝)。
    若日后改语义,`cargo test -- --ignored` 会立刻报出「行为已变」。
    **(2026-12-24 追认:本条记录的是**当时**的裁定,当时成立;#11 其后已
    **关闭** —— 走的是**原三条之外**的第四条(在运行时窄相跳过「两端都静态」的
    候选对;**求解器侧与宽相判据都一字未动**,既有数值**不用重录**)
    ⇒ 裁定的**前提不复存在**;裁定原文保留,**最终确认权仍在发布负责人**。
    详见 `BUILD_VERIFICATION.md` §6.5.17)**
  - L1 场景缺口按「补写可执行测试」处置:「规模未达标」两类已落为真锚点;
    「实现 `Hinge` 关节」与「基准进 CI」**仍未立项**,记于
    `BUILD_VERIFICATION.md` §6.5.5 的待裁定表。

### Known limitations(发布前必读)

- **miri 只在 CI 的 ubuntu runner 上跑**,本机(Windows / MSVC)跑不通:
  `cargo +nightly miri setup` 在构建 std 的 miri sysroot 时报
  `error[E0463]: can't find crate for 'std'`。门禁因此收窄为
  `cargo +nightly miri test -p gvpe-memory --lib`(`proptest` 只在
  `tests/proptest_allocator.rs`,在 miri 下是数量级灾难;`--lib` 跑的
  `src/tests.rs` 才是真正执行 unsafe 块的那批)。
- **unsafe 块总数实测 68 块**,超出 `62_unsafe_inventory.md` §3 的「< 30」目标。
  原因与替代门禁建议见该文 §10.6 —— 该取舍待发布负责人裁定。
- **`cargo bench` 门禁目前无被测对象**:工作区内没有任何 crate 声明 `[[bench]]`。
- **`Cargo.lock` 入库与 CI `--locked` 已由发布负责人追认**(2026-12-22):该决定最初取自
  goal 问卷的推荐项(问卷超时自动选定),现已**正式追认**(全部追认)。
- **两个静态体恰好相接 ⇒ 整个帧循环起不来**(2026-12-21 实测):
  `World::step` 在**第 0 帧**返回 `Err(StepFailed(DegenerateJacobian))` ——
  不是「跳过这两个体」,而是**整帧失败**、调用方拿到 `Err`。
  根因是两处设计相撞:`gvpe-collision` 的宽相 AABB 判据是**包含式**的
  (`aabb_overlap_3d` 用 `<=` / `>=`,**相切即算重叠**)⇒ 两块相切的静态盒会进
  候选对 ⇒ 窄相产流形 ⇒ 产接触行;而 `gvpe-solver` 的 `solve_row` 对
  「**两端都静态**」的行**刻意不走惰性短路**(短路判据带着
  `!(a.is_static() && b.is_static())`)⇒ `effective_mass = 0` ⇒ 按设计报错。
  **使用面影响**:「地面由两块方砖拼成」「容器由四块板拼成」「两个静态挡板并排」
  —— 这些**完全正常**的场景会让仿真**直接停摆**,而错误消息
  「约束 Jacobian 退化」完全没指向真正的成因。
  **可用绕法**:静态体之间**留缝**(实测 0.2 m 间隙 ⇒ 180 帧全正常)。
  已登记为 `gvpe-runtime` `KNOWN_GAPS` #11,并加了特征化测试
  (`static_bodies_touching_each_other_abort_the_frame`,`#[ignore]`)
  与可用绕法的守护测试(`static_bodies_with_a_gap_run_fine`)。
  **修法三选一需拍板**,其中「宽相判据改严格不等号」会改变 pair 集合 ⇒ 改变行序
  ⇒ **需重录 `golden_island_fanout` 的 123 个逐位常量**。本轮**未实施**。
  **(2026-12-24 追认:本条记录的是**当时**的现状,当时成立;#11 其后已
  **关闭** —— 在**运行时窄相**跳过「两端都静态」的候选对(求解器侧与宽相判据
  都一字未动)⇒ 实测相切与**互穿 4 m** 的静态体各跑 180 帧全部正常;上面那句
  「可用绕法:静态体之间留缝」**不再必需**;⚠️ 代价:静态体**互穿**的信号从
  「整帧 `Err`」变为「安静地被忽略」。详见 `BUILD_VERIFICATION.md` §6.5.17)**
- **500 body 规模下 `substeps = 1` 会数值爆炸**(2026-12-21 实测):
  415/500 个球沉到地面以下、最大穿透 **20.26 m**、最大速度 **33.3 m/s**;
  `substeps = 4` 与 `8` 均保持零穿透、零发散回滚。
  ⇒ **子步数是这个规模下的稳定性下限**,不是调参口味。
- **`33` §2.5 的「入睡后 step 耗时下降 80%+」实测不成立**:睡眠只跳过**积分**
  (`Solver::integrate` 整段跳过 `Sleeping` 的体),宽相 / 窄相 / 建行 / 求解
  **全部照常执行**。实测(同一个世界前后对比,500 body,release profile):
  入睡体数 66 → 96 / 500,单帧耗时 **min 11.016 → 11.008 ms(−0.1%,基本不变)**、
  **median 19.524 → 20.347 ms(反而升 4.2%)** —— 差距不是几个百分点,**方向都反了**:
  省下的那点积分成本被「球堆更密 ⇒ 接触更多 ⇒ 更慢」整个吃掉。
  要达标需**按睡眠状态过滤掉体**(宽相不参与、窄相不参与、不建行、不入岛)——
  **架构级改动**。
- **`33` §5 的「中端 PC / 高端 PC」没有定义**,故该性能目标**无法判定**:
  仓库里没有 CPU 型号 / 内存 / 档次判据 ⇒ **没有可对照的基准机**。
  本轮给出的是读数:本机 i7-13700F 单线程 release 下,Sphere pile 500
  = **52.4 Hz**(中位)、Box stack 10 = **3800.8 Hz**、1000 body = **23.0 Hz**。
  L2 的「1 万 body → 30 Hz」:本机 1000 body 只有 23.0 Hz
  ⇒ 1 万 body 必然远低于 30 Hz —— **不是「待验证」,是已知达不到**。
- **§1.2 的「`cargo bench` 回归阈值 < 5%」以 wall-clock 平均值为准时不可达**:
  实测**同一构建连续两次**跑 `sphere_pile_500`,均值读数相差 **1.5 倍**
  (20.702 ms vs 31.412 ms,同一几何、同一构建)—— 差异来自机器上的其它负载,不是代码。
  该负载已被直接观测到:实测期间本机同时有另一个项目的 cargo 构建在跑
  (`E:\ClaudeTemp\cargo-argfile.*` 的 rustc 进程 + 多个 `cargo test` /
  `cargo check` 进程)。
  该条已降级为「**产出读数**」,基准改打 min / median / mean 三档;
  要取干净基线须在**独占机器**上重跑。
- **`33_typical_game_scenarios.md` 的 L1 场景尚无完整可执行锚点**(2026-12-21 实测):
  5 个 L1 场景中 1 条部分覆盖(Single Sphere Drop)、2 条**规模不符**
  (Box Stack 实为 2 层 vs 要求的 10 box;Sphere Pile 实为 50 body vs 要求的 500)、
  2 条无覆盖(Sleeping Validation 的「1000 body / 耗时下降 80%+」完全未测)。
  其中 **Jointed Pendulum 是能力缺口而非测试缺口** —— `gvpe-constraint` 的
  `JointKind` 只有 `Point` / `Distance` / `Fixed`,**`Hinge` 尚未实现**
  (`KNOWN_GAPS` #3.1),该场景当前**不可能实现**。
  另:`33` §5 的性能基线数字**无实测来源**,且工作区内无任何 crate 声明 `[[bench]]`。
  逐场景锚点与补齐路径见 `33` §9。
  **（2026-12-22 追认)**:`Hinge` 已在本批落地(见上方 Added 段)⇒
  「Jointed Pendulum 是能力缺口」这一条**已关闭**;`33` §2.4 现为
  **部分兑现** —— 四条期望里三条兑现,「最终静止」**不可达**(见下方 #13)。
- **理想摆「最终静止」不可达**(2026-12-22 实测):`gvpe-runtime` / `gvpe-solver`
  这条生产路径**全仓没有任何阻尼参数**(`BodyDesc` 无阻尼字段、`World::step`
  不施加阻尼)⇒ 理想摆永远摆下去。**这本身是正确的物理** —— 缺的是
  **阻尼能力**、不是铰链能力。登记为 `gvpe-runtime` `KNOWN_GAPS` #13。
- **多关节链(3+ 体)只是条件稳定**(2026-12-22 实测):末段/首段质量比在
  `[0.3, 0.5]` 内稳定,`[0.05, 0.25]` 与 `1.0` **全部发散**(600 帧);
  加子步(4/8/16)或加迭代(12/32)都**在同一帧**炸
  ⇒ 不是「步长太大」或「迭代不够」。**与 `Hinge` 无关**
  (把关节换成球窝 `Point` **逐位相同**)。
  登记为 `gvpe-runtime` `KNOWN_GAPS` #14;修法要改求解器形态 ⇒ 会改全部既有
  数值 ⇒ **需重录 123 个逐位黄金常量** ⇒ 独立批次。
  `33` §2.4 的锚点因此取 `m2/m1 = 0.5`(落在实测稳定窗口**中部**),
  等质量那一档由 `#[ignore]` 的特征化测试
  (`l1_jointed_pendulum_equal_mass_chain_diverges`)单独守着 ——
  **不把判据放宽到通过,也不假装通过**。
  **并经实测确认**:本批的摩擦界修复**没有**改变它 —— 修后等质量链**仍然**
  在第 **21** 帧发散(特征化测试读数 `blew_at = Some(21)`、
  `worst_gap = 0.010903596` **未变**)⇒ 链失稳另有成因。
  **（2026-12-23 追认）:本条已关闭** —— 根因是 `gvpe-solver` 的求解器形态是
  **块 Jacobi** 而不是 Gauss–Seidel(详见上方 Fixed 段第一条)。
  修后等质量链 **600 帧稳定**(最坏能量漂移 `+0.082 J`、最大枢轴间隙 `4.3e-3 m`),
  原 `#[ignore]` 特征化测试已**翻转**成守护测试
  (`l1_jointed_pendulum_equal_mass_chain_stays_stable`)。
  ⇒ `33` §2.4 的锚点**不必再回避等质量那一档**;本批**未**改锚点
  (`m2/m1 = 0.5` 的口径与实测阈值都仍然成立),留待后续批次一并处理。
- **`Hinge` 不做角度限位**:限位角需要**相对朝向**才能算,当前铰链只锁
  「垂直于轴」的两个角自由度。留后续批次。
- **CI 的 macOS `aarch64-apple-darwin` 那格可能整格拿不到 runner**(2026-12-22 实测):
  run `51156503585` 里该 job **排队 15 分钟后被取消**,`steps` 为**空**
  (一个步骤都没执行过),`runner_name` 也为空 ⇒ **不是构建失败,是排队阶段就没拿到机器**。
  同一 run 里 `macos-latest / x86_64-apple-darwin` 那格**排队 10 分钟后跑通**(success),
  说明两格在**争抢同一个 `macos-latest` 池**。
  旁证:GitHub 状态页在 20:02–20:17 UTC 窗口内**没有** Actions 相关事故
  (当天唯一事故是 16:30–16:43 的 Code Scanning,已恢复);
  历史 run(`50405767778` / `50406452271` / `50709664279`)两格 macOS **都跑通过**。
  ⇒ 判定为**基础设施容量事件**,不计入代码质量结论。
  **待办**:CI 目前没有对「排队被取消」与「真失败」做区分的标记,重跑即可补齐。
  **（2026-12-25 追认，`v0.23.0` 发布日实录）**:本版两个 run(`51861490862` / `51861490918`)
  各 **9 个 job** 里,**所有代码质量作业全绿**;唯一未绿的是 macOS 一格 —— 本次是
  **`x86_64-apple-darwin`**(两个 run 都**排队 15 分钟未拿到 runner ⇒ 被取消**;各重跑一次
  仍排队未拿到)⇒ 基础设施容量事件,**不计入代码质量结论**;`aarch64-apple-darwin` 在
  **第 2 次尝试**补跑**通过**。⇒ 清单 §1.4-1 / §1.4-3 / §2.2-1 如实记为**部分通过**
  (4/5 个 target 拿到 CI 覆盖)。


## [v0.22.0] - 2026-12-20

> 下面按"从最早的 v0.3/v0.7/v0.9 基础能力,到 v0.12 的帧循环闭环"汇总。
> 每条都能在 git 历史中找到对应 commit;没有 commit 支撑的内容不写入本文件。

### Fixed

- **5D 追踪门禁被 5D 图集打红 → CI 7/8 job 全红**（atlas 合并引入）。
  `docs/gemarc-5d-atlas-v9.0/` 与 `docs/gemarc-5d-atlas-v10.0/` 合入后，门禁由 0 error 变
  **34 error**（T2 18 / T9 5 / T10 11），并使 `gate_mutation` 的
  `real_repo_content_is_clean_of_error_findings` 变红 ⇒ CI（head `49995c8`）8 个 job 里
  **7 个全红**，唯一绿的是只跑 `gvpe-it` + `gvpe-mock` 的 Integration Tests。
  **根因不是图集内容有错，而是门禁的适用范围**：图集是**自带目录结构与章节编号的独立交付物**
  —— 章节号（`00`–`17`、`D1`–`D5`）不是 `GVPE-DOC-NN` 设计文档号（与
  `00_foundation/00_vision.md` 等逐个撞号 ⇒ T2 误报），文内路径（`src/model/factory.ts`、
  `docs/00_requirements.md`）按**图集自身目录**相对，而 T9 按仓库根解析、T10 按所在目录解析
  ⇒ 必然落空。
  **修法**：把这两个目录移出「设计文档宇宙」的扫描范围（`model::is_out_of_universe`，
  在 `scan.rs` 与 `doc_index.rs` 各一处排除），补 3 条单测 —— 其中一条专门覆盖
  Windows `\` 分隔符的归一：**不归一会静默漏判**，atlas 又会被纳入索引。
  图集自身的一致性仍由它**自带的门禁**负责（v9.0 `tools/verify-atlas.mjs`；
  v10.0 `tools/` 下 8 个脚本 + `QA_FINAL.md`）。
  修后门禁回到 **0 error / 33 warning**，生成物 `TRACEABILITY.md` / `docs/README.md`
  **逐字节**回到合并前的哈希（`C62186E7DA7B` / `B09C47D25212`）。

**真实 CI 实跑抓到并修复两个数值缺陷（2026-12-13）

`dev`（`bdd4ffd`）push 后首次真实 CI 实跑（run **49173299479**），8 个 job 中 2 红 ——
`Full CI (main / dev)` 与 `ubuntu-22.04-arm` 交叉编译矩阵，两个失败**同出**一条
`sat_gjk_differential_proptest`。用 proptest 报出的 minimal failing input 可在本地
Windows **确定性复现**，因此是**与平台无关的库缺陷**；上一条记录的「门禁全绿」
是本地随机种子运气（proptest 每次运行换种子）。

### Fixed

- **GJK 退化四面体误判相交**（`narrow_phase::reduce_simplex`）：四点**共面**时对顶点
  也在该平面上，`origin_outside_of_plane` 的 `sign_d ≈ 0`，于是
  `sign_origin * sign_d ≈ 0` 不满足 `< 0`，四个面一致判「不外排」⇒ 误报 `Intersect`。
  实测 `|6V| / (|e1||e2||e3|) = 1.87e-10`（真四面体样本为 `2.2e-2`，隔 8 个数量级）。
  `size == 4` 分支新增退化保护（`TETRA_DEGENERATE_REL_EPS = 1e-6`），退化时跳过平面
  判定、改为在四个三角面上取最近点（方向保守，不产生假相交）。
  `closest_on_triangle` 早有近退化保护，**四面体这一层此前漏了**。
- **EPA 浅穿透下返回 `None`**（`epa::contains_origin_strict`）：要求原点对每个面满足
  `n·(0-p) ≤ -tol`（`tol = 1e-4 × scale`），浅穿透时原点离 Minkowski 差边界极近 ——
  实测穿透 `0.0555` 时原点距 face 0 仅 `2.48e-4 < tol ≈ 3.5e-4` ⇒ 所有候选种子被判
  非法。即 **GJK 已判定原点在该四面体内，EPA 却因余量不足拒绝了 GJK 自己的见证四面体**。
  抽出 `contains_origin_with_rel_tol(pts, rel_tol)` 公共实现，新增余量 0 的
  `contains_origin_inclusive`；`epa_with_outcome` **仅在「严格种子全部构造失败」这一
  原本就返回 `None` 的分支**回退到「GJK 见证四面体 + inclusive 复核」，既有成功路径
  逐字未改。回退安全性由上一条保证（GJK 返回 `Intersect` 且 `size == 4` 时必非共面）。

### Added

- `crates/gvpe-collision/tests/gjk_epa_ci_regressions.rs`：两个最小反例 + **内置独立
  真值判定器** —— 不依赖 `sat_*` / `gjk` / `epa` 的暴力分离轴判定（候选轴 = 盒 3 轴
  ∪ 凸包面法向 ∪ 凸包边 × 盒轴，逐轴用**解析**投影区间算间隙；该轴集对「凸包 × 盒」
  完备），断言**三方一致**而非两两一致，不让库的两条路径互相投票。实测：
  aarch64 case 独立 `0.13188404` / SAT `0.13188404` / GJK `0.13188389`（分离）；
  x86_64 case 独立 `-0.05550611` / SAT `0.05550611` / EPA `0.055506106`（重叠）。
- 两条 CI 反例种子追加进 `sat_gjk_differential_proptest.proptest-regressions`
  （`cc 9b94692…` / `cc ae39c4a0…`），使 proptest 每次运行先重放这两个 case。

### Changed

- `5D_TUNING_REPORT.md` 新增 §12.8（**追加**，不改写 §12.6 / §12.7 的任何结论）；
  WBS 6.1.4 行末追加 2026-12-13 记录。

**真实 CI 复跑 8 个 job 全绿（2026-12-14）

上一条两个缺陷的修复提交 `9379061` 合入 `dev` 后再次 push（纯快进 `bdd4ffd..9379061`），
触发 run **49294685792**，**8 个 job 全绿**（总结论 `success`）：`PR Checks (Core)` /
`Full CI (main / dev)` / `Integration Tests (gvpe-it + gvpe-mock)` / `Cross-Platform Build` × 5
（macOS aarch64、macOS x86_64、ubuntu-22.04-arm、windows-msvc、ubuntu x86_64）。
首跑两个红点（`Full CI` 的 `Test (all combinations)` 与 `ubuntu-22.04-arm` 的 `Test (smoke)`）
均已转绿。

### Changed

- `5D_TUNING_REPORT.md` 新增 §12.9（**追加**，不改写 §12.6 / §12.7 / §12.8 的任何结论；
  §12.8 第 7 条「本节仍未做」标注作废，原文保留）。
- WBS `65_wbs_5d_baseline.md`：**1.1.1 由 🟡 部分转 🟢 Done**，行内追加 2026-12-14 记录，
  并新增「真实 CI 复跑（2026-12-14）」小节（此前「仍未做 / 未 push」记录标注作废，原文保留）。
  本次状态变更不新增 §8 风险；`27_qa_register.md` 按其 §2 口径无需更新。
- `5D_TUNING_REPORT.md` 新增 §12.10（**追加**）：WBS **1.1.4 转 🟢 Done**（同一个 run
  49294685792 实证 `cargo deny check` / `Cross-Platform Build` × 5 / `MSRV build check`
  全 success，新增成员 `tools/gvpe-trace` 在树内且未影响这三个 job）；
  **1.1.3 仍未做**（AC-02 派生规则本身无脚本级回归锁住）；
  **1.1.2 仍待 D-03 拍板**（生成物 diff 阻断 vs 告警）。
- 新增 `tools/gvpe-trace/tests/ac02_sim_crates.rs`（6 条用例，纯 `std`、只读仓库文件）：
  WBS **1.1.3 转 🟢 Done**（上一条「1.1.3 仍未做」自本条起**作废**，原文保留）—— 锁住 AC-02 派生范围（与 `crates/` 磁盘现状一致、历史漏检点
  `gvpe-constraint` / `gvpe-runtime` 必须在范围内）、清单层不得声明被禁依赖、
  以及 `ci.yml` 两个 job 的派生/执法锚点。**变异对照实测会红**（破坏锚点 / 注入 `gvpe-graph`
  依赖各 1 条失败）；第一版短锚点曾被变异吞掉，已收紧为整句锚点，教训写进文件注释。
  `5D_TUNING_REPORT.md` 新增 §12.11（**追加**）。
- **D-03 定案「维持阻断」+ WBS 1.1.2 转 🟢 Done（2026-12-14）** —— 由 Mavis **代行拍板**
  （依据 2026-09-08 15:19 JST 授权；12-14 那次问卷的 60 秒超时自动选中**不作为授权**，
  本条不是把它追认为用户答复）。`28_workflow.md` §11.41 新增「D-03 拍板结果与上一小节转正」
  小节（原草案小节原文保留、草案标记作废，建议条文转为定案）；
  `65_wbs_5d_baseline.md` §1 追加「D-03 拍板结果」、1.1.2 行转 🟢 Done、§7 追加状态条目、
  **§8 的 R-05 改为「部分缓解」**（alias 不自动执行、pre-commit 未安装，CI 阻断仍是最后兜底）。
  新增 `.cargo/config.toml` 的 `[alias]`：`cargo trace-report` / `cargo trace-index`，
  实测 `ALIAS_REPORT_EXIT=0` / `ALIAS_INDEX_EXIT=0`，重生成后两份生成物**零漂移**。
  `5D_TUNING_REPORT.md` 新增 §12.12（**追加**）。
- **WBS 1.3.3 转 🟢 Done、1.3.4 转 🟡 In Progress（2026-12-14）** —— 按 `ci.yml:142-145` 派生逻辑
  本地复算：workspace `crates/*` 成员 19（4 个未落地）、`crates/` 磁盘 15、派生 **14** ==
  磁盘仿真空间 **14**，漏 0 / 多 0（未落地的 `gvpe-vector` / `gvpe-compiler` / `gvpe-inference` /
  `gvpe-3dgs` 全在排除名单内）。1.3.4 调查完成但**处置待拍板**：AC-03 因 `gvpe-compiler` 未落地
  不可验证，而 `21_graph_compiler_detailed_design.md:396` 仍写 `Requirements satisfied: … AC-03`；
  AC-04 当前不触发 High 门槛，但 `ONT-ISS-001` 编号撞号需先解决才能脚本化。
  **本轮未改任何验收标准。** `5D_TUNING_REPORT.md` 新增 §12.13（**追加**）。
- **WBS 1.4.5 转 🟢 Done（2026-12-14）** —— 无编号的 `FAQ.md`（`gvpe-trace` 只认 `NN_` 前缀，
  因此从不进追踪索引）已 `git mv` 为 `docs/06_process/66_faq.md`，并同步更新
  `43_hypercare_plan_template.md` 与报告 §4.5 的路径引用。编号经两次门禁实测选定：
  `55_faq.md` 触发 **T2 duplicate-doc-id = 1**（与 `04_detailed_design/55_error_code_catalog.md`
  撞号），改 `66`（现行世代 0–65 已满、归档世代无 66）后 **T2 = 0**；改名连带触发的
  **T9 broken-doc-path** 已归零。现行世代文档 66 → **67**（去重后同为 67），T6 orphan-doc 仍 20。
  按 D-03 定案，重生成的 `docs/07_traceability/TRACEABILITY.md` 与 `docs/README.md` 一并提交。
  `5D_TUNING_REPORT.md` 新增 §12.14（**追加**）。
- **新增 `tools/verify-gates.ps1`（2026-12-14）** —— 把本地门禁固化成一条可复现命令：
  `fmt` / `clippy --workspace --all-features --all-targets -D warnings` /
  `test --workspace --all-features`（`RUSTFLAGS="-D warnings"`）/
  `test --workspace --no-default-features` / `gvpe-trace check` /
  生成物重生成并逐字节比对（写临时目录，不覆盖入库文件）。
  显式钉工具链 `+1.98.1`、可选独立 `CARGO_TARGET_DIR`、顺序执行不并发、失败回放日志尾部。
  全量实测 **6/6 exit 0**（2s / 27s / 60s / 251s / 3s / 4s），
  `TRACEABILITY.md`（`CC817E681F7C`）与 `docs/README.md`（`B09C47D25212`）逐字节一致。
  **不等于 CI**：MSRV job、cross-platform 5 target、`cargo deny check` 仍只能由 CI 覆盖。
  `5D_TUNING_REPORT.md` 新增 §12.15（**追加**）。
- **WBS 1.4.2 转 🟡 In Progress（2026-12-14）** —— `KNOWN_GAPS` 缺口登记盘点完成、统一方案待拍板：
  9 个 crate 有登记（collision / constraint / dynamics / ffi / graph / island / runtime / scheduler / solver）、
  **6 个没有**（core / it / math / memory / mock / shape，今天无法区分「没缺口」与「没登记」）；
  格式 **4 种**（4 栏带状态 / 列名异构 / island 无状态列 / 列表型）；状态词 **4 种以上**，
  且 `gvpe-solver` 的「**已修**」落在 `gvpe-collision` 自声明词表之外。
  **后果：没有任何工具能回答「还剩多少开放缺口」。** 本轮未改任何 crate 源码或文档注释。
  `5D_TUNING_REPORT.md` 新增 §12.16（**追加**）。
- **WBS 1.5.4 转 🟡 In Progress（2026-12-14）** —— 影响面调查完成、处置待拍板：
  仓库只有 1 个 workflow（`ci.yml`，4 个 job）；5D 门禁在 `pr-checks`（`:107-116`）且该 job
  **无 `if:`**，push main/dev 与 PR 都会跑 ⇒「push 覆盖」已达成，给 `full-ci` 再加只是重复。
  `examples/rust` 是独立 workspace、CI 已显式跑两个 bin（`:121-124`）；实测 `examples/` 下
  **0 处** `GVPE-DOC` / `docs/` / `§` 引用 ⇒ 今天纳入扫描**零收益**；且 `gvpe-trace` 的
  `Config::at()` 固定 `code_roots = ["crates"]`、CLI 无覆盖参数 ⇒ 纳入必须改工具代码。
  建议暂不改工具，改为登记触发条件（examples 出现第一处文档引用时再启用）。
  本轮未改任何代码。`5D_TUNING_REPORT.md` 新增 §12.17（**追加**）。
- **新增只读子命令 `gvpe-trace known-gaps`（2026-12-14）** —— 把 WBS 1.4.2 的缺口登记盘点变成
  一条可复现命令（`tools/gvpe-trace/src/known_gaps.rs` + `main.rs` 分派 + 5 条单元测试）。
  **不产出 `Finding`**，因此不进入 `check` 的 error / warning 计数，也不改变
  `TRACEABILITY.md` / `docs/README.md` 两份生成物。
  实测：15 个 crate，**9 个有登记 / 6 个没有**，条目合计 **65** 条；
  **自我更正** —— 状态词实测 **7 种**（开放 / 部分关闭 / 已关闭 / 已修 / 占位 / 明确不做 /
  能力已落地 / 接线被上游阻塞），后三种**根本不是状态**却被放进状态列。
  验证：`fmt --check` 0、`clippy -p gvpe-trace --all-features --all-targets -D warnings` 0、
  `test -p gvpe-trace --all-features` 全绿（31 lib + 6 ac02 + 17 gate_mutation）。
  `5D_TUNING_REPORT.md` 新增 §12.18（**追加**）。

**AC-04 判定脚本化 + 纠正一条「编号撞号」旧记录（2026-12-16）

WBS 1.3.4 由 🟡 In Progress 转 🟢 Done：AC-03 已显式 Deferred，AC-04 判定逻辑已落成可执行测试。

### Added

- `tools/gvpe-trace/tests/ac04_ontology_review.rs`（**10 条用例**，纯 `std`、只读仓库文件）：
  ① 真实 `02_physics_ontology.md` 当前通过 AC-04；② §Review 登记表与 `**ONT-ISS-XXX**` 详情块的
  编号集合必须一致（缺详情块 / 未登记 / 没写严重度都要报）；③ 正向对照（High + 未关闭**必须**判出；
  Medium + 未关闭、High + 已关闭**不得**判出；严重度大小写不敏感）；④ 术语表与正文提及不得被当成登记。
  实测 **10/10 绿**。

### Changed

- **纠正一条旧记录**：本文件 2026-12-14 条目里「`ONT-ISS-001` 编号撞号需先解决才能脚本化」
  **不成立** —— 全仓 `ONT-ISS-001` 指向**同一个** issue（Graph Node vs Runtime State 写入守卫的落实差距），
  语义唯一、代码侧 0 处引用；真正撞号的是**文档号** `GVPE-DOC-21`，且已在报告 §4.2 改号修复。
  原文保留，本条为追加更正。
- `5D_TUNING_REPORT.md` 新增 §12.25（**追加**），并在 §12.13 事实 E 与 §12.21 第 3 条后追加更正；
  WBS 1.3.4 行与 §7「现行状态快照」同步更新。

**KNOWN_GAPS 规范修订：表头放宽为「含三列必需列」（2026-12-16）**

WBS 1.4.2 仍 🟡 In Progress：规范侧与工具侧修订完成，剩下的是逐 crate 归一化的内容工作。

### Changed

- **表头规则由「精确 4 栏」放宽为「含 `#` / `缺口` / `状态` 三列必需列，允许附加列」**（Mavis 代拍板）。
  2026-12-14 定稿的「规范 4 栏」会把 `gvpe-ffi`（「现状 / 证据」+「计划」）与 `gvpe-solver`（「实测证据」）
  的附加列判为不合规，而那些列承载**不可丢的证据与计划**，强行并成 4 栏会丢信息。
  `gvpe-island` 的路线图表**确实缺「缺口」与「状态」两列**，仍报不合规。
- `tools/gvpe-trace/src/known_gaps.rs`：删除 `CANONICAL_HEADER` / `normalize_header()`，新增
  `pub const REQUIRED_COLUMNS`；`ViolationKind::HeaderNotCanonical` + `NoStatusColumn` 合并为
  `MissingRequiredColumn`。
- **表形态识别修正**：由「表头以 `| # |` 开头」改为「以 `|` 开头且下一行是分隔行」——
  原判据会让**缺 `#` 列的表被误判成「非表格形态」**，把修法指向错的一侧。
- **渲染缺陷修复**：`render_audit()` 的细节内嵌原始表头（含 `|`），原先不转义会**把审计表自己的单元格撑破**；
  改为走 `report::escape_pipes`（提为 `pub(crate)`）。
- 单测 lib **38 → 40**：附加列表头改为**合规**（原「异构表头必报」用例随之推翻）；新增
  **逐列正向对照**（少 `#` / `缺口` / `状态` 任何一列都必须判出）与审计表转义用例。
- **实测不合规项 16 → 13**（6 无登记 + 3 非表格 + 1 表头缺必需列 + 3 状态词）；
  `gvpe-ffi` / `gvpe-solver` 不再被报；15 crate / 9 有登记 / 65 条不变。
- `5D_TUNING_REPORT.md` 新增 §12.26（**追加**，§12.22 原句保留）；WBS 1.4.2 行与 §7 变更记录同步追加。

**WBS 1.4.1 基线实测重定：原描述三条不成立（2026-12-16）**

对全部现行文档（`docs/` 递归排除 `archive/`，实测 73 个 `.md`）逐份量 H2 / H3 编号形态。

### Changed

- `5D_TUNING_REPORT.md` 新增 §12.27（**追加**）；WBS 1.4.1 行与 §7 变更记录同步追加。
- **原描述五条里三条不成立**：`doc 15 用 13.x`（`### 13.x` 对应的 `## 13.` 确实存在，自洽）、
  `doc 17 用 1–14`（H3 前缀 1,2,3,4,5,7,8,10 全在 H2 `0..14` 内）、`doc 02 用 1–26`
  （H2 实测 `0..12`，27 个 H3 全非 `N.M` 形态）；只有 `doc 19 用 19.x` 与 `doc 26 用 18.x` 成立。
- **真实异构 = 两套编号体系并存且层级不一致**：模板章节统一 `## 0..N`；正文章节在 `18`/`19`/`20`/`21`
  是 `## <文档号>.M`（**H2 层**，与模板章节同级混用），在 `22`/`23`/`24`/`25` 是 `### <文档号>.M`（**H3 层**），
  `26_tech_selection.md` 同形但用历史号 `### 18.M`。
- 零散形态另计：`37_pr_template.md` / `IT_TEST_DESIGN.md` / `MOCK_TEST_DESIGN.md` / `TRACEABILITY.md` 从 1 起编；
  `66_faq.md` / `README.md` 完全无编号；`01`/`02`/`03`/`17`/`41`/报告的 H3 混用无编号。
- **本轮未改任何文档的编号**；1.4.1 仍 ☐ Not Started。剩余工作量远小于原估 3 周 ——
  待拍板的只有「正文章节统一用哪一套」，涉及 9 份文档（18–26）。
- **风险面**：`27_qa_register.md` 有 20+ 行 `D-26 §26.x` 锚点，重编号必须同批改引用（T4 是安全网，当前 0 error）。

**WBS 1.4.2 内容归一化首批：3 条越界状态词，2 条改、1 条不猜（2026-12-17）**

`known-gaps` 审计报出的 3 条「状态词不在词表内」逐条查证据后处置；改动全部是文档注释，不触碰数值路径。

### Changed

- `gvpe-solver` `KNOWN_GAPS` #2：状态 `**已修**` → `**已关闭**`，原括号内容移进「实测证据」列
  （依据：同文件「### #2 的根因与修法（2026-10-06 已关闭）」）。
- `gvpe-constraint` `KNOWN_GAPS` #10：状态 `**能力已落地 / 接线被上游阻塞**` → `**部分关闭**`，
  原措辞与日期移进「说明」列开头（依据：说明列写明「能力已落地 + 接线随上游拍板冻结」）。
- **未改**：`gvpe-constraint` `KNOWN_GAPS` #9 的 `**占位**` —— 该 feature 是无条件确定性的占位开关，
  是否需要真开关取决于未来是否引入并行 / 非确定性路径，现有文档给不出判定，按「缺标比错标安全」不猜。
- **实测不合规项 13 → 11**（1 状态词待拍板 + 6 无登记 + 3 非表格 + 1 表头缺必需列）；
  15 crate / 9 有登记 / 65 条不变。1.4.2 仍 🟡 In Progress。
- `5D_TUNING_REPORT.md` 新增 §12.28（**追加**）；WBS 1.4.2 行与 §7 变更记录同步追加。

**新增只读子命令 `gvpe-trace req-coverage`（2026-12-19）**

把 WBS 1.3.1 的需求三层基线从「手工实测」变成一条可复现命令
（`tools/gvpe-trace/src/req_coverage.rs` + `main.rs` 分派 + 10 条单元测试；lib 单测 40 → 50）。
**不产出 `Finding`**，因此不进入 `check` 的 error / warning 计数，也不改变
`TRACEABILITY.md` / `docs/README.md` 两份生成物；与 `known-gaps` 同规格。

- 口径按报告 §12.35 第 3 条：每层命中拆成**代码**与**注释**两桶，**只有代码桶计入分子**；
  `.toml` 包元数据单独成桶、永不计入任何一层的分子。
- **首次实测抓到本工具自己造的假覆盖** —— 实现层一度报 3/20，5 条命中**全部来自本模块自己的
  单测夹具与文档示例**（抽单元测试必然要写形如需求 ID 的字符串）。已排除本工具自身 `src/`
  （`EXCLUDED_PREFIXES`），并把内联 `#[cfg(test)]` 区域改判为测试层。
- 修正后读数与 §12.32 的更正结论完全吻合：**需求 → 设计 20/20（100%）、实现 0/20、测试 0/20**；
  实现·注释桶恰好命中 `GVPE-FR-008` 与 `GVPE-GPH-003`（即 §12.32 记的那两处 `//!`）。
- **更正一条已被证伪的断言** —— 提交 `3e2b9cc` 与报告 §12.34 第 8 节写「LNK1104 由此钉死为
  `gvpe-target-149` 里的 stale 产物」。实测 LNK1104 在**全新**的 `gvpe-target-157` 上再次出现，
  且**未改任何源码**重跑即恢复。正确表述是**间歇性环境故障**（输出 `.exe` 上的瞬时文件锁），
  换目录不能预防、重试即可恢复；可保留的结论只有「LNK1104 不是代码回归」。
- WBS 1.3.5 **仍 ☐ Not Started**：T11 / T12 门禁规则与其变异金丝雀尚未实现，
  **基线可复现不等于门禁已下探到需求层**。
- 验证：`fmt --check` 0、`clippy -p gvpe-trace --all-features --all-targets -D warnings` 0
  （`too_many_lines` 由拆分 `Recorder` / `scan_design` / `scan_code_root` 解决，**未用 `allow`**）、
  `test -p gvpe-trace --all-features` 全绿（50 lib + 6 ac02 + 10 ac04 + 17 gate_mutation）。
  `5D_TUNING_REPORT.md` 新增 §12.37（**追加**）；WBS 1.3.5 行同步追加。

**GJK 单纯形求解重写 + 全工作区 clippy 清零（2026-12-10）

唯一红测试关闭（失败测试 1 → **0**），全工作区 `clippy -D warnings` 由红转绿。

### Fixed

- **GJK 在「凸包 × 盒 重叠」上误判分离**（`5b06ab0`）。旧实现是「voronoi 区域分类 +
  未归一搜索方向」的自写变体，实测三处会判错：四面体**只查 3 个面（漏 `BCD`）**、
  面法向**不按对顶点归一朝向**（绕向一变区域分类整体反向）、终止判据用**未归一**
  `direction` 的长度当距离（`do_line` 的方向被放大 `|ab|²` 倍 ⇒ 报出的距离失真）。
  现改为 Ericson《Real-Time Collision Detection》§5.1.2 / §5.1.5 / §5.1.6 的显式
  最近点求解，终止判据用标准进展量 `|v|² - w·v`，距离取 `|v|`。
  配套 4 条**独立判据**守护（重心坐标法交叉验证 / 绕向无关 / 暴力枚举 / 端点钳制），
  并当场抓出并修掉「**近**退化三角形上重心坐标跑出 `[0,1]`、面区域解落在三角形外」
  的数值缺陷（面解与三边最优解取小）。
- **全工作区 `cargo clippy --workspace --all-features --all-targets -- -D warnings`
  清零**（`513085a`，22 条）：`suboptimal_flops` 改 `mul_add`、`ref_as_ptr` 改
  `std::ptr::from_ref`、`usize` → `i64` 改 `try_from`、`len() >= 1` 改 `!is_empty()`、
  `mat` 改 `const fn`；两处**教科书展开式**与一处**字面量对照表**显式豁免
  （断言的正是公式形状 / 常量严格相等）。

### Changed

- `5D_TUNING_REPORT.md` §0~§10 中被 `03bbc2a` 就地改写的 7 处**恢复为原文**
  （`2ba2c6b`），使 §11「本节是追加，不是改写」的声明成立；本轮结论追加在 §12。
- WBS 1.2.1 / 6.1.3 关闭；6.1.4 的「随机形状对 proptest」**仍未做**。

### 复核（非变更）

- 复现门禁结论必须显式 `+1.98.1`：主检出 `rust-toolchain.toml` 仍是旧版
  `channel = "stable"`，而 rustup 按 **cwd** 解析工具链（不按 `--manifest-path`）。
- 实测（1.98.1，`RUSTFLAGS="-D warnings"`）：`fmt --check` / `clippy -D warnings` /
  `test --all-features` / `test --no-default-features` / MSRV 三组合 check /
  `gvpe-trace check`（0 error / 33 warning）/ 两份生成物 diff / `examples` 两二进制
  —— **全绿**。

**随机形状对 SAT↔GJK 差分 proptest（WBS 6.1.4，2026-12-11）

上一条 2026-12-10 的记录里写「6.1.4 的『随机形状对 proptest』仍未做」—— 该状态自本条起关闭。

### Added

- `crates/gvpe-collision/tests/sat_gjk_differential_proptest.rs`（`983e130`）：
  随机点云凸包（8..=16 点）× 随机旋转盒，256 cases，断言 SAT 与 GJK 的
  「**是否重叠**」布尔结论一致，且 GJK 判重叠时 EPA 必须给出有限 / 正深度 /
  单位法向的穿透信息；边界带 `|margin| < 1e-3` 跳过（两条路径容差不同，
  恰好相切属容差噪声而非分叉）。**有效样本率实测 509/512**，SAT 重叠 263 /
  分离 249、GJK 重叠 261 / 分离 248 ⇒ 两侧均衡，非空转全绿。
- `crates/gvpe-collision/Cargo.toml` 新增 `[dev-dependencies] proptest = { workspace = true }`
  —— 工作区既有依赖（`gvpe-island` 已在用），不新增外部依赖、不改发行物依赖树。
- 入库 proptest 反例种子 `sat_gjk_differential_proptest.proptest-regressions`：
  该反例来自**变异对照** —— 把 `narrow_phase.rs` 临时回退到 `5b06ab0^`（重写前）
  后同一条守护 FAILED（SAT `Overlapping { penetration: 0.2 }` vs 旧 GJK
  `Separated { distance: 0.346 }`），proptest 收缩出 8 点最小输入；回退已撤销。
  现版本下该反例通过，此后每次运行先重放它。

### Changed

- WBS 6.1.4 / 1.2.4 转 🟢 Done；`5D_TUNING_REPORT.md` 新增 §12.6（追加，§0~§12.5 未改写）。

### 复核（非变更）

- 门禁在最终文档状态下复跑：`fmt --check` / `clippy --workspace --all-features
  --all-targets -- -D warnings` / `test --all-features`（`RUSTFLAGS="-D warnings"`）/
  `test --no-default-features` / MSRV 三组合 `check --all-targets` / `gvpe-trace check`
  （0 error / 33 warning）/ 两份生成物 diff —— **全绿**。

**宽相两处每子步堆分配归零 + warm-start 降级为统计(v0.16,2026-10-06)

两条子代理车道并行(`worktree bvh-reuse` / `worktree slot-cache`),加一条
接线,合计 772 → **787** tests(test binary 29 → 30),黄金常量零改动。

- `gvpe-collision` 新增 `BvhScratch` + `build_bvh_into` + `bvh_broad_phase_into`。
  宽相每子步单次分配从 **1005 次**(n=997)降到 **0 次**(预热后)。关键是把
  `build_node` 里每节点一份的 `sorted` 拷贝换成原地排序,并额外接管了
  `slice::sort_by` **自己的归并缓冲** —— 只做前者在近似有序的场景下仍会分配,
  而那些场景的读数是**假零**(`sort_by` 走"已排序"捷径)。既有 `build_bvh` /
  `collect_pairs` / `bvh_broad_phase` 签名与语义不变,pair 集合**与顺序**逐元素
  相同(退化输入电池逐条实测,含 NaN / ±Inf)。
- `gvpe-runtime` 的 `World::broad_phase` 改走上述入口,`pairs` 由整体替换改为
  **就地清空重填**,容量跨帧留下。
- `gvpe-runtime` 的 `slot_to_dense` 改走 `SlotDenseCache`:有效性判据是**真实
  输入**(`order` 快照逐位相等 + 映射长度 == `slot_high_water`),**刻意不用** epoch
  计数器 —— 后者漏一个改动点就静默返回过期映射。稳态下每帧 `substeps` 次调用全部
  命中,每帧 0 次分配。公开的只读 `partition_rows_by_island` 仍现算(每帧一次
  而非每子步一次,且不该为填缓存把纯查询放宽成 `&mut self`)。
- **`WorldConfig::warm_start` 的文档按实测改正**。原文三句断言("把上一帧法向冲量
  带到本帧初值"/"关闭后堆叠会明显更软且更易抖动"/"也是判定抖动的对照开关")
  **已被证伪**:求解结果从不写回 `self.rows`,240 帧 / 60 位末态下开关两侧逐位
  相同而 `warm_start_hits` 照常累加到 1995。2026-10-06 拍板按「**降级为统计**」
  处理:保留旋钮与计数并标注不改变结果,「改求解器形态」记为**独立专项**。
  新增绊线测试 `warm_start_toggle_does_not_change_results` 钉住该行为 —— 它一旦
  失败即说明 warm-start 真的生效了,必须重新走一次拍板,而**不是**把断言改回去。

### Fixed

- 两条 `clippy::doc_markdown` 红灯(`gvpe-solver` 的 `Box2D`、`gvpe-runtime` 的
  `swap_remove` 缺反引号)。前者由 `35b2003` 这个**纯文档** commit 引入,而该批
  门禁清单里没有 clippy;后者在车道 B 的代码里,其门禁屏蔽了该 lint。两条均加反引号
  修掉,**未加任何 `allow`**。

### Changed

- `KNOWN_GAPS` #4 由**开放**改**部分关闭**:两处每子步分配已消掉,**构建成本未摊销**。
  BVH 仍是每子步从零建树(`grid` 布局下构建 44.6ms vs 遍历 5.8ms),要摊销需持久化
  树,而那会改变 pair 顺序 → 行序 → 需要重录全部黄金值,故**刻意不做**。
- `gvpe-constraint` `KNOWN_GAPS` #10 的接线目标随 warm-start 拍板**一并冻结**,
  不再是"等上游修完就接"。

### 复核(非变更)

- 复核并**收窄**了上一轮对 `gvpe-it` 的 `case_it_26` 的指控:该测试走
  `Solver::solve` 全量路径,行切片跨调用持久,λ 真的 carry over,所以"warm-start
  生效"的注释是对的、`0.6` 是真实收敛值。真正的 no-op 只发生在 `gvpe-runtime` 的
  分区路径。该测试本批**一字未动** —— 未核实的部分(冲量是否到达 body)缺证据,
  缺证据比错标安全。

### 环境事故(记录,影响本轮门禁覆盖面)

- E: 盘工具链**全部可执行文件**突发返回"拒绝访问"(起因一次 `clippy-driver` 崩溃
  残留卡死进程)。改用本机第二份 1.98.1 toolchain 直连(与 `rust-toolchain.toml` 的
  pin 一致)完成门禁。**未跑**:4 个交叉 target 的 `cargo check`、`cargo doc`、
  `cargo deny` —— 本轮无可信替代,未拿旧结果充数。详见
  `BUILD_VERIFICATION.md` §2.19。


**EPA 播种缺陷 + 睡眠体行 lambda 无界累积(v0.17,2026-10-06,两条子代理车道)

全仓 787 -> **794** tests,0 删除 0 削弱,黄金值 111 + 123 个 to_bits() 逐位不变。

- **EPA 初始多面体曾是硬编码单位四面体**。`epa.rs` 的模块文档写着「从 GJK 终止
  simplex 初始化多面体」,**代码从未如此**。初始多面体 ∉ CSO,而地平线扩张只会增大
  多面体、永远收不回伸出去的部分;`(0,0,0)` 是硬编码顶点 ⇒ 含它的面距离恒为 0 ⇒
  前几轮「最近面」法向与输入形状无关。证据:斜向配置返回深度恰为 0.57735 = 1/sqrt(3)、
  法向恰为 (0.577350, 0.577350, 0.577350),正是那个硬编码四面体面到原点的距离与面法向。
  改为 GJK 终止单纯形播种,并修正 `Face::new` 的绕序一致性(法向朝内时交换两个索引
  而非只翻法向,旧实现二者不一致):深度相对误差 **65.8 -> 3.4e-6**、法向垂直球心连线
  分量 **0.744 -> 0.0026**。浅穿透守护测试 10 项,改前全红(数字见报告)。
  `Box x Box` 18/18 个 to_bits() 改动前后完全一致。
  **既有 `epa_sphere_sphere_penetration` 一直绿,是因为它用的是深穿透配置 + 容差 0.1,
  恰好躲开了缺陷只在浅穿透区发作这件事。**
- **睡眠/静态行不再被求解**(惰性短路)。`flush_scratch` 不对睡眠体施加冲量 ⇒ `jv`
  冻结 ⇒ `delta_lambda` 每轮相同 ⇒ 线性推高。实测 lambda 从每帧 +1.88、120 帧到
  **222.59**(相对理论 m*g*h = 0.1635 的 **1361x**)变为**逐位冻结** 0.318826
  (相对理论 **1.95x**),**698x** 改善。`gvpe-it` 55 项物理不变量全部不变。

### Fixed

- **一条归因被实测推翻并改正**:`ConvexHull x Box` 穿过地面**不是** EPA 法向不可靠
  导致的。该配置下 EPA **12 轮精确收敛**(gap = 0),返回的 -y 正是该几何的**全局最小
  平移向量**(小凸包落在大盒里,沿 -y 把大盒推出去比把凸包顶起来快得多)。EPA 语义正确,
  问题是语义本身对「静置」无用,修好播种后凸包照样穿地。`gvpe-runtime/src/narrow.rs`
  已按实测改正,并注明「宁可留一个可诊断的缺口,不换一个不可诊断的假修复」。

### 复核(非变更)

- **黄金值逐位不变 ≠ 该缺陷被覆盖**。惰性短路那批 111 个常量全绿,但该场景的 sleeper
  接触 bias = 0、`tick_sleep` 清零速度 ⇒ `jv = 0` ⇒ `delta_lambda` 修前本来就是 0。
  那个黄金文件**对 #2 不敏感**,已在 `gvpe-solver` 文档里写明,免得被当成覆盖证据。
- 子代理越界改了 `flush_scope_leaves_static_and_sleeping_member_velocity_bit_untouched`
  的防空跑前提(该前提因短路而变假)。架构师复核:无任何黄金常量数值改动、测试主体四条
  断言一字未动、换上的两条新前提更强(并新增第三个 body 证明短路有选择性),批准。


**凸包面结构原语(v0.18,2026-10-07)

`gvpe-collision` 新增独立 `hull` 模块:`convex_hull(&[Vec3]) -> ConvexHull` 从点云算出
**真凸多面体** —— 顶点集 + 朝外三角面 + 半空间截距,附 `HullFace` / `HullStatus` /
`HullDegeneracy`。全仓 794 -> **805** tests。

- **动机**:v0.17 已实测**证伪**「`ConvexHull x Box` 穿地是 EPA 法向不可靠导致」——
  该配置下 EPA 12 轮精确收敛(gap = 0),返回的正是该几何的全局最小平移向量,
  语义对「静置」无用。要做真正的分离轴测试(SAT)**必须先有面结构**,这是前置件。
- **零行为变化**:既有 `gjk` / `epa` / `sat_*` / `clip_box_box_manifold` /
  `narrow_phase_manifold` / `bvh_*` / `broad_phase` 的签名与语义一字未改;
  新原语**不被任何既有代码路径调用**,`Shape::ConvexHull` 的隐式 argmax 语义不变。
  既有 API 的 41 行 `to_bits()` 转储改动前后**零差异**。
- **验收判据全部闭式/暴力可验证**:每面半空间包含全部输入点、法向单位且朝外、
  support 紧致性(支撑点必须落在面上)、体积对照解析值(正四面体 / 立方体 / 直棱柱)、
  退化输入(< 4 点 / 全共线 / 全共面 / 重复点 / 非有限)不 panic 且各有显式标记、
  同输入**逐位确定性**、1000 点冒烟。守护测试实证会咬(变异体被 4 条测试捕获)。
- **`KNOWN_GAPS` #9 新增**:面结构**尚未被任何既有窄相路径消费**,`sat_*` 仍不接受
  凸包,窄相派发在 `gvpe-runtime`。测试里有一条就叫
  `hull_alone_does_not_fix_resting_penetration_is_still_open` —— **本原语不修复
  静置穿地**,别把它当成问题已解决。

### 流程

- 一个子代理在跑完前被**中止**,留下未提交的工作区。架构师复核代码、补跑它未完成的
  workspace 门禁(48 条 `Checking` 的全量 clippy + **805 passed / 0 failed**)后才提交。
  **不替未验证的代码签名。**


**凸包 SAT 分离轴原语(v0.19,2026-10-07)

`gvpe-collision` 新增 `sat_convex_hull_box` / `sat_convex_hull_hull`。全仓 805 -> **826** tests。

- 候选轴 = A 面法向 ∪ B 面法向 ∪ 边-边叉积;边-边是 `E×3`(OBB 只有 3 条互异方向),
  不是 `E×E`。**完备性有实测判决**:24 配置下候选集 max sep 从不低于稠密方向
  采样值,稠密 argmax 与候选轴夹角 ≤ 0.83°。并列最小轴取**首个**(`sep > best + eps`),
  深度与并列无关、只有法向依赖顺序。
- 1000 面规模:候选轴 5503,release 8.50 ms/次、debug 24.23 ms/次。
- 纯新增,既有 API 的 546 行 `to_bits()` 转储零差异。守护测试两次破坏(删边-边轴类 / 
  取最劣轴)分别被 3 与 13 条测试捕获。

### Fixed(诚实性,不是行为修复)

- **brief 里「SAT 与 EPA 应一致」的前提部分不成立**:数学上同量,实测 median 吻合到
  1.4e-7,但 **16.8% 样本偏离 >10%、最大 0.395、13.5% 法向反号**。主 oracle 因此换成
  稠密方向精确支撑函数,EPA 降级为如实记录的分布(不掩盖)。
- **分离量与 MTV 的完备性不同**:重叠/MTV 候选集完备;最近特征对为点-点时方向不在
  候选集内,SAT 只是**保守下界**。已写进文档与测试。

### 未解决(明确)

- **SAT 没有让凸包静置不穿地**。小凸包落在大盒里,SAT 与 EPA 给出**同一个 10.5** 的
  全局 MTV(量级由大盒决定,与静置所需的小量级分离无关)。SAT 给对了,语义仍然错。
  还差四步:窄相派发接入(gvpe-runtime)、按特征对生成 ≤4 点接触流形、
  求解器约束行、以及静置稳定化(warm starting / 位置修正 / 防 MTV 抖动)。
  由测试 `sat_alone_does_not_fix_resting_penetration_is_still_open` 钉住。


**凸包 x OBB 多点接触流形(v0.20,2026-10-07)

`gvpe-collision` 新增 `manifold_convex_hull_box`。全仓 826 -> **837** tests。

- 做法:用 `sat_convex_hull_box` 的分离轴找双方**支撑面**,把 incident 面顶点投到
  reference 面做 Sutherland-Hodgman 裁剪,产出 ≤ `MAX_CONTACT_POINTS`(4)个接触点,
  按位置字典序排序(既有约定)保证确定性。复用既有 `ContactPoint` / `ContactPoints` /
  `reduce_to_max_spread`,未另造类型;裁剪缓冲是新写的 `HullPointBuf`(不复用既有
  `PointBuf`,两条路径独立演进,「逐位基线零差异」因此可证)。
- **强 oracle 已实测**:立方体 8 顶点喂 `convex_hull()` 得到几何上就是 OBB 的凸包,
  其输出与既有 `clip_box_box_manifold` 的 20 个接触点在**位置 + 穿透上原始 `to_bits()`
  差异 0 条**。法向的 20 条原始差异**全部是 IEEE 符号零**(OBB 基轴 `Vec3::X/Y/Z` 的零
  分量恒 `+0.0`;凸包面法向 `normalize(cross(...))` 朝外定向时整体取负,零分量变 `-0.0`)。
  对齐规则:先逐分量断言数值完全相等(保证规范化掩盖不了真实差异),再折符号零逐位比较;
  **并且断言原始差异 > 0**,把这个已知的表示层差异钉死,不许悄悄抹平。
  逐位一致只在两条 SAT 必然同轴的轴对齐配置下成立(旋转配置两条路径可能选到不同但同样深的
  轴,已用容差差分测试覆盖并文档化)。
- 斜置立方体压地面:**4 个接触点**(不是 1 个),全部共面,支撑平面最大偏差 **0e0**。
  500 面凸包 x OBB:debug **7.243 ms/次**。退化 hull / 零体积 OBB / 非有限 / 非法基 /
  分离 —— 全部不 panic 且有定义行为。
- 纯新增,既有 API 的 548 行 `to_bits()` 基线差异 **0 条**。守护测试注入中点系数错误后
  强 oracle 立刻 FAILED(20 个接触点逐位不同),复原后 11 条全绿。

### 未解决(明确)

- **做完这批凸包依然不会静置不穿地**。实测:0.5 半尺寸小凸包落在半尺寸 10 的大盒正中时,
  本流形穿透 = **10.5**,与 v0.19 记录的 SAT / EPA **同一个数字** —— 量级由大盒决定。
  **没有**加任何「偏好深穿透方向」启发式。
- 还差三件:窄相派发接入(`gvpe-runtime` —— `narrow_phase_manifold` 对 ConvexHull x Box
  实测 5/5 返 `None`,新原语仍是零调用状态,`body_a`/`body_b` 还是占位句柄)、
  求解器约束行(`gvpe-constraint` 消费 `ContactManifold`)、静置稳定化。

### 流程

- 第一个子代理**开局即夭折**(读完文档前就崩,工作树干净、无提交)。重派时把 brief 的
  第一段削掉(「直接动手,别通读文档」,并点名要读的具体符号)后成功。


**凸包 x Box 窄相派发接入 —— 穿地实测闭环(v0.21,2026-10-07)

两条子代理车道在互不重叠的文件所有权上并行(worktree `dispatch` / `resting`,基于
`e94afdc`):R1 只碰 `crates/gvpe-runtime/src/narrow.rs`,R2 只新建
`crates/gvpe-runtime/tests/hull_resting.rs`。纯新增、零既有 API 改动。全仓
837 -> **847** tests,`golden_island_fanout` 的 123 个逐位 golden 零改动。

- **缺陷闭环(实测)**:240 帧 @ 60Hz = **4 秒**。接入前凸包静置末态 y = **-77.811615**、
  接触流形全程 **0**(≈ 自由落体 ½·9.8·16 = 78.4);接入后末态 y = **0.564604**、
  接触流形峰值 **4**、末帧约束行 **48**,且全程 min y = **0.395750 与盒对照组逐位相同**
  (两者几何本就等价:同一组 8 顶点、同一 `inertia_diag`,唯一差别是形状枚举)。
- **真因是 GJK 误报分离,不是 EPA。** 在已穿透位姿(y = 0.3)直探:
  `ground x HULL gjk = Separated { distance: 608.4279 }` —— 对两个穿透 **0.10 m** 的
  形状报 608.4 m,物理上不可能(任两点最大可达约 25 m);`ground x BOX gjk = Intersect`。
  GJK 一旦判分离,`narrow_phase_manifold` **在进入 EPA 之前**就返 `None`,于是流形 0、
  约束行 0,凸包全程自由落体。**这推翻了 v0.19/v0.20 记录的「EPA 全局 MTV 对静置无用」
  在此处的阻断地位** —— EPA 根本没被调用到。
- 根因定位到 `gvpe-collision/src/narrow_phase.rs:281` 的 `do_line`:
  `*direction = cross.cross(ab)` 从未归一化,而收敛判定处把 `|direction|` 当距离上报。
  复核代数:按 BAC-CAB `(ab×ao)×ab = |ab|² × ao_perp`,在该分支下 `ao_perp` 与
  `-closest` **平行** ⇒ **方向对、量坏**(法向仍是真单位向量,收敛判据的符号不变)。
  该文件的注释断言「`|direction| = |v_closest|`」不成立。已登记为
  `gvpe-runtime` `KNOWN_GAPS` #9,**本批不修**(会改既有数值输出,需单独重录基线)。
- **R1 收窄了回落分支**:`Full` 壳 + SAT 判分离**不再**回落 GJK+EPA。依据:SAT 候选轴
  完备性已由 40,000 方向两阶段精修 oracle 判决(`candidate_above_sampled == 0`、
  稠密 argmax 与候选轴夹角 **< 2.0°**);且 `Full` 壳在 4 组配置下 GJK+EPA 本就**全返
  `None`**,回落**从未救过** Full 壳。省下每候选对 **≈ 2.83 µs**(release 实测;debug
  13.6 µs)加一次 `points.to_vec()` 分配 —— 宽相筛出的候选对里不相切的占多数。
  **退化壳仍回落**:3 个共线点压进盒里时面结构路径无从下手,而 GJK+EPA 的 argmax 隐式
  壳返 `Some(1)`,回落是那条配置**唯一**能出接触的路径。
- `convex_hull` **无法跨帧缓存**:`ShapeSpec::ConvexHull` 的点云在**局部空间**,每子步被
  `to_world` 重新投影成世界坐标。已登记为 `KNOWN_GAPS` #8,并给出三条出路。

### Changed

- `tests_v020::hull_manifold_has_no_callers_in_existing_source_files` 改为**跳过注释行
  后计数**。原版数裸字符串出现次数,于是给 `KNOWN_GAPS` 补一句「原语已接入」的**纯文档
  改动**就把 `lib.rs` 的计数从 1 顶到 3、测试变红 —— 而代码调用点一个没动(接线在
  `gvpe-runtime` 这个别的 crate 里)。**把文档改动报成「代码接线」是假告警,假告警会让人
  静音整个门禁。** 基线 `manifold.rs` 2 → 1,`lib.rs` 维持 1。
- `narrow::tests::hull_box_rewrites_placeholder_body_handles` 等 6 项(R1)与
  `hull_resting.rs` 4 项(R2)新增;`0.523_598_8` 改用 `std::f32::consts::FRAC_PI_6`
  (**实测两者 f32 位模式逐位相同**,同为 `0x3F060A92`,故已记录的实测数字无需重测)。

### Fixed

- `hull_resting.rs` 用字面量写 π/6 触发 `clippy::approx_constant`(`correctness` 级,
  默认 deny)⇒ clippy **exit 101**。该 lint 由**架构师补跑门禁**时发现 —— R2 的报告里
  有 fmt、有 workspace test,**没有 clippy**。
- `narrow.rs` 模块文档把「凸包未验证」错引到 `KNOWN_GAPS` #3(实为 CCD / speculative
  contacts),已改指 #9。

### Added

**关节行 warm-start(`gvpe-constraint`,v0.15 —— 关闭「关节未接 warm-start」残留)**

关节行此前**每个子步都冷启动**;接触行有跨帧冲量缓存,关节没有。纯增量,
既有 `pub` 签名一个都没改。

- `JointKey` 的等价类**就是管线自己的去重类**:`Ord::cmp` 直接委托
  `compare_joint_specs`(而非重写),而 `canonicalize_joint_specs` 正用它把
  内容相同的 spec 合并成一个关节。于是
  `JointKey::of(a) == JointKey::of(b) ⟺ compare_joint_specs(a,b) == Equal` ——
  **不引入管线尚未合并的任何碰撞面**,也没有「排序键改了、缓存键没改」的漂移。
  字段比较序:`body_a` / `body_b` / `kind` / `anchor_a` / `anchor_b` /
  `rest_length`(仅 Distance,否则归一 `0.0`)/ `compliance`。刻意**不实现
  `Hash`**(`Vec3` 没有,缓存是排序 `Vec` + 二分)。
- 被否掉的两个朴素键,各自的静默失效场景写进文档并被测试钉住:
  `(body_a, body_b)` —— FFI id 绝不复用,同一对 body 上有两个关节是**常态**;
  `(body_a, body_b, kind)` —— 同一对 body 上两个 `Point`(锚点不同)或
  `Point`+`Fixed` 键碰撞、冲量互换。
- 存储**按行**不按关节:`JointLambdas` 持每行一个值并序号对齐。单个标量代表
  一个关节会把点关节的平动冲量放到角向行上 —— 本仓已经付过代价的「索引被
  静默重映射」的关节版。
- 碰撞测试**已实证有牙齿**:把 `Ord` 临时改成朴素 `(body_a, body_b, kind)` →
  **3 条失败**;改成 `(body_a, body_b)` → **5 条失败**;回退后文件与备份
  SHA256 逐字节一致。最锋利的一条是「同一对 body 上两个 `Point` 只差锚点」——
  两者都是 3 行且都在正确位置,**只有键能把它们分开**。
- 最强的一条确定性测试:走**真 `Solver::solve`** 的 2 帧 3 关节逐位比对,
  断言「装满 NaN / ±inf 的缓存与完全没有缓存**逐位不可区分**」。
- 新增 `build_joint_rows_into_with_warm` / `build_frame_rows_with_warm` /
  `FrameWarmStart` / `JointWarmStartCache`,doc 均注明**尚未接入运行时求解
  路径**,并新增 `KNOWN_GAPS #10`。`gvpe-constraint` 71 → **90**。

> ⚠️ **一处刻意的偏离**:接触路径的 `is_finite() && > 0.0` 守卫**没有**照搬
> 到关节。已核实 `joint.rs:567 / 606 / 631` 三处均为
> `lower = NEG_INFINITY, upper = INFINITY`,模块文档明写接触法向是「只推不拉」
> 而关节行是**双边** —— 负 lambda 在接触行按定义不可行(该丢),在关节行是合法
> 的「拉」冲量(丢了会**静默**扔掉所有拉向冲量,正好砍半最需要它的那批行的
> 收益)。实现改为单一原则「**有限且对该行可行**」,并用
> `joint_warm_start_preserves_negative_lambda_while_contact_drops_it` 把两半
> 钉在同一条测试里。

**Solver `solve_rows` 拆分(`gvpe-solver`,v0.15 —— `KNOWN_GAPS` #2 结构预备)**

- `Solver::solve` 拆成 `resize_scratch` → `solve_rows` → `integrate` →
  `tick_sleep`,把 Gauss-Seidel 行迭代段与全场景段分开。三个新项**全部私有**;
  `solve_rows` 正是下一批的接缝,但**故意不改成 `pub`** —— 扩大公开 API 该由
  引入岛作用域调用方的那一批决定。
- **逐位零漂移**:新文件 `crates/gvpe-solver/tests/golden_split_regression.rs`,
  `solve_golden_bits_are_bit_exact` 钉 **111 个 `to_bits()` 值**,零容差、无
  `approx`。顺序是「写测试 → 在**未改任何生产代码**的树上录值 → 重构 → 重跑」,
  机器比对 `compared=111 changed=0`。场景含真 `[normal,t1,t2]` 摩擦三行布局
  (否则 `sync_friction_bounds` 不触发)、三层堆叠、以及**子步 7 入睡**的
  `SLEEPER`;运动量作为前置断言钉住,防止场景退化成静止。
- 另两条集成测试锁住最容易在岛化时被改坏的性质:
  `sleeping_body_accumulated_force_stays_bit_zero_under_repeated_gravity`
  (`integrate` 里那处无条件清零 —— 早期版本用 `continue` 跳过静态体与睡眠体,
  睡眠体累积重力,唤醒时到过 **-19.09 m/s**)、
  `empty_row_set_still_integrates_and_ticks_sleep`。
- `gvpe-solver` 34 → **40**,test binary 27 → **28**。

> ⚠️ **`KNOWN_GAPS` #2 仍开放。** 本批是**纯结构预备,未做任何岛范围限制**。
> `flush_scratch` 仍 `fill(Vec3::ZERO)` 清掉两个完整 scratch 数组并遍历整个
> slab,所以**今天按岛调 `solve_rows` 仍不安全** —— 岛 N 的累积冲量会被岛 N+1
> 的第一次 sweep 抹掉。`solve_rows` 的 doc 已把这个前提写成明文。

**约束行按岛分区(`gvpe-runtime`,v0.15 —— `KNOWN_GAPS` #2 第一步)**

- `World::partition_rows_by_island()` → `RowPartition`:每岛一个桶、**含无行的
  空岛**,桶序 == `Islands::batches()` 的岛号升序。空岛必须保留 —— 未来 fan-out
  的单元数要等于岛数,否则「有行的岛」会被漏掉。
- **忠实性在构造期跑成断言**,不是文档承诺:字段私有 + 构造器私有 + 唯一构造
  路径,所以「这些性质成立」是**类型不变量**。P1 不丢不重(`seen` 位图 + 总数
  校验)、P2 桶内 `source` 严格升序(桶是输入的子序列)+ `row_bits_eq` 逐位比对、
  P3 两端点必须同岛。逐位比对用 `f32::to_bits` 而**不是** `PartialEq`
  —— `+0.0 == -0.0` 与 `NaN != NaN` 都会把「位不同」判成「相同」。
- 索引域设三道守卫:岛映射与 body 集不同步 → `StaleIslands`;死句柄 / 越界槽位
  → `StaleEndpoint`;桶索引越界 → `IslandIdOutOfRange`。解析链是
  `handle → bodies.get()(做 generation 校验)→ slot_index → slot_to_dense → 稠密`。
  **不能**直接读 `handle.index` 当槽位 —— 那跳过 generation 校验,被删的 body
  会被它复用后的槽位冒名顶替。
- **一处诚实发现**:任务书假设的「各桶拼接 == 输入行序」**只在输入已按岛分组
  时成立**,运行时的 `build_rows` 不保证。**没有把它粉饰成恒真**,而是做成受检
  标志 `order_preserved()`,并把两个分支都钉进测试(已分组 → `true`;
  交错 → `false`)。恒真的那部分(拼接是稳定的 group-by 置换)由 P1 + P2 保证。
- 测试场景必须是多岛否则测试是空的:新场景 = 3 个空间分离的簇(2 个接触驱动 +
  1 个关节驱动且零接触),测试体内断言 `island_count >= 3` **且** `== 3`。
  实测 `island_count=3, contact_manifolds=2, joint_rows=1, joints_skipped=0,
  constraint_rows=7`。
- `querying_the_partition_does_not_change_simulation_results`:该方法目前
  **无任何生产调用方**,故用两条等价 `World` 跑 30 帧、逐位比较(无容差)证明
  它确实无副作用;并断言场景确实在动,避免退化成「比较两个常量」。
- 测试 `gvpe-runtime` 51 → **59**、workspace 727 → **735**,0 删除 0 削弱。
- **首次把 `cargo doc` 跑进门禁并记录 26 条既有 rustdoc 告警**(见
  `BUILD_VERIFICATION.md` §2.16)。此前五道门禁没有一条会碰 rustdoc ——
  `broken_intra_doc_links` / `private_intra_doc_links` 是 rustdoc 的 lint,
  **clippy 根本不跑 rustdoc**,所以「clippy 零告警」不代表文档链接是好的。
  `cargo doc --workspace --no-deps` exit 0,但 6 个 crate 共 26 条:
  `gvpe-solver` 8 / `gvpe-ffi` 8 / `gvpe-graph` 6 / `gvpe-constraint` 6 /
  `gvpe-math` 3 / `gvpe-runtime` 3(最后 3 条是本批新引入的)。
  **明确不做选择性修补** —— 只修自己新引入的会让改动显得比实际干净,却留下
  26 条既有的;是否把 rustdoc 纳入门禁属独立决策,未拍板。

> ⚠️ **`KNOWN_GAPS` #2 仍然开放。** 求解路径**一字未改**:
> `world.rs` 里仍是单次 `solver.solve(&mut self.island_rows, ...)`。
> 逐岛调 `Solver::solve` 是**错的** —— 它内部的 `integrate` / `tick_sleep` /
> `flush_scratch` 都遍历**整个** `BodySlab`,逐岛调会让每个 body 被积分 N 次,
> 且 `flush_scratch` 会抹掉其他岛累积的冲量。真正启用并行需要 `gvpe-scheduler`
> 侧提供按岛 fan-out + **固定序归并**(按岛号升序串行写回,不能「谁先算完谁
> 先写」),那是后续批次。doc 里写明「不要因为它返回了正确的分区就以为岛级
> 并行已经生效」—— 本仓有过「看起来接上了其实没接」的先例。

**按岛 fan-out 接入帧循环(`gvpe-runtime` / `gvpe-solver`,v0.15 —— `KNOWN_GAPS` #2 第四步)**

上面那条 ⚠️ 说的是**分区已就绪但求解路径一字未改**。本批把求解路径接上:子系统
里那唯一一次 `Solver::solve(&mut island_rows, &mut bodies)`(整份扁平行序、一次
调用)换成「`resize_scratch` 一次 → 按岛号升序逐桶 `solve_rows` → `integrate_and_sleep`
一次」。上一条 ⚠️ 里点名的三个错误做法(`integrate` / `tick_sleep` / `flush_scratch`
遍历整个 `BodySlab`)本批逐一避开:前两段合成一个**只能整体调一次**的
`integrate_and_sleep`,`flush_scratch` 已在上一批按行集成员收窄。

- **本批零加速。** fan-out 是**串行**的 —— `gvpe-scheduler` 的 `pool()` 返回具体
  `SequentialPool`,其文档自述"不创建任何 OS 线程",本仓至今没有创建过任何线程。
  买到的是**保正确性的分解 + 将来上线程的接缝**。
- 新增 `RowPartition::bucket_rows_iter_mut()`:逐桶交出**定长** `&mut [ConstraintRow]`,
  **刻意不**交 `&mut [RowBucket]` —— `RowBucket` 的 `island` / `source` 是 `pub` 的,
  交出桶数组就能改 `source`(P2 失效)、改 `island`(P3 失效)、`push`/`pop`(P1 失效),
  而那三条正是 `RowPartition` 存在的全部理由。
- `RowPartition` 改为**就地重建**(`rebuild_into`):求解路径每子步都要分区,每次新建
  意味着**每子步 × 每岛**两次 `Vec` 分配;岛数不变时只清桶内容、刷新岛号,容量留下。
- `World::island_rows: Island`(整份扁平行序的求解缓冲)**被移除**:桶里本来就是
  `rows` 的副本,求解改写副本而 `self.rows` 逐位不变,故
  `WarmStartCache::capture_from(&self.keys, &self.rows)` 读到的仍是未被求解改写的
  那一份 —— **warm-start 行为不变**,却不必再每子步拷一次整表。
- `gvpe-solver` 恰好扩 3 项:`resize_scratch` / `solve_rows` 私有改 `pub`,新增
  `pub fn integrate_and_sleep`(`integrate` / `tick_sleep` **保持私有**,捆成一个
  `pub` 是为了让"只能整体调一次"在类型上更明显)。`Solver::solve` 签名与语义
  **均未变**,且它自己也走这个入口,故三段结构只有**一处**实现。
  `Solver` 全部字段私有,未加字段。
- **逐位等价有明确边界,不是无条件定理。** `sync_friction_bounds` 的 3 行一组判据
  只是「`bias != 0` 后跟两个 `bias == 0`」,**不检查那三行属于同一个接触**:
  接触法向行后面紧跟的必然是本组的 `t1` / `t2`,所以**接触永不误判**;但**关节行
  会** —— 距离 / 点关节的行带 `bias = -bias_beta * 误差 / dt`,整表扫描可能把它后跟
  **另一个岛**的两行零 `bias` 认成一组。fan-out 之后这种跨桶误识**不再发生**。
  故在「多个关节岛 + 至少一个带非零误差的关节」这类帧里,按岛 fan-out 与旧的整表
  扫描**可能有位差**,方向是把一个原本错误的摩擦界去掉了。本仓所有测试场景
  (含 123 常量 golden,实测 480/480 帧 `order_preserved()` 为真)**都不在这一类**,
  故实测无一 bit 变化。**没有**把它写成"永远逐位相同"。
- **证据**:新 `crates/gvpe-runtime/tests/golden_island_fanout.rs` —— **123 个
  `to_bits()`**,4 岛(堆叠+入睡 / 滑行+摩擦 / 距离关节 / 孤球**空桶**),480 帧 ×
  4 子步,**未改一个常量**;9 条前置断言先跑(岛数 `>= 3` 且 `== 4`、每帧
  `order_preserved`、每帧存在空桶、整场零退回、真的入睡、堆叠真的位移、关节真的
  被拉短、摩擦真的减速+自旋、孤球真的自由落体 > 100 m),任何一条不成立就直接失败。
  **独立的零变化证据**:`gvpe-solver` 的 111 个黄金常量是**本批之前**录的,本批
  `git diff` 未触碰该文件,它在 fan-out 下**仍然逐位通过**。
- **不静默回退**:`RowPartitionError` 在本管线不可达(五个变体逐条给证),但万一
  发生则**不继续按岛解**(此时"哪行属于哪个岛"已不可信),而是退回整份行序(位级
  正确)并把 `StepStats::partition_fallbacks` **加一**;正常帧该计数器**恒为 0**。
  不用 `panic` / `expect`:`World::step` 是 C ABI 可达入口,跨 FFI 边界 panic 直接
  abort 进程,且 `RuntimeError` 变体集合被 `gvpe-ffi` 的穷尽 `match` 钉住。
  测试三件事一起验:计数精确 / 不炸 / 结果与对照组**逐位相同**。
- 测试 `gvpe-runtime` 59 → **65**、`gvpe-solver` 46 不变、workspace 766 → **772**,
  0 删除 0 削弱;test binary 28 → **29**(新增 `golden_island_fanout.rs`,已用
  `cargo test --no-run --message-format=json` 实测可执行测试目标 13 → **14**,非推断)。
- `KNOWN_GAPS` #4 原称"其余缓冲均跨帧复用",本批使其**不再成立**(每子步 1 次
  `slot_to_dense` 分配)。**刻意不缓存**:它与 `dense_of_slot` 同源同构,区别是
  "现算 vs 读缓存" —— 增删体后不步进就调用分区 API 时缓存会是旧的,而稠密索引已
  整体左移,读旧缓存 = 本仓被咬过两次的**静默重映射的索引**。保留现算并登记进 #4。

> ⚠️ **`KNOWN_GAPS` #2 仍然开放 —— 缺的是线程,不是分解。** 见上,fan-out 是串行的。
> 剩下的一步是把 `Solver::solve_rows` 放到多个 OS 线程上按岛并发(需
> `gvpe-scheduler` 改造),届时「各岛不共享 body」是前提,而这正是本仓已钉住的前提。
>
> 另:`order_preserved() == false` 的**交错簇帧未做逐位钉定**(只能通过上面的关节
> 误配产生差异,已文档化但未构造测试场景);生产访问顺序**未直接观测** ——
> 顺序测试钉的是迭代器,与 `solve_partitioned` 循环的等同靠"唯一调用点 + 无重排"
> 的结构性论证(直接观测需加 `#[cfg(test)]` 访问日志,测试专用状态进生产码)。

**关节行统计上 C ABI(v0.15)—— 显式授权的 ABI 破坏批次**

- `GvpeWorldStepStats` 尾部**追加** `joint_rows` / `joints_skipped`,
  `9 × u32 = 36 B` → **`11 × u32 = 44 B`**(实测 `size_of=44`、`align_of=4`、
  无 padding)。**原有 9 个字段的偏移逐字节不变**
  (0/4/8/12/16/20/24/28/32),旧的字段读取路径照旧正确。
- **破 ABI 的依据三条,都现场核对过**(`git tag --list` 输出为空、
  `Cargo.toml` 的 `publish = false`):crate 不发布;仓库**零个 git tag**;
  **无外部消费者**(C ABI 面目前只被本仓 `examples/demo.c` + 集成测试使用)。
  这是拓宽一个 POD 最便宜的时刻 —— 等到有 Unity / Unreal binding 在消费,
  就得改成两套结构体或版本化句柄。
- ⚠️ **`joint_rows` 与 `constraint_rows` 重叠,不可相加。** `World` 先写接触行
  再写关节行,`constraint_rows` 累加的是写完后的**总**行长。**接触行数 =
  `constraint_rows - joint_rows`**。三条 doc comment 与生成的头文件里都写明了。
- 头文件用钉住的 cbindgen 0.29.4 重新生成(`--config cbindgen.toml`,非手改),
  并验证既有 C 消费者仍能编译:`cl /nologo /utf-8 /W3 /c examples/demo.c`
  → exit 0 零告警。
- 测试 `gvpe-ffi` 156 → **160**:11 字段偏移 + 逐槽魔数快照、44 字节 bytemuck
  往返、与同一场景 Rust 侧 `StepStats` 的逐字段交叉核对、点关节 12 行 vs 固定
  关节 24 行的行数展开。偏移由 `offset_from` 实测,**不是从注释断言的**。

**`cdylib` 动态库(v0.15)**

- `gvpe-ffi` 的 `crate-type` 加 `cdylib`:`["staticlib", "rlib", "cdylib"]`。
  此前本 crate **产不出任何可 `LoadLibrary` / `dlopen` 的动态库** —— Unity
  `DllImport` 与 Unreal 的动态加载路径都走不通。Rust 的 cdylib 默认只导出
  `#[no_mangle] pub extern "C"` 符号,正好就是本 crate 那 18 个 `gvpe_ffi_*`
  入口,不需要任何额外导出声明。
- **实测(`rustc 1.98.1` + MSVC)**:
  - `cargo build -p gvpe-ffi --release` exit 0 → `gvpe_ffi.dll`(319,488 B)/
    `gvpe_ffi.dll.lib`(5,780 B)/ `gvpe_ffi.lib`(13,485,874 B)/
    `libgvpe_ffi.rlib`(505,186 B)四件套齐出;
  - `dumpbin /EXPORTS`:`gvpe_ffi_*` **18 个**,与头文件声明逐个对应,
    **非 `gvpe_ffi_*` 的导出 0 个**(无 Rust 内部符号泄漏);
  - 一条**只**用 `LoadLibraryA` + `GetProcAddress`(不链接 import lib)的
    独立 C 程序实测:18/18 符号解析成功,经 DLL 跑完 200 帧 `step_world`,
    距离关节末态间距 `1.000851`(rest `1.0`,容差 `2e-3`),**全部 PASS**。
- 新增守护测试 `crate_declares_cdylib_for_dynamic_loading`(`tests/abi.rs`),
  逐条 pin 住 `cdylib` / `staticlib` / `rlib` 三者都在 —— 少任何一个都是另一种
  回归(丢 `cdylib` = 产不出 DLL,丢 `staticlib` = C 链接期路径断,
  丢 `rlib` = 仓内 crate 与测试无法 import)。`gvpe-ffi` 156 → **157**。
- **分发注意**:`dumpbin /DEPENDENTS` 实测该 DLL 链的是**共享** CRT
  (`VCRUNTIME140.dll` + `api-ms-win-crt-*`),故目标机需装
  **VC++ 2015-2022 Redistributable**。好处是与宿主进程共用同一份 CRT,
  不存在双 CRT 堆不认的问题。
- **已知未验证项(如实登记)**:FFI 边界理想上应 `panic = "abort"`,但 stable
  不支持 per-package 的 panic override,故构建时是 `panic = "unwind"`。
  现状靠代码自身的 `catch_unwind` 兜住并映射到错误码 `6`。一旦某条
  `extern "C"` 路径漏了 `catch_unwind`,panic 逃逸会 abort 整个宿主进程 ——
  对 DLL 而言后果比 staticlib 更重。**本批未做逐路径覆盖审计。**
  详见 `BUILD_VERIFICATION.md` §2.15。

**关节(v0.14)**

- `gvpe_runtime::World` 新增 `add_joint` / `remove_joint` / `joint_count` /
  `joint` / `joints`。`JointSpec` 的三种变体(球窝 / 距离 / 固定)正式接入
  帧循环:关节行**追加在接触行之后**(与 `build_frame_rows` 行序一致),
  并作为 union-find 的边参与物理岛构建 → 刚性相连的两体必落进同一岛。
  `gvpe-runtime` 的 `KNOWN_GAPS` #1 由「开放」改为「已关闭」(`9fd19d8`)。
- **3 个 `extern "C"` 关节入口**(C ABI 表面 15 → 18):
  `gvpe_ffi_add_joint` / `gvpe_ffi_remove_joint` / `gvpe_ffi_joint_count`,
  以及新 POD `GvpeJointDesc`(44 字节 / 4 对齐 / 无 padding)与
  `GVPE_JOINT_POINT`(0) / `GVPE_JOINT_DISTANCE`(1) / `GVPE_JOINT_FIXED`(2)
  三个 `#define` 常量(`7b966cf`)。
- `gvpe-runtime` 补 `pub use gvpe_constraint::{compare_joint_specs, JointSpec}`
  再导出。**这同时修掉一个既有 API 缺口**:`JointSpec` 早就是
  `World::add_joint` 的公开签名参数,在此之前下游 crate 根本没法命名该类型。
  `gvpe-ffi` 得以**不**引入 `gvpe-constraint` 依赖(该 crate 刻意只依赖
  `gvpe-runtime`,以免把 `gvpe-solver` 拉进公开类型图)。
- `StepStats` 新增 `joint_rows` / `joints_skipped` 两个诊断计数。

**C ABI 表面(`gvpe-ffi`)**

- 5 个 `extern "C"` 生命周期入口:`gvpe_ffi_runtime_create` /
  `gvpe_ffi_runtime_destroy` / `gvpe_ffi_step` / `gvpe_ffi_body_count` /
  `gvpe_ffi_body_get_transform`,全部用 `catch_unwind` 包裹(`c3361a6`)。
- body state storage:runtime 内部以 `Slab<BodyState>` 承载 body 状态,
  构造时由 `RuntimeDescriptor` 的 `initial_transform` 灌入(`1b90435`)。
- 3 个场景控制入口:`gvpe_ffi_body_set_transform`(teleport)/
  `gvpe_ffi_collision_query`(GJK + EPA 窄相位只读查询)/
  `gvpe_ffi_step_advanced`(substeps + flags 参数化步进)(`1b90435`)。
- `GVPE_STEP_FLAG_APPLY_GRAVITY` / `GVPE_STEP_FLAG_APPLY_DAMPING` 两个位标志,
  以及 `GvpeQuery` / `GvpeCollisionResult` / `GvpeStepParams` 三个 `#[repr(C)]`
  POD 结构体(`1b90435`)。
- `step` 实现真实物理推进(半隐式 Euler `v += g·dt; x += v·dt`),
  `body_get_transform` 读到的是积分后的 transform(`1b90435`)。
- 4 个 `gvpe_ffi_mock_*` 注入钩子,由 `mock` feature 门控,生产构建不导出
  (`b5692ba`)。

**碰撞(`gvpe-collision`)**

- SAP 广相 + GJK / EPA 窄相 + 接触流形(`74802a4`)。
- BVH 广相 `bvh_broad_phase`、SAT 专路径、**多点接触流形**(`267a22e`)。
- 新增 55 项测试,并实测 SAP / BVH 两套算法的 pair 集等价性(`8fb9203`)。

**并查集 island 检测(`gvpe-island`)**

- crate 骨架接入 workspace(`a967b69`)。
- union-find 连通分量检测 + island 统计 + 确定性编号 + 供调度器消费的
  `batches`(`bffde4d`)。

**形状 / 图谱 / 工具 crate**

- `gvpe-shape`:Sphere / Box3 / Capsule / Plane / ConvexHull 形状描述(`f851f33`)。
- `gvpe-graph`:物理知识图谱 `GraphStore` / `NodeKind` 存储与查询(`48cc4ec`)。
- `gvpe-mock`:FFI 错误码全矩阵回归工具 crate(`efc9676`)。
- `gvpe-it`:跨 crate 集成测试 crate(`ef879de`)。
- 动力学 / 求解器 / 调度器主体:`RigidBodyState` + 4 阶段 step
  (`44f4b0d`)、Sequential Impulse + warm-start + sleep(`a31f482`)、
  任务图 + 4 阶段调度(`431ce59`)。

**帧循环与碰撞响应闭环(`gvpe-runtime`,v0.12)**

- 新 crate `crates/gvpe-runtime/`:把此前**从未被任何一层接起来**的
  `gvpe-collision`(出流形) / `gvpe-constraint`(出约束行) /
  `gvpe-solver`(求解)串成完整子步管线:同步形状+AABB → 宽相(BVH) →
  窄相 → 流形规范化 → 岛构建 → 重力累积 → 约束行构建(warm-start) →
  求解+积分 → 护栏 → warm-start 快照(`3df5604`)。
- 解析窄相(球-球 / 球-盒闭式解):`gvpe_collision::narrow_phase_manifold`
  只对 Box × Box 走多点裁剪,其余一律 GJK+EPA,实测该路径法向不可靠
  (球穿地、球-球对撞法向带出 y/z)。为此把 `Obb` / `as_box` /
  `closest_point_on_obb`(三者本已是 `pub`,仅未从 crate 根导出)补进
  `gvpe-collision` 的 re-export,未改动任何既有签名。
- 护栏:限速(默认关,会静默改动量)、发散守卫(默认开,`NaN` 位姿回滚到
  上一步可信状态)、唤醒「已入睡但本步无任何接触」的体。
- 43 项新测试(窄相 11 / 世界白盒 5 / 场景 26 + doctest 1),含动量
  **逐位**守恒、碰撞**不增**动能、堆叠收敛到解析高度、入睡后**逐位零**
  抖动、两次独立构造的世界逐位一致等守恒律断言。

**C ABI 接入帧循环(`gvpe-ffi`,v0.13)**

- C ABI 从 13 扩到 **15 个 `extern "C"` 入口**,新增
  `gvpe_ffi_step_world`(完整帧循环,含碰撞响应 / 摩擦 / 堆叠 / 入睡)与
  `gvpe_ffi_body_set_inertia`(覆盖主轴对齐对角惯量)。
- 新增 POD `GvpeWorldStepParams`(`f32 + u32 + u32` = 12 B)与
  `GvpeWorldStepStats`(`9 × u32` = 36 B,9 个统计字段对应
  `gvpe_runtime::StepStats`)。
- 新增上限常量 `GVPE_MAX_WORLD_SUBSTEPS = 64` /
  `GVPE_MAX_WORLD_ITERATIONS = 256`:子步数与迭代数都线性放大单帧求解开销,
  不设上限则 C 端误传 `UINT32_MAX` 会跑满宿主 CPU。
- 新增错误码 `GVPE_ERR_STEP_FAILED = 10`(帧循环内部步骤失败);
  `RuntimeError` 的 5 个变体收敛到 4 个码(复用 `4` / `8` / `9` + 新增 `10`),
  既有 `1..=9` 不重编号。
- `gvpe-ffi` 新增 `gvpe-runtime` 依赖,收敛了
  `30_integration_test_spec_template.md` 依赖矩阵里登记的偏差。
- `set_inertia` 的惯量参数刻意用 `*const f32` 而非 `*const [f32; 3]`,
  让 cbindgen 生成 `const float *` 而不是 C 端传 `float*` 会告警的
  `const float (*)[3]`。
- 新增 `crates/gvpe-ffi/tests/step_world.rs`(21 项,走公开 API):
  ABI 布局快照 / 参数校验 / 落地静置 / 4 盒堆叠收敛 / 零重力 /
  `dt = 0` no-op / 确定性 / 增删 body 后的世界重建 / 惯量。
  断言容差全部来自实测探针(球落地 `0.49914837`、4 盒
  `[0.49973, 1.49944, 2.49944, 3.49941]`)。
- `examples/demo.c` 新增 `demo_step_world()` 段:落地静置高度 + 入睡零速 +
  子步越界被拒的实测演示。

**场景构建能力(`gvpe-ffi`,v0.11)**

- C ABI 从 8 扩到 **13 个 `extern "C"` 入口**,新增
  `gvpe_ffi_add_body` / `gvpe_ffi_remove_body` / `gvpe_ffi_set_gravity` /
  `gvpe_ffi_body_set_velocity` / `gvpe_ffi_body_get_velocity`(`c15d9f2`)。
- `remove_body` 采用**保序压缩**而非「与末尾交换」—— C 端常按索引持有
  引用,交换会让引用静默指向别的物体。
- cbindgen 生成并提交头文件 `crates/gvpe-ffi/include/gvpe.h`(按
  `26_tech_selection.md` D-26 §124 选用「生成 + 提交」而非 build.rs:
  头文件是 ABI 契约,应由布局守护测试守门,而非「构建时自动变了没人发现」)。
- `examples/demo.c`(C 端使用示例)。

**约束翻译层(`gvpe-constraint`,v0.11)**

- 新 crate:把 `ContactManifold` / `JointSpec` 翻译成求解器的 `ConstraintRow`,
  并提供 `WarmStartCache` 跨帧缓存法向冲量(`47c6242`)。
- 补上依赖矩阵里「被两个 crate 同时引用为消费者却不存在」的那一环。
- `frame` 模块的流形规范化是顺序不变性(DEC-006)的实现:行序即语义,
  规范化把同一组接触的不同输入排列收敛到同一行序。

**发布流程 / 可移植性(v0.11)**

- `deny.toml` 静态审查、`CHANGELOG.md`(本文件)、
  `docs/06_process/39_release_checklist.md` 可执行化(`bbe9aff`)。
- `examples/rust/{free_fall,broad_phase}` 实测跑通。

**工程门禁(本轮)**

- 仓库根 `examples/`:两个已实测跑通的 Rust 侧使用示例(自由落体 / SAP 广相),
  并接入 CI 每次 PR 自动运行(`.github/workflows/ci.yml` 的
  "Examples (Rust 使用示例)" 步骤)。
- 仓库根 `CHANGELOG.md`(本文件)与仓库根 `examples/README.md`。
- `docs/06_process/39_release_checklist.md` 从空模板改为可执行清单。

### Fixed

**默认惯量导致堆叠失稳(`gvpe-ffi`,v0.13)**

- `add_body` 写入的对角惯量原取「同包围球的实心球」近似
  `I = 2/5·m·r²`(`GvpeBodyDesc` 是已冻结 POD、不能加惯量字段,故用启发式)。
  v0.13 探针从 C ABI 走 4 盒堆叠实测:该默认下收敛到
  `[0.500, 33.211, 43.717, 48.153]` —— 堆叠炸飞;改为逐形状精确值后收敛到
  `[0.500, 1.499, 2.499, 3.499]`。机理:角冲量按 `1/I` 缩放,`I` 偏大 →
  角响应偏弱 → 立方体在角接触处无法靠转动吸收切向冲量,线性部分独自承担
  全部修正,误差在堆叠中逐层放大。**惯量偏大在多接触场景里不是保守的保守,
  是失稳源。** 改为球 `2/5·m·r²`、盒 `m/3·(h_j²+h_k²)`、平面全 0,
  与 `gvpe_runtime::BodyDesc::cube` / `::sphere` 给出的惯量逐位一致。
  回归锁见 `tests/step_world.rs` 的
  `default_inertia_equals_explicit_solid_cube_inertia_bitwise`。

**求解器 / 帧循环(v0.12,均为本轮之前就存在、因「step 从未接碰撞响应」而从未暴露)**

- **SI 循环没有真正迭代**(`gvpe-solver/src/solver.rs`):`solve_row` 用
  `j_dot_v` 读 body 当前速度算 `delta_lambda`,而冲量在扫描期间只累加进
  scratch、要到循环结束后的 `integrate` 才写回 —— `iterations` 次循环读到
  同一份速度,等效于「把该施加 1 次的冲量施加了 iterations 次」。实测
  20 次迭代的对撞从 ±2 m/s 被打到 ±58 m/s,动能从 4 J 涨到 26471 J。
  修法:每次扫描前把上一扫描的冲量刷进 body 速度(block Gauss-Seidel);
  修复后 max 动能 = 4.000000 = 初始动能(`3df5604`)。
- **睡眠期间累计外力无限累积**(`gvpe-solver/src/solver.rs`):`integrate`
  用 `continue` 跳过静态体与睡眠体,把 `accumulated_force` 的清零也一并跳过
  了。重力因此在睡眠期间不断叠加永不清理,唤醒瞬间一次性施加 —— 实测
  静置入睡的球被 teleport 后第一帧速度 -19.09 m/s(应为 -0.16)。修法:
  把读取与清零提到两个 `continue` 之前(`3df5604`)。
- **槽位号会撞车**(`gvpe-solver/src/body.rs`):`insert_*` 用
  `slab.active_count()` 当 `slot_index`,而它在 `remove` 后变小,于是
  「删一个再新增」会让新 body 拿到在用 body 已占用的槽位;求解器正是按
  `slot_index` 索引冲量 scratch,撞槽位等于两个 body 的冲量被累加进同一格。
  修法:改单调游标分配 + 新增 `slot_high_water()`,`solve` 按槽位上界
  (而非活跃 body 数)给 scratch 定尺寸(`3df5604`)。
- **cbindgen 头文件三处缺陷**(上一版生成的头文件 C 端照抄编译不过):
  私有类型 `*mut RuntimeInner` 泄漏 → 改 `*mut c_void`;
  `#[repr(transparent)]` 被降级成 typedef 导致 C 端二级指针 → 改
  `#[repr(C)]`;`[export.pre_body]` 注入的非标准零长数组使 C 端
  `sizeof` 得 1 而 Rust 侧是 8 → 去掉。修后 C 端视图为
  `typedef struct GvpeRuntime { void *inner; } GvpeRuntime;`。

- **MSRV 违规**:`gvpe-it` 的 `fail_count()` 被声明为 `const fn` 但体内调用
  `Vec::len` —— 该 API 直到 Rust 1.87 才 const 化,高于本仓 MSRV 1.75。
  修法是去掉 `const`(该函数不需要 const 化)(`d0aceb6`)。
- **CI 门禁恒为红(AC-02)**:依赖检查原用 `cargo tree --workspace` 做 grep,
  而 `--workspace` 会把每个成员自身也打印成一行,必然命中 Graph 关键字。
  改为显式列出仿真空间 crate 再检查依赖边(`1b15194`)。
- **CI 从不触发**:`on.push` / `on.pull_request` 原先写的是另一个分支名,
  导致 `dev` 上的 push / PR 完全不触发 workflow(`a962089`)。
- **`cargo test` 编译失败**:workspace feature union 导致 `RuntimeInner` 构造器
  不一致,统一为 `new()`(`9849ff5`)。
- `cargo fmt` 门禁此前为红,补齐 22 个文件的格式化(`3a5c258`)。
- clippy 诊断清零:`gvpe-ffi` / `gvpe-solver` / `gvpe-math` / `gvpe-it` /
  `gvpe-mock` 逐 crate 收敛到 0(`9003b13`、`e122ea4`、`d8a6edc`、`d0aceb6`、
  `abe7409`)。

- **岛统计在删体后失真(v0.14)**。`World::build_islands` 把
  `body.slot_index` 当稠密索引用,但两者**不同域**:前者来自只增不减的分配
  游标(`BodySlab::slot_high_water`),删体后会**大于**稠密体数;而 `Islands`
  的 `body_count` 参数是稠密数,`normalize_edges` 会把 `端点 >= body_count`
  的边**静默丢弃**。探针实测:加 3 球 → 删中间那个 → step,两个重叠的球报
  `islands=2, largest=1`(窄相明明产出了 1 个接触流形)。修法:新增
  `dense_of_slot: Vec<u32>` 映射,所有边端点一律转成稠密索引(`9fd19d8`)。
- **`gvpe.h` 里的嵌套块注释(v0.14)**。`body_set_inertia` 的 Rust doc 写了
  `const float* inertia /* 3 个 f32 */`;cbindgen 把 doc comment **原样**抄进
  头文件,而 **C 注释不嵌套** —— 内层 `*/` 提前终止了外层 `/** */`,把 `);`、
  反引号、中文说明全当成 C 代码吐进 `gvpe.h`,`cl /c` 直接报语法错误。
  **即本仓的 C ABI 表面自 v0.13 引入该行起就从未被成功编译过**
  (`examples/demo.c` 对 `gvpe_ffi_body_set_inertia` 的既有调用也因此编不过)。
  修法:该行改用 `//` 行注释;并新增守护测试
  `header_has_no_nested_block_comments`(逐字节扫描头文件,断言不存在
  「`/*` 出现在已打开的注释内部」与孤立的 `*/`)。该测试的有效性已实证 ——
  对修复前的头文件跑同一套扫描逻辑会在第 586 行判出并失败(`7b966cf`)。
- **`RuntimeInner` 的两处关节索引陷阱(v0.14)**。① 关节必须活过 `World`
  重建:`ensure_world` 在 body 集合变化时**从零重建** `gvpe_runtime::World`,
  而 `World` 的关节活在自己的存储里 —— `add_body` / `remove_body` /
  `body_set_inertia` 任一被调用,全部关节就会**静默消失**且 C 端拿不到任何
  报错。故关节表放在 `RuntimeInner` 作唯一真值,重建后逐个重施。
  ② `remove_body` 是**保序压缩**(更高索引整体前移),关节里的 `body_a` /
  `body_b` 若不跟着重映射,原本连 body 0 与 body 2 的关节会在删掉 body 1
  之后**静默地**改成连 body 0 与 body 1 —— 不报错、不掉帧,只在画面上表现为
  「绳子接到了旁边那个物体上」(`7b966cf`)。
- **9 处 path 依赖缺 `version`,`cargo deny check` 恒为红(2026-10-06)**。
  `deny.toml:39` 设了 `wildcards = "deny"`,而 cargo-deny 判定「通配依赖」的依据是
  依赖声明里**有没有 `version` 字段** —— 只有 `path` 而没有 `version` 的依赖会被
  归入 `PathOnly` 一类并被直接拒绝。本仓 17 条 path 依赖里有 **9 条缺 `version`**,
  且**仓库自身不一致**:`crates/gvpe-it/Cargo.toml` 写对了(样板),而
  `gvpe-runtime`(3 处)/ `gvpe-ffi`(2 处)/ `gvpe-constraint`(1 处)/
  `examples/rust`(3 处)漏了。补齐 `version = "0.1.0"` 后
  `cargo deny check`(0.20.2)**exit 0**,四项
  `advisories / bans / licenses / sources` 全 ok。详见
  `BUILD_VERIFICATION.md` §2.8.3。

### Changed

- **`cargo deny check` 首次本地实跑(2026-10-06)**。此前从未执行过,首次执行
  **失败**(exit=2),修复后 exit 0。残留 7 条 `license-not-encountered`
  告警(`0BSD` / `BSD-3-Clause` / `BSL-1.0` / `CC0-1.0` / `ISC` / `MPL-2.0` /
  `Unicode-DFS-2016` 在当前依赖图中未被使用)与 1 条 `syn` 多版本告警,
  是否静音**尚未拍板**。
  —— **状态更新(2026-10-06):上一条原文保留,「尚未拍板」已定案。** `deny.toml`
  设 `unused-allowed-license = "allow"` 静音,但**保留** allow 列表里的 7 条
  不删 —— allow 列表是**声明的合规政策**,未用到的条目是对未来依赖的预留
  (`MPL-2.0` 注释着「cbindgen - 评估中」,而 cbindgen 是构建期工具、不在运行时
  依赖图里,必然命不中)。删条目会把一次政策变更变成紧急事故。实测报告
  130 行 → 96 行,`license-not-encountered` 计 0,只剩预期内的 `syn` 那一条。
- **跨平台 5 个 target 首次本地编译通过(2026-10-06)**。补装 3 个交叉 target 的
  std 后,`cargo check --workspace --all-features --all-targets` 在
  `x86_64-pc-windows-msvc` / `x86_64-unknown-linux-gnu` /
  `aarch64-unknown-linux-gnu` / `x86_64-apple-darwin` / `aarch64-apple-darwin`
  上**全部 exit 0、零告警**。**边界**:本机无交叉链接器,只到 `check`(不产出
  可执行文件),覆盖面**小于** CI 在各原生 OS 上的 `cargo build` + `cargo test`,
  首次 CI 结果仍待回填。详见 `BUILD_VERIFICATION.md` §2.12。
- MSRV 门禁改为只依赖 `cargo +1.75.0` 显式指定 toolchain,不再用
  `rustup override set`(override 若在步骤中途失败会残留在 runner 上),
  并补上此前缺失的**默认 feature 组合**检查。
- MSRV 步骤移除 1.75 的 clippy 组件安装 —— 该 job 从不在 1.75 上跑 clippy。
- 跨平台矩阵补记逐 target 的配对依据(其中 `macos-latest` 是 arm64 主机,
  `x86_64-apple-darwin` 一行属交叉编译)。
- `rustfmt.toml` 的 nightly-only 死配置已登记到 `BUILD_VERIFICATION.md` §3
  (实测:6 个选项在 stable 上被静默忽略,CI 与本地 nightly 的 fmt 结果可能不一致;
  本轮未改配置,仅记录)。
- **MSRV 1.75 → 1.98.1(2026-10-06)**。`Cargo.toml` 的 `package.rust-version`、
  `rust-toolchain.toml` 的 `channel`(由 `stable` 钉死为 `1.98.1`)、`clippy.toml`
  的 `msrv` 三处同步改为 1.98.1。**迁移原因:1.75 从未被实测过** —— 本机从未
  安装 1.75 toolchain,仓库对外声明的「最低支持 Rust 1.75」没有任何一次成功
  编译作证;改为 1.98.1 后,「声明 = 实际构建 = CI 门禁验证」三者一致,该声明
  才可被验证。这是**对下游的破坏性变更**(见 `BUILD_VERIFICATION.md` §6.3)。
- **MSRV 门禁覆盖范围扩大(2026-10-06)**。CI 步骤名从
  `MSRV build check (rustc 1.75.0)` 改为
  `MSRV build check (rustc 1.98.1, 含测试与基准目标)`,命令由
  `cargo +1.75.0 check ...` 改为 `cargo +1.98.1 check ...`,且**三条都加了
  `--all-targets`** —— 覆盖面从「仅 lib / bin」扩到「含 `#[cfg(test)]` /
  `tests/` / `benches/`」。旧 MSRV 1.75 下不敢加,是因为 dev-dep
  `proptest 1.11.0` 声明 `rust-version = 1.85` > 1.75 会让门禁恒为红;
  1.98.1 > 1.85,该阻塞消失。
  本地实测(2026-10-06,`rustc 1.98.1 (48a229cea 2026-09-01)`):
  `cargo check --workspace --all-features --all-targets` **exit 0**。
- CI 各 job(主 / MSRV / 跨平台矩阵)的 toolchain 安装从
  `dtolnay/rust-toolchain@stable` 改为 `dtolnay/rust-toolchain@master` +
  `toolchain: 1.98.1`。
- `README.md` / `BUILD_VERIFICATION.md` / `examples/README.md` 同步校准 MSRV
  **现状**陈述(新增 `BUILD_VERIFICATION.md` §2.11.4;1.75 时期的分析原文与
  历史条目一律保留不改)。

### Known limitations(发布前必读)

- **C ABI 步进分两个入口**。`gvpe_ffi_step` / `gvpe_ffi_step_advanced` 走的
  仍是 FFI 层自己的半隐式 Euler 积分(**无**碰撞响应);完整帧循环在
  `gvpe_ffi_step_world`(v0.13 新增,委托 `gvpe_runtime::World::step`)。
  两者共用同一份 body 状态存储,交替调用合法,但**不建议混用**:帧循环的
  接触求解会改写解析积分的输入状态。`step` 的解析解契约已被
  `gvpe-it` 的 `case_it_06` 锁定,故 v0.13 选新增入口而非改它的语义。
- **不产出 `cdylib`**。`gvpe-ffi` 的 `crate-type` 是
  `["staticlib", "rlib"]`,没有动态库,无法 `dlopen` / Unity `DllImport`。
  —— **状态更新(2026-10-06):上一条原文保留,此项已关闭。** `crate-type` 已加
  `cdylib`,`gvpe_ffi.dll` 首次构建 + `LoadLibrary` 动态加载实证通过
  (18/18 导出符号)。**残留**:需 VC++ 2015-2022 Redistributable(共享 CRT),
  且 `catch_unwind` 的逐路径覆盖度尚未审计。详见 `BUILD_VERIFICATION.md` §2.15。
- **惯量仅对角**。`inv_inertia_diag` 是 3 分量对角量,无完整惯量张量;
  非均质体 / 视觉形状与碰撞代理不一致时需由调用方用
  `gvpe_ffi_body_set_inertia` 自行覆盖。
- **`ConvexHull` 参与的接触法向不可靠**。`gvpe_collision::narrow_phase_manifold`
  只对 Box × Box 走多点裁剪,其余走 GJK + EPA;实测该路径对球体类组合产出
  错误法向。`gvpe-runtime` 已在帧循环侧补了球-球 / 球-盒的闭式解,
  但**凸包组合仍回落到 GJK+EPA**,已记为「未验证」
  (`crates/gvpe-runtime/src/lib.rs` 的 `KNOWN_GAPS` #3)。
- **无 CCD**。大 `dt` 下可穿透(实测 `dt = 0.5` 时球穿过 10 半边长的地面);
  护栏只保证**不发散**,不保证**不穿透**。
- **关节(joint)未接入帧循环**。`gvpe_constraint::JointSpec` /
  `build_joint_rows_into` 已就绪,但 `gvpe-runtime` 恒传空切片。
  —— **状态更新(2026-10-06):上一条原文保留,此项已关闭。** `World::add_joint`
  等 5 个方法已落地,关节行进入约束行并作为 union-find 边参与岛构建,
  C ABI 侧亦有 `gvpe_ffi_add_joint` / `remove_joint` / `joint_count`
  三个入口(`9fd19d8`、`7b966cf`)。**残留**:关节的 warm-start 未接
  (`build_joint_rows_into` 本身无 warm 参数);`GvpeWorldStepStats` 未加
  独立关节字段(关节行已计入既有的 `constraint_rows`,加字段属 ABI 变更,
  留待单独的批次)。
  —— **状态更新(2026-10-06):上一条原文保留,后半句已关闭。** 那个「单独的
  批次」就是本轮:`GvpeWorldStepStats` 尾部追加 `joint_rows` / `joints_skipped`,
  36 → 44 字节,原有 9 个字段偏移逐字节不变(实测 `size_of=44` / `align_of=4`)。
  ⚠️ 两个数**重叠、不可相加**:接触行数 = `constraint_rows - joint_rows`。
  **残留**:关节的 warm-start 仍未接。
- **岛级并行未启用**。`gvpe-runtime` 已产出 `Islands::batches()`(按岛号
  升序、顺序稳定),但求解按行序串行 —— 串行是确定性的前提之一。
- **MSRV 门禁不覆盖测试目标**。`cargo check` 不编译 `#[cfg(test)]` / `tests/`
  / `benches`;且因 `proptest 1.11.0` 声明 `rust-version = 1.85` > MSRV 1.75,
  直接加 `--all-targets` 会让门禁恒为红。修复路径见
  `BUILD_VERIFICATION.md` §2.11.3。
  —— **状态更新(2026-10-06):上一条原文保留,此处记录其阻塞已解除。** MSRV
  上调到 1.98.1 后,`proptest 1.11.0`(声明 1.85)不再高于 MSRV,CI 的三条
  MSRV 检查均已加 `--all-targets`,`#[cfg(test)]` / `tests/` / `benches/`
  **已进入**门禁覆盖;本地实测 `cargo check --workspace --all-features
  --all-targets` 在 1.98.1 上 exit 0。详见 `BUILD_VERIFICATION.md` §2.11.4。
- **无 lockfile**。`.gitignore` 忽略 `Cargo.lock`,MSRV 门禁与 `cargo deny`
  每次重新解析依赖,结果随上游漂移(`BUILD_VERIFICATION.md` §2.8.2)。
- **`cargo deny` 从未本地执行过**。`deny.toml` 的静态审查结论与预期告警见
  `BUILD_VERIFICATION.md` §2.8.1。
  —— **状态更新(2026-10-06):上一条原文保留,此项已关闭。** `cargo-deny 0.20.2`
  首次实跑**失败**(exit=2,`bans` FAILED),根因是 `[bans] wildcards = "deny"`
  与 **9 处缺 `version` 字段的 path 依赖**(`gvpe-runtime` 3 处、`gvpe-ffi` 2 处、
  `gvpe-constraint` 1 处、`examples/rust` 3 处 —— 仓库自身不一致,`gvpe-it` 写对了)
  相撞;补齐后重跑 **exit 0,四项全 ok**。残留 7 条 `license-not-encountered`
  告警,是否静音尚未拍板。详见 `BUILD_VERIFICATION.md` §2.8.3。
  —— **状态更新(2026-10-06):「尚未拍板」同日定案**,`unused-allowed-license`
  设为 `allow` 静音,allow 列表 7 条**保留不删**(理由见本节 `Changed` 段)。
- **跨平台 5 个 target 从未本地编译过**。本机只装了 host target 的 std,
  逐 target 核查见 `BUILD_VERIFICATION.md` §2.12。
  —— **状态更新(2026-10-06):上一条原文保留,此项已关闭。** 补装 3 个交叉
  target 的 std 后,5 个 target 的
  `cargo check --workspace --all-features --all-targets` **全部 exit 0、零告警**。
  **边界**:本机无交叉链接器,只到 `check`(不链接),覆盖面**小于** CI 在原生 OS
  上的 `cargo build` + `cargo test`,首次 CI 结果仍待回填。另记录一个坑:本机
  存在**两份 1.98.1 toolchain**,必须经 rustup shim 调用才能选中带交叉 std 的
  那份,直连 `bin\rustc.exe` 会得到 4 个 target 各 15–16 个 `E0463`。
- **版本号体系未收敛**。15 个 crate 的包版本恒为 `0.1.0`,而文档 / 路线图
  使用 v0.3–v0.12;两者并存且不互相映射(`BUILD_VERIFICATION.md` §6)。


[Unreleased]: https://github.com/UlyssesLeoLee/Physis/compare/HEAD...HEAD
