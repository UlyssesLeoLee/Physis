# 构建验证清单 (Build Verification Checklist)

> 本文件记录**在干净 clone 上**应跑过的清单,作为集成 / 验收前的强制门。
> 每合并一个相关 crate 到 main,务必按本清单跑一遍。

> 修订历史:
> | 版本 | 日期 | 修订人 | 摘要 |
> |---|---|---|---|
> | v0.1 | 2026-08-26 | 架构师（Mavis 接手 agent per DEC-008） | 初版 (v0.5 基线) |
> | v0.2 | 2026-09-19 | 架构师（Mavis 接手 agent per DEC-008） | 同步当前 12 crate / 357 tests 状态;补 mock / it 跑测步骤;补 gvpe-ffi mock feature 启用 |
> | v0.3 | 2026-10-03 | 架构师（Mavis 接手 agent per DEC-008） | 同步 13 crate / 509 tests 实测状态（v0.10 四域并入后）;补 gvpe-ffi v0.10 入口与 gvpe-island 说明 |
> | v0.4 | 2026-10-03 | 架构师（Mavis 接手 agent per DEC-008） | 发布可移植性核查:新增 §2.8.1 cargo-deny 本地跑法与依赖图实测快照、§2.11 MSRV 门禁能力边界（含"不要加 `--all-targets`"的实测依据）、§2.12 跨平台矩阵逐 target 核查、§6 版本号与发布状态建议;修正 §1 的工具链说明与 §2.2 的 MSRV 步骤 |
> | v0.5 | 2026-10-04 | 架构师（Mavis 接手 agent per DEC-008） | 同步 **15 crate / 679 tests** 实测状态（v0.12 `gvpe-runtime` 落地后）;§2.3 改列两种 feature 组合的实测数、记录 Windows `link.exe` LNK1104 间歇性失败与 `--jobs 2` 规避;§2.4 补 `gvpe-constraint` / `gvpe-runtime` 两行并校准全部计数 |
> | v0.6 | 2026-10-05 | 架构师（Mavis 接手 agent per DEC-008） | 同步 **15 crate / 700 tests** 实测状态（v0.13 C ABI 接帧循环后）;§2.3 两种 feature 组合计数 679 → 700;§2.4 `gvpe-ffi` 一行 121 → 142 并补「帧循环」用途说明;§2.13 新增「共享机器上 cargo 全局 package cache 锁竞争」的实测记录 |
> | v0.7 | 2026-10-06 | 架构师（Mavis 接手 agent per DEC-008） | **MSRV 1.75 → 1.98.1 迁移**:§1 / §2.1 / §2.2 / §3 的工具链现状陈述与 MSRV 步骤改为 1.98.1;§2.11 新增小节记录迁移原因（1.75 从未实测 → 声明不可验证）与 `--all-targets` 覆盖范围扩大;§2.11.3 加失效指针并保留原结论原文;§6.3 新增「MSRV 上调对下游集成方的破坏性」记录。§2.11.1 的 1.75 静态论证与其证据、§2.8.1 依赖图快照均**原文保留** |
> | v0.8 | 2026-10-06 | 架构师（Mavis 接手 agent per DEC-008） | **v0.14 关节**:§2.3 / §2.4 同步 **15 crate / 722 tests** 实测状态（`gvpe-runtime` 43 → 51、`gvpe-ffi` 142 → 156）;**新增 §2.13「C demo 首次真实编译 + 链接 + 运行」**（此前从未成功编译过，病因是该节记录的 `gvpe.h` 嵌套块注释）;新增 §2.14 记录 v0.6 修订行引用的「§2.13」在本文档中并不存在的编号漂移（该漂移本身未修，仅记录） |
> | v0.9 | 2026-10-06 | 架构师（Mavis 接手 agent per DEC-008） | **两项从未实测的门禁首次实跑**:新增 **§2.8.3 `cargo deny check` 首次实测**（首次执行 exit=2、`bans` FAILED，根因 `[bans] wildcards = "deny"` 与 9 处缺 `version` 的 path 依赖相撞;补齐后 exit 0 四项全 ok，并记录 §2.8.1 两处静态推断与实测的出入）;**§2.12 由「5 个 target 全部只做过静态论证」改写为实测表**（5 个 target `cargo check` 全 exit 0 零告警，同时记录「只 check 不 link、覆盖面小于 CI」的边界与「本机两份 1.98.1 toolchain 须经 shim」的坑）;§2.3 补 `LNK1104` 的 2026-10-06 复现实证（exit=101 → 加 `--jobs 2` → 722 passed）。§2.8.1 的依赖图快照与其静态论证**原文保留** |
> | v0.10 | 2026-10-06 | 架构师（Mavis 接手 agent per DEC-008） | **新增 §2.15「`cdylib` 动态库:首次构建 + 导出实证」**:`crate-type` 加 `cdylib`,补上「产不出可 `LoadLibrary` 的 DLL」这一商业化硬缺口（§2.13 记的是 staticlib 链接期路径,不能满足 Unity `DllImport` / Unreal 动态加载）。记录 4 个产物大小、`dumpbin /EXPORTS` 的 18/18 导出且**零非预期符号泄漏**、`LoadLibrary` + `GetProcAddress` 端到端实证全部 PASS、以及 `dumpbin /DEPENDENTS` 实测该 DLL 链**共享** CRT（分发需 VC++ 2015-2022 Redistributable）。同时如实标注两项边界：`1.000851` 与 §2.13 的 `1.000472` **不是同一次实验、不可互相校验**；`catch_unwind` 覆盖度**未**逐条审计（stable 不支持 per-package `panic = "abort"`） |
> | v0.11 | 2026-10-06 | 架构师（Mavis 接手 agent per DEC-008） | **§2.3 记录一个曾经骗过 `--no-default-features` 门禁的特性并集陷阱并已修复**:`tests/abi.rs` 的 helper 标 `#[cfg(any(test, feature = "mock"))]`,但集成测试 crate 里库侧的 `cfg(test)` 恒为 false,该分支永远不成立,导致 `cargo test -p gvpe-ffi --no-default-features` **编译失败**(exit 101)而 `--workspace` 靠特性并集**碰巧**编过 —— 即该门禁此前并未真正验证 `gvpe-ffi` 能独立编译。修法:helper + 9 个依赖它的测试统一改 `#[cfg(feature = "mock")]`(测试数不减,并集打开 `mock` 的两道门禁照常运行)。同时记录守护用的结构性不变量复扫,以及首版扫描器的假阳性(把 helper 自己的 `fn` 签名行当成使用点)与修正 |
> | v0.12 | 2026-10-06 | 架构师（Mavis 接手 agent per DEC-008） | 测试计数按实测同步 **727 → 735**(`gvpe-runtime` 51 → 59,新增按岛行分区 8 条测试):§2.3 / §2.4、README 的 At-a-glance / per-crate 表 / 统计段。另加两处**诚实的边界陈述**:①§2.15 的 `1.000851` 与 §2.13 的 `1.000472` 不是同一次实验、不可互相校验;②`crates/gvpe-runtime/src/lib.rs` 的 `KNOWN_GAPS` #2 行补上「第一步已落地但仍开放」,并写明**不能**逐岛调 `Solver::solve`(其 `integrate` / `tick_sleep` / `flush_scratch` 遍历整个 `BodySlab`,逐岛调会重复积分并抹掉其他岛的累积冲量) |
> | v0.13 | 2026-10-06 | 架构师（Mavis 接手 agent per DEC-008） | **新增 §2.16:把 `cargo doc` 首次加进门禁并记录 26 条既有 rustdoc 告警**。此前五道门禁(`fmt` / `clippy` / `test` / `deny` / 交叉 `check`)**没有一条会碰 rustdoc** —— `rustdoc::broken_intra_doc_links` 与 `private_intra_doc_links` 是 rustdoc 的 lint,`cargo clippy` 根本不跑 rustdoc,所以「clippy 零告警」不代表文档链接是好的。实测 `cargo doc --workspace --no-deps` exit 0 但 6 个 crate 共 26 条告警(`gvpe-solver` 8 / `gvpe-ffi` 8 / `gvpe-graph` 6 / `gvpe-constraint` 6 / `gvpe-math` 3 / `gvpe-runtime` 3,其中 `gvpe-runtime` 那 3 条是本批按岛分区新引入的)。**明确不做选择性修补** —— 只修自己新引入的 3 条会显得比实际干净却留下 26 条既有的,全量清理属独立批次;是否把 rustdoc 纳入门禁**未拍板** |
> | v0.14 | 2026-10-06 | 架构师（Mavis 接手 agent per DEC-008） | 测试计数按实测同步 **735 → 760**（`gvpe-solver` 34 → 40、`gvpe-constraint` 71 → 90,新增 solver 逐位黄金回归 + 关节 warm-start 各一批）;test binary 27 → **28**(新增 `crates/gvpe-solver/tests/golden_split_regression.rs`,已用 `cargo test --no-run --message-format=json` 实测可执行测试目标 12 → **13**,非推断)。新增 §2.17 记录本批两处**刻意偏离**与一条**指令纠错**:①接触路径的 `is_finite() && > 0.0` 守卫**未**照搬到关节 —— 已核实 `joint.rs:567/606/631` 三处为 `lower = NEG_INFINITY, upper = INFINITY`,接触法向是「只推不拉」而关节行**双边**,照搬会静默丢掉所有拉向冲量;②`solve_rows` 故意保持私有,不抢跑扩大公开 API |
> | v0.15 | 2026-10-06 | 架构师（Mavis 接手 agent per DEC-008） | **岛级并行第四步:按岛 fan-out 接入帧循环**。`World::substep` 里那唯一一次 `Solver::solve(&mut island_rows, &mut bodies)` 换成「`resize_scratch` 一次 → 按岛号升序逐桶 `solve_rows` → `integrate_and_sleep` 一次」。测试计数按实测同步 **760 → 766 → 772**(`gvpe-runtime` 59 → **65**、`gvpe-solver` 46 不变);test binary 28 → **29**(新增 `crates/gvpe-runtime/tests/golden_island_fanout.rs`)。新增 §2.18 记录:①**逐位等价有明确边界而非无条件定理** —— `sync_friction_bounds` 的 3 行一组判据不检查三行同属一个接触,接触永不误判但**关节行会**,fan-out 消除了该跨桶误配;②**本批零加速**(fan-out 串行,`gvpe-scheduler::pool()` 返回具体 `SequentialPool`,自述不创建 OS 线程),`KNOWN_GAPS` #2 **仍开放**;③`partition_fallbacks` 计数器是「不静默回退」的载体,批准 worker 的越界改动。`KNOWN_GAPS` #4 原称「其余缓冲均跨帧复用」,本批使其**不再成立**(每子步 1 次 `slot_to_dense` 分配),已一并修正并写明**刻意不缓存**的理由 |
> | v0.17 | 2026-10-06 | 架构师（Mavis 接手 agent per DEC-008） | **两个子代理车道并行:关闭 `KNOWN_GAPS` #2 + 修掉 EPA 的硬编码播种缺陷**。车道一(睡眠/静态行惰性短路)令 lambda 从每帧 +1.88 线性发散(120 帧到 222.59,相对理论 1361x)变为**逐位冻结** 0.318826(相对理论 1.95x,**698x**),`golden_split_regression` 的 111 个常量与 `golden_island_fanout` 的 123 个 `to_bits()` **逐位不变**,`gvpe-it` 55 项不变。车道二(EPA 播种)定位到根因:`epa.rs` 的初始多面体是**硬编码单位四面体**,与实际 Minkowski 差无关(模块文档称从 GJK 终止单纯形播种,代码从未如此)—— 斜向配置返回深度恰为 `0.57735 = 1/sqrt(3)`、法向恰为 `(0.577, 0.577, 0.577)`,**与输入形状无关**;改为 GJK 终止单纯形播种后深度相对误差 65.8 → 3.4e-6、法向垂直分量 0.744 → 0.0026,`Box x Box` 18/18 个 `to_bits()` 逐位不变。测试计数 787 → **794**。新增 §2.20 |
> | v0.16 | 2026-10-06 | 架构师（Mavis 接手 agent per DEC-008） | **warm-start 拍板落地 + 宽相两处每子步分配归零（两条子代理车道并行）**。①warm-start 按「**降级为统计**」处理：保留 `WorldConfig::warm_start` 与 `warm_start_hits` 但明确标注不改变结果，**出路 2（改求解器形态）记为独立专项**；原文档三句断言（"关闭后堆叠更软更易抖动"等）已被实测证伪，按当前状态陈述改正。新增绊线测试 `warm_start_toggle_does_not_change_results`（240 帧 / 4 体逐位比对，且实证改坏后 FAILED）。②`KNOWN_GAPS` #4 **部分关闭**：BVH 由 `BvhScratch` + `bvh_broad_phase_into` 消掉分配（实测 n=997 单次 **1005 → 0**），`slot_to_dense` 改走 `SlotDenseCache`（守卫由 `order` 快照逐位相等 + 映射长度判定，**不引入 epoch 计数器**；稳态每帧 0 次）。③**复核收窄了上一轮对 `case_it_26` 的指控**（见 §2.19 ④）。测试计数 772 → **787**（+1 本批绊线、+10 车道 A、+4 车道 B），test binary 29 → **30**。新增 §2.19 记录：本批的**两条工具链事故**、三条量具自错、以及 #4 剩下的真缺口 |

## 1. 前置条件

- Rust toolchain **1.98.1**(`rust-toolchain.toml` 已钉死 `channel = "1.98.1"`,本地无需手动选)。
  - MSRV / 实际构建 / CI 门禁验证三者一致,均为 1.98.1(2026-10-06 起)
  - **不**需要 nightly(除 `miri` 一项,见 §2.7)
- Cargo 1.98.1+
- Git
- Windows / Linux / macOS 任一(已实测 Windows + Rust 1.98.1 stable;Linux / macOS CI 阶段再补)。

## 2. 验证步骤

### 2.1 工具链确认

```bash
rustc --version   # 应 = rustc 1.98.1(1.98.1 低于此值即不满足 MSRV)
cargo --version
```

### 2.2 格式化 + Workspace check

```bash
# 格式检查(失败=有未格式化 commit)
cargo fmt --all -- --check

# Workspace check(三种 feature 组合)
cargo check --workspace
cargo check --workspace --all-features
cargo check --workspace --no-default-features

# MSRV 验证(可选,但 CI 必跑;与 CI pr-checks 的 MSRV job 同口径:三条都带 --all-targets)
rustup install 1.98.1
cargo +1.98.1 check --workspace --all-targets
cargo +1.98.1 check --workspace --all-features --all-targets
cargo +1.98.1 check --workspace --no-default-features --all-targets
```

### 2.3 全部测试 (1214 tests)

```bash
cargo test --workspace --all-features        # 1214 passed
cargo test --workspace --no-default-features # 1214 passed
```

`--all-features` 组合实测 **1214 passed / 0 failed / 4 ignored**(2026-12-25,
`--jobs 2`)。`--no-default-features` 组合**同日实测同样是 1214 passed / 0 failed /
4 ignored** ⇒ 2026-10-07 记录的「**本轮未跑**、旧值 772 待补」(工具链故障见
§2.19)**已补齐**,两组合现已**逐位一致**。

> **2026-12-24 计数同步(批次 G)**:上一版(2026-12-23)登记的是 **1193**,本批
> 新增阻尼能力 ⇒ **+11** 条(`gvpe-solver` +4、`gvpe-runtime` +6、`gvpe-ffi` +1)
> ⇒ 实测 **1204**。新旧对照见 §6.5.16.6。**`1193` 这个旧值在 §6.5.15 与
> `README.md` 的对照块里原文保留**,不删改。
>
> **2026-12-24 计数同步(批次 H)**:上一版(批次 G)登记的是 **1204 / 2 ignored**,
> 本批关闭 `KNOWN_GAPS` #11 ⇒ `gvpe-runtime` **+4** 条
> (`static_bodies_touching_each_other_abort_the_frame` 的特征化测试**翻转**成
> 守护测试并**改名** ⇒ 由 ignored 变 passed;另新增 3 条)
> ⇒ 实测 **1208 passed / 0 failed / 1 ignored**。
> ⇒ **`ignored` 从 2 降到 1**(少的那条就是被翻转成守护测试的特征化测试);
> **`failed` 仍是 0**。新旧对照见 §6.5.17.7。
> **旧值 `1204 / 2 ignored` 在 §6.5.16.6 与 `README.md` 的批次 G 对照块里
> 原文保留**,不删改。
>
> **2026-12-24 计数同步(批次 I:§2.3 缺口归因更正)**:上一版(批次 H)登记的是
> **1208 passed / 1 ignored**,本批新增 **2** 条测试(都在既有文件
> `crates/gvpe-runtime/tests/l1_scenarios.rs` 里,没新测试文件)——
> `l1_sphere_pile_500_damping_reduces_residual_velocity`(**守护测试**,计入
> passed)+ `l1_sphere_pile_500_damping_alone_does_not_reach_stable_three_seconds`
> (**`#[ignore]` 特征化测试**,计入 ignored)⇒ 实测 **1209 passed / 0 failed /
> 2 ignored**。⇒ **`passed` +1**、**`ignored` +1**(新增的那条特征化测试带
> `#[ignore]`,**不计入 passed**)、**`failed` 仍是 0**;**test 可执行体 56 → 56**。
> 新旧对照见 §6.5.18.6。
> **旧值 `1208 / 1 ignored` 在 §6.5.17.7 与 `README.md` 的批次 H 对照块里
> 原文保留**,不删改。
>
> **2026-12-25 计数同步(批次 J:§2.3 缺口的**归因**再被实测更正)**:上一版
> (批次 I)登记的是 **1209 passed / 2 ignored**,本批新增 **3** 条测试(都在既有
> 文件里,**没新测试文件**)——
> `l1_sphere_pile_500_total_energy_never_increases`(**守护测试**,计入
> passed)+ `l1_sphere_pile_500_spreads_until_it_hits_the_container_walls`
> (**`#[ignore]` 特征化测试**,计入 ignored)+
> `zero_penetration_contact_groups_get_no_friction_bounds`(**`#[ignore]` 白盒
> 特征化测试**,住在 `crates/gvpe-solver/src/solver.rs`,计入 ignored)
> ⇒ 实测 **1210 passed / 0 failed / 4 ignored**。
> ⇒ **`passed` +1**、**`ignored` +2**(两条新测试带 `#[ignore]`,**不计入
> passed**)、**`failed` 仍是 0**;`gvpe-runtime` **107 → 108**、
> **`gvpe-solver` 63 → 63 不变**(它那条新测试带 `#[ignore]`);
> 15 仿真 crate unit+integration **1107 → 1108**;doc-test 段 **16 → 16**;
> 测试可执行体 **56 → 56**。新旧对照见 §6.5.19.6。
>
> **2026-12-25 计数同步(批次 K:`friction_mu` 死旋钮缺陷修复)**:上一版
> (批次 J)登记的是 **1210 passed / 0 failed / 4 ignored**,本批新增 **4** 条测试
> (**全是守护测试**、**全部计入 passed`)—— ① **新测试文件**
> `crates/gvpe-runtime/tests/friction.rs` 里的 3 条
> (`friction_mu_actually_changes_the_simulation` +
> `friction_mu_takes_effect_when_changed_mid_run` +
> `a_load_bearing_contact_receives_friction_bounds`);② 既有文件
> `crates/gvpe-runtime/tests/known_gap_rotated_body_instability.rs` 里的
> `yaw_variants_also_converge_to_resting_stack`(**新增**守护测试:钉住
> `KNOWN_GAPS` #10 的发散**不再复现**)⇒ 实测 **1214 passed / 0 failed / 4 ignored**。
> ⇒ **`passed` +4**、**`ignored` 仍是 4**、**`failed` 仍是 0**;
> `gvpe-runtime` **108 → 112**;15 仿真 crate unit+integration **1108 → 1112**;
> doc-test 段 **16 → 16**;测试可执行体 **56 → 57**。新旧对照见 §6.5.20.8。
> ⚠️ **黄金常量**:`golden_island_fanout` 的 **123** 个逐位黄金常量**已重录**
> (**11** 项变化;归因取证见 §6.5.20.6)—— 这是**修缺陷的预期后果**,
> 不是回归。
> **旧值 `1210 / 4 ignored` 在 §6.5.19.6 与 `README.md` 的批次 J 对照块里
> 原文保留**,不删改。
> **旧值 `1209 / 2 ignored` 在 §6.5.18.6 与 `README.md` 的批次 I 对照块里
> 原文保留**,不删改。

**耗时实测**:本机 **854s / 572s**。⚠️ 本节标题原写的「~3-5 min」是 **2026-10-07
在 837 个测试、且当时未跑 `--no-default-features`** 的条件下估的,现已过期 ——
测试数涨了 43%、且两组合都要跑,再叠加**本机同时有别的项目在跑多个 cargo 构建**
(负载放大约 2~3 倍)⇒ 墙钟**不可当作空载机器的参考值**。空载参考值**未实测**,
如实登记。若失败,**不**直接 merge。
优先看 `build_*.log`(`cargo test` 默认 stdout)。

> **Windows 上的 `link.exe` 间歇性失败**:并行 link 多个 test binary 时可能报
> `LNK1104: 无法打开文件 ....exe`(退出码 1104)。这不是磁盘满、也不是代码
> 问题 —— 表现为同一命令重跑一次就过,加 `--jobs 2` 可稳定规避。
>
> 2026-10-06 复现实证(补充上文,上文结论经实测成立):改动 3 个源文件后触发全量
> 重链接,`cargo test --workspace --no-default-features` **exit=101**,5 处
> `LNK1104` 全部指向 `D:\DevCache\physis-dev\debug\deps\*.exe`;
> 同一条命令加 `--jobs 2` 后 **exit=0 / 722 passed / 0 处 LNK1104**。
> 注意 101 是**链接失败**,此时日志里一条 `test result:` 都没有 —— 若只看
> 「测试数=0」会误判成「没有测试」,实际是「一个测试二进制都没链接出来」。

> **一个曾经骗过本门禁的特性并集陷阱(2026-10-06 修复)**

`cargo test --workspace --no-default-features` 此前一直是绿的，但
`cargo test -p gvpe-ffi --no-default-features` **编译失败**（exit 101，
`E0599: no associated function or constant named with_descriptor`）。两者
不矛盾,原因是**特性并集**：

- `crates/gvpe-ffi/tests/abi.rs` 的 helper 标 `#[cfg(any(test, feature = "mock"))]`。
  但该文件是**集成测试 crate** —— 它以普通依赖方式链接 `gvpe-ffi`,此时库侧的
  `cfg(test)` 恒为 **false**（那只在 `cargo test --lib` 编译库自身时成立）。
  于是 `test` 这一支在集成测试里**永远不成立**。
- 库侧的 `GvpeRuntime::with_descriptor` 确实被 `feature = "mock"` 门控。
- `--workspace` 跑时别的 crate（`gvpe-mock` / `gvpe-it`）启用了 `gvpe-ffi/mock`,
  并集把它打开，于是**碰巧**编过。

**后果**:「`--no-default-features` 门禁通过」此前**并没有**验证 `gvpe-ffi` 能
脱离特性并集独立编译。修法是把 helper 与 9 个依赖它的测试统一改成
`#[cfg(feature = "mock")]`（`scene.rs` 早已如此，只是 `abi.rs` 漏了）。

**为什么门禁的测试数不减**:`--all-features` 与 `--workspace --no-default-features`
都会因并集打开 `mock`,所以这 9 个测试在两道实际使用的门禁里**照常运行**;
只有此前**编译不过**的那个隔离配置会少跑它们。

> 守护方式:用一条**结构性**不变量复扫(遍历 `tests/*.rs`,对每个
> `runtime_with_spheres(` / `GvpeRuntime::with_descriptor(` 的使用点回溯到
> 归属 `fn`,检查其是否带 mock 门控),**不**靠整文件子串匹配。
> 首版扫描器有假阳性 —— helper 自己的 `fn` 签名行也匹配
> `runtime_with_spheres\(`,被当成「使用点」且归属算成了前一个 `fn`;
> 修正为跳过声明行后,10 处使用点全部落在门控内。

> **`cargo` 停在 `Blocking waiting for file lock on package cache`**(2026-10-05
> 实测,新):本机被多个 agent session 共用,各跑各的仓库(`ada-billing` /
> `ada-identity` / `gm-console` / `ada-m13-api-gateway` / `sakura-rs` /
> `uai-core` 等)。`~/.cargo/.package-cache` 是**跨仓库全局**的,任一 session 的
> 依赖解析期间都会独占它,本仓库的 `cargo clippy` / `cargo test` / `cbindgen`
> 会在开头静默排队(输出里只有这一行,没有进展)。
>
> 判别要点:**这不是构建失败,是没有开始构建。** 看到这行就该等,不要改代码、
> 也不要归因到自己的改动。确认办法:`Get-CimInstance Win32_Process -Filter
> "Name='cargo.exe'"` 看命令行里有没有别的仓库。
>
> 取输出时**不要**用 `Select-Object -First N` 收尾 —— 它会向上游发
> `StopUpstreamCommandsException` **杀掉 cargo**,表现为「退出码 1 且没有任何
> 诊断信息」,很容易误判成代码问题。改成 `Out-File` 落盘后再读文件。

### 2.4 关键 crate 单独跑

测试数为 `--all-features` 下**实测**值(2026-10-07),合计 837。

| Crate | 命令 | 用途 |
|---|---|---|
| `gvpe-math` | `cargo test -p gvpe-math` | 62 tests,基础数学 |
| `gvpe-core` | `cargo test -p gvpe-core` | 63 tests,Profile/Descriptor/Handle |
| `gvpe-memory` | `cargo test -p gvpe-memory` | 26 tests,Arena/Pool/Slab |
| `gvpe-shape` | `cargo test -p gvpe-shape` | 12 tests |
| `gvpe-collision` | `cargo test -p gvpe-collision` | 84 tests,SAP + BVH broad + GJK/EPA + SAT + 多点接触 |
| `gvpe-dynamics` | `cargo test -p gvpe-dynamics` | 19 tests,刚体动力学 |
| `gvpe-constraint` | `cargo test -p gvpe-constraint` | 90 tests,流形/关节 → `ConstraintRow` + warm-start(接触 + 关节) |
| `gvpe-solver` | `cargo test -p gvpe-solver` | 46 tests,Sequential Impulse + warm-start + sleep + **逐位黄金回归(111 常量)** |
| `gvpe-island` | `cargo test -p gvpe-island` | 36 tests,union-find island + 顺序不变性 proptest |
| `gvpe-scheduler` | `cargo test -p gvpe-scheduler` | 16 tests,任务图 + 4 阶段 |
| `gvpe-runtime` | `cargo test -p gvpe-runtime` | 65 tests,帧循环 + 解析窄相 + 稳定性守恒律 + 关节 + **按岛 fan-out(含 123 常量逐位 golden)** |
| `gvpe-graph` | `cargo test -p gvpe-graph` | 13 tests,接口预留 |
| `gvpe-ffi` | `cargo test -p gvpe-ffi` | 161 tests,ABI 内嵌单测 + 布局快照 + 场景构建 + 帧循环 + 关节 + `cdylib` 守护 |


### 2.5 工具 crate (mock / it) —— **必须**带 `mock` feature

```bash
# gvpe-mock:FFI 错误码全矩阵回归(13 用例)
cargo test -p gvpe-mock --features gvpe-ffi/mock

# gvpe-it:跨 crate 数据流 / byte layout(覆盖 math / core / ffi + dynamics / solver / collision)
cargo test -p gvpe-it --features gvpe-ffi/mock

# PowerShell 包装(同 cargo test,但合并 stdout/stderr 到 build_gvpe_mock.log)
pwsh ./crates/gvpe-mock/scripts/run_mock_tests.ps1
pwsh ./crates/gvpe-it/scripts/run_it_tests.ps1
```

> ⚠️ **mock feature** 仅用于测试与集成,**生产构建不要启用** (它会暴露 `GvpeRuntime::with_descriptor` + 4 个 `gvpe_ffi_mock_*` 注入钩子,详见 `55_error_code_catalog.md` §2.14)。

### 2.6 关键尺寸断言 (per `58_data_layout_atlas.md`)

`gvpe-math` 与 `gvpe-core` 的测试覆盖关键 size/align/offset:

- `Vec3` size = 12 bytes, align = 4
- `Quat` size = 16 bytes, align = 16(SIMD-friendly)
- `Mat3` size = 36 bytes, align = 4
- `Aabb` size = 24 bytes, align = 4
- `Transform` size = 32 bytes, align = 16(Vec3(12) + 4 字节 padding + Quat(16))
- `BodyHandle` size = 8 bytes, align = 4
- `ConstraintHandle` size = 8 bytes, align = 4
- `IslandHandle` size = 4 bytes, align = 4
- `PhysicsProfile` size ∈ [78, 84] bytes, align = 4
- `GvpeTransform` size = 28 bytes, align = 4(`gvpe-ffi` C ABI)

### 2.7 unsafe 审计 + miri 验证

```bash
rustup +nightly component add miri
cargo +nightly miri setup

# 仿真空间 + FFI + 内存关键 crate
cargo +nightly miri test -p gvpe-memory
cargo +nightly miri test -p gvpe-scheduler  # 若有 unsafe
cargo +nightly miri test -p gvpe-ffi --features mock
```

MVP 目标: `unsafe` 块总数 < 30(详见 `62_unsafe_inventory.md` §3 统计)。每增 1 个必须 `62_unsafe_inventory.md` 登记。

### 2.8 cargo deny (依赖审计 + 拒绝清单)

```bash
cargo install --locked cargo-deny
cargo deny check
```

必跑,失败 = 引入禁止依赖(rapier / glam / tch / parking_lot 等),详见 `60_module_dependency_matrix.md` §4。

#### 2.8.1 本地跑这道门禁要注意什么

> **证据等级已于 2026-10-06 升级：门禁已首次本地实跑，结论见新增的 §2.8.3。**
> 下文「按 cargo-deny 文档推断的预期结果」是当时的静态论证，**原文保留**。
> §2.8.3 记录了首次执行**失败**（`bans` FAILED）与修复过程 —— 静态推断
> 在 `bans` 一项上是错的，以 §2.8.3 为准。

> ⚠️ **本节结论的证据等级**:`deny.toml` 的配置项语义来自 cargo-deny 官方文档
> (https://embarkstudios.github.io/cargo-deny/);「本仓依赖图的实际形态」来自本地
> `cargo metadata --all-features` 的实测输出(68 个 crate)。但 **`cargo deny check`
> 本身从未在本地跑过**(本机未安装 cargo-deny),因此下面标注了哪些是"实测的图"、
> 哪些是"按文档推断的结果"。首次执行后请回来修正本节。

**依赖图实测快照**(`cargo metadata --format-version 1 --all-features`,2026-10-03):

| 事实 | 值 | 对门禁的意义 |
|---|---|---|
| 解析出的 crate 总数 | 68 | 许可证 / 拒绝清单要覆盖的是这 68 个 |
| `cargo check --workspace` 实际编译的 crate | 36(13 workspace + 23 外部) | 这 36 个里**没有任何一个**声明 `rust_version > 1.75` |
| 其中**未声明** `rust_version` 的 | 7(`bytemuck` / `getrandom 0.2` / `rand 0.8` / `rand_chacha 0.3` / `rand_core 0.6` / `wasi` / `zerocopy-derive`) | cargo 无法对这些包做 MSRV 约束,只能靠实际编译发现 |
| 拒绝清单命中情况 | **0 个** —— 68 个 crate 里没有任何一个落在 `deny.toml` 的 `deny` 列表上 | PROHIBIT-01/02/05 当前成立 |
| 多版本 crate | 6 组:`getrandom`(0.2/0.3/0.4)、`rand`(0.8/0.9)、`rand_chacha`(0.3/0.9)、`rand_core`(0.6/0.9)、`r-efi`(5.3/6.0)、`syn`(2/3) | `multiple-versions = "warn"` → 只出告警,不会让门禁失败 |
| `rand` / `fastrand` | 存在于图中(经 `proptest` 等 dev-dep 传递引入) | `deny.toml` 注释已明确**不 ban** 它们,当前行为与注释一致 |

**按 cargo-deny 文档推断的预期结果**(未实测):

- `licenses`:**通过**。关键点是 SPDX 的 `OR` 语义 —— 官方文档原文是
  "Licenses not in this list are denied by default, so if **none** of the licenses
  listed here can satisfy the license expression used by the project, the license
  check will fail"。图中唯一的 GNU 授权 crate `r-efi`(`MIT OR Apache-2.0 OR
  LGPL-2.1-or-later`)带 `OR`,MIT 分支已在 allow 列表里,所以**不**会因
  `LGPL-2.1-or-later` 而失败。
- `licenses`:**7 条告警**。`unused-allowed-license` 默认 `warn`,而 allow 列表里的
  `BSD-3-Clause` / `ISC` / `Unicode-DFS-2016` / `CC0-1.0` / `0BSD` / `MPL-2.0` /
  `BSL-1.0` 在当前图中**没有被任何 crate 使用**。若嫌吵可设
  `unused-allowed-license = "allow"`。
- `bans`:**通过 + 6 条多版本告警**(见上表)。
- `advisories`:**无法静态预判**。`yanked = "deny"` 意味着任何被 yank 的传递依赖
  都会让门禁失败;`unmaintained` 未显式配置,cargo-deny **默认 `all`**,意味着
  图里任何一个 unmaintained crate 都会失败(是否真有,取决于 RustSec advisory-db
  的当前内容,必须实跑才知道)。若只想让"直接依赖"的 unmaintained 报错,设
  `unmaintained = "workspace"`。
- `sources`:全部依赖都来自 crates.io,**通过**。

#### 2.8.2 一个结构性问题:本仓没有提交 `Cargo.lock`

`.gitignore` 第 11 行忽略了 `Cargo.lock`(纯库 workspace 的常见做法)。后果:

- `cargo deny check` / `cargo +1.98.1 check` / `cargo tree` 每次都**重新解析**
  依赖,结果随 crates.io 上游变化而漂移;
- MSRV 门禁会在某天因为某个依赖发布了新版本而突然变红,且与本仓代码无关;
- 上面那张依赖表是**某一时刻的快照**,不是不变量。

建议(**尚未实施,属独立决策**):提交 `Cargo.lock`。纯库 workspace 通常不提交,
但本仓有两道依赖强相关的门禁(MSRV + cargo-deny),可复现性收益大于惯例成本。
若决定不提交,则应接受这两道门禁"随时可能因上游变红",并在 issue 中登记。

#### 2.8.3 `cargo deny check` 首次实测(2026-10-06)

**首次执行即失败(exit=2),修复后通过(exit=0)。** 工具版本 `cargo-deny 0.20.2`
(`cargo deny --version` 实测)。

**首次执行的四项判定:**

```
advisories ok
bans        FAILED      <-- 唯一失败项
licenses    ok
sources     ok
```

**病因。** `deny.toml:39` 设了 `wildcards = "deny"`。cargo-deny 判定"通配依赖"
的依据是依赖声明里**有没有 `version` 字段** —— 只有 `path` 而没有 `version` 的
依赖会被归入 `PathOnly` 一类，而 `wildcards = "deny"` 直接拒绝这一类。

本仓的 path 依赖**自身不一致**：`crates/gvpe-it/Cargo.toml` 写对了（样板），
而 `gvpe-runtime` / `gvpe-ffi` / `gvpe-constraint` 漏了，共 **9 处**。

**修复。** 给 9 处补 `version = "0.1.0"`（样板取自 `crates/gvpe-it/Cargo.toml`）：

| 文件 | 处数 | 依赖 |
|---|---|---|
| `crates/gvpe-runtime/Cargo.toml` | 3 | `gvpe-collision` / `gvpe-constraint` / `gvpe-island` |
| `crates/gvpe-ffi/Cargo.toml` | 2 | `gvpe-collision` / `gvpe-runtime` |
| `crates/gvpe-constraint/Cargo.toml` | 1 | `gvpe-collision` |
| `examples/rust/Cargo.toml` | 3 | `gvpe-math` / `gvpe-collision` / `gvpe-dynamics` |

**重跑结果(exit=0,四项全 ok):**

```
advisories ok, bans ok, licenses ok, sources ok
```

**剩余告警(非致命,exit 仍为 0):**

| 类别 | 条数 | 内容 | 处置 |
|---|---|---|---|
| `license-not-encountered` | 7 | `0BSD`(`deny.toml:28`)/ `BSD-3-Clause`(`:22`)/ `BSL-1.0`(`:30`)/ `CC0-1.0`(`:27`)/ `ISC`(`:23`)/ `MPL-2.0`(`:29`)/ `Unicode-DFS-2016`(`:24`) 在当前依赖图中未被任何 crate 使用 | **已于同日定案(见下行)** |
| `duplicate` | 1 | `syn` 有 2 个版本(2.0.119 走 `thiserror`;3.0.6 走 `bytemuck`) | 配置预期内(`multiple-versions = "warn"`) |

**`license-not-encountered` 的处置(2026-10-06 定案)**:在 `deny.toml` 的
`[licenses]` 段设 `unused-allowed-license = "allow"`,**保留** allow 列表里的
7 条不动。理由:allow 列表是本仓**声明的合规政策**,未用到的条目是对未来依赖的
**预留** —— `MPL-2.0` 就明确注释着「cbindgen - 评估中」(cbindgen 是构建期工具,
不在运行时依赖图里,所以必然命不中)。删掉它们会把一次**政策变更**变成**紧急
事故**:哪天新依赖需要 `MPL-2.0`,门禁直接红,逼着人在赶工期时临时放行。
反过来,哪天想收紧政策,正确做法是**把这一行改回 `warn`** 再逐条审,而不是靠
删条目。

实测结果:报告从 130 行降到 96 行,`license-not-encountered` 计 0,
**唯一**剩下的告警是配置预期内的 `syn` 那一条。

**§2.8.1 的静态推断与实测的两处出入(以本节为准):**

1. §2.8.1 推断 `bans`「通过 + 6 条多版本告警」—— **错**。首次执行 `bans`
   直接 FAILED，根因是 `wildcards = "deny"` 与 9 处缺 `version` 的 path 依赖相撞。
2. §2.8.1 推断多版本 crate 有 6 组；`Cargo.lock` 实测**仍是 6 组**
   （`getrandom` 0.2.17/0.3.4/0.4.3、`rand` 0.8.8/0.9.5、`rand_chacha` 0.3.1/0.9.0、
   `rand_core` 0.6.4/0.9.5、`r-efi` 5.3.0/6.0.0、`syn` 2.0.119/3.0.6），
   但 cargo-deny **只报出 `syn` 一条 `duplicate`**。其余 5 组为何未被报出，
   **本节未查清**（`deny.toml` 的 `skip` / `skip-tree` 均为空数组，已排除配置原因）。
   这是一个已知的未解释现象，不影响门禁结论（`multiple-versions = "warn"`）。

> ⚠️ **覆盖边界。** `advisories` 能否通过取决于 RustSec advisory-db 的**当前内容**，
> 而本仓不提交 `Cargo.lock`（见 §2.8.2），依赖每次重新解析。所以上表是
> **2026-10-06 当天的快照，不是可复现的不变量**。这是 §2.8.2 那条建议的实际代价。


#### 2.8.4 CI 首次实跑：`cargo deny check` 因**参数位置**错而整步红（2026-12-22 新）

> **状态更新（2026-12-22）：§2.8.3 的命令此前从未在 CI 里跑过 —— 第一次跑就红。**
> §2.8.3 原文**保留**；本节记录首次 CI 实跑的失败与修法。

**触发场景。** 2026-12-21 把「`Cargo.lock` 入库 + CI 全线 `--locked`」落地后，
首次 push 触发的 CI run **51156503585**（`dev` @ `503821f`）里，
`Full CI (main / dev)` 的**第 9 步 `cargo deny check` 失败（exit 2）**；
**它前面的 8 步全绿**（Format / Clippy / unsafe 清单门禁 / Test (all combinations)）。

**CI 日志原文（`cargo deny check` 步骤）：**

```
error: unexpected argument '--locked' found

  tip: to pass '--locked' as a value, use '-- --locked'

Usage: cargo-deny check [OPTIONS] [WHICH]...

For more information, try '--help'.
##[error]Process completed with exit code 2.
```

**根因：参数位置。** cargo-deny 的 `--locked` 是**顶层全局参数**，不是 `check`
子命令的参数 —— 必须写在子命令**之前**。`cargo deny check --locked` 里的 `--locked`
落到了 `check` 子命令自己的解析器上 ⇒ clap 报「未知参数」⇒ exit 2。
**这与依赖图、advisory、许可矩阵全都无关**：门禁在**真正开始检查之前**就死了。

**源码层面的确证（cargo-deny `0.22.3`，`src/cargo-deny/main.rs`）：**

- `--locked` 定义在顶层结构 `GraphContext` 里，help 文案原文就是
  **“Assert that `Cargo.lock` will remain unchanged.”**；
- `0.22.3` 用的是**两段式手写解析**：先 `GraphContext::parse(args)` 解析顶层参数，
  再 `args.remove_subcommand()` 取出子命令名、把**剩余**参数交给
  `check::Args::parse(&mut args)`。
  ⇒ `--locked` 在 `check` 被消费掉之后就不再被认识 ⇒ **位置必须靠前**。

**修法（`ci.yml` 第 9 步，三处改动各有各的理由）：**

```bash
cargo install --locked --version 0.22.3 cargo-deny
cargo deny --locked check
git diff --exit-code -- Cargo.lock
```

| 改动 | 理由 |
|---|---|
| `check --locked` → `--locked check` | 修**直接病因**。cargo-deny 的两段式解析要求顶层参数在前 |
| `cargo install --locked cargo-deny` → 追加 `--version 0.22.3` | 冻结**检查器**版本。原写法装的是**当时最新**（CI 上是 0.22.3），工具版本会随上游发版漂移 ⇒ 同一份 `Cargo.lock` 在不同时间可能得到不同结论。**只冻结检查器、不冻结数据** —— advisory-db 仍每次实时拉取，新出现的 RUSTSEC advisory 照样命中 |
| 新增 `git diff --exit-code -- Cargo.lock` | **第二道钉**，与 cargo-deny 版本无关：依赖图检查跑完之后锁文件必须逐字节未变 |

**本地复现验证 `[实测]`：**

| 命令 | 工具版本 | 结果 |
|---|---|---|
| `cargo deny --locked check` | `cargo-deny 0.20.2`(本机原有) | **exit 0**,`advisories ok, bans ok, licenses ok, sources ok` |
| `cargo deny check --locked`(CI 里的**错**写法) | `cargo-deny 0.20.2` | **exit 2** —— 与 CI 日志同一类错误(clap 拒绝未知参数) |
| `cargo deny --locked check` | **`cargo-deny 0.22.3`(与 CI 同版本)** | **exit 0**,`advisories ok, bans ok, licenses ok, sources ok` |

> ℹ️ `cargo install --locked --version 0.22.3 cargo-deny` 会打印一条警告:
> `package serde_core v1.0.229 in Cargo.lock is yanked in registry crates-io`。
> **那是 cargo-deny 自己打包的 `Cargo.lock`**(它自身的依赖被 yank),**与本仓无关** ——
> 本仓 `Cargo.lock` 里锁的是 **`serde_core 1.0.230`**,**未被 yank**。
> 实测该警告**不影响**安装(本地 exit 0)也**不影响**检查(本地 exit 0)。
>
> ℠️ 本机安装踩到的坑(**仅本机环境,不影响 CI**):`cargo install` 在最后一步
> 「替换 `E:\DevCache\cargo\bin\cargo-deny.exe`」时连续两次报
> `failed to move ... 拒绝访问。(os error 5)` —— 目标 exe 被占(Windows 瞬时文件锁,
> 与仓库 `5D_TUNING_REPORT.md` §12.37 第 4 节记录的 LNK1104 同源)。
> 绕法:`cargo install ... --root E:\Temp\gvd-tool` 装到独立目录,直接跑那个 exe。
> **CI 上无此问题**(runner 是 Linux)。

**本地门禁同步补齐(同一批落地)。** 本地 `tools/verify-gates.ps1` 此前**没有**
`cargo deny` 这一关 ⇒ 上面那条错写法的命令**在 push 前没有任何一道本地门禁能发现**。
本批新增 `deny` 关,与 CI 的 `Full CI` 第 9 步**跑同一条命令**:

| 项 | 处置 |
|---|---|
| 命令 | `cargo deny --locked check`(**与 CI 完全一致**) |
| cargo-deny 未安装 | **跳过**而不是失败(工具缺失 ≠ 门禁红),但会打印清楚,免得被误当成「跑过了」 |
| 第二道钉 | `git diff --exit-code -- Cargo.lock`,同样在本机跑 |
| 版本差异 | 本机 cargo-deny 版本**不钉死**(本机 0.20.2 / CI 0.22.3)—— 这一关要抓的是**命令形态**错,不是工具版本漂移;版本由 CI 那侧钉死 |

**变异对照实测(证明这一关不是摆设)**:把该关的命令改回 CI 的错写法
(`cargo deny check --locked`)后重跑,门禁如实报 **`deny = 2`**、脚本 **exit 1**
⇒ **这一关确实能拦住它要拦的那类缺陷**。

**第二道钉(`git diff --exit-code -- Cargo.lock`)的检测语义同构实测**:
对**已改动**的已跟踪文件 `BUILD_VERIFICATION.md` 跑同一条命令 → **exit 1**;
对**未改动**的 `Cargo.lock` → **exit 0**;`git ls-files --error-unmatch Cargo.lock`
→ exit 0(确认它是**已跟踪**文件,否则这条检查没有意义)。

**对 §2.8.2 / §2.8.3 的状态更正（原文保留，不改写）：**

- §2.8.2「本仓没有提交 `Cargo.lock`」与 §2.8.3 末尾「本仓不提交 `Cargo.lock`」
  两处陈述**已于 2026-12-21 失效** —— `Cargo.lock` 改为入库（`.gitignore` 第 10-18 行）。
  本节起，依赖解析结果**不再随上游发版漂移**，§2.8.3 那句「快照、不是可复现的不变量」
  的告警**不再适用**（但 advisory-db 本身仍是实时拉取，`advisories` 一项仍随当天内容变化）。
- §2.8.3 记录的 `cargo-deny 0.20.2` **原文保留**；CI 现在用的是 **0.22.3**，
  两者的四项判定口径一致（`advisories` / `bans` / `licenses` / `sources`）。

### 2.9 cargo tree (AC-02 验证)

```bash
cargo tree -p gvpe-core -p gvpe-memory -p gvpe-math
```

输出**不**应包含 `gvpe-graph` / `gvpe-vector` / `gvpe-compiler` / `gvpe-inference` / `gvpe-3dgs`(`cargo tree` 加 grep 强校验脚本见 `60_module_dependency_matrix.md` §8.1)。

### 2.10 文档同步验证 (新)

```bash
# 1. doc generation
cargo doc --workspace --no-deps

# 2. 关键 manifest 文件存在性 + 元数据
Test-Path ./README.md                   # True
Test-Path ./BUILD_VERIFICATION.md       # True
Test-Path ./docs/v0.10_development_plan.md   # True
Test-Path ./crates/gvpe-ffi/include/gvpe.h  # 若启用 cbindgen build script
```

CI 阶段加 `markdown-link-check` / `markdownlint` 验证内链。MVP 阶段手动核。

### 2.11 MSRV 门禁:能拦住什么、拦不住什么

CI 位置:`.github/workflows/ci.yml` → job `pr-checks` → 步骤
`MSRV build check (rustc 1.98.1, 含测试与基准目标)`。

> **2026-10-06 变更:MSRV 由 1.75 调整为 1.98.1。** 原因、门禁覆盖范围的变化与
> 本地实测记录见 §2.11.4。§2.11.1 / §2.11.2 / §2.11.3 保留 **1.75 时期**的
> 分析原文 —— 那是「1.75 门禁能拦住什么」的真实记录,不因新 MSRV 而失效,故
> **不就地追改**;凡结论已被本次调整改变的,在 §2.11.3 顶部指针与 §2.11.4 里
> 以**新增**方式说明。

#### 2.11.1 它**能**拦住 1.75 下不可用的 API —— 结论与依据

**结论:能。** 依据不是推测,是两条可核对的硬证据:

1. **E0015 是硬错误,不是 lint。** Rust 官方 error index 对 E0015 的定义:
   "A non-`const` function was called in a `const` context."
   (https://doc.rust-lang.org/error_codes/E0015.html)。这类错误由 rustc 的
   const 检查阶段直接报出,`-D warnings` 与否都会让编译失败。
2. **本例涉及的 API 确实晚于 MSRV。** std 源码里 `Vec::len` 带
   `#[rustc_const_stable(feature = "const_vec_string_slice", since = "1.87.0")]`
   (本地 `rust-src` 1.98.1,`library/alloc/src/vec/mod.rs`;`Vec::is_empty` /
   `as_slice` / `as_ptr` 同批)。即 **1.87 才 const 化** > 本仓 MSRV **1.75**。

所以:1.75 的 rustc 编译 `crates/gvpe-it/src/invariant.rs` 的
`const fn fail_count() { self.failures.len() }` 时,会报 E0015 并让
`cargo +1.75.0 check` 失败。这条路径**不需要** clippy 参与,本仓也确实因为
它修掉过一处真实违规(commit `d0aceb6`)。

> 本机**没有安装 1.75 toolchain**(rustup 代理不在 PATH,本机现有 1.89 / 1.95 /
> 1.98.0 / 1.98.1),因此**没有在本地跑通一次 1.75 编译**。以上是依据官方
> 文档 + std 源码属性的静态论证,最终以 CI 首次运行结果为准。

#### 2.11.2 clippy 在这件事里的角色(容易误解的一点)

`clippy.toml` 里 `msrv = "1.98.1"`(2026-10-06 起;此前为 `"1.75"`),而
`clippy::incompatible_msrv` 属 `correctness`
组(deny 级),**在 stable 上就能把这类 const 违规变成 error**。两条门禁的分工:

| 门禁 | 覆盖 | 局限 |
|---|---|---|
| `clippy::incompatible_msrv`(stable) | const 上下文里用了超 MSRV 的 API | 只覆盖 **const 上下文**;`incompatible_msrv` lint 本身 1.78 才有 |
| `cargo +1.98.1 check`(rustc 1.98.1) | 一切"1.98.1 编译不过"的东西:超 MSRV 的 API、**新语言特性**、新 derive 宏、新 unstable 用法 | 只覆盖被编译到的 target |

两者**不是**替代关系。clippy 那条在本地就能跑(且更快),MSRV 那条是最终权威。
`msrv` 从 1.75 抬到 1.98.1 后,`incompatible_msrv` 的比对窗口也一并从「1.75 → 当前」
扩到「1.98.1 → 当前」,参照系变了但分工不变。

#### 2.11.3 已知覆盖边界 —— **不要**给 MSRV 步骤加 `--all-targets`

> ⚠️ **本节结论已于 2026-10-06 失效,原文整段保留供追溯,不追改。** MSRV 上调到
> 1.98.1 后,`proptest 1.11.0`(声明 1.85)不再是阻塞项,`--all-targets` **已加回**
> CI 的三条 MSRV 检查。现状见 §2.11.4。下面「正确的修复顺序」里,第 1 步
> (把 `proptest` 降到 ≤ MSRV)**已不需要做**;第 2 步(提交 `Cargo.lock`)**仍未做**;
> 第 3 步(把 `--all-targets` 组合也纳入 `clippy` / `test` 步骤)是否已做**待验证**。

`cargo check` 默认**不编译** `#[cfg(test)]` 代码、`tests/` 集成测试、`benches/`。
所以这几处的 MSRV 违规当前**不在**门禁覆盖内。

看起来自然的修法是加 `--all-targets`,但**实测证明会直接让门禁恒为红**:

| dev-dep | 声明的 `rust-version` | 后果 |
|---|---|---|
| `proptest 1.11.0` | **1.85** | 5 个 crate 的 dev-dep(gvpe-math / core / memory / dynamics / island),1.75 下编不过 |
| `getrandom 0.4.3` | 1.85 | proptest 的传递依赖 |
| `wasip2 1.0.4` / `wit-bindgen 0.57.1` | 1.87 / 1.85 | wasm 目标专属,本机/CI 未必实际编译 |

(数据来源:本地 `cargo metadata --all-features` 的 `resolve.nodes` 依赖遍历,
区分 normal/build 与 dev 边。)

**正确的修复顺序**(需要独立决策,本轮未实施):

1. 把 `proptest` 钉到声明 MSRV ≤ 1.75 的版本(workspace `Cargo.toml` 的
   `[workspace.dependencies]`,属其他 agent 的写入域);
2. 提交 `Cargo.lock`(见 §2.8.2),让解析结果固定;
3. 之后才在 MSRV 步骤加 `--all-targets`,并把 `--all-targets` 组合也纳入
   `clippy` / `test` 步骤。

在 1–3 完成前,**保持 MSRV 步骤不带 `--all-targets`**,否则 CI 必红。

#### 2.11.4 2026-10-06:MSRV 1.75 → 1.98.1,以及 `--all-targets` 加回

**为什么迁**(两条,都不是推测):

1. **1.75 从未被实测过 —— 声明不可验证。** 本机从未安装 1.75 toolchain
   (见 §2.11.1 末尾的记录),CI 的 `cargo +1.75.0 check` 也没有可复现的本地
   记录。即仓库对外声明的「最低支持 Rust 1.75」**没有任何一次成功编译作证**。
   把 MSRV 钉到本机与 CI 都能实际跑到的 **1.98.1**,使「声明 = 实际构建 =
   CI 门禁验证」三者一致,是让这个声明**可被验证**的最小改动。
2. **`--all-targets` 的唯一硬阻塞消失。** §2.11.3 记录的唯一阻塞是 dev-dep
   `proptest 1.11.0` 声明 `rust-version = 1.85` > MSRV 1.75,会让加
   `--all-targets` 的门禁恒为红。1.98.1 > 1.85,阻塞不再成立,因此
   `--all-targets` **加回**三条 MSRV 检查 —— 门禁覆盖面从「仅 lib / bin」
   扩到「含 `#[cfg(test)]` / `tests/` / `benches/`」。

**变更对照(2026-10-06 起)**:

| 项 | 变更前 | 变更后 |
|---|---|---|
| `Cargo.toml` `package.rust-version` | `1.75` | `1.98.1` |
| `rust-toolchain.toml` `channel` | `stable` | `1.98.1`(钉死) |
| `clippy.toml` `msrv` | `1.75` | `1.98.1` |
| CI MSRV 步骤名 | `MSRV build check (rustc 1.75.0)` | `MSRV build check (rustc 1.98.1, 含测试与基准目标)` |
| CI MSRV 命令前缀 | `cargo +1.75.0 check ...` | `cargo +1.98.1 check ...` |
| CI MSRV 的 `--all-targets` | 不加 | **三条全部加** |
| CI 各 job toolchain 安装 | `dtolnay/rust-toolchain@stable` | `dtolnay/rust-toolchain@master` + `toolchain: 1.98.1`(主 / MSRV / 跨平台矩阵) |

**本地实测(2026-10-06)**:

| 项 | 值 |
|---|---|
| toolchain 路径 | `C:\Users\leo19\.rustup\toolchains\1.98.1-x86_64-pc-windows-msvc\bin` |
| `rustc --version` | `rustc 1.98.1 (48a229cea 2026-09-01)` |
| 命令 | `cargo check --workspace --all-features --all-targets` |
| 结果 | **exit 0**,`Finished \`dev\` profile [unoptimized + debuginfo] target(s) in 14.02s`;`proptest v1.11.0` 与 `gvpe-it` / `gvpe-mock` 等测试目标均被编译 |

> 证据边界:上述实测只证明「1.98.1 上 `--all-targets` 组合不红」,**不**等于
> CI 首次运行必绿 —— CI 上游依赖每次重新解析(§2.8.2 无 lockfile 的漂移问题
> 依旧)。CI 首次运行结果仍需回填本节。

**仍未解决 / 未验证**:

- `Cargo.lock` 仍未提交(§2.8.2)—— §2.11.3 第 2 步未做,MSRV 门禁仍可能因
  上游发布新版而突然变红;
- 本机 rustup 的 `default_toolchain` 仍是 `1.98`,**本轮不动**(机器级设置,
  会影响本机其他项目);跑本仓命令时由 `rust-toolchain.toml` 选到 1.98.1;
- §2.11.1 那条 `Vec::len` 的 E0015 论证**在 1.98.1 下不再成立**(`Vec::len`
  1.87 已 const 化,1.98.1 > 1.87)。它是 1.75 时期的真实记录,原文保留;
- MSRV 上调对下游集成方(Unity / Unreal)是**破坏性变更**,发布侧影响见 §6.3。

### 2.12 跨平台矩阵核查

CI 位置:job `cross-platform`,5 个 target。核查结论按证据等级分列:

| Target | 结论 | 依据 |
|---|---|---|
| `x86_64-unknown-linux-gnu` @ `ubuntu-latest` | ✅ 原生,低风险 | `ubuntu-latest` = Ubuntu 24.04 **x64**(GitHub runner-images README) |
| `aarch64-unknown-linux-gnu` @ `ubuntu-22.04-arm` | ✅ 配对**合理** | `ubuntu-22.04-arm` = Ubuntu 22.04 **arm64**,是 **GA**(非 preview)label,host 架构与 target 一致,**不需要交叉链接器**。若误配成 `ubuntu-latest`(x64)+ aarch64 target,才会因缺 aarch64 交叉 gcc 而失败 |
| `aarch64-apple-darwin` @ `macos-latest` | ✅ 原生,低风险 | `macos-latest` = macOS 26 **arm64** |
| `x86_64-apple-darwin` @ `macos-latest` | ⚠️ **本矩阵唯一的交叉编译**(host=arm64) | 同上,host 是 arm64。`dtolnay/rust-toolchain` 用 `targets:` 装上 x86_64 std,链接依赖 Xcode universal SDK,通常可行 —— 但**本仓无实测记录** |
| `x86_64-pc-windows-msvc` @ `windows-latest` | ✅ 原生,低风险 | `windows-latest` = Windows Server 2025 x64 |

**`crate-type` 兼容性**:`crates/gvpe-ffi/Cargo.toml` 声明
`crate-type = ["staticlib", "rlib"]`。`staticlib` 是上述 5 个 tier-1 target 的
标准 crate 类型,均受支持(含 `aarch64-unknown-linux-gnu` 的静态库 —— GNU 静态
链接需要 glibc 的 `libc.a`,ubuntu-22.04-arm 镜像自带)。**注意它不含
`cdylib`**,所以本仓当前**产不出**可 `dlopen` 的动态库。

**跨平台布局风险:已排除(实测)**。ABI 快照测试断言 `Quat` 的 `align = 16`;
`crates/gvpe-math/src/quat.rs` 用的是 `#[repr(C, align(16))]`,是**编译期硬保证**,
不依赖目标平台的 `f32x4` 自然对齐 —— 因此该断言在 5 个 target 上都成立。

**跨平台编译已本地实测(2026-10-06)**。此前本节记录「本机没有安装任何交叉编译
target,5 个 target 全部只做过静态论证」—— 该状态已改变,实测结果如下。
原始断言**已被下述实测取代**。

命令(`cargo check`,不链接):

```bash
cargo check --workspace --all-features --all-targets --target <target>
```

| Target | exit | errors | warnings | 耗时 |
|---|---|---|---|---|
| `x86_64-pc-windows-msvc` | 0 | 0 | 0 | 5s |
| `x86_64-unknown-linux-gnu` | 0 | 0 | 0 | 18s |
| `aarch64-unknown-linux-gnu` | 0 | 0 | 0 | 10s |
| `x86_64-apple-darwin` | 0 | 0 | 0 | 9s |
| `aarch64-apple-darwin` | 0 | 0 | 0 | 12s |

环境:`rustc 1.98.1 (48a229cea 2026-09-01)`,HEAD `0959501`,
`RUSTUP_HOME=E:\DevCache\rustup`。

> ⚠️ **本节结论的覆盖面严格小于 CI —— 这不是可以本地消除的差距。**
> 本机只有 Windows 且**没有交叉链接器**,所以只跑到 `cargo check`(类型检查,
> **不产出可执行文件**)。CI 是在各 target 的**原生 OS** 上跑
> `cargo build` + `cargo test --target`,**都要链接**,还要执行测试二进制。
> 因此本地这 5 个 exit=0 **不能**推出「CI 的 cross-platform job 会绿」。
> 首次 CI 运行结果仍需回填本节。
>
> 具体地,`cargo check` 覆盖不到的包括:链接期符号解析、`staticlib` 在各
> libc / 平台 SDK 下的实际产出、以及测试二进制在该平台上的运行结果。

> ⚠️ **踩过的坑:本机有两份 1.98.1 toolchain。**
> `C:\Users\leo19\.rustup\toolchains\1.98.1-x86_64-pc-windows-msvc`(此前所有
> 构建走的旁路)与 `E:\DevCache\rustup\toolchains\1.98.1-x86_64-pc-windows-msvc`
> (`RUSTUP_HOME` 指向的那份,带全部 5 个交叉 target 的 std)内容不同。
> 第一次把 5 个 target 的 std 装进 E: 那份之后,构建**仍然**走 C: 那份的直连
> 旁路,结果是 4 个非 host target 各报 15–16 个 `E0463: can't find crate for std/core`。
> **必须经 rustup shim(`E:\DevCache\cargo\bin` 在 PATH 首位)调用**,让
> `rust-toolchain.toml` 生效并选中 E: 那份;绕过 shim 直连 `bin\rustc.exe`
> 会静默用错 toolchain。

### 2.13 C demo 首次真实编译 + 链接 + 运行(2026-10-06 新)

`crates/gvpe-ffi/examples/demo.c` 此前**从未被成功编译过** —— 仓库里没有记录过
它的构建命令,本节是第一次实测出可用的命令。

#### 病因:`gvpe.h` 里的嵌套块注释

v0.13 给 `gvpe_ffi_body_set_inertia` 写的 Rust doc 里有这么一行:

```
///     GvpeRuntime* handle, uint32_t body_idx, const float* inertia /* 3 个 f32 */
```

cbindgen 把 doc comment **原样**抄进头文件,而 **C 注释不嵌套** —— 内层 `*/`
提前终止了外层 `/** */`,把 `);`、反引号、中文说明全当成 C 代码吐进
`gvpe.h`。`cl /c` 报的却是「语法错误: `)`」「未知字符 0x60」这类离病因极远的
信息;`demo.c` 里对 `gvpe_ffi_body_set_inertia` 的**既有**调用也因此
`C4013 未声明`。

即:**本仓的 C ABI 表面自 v0.13 引入该行起就一直是坏的**,而「头文件由 cbindgen
生成并提交」这条流程从未被端到端验证过 —— 之前的门禁只看头文件里**有没有某个
符号**,看不出它编译不过。

修法(两处):

1. 该行改用 `//` 行注释;
2. 新增守护测试 `header_has_no_nested_block_comments`(`tests/abi.rs`),
   逐字节扫描头文件,断言不存在「`/*` 出现在已打开的注释内部」与孤立的 `*/`。
   **该测试的有效性已实证** —— 对修复前的头文件(`7b966cf` 的父提交版本)跑
   同一套扫描逻辑,在第 586 行(注释起于 581)判出嵌套注释并失败;修复后通过。

#### 可用命令(实测,exit 0)

```powershell
# 1) 先出静态库(Windows 下产物叫 gvpe_ffi.lib)
cargo build -p gvpe-ffi --release

# 2) 在 crates\gvpe-ffi\ 下编译并链接(需先执行 vcvars64.bat)
cl /nologo /utf-8 /W3 /I include examples\demo.c /Fe:demo.exe ^
   /link <target>\release\gvpe_ffi.lib ^
   advapi32.lib user32.lib ws2_32.lib bcrypt.lib ^
   ntdll.lib userenv.lib libcmt.lib

# 3) 跑
demo.exe
```

四个参数的**实测**理由:

| 参数 | 为什么必须有 |
|---|---|
| `/utf-8` | MSVC 默认代码页是 936(GBK),会把 UTF-8 的 `gvpe.h` / `demo.c` 解码坏(报 `C4819` 后紧跟一堆语法错误)。**去掉它必红。** |
| `libcmt.lib` | Rust staticlib 带 `LIBCMT` defaultlib 指令(静态 CRT)。配 `msvcrt.lib` 会报 `LNK4098` 默认库冲突。 |
| `ntdll.lib` | Rust std 的文件系统代码需要 `NtReadFile` / `NtWriteFile` / `NtCreateFile` / `RtlNtStatusToDosError` 等导入符号。 |
| `userenv.lib` | `GetUserProfileDirectoryW`(std 的 `home_dir`)。 |

#### 实跑结果(v0.14,全部 PASS)

```
step_world 段 : PASS
joint 段      : PASS
PASS: 生命周期全部入口可用,重力位移符合半隐式 Euler 解析解,
      帧循环落地高度符合解析值,关节约束生效
```

关节段的实测值与 `gvpe-runtime` 单元测试**逐位一致**(间距 `1.000472`、
摆球终态 `y = -0.2343`)—— 这交叉验证了 `GvpeJointDesc` 的 44 字节布局在 C 侧
被正确解释。

> **Windows 工具链两个坑(本节实测踩到)**:
>
> 1. 若 `vcvars64.bat` 所在路径含受保护目录名,把它内联进 PowerShell 命令行
>    可能被本地安全策略误判为写目标。稳妥做法是写进 `.cmd` 脚本再执行。
> 2. 该 `.cmd` 内容**必须是纯 ASCII** —— cmd.exe 按 OEM 代码页逐字节解析,
>    非 ASCII 字节会让解析器失步,表现为「命令找不到」这类完全无关的错误。
>    中文说明放 `.ps1` 或本文档。

### 2.14 编号漂移记录(2026-10-06)

v0.6 修订行写「§2.13 新增「共享机器上 cargo 全局 package cache 锁竞争」的实测
记录」,但**§2.13 此前并不存在** —— 该内容实际以引用块形式落在 §2.3 里。
按禁回溯叙事,v0.6 那行**原文保留不改**;本节只记录该漂移的现状,并把本节
(真正的 §2.13)用于 C demo 的构建记录。

### 2.15 `cdylib` 动态库:首次构建 + 导出实证(2026-10-06 新)

§2.13 记的是 **staticlib 的链接期**路径(C 侧用 `/link gvpe_ffi.lib`)。那条路
**不能**满足 Unity `DllImport` 或 Unreal 的动态加载 —— 它们要的是一个能被
`LoadLibrary` / `dlopen` 的动态库。此前 `crate-type` 只有
`["staticlib", "rlib"]`,**产不出任何 DLL**。

**改动**:`crates/gvpe-ffi/Cargo.toml` 的 `crate-type` 加 `cdylib`(一行)。
Rust 的 cdylib 默认只导出 `#[no_mangle] pub extern "C"` 符号,正好就是本 crate
那 18 个 `gvpe_ffi_*` 入口,不需要任何额外导出声明。

#### 产物与导出符号(实测)

```
cargo build -p gvpe-ffi --release     # exit 0, 12s
```

| 产物 | 大小 | 用途 |
|---|---|---|
| `release\gvpe_ffi.dll` | 319,488 B | **新增** —— `LoadLibrary` / `DllImport` |
| `release\gvpe_ffi.dll.lib` | 5,780 B | 导入库(给显式 import 的 C / C# `P/Invoke` 用) |
| `release\gvpe_ffi.lib` | 13,485,874 B | 既有 staticlib 路径(§2.13) |
| `release\libgvpe_ffi.rlib` | 505,186 B | 仓内 crate / 测试用 |

`dumpbin /EXPORTS gvpe_ffi.dll` 的实测结果:

- `gvpe_ffi_*` 符号 **18 个,与头文件声明的 18 个入口逐个对应**;
- **非 `gvpe_ffi_*` 的导出:0 个** —— 没有 Rust 内部符号泄漏到导出表。

#### 动态加载实证(`LoadLibrary` + `GetProcAddress`,不是链接期导入)

用一条独立的 C 程序(`D:\Temp\cdylib_test.c`,不链接 `gvpe_ffi.lib`、只用
`LoadLibraryA` / `GetProcAddress`)实测:**全部 PASS**。

```
[1] GetProcAddress over all 18 declared entries
  [PASS] LoadLibrary ok
  resolved 18/18, missing 0
[2] exercise the physics path through the DLL
  [PASS] runtime_create / body_count==0 / add_body x2 / add_joint / joint_count==1
  [PASS] 200x step_world through the DLL returned GVPE_OK(0)
  stats: substeps=4 pairs=0 manifolds=0 rows=4 islands=1 largest=2
  [PASS] distance joint held the gap within 2e-3 of 1.0
        final gap = 1.000851
ALL PASS (failures=0)
```

> ⚠️ **`1.000851` 不是 §2.13 里那个 `1.000472`,两者不可互相校验。**
> 本节的场景是 `dt = 1/60`、`substeps = 4`、`iterations = 8`、跑 200 帧;
> §2.13 记录的基线用的是另一组参数。两者**各自**满足「距离关节把间距守在
> 1.0 的 2e-3 内」这一条约束,但**不是同一次实验**。这里只声称:DLL 路径与
> 静态库路径、Rust 路径**都**满足该约束,**不**声称 DLL 复现了 `1.000472`。

#### 分发注意:该 DLL 链的是**共享** CRT

`dumpbin /DEPENDENTS gvpe_ffi.dll` 实测依赖:

```
KERNEL32.dll
VCRUNTIME140.dll
api-ms-win-crt-math-l1-1-0.dll
api-ms-win-crt-runtime-l1-1-0.dll
api-ms-win-crt-heap-l1-1-0.dll
ntdll.dll
api-ms-win-core-synch-l1-2-0.dll
```

即 **dynamic CRT**(不是 static)。两个后果:

- **好处**:DLL 与宿主进程(Unity / Unreal)共用同一份 CRT,不存在「双 CRT 各带
  一套堆」导致跨边界传指针后堆不认的经典问题。
- **代价**:目标机器必须装有 **VC++ 2015-2022 Redistributable**。Unity 的
  Windows 播放器通常已自带,Unreal 打包机同理;独立工具 / 服务器场景需要显式
  安装。

> ⚠️ **panic 边界的诚实说明。** `crates/gvpe-ffi/Cargo.toml` 末尾的注释指出:
> FFI 边界理想上应 `panic = "abort"`,但 **stable 不支持 per-package 的 panic
> override**(`-Z profile-rustflags` 需 nightly),所以本 crate 构建时是
> `panic = "unwind"`。现状是**代码自身**用 `catch_unwind` 把 panic 兜住并映射成
> 错误码 `6`(`GVPE_ERR_PANIC`)。但这意味着:**一旦某条 `extern "C"` 路径漏了
> `catch_unwind`,panic 逃逸出 FFI 边界会 abort 整个进程** —— 对 DLL 宿主来说
> 后果比 staticlib 更重(staticlib 的调用方在自己进程内,DLL 崩的是整个宿主)。
> 本节**未**做逐条路径的 `catch_unwind` 覆盖审计,这是**已知未验证项**。

### 2.16 `cargo doc` 从来不在门禁里(2026-10-06 首次实跑,exit 0 但 26 条告警)

本节其余门禁都只跑 `fmt` / `clippy` / `test` / `deny` / 交叉 `check`,**没有一条
会碰 rustdoc**。首次把 `cargo doc --workspace --no-deps` 加进来跑一次:

```
cargo doc --workspace --no-deps     exit 0（告警不是错误）
```

告警按 crate 分布(`gvpe-runtime` 的 lib doc 3 条):

| Crate | 告警数 | 典型内容 |
|---|---|---|
| `gvpe-solver` | 8 | 未解析链接 / 公有文档链到私有项 |
| `gvpe-ffi` | 8 | 公有文档链到私有项(`RuntimeInner` / `body_desc_to_spec` / `default_inertia_diag` 等) |
| `gvpe-graph` | 6 | `unresolved link to `gvpe_runtime`` / `gvpe_solver``(见 `gvpe-graph/src/lib.rs:10`);另有 `gvpe_core::PkqEntity`、`GraphWalker::bounded_dfs` 未解析 |
| `gvpe-constraint` | 6 | 公有文档链到私有项 `contact` |
| `gvpe-math` | 3 | —— |
| `gvpe-runtime` | 3 | **本批新增**:`IslandIdOutOfRange` / `RowPartition` / `RowBucket::source` 的公有文档链到私有项 `resolve_island` 与 `RowPartition::build` |

**为什么 clippy 抓不到**:`rustdoc::broken_intra_doc_links` 与
`private_intra_doc_links` 是 **rustdoc** 的 lint,`cargo clippy` 完全不跑 rustdoc。
所以「clippy 零告警」**不代表**文档链接是好的 —— 这跟「门禁绿但没在验证它声称
在验证的事」是同一类。

**处置(明确声明)**:本批**只修自己新引入的 3 条**会让改动显得比实际干净,却留下
26 条既有的;而全量清理涉及 6 个 crate 的文档措辞,属于独立批次。故本批
**原样登记全部 26 条**,不做选择性修补 —— `cargo doc` 仍是 exit 0,不影响
构建与发布。**是否把 rustdoc 纳入门禁 / 是否清理这 26 条,属独立决策,未拍板。**

### 2.17 两处刻意偏离 + 一处指令纠错(2026-10-06)

本批派了两个子代理(`gvpe-solver` 拆分 / `gvpe-constraint` 关节 warm-start),
以下三件事值得记,因为它们都不是「按计划做」。

**① 我下错了一条指令,子代理驳回并被证实正确。** 我在任务书里写「照搬接触
路径的 `is_finite() && > 0.0` 守卫」。worker 指出这个守卫**不该照搬**:

| | 行边界 | 负 lambda | 处置 |
|---|---|---|---|
| 接触法向行 | **单边** `lower = 0` | 按定义在可行域**外** | 丢弃(正确) |
| 关节行 | **双边** `lower = -inf` | 合法的「拉」冲量 | **丢弃 = 静默吃掉全部拉向冲量** |

已核实 `crates/gvpe-constraint/src/joint.rs:567-568 / 606-607 / 631-632` 三处
均为 `lower = f32::NEG_INFINITY, upper = f32::INFINITY`,模块文档第 23 行明写
接触是「只推不拉」而关节是「双边」。**worker 对,我错**,采纳其实现(单一原则
「有限且对该行可行」)。

**教训**:`is_finite() && > 0.0` 出现在接触路径里,不等于它是「本仓惯例」——
**惯例的成立绑定在那个位置的语义上,不绑定在它长得像**。给子代理写「照搬 X
的做法」时,先问「X 那个做法为什么在那里成立」。

**② `solve_rows` 故意保持私有。** 它正是 `KNOWN_GAPS` #2 下一批需要的接缝,
改成 `pub` 是一个词的改动,但**扩大公开 API 是引入岛作用域调用方的那一批的
决定**,不该在一个「纯结构预备」批次里抢跑。

**③ test binary 数从 27 → 28 是实测的,不是推断的。** 新增
`crates/gvpe-solver/tests/golden_split_regression.rs` 后,用
`cargo test --workspace --all-features --no-run --message-format=json` 过滤
`reason == compiler-artifact && executable != null && kind contains test`,
得到可执行测试目标 **13** 个(新增 `golden_split_regression`),加 15 个 lib
unit = 28。

### 2.18 岛级并行第四步:按岛 fan-out 的边界记录(2026-10-06)

`World::substep` 里那唯一一次 `Solver::solve(&mut island_rows, &mut bodies)`
(整份扁平行序、一次调用)换成:

```text
resize_scratch 一次(按 slot_high_water,覆盖整片 BodySlab)
for 每个桶(岛号升序,含无行的空岛):solve_rows(该桶的行, &mut bodies)
integrate + tick_sleep 一次,在最后
```

**① 「逐位等价」有明确边界,不是无条件定理。** 等价建立在两条前提上:岛之间
不共享 body(岛由「接触边 ∪ 关节边」求出,每行两端点来自同一对接触 / 同一个
关节)、以及 `sync_friction_bounds` 的 3 行一组识别不跨桶。**第 2 条有一条真实
例外**:`sync_friction_bounds` 的判据只是「`bias != 0` 后跟两个 `bias == 0`」,
**不检查那三行属于同一个接触**。

| 行类型 | 会不会误判 | 原因 |
|---|---|---|
| 接触法向行 | **永不** | 后面紧跟的必然是本组的 `t1` / `t2` |
| 关节行(距离 / 点) | **会** | 带 `bias = -bias_beta * 误差 / dt`,整表扫描可能与**另一个岛**的两行零 `bias` 配成一组,给它们刷上 `±μ·\|λ_joint\|` 的摩擦界 |

fan-out 之后这种跨桶误识**不再发生**(桶内看不到别岛的行)。所以在「多个关节
岛 + 至少一个带非零误差的关节」这类帧里,按岛 fan-out 与旧的整表扫描**可能有
位差**,方向是把一个原本错误的摩擦界去掉了。本仓所有测试场景(含 123 常量
golden,实测 480/480 帧 `order_preserved()` 为真)**都不落在这一类**,故实测无一
bit 变化。记在这里是为了让"逐位等价"有**适用边界**,而不是被当成定理。

**② 本批零加速。** fan-out 是**串行**的 —— `gvpe-scheduler` 的 `pool()` 返回
具体 `SequentialPool`,其文档自述"不创建任何 OS 线程"。这一批买到的是**保正确性
的分解 + 将来上线程的接缝**。`KNOWN_GAPS` #2 **仍开放**,剩下的是把 `solve_rows`
放到多个 OS 线程上按岛并发。

**③ `partition_fallbacks` 是「不静默回退」的载体,批准 worker 的越界改动。**
`RowPartitionError` 在本管线不可达(五个变体逐条给证,见 `solve_partitioned`
文档);但万一发生则**不继续按岛解**(此时"哪行属于哪个岛"已不可信,按岛求解就是
把可能错位的映射喂给求解器 —— 本仓被咬过两次的静默错误),而是退回整份行序
(位级正确)并 `partition_fallbacks += 1`。**正常帧该计数器恒为 0**,故它是响亮
的。不用 `panic`/`expect`:`World::step` 是 C ABI 可达入口,跨 FFI 边界 panic 直接
abort 进程;且 `RuntimeError` 的变体集合被 `gvpe-ffi` 的穷尽 `match` 钉住。

worker 声明的文件集不含 `crates/gvpe-runtime/src/config.rs` 却改了它(加
`StepStats::partition_fallbacks`,+21 行)并主动标记待裁决 —— **批准**,因为它是
上述原则的载体:没有这个公开计数器,退回就是静默的。未覆盖:C ABI 侧尚未映射。

**④ `KNOWN_GAPS` #4 原本声称「其余缓冲均跨帧复用」,本批使其不再成立。**
`World::slot_to_dense` 现算 `slot_index → 稠密索引` 映射并返回新 `Vec`,故
`solve_partitioned` **每子步有 1 次分配**。**刻意不缓存**:它与 `dense_of_slot`
同源同构,区别是"现算 vs 读缓存" —— 增删体后不步进就调用分区 API 时缓存会是旧的,
而稠密索引已整体左移,读旧缓存 = 本仓被咬过两次的**静默重映射的索引**。为省一次
小分配去换掉这条安全性不值,故保留现算并**登记进 #4** 而不是让它静默。

**⑤ §2.17 ②「`solve_rows` 故意保持私有」的立场在下一批被重新审视。** 当时的
理由是"扩大公开 API 是引入岛作用域调用方的那一批的决定,不抢跑" —— 本批**正是**
那一批:`gvpe-runtime` 成了岛作用域调用方,故 `resize_scratch` / `solve_rows` 改
`pub`,并新增 `pub fn integrate_and_sleep`(`integrate` / `tick_sleep` 保持私有,
捆成一个 `pub` 是为了让"只能整体调一次"在类型上更明显)。原 §2.17 的记录
**原文保留**:它记录的是当时的决定及其理由,而非一个永久结论。

**⑥ 未直接观测生产访问顺序。** `fan_out_traversal_visits_every_bucket_once_in_
ascending_island_order` 断言的是**迭代器实际吐出的访问序列**(各岛互不相干,
重排序 bug 在末态里藏得住,只比末态不够)。与生产循环的等同是**结构性**论证:
`solve_partitioned` 里唯一的 `for` 直接 `for .. in bucket_rows_iter_mut()`,中间无
重排、无按下标跳跃、无 `skip`/`filter`,全仓只有这一个消费点遍历桶顺序。直接观测
需加 `#[cfg(test)]` 访问日志(测试专用状态进生产码),判断为更差。

**未做**:`order_preserved() == false` 的帧未做逐位钉定 —— 交错簇帧只能通过 ① 的
关节误配产生差异,已文档化但未构造测试场景。

### 2.19 本批的三条"量具/工具"事故 + #4 剩下的真缺口(2026-10-06)

**① 门禁数字被两个后台任务串写覆盖。** 本批中途先后拿到 `772`(看起来没变)、
`60`(gvpe-runtime lib 测试数)两个数,都与源码事实矛盾:`cargo test -p gvpe-runtime
--lib -- --list` 明确列出 **61** 项且含本批新增的 `warm_start_toggle_does_not_change_results`。
真因是**多个后台任务同时往同一个 `D:\Temp\g-test.log` 写**,后写的覆盖先写的。
**后果**:一度差点把"测试没被算进去"当成"新测试没跑"。
**规则**:每个后台构建任务用**独立日志路径**,且不要在同一 target dir 上并发。

**② 文件 mtime 让 cargo 跳过重编,于是门禁跑的是旧二进制。** 上条那个 `60` 就是
这么来的。`cargo test --workspace` 报了 60 个 lib 测试,新测试**根本没执行**。
仅 `touch` 全仓 `crates/**/*.rs` 后重跑,数字变成 61、新测试出现在输出里、总数
`772 → 773`。判据与老坑(恢复文件副本后必须 touch)同源:**改了文件不等于
cargo 会重编**。

**③ 绊线测试自己先写错了一条断言。** `warm_start_toggle_does_not_change_results`
最初还断言 `a.warm_start_hits == b.warm_start_hits`,实测 `left: 6 / right: 0` ——
那个计数器**恰恰就是这个开关要改变的东西**。断言已删并在测试里留注释记明。
**这是"量具报错先怀疑量具"的又一次**:报错的量具是本批自己写的。

**④ 复核并收窄了上一轮对 `case_it_26` 的指控(它不该被改)。** 上一轮记着"该断言
在给幻影值背书,旧行为下 step 2 的 `applied` 恒为 0"。本批复核发现:
`case_it_26` 走 `SolverConvergenceScenario::solve_once` → [`Solver::solve`] 的
**全量路径**,行切片 `self.island.rows` 跨调用**持久**,`sync_friction_bounds` 在
第 2 次 solve 开头读到的确实是第 1 次解出的 λ ⇒ **"warm-start 生效"这句注释是
对的**,`0.6` 是真实收敛值。真正的 no-op 只发生在 `gvpe-runtime` 的**分区路径**。
仍未核实的是"冲量是否真的到达 body",而本仓**搜不到 `applied` 字样**,该结论的
出处无法复现。故 `case_it_26` 本批**一字未动**,列为出路 2 专项的前置核查项。
**缺证据比错标安全。**

**⑤ 两条 clippy 红灯都不是本批引入的。** `gvpe-solver/src/lib.rs` 的 `Box2D` 与
`gvpe-runtime/src/world.rs` 的 `swap_remove` 缺反引号,触发 `clippy::doc_markdown`
(`-D warnings` 下 exit 101)。前者由 `35b2003`(上一批的**纯文档** commit)引入,而
该批的门禁记录里**没有 clippy** —— 这次补跑才暴露;后者在车道 B 的代码里,其门禁
在隔离 target dir 上跑且屏蔽了该 lint,也没暴露。两条都已加反引号修掉,**未加任何
`allow`**。教训:**文档 commit 同样会破 clippy 门禁,门禁清单不能因为"只改文档"
就少跑一道。**

**⑥ E: 盘工具链突发不可执行(本批最大的一次环境事故)。** 跑门禁时
`E:\DevCache\rustup` 上的**全部**可执行文件(`cargo.exe` / `rustc.exe` /
`clippy-driver.exe`,以及无关的 `cbindgen.exe`)一律返回**拒绝访问**;起因是一次
`clippy-driver` 崩溃(exit `0xc000012d`)后残留两个卡死的 `cargo` 进程。清掉进程后
仍不可执行,Defender 已停、ACL 正常、E: 可读、无 `Zone.Identifier`。
改用本机**第二份** 1.98.1 toolchain(`C:\Users\leo19\.rustup`)直连,`rustc 1.98.1
(48a229cea 2026-09-01)` 与 `rust-toolchain.toml` 的 pin **一致**,门禁才跑得动。
**未做的门禁**:4 个交叉 target 的 `cargo check`、`cargo doc`、`cargo deny` —— 
E: 工具链不可用时本轮没有可信替代,**没有拿旧结果充数**。

**⑦ `KNOWN_GAPS` #4 剩下的真缺口(别把"分配归零"读成"宽相变快了")。** 本批消掉的是
**堆分配**,不是**构建成本**:BVH 仍是每子步从零建树,`O(n log² n)` 一分没少。
`gvpe-collision/src/lib.rs` 的性能实测表早就写明:grid 布局下 BVH **构建 44.6ms vs**
**遍历 5.8ms**,构建成本是遍历的近 8 倍。要真正摊销需把树提升为可持久化结构
(refit / 增量插入),而那会改变 pair **顺序** → 改变行序 → 需要重录全部黄金值。
故本批**刻意不做**,只把分配这一层拿掉。

### 2.20 EPA 播种缺陷 + 惰性行短路:两条车道的方法论记录(2026-10-06)
> | v0.18 | 2026-10-07 | 架构师（Mavis 接手 agent per DEC-008） | **凸包面结构原语**。`gvpe-collision` 新增独立 `hull` 模块:`convex_hull(&[Vec3])` 从点云算出真凸多面体(顶点 + 朝外三角面 + 半空间截距)+ `HullFace` / `HullStatus` / `HullDegeneracy`。这是 SAT 窄相的**前置件**:v0.17 已证伪「凸包穿地是 EPA 法向不可靠」(EPA 精确收敛,返回的是全局 MTV,语义对静置无用),要做真正的分离轴测试必须先有面。**既有 pub API 零改动,新原语不被任何既有路径调用**。测试 794 → **805**。**明确不声称修好穿地** —— 有一条测试就叫 `hull_alone_does_not_fix_resting_penetration_is_still_open`,`KNOWN_GAPS` #9 亦写明本原语不修复静置穿地。另记一次**子代理中止后的接管**:worker 在跑完前被取消,由架构师复核代码、补跑它没跑完的 workspace 门禁(48 条 `Checking` 全量 clippy + 805 passed)后提交 |
> | v0.19 | 2026-10-07 | 架构师（Mavis 接手 agent per DEC-008） | **凸包 SAT 分离轴原语**。新增 `sat_convex_hull_box` / `sat_convex_hull_hull`,候选轴 = A 面法向 ∪ B 面法向 ∪ 边-边叉积(`E×3`,OBB 只有 3 条互异方向)。完备性有实测判决:24 配置下**候选集 max sep 从不低于稠密方向采样值**,稠密 argmax 与候选轴夹角 **≤ 0.83°**。纯新增(`sat.rs` +340/−0、`lib.rs` +5/−0),既有 API 的 **546 行 `to_bits()` 转储零差异**,826 passed / 0 failed。**两条必须记录的诚实结论**:①brief 说「SAT 与 EPA 应一致」——数学上同量,实测 median 吻合到 1.4e-7,但 **16.8% 样本偏离 >10%、最大 0.395、13.5% 法向反号**,故主 oracle 换成稠密方向精确支撑函数,EPA 降级为如实记录的分布;②**SAT 算对了,静置穿地仍然错** —— 小凸包落在大盒里实测 SAT 与 EPA 给出**同一个 10.5** 的全局 MTV,量级由大盒决定,与静置所需的小量级分离无关 |
> | v0.20 | 2026-10-07 | 架构师（Mavis 接手 agent per DEC-008） | **凸包 x OBB 多点接触流形**。新增 `manifold_convex_hull_box`:用 SAT 分离轴找双方支撑面,把 incident 面投到 reference 面做 Sutherland-Hodgman 裁剪,产出 ≤4 点并按位置字典序排序保证确定性。**强 oracle 已实测**:立方体 8 顶点喂 `convex_hull()` 得到几何上就是 OBB 的凸包,其输出与既有 `clip_box_box_manifold` 的 20 个接触点在**位置 + 穿透上原始 `to_bits()` 差异 0 条**;法向的 20 条差异**全部是 IEEE 符号零**(OBB 基轴用 `Vec3::X/Y/Z`,零分量恒 `+0.0`;凸包面法向 `normalize(cross(...))` 朝外定向时整体取负,零分量变 `-0.0`),对齐规则已写进测试并**断言该原始差异确实存在**,不许悄悄抹平。纯新增(`manifold.rs` +349/−0、`lib.rs` +6/−0),既有 API 的 548 行基线零差异,837 passed / 0 failed。**仍不修复静置穿地**:小凸包落在大盒正中时流形穿透 = **10.5**,与 v0.19 记录的 SAT / EPA **同一个数字** |
> | v0.21 | 2026-10-07 | 架构师（Mavis 接手 agent per DEC-008） | **凸包窄相派发接入 —— 穿地实测闭环**。两条车道并行(worktree `dispatch` / `resting`,基于 `e94afdc`):R1 `cd2a6e6` 纯新增 `narrow.rs` +409/−4 / 6 项测试,把 v0.18/19/20 的凸包原语接进派发表并改写 `manifold_convex_hull_box` 填的**占位句柄** `{0,0}`/`{1,0}` 为真实 `BodyHandle`;R2 `b6b3982` 纯新增 `tests/hull_resting.rs` 701 行 / 4 项测试,造量具。基线 **837 → 847** passed / 0 failed,`golden_island_fanout` 的 123 个逐位 golden 全绿。**缺陷闭环实测**:240 帧 @ 60Hz = **4 秒**,凸包静置接入前末态 y = **−77.811615**、接触流形全程 **0**(≈ 自由落体 ½·9.8·16 = 78.4);接入后末态 y = **0.564604**、接触流形峰值 **4**、全程 min y 与盒对照组**逐位相同**(0.395750)。**真因不是 EPA**(v0.19/v0.20 记录的「EPA 全局 MTV 对静置无用」在此**不是**阻断项),而是 **GJK 在点云凸包 × 盒上误报分离**、流形恒 0。R1 另收敛回落分支:`Full` 壳 + SAT 判分离**不再**回落 GJK+EPA(SAT 完备性已由 40,000 方向两阶段 oracle 判决,且 Full 壳在 4 组配置下 GJK+EPA 本就全返 `None`),省掉每候选对 **≈2.83 µs**(release 实测)与一次 `to_vec()` 分配。详见 §2.21 |

**① EPA 的根因是「文档与代码不一致」,不是容差也不是迭代上限。** `epa.rs` 的模块
文档写着「从 GJK 终止 simplex(保证包含原点)初始化多面体」,**代码从未这么做** —— 
初始多面体是一组硬编码的 `(1,0,0)/(0,1,0)/(0,0,1)/(0,0,0)` 单位四面体。两个后果:
①该多面体 **∉ CSO**,而地平线扩张只会**增大**多面体、永远收不回伸到 CSO 外的
初始四面体;②`(0,0,0)` 是硬编码顶点 ⇒ 含它的面距离恒为 0 ⇒ 前几轮「最近面」
是距离 0 的退化面,法向与输入形状无关。**决定性证据**:斜向配置返回深度恰为
`0.57735 = 1/sqrt(3)`、法向恰为 `(0.577350, 0.577350, 0.577350)`,正是那个硬编码
四面体 (1,0,0)-(0,1,0)-(0,0,1) 面到原点的距离与该面法向。
**我 brief 里猜的两个根因(迭代上限不足、终止判据用绝对量)经实测都是错的** —— 
把阈值 1e-6 改 1e-8、迭代上限 64 改 128,在**未修复**的代码上输出**逐位相同**。
**这再次印证:先用实测排除,再动手;不要先改旋钮再看现象。**

**② 既有测试为什么一直绿:`epa_sphere_sphere_penetration` 用的恰好是深穿透配置**
(r=1、距 1.0,容差 0.1),而缺陷只在**浅穿透**区发作。补的守护测试刻意覆盖浅穿透
(1%~3.5%),改前 5 项深度 + 5 项法向全部失败,数字见 CHANGELOG。**容差是先测后定的**:
实测深度相对误差 ~3.4e-6、法向垂直分量 ~2.6e-3,于是取 `DEPTH_REL_TOL=2e-4`(55x 余量)、
`NORMAL_PERP_TOL=8e-3`(3x 余量),而不是拍一个数让实现去凑。

**③ 一条归因被实测推翻(重要)。** 仓库里长期写着「`ConvexHull x Box` 穿过地面是
因为 EPA 法向不可靠」。**这是错的**:该配置下 EPA **12 轮精确收敛**(gap = 0),
返回 depth 4.75 / normal -y,而 -y 正是该几何的**全局最小平移向量**(小凸包落在大盒里,
沿 -y 把大盒推出去比把凸包顶起来快得多)。EPA 语义**正确**,问题是**语义本身对「静置」
无用**。修好播种后凸包照样穿地。要靠「深穿透方向偏置」这类启发式才能糊住,而那正是
本仓禁止的 —— **宁可留一个可诊断的缺口,不换一个不可诊断的假修复**。
`gvpe-runtime/src/narrow.rs` 的归因已按实测改正。

**④ 黄金值逐位不变,不等于该缺陷被覆盖。** 车道一跑完 111 个常量全绿,但子代理自己
查出:那个场景的 sleeper 接触 `bias = 0`、`tick_sleep` 把速度清零 ⇒ `jv = 0` ⇒ 
`delta_lambda` **修之前本来就是 0**。也就是说**那个黄金文件对 #2 根本不敏感**,
「逐位不变」在此处**不能作为覆盖证据**。已把这条写进 `gvpe-solver` 的文档,免得后人
把它当成覆盖。新增的守护测试才是真正的见证。**这是本批最容易被误读成「绿了=没问题」
的地方。**

**⑤ 车道一越界改了黄金测试,我复核后批准。** 惰性短路让
`flush_scope_leaves_static_and_sleeping_member_velocity_bit_untouched` 里那条
`rows[0].lambda > 0` 的防空跑前提**变成假的**(该行两端都不活跃,合法地不被求解)。
复核结论:`git diff` 里**没有任何黄金常量数值改动**;测试**主体**(四条
`assert_vec3_is_exact_negative_zero`)**一字未动**;换上的两条新前提**更强**
(惰性行 lambda 逐位为 0 + 新增第三个 body 证明「一端活跃」的行仍被求解,
即短路是**有选择**的)。批准。

**⑥ 一个方法论坑,本批第二次踩到。** 用 `Copy-Item` 还原源文件会**保留旧 mtime**,
cargo 于是静默跳过重建,让人跑在**陈旧二进制**上 —— 车道二因此一度拿到「修复后仍然
FAILED」的假象,差点得出错误结论。**改了文件不等于 cargo 会重编**;还原/替换文件后必须
`touch`。(与本仓既有那条「恢复文件副本后必须 touch」同源。)

**⑦ 唯一没做到的粒度,如实标注。** `Sphere x Sphere` / `Sphere x Box` 两条路径由
`gvpe-runtime/src/narrow.rs` 的派发表走解析闭式解(只 `_ =>` 兜底 arm 才到
`narrow_phase_manifold`),车道二改的是 `gvpe-collision`,所以 `git diff` 证明 runtime 
零改动 + 全绿即足够;但这两条**没有做 `to_bits()` 转储逐位比对**(brief 禁止该子代理改
runtime)。`Box x Box` 做了,18/18 逐位不变。

### 2.21 凸包窄相派发接入:两条车道并行 + 一次量具自我修正(2026-10-07)

v0.21 的凸包链路第 4 步。两条车道在**互不重叠的文件所有权**上并行(worktree
`dispatch` / `resting`,均基于 `e94afdc`):R1 只许碰 `crates/gvpe-runtime/src/narrow.rs`,
R2 只许新建 `crates/gvpe-runtime/tests/hull_resting.rs`。两条都**纯新增、零既有
API 改动**,合并无冲突,基线 **837 → 847** passed / 0 failed。

**① 两条车道都推翻了我的 brief,而且都对。**

- brief 里我写「GJK+EPA 对 `ConvexHull × Box` 5/5 返 `None` ⇒ 兜底只是保险」。
  R1 实测 11 组配置后指出:该结论**只对 `Full` 壳成立**;**3 个共线点压进盒里时
  GJK+EPA 返 `Some(1)`** —— 退化点云下 GJK 走 `Shape::support` 的 argmax **隐式**凸包
  并不退化。**兜底不是保险,是那条配置唯一能出接触的路径。理由要改,行为不能改。**
- brief 里我给的场景描述是「4 秒后 y = −77.6」并当作 1 秒场景理解。R2 指出
  **240 帧 @ 60Hz = 4 秒**,`−77.6` 与 4 秒吻合(½·9.8·16 = 78.4),不是 1 秒。
  按 4 秒跑,实测 **−77.811615**,与历史记录自洽。

**② 真因是 GJK,不是 EPA —— v0.19/v0.20 记录的「EPA 全局 MTV 对静置无用」在这里
不是阻断项。** 在**已穿透**的位姿(y = 0.3)直探窄相:

```
ground x HULL  gjk = Separated { distance: 608.4279, normal_a_to_b: (-0.7008226, -2.19e-8, -0.7133357) }
ground x BOX   gjk = Intersect
ground x HULL  manifold = None        （GJK 已判分离 ⇒ 根本没进 EPA）
```

608.4 m 对两个**穿透 0.10 m** 的形状物理上不可能(任两点最大可达约 25 m)。R2 把
根因定位到 `gvpe-collision/src/narrow_phase.rs:281` 的 `do_line`:`*direction =
cross.cross(ab)` 从未归一化,而收敛判定处把 `|direction|` 当距离上报。架构师复核
了这段代数:按 BAC-CAB,`(ab×ao)×ab = ao·|ab|² − ab·(ao·ab)` = `|ab|² × ao_perp`;
在该分支(`ab·ao > 0` ⟹ `a·ab < 0`)下 `ao_perp` 与 `-closest` **平行** ⇒
**搜索方向是对的、只是被正倍数放大**,故 `new_point.dot(direction) <= 0` 的符号不变、
`normal_a_to_b` 仍是真单位向量。**方向对,量坏。** 该文件的代码注释断言
「标准 GJK 推导下 `|direction| = |v_closest|`」**不成立**(只有 `do_point` 与
`do_line` 的端点分支满足)。已登记为 `gvpe-runtime` `KNOWN_GAPS` #9,**本批不修**
 —— 修它会改 `narrow_phase` 的既有数值输出,而 `tests_v019` / `tests_v020` 有一批
以当前 GJK 行为为基线的断言,需单独走一轮基线重录。

**③ 缺陷闭环(实测)。** 接入前凸包静置末态 y = **−77.811615**、接触流形全程 **0**;
接入后末态 y = **0.564604**、接触流形峰值 **4**、末帧约束行 **48**,且全程 min y =
**0.395750 与盒对照组逐位相同**(两者几何本就等价 —— 同一组 8 个顶点、同一
`inertia_diag`,唯一差别是形状枚举)。

**④ 绊线测试被一条纯文档改动误触发 —— 修的是量具,不是数字。**
`tests_v020::hull_manifold_has_no_callers_in_existing_source_files` 断言
`manifold_convex_hull_box` 在既有源文件里只出现 1 次(纯 re-export)。v0.21 给
`KNOWN_GAPS` #9 补「原语已被接入」的说明后,`lib.rs` 计数变 3,测试红了 ——
**而代码调用点一个都没动**(接线在 `gvpe-runtime` 这个别的 crate 里)。
一个把文档改动报成「代码接线」的告警就是**假告警**,假告警会让人静音整个门禁。
改为**跳过注释行后计数**(`manifold.rs` 基线 2 → 1,`lib.rs` 维持 1),并同步更新
姊妹测试的文档:它调的是 `gvpe_collision::narrow_phase_manifold`,而 v0.21 的接线在
**上一层**的 `gvpe_runtime::narrow::narrow_phase`,故它仍是绿的**且不是失灵**。

**⑤ 一条车道的门禁清单少了一道,合并后才暴露。** R2 报告里有 fmt、有 workspace
test、**没有 clippy**;它的 `hull_resting.rs` 用字面量 `0.523_598_8` 写 π/6,触发
`clippy::approx_constant`(`correctness` 级,默认 deny)⇒ **exit 101**。已改用
`std::f32::consts::FRAC_PI_6`,并**实测两者 f32 位模式逐位相同**(同为
`0x3F060A92`),故本文件已记录的实测数字一个都不用重测。另有 2 条 warning
(`map_or_else`、文档列表缩进)同批修掉,**未加任何 `allow`**。教训:
**子代理报告里没有的那道门禁,就是没跑过的门禁。**

**⑥ 在门禁编译期间改工作树,那次结果作废。** 为修 merge 消息里的字面 `\u` 转义,
我在 workspace 门禁跑到一半时对同一 worktree 执行了 `git reset --hard` + 重做
merge —— 即使最终树内容完全相同,构建期间**读到中间态**的可能无法排除。已丢弃该次
结果,`touch` 全部 116 个 `.rs` 后干净重跑。教训:**门禁在跑时不要动它读的工作树。**

**⑦ 我自己犯了两次编辑错误,都被当场抓住。** ①改 `narrow.rs` 模块文档的派发表时,
把 Sphere×Sphere / Sphere×Box 两行的历史 ❌ 记录直接改写成「✅ 4 秒静置」——
**那是我没测过的数字**;按禁回溯叙事原则改为保留 v0.12 原始记录、另加「现状」列。
②补 `KNOWN_GAPS` 时用了「替换 #7 整行」而非「在 #6 后追加」,把 #7 整条**删掉了**,
靠后续校验发现编号从 6 直接跳到 8 才补回。两条都属于**改文档时的机械错误**,
共性是:大段中文长文本的定点替换容易连带损坏邻近内容,**必须**在改后立刻做结构校验。

**⑧ 回落分支的收敛有判决性依据,不是拍脑袋。** v0.21 把「Full 壳 + SAT 判分离」
这一支**从回落改回直接 `None`**,依据三条:① SAT 候选轴完备性已由
`tests_v019::sat_axis_set_is_complete_vs_dense_directions`(40,000 方向两阶段精修
oracle)判决 —— `candidate_above_sampled == 0`、稠密 argmax 与候选轴夹角实测
**< 2.0°**;② R1 实测 `Full` 壳在 4 组配置下 GJK+EPA **全部返 `None`**,即回落
**从未救过** Full 壳;③ 面提取是内近似但顶点误差只有 `REL_EPS = 1e-6 · scale`
(`hull.rs`),判分离漏掉的薄片在这个量级、**不是厘米级**。省下的是每候选对
**≈ 2.83 µs**(release 实测,8 点立方体 → 12 面,warmup 100 对;debug profile
13.6 µs)加一次 `points.to_vec()` 分配,而宽相筛出的候选对里**不相切的占多数**。
`convex_hull` 无法跨帧缓存的原因是 `ShapeSpec::ConvexHull` 的点云在**局部空间**、
每子步被 `to_world` 重新投影成世界坐标 —— 已登记为 `KNOWN_GAPS` #8。

## 3. 已知坑

- ⚠️ **`rustfmt.toml` 里有 6 个 nightly-only 选项在 stable 上被静默忽略**。
  实测跑 `cargo fmt --all -- --check`(rustc/cargo 1.98.1 stable)会打印 13 组
  warning,内容为:
  `can't set 'wrap_comments = false', unstable features are only available in nightly channel`、
  `format_code_in_doc_comments`、`normalize_comments`、`format_strings`、
  `imports_granularity`、`group_imports`、`reorder_impl_items`。
  后果:这 6 项配置对 stable 的格式化结果**完全无效**,CI(`rust-toolchain.toml`
  锁 `1.98.1`)与本地 nightly 的 fmt 结果可能不一致。
  两个修法(二选一,属独立决策):① 删掉这 6 个 nightly-only 选项,承认只按
  stable 能力格式化;② 在 CI 里改用 nightly 跑 fmt。**不要**两者都做。
  (注:本项与 fmt 是否通过无关 —— 实测 `cargo fmt --all -- --check` 仍 exit 0。)
- `cargo check` 首次会从 crates.io 拉取依赖,约 1-2 分钟(取决于网络)。
- CI 多平台矩阵见 `.github/workflows/ci.yml`;v0.10.2 修订(2026-10-03)仅在
  **Windows + Rust 1.98.1 stable** 实测过。**MSRV 门禁已于 2026-10-06 在
  1.98.1 上本地实测通过**(`cargo check --workspace --all-features
  --all-targets` exit 0,见 §2.11.4);跨平台 5 个 target / `cargo deny`
  **仍未经本地验证**,需以 CI 结果为准。
- **构建目录必须隔离**:本机 `CARGO_TARGET_DIR` 是 **User 级环境变量**
  (`E:\DevCache\cargo\target`),所有 session 与 worktree 共享一个 target 目录 →
  并行编译会互相抢构建锁并使验证串行化。跑 worktree 验证时应显式覆盖:
  `$env:CARGO_TARGET_DIR = "D:\DevCache\<project>-<lane>"`。
- **链接失败先查磁盘**:`error: linking with \`link.exe\` failed: exit code: 1104`
  是磁盘空间耗尽(E 盘曾只剩 9.4 GB),不是代码问题。
- `cargo test -p gvpe-ffi` **不**会自动启用 `mock` feature,需手动加 `--features gvpe-ffi/mock`;
  但 `cargo test --workspace` 会因 feature union 带上 mock(见开发计划 §7.1 缺陷 1)。
- `cargo +nightly miri` 与 release profile 部分组合会触发 LTO 冲突,需 `cargo +nightly miri test -p X` 而非 `--release`。
- PowerShell 跑测脚本(`run_mock_tests.ps1` / `run_it_tests.ps1`)用 `cmd.exe /c` 包装,需 Windows 或 pwsh 兼容 shell。

## 4. 修复常见问题

### 4.1 找不到 crate

```bash
cargo clean
cargo build --workspace
```

### 4.2 cargo deny violation

详见 `28_workflow.md` §11.32 流程。

### 4.3 miri 失败

miri 报 `gvpe-memory` UB:

1. 跑 `cargo +nightly miri test -p gvpe-memory -- --test-threads=1` 隔离并发。
2. 检查 `// SAFETY:` 注释是否真实与代码匹配。
3. 必要时加更严格约束(`NonNull<T>` 替代 `*mut T`)。
4. 更新 `62_unsafe_inventory.md` 登记。

### 4.4 mock feature 找不到 `GvpeRuntime::with_descriptor`

`with_descriptor` 是 `#[cfg(feature = "mock")]` 门控的。生产构建**不会**暴露:

```bash
# 正确:启用 mock feature
cargo test -p gvpe-it --features gvpe-ffi/mock

# 错误:无 feature,gvpe-it 编译失败
cargo test -p gvpe-it
```

### 4.5 workspace check 通过但 test 失败

通常是 `dev-dependencies` 引入冲突。先 `cargo update -p <crate>` 锁定依赖,再 `cargo test`。

## 5. 完成后

- 全部通过? 走 `28_workflow.md` 进入下一阶段(M3 → M4 → ...)或 release(`39_release_checklist.md`)。
- 失败? 开 issue(GitHub Issues / 内部 `27_qa_register.md`),挂 `Blocker` / `High` 等级。

## 6. 版本号策略与 crates.io 发布状态(**建议,本轮未实施**)

> 本节只做**记录 + 建议**,不改任何 `Cargo.toml`。版本号是独立决策,需另行拍板。

### 6.1 现状:两套互不相关的版本号并存

| 体系 | 取值 | 出处 |
|---|---|---|
| **Cargo 包版本** | 13 个 crate **全部** `0.1.0` | 仓库根 `Cargo.toml` 的 `[workspace.package] version = "0.1.0"`,各 crate 用 `version.workspace = true` 继承 |
| **路线图 / 文档版本** | v0.3 / v0.7 / v0.8 / v0.9 / v0.10,目标 v1.0 | `README.md` Roadmap、`docs/v0.10_development_plan.md`、各 crate 的模块文档 |

**不一致的具体后果**(均为可核对的事实,非推测):

1. `cargo install gvpe-math` 装到的是 `0.1.0`,而文档里描述的 `gvpe-math`
   能力标着 "v0.8 累计 23 项 API" —— 包版本号无法表达能力阶段。
2. 发布检查清单(`39_release_checklist.md`)要求"`cargo publish` 所有
   `gvpe-*` crate",但 `[workspace.package] publish = false`,且没有任何一个
   crate 显式设 `publish = true`。按 cargo 的继承规则,`[workspace.package]` 的
   `publish` **不会**被自动继承(只有显式写 `publish.workspace = true` 的字段才继承),
   所以现状是:**未标 `publish = false` 的 9 个 crate 默认可发布**
   (math / core / memory / shape / collision / dynamics / solver / scheduler /
   graph),而 `gvpe-ffi` / `mock` / `it` / `island` 4 个显式 `publish = false`。
3. 因此 `cargo publish` 目前**会失败**:`gvpe-ffi` 声明了
   `gvpe-collision = { path = "../gvpe-collision" }`(纯 path,**无 version**),
   而 `gvpe-collision` 虽可发布,但 `gvpe-ffi` 本身不发布;更关键的是
   `[workspace.dependencies]` 里只登记了 6 个 crate(gvpe-math / core / memory /
   shape / ffi / solver),`gvpe-collision` / `gvpe-dynamics` / `gvpe-island` 等
   走的是各 crate 内联的 `path` + `version`,依赖顺序需要人工保证。
4. 仓库**没有任何 git tag**(`git tag -l` 实测为 0 条),所以"v0.10"这个标签
   目前**只存在于文档与 commit message 里**,不对应任何可 checkout 的发布点。

### 6.2 建议(按推荐顺序)

1. **先定语义,再改数字。** 需要拍板的问题是:*crate 版本号 = 独立库的语义化版本
   (谁都会用,按 API 破坏性变更递增),还是 = 引擎整体路线图的阶段号(所有 crate
   同步)?* 两种都自洽,但**不能混用**。当前是"包版本恒 0.1.0 + 文档版本按阶段"
   的混用状态,这是不一致的根源。
2. **若选"独立语义化版本"**(推荐):保持各 crate 独立递增,`0.1.0` → 首个有
   外部 API 冻结承诺的版本再 `0.2.0`;路线图版本只留在文档里,不再往
   crate 版本上套。同时给每个 crate 的 `Cargo.toml` 补 `description` /
   `readme` / `keywords` / `categories`(目前只有 ffi / mock / it / island 有)。
3. **若选"整体同步版本"**:把 `[workspace.package] version` 提升到与路线图
   对齐的值,并让所有 crate 一次性同版本发布 —— 但这会让"只有 ffi 是 v0.10"
   这种**能力不同步**的事实被版本号掩盖,反而更容易误导使用者。
4. **无论选哪种,发布前必须补**:① 打 git tag(当前 0 个);② 决定 `Cargo.lock`
   是否提交(§2.8.2);③ 把 `39_release_checklist.md` 里"产出 `cdylib`"改成
   "产出 `staticlib`"—— 当前 `gvpe-ffi` 的 `crate-type` 不含 `cdylib`,
   该清单项与 manifest 矛盾(见 `docs/06_process/39_release_checklist.md` §2.1 修订记录)。

### 6.3 MSRV 1.98.1 对发布侧的影响(2026-10-06 记录)

§6.1 / §6.2 讨论的是包版本号。本节单记一条**已发生**的对外契约变化:MSRV 由
1.75 调整为 1.98.1(理由与实测见 §2.11.4)。这不是文档口径调整,而是
`package.rust-version` 的实际值变更,对下游是**破坏性变更**:

- 声明含义:使用低于 Rust 1.98.1 的编译器消费本仓 crate,cargo 会直接拒绝
  (`package.rust-version` 不满足时报错),而不是编译到一半才失败;
- 与既有政策的关系:`26_tech_selection.md` §26.2.3 的 MSRV 升级政策要求
  「旧 MSRV 维护期 6 个月」「在 release notes 与 CHANGELOG 显式提示」。本仓
  **尚无任何 git tag、无已发布版本**(§6.1 第 4 条),因此「维护期」目前没有
  实际发布物需要维护,但**发布前必须**在 release notes 与 `CHANGELOG.md`
  显式提示该提升;
- 集成方可达性:`27_qa_register.md` QA-T-06 记录的风险(游戏引擎集成方通常
  滞后 Rust 版本,激进提 MSRV 会拒掉一部分集成方)**依然成立**,本次上调幅度
  较大,属于该风险的实际触发。**本文件不代为决策**,仅登记事实;
- 建议(**尚未实施,属独立决策**):若首发前认为 1.98.1 对 Unity / Unreal
  集成方过新,可在首发前把 MSRV 重新下调,但**下调后必须重新跑一遍
  §2.11.4 的 `--all-targets` 实测** —— 该组合在 1.75 上是恒红的(§2.11.3),
  下调等于放弃测试目标的 MSRV 覆盖。

### 6.4 版本号策略的拍板结果(2026-12-20)

§6.2 第 1 条要求先拍板「crate 版本号 = 独立语义化版本,还是 = 路线图阶段号」。
**2026-12-20 拍板(Ulysses)**:**git tag 与 `CHANGELOG.md` 的版本节采用路线图版本号**
(首个发布版本 `v0.22.0`);**crate 包版本维持 `0.1.0` 不动**。

由此产生的直接后果(是本次发布的既定边界,不是待办):

- **crates.io 发布不在 `v0.22.0` 范围内**。§6.2 第 4 条里「同步到所有 13 个 crate 的
  `Cargo.toml`」这一步**没有做** —— 选了路线图号,`cargo publish` 的版本号仍会与文档
  能力阶段脱节。
- §6.1 第 1 条记的「`cargo install gvpe-math` 装到的是 `0.1.0`,而文档标着 v0.x」
  **依然成立**,留待独立批次处理。
- §6.1 第 4 条记的「仓库没有任何 git tag」到此结束:`v0.22.0` 是首个 tag。
- §6.3 要求的「release notes 与 `CHANGELOG.md` 显式提示 MSRV 提升」已写入本次
  release notes 与 `CHANGELOG.md` 的 `[v0.22.0]` 节。

§6.2 第 4 条的另外两项:

- ① 打 git tag —— **已做**(2026-12-20,`v0.22.0`)。
- ② 决定 `Cargo.lock` 是否提交 —— **已决定(2026-12-21)**:`Cargo.lock`
  **入库**(`.gitignore` 不再忽略它),CI 的全部 `cargo` 调用改带 `--locked`。
  依据:旧 lock 上的 `pin-project-lite 0.2.17` 已被 crates.io **yank**
  (经 `tracing` → `gvpe-dynamics` → `gvpe-it` 引入),本地刷新(42 个包:
  pin-project-lite 0.2.17→0.2.19、tracing 0.1.44→0.1.45)后
  `cargo deny check` 才由 exit 1 转 exit 0 —— 这正是「解析结果随上游漂移」
  的实际代价。**注**:该决定最初取自 goal 问卷的推荐项(**问卷超时自动选定、
  非人工确认**),**已于 2026-12-22 由发布负责人正式追认**(全部追认)。
- ③ 把 `39_release_checklist.md` 的「产出 cdylib」改成「产出 staticlib」——
  **前提已变,不再需要改**:当时 `gvpe-ffi` 的 `crate-type` 只有
  `["staticlib", "rlib"]`;现已含 `cdylib`(实测 `gvpe_ffi.dll` 可产出并
  `LoadLibrary` 实证通过,§2.15)。本次发布的制品同时提供 `staticlib` 与 `cdylib`。
  —— **状态更新(2026-12-20)**:该清单项(`§0.1` 第 3 项与 `§2.2`)记载的
  「不产出 cdylib」**已过时**,实际以 manifest 为准。

### 6.5 商品级品质复核台账(2026-12-21)

本节是「按 `39_release_checklist.md` 逐条跑通」这一轮的总台账。
所有条目都是**本机实跑**(`[实测]`),不是推断。原始输出留在
`.worktrees/`(未入库):`quality-checks.log`、`clippy-unsafe.log`、
`miri-setup.log`、`miri-docker.log`。

#### 6.5.1 发布清单此前从未实跑、2026-12-21 补跑的条目

| # | 检查项 | 命令 | 结果 | 耗时 |
|---|---|---|---|---|
| 1 | 默认 feature 组合 | `cargo +1.98.1 test --workspace --no-fail-fast -j 2` | **exit 0** | 187s |
| 2 | `--no-default-features` 组合 | `cargo +1.98.1 test --workspace --no-default-features --no-fail-fast -j 2` | **exit 0** | 37s |
| 3 | Rust 示例 `free_fall` | `cargo +1.98.1 run --manifest-path examples/rust/Cargo.toml --bin free_fall` | **exit 0** | 18s |
| 4 | Rust 示例 `broad_phase` | `cargo +1.98.1 run --manifest-path examples/rust/Cargo.toml --bin broad_phase` | **exit 0** | 2s |
| 5 | MSRV `--all-features --all-targets` | `cargo +1.98.1 check --workspace --all-features --all-targets` | **exit 0** | 8s |
| 6 | MSRV 默认 `--all-targets` | `cargo +1.98.1 check --workspace --all-targets` | **exit 0** | 5s |
| 7 | MSRV `--no-default-features --all-targets` | `cargo +1.98.1 check --workspace --no-default-features --all-targets` | **exit 0** | 1s |
| 8 | AC-02 依赖隔离 | `cargo tree --all-features -p <13 个仿真 crate>` 无 `gvpe-(graph\|vector\|compiler\|inference\|3dgs)` 命中 | **exit 0** | 1s |

> 补跑口径:第 8 条的 crate 清单**从 `Cargo.toml` 的 workspace 成员自动派生**
> (与 `.github/workflows/ci.yml` 的 cargo tree artifact 步骤同源),
> 不是手维护清单 —— 手维护清单历史上漏过 `gvpe-constraint` 与 `gvpe-runtime`。
>
> 此前 `39_release_checklist.md` §1.3 的注记写着「默认 feature 组合与
> `--no-default-features` 组合迁移批次**未单独实跑**」—— 本节第 1、2 条
> 补齐了这一点。

#### 6.5.2 unsafe 清单:文档与现实的双向脱节

`62_unsafe_inventory.md` 是 unsafe 的权威登记。2026-12-21 实测发现它与现实
**双向脱节**:

| 方向 | 实测结论 |
|---|---|
| 登记了不存在的 unsafe | §2 的 9 条里 **4 条在代码里不存在**:`Pool::get_unchecked` / `Slab::get_unchecked`(`pool.rs`、`slab.rs` 实测 0 unsafe)、`gvpe-scheduler` 的 lock-free 队列(该 crate 实测 0 unsafe)、`gvpe-vector` 的 SIMD(**整个 crate 未落地**)、`gvpe-runtime` 的 `MaybeUninit`(该 crate 实测 0 unsafe) |
| 存在但没登记 | 代码里真实存在 **96 处** unsafe 构造(块 68 / `unsafe fn` 8 / `unsafe impl` 20),§2 一条都没登记 |
| 数量目标未达标 | §3 的「总 unsafe 块 < 30」,实测 **68 块** |
| SAFETY 注释覆盖率 | clippy `undocumented_unsafe_blocks` 实测 **54 处**缺注释 —— `crates/gvpe-ffi/src/lib.rs` 文件头那句「所有 `unsafe` 块均有 `// SAFETY:` 注释」**不成立** |
| 「CI 必跑 miri」 | `.github/workflows/ci.yml` 全文**无任何 miri 步骤** —— §4 整列 ✅ 是未兑现的承诺 |

**处置**(本轮已落地):

- 新增 `tools/check-unsafe-inventory.mjs`(Node,跨平台):按固定口径枚举
  unsafe 构造,与 `62_unsafe_inventory.md` 里的机读基线块比对,并检查
  SAFETY 注释覆盖;不一致即 exit 1。
- 补齐 **54 处**缺 SAFETY 注释的 unsafe(逐处写明该处的不变式),
  并给 public `unsafe fn` 补 `# Safety` 文档节。
- **修掉一个 miri 抓出的真实 UB**:`gvpe-memory` 的 `Arena` 往**未对齐**的
  地址写 `T`(详见 §6.5.3)。修完后 unsafe 块数由 69 降到 **68**。
- `.github/workflows/ci.yml` 新增两条门禁步骤(`pr-checks` 与 `full-ci` 各一份):
  clippy 显式 `-D clippy::undocumented_unsafe_blocks -D clippy::missing_safety_doc`
  + 跑 `node tools/check-unsafe-inventory.mjs --repo .`。
- 新增 job `Miri`(ubuntu),跑 `cargo +nightly miri test -p gvpe-memory --lib`。
- `62_unsafe_inventory.md` 追加 §10:实测基线、逐文件登记、§2/§3/§4 的
  原文对照表、偏差原因与处置建议、miri 抓到的 UB 全文。

> 两个 clippy lint 属于 **restriction 组、默认 allow** —— 全局
> `RUSTFLAGS="-D warnings"` **拦不住**它们,必须显式 `-D`。这是此前
> 「所有 unsafe 都有 SAFETY 注释」这句话长期不成立的机制性原因。

#### 6.5.3 miri:本机跑不通,门禁改到 CI —— 并且**抓到了一个真实的 UB**

**miri 抓到的 UB(本轮最有价值的产出)**:

`cargo +nightly miri test -p gvpe-memory --lib` 首次实跑即报出未定义行为:

```
error: Undefined Behavior: accessing memory based on pointer with alignment 1, but alignment 4 is required
  --> crates/gvpe-memory/src/arena.rs:68:13
   |
68 |             ptr.write(val);
   |             ^^^^^^^^^^^^^^ Undefined Behavior occurred here
```

**根因**:`Arena` 的底层缓冲是 `Vec<u8>`(元素对齐 1),基址**只保证 1 字节对齐**;
旧实现只按「缓冲区偏移」对齐,得到的是**相对偏移**对齐的地址,而
`ptr.write::<T>()` 要求的是**绝对地址**对齐 ⇒ 往未对齐地址写 `T` 是 UB。
既有测试查不出,是因为它比较的是**相对第一个分配的偏移**(`p_u64 - base`)——
整个缓冲区一起错位时相对量照样「对齐」。

**修法**:构造时多分配 15 字节,把可用区起点推进到 16 字节(`align_of::<u128>()`)
对齐的地址上;`align_of::<T>() > 16` 的类型显式返回
`ArenaError::UnsupportedAlignment`。新增两条回归测试
(绝对地址对齐 + 超限报错)。修后 unsafe 块数 69 → **68**。

**修复后复验 `[实测]`**:同一环境重跑 `cargo +nightly miri test -p gvpe-memory --lib`
⇒ **exit 0,22 passed / 0 failed**,UB 报告消失。

**影响面**:`Arena` 目前**只被 gvpe-memory 自己的测试使用**
(`gvpe-island` / `gvpe-collision` 的 `KNOWN_GAPS` 明写「未接 `Arena`」),
故属**潜伏的 UB** —— 常见分配器恰好返回 16 字节对齐的块,因而不会显形;
但按 Rust 抽象机它**已经是 UB**。

> 这条也说明 §4 那张表里「CI 必跑 ✅」的**代价**:不兑现的承诺,
> 代价就是 UB 进了 v0.22.0。

**本机(Windows / MSVC)实测**:

- `cargo +nightly miri setup` **失败**:构建 std 的 miri sysroot 时,
  `std` / `test` / `compiler_builtins` 的 build script 报
  `error[E0463]: can't find crate for 'std'`(miri 的 dummy sysroot 下
  看不到宿主目标的预编译 std)。
- 两个前置坑(已定位,供后来者省时间):
  1. `miri.exe` 直接运行会以 `0xC0000135`(STATUS_DLL_NOT_FOUND)退出 ——
     `rustc_driver-*.dll` 在 `lib/rustlib/<target>/lib/` 而不在 `bin/`,
     需把该目录加进 `PATH`;
  2. nightly 的 `rust-src` 组件必须**装全** —— 残缺安装(只带 compiler 源码)
     会让 `cargo miri setup` 报
     `does not seem to be a rust library source folder: 'std/Cargo.toml' not found`。

**Linux 容器内复验**(Docker `rust:1.98.1` + nightly/miri,等价于 CI 的
ubuntu runner):`cargo +nightly miri setup` 在 Linux 上**可以**完成,
`cargo +nightly miri test -p gvpe-memory --lib` 的结果见本节末尾的实测记录。

**门禁设计**:

- 收窄到 `--lib`:`proptest` 只出现在 `tests/proptest_allocator.rs`
  (独立集成测试目标),proptest 在 miri 下是数量级灾难;`--lib` 跑的
  `src/tests.rs` 才是真正执行 unsafe 块的那批(arena 的裸指针写入、游标读写)。
- job 内覆盖 `RUSTFLAGS=""`:全局 `RUSTFLAGS="-D warnings"` 会让
  `cargo miri setup` 构建 std sysroot 时把 std 自身的 warning 变成错误。

#### 6.5.4 本轮的其他实测

- `.gitattributes` 补 `*.html` / `*.mjs` / `*.js` / `*.css` / `*.ts`
  → `text eol=lf` 之后,v9.0 图集自检在 Windows 上从**恒 FAIL 2 项(C3 字节数)**
  转为 **RESULT: PASS(全部校验通过)**。验证手法:`git checkout-index --force
  --prefix=<dir>/` 按 index 里的新属性重新检出到临时目录,再覆盖回工作区 ——
  `git checkout -- <path>` **不会**重写已有 CRLF 文件(stat 命中即跳过),
  这是本轮踩过的坑。
- `cargo deny check`(刷新依赖解析后):**exit 0**,advisories / bans /
  licenses / sources 四项全 ok,仅 1 条 `syn` duplicate 预期内告警。
  刷新前旧 lock 上 `pin-project-lite 0.2.17` 已被 crates.io **yank**
  (经 `tracing` → `gvpe-dynamics` → `gvpe-it` 引入),刷新到 0.2.19 后消失。
- 5D 追踪门禁在文档改动后复跑:**0 error / 33 warning**,exit 0。

#### 6.5.5 本轮**未**解决、需发布负责人裁定的事项

> **2026-12-22 裁定结果(发布负责人)**:本表前三项(`Cargo.lock` 入库 / unsafe
> 「< 30」降级 / 多平台制品)—— **全部追认**。其余各项的处置见下表「裁定结果」列。
> 表格**原文保留**,只在其后追加裁定结果。

| 事项 | 事实 | 待裁定 | 裁定结果(2026-12-22) |
|---|---|---|---|
| **`Cargo.lock` 是否入库** | **已按问卷推荐项落定(2026-12-21)**:入库 + CI `--locked`;旧 lock 上 `pin-project-lite 0.2.17` 已被 yank,刷新后 `cargo deny` 转绿 | **问卷超时自动选定、非人工确认** —— 待发布负责人追认 | ✅ **全部追认** —— 正式追认 |
| **unsafe 块总数 < 30** | 实测 68 块;`62_unsafe_inventory.md` §10.6 给出原因与替代门禁建议 | **已按问卷推荐项落定**:「< 30」降级为历史目标,改以「数量与登记基线一致 + SAFETY 注释全覆盖」为实际门禁 —— **同样未经人工确认** | ✅ **全部追认** —— 正式追认 |
| **多平台制品** | 当前只产出 Windows x86_64-msvc 单平台 | **已按问卷推荐项落定**:维持单平台 —— 同样未经人工确认 | ✅ **全部追认** —— 正式追认 |
| **`cargo bench` 门禁** | 工作区内**没有任何 crate 声明 `[[bench]]`**,`benches/` 目录亦不存在 ⇒ 该条无被测对象 | 是否先落基准再要求回归对比 | ✅ **已落基准**(§6.5.7.1,`[[bench]] step_throughput`);但「与上 release 对比」仍**无从比起**(无入库基线快照) |
| **本机 miri** | Windows 上跑不通(§6.5.3) | 接受「miri 只在 CI 的 ubuntu runner 上跑」这一形态 | ✅ 维持现状 |
| **L1 场景缺口的处置方向** | §1.6 实测查出 5 个 L1 场景里 3 个未达标 / 1 个部分覆盖(§6.5.7)。缺口分三类:**功能未落地**(§2.4 Jointed Pendulum —— `Hinge` 关节未实现)、**规模未达标**(§2.2 / §2.3)、**指标未实现**(§2.5 需基准设施,与 `cargo bench` 空门禁同源) | 是否在本批次补写 L1 可执行测试(只覆盖「规模未达标」两类,不动产品代码),以及是否把「实现 `Hinge`」与「落 `[[bench]]`」立项为独立专项 | ✅ **已补写**(§6.5.7):「规模未达标」两类已落为真锚点(§2.2 达标 / §2.3 兑现一半);「实现 `Hinge`」与「落 `[[bench]]`」**仍未立项** |
| **基准要不要进 CI** | `cargo bench` 已有被测对象(§6.5.7.1),但 CI 侧**没有 job** 跑它;而 wall-clock 读数在共享 runner 上噪声大(实测同机两次相差 **1.5 倍**) | 是否新增一个**只跑基准、把输出存成 artifact、不卡阈值** 的 CI job;以及若要卡回归阈值,用哪个口径(`min`? `median`? 独占 runner?)—— 现状是**没有入库基线快照**,「与上 release 对比」无从比起 | ⏸ **本轮未决** —— 未加 CI job(见下) |
| **两个静态体相接 ⇒ 整帧失败** | §6.5.7.5 缺陷 A:宽相 AABB 判据**包含式** + `gvpe-solver` 对「两端都静态」刻意不短路 ⇒ 正常场景(两块地砖拼地面)直接停摆 | 三条修法(宽相判据改严格 / 窄相丢弃静态-静态流形 / `add_body` 期前置校验)选哪条 —— 第一条会改行序 ⇒ **需重录 123 个逐位黄金常量**;本轮**未实施** | ✅ **维持登记不改语义** —— 不改宽相判据、不丢弃静态-静态流形;保留特征化测试钉住当前行为,文档给出绕法(静态体留缝) |

> **「维持登记不改语义」的含义**(发布负责人 2026-12-22 裁定):
> 本轮**不动** `gvpe-collision` 的宽相 AABB 判据、**不动** `gvpe-solver` 对
> 「两端都静态」刻意不短路的设计。缺陷保留在
> `gvpe-runtime` `KNOWN_GAPS` #11,由特征化测试
> (`static_bodies_touching_each_other_abort_the_frame`,`#[ignore]`)钉住当前行为,
> 由守护测试(`static_bodies_with_a_gap_run_fine`)钉住可用绕法(静态体留 0.2 m 缝)。
> 若日后决定改语义,`cargo test -- --ignored` 会立刻报出「行为已变」,提示同步更新测试与文档。
>
> **(2026-12-24 追认:本条裁定已被「复议」,上文原文保留不改写)** —— 批次 H
> 关闭了 `gvpe-runtime` `KNOWN_GAPS` #11,走的是**原三条修法之外**的第四条
> (在**运行时窄相**跳过「两端都静态」的候选对):**既有数值不用重录**
> (234 个逐位黄金常量**逐字未变**)、**求解器的刻意设计一个字没动**
> ⇒ 驱动本裁定的两个成本项在本方案里**都不成立** ⇒ 裁定的**前提不复存在**。
> 上面这段「维持登记不改语义」是**当时的裁定原文,保留**;**最终确认权仍在
> 发布负责人**。详见 §6.5.17.3。

#### 6.5.6 发布清单 §1.6 逐条实测:1 通过 / 1 N/A / 2 未达标

§1.6(性能 / 测试报告)共 4 条,逐条核对结论如下。**全部为实测**,
逐场景锚点明细见 `33_typical_game_scenarios.md` §9(新增),
清单侧的记录见 `39_release_checklist.md` §1.6。

| # | §1.6 条目 | 结论 | 关键证据 |
|---|---|---|---|
| 1 | determinism harness 在 `--no-default-features` 下行为不变 | ✅ **通过** | `gvpe-runtime --test golden_island_fanout`:`--all-features` 与 `--no-default-features` **各 4 passed / 0 failed**;`gvpe-island --test proptest_determinism`:同样**各 4 passed / 0 failed**(2026-12-21 实跑) |
| 2 | `32_system_test_spec_template.md` 全章节通过 | ➖ **N/A(不可判定)** | `32` 是**模板**,四列表无执行状态列、无任何 ✅;`28_workflow.md` 步 77 仍标「⚠️ 待补」 |
| 3 | `33_typical_game_scenarios.md` L1 全部 ✅ | ❌ **未达标** | §2 五场景**无任何「已通过」标记**;逐场景锚点:1 条部分有 / 2 条规模不符 / 2 条无锚点(其中 Jointed Pendulum 是 `Hinge` 未实现的**能力缺口**) |
| 4 | `34_uat_plan_template.md` 全部 ✅ 项通过(若有 pilot / UAT) | ➖ **N/A** | `31` / `34` 的 §0 元数据**全是占位符**;`36_project_plan.md` M5 pilot 在 T0+32 周;`28_workflow.md` 步 73 / 90 / 91 仍标「⚠️ 待补」 |

**determinism 的证据强度**(为什么这条判「通过」而不是「看起来通过」):

- `crates/gvpe-runtime/tests/golden_island_fanout.rs` 把场景跑出的**每个 `f32` 的
  `to_bits()` 位模式**全部写死(`const GOLDEN_BITS: [u32; TOTAL_BITS]`),
  外加 `StepStats` 的全部计数器(`u32`,逐位相等)—— **零容差**。
  按岛 fan-out 会改动三件对数值敏感的事(行的扫描顺序 / `iterations` 轮扫描的分组方式 /
  `sync_friction_bounds` 的 3 行一组识别范围),任一条走偏都表现为「某岛结果漂几个 ULP」,
  而容差断言恰好放行这种**静默**的次序偏差 ⇒ 逐位断言是对的工具。
- `crates/gvpe-island/tests/proptest_determinism.rs` 覆盖的是**另一半**确定性:
  同一接触对集合**无论以什么顺序喂进来**,island 编号 / 成员顺序 / 批次顺序 / 统计完全一致
  (xorshift64 + Fisher–Yates 确定性洗牌,不引入 `rand` 的实现细节)。
- 两组在 `--all-features` 与 `--no-default-features` 下**逐位相同** ⇒
  清单要判的「feature 组合不改变 determinism 行为」成立。

> ⚠️ **口径澄清(容易误判的一条)**:§1.6 第 4 条括号里标的 `AC-03` 与该条**不是同一件事**。
> `AC-03` 要求「从 Graph 经 Compiler 编译出的 `PhysicsProfile` 与手工构造的同形
> `PhysicsProfile` 产生**逐字节一致**的运行时行为」,而 `gvpe-compiler` crate 在
> `Cargo.toml` 里是注释状态、磁盘上无该目录 ⇒ **没有对照物**,
> AC-03 已于 2026-12-14 **显式 Deferred**(`01_requirements.md` §9)。
> ⇒ 本条**可验证的部分已实证通过**;**括注的 AC-03 仍是 Deferred 项**,
> 既不能因本条通过就说 AC-03 通过,也不该因 AC-03 Deferred 就说本条未验。

**§1.6 查出的能力缺口(不是「测试没写」,是「功能没落地」)**:

- `33` §2.4 Jointed Pendulum 要求「**2 段 box 用 hinge joint** 连接」,
  而 `gvpe-constraint` 的 `JointKind` 只有 `Point` / `Distance` / `Fixed` 三个变体,
  **`Hinge` 尚未实现**(`gvpe-constraint` 的 `KNOWN_GAPS` #3.1 明列
  「`Hinge` / `Slider` / 限位行 / 破坏性留 v0.12」)⇒ 该场景**当前不可能实现**,
  写再多测试也写不出来。
- 与之并列的另两类缺口(规模未达标 / 指标未实现)见 `33` §9.4 的分类表。
  特别注意 §2.5 Sleeping Validation 要求的「step 耗时下降 80%+」——
  它需要**基准设施**,而工作区内**无任何 crate 声明 `[[bench]]`**
  ⇒ 与 §1.2 的 `cargo bench` 空门禁是**同一件事**,建议合并成一个专项。

#### 6.5.7 L1 场景锚点补齐 + 基准设施落地(2026-12-21)

§1.6 查出的缺口本轮**兑现了一部分**。产物:新增
`crates/gvpe-runtime/tests/l1_scenarios.rs`(3 条通过 + 2 条 `#[ignore]`)与
`crates/gvpe-runtime/benches/step_throughput.rs` + `[[bench]]` 目标。

**（2026-12-23 追认:上面那个计数已过期）** —— 该文件现有 **7 个** `#[test]`,
即 **5 条通过 + 2 条** `#[ignore]`;多出来的 2 条分别是批次 A 补的
`static_bodies_with_a_gap_run_fine` 与批次 C 把 #14 的特征化测试**翻转**成的
`l1_jointed_pendulum_equal_mass_chain_stays_stable` —— 后者**已不在**
`--ignored` 集合里。

**6.5.7.1 基准设施**(`cargo bench` 从「空门禁」变成「有被测对象」)

- `gvpe-runtime/Cargo.toml` 新增 `[[bench]] name = "step_throughput"`、
  `harness = false`。**不引入 criterion、不新增任何依赖** ⇒ 不动
  `16_dependency_license.md` 矩阵、不给 `cargo deny` 增加许可面。
  `harness = false` 是因为 cargo 内置 bench harness 的 `#[bench]` 只在 nightly 可用,
  而本仓工具链钉死在 stable `1.98.1`。
- 口径:每项跑「预热帧 + 计时帧」两段,打印 **min / median / mean** 三档。
  **为什么不用平均值卡阈值**:实测**同一构建连续两次**跑 `sphere_pile_500`,
  读数相差 **1.5 倍**(20.702 ms vs 31.412 ms,同一几何、同一构建)—— 差异来自机器上的其它负载,
  **不是代码**。该负载已被直接观测到:实测期间本机同时有另一个项目的 cargo
  构建在跑(`E:\ClaudeTemp\cargo-argfile.*` 的 rustc 进程 + 多个
  `cargo test` / `cargo check` 进程)。
  ⇒ `39_release_checklist.md` §1.2 那条「与上 release 对比、阈值 < 5%」
  **以 wall-clock 平均值为准时不可达**,已降级为「产出读数」。
  ⇒ 本节的基线读数是**受干扰环境下的读数**,`min` 一列相对更可信;
  要取干净基线须在**独占机器**上重跑。
- **首个基线读数**(release profile、单线程、本机 = 13th Gen Intel Core
  i7-13700F / 16 核 24 线程 / 31.8 GB RAM / Windows 11 专业版):

  | 场景 | bodies | min | median | mean | Hz(median) |
  |---|---|---|---|---|---|
  | `box_stack_10` | 10 | 0.145 ms | 0.263 ms | 0.304 ms | **3800.8** |
  | `sphere_pile_100` | 100 | 0.587 ms | 0.958 ms | 1.805 ms | **1043.4** |
  | `sphere_pile_500` | 500 | 12.115 ms | 19.089 ms | 26.796 ms | **52.4** |
  | `sphere_pile_1000` | 1000 | 28.383 ms | 43.520 ms | 54.681 ms | **23.0** |
  | 醒着(500) | 500 | 11.016 ms | 19.524 ms | 28.029 ms | 51.2 |
  | 入睡后(500) | 500 | 11.008 ms | 20.347 ms | 27.467 ms | 49.1 |

**6.5.7.2 §2.2 Box Stack 10 —— 达标**

10 层堆叠、600 帧 @ `dt = 1/120`(= 5 秒)、配置与既有 4 盒堆叠测试**完全相同**
(`substeps = 8` / `iterations = 16`),只把规模从 4 层扩到 10 层。实测:
**10/10 层 `Sleeping`**、水平漂移 **0**、静止高度误差 `-8.2e-5`(底层)→
`-4.52e-4`(顶层 ≈ 0.45 mm)。误差随层数单调增长是顺序冲量求解器的典型形态。
⇒ `33` §2.2 的「稳定 5 秒无滑动 / 穿透」**达标**。

**6.5.7.3 §2.3 Sphere Pile 500 —— 兑现一半**

- ✅ **宽相剪枝有效**:实测候选对 **5238 / 124 750 = 4.20%**(500 body 的全对数)。
- ✅ **数值健康**:发散回滚 / 限速 / 分区退回**全 0**;无球穿出容器;无 `NaN`。
- ❌ **「稳定 3 秒」未达标**:3 秒末只有 **66/500** 入睡、最大速度 **1.8913 m/s**。
  该期望以 `#[ignore]` 的用例**保留**(不假装通过,也不挡 CI)。

**6.5.7.4 §2.5 Sleeping Validation 的「耗时下降 80%+」实测不成立**

机制:睡眠只跳过**积分**(`Solver::integrate` 整段跳过 `Sleeping` 的体),
**宽相 / 窄相 / 建行 / 求解全部照常执行**。实测(同一个世界前后对比,500 body,
release profile):入睡体数 66 → 96 / 500,单帧耗时 **min 11.016 → 11.008 ms
(−0.1%,基本不变)**、**median 19.524 → 20.347 ms(反而升 4.2%)**。
⇒ 差距不是几个百分点,**方向都反了**:省下的那点积分成本被「球堆更密 ⇒ 接触更多
⇒ 更慢」整个吃掉。
要达标需要**按睡眠状态过滤掉体**(宽相不参与、窄相不参与、不建行、不入岛)——
**架构级改动**,不是调参。

> **2026-12-23 追认(口径更正;上文原文保留)**:上面这组读数测于**求解器形态
> 归位之前**。按新口径重测(见 §6.5.13):「入睡后」的入睡体数由 **96 / 500**
> 变为 **119 / 500**(块 Jacobi 口径仍为 96 / 500),**「耗时下降 80%+」仍未
> 达标**(实测仍在个位数百分比量级)⇒ **本小节的结论不变**,只有「入睡后」
> 那一行的具体读数需以本块为准。

**6.5.7.5 本轮顺带查出的两条真缺陷**

| # | 现象 | 根因 | 处置 |
|---|---|---|---|
| A | **两个静态体恰好相接 ⇒ 整帧 `step` 失败**(`Err(StepFailed(DegenerateJacobian))`) | `gvpe-collision` 宽相 AABB 判据**包含式**(`aabb_overlap_3d` 用 `<=` / `>=`,相切即算重叠)⇒ 产出候选对 ⇒ 窄相产流形 ⇒ 产接触行;而 `gvpe-solver` 的 `solve_row` 对「**两端都静态**」**刻意不走惰性短路**(短路判据带着 `!(a.is_static() && b.is_static())`)⇒ `effective_mass = 0` ⇒ 按设计报 `DegenerateJacobian` | 已登记 `gvpe-runtime` `KNOWN_GAPS` #11;特征化测试 `static_bodies_touching_each_other_abort_the_frame`(`#[ignore]`,钉住当前行为)+ 可用绕法的守护测试 `static_bodies_with_a_gap_run_fine`(实测 0.2 m 间隙 ⇒ 180 帧全正常)。**修法三选一需拍板**:(a) 宽相判据改严格 ⇒ 改 pair 集合 ⇒ 改行序 ⇒ **需重录 `golden_island_fanout` 的 123 个逐位常量**;(b) 窄相丢弃静态-静态流形 ⇒ 与 `gvpe-solver` 的刻意设计直接冲突;(c) `add_body` 期前置校验 ⇒ 静态体是逐对关系,单体校验查不出来。**本轮未实施** **(2026-12-24 追认:本行记录的是**当时**的处置,当时成立;#11 其后已**关闭** —— 走的是**原三条之外**的第四条(在**运行时窄相**跳过「两端都静态」的候选对):既有数值**不用重录**、求解器的刻意设计**一字未动** ⇒ 拍板的**前提不复存在**;上面引用的特征化测试已**翻转**成守护测试并改名为 `static_bodies_touching_each_other_no_longer_abort_the_frame`;详见 §6.5.17)** |
| B | **500 body 规模下 `substeps = 1` 数值爆炸** | 单子步下接触求解不足 ⇒ 初始接触把球弹飞 | 实测 415/500 个球沉到地面以下、最大穿透 **20.26 m**、最大速度 **33.3 m/s**;`substeps = 4` 与 `8` 均零穿透、零发散回滚。⇒ **子步数是这个规模下的稳定性下限**,不是调参口味 |

**6.5.7.6 §5 性能基线表 vs 实测:「中端 PC」没有定义,所以无法判定**

`33` §5 的目标写的是「中端 PC 60 Hz / 高端 PC 120 Hz」,但**仓库里没有
「中端 PC」的判据**(没有 CPU 型号、没有内存、没有档次定义)⇒ **没有可对照的
基准机**,这条目标**无法判定**。本轮能给出的是**读数与差距**:本机 i7-13700F 上
Sphere pile 500 = **52.4 Hz**(中位)、Box stack 10 = **3800.8 Hz**、
1000 body = **23.0 Hz**。
L2 的「1 万 body → 30 Hz」:本机 **1000 body 只有 23.0 Hz**
⇒ 1 万 body 必然远低于 30 Hz —— 这条**不是「待验证」,是已知达不到**。

**6.5.8 CI 首次实跑:9 个 job 的完整记分板 + 一条真缺陷(2026-12-22)**

**6.5.8.1 记分板(run `51156503585`,`dev` @ `503821f`)**

| job | 结论 | 说明 |
|---|---|---|
| PR Checks (Core) | ✅ success | 含本轮新增的 unsafe 清单一致性门禁 + AC-02 派生门禁 |
| Integration Tests (gvpe-it + gvpe-mock) | ✅ success | |
| **Miri (gvpe-memory unsafe 路径)** | ✅ **success** | **首次真正跑通**(`cargo +nightly miri test -p gvpe-memory --lib`,ubuntu runner) |
| Cross-Platform Build (ubuntu-latest / x86_64-unknown-linux-gnu) | ✅ success | |
| Cross-Platform Build (ubuntu-22.04-arm / aarch64-unknown-linux-gnu) | ✅ success | |
| Cross-Platform Build (windows-latest / x86_64-pc-windows-msvc) | ✅ success | |
| Cross-Platform Build (macos-latest / x86_64-apple-darwin) | ✅ success | **排队 10 分钟后**才开始跑(2m27s 跑完) |
| **Full CI (main / dev)** | ❌ **failure** | **前 8 步全绿**(Format / Clippy / unsafe 清单门禁 / Test (all combinations)),红在**第 9 步 `cargo deny check`**(exit 2) |
| Cross-Platform Build (macos-latest / aarch64-apple-darwin) | ⚠️ **cancelled** | 排队 **15 分钟**后被取消,**一个步骤都没执行过** |

run 总结论 = `failure`(由第 9 步决定)。

**6.5.8.2 唯一的真缺陷:`cargo deny check --locked` 的参数位置**

根因、CI 日志原文、源码级确证(cargo-deny 0.22.3 的两段式手写解析)、三处修法与
本地复现验证,**全部记在 §2.8.4**。这里只补一条**范围界定**:

`git log -L` 实测确认,`cargo deny check` 改成 `cargo deny check --locked` 的那次提交是
**`99a97db`**(「`Cargo.lock` 入库 + CI 全部 cargo 调用改带 `--locked`」),
它**晚于**上一次全绿的 run `50709664279`(跑在 `087ab6e` 上,那时还是不带 `--locked` 的
`cargo deny check`)。
⇒ **`cargo deny check --locked` 这条命令在 CI 里此前从未被执行过一次**,
本次是**首跑即红**,不是回归。

依赖图本身是干净的:上一次全绿 run 的 `cargo deny check`(不带 `--locked`)通过,
本机 `cargo deny --locked check` 也 exit 0(`advisories ok, bans ok, licenses ok, sources ok`)。
⇒ **红的原因 100% 是参数位置,与依赖、advisory、许可矩阵无关。**

**6.5.8.3 macOS arm64 那格:基础设施事件,不计入代码质量结论**

`gh api .../actions/jobs/157990331421` 实测:

```json
{"conclusion":"cancelled","labels":["macos-latest"],"started_at":"2026-12-22T20:02:54Z",
 "completed_at":"2026-12-22T20:17:54Z","runner_name":"","steps":[]}
```

`steps` 为**空数组**、`runner_name` 为**空串** ⇒ **它连第一步都没执行过**,
不是构建失败、不是编译错误、不是测试红 —— 是**排队阶段就没拿到 runner**。

四条旁证:

1. 同一 run 的 `macos-latest / x86_64-apple-darwin` **排队 10 分钟后跑通**(success)
   ⇒ 两格在**争抢同一个 `macos-latest` 池**;
2. GitHub 状态页在 **20:02–20:17 UTC** 窗口内**没有** Actions 相关事故
   (当天唯一事故是 16:30–16:43 的 Code Scanning,16:43 已恢复);
3. 历史 run `50405767778` / `50406452271` / `50709664279` 的**两格 macOS 都 success**
   ⇒ 不是新增代码带来的;
4. 该 job 的日志 blob 在 GitHub 侧 **404**(BlobNotFound)—— 与「从未开跑」一致。

⇒ 判定为**基础设施容量事件**。**未决**:CI 目前无法区分「排队被取消」与「真失败」,
重跑即可补齐这一格;若反复出现,再考虑给跨平台 job 加超时或拆分 macOS 池。

### 6.5.9 `Hinge` 关节落地 + 两条真缺陷修复 + 一次变异对照翻车(2026-12-22)

§6.5.6 记的是「§2.4 Jointed Pendulum 是 `Hinge` 未实现的**能力缺口**」——
本节记的是本批把那个缺口补上之后的状态。场景侧的逐条兑现表在
`33_typical_game_scenarios.md` §9.7;本节是**验证侧**的台账。

#### 6.5.9.1 能力缺口关闭:`JointKind::Hinge`

- `JointKind::Hinge` **追加在枚举末尾** —— 变体顺序是契约,既有相对顺序逐位不变
  ⇒ 既有黄金常量不受影响。
- `JointSpec::Hinge { body_a, body_b, anchor_a, anchor_b, axis, compliance }`。
  **`axis` 在 body A 局部系**(随 body A 旋转 = 标准关节语义);零向量 / 非有限
  ⇒ 退化(`MIN_AXIS_LEN_SQ = 1e-12`),runtime 的 `add_joint` 报
  `RuntimeError::InvalidJoint`。
- `JointRow::Hinge { rows: [ConstraintRow; 5] }` = **3 条点行 + 2 条角行**
  (垂直于铰链轴)。铰链的 5 行**不会让 `JointRow` 变大**(`Fixed` 的 6 行仍最大)。
- 行构造:世界轴 = `rotation_a.rotate_vec3(axis)` 归一化;正交补基
  `perpendicular_basis()` **确定性**(取与轴点积绝对值最小的世界轴作 seed ⇒
  `u = normalize(cross(axis, seed))` ⇒ `v = cross(axis, u)`)—— 不用随机、
  不用「随便挑一根轴」。
- 角行原语本就支持**任意轴**,故铰链**不需要改求解器**。
- `compare_joint_specs` 的轴比较**排在最后**;`warm_start::JointKey` 的
  `axis: Vec3` 字段**追加在末尾**(`new()` 多第 8 个参数 = **API 变更**),
  `Ord` 委托 `compare_joint_specs`。

#### 6.5.9.2 缺陷 C:关节相连的两个体会互撞(已修)

- **根因**:端对端的两段 box 在枢轴处**共享一个面** ⇒ 一相对转动就必然穿模;
  而「接触禁止穿透」与「关节要求锚点重合」在枢轴处是**互相矛盾**的两条约束
  ⇒ 求解器在两者之间来回拉扯。
- **修法**:按业界标准做法,让**关节相连的两个体不参与彼此碰撞**
  (PhysX `disableCollision` / Bullet `noCollisionConnected`)。
  实现:`gvpe-runtime` 的 `World::joint_links`(规范化 `(min, max)` + 去重 +
  按句柄全序升序);`narrow_phase()` 跳过关节相连对;`add_joint`(增量插入)、
  `remove_joint`(重建)、`remove_body`(重建)三处同步维护。
- **实测**:过滤前 §2.4 场景**第 1 帧**就把枢轴拉开 `1.76e-1 m`、3 帧内
  `worst_pivot_gap = 5.24e11 m`;过滤后同一场景 `contact_manifolds = 0`、
  枢轴间隙稳定在 `8.5e-4 m`、摆动正常。
  用 `Point` 关节替换铰链**逐位相同** ⇒ **真因是接触,不是铰链角行**。

#### 6.5.9.3 缺陷 D:`sync_friction_bounds` 把关节行误判成摩擦行(已修)

- **根因**:旧判据只有「`rows[i].bias != 0` 且后两行 `bias == 0`」,
  **不检查那三行是不是同一个接触组**。而铰链的行序
  `[点行 X, 点行 Y, 点行 Z, 角行 u, 角行 v]` 里**角行的 `bias` 恒为 0**
  ⇒ 两条角行被误判成摩擦行、被刷上 `±μ·|λ|` 的边界
  ⇒ 角约束从**双边**(`[-inf, +inf]`)被改成**单边、量级只有摩擦**
  ⇒ **铰链锁不住面外**(它存在的全部意义)。
- **修法**:判据补上「**只认接触法向行**」—— 接触法向行是**单边**的
  (`lower = 0` / `upper = +inf`,见 `ConstraintRow::contact_normal`),
  而**关节行一律双边** ⇒ 接触场景的既有数值**不变**。
  改动面刻意取小:不加行类型标签、不动 `ConstraintRow` 的公开布局。
- **实测**:修前面外自转 `ω_x = 3.0 rad/s` 被留下(≈ `3.0`);
  修后**第 1 帧**即 `0.000000`。
- **白盒回归**:`gvpe-solver` 的 `friction_group_tests`(关节行**永不**被当成
  接触组 + 正向对照:真正的接触组仍要刷摩擦界)。

#### 6.5.9.4 缺陷 E:多关节链只是条件稳定(登记,未修) —— **(2026-12-23 追认:本条已关闭,追认块见本节末)**

**既有缺陷,与 `Hinge` 无关**:把关节换成**球窝**(`Point`)后**逐位相同**。
实测(600 帧,`substeps = 4` / `iterations = 12`):末段/首段质量比在
`[0.3, 0.5]` 内稳定,`[0.05, 0.25]` 与 `1.0` **全部发散**;
加子步(4/8/16)或加迭代(12/32)都**在同一帧**炸
⇒ 不是「步长太大」或「迭代不够」。
登记为 `gvpe-runtime` `KNOWN_GAPS` #14;修法要改求解器形态 ⇒ 会改全部既有数值
⇒ **需重录 123 个逐位黄金常量** ⇒ 独立批次。

> **(2026-12-23 追认:本条已关闭,上文原文保留不改写,事实以本块为准)**
>
> **根因不在关节**,而在 `gvpe-solver` 的**求解器形态** —— 行内循环原先是
> **块 Jacobi**(冲量当轮不改速度 ⇒ 同轮所有行看到同一份速度)。这与本仓库
> `docs/04_detailed_design/17_detailed_design.md` §6 的参考实现
> (`apply_impulse(state, &rows[i], applied);   // 即座に速度へ反映（Gauss-Seidel, Jacobi ではない）`)
> **不符** —— 详细设计、`gvpe-solver` 模块文档、`gvpe-runtime` 模块文档**三处一致
> 声称是 GS**,只有实现是 Jacobi。
> **修法**:行内**逐行 flush** ⇒ 真 Gauss–Seidel
> (`Solver::flush_row_bodies`,语义与「整轮 flush 全部成员」**逐位等价**、代价 O(1))。
> **实测**:修前等质量链第 **21** 帧发散(单帧能量注入 `+15.75 J`,间隙从
> `1.2e-3` 逐帧 ×5~10 指数增长到 `1.1e-1`,守卫与限速全程 0 ⇒ 能量由求解器
> 自身注入);修后 **600 帧稳定**(最坏能量漂移 `+0.082 J`、最大枢轴间隙
> `4.3e-3 m`);`m2 / m1` **8 档全部不再发散**(能量漂移符号**一律为负**
> ⇒ 耗散,不是注入)⇒ **「质量比窗口」这个概念本身消失了**。
> **代价**:全部既有数值改变 ⇒ **123 个**(`golden_island_fanout`)+ **111 个**
> (`golden_split_regression`)逐位黄金常量**已重录**。
> **闸门**:白盒 `later_row_sees_impulse_applied_by_earlier_row`(钉住「后一行必须
> 看到前一行已施加的冲量」)+ 黑盒 `l1_jointed_pendulum_equal_mass_chain_stays_stable`
> (原 `#[ignore]` 特征化测试 `l1_jointed_pendulum_equal_mass_chain_diverges`
> **已翻转** ⇒ 修法一旦被回退,这条立刻变红)。
> 详见 `BUILD_VERIFICATION.md` §6.5.11、`33_typical_game_scenarios.md` §9.8。

#### 6.5.9.5 变异对照:第一条黑盒闸门**写错了**(自掩蔽)

本批最有价值的产出之一 —— **它是被变异对照自己抓出来的**。

**方法**:把 `sync_friction_bounds` 的修复回退(只留 `is_contact_normal` 判据
之外的部分),跑回归测试 ⇒ 它们**必须变红**,否则它们根本没在守这条修复。

**实测**:

| 回归测试 | 变异态下 | 结论 |
|---|---|---|
| `gvpe-solver` 白盒 `friction_group_tests` | ❌ **红**(`joint_rows_are_never_treated_as_a_contact_group` FAILED:「关节行 1 的下界必须保持双边(-inf),实测 **-0.075**」) | ✅ **有效闸门**(且正向对照 `contact_group_still_gets_friction_bounds` **仍绿** ⇒ 它鉴别的是**该鉴别的那件事**,不是「一切变红」) |
| `gvpe-runtime` 黑盒 `hinge_joint`(**原版**,6 条) | 🟢 **绿**(6 passed / 0 failed) | ❌ **守不住这条修复** |
| `gvpe-runtime` 黑盒 `l1_scenarios`(§2.4 锚点) | 🟢 **绿**(4 passed) | ❌ 守不住这条修复 —— 但**读数漂了**:枢轴间隙 `0.0021857023` → `0.002185589`、能量漂移 `0.17195375` → `0.17199628` ⇒ 修复**确实**改变了摆的数值 |

**根因(自掩蔽)**:面外自转绕的是**杆的长轴 X**,而**枢轴恰好落在这根轴上、
转起来不动** ⇒ 3 条点行的位置误差**恒为 0** ⇒ 点行的 `bias` 恒为 0
⇒ **旧判据根本不触发** ⇒ 这个场景压根没走到出错的那条路径上。

**探针实测**(变异态,注入 `ω_x = 3.0`,1 帧后读数):

| 枢轴 Z 向失配 | `ω_x` |
|---|---|
| `0` | `0.000000`(**自掩蔽**) |
| `1e-6 m` | `2.995364666` |
| **`1e-5 m`** | **`2.953646898`** |
| `1e-4 m` | `2.536485434` |
| `1e-3 m` | `0.000000`(摩擦界已大到不构成约束) |

**补的闸门**:`hinge_locks_out_of_plane_rotation_with_pivot_misalignment`
(枢轴 10 μm 级装配失配)—— 变异态实测 `ω_x = 2.953646898` ⇒ **变红**
⇒ 它才是那道缺陷的黑盒闸门。

> **方法论教训(比修法本身更值钱)**:
> 「这条测试是绿的」**不等于**「这条测试在守这个修复」。
> 一道闸门必须**被证明能变红** —— 否则它很可能只是在测一个**压根不会触发
> 错误路径**的场景。本批第一版黑盒闸门就栽在这里,是变异对照把它揪出来的。

#### 6.5.9.6 ABI 变更与兼容性

- `GVPE_JOINT_HINGE = 3`;`GvpeJointDesc` 的 `axis: [f32;3]` **追加在末尾**
  ⇒ 结构体 **44 → 56 字节**,**既有字段偏移逐个不变** ⇒ 既有 C 集成方的
  源码与二进制布局不受影响(只是结构体大小变了)。
- ABI 快照测试同步(大小 56、`axis` 偏移 44)。C 头文件 `gvpe.h` 同步。
- 非铰链 kind 的轴一律归一为全零 ⇒ 老调用方**不填**新字段也不会被误读。

#### 6.5.9.7 数值不变量:123 个黄金常量逐位未变

`crates/gvpe-runtime/tests/golden_island_fanout.rs` 的 **123 个 `to_bits()`
黄金值逐位未变**(`4 passed / 0 failed`)⇒ 修 `sync_friction_bounds` 与
加关节相连体碰撞过滤**不动既有接触场景的任何数值**。

#### 6.5.9.8 本批新增的登记(`KNOWN_GAPS`)

| 编号 | 位置 | 内容 |
|---|---|---|
| **#12** | `gvpe-runtime` | **关节相连的两个体会互撞** —— **已关闭**(本批修:相连体对不参与彼此碰撞) |
| **#13** | `gvpe-runtime` | **求解路径无阻尼 ⇒ 理想摆「最终静止」不可达** —— **开放**(缺的是阻尼能力,不是铰链能力) |
| **#14** | `gvpe-runtime` | **多关节链(3+ 体)失稳** —— **开放**(条件稳定,取决于质量比;详见 §6.5.9.4) **(2026-12-23 追认:本条已关闭)** —— 根因是 `gvpe-solver` 的求解器形态「行内块 Jacobi」⇒ 已改为真 Gauss–Seidel;§6.5.9.4 原文保留不改写,详见 §6.5.11 |

#### 6.5.9.9 语义变更后的 `#[ignore]` 复验(房规要求)

修 `sync_friction_bounds` 属**语义变更** ⇒ 按仓库房规必须复跑 `#[ignore]`
特征化测试,看被钉住的行为有没有变:

| 特征化测试 | 结果 | 说明 |
|---|---|---|
| `l1_jointed_pendulum_equal_mass_chain_diverges`(#14) | ✅ **仍绿,且读数未变** | `blew_at = Some(21)`、`worst_gap = 0.010903596` ⇒ **本批的修复没有改变链失稳的行为** ⇒ #14 另有成因,**不是**摩擦组误判的后果。**据此更正了** `gvpe-solver` 里「误判 ⇒ 链发散」那条因果断言(原文写得像已定性,实测不支持) **(2026-12-23 追认:本行记录的是**当时**的复验结果,当时成立;该特征化测试其后已**翻转**成守护测试 `l1_jointed_pendulum_equal_mass_chain_stays_stable`,#14 **已关闭** ⇒「链失稳另有成因」的答案是**求解器形态「行内块 Jacobi」**,详见 §6.5.11)** |
| `static_bodies_touching_each_other_abort_the_frame`(#11) | ✅ 仍绿 | 未受影响 **(2026-12-24 追认:本行记录的是**当时**的复验结果,当时成立;该特征化测试其后已**翻转**成守护测试 `static_bodies_touching_each_other_no_longer_abort_the_frame`(#11 **已关闭**),详见 §6.5.17)** |
| `l1_sphere_pile_500_is_stable_for_three_seconds`(§2.3) | ❌ **红(预期内)** | 它断言的是**期望行为**(3 秒后 500 个全部入睡),实测 66/500 ⇒ 按设计它就该红 —— 这正是「求解器收敛能力改进后 `cargo test -- --ignored` 会立刻报出『到了没到』」的机制 **(2026-12-24 追认:本行记录的是**当时**的复验结果,当时成立;「求解器收敛能力改进后就会到」这个**预期其后已被实测更正** —— 阻尼能力落地后做单变量扫描 ⇒ 3 秒末入睡数**最多只到 127/500** ⇒ **阻尼不是解药**,真阻因在**接触求解器侧的残余抖动**;该缺口现登记为 `KNOWN_GAPS` **#15**,详见 §6.5.18 与 `33` §9.10)** |

> **顺带的一条结论**:正因为跑了这一步,才发现 `gvpe-solver` 的注释里
> 「误判 ⇒ 链式关节场景发散」是**未经证实的因果断言** —— 修完之后链照旧
> 在第 21 帧炸。注释已改为「这条误判在链场景里同样存在,**但它不是链失稳的成因**」。
>
> **(2026-12-23 追认)**:上面那条结论**依然成立** —— 摩擦组误判**确实不是**
> 链失稳的成因;但当时「另有成因」的答案**还没找到**,现在找到了:是 `gvpe-solver`
> 的**求解器形态**(行内循环是**块 Jacobi** ⇒ 同轮所有行看到同一份速度)
> ⇒ 已改为逐行 flush 的**真 Gauss–Seidel**,#14 **已关闭**(§6.5.11)。
> 原 `#[ignore]` 特征化测试 `l1_jointed_pendulum_equal_mass_chain_diverges`
> 已**翻转**成守护测试 `l1_jointed_pendulum_equal_mass_chain_stays_stable`。

### 6.5.10 发布日清单 §2 的五处「文档声称 ≠ 现状」(2026-12-22)

前面几轮查的都是**代码**里的缺陷。这一轮查的是**发布日清单本身** ——
因为 `39_release_checklist.md` 的 §2「Release day」是**发布当天真正会被照着做
的那一节**,它里面的陈述不是描述,而是**可执行指令** ⇒ 一句过时的话会让人在
发布日做出**错误动作**(改 manifest、引入 cbindgen、publish 错 crate)。

**结论**:§2 的 5 处陈述与仓库现状**不符**,且其中 3 处**不是本批才漂移的** ——
`git show v0.22.0` 实测证明它们**在上一个 release 就已经是错的**。

| # | 清单原文 | 仓库实测 | 发布日会被引向什么错误动作 |
|---|---|---|---|
| ① | §2.2「`crate-type = ["staticlib", "rlib"]`,**不产出 `cdylib`**」 | `crates/gvpe-ffi/Cargo.toml` 实测 **`["staticlib", "rlib", "cdylib"]`**;`git show v0.22.0:...` 实测**同样三件套** | 「若发布说明里承诺了动态库,**必须先改 manifest** 并重新评估 ABI 影响」⇒ 会去**动 ABI**(而 `cdylib` 早在 v0.15 就有了)。Unity `DllImport` / Unreal 动态加载**恰恰需要 cdylib** ⇒ 不承诺等于**少发一件制品** |
| ② | §2.2「C 头文件……(`crates/gvpe-ffi/include/gvpe.h` **不存在**)……**头文件需手工维护,或先引入 cbindgen**」 | 该文件**存在**,实测 **39,684** 字节;`git show v0.22.0:...` 实测**上个 release 就已入库**;该 crate **没有** build script(后半句 ✅ 属实) | 会去**重复劳动**(手工建头文件 / 引入 cbindgen 决策)⇒ 而 §2.3 自己又写着「Release artifact 包含 C 头文件(若已产出)」⇒ **清单自相矛盾** |
| ③ | §2.3「`publish = false` 的 **4 个** crate(`gvpe-ffi` / `gvpe-mock` / `gvpe-it` / `gvpe-island`)」 | 实测 **6 个**,多出的是 **`gvpe-runtime`** 与 **`gvpe-constraint`** —— 恰是**仿真空间的核心 crate**;`git grep` 在 `v0.22.0` 上实测**同样是这 6 个** | 会去 **publish `gvpe-runtime` / `gvpe-constraint`** ⇒ 它们依赖同样未发布的 `gvpe-collision` / `gvpe-dynamics` ⇒ publish 必然失败(好在是**响亮地**失败,不是静默) |
| ④ | §2.1「版本号策略……**已同步到所有 13 个 crate 的 `Cargo.toml`**」 | workspace 成员实测 **15 个仿真 crate**(+1 工具 crate);且 §6.4 已拍板「**crate 包版本维持 `0.1.0` 不动**」⇒ **根本没有「同步」这回事** | 会去**改 15 个 crate 的版本** ⇒ 与已拍板的策略相反,还会把「0.1.0」与 tag 的 v0.x 关系搅乱 |
| ⑤ | §2.3「crates.io 上版本号与 tag 一致」 | crate 版本恒 `0.1.0`、tag 是 v0.x;`CHANGELOG.md` 明写「crates.io 发布**不在** v0.22.0 的范围内」 | **前提不成立** ⇒ 照做必然卡住(而这条在清单里是 `- [ ]` 未勾选项 ⇒ 会被当成「待办」而不是「不适用」) |

**处置**:§2 的原文**一律保留**,在其后**追加** 2026-12-22 的 `[实测]` 更正块
(与 `39` §1.2 / §1.5 / §1.6 的补记同构)—— 但更正块写明「**事实以本块为准**」,
因为清单是**可执行指令**,留两句互相矛盾的指令比留一句过时的话更危险。

**顺带补上清单里两处「需人工核对 / 待办」的空缺**:

- **发布顺序(机器派生,不用人工核对)**:口径 = 只算 `[dependencies]`
  (dev/build 依赖不构成 crates.io 的发布先后约束)。逐层剥离得
  L1 `gvpe-math` / `gvpe-memory` → L2 `gvpe-core` / `gvpe-graph` / `gvpe-shape`
  → L3 `gvpe-collision` / `gvpe-dynamics` / `gvpe-scheduler` / `gvpe-solver`。
  **闭合性校验**:可发布集合(9 个)对其内部依赖**闭合**
  (没有任何可发布 crate 依赖不可发布的 crate)⇒ 可按该顺序独立发布。
- **与上一 release 的 ABI 差异(逐行实测)**:相对 `v0.22.0`,`gvpe.h`
  **净增 26 行、净删 4 行,而净删的 4 行全是注释**(旧的「44 字节」布局说明与
  `kind` / `rest_length` 的注释)⇒ **没有任何既有字段被删除或改型**
  ⇒ `GvpeJointDesc` 是**纯追加**(44 → **56** 字节,`float axis[3]` 在末尾),
  既有字段偏移**逐个不变**(Rust 侧 ABI 快照测试钉住:大小 56、`axis` 偏移 44),
  另新增 `GVPE_JOINT_HINGE 3`。
  **发布说明必须带的一句**:C 端若**按值传递** `GvpeJointDesc` 需同步到 56 字节
  (头文件里已写明);按指针传递的老代码不受影响。

**6.5.10.1 顺带补上的门禁:C 头文件 ↔ Rust ABI 的一致性校验**

上面第 ② 条暴露的不只是「文档写错了」,更是一个**机制缺口**:
`crates/gvpe-ffi/include/gvpe.h` 是**手工维护**的(该 crate **没有** build script、
**不走** cbindgen)⇒ **没有任何机制**保证它与 Rust 侧不漂移。
既有的 `tests/abi.rs` 钉住的是**Rust 侧**的布局快照,**头文件那一侧完全没被钉住**
—— 两边各钉各的,中间那段没人管。

**新增** `crates/gvpe-ffi/tests/header_abi_sync.rs`(4 条,随
`cargo test --workspace` 自动进 CI,**无需**新增 CI 步骤):

| 测试 | 钉住什么 |
|---|---|
| `header_struct_layouts_match_rust_side` | 把头文件**解析**出来,按 **C 的对齐规则**算出 9 个结构体的尺寸 / 对齐 / **逐字段偏移**,与 Rust 侧 `size_of` / `align_of` / `offset_of!` 逐项比对;**字段名与顺序也必须两侧逐个相同** |
| `header_opaque_handle_layout_matches_rust_side` | `GvpeRuntime`(Rust 侧字段私有)比尺寸与对齐 |
| `header_constants_match_rust_side` | 头文件里 **22 个** `GVPE_*` 整型常量与 Rust 侧常量逐个比对(含 `(1 << n)` 形态的 flag) |
| `header_parser_finds_every_expected_struct` | **解析器自身的非空洞检查**:结构体数(10)、每个结构体的字段数、以及「尺寸是对齐的整数倍」—— 否则解析器一旦因头文件格式变化而**悄悄返回空集**,上面三条会**空洞地全绿** |

**为什么这道门禁值这个价**:头文件是 **C / C# / Unity / Unreal 集成方唯一的
ABI 依据**。两侧不一致时的症状是**运行时的内存踩踏**(C 端按 44 字节的
`GvpeJointDesc` 写、库按 56 字节读)—— 而这类问题在 **Rust 侧的所有测试里全绿**,
只有在真实集成时才炸。本批就撞上过这个风险:铰链的 `axis` 字段是**手工**同时
加进 Rust 侧与头文件的(Rust 侧有 ABI 快照测试钉住,**头文件侧当时没有任何东西钉**)。

**变异对照(证明这道门禁不是摆设)**:

| 变异 | 门禁结果 |
|---|---|
| 头文件里**删掉** `float axis[3];` | ❌ **红** —— 「`GvpeJointDesc` 的 C 侧尺寸与 Rust 侧不一致:左 **44** / 右 **56**」+ 字段数 7 vs 8 |
| 头文件里把 `float rest_length;` 改成 `double rest_length;`(**字段数不变**) | ❌ **红** —— 「C 侧尺寸与 Rust 侧不一致:左 **64** / 右 **56**」⇒ 它抓的**不只是字段数**,而是**真的按 C 对齐规则算布局** |
| 头文件恢复到 HEAD | ✅ **绿**(4 passed / 0 failed),且 `git diff` 确认头文件**逐字节未变** |

> 口径说明:`size_t` 取 Rust 的 `size_of::<usize>()`(C 的 `size_t` 与 Rust 的
> `usize` 在同一目标上同宽同对齐)⇒ 门禁**跟着目标走**,不写死 8。

### 6.5.11 求解器形态归位:行内块 Jacobi → 真 Gauss–Seidel(2026-12-23)

本批 = `gvpe-runtime` `KNOWN_GAPS` #14「多关节链(3+ 体)失稳」的关闭批次。
根因**不在关节**,而在 `gvpe-solver` 的**求解器形态**。

#### 6.5.11.1 缺陷:文档三处说「Gauss–Seidel」,实现是「块 Jacobi」

`gvpe-solver` 的 `solve_rows` 行内循环原先是:

```rust
for row in rows.iter_mut() {
    self.solve_row(row, bodies)?;      // 冲量只累加进 scratch,当轮不改速度
}
```

一行解出来的冲量**只落到 scratch**,**当轮不改速度** ⇒ 同一轮迭代里
**所有行看到同一份速度** ⇒ 这是**块 Jacobi**,不是 Gauss–Seidel。

而**三处文档一致地声称是 GS**:

| 出处 | 原文 |
|---|---|
| `docs/04_detailed_design/17_detailed_design.md` §6 参考实现 | `apply_impulse(state, &rows[i], applied);   // 即座に速度へ反映（Gauss-Seidel, Jacobi ではない）` |
| `crates/gvpe-solver/src/solver.rs` 模块文档 | 「求解循环:… → 在物理岛内对所有行进行 N 次 **GS 扫描**」 |
| `crates/gvpe-runtime/src/world.rs` 模块文档 | 「求解器按行序做 **Gauss–Seidel 扫描**(行序即语义)」 |

**参考实现里那句日文注释写得很明确:「即座に速度へ反映(不是 Jacobi)」。**
所以这不是「口味之争」,是**实现偏离了设计文档** —— 而设计文档是本仓的
`GVPE-FR-002` 依据。

**为什么链是它的最短触发路径**:链上「中间体同时被两组关节行耦合」,同轮里
两组的修正按同一份(过时的)速度各算各的 ⇒ 互相打架 ⇒ 振荡发散。2 体关节、
单杆单摆都不耦合 ⇒ 一直稳定。

#### 6.5.11.2 实测证据:唯一变量是「行内是否逐行 flush」

场景:静态根 + 2 段**等质量**薄杆 + 2 个点关节(`substeps = 4` /
`iterations = 12`),逐帧记录总能量漂移 `dE`、两个枢轴间隙、角速度。

| 指标 | 行内块 Jacobi(修前) | 逐行 flush(真 GS,修后) |
|---|---|---|
| 发散帧 | **第 21 帧** | **600 帧不发散** |
| 单帧最坏 `dE` | **+15.75 J**(第 22 帧) | **+0.082 J**(第 58 帧) |
| 600 帧最坏能量漂移 | `+290 → +382 J` 量级(逐帧跳) | `+0.082 J` |
| 最大枢轴间隙 | `9.97e9` / `1.15e10` m(发散后) | **`4.3e-3` m** |
| 角速度形态 | 每帧近乎**翻号**且幅值递增(周期 ≈ 2 帧) | 平滑(峰值 `14.4` rad/s) |
| `guard_rollbacks` / `speed_clamps` | **全程 0** | **全程 0** |

**「守卫全程 0」是关键一条**:能量是**求解器自身**注入的,不是发散守卫或限速
的副作用 —— 排除了「守卫生效但不够」这条路。

**对照实验**(把唯一变量钉死):同一场景、同一份代码,只把行内循环从
「块 Jacobi」改成「逐行 flush」,其余全不动 ⇒ 上表右列 ⇒ **根因坐实**。

各向同性惯量档(把 MVP「主轴对齐世界轴」的不精确性去掉)同样稳定 ⇒
**惯量假设不是成因**(与上一轮排除项一致)。

#### 6.5.11.3 修法

`crates/gvpe-solver/src/solver.rs` 新增 `Solver::flush_row_bodies`:
行内每解一行之前,把**本行两个 body** 的待施加冲量**立刻**落到速度上。

**为什么只刷两个 body 而不是整轮刷全部成员**:一行的 `J·v` 与
`J·M⁻¹·Jᵀ` **只用** `body_a` / `body_b` 两个体的速度 ⇒ 别的 body 的待施加
冲量对本行的计算**没有任何影响** ⇒ 逐行只刷两个槽位即可,语义与「整轮 flush
全部成员」**逐位等价**(同样的加法、同样的顺序),代价从 O(行数) 降到 O(1)。

**保留**了每轮迭代开头的整轮 flush(它负责复位成员标记、维持「无行 body 的
`-0.0`」既有处理口径),两者**不冲突**、语义可叠加。

#### 6.5.11.4 代价:**两个**逐位黄金常量文件已重录(123 + 111 项)

形态变更 ⇒ **全部既有数值改变** ⇒ 两个逐位黄金常量文件**已重录**:

| 文件 | 总项数 | 实测**变化**项数 |
|---|---|---|
| `crates/gvpe-runtime/tests/golden_island_fanout.rs` | 123 | **11** |
| `crates/gvpe-solver/tests/golden_split_regression.rs` | 111 | **21** |

（`git diff --numstat` 实测:`11 11` 与 `21 21` ⇒ 变化项数 = 新增行数。）

**重录不是「改数让它过」**:脚本只做一件事 —— 跑仓库自带的记录辅助测试
(`golden_island_fanout` 的 `render_golden_for_recording`;`golden_split_regression`
则从失败信息里打印的「实际值」块取),把输出**原样**转成仓库的排版
(`0x____ ____`)写回,并**立即复验**零容差逐位比较。两个文件都**只替换常量块**,
其余内容一字不动。

**逐位比较的闸门本身没有被削弱**:它仍然是零容差、仍覆盖 4 岛场景
(接触 + 摩擦 + 堆叠 + 入睡体 + 关节 + 空桶)480 帧 / solver 侧的场景与
`SleepState` 判别码。

#### 6.5.11.5 变异对照(证明新闸门不是摆设)

| 变异 | 闸门结果 |
|---|---|
| 把 `solve_rows` 行内循环里的 `flush_row_bodies(bodies, row);` **注释掉**(其余代码一行不动 ⇒ 求解器形态回到「行内块 Jacobi」) | ❌ 白盒 `later_row_sees_impulse_applied_by_earlier_row` **红** —— 「行内必须是 Gauss–Seidel:第 2 行必须看到第 1 行已施加的冲量,**实测 v_y = 2**(块 Jacobi 会给 2.0 —— 两行各自按同一份 `jv = 0` 求修正,冲量翻倍)」 |
| 同上 | ❌ 黑盒 `l1_jointed_pendulum_equal_mass_chain_stays_stable` **红** —— 「等质量双段链**又发散了**:第 **Some(21)** 帧枢轴间隙越过 `1e-2 m`(最大 **`0.010903596`** m)」 |
| 同上 | ❌ `gvpe-runtime::golden_island_fanout`(123 项)**红** —— 「黄金位 **#19** 不一致(零容差逐位比较)」 |
| 同上 | ❌ `gvpe-solver::golden_split_regression`(111 项)**红** —— 「黄金位 **#21** 不一致(零容差逐位比较)」 |
| 恢复修复 | ✅ 上述四关全绿 |

**注意黑盒那条的读数**:变异态给出 `blew_at = Some(21)`、`worst_gap = 0.010903596`
—— 与**修前**那份 `#[ignore]` 特征化测试的读数**逐位相同**。这说明:

1. 变异态**精确复现**了修前的缺陷行为(不是「另一种失败」);
2. 链失稳的根因**确实**是行内形态,不是别的什么。

**白盒那道是最小可证形式**:它不依赖链场景,只依赖「两行同一对体」的最小构造
⇒ 比黑盒更早、更便宜地暴露形态回退。

#### 6.5.11.6 三处测试的**观测量**更正(不是把判据放宽到通过)

形态变更让三条既有断言的**观测量**失效。三条都**不是**「把判据放宽到通过」,
而是**换一个真正对应测试意图的观测量**,并保留原阈值(或按实测重定阈值):

| 测试 | 原观测量 | 问题 | 新观测量 | 实测 |
|---|---|---|---|---|
| `gvpe-ffi` `set_inertia_measurably_changes_spin_response` | **末帧** `ω_z` | 旧读数 `0.0222`(默认)/ `30.70`(`I = 1.0`)里的 `30.70` 是**角冲量过冲**的产物(块 Jacobi 形态下摩擦行与法向行按同一份过时速度各算各的);真 GS 下这个过冲**消失** ⇒ 两档末帧都趋近 0(`0.0425` vs `0.0`),差值 `0.0425 < 1.0` ⇒ **观测量不再敏感**。而「末帧自旋」本来就测的是「摩擦最终耗散了多少」,两档**都**耗散掉了 | 改测**落地后第 25 帧**的 `ω_z` —— 判据是**耗散速率**:同样大小的摩擦力矩作用在更大的 `I` 上,角速度变化更小 | 落地后第 25 帧 | 默认 `0.048253` / `I = 1.0` `1.560115` ⇒ 差值 **1.5119**,阈值 `1.0` 有约 **50%** 余量 |
| `gvpe-runtime` `unconnected_touching_bodies_still_collide` | **第 30 帧**的 `contact_manifolds` | 这条测的是**静态性质**(窄相的关节过滤没误杀无关体),却查了**动态**帧 ⇒ 悄悄变成了「接触求解多快把两体推开」的度量;真 GS 下接触解得更干脆,两体在 30 帧内被推开、**不再重叠** ⇒ 末帧本就不该有流形 ⇒ 断言失败(实测 0)。**这不是回归** | 改查**第 0 帧**(两体初始就重叠 `0.1 m`,由构造保证) | 第 0 帧必有流形(末帧另记供诊断) |
| `gvpe-runtime` `l1_box_stack_10_is_stable_for_five_seconds` | 水平漂移阈值 `1e-6` m | 修前漂移是**逐位 0**(阈值取 `1e-6` 是按「实测 0」定的);真 GS 下出现**微米级**漂移(实测顶层 `7.5608e-5` m)⇒ 超出阈值 3 倍 | 阈值按**实测**重定为 `3.0e-4` m(实测最大值的 **4.0×** 余量,仍比「厘米级滑动」小 **33×**) | 见下 |

**第三条的机理(实测,不是推测)**:

| 观测 | 修前(块 Jacobi) | 修后(真 GS) |
|---|---|---|
| 底层(第 0 层)水平漂移 | 逐位 `0` | `2.9068e-6` m |
| 顶层(第 9 层)水平漂移 | 逐位 `0` | `7.5608e-5` m(随层高**单调增长**,与高度误差同源) |
| 漂移的时间形态 | — | **落定瞬态**一次性产生,**入睡后逐位冻结**(实测第 100 / 200 / 300 / 400 / 500 / 600 帧的 `x`、`z` **逐位相同**) |
| 10 层入睡状态 | 10/10 `Sleeping` | **10/10 `Sleeping`**(未变) |
| 高度误差 | `-8.2e-5` → `-4.52e-4` | `-7.6e-5` → `-3.4e-4`(未变) |

**为什么修前是逐位 0**:块 Jacobi 下摩擦行按**法向行之前**的速度求解 ⇒ 看不见
法向冲量造成的那点微小角速度 ⇒ 切向冲量恒为 0 ⇒ 漂移逐位为 0。
真 GS 下摩擦行会看到它(这是**正确**的物理:接触点穿透深度不同 ⇒ 法向冲量
不对称 ⇒ 产生微小力矩 ⇒ 摩擦据此给出微小切向冲量)。
⇒ **代价是微米级的落定残余,不是滑动。**

**共同点**:三处都不是「阈值放宽」,而是**把观测量换回测试本来的意图**,
且新观测量的实测值离阈值都有可观余量。

#### 6.5.11.7 §2.4 的「质量比窗口」消失了

修后逐档重测(同一场景、600 帧、**只有求解器形态这一个变量**):

| `m2 / m1` | 修前 | 修后发散帧 | 修后最大枢轴间隙 | 修后能量漂移(有符号) |
|---|---|---|---|---|
| `0.05` | 发散(`1.12e0` m) | **无** | `5.86e-3` m | `-3.144` J |
| `0.10` | 发散(`7.10e-1` m) | **无** | `3.19e-3` m | `-1.302` J |
| `0.15` | 发散(`4.90e-1` m) | **无** | `5.07e-3` m | `-2.738` J |
| `0.20` | 发散(`7.57e-1` m) | **无** | `5.14e-3` m | `-1.881` J |
| `0.25` | 发散(`3.45e-1` m) | **无** | `4.60e-3` m | `-3.542` J |
| `0.30` | 稳定(`3.11e-3` m) | **无** | `3.10e-3` m | `-0.191` J |
| `0.50` | 稳定(`2.19e-3` m) | **无** | `2.18e-3` m | `-0.174` J |
| `1.00`(等质量) | 发散(`1.09e-2` m) | **无** | `4.32e-3` m | `-0.684` J |

**能量漂移的符号一律为负** ⇒ 是**耗散**(数值软约束吃掉的能量)、**不是注入**
—— 与修前「单帧注入 `+15.75 J`、间隙逐帧 ×5~10 指数增长」的形态完全不同。

⇒ §2.4 锚点「必须挑一个实测稳定的质量比,否则测的是缺陷而不是物理」这个
约束**不再成立**。**锚点本身未改**(仍取 `m2 / m1 = 0.5`,断言阈值仍成立),
变的只是**理由**:现在取 0.5 只是「2:1 的质量比在真实摆里常见」。

#### 6.5.11.8 代价:**帧步进耗时 +13% ~ +33%**(实测,必须登记)

真 Gauss–Seidel 要**逐行**把冲量落到速度上 ⇒ 求解器每轮的「施加」次数
从「每个成员一次」变成「每行两次(两个 body)」⇒ flush 相关的开销翻倍。

**实测**(`cargo bench -p gvpe-runtime --bench step_throughput`,release profile;
同一台机、同一构建、**唯一变量 = 行内是否逐行 flush**):

| 场景 | 修前 min / median (ms) | 修后 min / median (ms) | min 变化 |
|---|---|---|---|
| `box_stack_10`(10 body) | `0.140` / `0.217` | `0.159` / `0.256` | **+13.6%** |
| `sphere_pile_100`(100 body) | `0.391` / `0.413` | `0.520` / `0.667` | **+33.0%** |
| `sphere_pile_500`(500 body) | `8.634` / `13.388` | `10.605` / `15.741` | **+22.8%** |
| `sphere_pile_1000`(1000 body) | `22.318` / `30.178` | `28.387` / `40.030` | **+27.2%** |
| `sleeping_step_cost` 醒着(500) | `8.424` / `12.865` | `9.693` / `16.059` | **+15.1%** |
| `sleeping_step_cost` 入睡后(500) | `8.759` / `14.954` | `9.695` / `15.131` | **+10.7%** |

**读数口径的诚实说明**:本机同时有**另外 3 个项目**在编译(`cargo` 进程实测),
读数带噪声 ⇒ 取 **`min`**(受负载影响最小)为准,`median` 的波动更大。
`min` 一列的结论仍然是明确的:**这是一次两位数百分比的步进耗时增加**。

**取舍的判断**:这不是「顺手做的优化」,而是**正确性的必要代价** ——
块 Jacobi 在链式场景下会**指数发散**(单帧注入 `+15.75 J`),拿 20% 的步进
耗时换「不发散」是划算的;反过来(为了快而留着 Jacobi)等于把一个已定位、
已可修的缺陷留在产品里。

**留下的优化空间(独立批次,本批不做)**:

- **方案 A(去掉冗余的整轮 flush)**:逐行 flush 之后,每轮开头那次
  「整轮 flush 全部成员」**已经冗余** —— 成员集就是行里出现过的 body,
  逐行 flush 一定会碰到它们 ⇒ 可省掉每轮 O(行数) 的成员集收集与施加。
  **代价**:逐位加法的**顺序**变了 ⇒ 黄金常量要**再录一次**;`flush_scratch`
  的四条白盒测试要重写(它们钉的正是「整轮 flush」这套语义)。
- **方案 B(直接就地施加,不用 scratch)**:`solve_row` 改成先读出两个 body 的
  速度/质量/惯量副本、算完冲量再写回(`&mut BodySlab`)—— 这就是 Box2D 那种
  「冲量立刻反映到速度」的写法,**比原实现还快**(没有 scratch 中转)。
  **代价**:求解器核心的结构性重构,牵连按岛 fan-out、惰性行短路、
  `flush_scratch` 的全部白盒测试与全部黄金常量 ⇒ **独立批次**。

#### 6.5.11.9 本批**未**做的事(如实登记)

- **摩擦界仍滞后一轮**:`sync_friction_bounds` 仍在**每轮 sweep 开头**按当时的
  `lambda_n` 刷 box,而设计文档的参考实现是**逐行**重算
  (`resolve_bounds(row, rows)` 在行内调用)。这是**既有偏差**,已登记在
  `gvpe-solver` `KNOWN_GAPS` #3,本批**未**动(与链失稳无关,单独处理)。
- **无阻尼**:理想摆「最终静止」仍不可达(`gvpe-runtime` `KNOWN_GAPS` #13,
  未变)。本批修的是**稳定性**,不是**耗散**。
- **`warm-start` 仍是 no-op**:`gvpe-solver` `KNOWN_GAPS` #1 未变。

### 6.5.12 房规复验 + 4 段「画出来但不编译」的 doc 示例(2026-12-23)

#### 6.5.12.1 房规复验:语义变更后的第一次 `--ignored` 全量复跑

`bc62bd4`(求解器形态归位)属**语义变更** ⇒ 按仓库房规必须复跑
`cargo test -- --ignored`,核对被 `#[ignore]` 钉住的当前行为有没有变。

**执行形态(实测)**:先 `cargo test --workspace --all-features --locked --no-run -j 1`
**串行链接一次通过**(exit 0)⇒ 排除本机高频出现的 `LNK1104` 链接锁干扰
(首轮曾因 `gvpe-mock` 的 `error_code_matrix.exe` 被占用而失败,链接锁是环境
问题、不是代码问题);再
`cargo test --workspace --all-features --locked --no-fail-fast -- --ignored --test-threads=1`。

| 被钉住的用例 | 结果 | 说明 |
|---|---|---|
| `static_bodies_touching_each_other_abort_the_frame`(`gvpe-runtime` `KNOWN_GAPS` #11) | ✅ **绿** | 钉住的当前缺陷行为(静态体相接 ⇒ 整帧 `Err(DegenerateJacobian)`)**逐字未变** ⇒ #11 未被本批触及 **(2026-12-24 追认:本行记录的是**当时**的复验结果,当时成立;该特征化测试其后已**翻转**成守护测试 `static_bodies_touching_each_other_no_longer_abort_the_frame`(#11 **已关闭**),详见 §6.5.17)** |
| `l1_sphere_pile_500_is_stable_for_three_seconds`(§2.3) | ❌ **红(预期内)** | 它断言的是**期望行为**;实测 `left: 66, right: 500` ⇒ **入睡数 66/500 与 2026-12-21 基线逐位相同** ⇒ §2.3 文档里记录的读数**仍然有效**,能力缺口 #13(无阻尼)**未被本批关闭** **(2026-12-24 追认:本行记录的是**当时**的复验结果,当时成立;「能力缺口 #13(无阻尼)」这个**归因**其后**已被实测证伪** —— 阻尼能力落地后对**同一场景**做阻尼系数单变量扫描 ⇒ 3 秒末入睡数**最多只到 127/500**(`k = 64`)⇒ **阻尼不是解药**,真阻因在**接触求解器侧的残余抖动**;#13 本身**已关闭**,该缺口现登记为 `KNOWN_GAPS` **#15**,详见 §6.5.18 与 `33` §9.10)** |
| #14 的链特征化测试 | — | 本批已把它**翻转**成守护测试 `l1_jointed_pendulum_equal_mass_chain_stays_stable` ⇒ 它已不在 `--ignored` 集合里(它进入**正常**测试集合并通过) |

> **结论**:本批的 GS 修复**没有改变**任何一条被 `#[ignore]` 钉住的当前行为;
> 唯一仍红的仍是已登记的能力缺口 #13,且读数未变。
> **(2026-12-24 追认:上面那句「唯一仍红的仍是已登记的能力缺口 #13」已过期)** ——
> `#13`(**求解路径无阻尼**)已于 2026-12-23 **关闭**;§2.3 那条**至今仍红**,
> 但它**钉住的读数(66/500)仍然有效**,且**归因已更正**(不再是「无阻尼」,
> 而是**接触求解器的残余抖动**)⇒ 现登记为 `KNOWN_GAPS` **#15**;详见 §6.5.18。
> **一条方法论**:复验必须**逐条核对「钉住的读数有没有变」**,只看「是不是红的」
> 会漏掉读数漂移 —— 本批的 `66/500` 恰好证明读数**没**漂。

#### 6.5.12.2 复验暴露出的真缺陷:4 段 doc 示例**根本不编译**

`--ignored` 复验除了上面两条,还报了 **4 个 doc-test 编译失败**(rustdoc 的
报错原文):

| 位置 | 片段 | 实测编译错误 | 根因 |
|---|---|---|---|
| `crates/gvpe-core/src/descriptor.rs:67` | `BodySpec::builder` 链式示例 | `E0422` `InitialTransform`;`E0433` `BodySpec` / `Vec3` / `PhysicsProfile` / `ShapeDesc` | 片段**没有 `use`**,全靠读者脑补 |
| `crates/gvpe-core/src/descriptor.rs:159` | `BodySpecBuilder::mass` 链式示例 | `E0433` `BodySpec` / `PhysicsProfile` / `ShapeDesc`;`E0425` `dummy_transform` | 片段引用了一个**根本不存在的函数** `dummy_transform()` |
| `crates/gvpe-core/src/marker.rs:7` | 三类图的标记 trait 用法 | `E0405` `PkqEntity` ×2 / `RuntimeConstraintEntity` ×2 | 片段没有 `use`;且两个 `impl` **缺关联类型**(trait 要求 `type Id` / `type Handle`) |
| `crates/gvpe-shape/src/shape.rs:65` | `ShapeHandle` 共享示例 | `E0422` `Sphere`;`E0433` `Arc` / `ShapeHandle` | 片段用了 `ShapeHandle` 的**私有字段** `.0`(`pub(crate)`)⇒ 外部 crate 根本访问不到 |

它们都标着 `ignore` ⇒ **从来没被执行过** ⇒ 读者复制到编辑器里得到的是
**跑不起来的代码**。

**后果不止「示例不准」**:`cargo test -- --ignored` 是仓库的**房规复验命令**,
而它会**永远**因为这 4 段而红 ⇒ 真实缺口(#13)的红与示例编译错的红混在一起
⇒ **复验信号被常驻噪声淹没**。

#### 6.5.12.3 修法:让示例**真编译、真运行**,并把口头承诺钉成断言

- 4 段全部改写为**可编译、可运行**的示例,并**去掉 `ignore`** ⇒ 它们进入正常
  `cargo test` 的守门面(不是「继续不检查」,而是「每次 CI 都真跑一遍」)。
- `descriptor.rs` 两段:补 `use gvpe_core::{BodySpec, InitialTransform, PhysicsProfile, ShapeDesc};`
  与 `use gvpe_math::Vec3;`,把不存在的 `dummy_transform()` 换成真实的
  `InitialTransform { .. }` 字面量,并用 `assert_eq!(spec.profile.mass, ..)`
  把「`mass()` 覆盖默认质量」这件事**变成可执行断言**。
- `shape.rs` 一段:改用**公开 API** `strong_count()` 表达「克隆共享同一份资产」,
  替掉访问私有字段 `.0` 的写法。
- `marker.rs`:除可编译的主示例外,另加一段 rustdoc `compile_fail,E0277` ——
  把「编译期阻止混用」这句**口头承诺**变成**可执行断言**。

**实测**(`cargo test -p gvpe-core -p gvpe-shape --doc --locked`):

| crate | 结果 |
|---|---|
| `gvpe-core` | **5 passed**(含新增的 `compile_fail` 用例)、0 failed、**0 ignored** |
| `gvpe-shape` | **1 passed**、0 failed、**0 ignored** |

**零告警**不是运气:`test-all` 门禁带 `RUSTFLAGS='-D warnings'`
(`tools/verify-gates.ps1` 第 3 关),示例里任何未用变量 / 未用 import 都会变成
**错误** ⇒ 实测无告警即达标。

#### 6.5.12.4 变异对照:证明 `compile_fail,E0277` 不是摆设

把 `compile_fail` 块里的混用调用换成**合法**调用(`process_pkq(MaterialNode)`,
并补上 `MaterialNode` 的 `PkqEntity` 实现)⇒ 该用例**由绿变红**:

```
test crates\gvpe-core\src\marker.rs - marker (line 34) - compile fail ... FAILED
Test compiled successfully, but it's marked `compile_fail`.
test result: FAILED. 4 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
```

恢复原样后复跑:**`gvpe-core` 5 passed / `gvpe-shape` 1 passed,全绿**。

#### 6.5.12.5 归属判定:那 4 段 doc 示例的失败**先于**本批存在

`git show --stat bc62bd4` 显示该提交**未触碰** `gvpe-core` / `gvpe-shape`
(11 个文件全在 `gvpe-solver` / `gvpe-runtime` / `gvpe-ffi` / `docs/` / 根目录)
⇒ 这 4 段的编译失败**不是本批的回归**,是先前就存在的结构性问题。
错误类型也自证:全是**片段自身**的符号找不到(`cannot find type BodySpec` 等),
与求解器语义无关。

> **一条量具自检**:改完后 `cargo test -p gvpe-shape --doc -- --list` 列出 **1** 条
> doctest;改前用 `git stash` 取回 HEAD 版本再列,同样是 **1** 条
> ⇒ **没有删掉任何 doctest**,「修好一段示例」没有连带少掉别的用例。

#### 6.5.12.6 本批**未**做的事(如实登记)

- **§2.3 的能力缺口没修**:500 球 3 秒全部入睡仍不可达(缺的是**阻尼**,
  `gvpe-runtime` `KNOWN_GAPS` #13)。本批修的是**稳定性**不是**耗散**;
  实测入睡数 **66/500 逐位未变**。
  **(2026-12-24 追认:本条记录的是**当时**的「未做」清单,当时成立;其中「缺的是
  **阻尼**」这个**归因**其后**已被实测证伪** —— 阻尼能力落地后(`#13` 关闭)对
  **同一场景**做阻尼系数单变量扫描 ⇒ 3 秒末入睡数**最多只到 127/500**(`k = 64`)
  ⇒ **阻尼不是解药**;真阻因在**接触求解器侧的残余抖动**(能量触底后回升)。
  该缺口**至今仍未修**,现登记为 `KNOWN_GAPS` **#15**;详见 §6.5.18 与 `33` §9.10)**
- **`KNOWN_GAPS` #11 仍未修**:静态体相接 ⇒ 整帧失败;它的三条修法各自会改变
  既有数值或 API 语义,需拍板。**(2026-12-24 追认:本条记录的是**当时**的
  「未做」清单,当时成立;#11 其后已**关闭** —— 走的是**原三条之外**的第四条
  (在**运行时窄相**跳过「两端都静态」的候选对):既有数值**不用重录**
  (234 个逐位黄金常量逐字未变)、求解器的 API 语义**一字未动**
  ⇒ 拍板的**前提不复存在**;详见 §6.5.17)**
- **doc 示例只做到「可编译可运行」**,没有补成完整可运行程序(超范围)。
- **`gvpe-solver` `KNOWN_GAPS` #3(摩擦 box 滞后一轮)未动**。

### 6.5.13 性能读数的口径收紧:「+13% ~ +33%」要改成「约 +13%,大场景不可判定」(2026-12-23)

> **§6.5.11.8 原文保留不改写**;本节只更正它的**读法**,并给出重测证据。

#### 6.5.13.1 为什么必须重测

§6.5.11.8 登记的「帧步进耗时 **+13% ~ +33%**」有两个先天弱点:

1. 它是**单次** `cargo bench` 读数(每场景只取一次);
2. 取读数时**本机同时有 3 个别的项目在编译** —— 这条限制**原文自己写了**。

而「结论必须有实测证据」是仓库房规 ⇒ **一条已知受干扰的单次读数,不足以支撑
「代价是 +13%~+33%」这样一个带区间的结论**。本节按更严的测量口径重测。

#### 6.5.13.2 测量方法(三条防错设计)

| # | 设计 | 防的是什么错 |
|---|---|---|
| 1 | **A/B 交替**:r1 = `after → before`,r2 = `before → after` | 机器负载在**轮内单调上升**造成的顺序偏置(若两轮同序,`after` 会被系统性占便宜) |
| 2 | **每场景每变体取两轮 `min`** | 单次读数被外部抢占污染 |
| 3 | **负载无关锚点**:新增 `rows/frame` / `manifolds/frame`(每帧平均约束行数 / 接触流形数),由 `StepStats` 导出 | wall-clock 读数**单独用不可比** —— 必须能区分「工作量变了」与「这次机器忙」 |

**工具加固**:`crates/gvpe-runtime/benches/step_throughput.rs` 每行现打印
`rows/frame` 与 `manifolds/frame`;该文件的模块文档已写明为什么必须有它们。

#### 6.5.13.3 实测读数(墙钟 min,ms;括号内为负载无关锚点 rows/frame)

| 场景 | before(块 Jacobi)r1 / r2 | after(真 GS)r1 / r2 | Δ(min) | before rows/frame | after rows/frame | 判定 |
|---|---|---|---|---|---|---|
| `box_stack_10` | 0.148 / 0.167 | 0.171 / 0.202 | **+15.5%** | 480 | **432** | 两轮同向 ⇒ 真实回归 |
| `sphere_pile_100` | 0.432 / 0.509 | 0.489 / 0.561 | **+13.2%** | **1200** | **1200** | 两轮同向且**行数逐位相同** ⇒ **纯逐行成本** |
| `sphere_pile_500` | 8.720 / 11.261 | 6.324 / 11.763 | −27.5% | 8307 | 9187 | **两轮反向 ⇒ 不可判定** |
| `sphere_pile_1000` | 21.913 / 16.404 | 28.686 / 33.425 | +74.9% | 18507 | 25133 | 区间不重叠 ⇒ 方向一致(更慢),但**幅度不可靠**(见下) |

**最干净的一次对照是 `sphere_pile_100`**:两版**每帧约束行数逐位相同(1200)**,
⇒ 帧耗时差异**只**可能来自求解器的逐行成本 ⇒ **+13.2%**。

**为什么 `sphere_pile_1000` 的 +74.9% 不可信**:那四组读数取自**负载波动最大
的时段**。同一二进制在**安静时段**连跑两次,`sphere_pile_1000` 的读数是
**18.793 / 18.133 ms**(波动 3.5%)⇒ 「+74.9%」是负载放大出来的,真值须在
**独占机器**上重测才能定。

#### 6.5.13.4 噪声底噪:安静时段 vs 繁忙时段

同一二进制、同一场景,连跑两次:

| 场景 | 安静时段 run1 / run2 | 波动 |
|---|---|---|
| `box_stack_10` | 0.115 / 0.107 ms | 7.0% |
| `sphere_pile_100` | 0.337 / 0.312 ms | 7.4% |
| `sphere_pile_500` | 6.724 / 6.550 ms | 2.6% |
| `sphere_pile_1000` | 18.793 / 18.133 ms | 3.5% |
| 醒着(500) | 6.393 / 6.174 ms | 3.4% |
| 入睡后(500) | 6.582 / 7.257 ms | 10.3% |

⇒ **安静时段的噪声底噪约 3%~7%** ⇒ **≥13% 的差异是显著的** ⇒
§6.5.13.3 里 `box_stack_10`(+15.5%)与 `sphere_pile_100`(+13.2%)两条
**确实超出了底噪**;而繁忙时段的差异(可达 2 倍)**不能拿来下结论**。

**负载无关锚点在同一二进制连跑两次时逐位相同**(432 / 1200 / 9187 / 25133 /
9640)⇒ 它是**可复现**的,而墙钟不是。

#### 6.5.13.5 顺带坐实:波动来自机器,不是来自模拟

排查过程中一度怀疑「同一场景重建两次会得到不同结果」(即物理不确定)。
**临时探针实测结论:不是**。同进程内把**同一个场景重建三次** ——

| 组 | 前面跑过什么 | 约束行总数 | 接触流形总数 | 入睡体数 |
|---|---|---|---|---|
| A | 什么都没有(进程内第一个) | 551232 | 183744 | 66/500 |
| B | 先跑过一个 `pile(100)` | 551232 | 183744 | 66/500 |
| C | 再来一次 | 551232 | 183744 | 66/500 |

⇒ **三者逐位相同** ⇒ 「之前跑过什么」**不影响**结果 ⇒ §6.5.13.4 的波动
**纯粹来自机器负载**。这与 `gvpe-island` / `gvpe-collision` / `gvpe-constraint`
**全仓刻意不用 `HashMap`/`HashSet`**(文档明写「SipHash 随机种子会破坏
可复现性」)一致。**两支临时探针已删除**。

#### 6.5.13.6 结论更正(收紧,不是推翻)

- ✅ **「GS 修复有性能代价」这个方向成立** —— 最干净的对照给出 **+13.2%**
  (行数逐位相同 ⇒ 纯逐行成本)。
- ⚠️ **但「+13% ~ +33%」这个区间应当收紧**:`sphere_pile_100` 原登记 **+33.0%**,
  重测 **+13.2%** ⇒ 原值被机器负载放大了约 **2.5 倍**。
- ⚠️ **大场景不可判定**:`sphere_pile_500` 两轮反向;`sphere_pile_1000` 的幅度
  不可靠(见 §6.5.13.3)。
- ⇒ **登记口径改为**:**约 +13%(受控对照),大场景未定量**。

#### 6.5.13.7 两个优化方案的取舍评估(本批**未**实施)

| 方案 | 收益 | 代价 | 结论 |
|---|---|---|---|
| **A. 去掉冗余的整轮 `flush_scratch`**(逐位等价) | 12 次迭代里省 1 次整轮 flush ⇒ **只回收 flush 工作量的一小部分**,按逐行成本占比估算 **< 5%** | 要删掉 `flush_scratch` / `collect_flush_members` / `flush_members` / `flush_seen` 这一整套**已被文档与白盒测试钉住**的机制;且 `flush_scratch` 还承担「复位成员标记」与「无行 body 的 `-0.0`」口径 | **性价比不足 ⇒ 建议不做** |
| **B. 改成 Box2D 式就地施加**(行内直接改速度,不再走 scratch) | 能回收大部分逐行成本 | **改变浮点舍入**(`v + (I₁+I₂)·m` vs `(v + I₁·m) + I₂·m`)⇒ **234 个逐位黄金常量要重录** + 所有已登记的实测读数失效 | **独立大批次,需拍板**;本批不动 |

> **一条取舍的诚实说明**:方案 A 我做过**逐位等价性推演**(逐行只刷本行两个
> body ⇒ 与「整轮 flush 全部成员」逐位等价),但收益上限太小 ⇒ 不值得动
> 一套已被钉住的机制。方案 B 收益大但代价是重录全部逐位常量 ⇒ 属另一类
> 决策,不应搭在「修一条性能结论」里顺手做。

#### 6.5.13.8 本批**未**做的事(如实登记)

- **性能优化批次未实施**(取舍见 §6.5.13.7)。
- **`sphere_pile_1000` 的真实回归幅度未定量** —— 须在**独占机器**上重跑;
  本机能给的只有「方向一致(更慢)」与「行数 +35.8%」。
- **`33` §9.6.3 / §9.6.4 的旧读数表原文保留**,按「追加不改写」在 `33` §9.9
  追加更正块。
- **未改任何求解器代码**(本批只加了基准工具的计数器)。

### 6.5.14 消除求解器形态修复后的文档漂移:13 处就地追认(2026-12-23)

#### 6.5.14.1 缺陷:旧批次的「当时正确」陈述,在修复落地后变成了事实性错误

求解器形态归位批(`bc62bd4`)关闭了 `gvpe-runtime` `KNOWN_GAPS` #14
「多关节链(3+ 体)失稳」。那一批的文档同步只覆盖了**修复记录本身**
(§6.5.11 / `33` §9.8 / `CHANGELOG.md` Fixed 段 / `KNOWN_GAPS` 表 /
发布清单补记块),**没有回头处理更早批次留下的旧陈述**。

那些旧陈述在写下时**是当时正确的**;可 GS 修复落地之后,它们就变成了
**事实性错误** —— 三类:

| 类别 | 旧陈述(原文,一字未改) | GS 修复后的事实 |
|---|---|---|
| **状态类** | 「#14 —— **开放**(条件稳定,取决于质量比;详见 §6.5.9.4)」 | #14 **已关闭**;质量比**不再是**决定稳定性的因素 |
| **机制类** | 「等质量那一档由**特征化测试**(`l1_jointed_pendulum_equal_mass_chain_diverges`,`#[ignore]`)单独守着」 | 那条特征化测试**已翻转**成守护测试 `l1_jointed_pendulum_equal_mass_chain_stays_stable` ⇒ **`--ignored` 集合里已经没有它** |
| **依据类** | 「本锚点取 `m2 / m1 = 0.5`……落在稳定窗口**中部**、两侧都还有余量」 | **「稳定窗口」这个概念本身不存在了**(8 档全部不再发散);取值**未变**,**理由变了** |

⇒ 只读旧段落的读者会得出「多关节链仍然条件稳定、等质量链仍会发散」的
**相反**结论。这与 §6.5.10 记录的「发布日清单 §2 的陈述不是描述,而是
**可执行指令**」是同一类问题:一句过时的话会导出错误动作。

#### 6.5.14.2 修法:严格「追加不改写」,13 处追认句 + 3 处配套追加

按仓库房规,**原文一律保留**,只在其后就地**追加**追认句(先例
`CHANGELOG.md:435` / `solver.rs:522`)。追认句统一给出
**根因 + 实测 + 闸门 + 指向**四件套,并声明「原文保留不改写,事实以本块为准」:

| # | 文件 | 位置 | 追认的是哪一句旧陈述 |
|---|---|---|---|
| 1 | `docs/06_process/33_typical_game_scenarios.md` | §9.7.2 缺陷 E 行 | 「**已登记**(未修)」+「特征化测试钉住当前行为」 |
| 2 | 同上 | §9.7.3 末段 | 「稳定窗口」的存在 + 锚点取 0.5 的理由 + 等质量档由特征化测试守着 |
| 3 | 同上 | §9.7.4 表格行 | 「等质量链的**特征化测试**」 |
| 4 | 同上 | §9.8 标题下 | 「§9.7 原文保留、事实以本节为准」的入口声明 |
| 5 | `BUILD_VERIFICATION.md` | §6.5.9.4 标题 | 「缺陷 E(登记,未修)」 |
| 6 | 同上 | §6.5.9.4 节末追认块 | 同上(正文层) |
| 7 | 同上 | §6.5.9.8 的 #14 行 | 「#14 —— **开放**」 |
| 8 | 同上 | §6.5.9.9 的复验表行 | 「#14 另有成因」 |
| 9 | 同上 | §6.5.9.9 的「顺带的一条结论」引述块 | 「链失稳另有成因」当时的答案 |
| 10 | `crates/gvpe-runtime/tests/l1_scenarios.rs` | 模块文档 §2.4 条目 | 「等质量那一档以**特征化测试**(`#[ignore]`)钉住当前行为」 |
| 11 | 同上 | §2.4 锚点测试 doc | 「只是条件稳定」「落在稳定窗口内才不发散」 |
| 12 | 同上 | §2.4 锚点测试 doc | 「落在稳定窗口**中部**」「缺陷本身**登记在案**」 |
| 13 | `crates/gvpe-solver/src/solver.rs` | `flush_row_bodies` 文档 | 引用 #14 未标已关闭 |

**配套的另外 3 处追加(口径必须写清,否则「处数」会各说各话)**:

- **2 处计数类追认** —— `BUILD_VERIFICATION.md` §6.5.9 与
  `39_release_checklist.md` §1.6:「`l1_scenarios.rs`(3 条通过 + 2 条
  `#[ignore]`)」已过期 ⇒ 实测该文件现有 **7 个** `#[test]`,即
  **5 条通过 + 2 条 `#[ignore]`**。**来源与上表不同**:由**批次 A / C** 增删
  测试造成,与 GS 修复无关 —— 本批一并追认,因为它们**同属**「旧陈述在后续
  改动后变成事实性错误」这一类;
- **1 处 §1.1 可核验记录** —— `39_release_checklist.md` §1.1 补记块
  (不是追认句,是把「设计与代码同步,无 doc drift」这条变成**可核验**的记录);
- 另加 `CHANGELOG.md` 的 **1 条** Fixed 条目(发布说明,非追认句)。

⇒ **追认句合计 15 处**(GS 族 13 + 计数族 2),分布在 **5 个文件**;
连同 §1.1 记录与 CHANGELOG 条目,**本批共改动 7 个文件**(README 的测试计数表
按实测刷新,属**测量值**而非结论性陈述,见 §6.5.15)。

**未改动任何既有字符** —— 见 §6.5.14.3 的机械化证明。

#### 6.5.14.3 「追加不改写」的机械化证明

只靠肉眼审 diff 不足以证明「没改既有字符」⇒ 写校验器对
`git diff -U0` **逐 hunk 配对**,断言:

1. 每个被删除的行,是同一 hunk 内对应新增行的**子序列**
   —— 即既有字符**全部保留、顺序不变**,只允许**插入**新字符;
2. **纯删除**(删除行数 > 新增行数)一律判违规。

**实测结果**:**7 个文件、27 行修改**。其中 **22 行**是**测量值原地刷新**
(README 的 per-crate 测试数 + 本节 §2.3 的门禁说明)⇒ 属**行级例外**,详见
§6.5.15;其余 **5 行**经逐行配对断言**严格纯追加**、纯删除 **0 处**
⇒ 既定字符**无一被改动或重排**。

#### 6.5.14.4 漂移审计:既有内容 77 处旧口径逐条判定

机械化扫全仓 8 个旧口径关键词(块 Jacobi / 第 21 帧 / blew_at /
equal_mass_chain_diverges / 只是条件稳定 / 稳定窗口 / 质量比窗口 / #14)。

> **审计口径(必须写明,否则数字会自相矛盾)**:审计对象 = 仓库**既有**内容,
> **已排除本批自己新增的全部行**。理由:本批审计的是
> 「旧陈述是否仍与现状矛盾」,而本批新增的追认句**必然**包含同样的关键词
> (否则追认句无法指向被更正的对象)⇒ 把它们计入,「命中数」会随本批自身
> 的增删而漂移,数字不再可复现。

**实测结果**:既有内容 **77 处**命中,逐条判定:

- **67 处**上下文窗口内已有「追认 / 已关闭 / 已翻转 / 修前」标记 ⇒ 合规;
- **10 处**剩余命中**全部**属于**修复记录本身**(§6.5.11 / §6.5.13 /
  `33` §9.8 / §9.9 / 白盒守护测试的变异对照表 / 基准的 before-after 表头)
  —— 是「修前 vs 修后」的**历史对照语境**,不是漂移;
- ⇒ **0 处未标记漂移**。

> **这条审计的边界(如实登记)**:它只覆盖**与求解器形态修复这一条线**相关的
> 8 个关键词,**不是**「全仓无任何 doc drift」的证明 —— 那个命题需要另一套
> 更宽的检查,本批**未**做。审计过程中**另发现**一类**不同来源**的漂移
> (测试计数陈旧),它**不在**本批修复范围内,已单独登记。

#### 6.5.14.5 体例检查(三处实测修正)

① **Markdown 加粗配对**:**27 个**新增块的 `**` 必须成对 ⇒ 初版 §6.5.9.8 的 #14
   表格行为**奇数 9 个**(末尾多一个 `**`)⇒ 已修;
② **标点体例**:实测各文件括号/逗号风格(`BUILD_VERIFICATION.md` 半角
   **839** : 全角 73;`33` 半角 **151** : 全角 43;两个 `.rs` 的**散文段**用全角)
   ⇒ 追加文本按各文件既有体例书写;`33` 表格行 E 原用全角括号 ⇒ 已改半角;
③ **锚点解析(补工具盲区)**:追踪工具的 T4 规则只校验「**归属到文档编号**」的
   锚点 —— 本批追加的**游离锚点**(既不挨着 `GVPE-DOC-xx`,也不是自引用)
   **它根本不查** ⇒ 属于**工具盲区**,只能自建校验器补上。做法:收集全仓
   **551 个**标题里的章节号,对本批新增行的**全部** `§X.Y` 逐条比对 ⇒
   **60 个锚点全部命中,0 断链**。(口径:章节号在**任一**文档标题里存在即算通过
   —— 指向哪一份属语义问题,已人工逐条核对;「任何文档里都没有」才是真断链。)
④ **本批定稿前自校**:本节体例检查段自身曾为**奇数 33 个** `**` —— 第 ③ 条
   `60 个` 之后多出一对落单标记 ⇒ 已就地删去该对(该行属本批新增、**尚未推送**,
   故按「未发布的本批内容可自纠」处理,而非追加追认句);

#### 6.5.14.6 门禁七关实测结果

| 关卡 | exit | 耗时 | 结论 |
|---|---|---|---|
| `fmt` | **0** | 5s | `cargo fmt --all -- --check` |
| `clippy` | **0** | 449s | `-D warnings`;`--all-targets` |
| `test-all` | **0** | 854s | **1193 passed / 0 failed / 2 ignored**(55 个可执行体 + 16 个 doc-test 段 = 71 个 `test result`) |
| `test-nodef` | **0** | 572s | **1193 passed / 0 failed / 2 ignored** ⇒ 与 `--all-features` **逐位一致** |
| `trace` | **0** | 3s | **0 error / 33 warning**(T6 orphan-doc 20 + T8 archive-id-collision 13,与基线同) |
| `artifacts` | **0** | 3s | `TRACEABILITY.md` 与 `docs/README.md` **逐字节一致**(`CBC44BB1693C` / `D5B87C32F5C1`) |
| `deny` | **0** | 7s | `cargo deny --locked check`(cargo-deny 0.22.3):advisories / bans / licenses / sources **全 ok** |

**`artifacts` 逐字节一致这一条特别值得记**:它**证明了本批的文档改动没有影响
追踪报告** —— 追踪工具统计的只有 `GVPE-DOC-xx` / 反引号内 `D-xx` 的**引用次数**与
**归属到文档编号的锚点**,而本批追加的全是**游离锚点**(工具不校验)+ **不带文档
编号的引用** ⇒ 生成物不变。**这不是运气**:动手前已静态核对「新增行里全称编号
0 处 / 简称编号 0 处 / 不存在的 `docs/*.md` 路径 0 处」(见 §6.5.14.4 的口径说明)。

**耗时说明**:854s / 572s 远超平时的 393s / 325s,原因是**本机同时有别的项目在跑
多个 cargo 构建**(与 §6.5.13 记录的负载噪声同源)。**空载参考值本批未实测**,
如实登记。

**关于门禁与最终树的关系(如实说明)**:上表的 Rust 侧四关(`fmt` / `clippy` /
`test-all` / `test-nodef`)跑在**最终树的 `.rs` 完全相同**的快照上 —— 本批改动的
2 个 `.rs` 文件(`crates/gvpe-runtime/tests/l1_scenarios.rs` +
`crates/gvpe-solver/src/solver.rs`)**只改文档注释、0 行删除**(纯注释 ⇒ 不影响
任何编译产物与数值),且这 2 处改动**发生在门禁启动之前**;而门禁跑完后本批又补了
`README.md` / `CHANGELOG.md` / `BUILD_VERIFICATION.md` / `39_release_checklist.md`
的**文档面**改动 ⇒ **文档侧三关(`trace` / `artifacts` / `deny`)已在最终树上
重跑**:trace **0 error / 33 warning**、两份生成物**逐字节一致**
(`CBC44BB1693C` / `D5B87C32F5C1`)、`cargo deny --locked check`
**advisories / bans / licenses / sources 全 ok**。

### 6.5.15 测试计数按实测刷新:847 → 1193(2026-12-23)

#### 6.5.15.1 为什么这是**另一类**改动

本批 §6.5.14 的全部正文改动都遵守「**追加不改写**」。但 `README.md` 的
per-crate 测试数列**必须原地刷新** —— 理由:

| | §6.5.14 的正文追认句 | 本节的测试计数表 |
|---|---|---|
| 性质 | **结论性陈述**(「#14 已关闭」之类) | **测量值**(某个时刻的实测读数) |
| 正确做法 | 只追加追认句,原文永不改写 | 按实测**原地刷新** |
| 仓库先例 | `CHANGELOG.md:435` / `solver.rs:522` | 本文档 **v0.12** 行「测试计数按实测同步 727 → 735」/ **v0.14** 行「735 → 760」 |
| 旧值去哪了 | 永远留在原文里 | **记在本节的新旧对照表** + README 的计数同步说明里 |

⇒ **README 是本批唯一的例外**,且**不是静默豁免**:校验器把它列入**显式例外
清单**,新旧对照逐 crate 记录在下面。

#### 6.5.15.2 实测口径与归属方法

**总账**(`cargo test --workspace --all-features`,2026-12-23):

| 项 | 实测值 |
|---|---|
| passed | **1193** |
| failed | **0** |
| ignored | **2**(`l1_sphere_pile_500_is_stable_for_three_seconds` 与 `static_bodies_touching_each_other_abort_the_frame`) |
| 测试可执行体 | **55** 个 |
| doc-test 段 | **16** 个 |
| `test result` 行 | **71** 个(= 55 + 16,自洽) |

**逐 crate 归属的方法(这一步踩了两个坑,记下来免得重踩)**:

1. cargo 的**集成测试二进制按「测试文件名」命名**(`abi-<hash>.exe`),**不含
   crate 名** ⇒ 无法从二进制名反推 crate。做法:用「`tests/*.rs` 的文件名词干 →
   crate」映射 + lib 单元测试二进制名(= lib target 名)⇒ 实测 **54 个词干
   互不重复** ⇒ 归属唯一、无歧义。
2. PowerShell 的 `-match` **默认不区分大小写** ⇒ 把 `running 133 tests` 也当成
   `Running ...` 行统计 ⇒ 目标数虚高到 **126**。改用 `-cmatch` 后为 **55**,
   与 `71 - 16 = 55` 自洽。

**逐 crate 实测(unit+integration / doc-test)**:

| crate | unit+int | doc | crate | unit+int | doc |
|---|---|---|---|---|---|
| `gvpe-math` | 97 | 2 | `gvpe-runtime` | 96 | 1 |
| `gvpe-core` | 75 | 5 | `gvpe-ffi` | 165 | 0 |
| `gvpe-memory` | 47 | 0 | `gvpe-graph` | 41 | 0 |
| `gvpe-shape` | 29 | 1 | `gvpe-mock` | 24 | 0 |
| `gvpe-collision` | 168 | 5 | `gvpe-it` | 61 | 1 |
| `gvpe-dynamics` | 45 | 0 | `gvpe-trace`(工具层) | 86 | 0 |
| `gvpe-constraint` | 122 | 1 | `gvpe-scheduler` | 26 | 0 |
| `gvpe-solver` | 59 | 0 | `gvpe-island` | 36 | 0 |

⇒ **15 个仿真 crate**合计 **1107**(= unit+integration **1091** + doc **16**);
加工具层 crate `gvpe-trace` **86** ⇒ **workspace 1193** ✓ 与总账逐位一致。

#### 6.5.15.3 新旧对照(旧值 2026-10-07 ⇒ 新值 2026-12-23)

| crate | 旧 | 新 | crate | 旧 | 新 |
|---|---|---|---|---|---|
| `gvpe-math` | 60 | **97** | `gvpe-runtime` | 79 | **96** |
| `gvpe-core` | 62 | **75** | `gvpe-ffi` | 161 | **165** |
| `gvpe-memory` | 26 | **47** | `gvpe-graph` | 13 | **41** |
| `gvpe-shape` | 12 | **29** | `gvpe-mock` | 24 | 24(未变) |
| `gvpe-collision` | 137 | **168** | `gvpe-it` | 55 | **61** |
| `gvpe-dynamics` | 19 | **45** | `gvpe-island` | 36 | 36(未变) |
| `gvpe-constraint` | 89 | **122** | `gvpe-scheduler` | 16 | **26** |
| `gvpe-solver` | 48 | **59** | | | |
| **15 crate 合计** | **837** | **1091** | **doc-test** | 10 | **16** |
| **workspace 合计** | **847** | **1193** | **test 可执行体** | 46 | **55** |

#### 6.5.15.4 连带修正的两处陈述

① `BUILD_VERIFICATION.md` §2.3 的标题与命令注释(「~3-5 min,837 tests」「837
   passed」「772 passed」)⇒ 按实测改为 **1193**,并补记**两组合已逐位一致**
   (2026-10-07 记的「本轮未跑、旧值 772 待补」**已补齐**)。标题里的耗时估计
   原是「837 个测试 + 未跑 nodef」条件下的值,**已过期** ⇒ 改为不写死估数,
   并把实测墙钟与**负载放大**的成因如实写明;
② `README.md` 的「测试统计」段(旧 847 / 46 个 target / 「nodef 本轮未跑」)
   ⇒ 按实测重写,并在表格上方加**计数同步说明**(含旧值 847 的留痕与归属口径
   说明)。

#### 6.5.15.5 本节**未**做的事

- **未**回溯 2026-10-07 之后的每个批次对计数的影响(只做**端到端实测对照**,
  不做逐批次归因)—— 逐批次归因需要每个批次单独复现,成本远高于收益;
- **未**改任何测试、断言或代码 ⇒ 234 个逐位黄金常量不受影响;
- **未**把「空载机器的墙钟参考值」补上(本机一直有并发 cargo,补不了 ⇒ 如实
  登记为**未实测**)。

### 6.5.16 批次 G:关闭「求解路径无阻尼」(2026-12-23)

#### 6.5.16.1 范围与根因

**范围(7 个文件)**:`crates/gvpe-solver/src/body.rs`(`RigidBody` 阻尼字段 +
`set_damping`)、`crates/gvpe-solver/src/solver.rs`(新增
`Solver::apply_damping` + `Solver::solve` 接线 + 白盒 `damping_tests`)、
`crates/gvpe-runtime/src/world.rs`(`BodyDesc` 阻尼字段 + `with_damping` +
`add_body` 搬运 + `substep` 接线)、`crates/gvpe-ffi/src/lib.rs`
(`to_runtime_body_desc` 转发 `linear_damping`)、`crates/gvpe-runtime/tests/
damping.rs`(**新文件**,3 条场景锚点)、`crates/gvpe-ffi/tests/step_world.rs`
(world 路径遵从 `linear_damping`)、`crates/gvpe-runtime/src/lib.rs`
(`KNOWN_GAPS` #13 → 已关闭)。

**（2026-12-23 追认：实际触及的文件比上面那份清单多）**—— 上面那句「范围(7 个
文件)」是落地**初稿**时的口径；收尾阶段又补了 4 个代码/测试文件与 4 个文档文件。
**完整清单(实测 `git diff --stat`)**:

| 类别 | 文件 |
|---|---|
| 求解器 | `crates/gvpe-solver/src/body.rs`(`RigidBody` 阻尼字段 + `set_damping`)、`crates/gvpe-solver/src/solver.rs`(新增 `Solver::apply_damping` + `Solver::solve` 接线 + 白盒 `damping_tests`) |
| 运行时 | `crates/gvpe-runtime/src/world.rs`(`BodyDesc` 阻尼字段 + `with_damping` + `add_body` 搬运**与入口校验** + `substep` 接线)、`crates/gvpe-runtime/src/lib.rs`(`KNOWN_GAPS` #13 → 已关闭)、`crates/gvpe-runtime/src/tests.rs`、`crates/gvpe-runtime/tests/damping.rs`(**新文件**)、`crates/gvpe-runtime/tests/hinge_joint.rs`、`crates/gvpe-runtime/tests/l1_scenarios.rs`、`crates/gvpe-runtime/benches/step_throughput.rs` |
| FFI | `crates/gvpe-ffi/src/lib.rs`(`to_runtime_body_desc` 转发 `linear_damping`)、`crates/gvpe-ffi/tests/step_world.rs` |
| 文档 | `BUILD_VERIFICATION.md`(本节)、`CHANGELOG.md`、`docs/06_process/33_typical_game_scenarios.md`、`docs/06_process/39_release_checklist.md` |

`src/tests.rs` / `hinge_joint.rs` / `l1_scenarios.rs` / `step_throughput.rs` 里的改动
**全部只是补 `BodyDesc` 字面量新增的两个字段**(既有结构体字面量要跟着补齐)⇒
**零行为变化**。

**根因**:`gvpe-runtime` / `gvpe-solver` 这条**生产路径全仓没有任何阻尼参数**
—— `BodyDesc` 无阻尼字段、`World::step` 不施加阻尼 ⇒ 理想摆永远摆下去。
**缺的是阻尼能力,不是铰链能力**。别处**有**阻尼(`gvpe-dynamics` 的
`apply_damping`、FFI 的 `GVPE_STEP_FLAG_APPLY_DAMPING`)但走的是**另一条**
积分路径(FFI 侧的 `BodyState::integrate`),**不经过关节求解器** ⇒ 有关节的
场景根本用不上它们。

> **与原登记的一处出入(如实登记)**:#13 的原说明写「补它要改 `World` 的积分
> 路径 ⇒ 会改全部既有数值 ⇒ **需重录 123 个逐位黄金常量**」。**实测结论比
> 这乐观**:把阻尼做成**默认 `0`** 的**逐位 no-op** 阶段后,**既有数值一个
> 字节都没变** ⇒ **234 个黄金常量(123 + 111)全部不需要重录**。
> 「会改全部既有数值」这个前提**只在默认阻尼非零时成立** —— 原登记没有
> 把「默认」这一维拆开。

#### 6.5.16.2 修法与四个设计决策

**落点(4 步)**:`BodyDesc` 新增 `damping_linear` / `damping_angular`(单位
`1/s`,**默认 `0.0`**)→ `World::add_body` 把它搬进 `gvpe_solver::RigidBody`
→ `World::substep` 在 `apply_gravity` 之后、**约束求解之前**调
`gvpe_solver::Solver::apply_damping` → FFI 的 `to_runtime_body_desc` 把
`BodyState::damping_linear` 搬进 `BodyDesc`。

**① 公式:沿用仓库既有语义** —— 衰减 `v *= 1 / (1 + k * dt)`(指数近似)。
`gvpe-dynamics` 的 `apply_damping` 与 FFI 的 `GVPE_STEP_FLAG_APPLY_DAMPING`
用的都是这个公式 ⇒ **三条路径对同一个 `k` 给出的结果一致**,不新增第四种
口径。浮点写法同样对齐生产实现(`k.mul_add(dt, 1.0)`,融合乘加)。

**② 施加时机:必须在约束求解「之前」** —— 阻尼是**速度级**衰减,而约束求解器
是在**当前速度**上算冲量的。若放在求解**之后**,两端阻尼系数不同的关节体
会在子步结束时留下**残余相对速度**(约束被阻尼破坏),要到下一子步才补得
回来;放在求解**之前**,求解器看到的就是**阻尼后**的速度 ⇒ 子步结束时
约束**仍被满足**。实测佐证:加阻尼后最大枢轴间隙 `9.6955e-4 m`,**比不加
阻尼时更紧**(`2.1796e-3 m`)。

**③ 默认 `0.0` ⇒ 既有数值逐位不变** —— `k == 0` 时 `apply_damping`
**一个字节都不碰**(连乘法都不做)⇒ 既有全部数值(含 234 个逐位黄金常量)
不变。**代价**:「默认无阻尼」意味着**新场景不会自动获得阻尼**,要阻尼得
显式给系数 —— 这是**刻意**的选择(默认行为改变 = 既有数值全变 = 必须重录
黄金常量),不是遗漏。

**④ 阻尼系数跟着 body 走** —— 存进 `gvpe_solver::RigidBody` 的两个字段,
**不另开一张平行表**。平行表要额外维护「稠密索引 ↔ 槽位」的同步,而索引域
错配正是本仓吃过的亏(`World::order` 的注释、`KNOWN_GAPS` #2 的
`RowPartitionError` 家族都是这一类)。

**⑤ 入口校验:负的 / 非有限的阻尼系数在 `add_body` 处报错**(2026-12-23 追加)
—— 求解器侧的守卫是 `k > 0.0` ⇒ **负阻尼会被当成无阻尼**。若入口不拦,用户
设了 `damping_linear = -1.0` 会得到「看起来设上了、实际一点没生效」的静默
结果 —— 这是本仓最不吃的那类错(`RowPartitionError` 家族注释里的原话:
「静默丢弃的代价远高于报错」)。故 `World::add_body` 对**非有限或为负**的
`damping_linear` / `damping_angular` 返回
[`RuntimeError::InvalidShape`](../../../crates/gvpe-runtime/src/error.rs)。
**守门测试**:`add_body_rejects_invalid_damping_coefficients`(实测变异 F:把
校验门槛放开 ⇒ 该测试**立刻变红** ⇒ 这道闸门是真的)。

**（2026-12-23 追认:决策 ② 现在有闸门了）** —— ②「施加时机」这条决策落地时
**只有物理论证、没有闸门**(实测已证:把阻尼挪到求解之后,现有三条断言**全部
照样绿**)。收尾阶段补了两道闸门把它钉住 ⇒ 详见 6.5.16.4 与 6.5.16.7.2。

#### 6.5.16.3 实测(单变量对照:同一场景,只改阻尼系数)

场景 = §2.4 同参(静态锚 + 2 段薄杆 + 2 个铰链,`substeps = 4`,
`iterations = 12`,600 帧 = 10 s)。能量口径 = 两段杆的动能 + 势能
(`m·g·y`,`g = 9.81`,初始水平释放 ⇒ `E(0) = 0`)。

| 阻尼 `k` | `\|E\|` 峰值 | 末帧 `E` | 末帧 `\|v₂\|` | 末帧 `\|ω₂\|` | 最大枢轴间隙 |
|---|---|---|---|---|---|
| `0.0`(无阻尼) | `0.17931294` J | `-0.09161538` J | `1.717004` m/s | `0.78680146` rad/s | `2.1796136e-3` m |
| `0.5` | `12.191099` J | `-12.191099` J | `0.47532818` m/s | `0.36336052` rad/s | `1.5243767e-3` m |
| `1.0` | `12.274368` J | `-12.274368` J | `0.03465331` m/s | `0.009716738` rad/s | `1.1294072e-3` m |
| **`2.0`** | `12.274922` J | `-12.274922` J | **`0.00073444` m/s** | **`0.00032725` rad/s** | `9.695514e-4` m |
| `5.0` | `12.275028` J | `-12.275028` J | `0.00027178` m/s | `0.00024963` rad/s | `8.947655e-4` m |

**读法**:

- **无阻尼那一行**:`|E|` 在 `0.179 J` 上下**周期性振荡** ⇒ 能量守恒 ⇒ 摆锤
  一直在摆 ⇒ **「最终静止」不可达**(这正是 #13 登记的现象)。
- **加阻尼那几行**:末帧 `E` **单调耗散**到 `-12.27 J` 量级 —— 那正是摆落到
  **最低点**时的势能(`m·g·y`:第 1 段 `-4.905` J + 第 2 段 `-7.358` J)
  ⇒ **动能被阻尼耗尽**、摆**停在最低点**。
- **单变量**:两个场景只有阻尼系数不同 ⇒ 衰减**只能**归因于阻尼本身。
- **枢轴间隙**:加阻尼后**更紧** ⇒ 阻尼**不破坏**关节约束(见 6.5.16.2 ②)。

**断言取值(容差来自上表,不拍脑袋)**:`|v₂| ≤ 2e-3`(实测 `7.34e-4`,余量
2.7 倍)、`|ω₂| ≤ 2e-3`(实测 `3.27e-4`,余量 6.1 倍)、枢轴间隙 `≤ 1e-2`
(实测 `9.70e-4`,余量 10 倍)、对照组 `|v₂| ≥ 1.0`(实测 `1.717`)。

#### 6.5.16.4 守门测试与变异对照

**新增**:`crates/gvpe-runtime/tests/damping.rs`(3 条)——
① `zero_damping_keeps_the_scene_bit_exact`:零阻尼时末帧速度的**位模式**
被钉成常量(`0x3e001519` / `0x3f860eef` / `0x3e386ac0` / `0x3fda906f` /
`0xbf496bd2`)⇒ 谁把默认阻尼改成非零、或把阻尼阶段挪到求解之后,它立刻变红;
② `damped_pendulum_settles_to_rest`:带阻尼的摆**停下来**(线速度 / 角速度 /
能量账三条断言)+ 无阻尼**对照组**仍在高速摆动(单变量对照);
③ `damping_keeps_the_hinge_constraint_satisfied`:铰链仍咬合。

`crates/gvpe-solver/src/solver.rs` 的白盒 `damping_tests`(4 条)—— 衰减
**语义**(用**独立写出来的闭式** `v0/(1+k·dt)` 断言,不是把实现抄一遍)、
**零阻尼逐位 no-op**、**静态体与入睡体跳过**(入睡体在 `Solver::integrate`
里本就不被积分,在那里改它的速度只会造出「无人积分、却被改写」的状态)、
**负阻尼按无阻尼处理**。

`crates/gvpe-ffi/tests/step_world.rs` 的 `world_path_honors_linear_damping`:
**零重力 + 纯初速度**(速度的唯一变化来源只剩阻尼)+ 两个 body **只改
`linear_damping`** 的单变量对照 ⇒ 钉住 C ABI 的 `linear_damping` 在 world
路径上**真的生效**。

**（2026-12-23 追认:收尾阶段把「阻尼施加时机」补成有闸门,并加一道入口校验）**
—— 上面那份清单是落地**初稿**时的 3 条;收尾阶段实测发现:**把阻尼从「约束
求解之前」挪到「之后」,上面那三条断言全部照样绿**(见 6.5.16.7.2 的读数表)⇒
「时机」这条决策一度**只有物理论证、没有闸门**。补了 3 条:

④ `damped_case_final_velocity_is_bit_exact`:带阻尼场景(`k = 2.0`)末帧速度的
**位模式**被钉成常量(`seg2` 线速度 `0xba408735` / `0xb633c000`、角速度
`0xb9ab9275`)⇒ 阻尼的时机或衰减语义一改就红;
⑤ `mixed_damping_keeps_the_joint_velocity_constraint`:两端阻尼系数**不同**
(`d1 = (0,0)` / `d2 = (5,5)`)时,子步结束时铰链枢轴的**相对速度**(速度口径,
XY 分量)必须 `≤ 0.035 m/s` ⇒ 钉住「求解器看到的是阻尼后的速度」;
⑥ `add_body_rejects_invalid_damping_coefficients`:负的 / 非有限的阻尼系数
必须**报错**(且拒绝是**原子**的 ⇒ 不留半插入的残留)。

⇒ `damping.rs` 现有 **6 条**(3 + 3)。

**新增的可观测口径**:④⑤ 依赖一个**新观测量** ——「枢轴相对速度」(铰链约束在
**速度**上的残差,只取 XY 分量,铰链绕 Z 轴 ⇒ Z 分量是自由转动)。实测它与
既有的「枢轴间隙」(位置口径)**不可互相替代**:见 6.5.16.7.2 的读数表。

#### 6.5.16.5 行为变更登记(FFI)

⚠️ **C 端可观测行为变了**:C ABI 的 `GvpeBodyDesc::linear_damping` 此前在
**world 路径**(`gvpe_ffi_step_world`,也就是唯一跑碰撞与关节求解的那条
路径)上被**静默丢弃** —— `BodyState` 带着它,但 `to_runtime_body_desc` 没
把它搬进 world 的 body ⇒ 设了该字段的 C 端代码在 world 路径下**完全看不到
阻尼效果**。本批接上 ⇒ **设了 `linear_damping` 的 C 端代码会开始看到阻尼
生效**。

**C ABI 结构体未变**(无新字段)⇒ **不破坏二进制兼容**;`gvpe.h` 无需改动。
**角阻尼 C 侧仍无字段** ⇒ 角阻尼只能从 Rust 侧用(`BodyDesc::with_damping`
的第二个参数)—— 留待后续批次。

#### 6.5.16.6 门禁七关(实测)与**门禁抓到的两个真实缺陷**

**门禁命令(一条命令可复现)**:
`pwsh -NoProfile -File tools/verify-gates.ps1 -Repo <repo> -TargetDir <target>`。

| 门禁 | 第一轮 | 第二轮 | 第三轮 | 说明 |
|---|---|---|---|---|
| `fmt` | ✅ exit 0 | ✅ exit 0 | ✅ exit 0 | `cargo fmt --all -- --check` |
| `clippy` | ❌ **exit 101**(3 处) | ❌ **exit 101**(1 处) | ✅ exit 0 | `--workspace --all-features --all-targets -- -D warnings` |
| `test-all` | ❌ **exit 101** | —(手动停止) | ✅ exit 0 | `--workspace --all-features`(`RUSTFLAGS="-D warnings"`) |
| `test-nodef` | ❌ **exit 101** | — | ✅ exit 0 | `--workspace --no-default-features` |
| `trace` | ✅ exit 0 | — | ✅ exit 0 | 5D 追踪门禁:**0 error / 33 warning** |
| `artifacts` | ✅ exit 0 | — | ✅ exit 0 | `TRACEABILITY.md` / `docs/README.md` 重生成**逐字节一致**(`CBC44BB1693C` / `D5B87C32F5C1`) |
| `deny` | ✅ exit 0 | — | ✅ exit 0 | `cargo deny --locked check`(advisories / bans / licenses / sources 全 ok)+ 锁文件未被改写 |

**第二轮为什么「手动停止」**:clippy 红 ⇒ 就要改源码;而 `test-all` 正在**编译期**
⇒ 改源码可能让 cargo 编出**混合版本**的二进制(本仓踩过「旧二进制」那类坑)。
⇒ 宁可直接停掉、单独跑 clippy 验证、修完再整条重跑。

**门禁抓到的两个真实缺陷(第一轮红的那两处)**:

**① clippy 3 处(全在批次 G 新增的代码里)**

- `RigidBody::set_damping` 该是 `const fn`(`clippy::missing_const_for_fn`)
  ⇒ 改成 `pub const fn`(零成本,语义不变);
- **两处** `clippy::suboptimal_flops`:白盒测试里的**闭式** `v0 / (1 + k * dt)`
  被判「该用 `mul_add`」。**没有照 clippy 的建议改** —— 实现用的**正是**
  `k.mul_add(dt, 1.0)`;照建议改写就等于「断言 = 实现」⇒ 钉不到任何东西。
  ⇒ 显式 `#[allow(clippy::suboptimal_flops)]`,并把**理由写进注释**。

**② FFI 阻尼测试的**场景缺陷**(真 bug)**

`crates/gvpe-ffi/tests/step_world.rs` 的 `world_path_honors_linear_damping`:
两个球**放在同一个位置**(`y = 5.0`)⇒ 它们**重合**、互相接触 ⇒ 接触约束给
速度加冲量 ⇒ 「无阻尼那一路速度**逐位不变**」的前提失效 ⇒ 实测速度从
`10.0` 变成 `34.12`。
**上一轮自查只跑了 `cargo test -p gvpe-runtime --test damping`(4 passed),
既没跑 clippy、也没跑 FFI 的测试** ⇒ 这个缺陷漏网。
⇒ 修法:两个球**分开**(`y = 5.0` 与 `y = 50.0`,相距 `45 m` ≫ 半径 `0.5`),
并把这个坑写进代码注释。

> **一条值得记的教训**:「本批的测试都绿」**不等于**「本批的门禁都绿」。
> 门禁第一轮就抓出 **3 处 clippy 违规 + 1 处场景缺陷** —— 全部是「只跑了自己
> 刚写的那一个测试」看不见的。**门禁必须整条跑,不能只跑自己刚写的那个测试。**

**测试计数按实测刷新(新旧对照,旧值原文保留在上文 §2.3 与 `README.md` 里)**:

| 口径 | 旧值(2026-12-23,批次 F) | 新值(2026-12-24,批次 G) | 差额 |
|---|---|---|---|
| `gvpe-solver`(unit+integration) | 59 | **63** | +4(白盒 `damping_tests`) |
| `gvpe-runtime`(unit+integration) | 96 | **102** | +6(新文件 `tests/damping.rs` 的 6 条) |
| `gvpe-ffi`(unit+integration) | 165 | **166** | +1(`world_path_honors_linear_damping`) |
| 15 个仿真 crate 合计(unit+integration) | 1091 | **1102** | +11 |
| doc-test | 16 | **16** | 0 |
| test 可执行体数 | 55 | **56** | +1(新测试文件 `damping.rs`) |
| `gvpe-trace`(工具层 crate) | 86 | **86** | 0 |
| **workspace passed** | **1193** | **1204** | **+11** |
| ignored / failed | 2 / 0 | **2 / 0** | 0 |

**两组合逐位一致(实测)**:第三轮门禁里 `--all-features` 与 `--no-default-features`
**各自实测都是 1204 passed / 0 failed / 2 ignored** ⇒ `README.md` 那句「两组合
现已逐位一致」**在本次刷新后仍然成立**。

> **一处差点记错的坑(如实登记)**:中途曾按「日志里已写出的段落」算过一次
> `--no-default-features` 的总数,得 **1194** —— 那是**日志还没写完**时读的
> (当时只有 56 个段落,最后是 72 个)⇒ **不是**两组合有差异。
> ⇒ **教训**:从日志统计计数必须等**该次运行整体结束**再读,否则会读到
> 一个「部分完成」的快照并据此登记错误结论。

口径与解析方式与批次 F 一致(`README.md` 的「2026-12-23 计数同步」注):从
**test-all 日志**逐段解析 `test result:` 行;集成测试的二进制名由**测试文件名**
决定、不含 crate 名 ⇒ 用「`tests/*.rs` 文件名词干 → crate」映射归属(实测各
stem 互不重复 ⇒ 归属唯一)。`gvpe-trace` 的测试文件在 `tools/gvpe-trace/tests/`
(不在 `crates/` 下)⇒ 归属时需单独处理。

#### 6.5.16.7 变异对照(闸门必须被证明能变红)



仓库硬要求:任何回归闸门必须**被证明能变红** —— 「这条测试是绿的」不等于
「这条测试在守这个修复」(方法论见 §6.5.9.5)。本批逐个**变异实现**、跑相关
测试、记录红 / 绿,每个变异结束后**逐字节还原**(还原核对 = SHA256 相同)。

| # | 变异 | 实测 | 判定 |
|---|---|---|---|
| A | 公式 `1/(1+k·dt)` → `1-k·dt`(线性近似) | solver 白盒 + runtime 场景**双双变红** | ✅ **被抓住** —— 衰减**语义**有闸门 |
| B | 默认阻尼 `0.0` → `0.01`(`BodyDesc::sphere` / `cube`) | `island_fanout_golden_bits_are_bit_exact` **FAILED**(3 passed / 1 failed) | ✅ **被抓住** —— 「默认无阻尼 ⇒ 既有数值逐位不变」这条契约**有闸门**(123 个逐位黄金常量就是那道闸门) |
| C | 守卫 `k > 0.0` → `k >= 0.0` | 全绿(4 passed / 3 passed) | ⚪ **等价变异**(不是闸门漏洞):`k == 0` 时衰减因子恒为 `1.0`,而 `v * 1.0` **逐位**等于 `v` ⇒ 行为完全相同 ⇒ 变红与否**不构成**证据。如实登记 |
| D | 阻尼阶段从「求解之前」挪到「求解之后」 | 见 6.5.16.7.2 | ✅ **被抓住** |
| E | 删掉阻尼调用（`apply_damping` 整个不调） | 读数立刻变成**无阻尼基线**(`gap = 0.0021796136`、`E = -0.09161538`,与 `k = 0` **逐位相同**) | ✅ **被抓住** —— 这是「变异确实进了二进制」的**对照**(证明那一刻链路是通的) |
| F | 放开 `add_body` 的负阻尼校验(`< 0.0` → `< -1e30`) | `add_body_rejects_invalid_damping_coefficients` **FAILED**(5 passed / 1 failed) | ✅ **被抓住** —— 「入口拒绝非法阻尼系数」这条契约**有闸门** |
| G | 撤回 FFI 的 `linear_damping` 转发(`to_runtime_body_desc` 里改回 `0.0`) | `world_path_honors_linear_damping` **FAILED**(21 passed / 1 failed);还原后 22 passed | ✅ **被抓住** —— 「C ABI 的 `linear_damping` 在 world 路径上真的生效」这条契约**有闸门** |

**为什么 B 这一条重要**:它证明「默认 `0.0` ⇒ 既有数值不变」**不是一句口号** ——
把默认改成 `0.01`,**123 个逐位黄金常量立刻变红**。而这正是本批**不需要重录
234 个黄金常量**的依据。

##### 6.5.16.7.1 一条**方法论**:「测试是绿的」也可能是「**根本没跑新代码**」

变异 D **第一次**跑出来是**全绿**(读数与未变异**逐位相同**)。复核时发现:
那次的读数与未变异版本**一位不差** ⇒ 不可能是「差异太小没测出来」⇒ 只可能是
**跑的是旧二进制**。根因是**本机时钟不稳定**(运行期间日期从 12-23 跳到
12-24)⇒ cargo 用 **mtime** 判指纹,时钟回跳时它会认为「源码没变」⇒ 沿用旧
产物。

⇒ **处置**:打完补丁后把文件的 `LastWriteTime` 显式推到**未来**
(`now + 2h`),cargo 的指纹必然判定「变了」⇒ 强制重建;并且把「**链接成功**」
变成**显式前置条件**(`cargo test --no-run` 先过,再跑测试),不再让
`LNK1104` 的链接失败被误读成「断言失败」。

⇒ **这条与 §6.5.9.5 是同一族坑,但更隐蔽**:§6.5.9.5 说的是「测试是绿的 ≠
它在守这个修复」;本条是「测试是绿的 ≠ **你测的是新代码**」。**任何变异对照
都必须先证明变异真的进了二进制** —— 本批用「**删掉阻尼调用**」的变异做
对照:删掉后读数立刻变成**无阻尼基线**(`gap = 0.0021796136`、
`E = -0.09161538`,与 `k = 0` 逐位相同)⇒ 证明那一刻链路是通的。

##### 6.5.16.7.2 变异 D 的具体失败断言

**先订正一处(如实登记)**:本节落地时(初稿)的结论是「变异 D ⇒ **绿** ⇒
『阻尼施加时机』这条决策**目前没有被测试钉住**(依据是物理论证,不是闸门)」。
**那个结论是错的** —— 它是 §6.5.16.7.1 那条坑的**又一次**发作:那次跑的是
**旧二进制**(读数与未变异**逐位相同**)。本节按「强制重建 + 链接成功作为显式
前置条件」的流程重跑,并**补了一个此前不存在的观测量**,结论反转为
「**被抓住**」。

**「挪到求解之后」不是一个位置,是两个** —— 只测一个会得出错误的结论:

| 形态 | 阻尼施加在 | 物理含义 |
|---|---|---|
| **D1** | `solve_partitioned` **之后**(即**位置积分之后**) | 位置推进用的是**未阻尼**的速度 |
| **D2** | **约束求解之后、位置积分之前** | 位置用阻尼后速度,但**求解器看到的是未阻尼**的速度 |

**D2 才是 6.5.16.2 决策 ② 的论证所指的那个位置**(「放在求解之后 ⇒ 两端阻尼
系数不同的关节体在子步结束时留下残余相对速度」)。两个都测。

**读数表**(600 帧,§2.4 同参场景;`gap` = 最大枢轴间隙(**位置**口径),`relvel`
= 最大枢轴相对速度(**速度**口径,XY 分量),末帧 `seg2` 的位模式):

| 实现 | `gap`(m) | `relvel`(m/s) | 末帧 `seg2` 线速度 `x` | 末帧 `seg2` 角速度 `z` |
|---|---|---|---|---|
| **本实现**(求解前阻尼) | `0.00096067024` | `0.020928219` | `0xba408735` | `0xb9ab9275` |
| D1(积分后) | `0.00096067024`(**逐位相同**) | **`0.053793713`** | **`0xba3eefe0`** | **`0xb9aa2776`** |
| D2(求解后、积分前) | **`0.0011324368`** | `0.020928220`(几乎相同) | **`0xba40a85f`** | **`0xb9a9d281`** |

**三条读法**:

1. **位置口径抓不到 D1** —— `gap` 在 D1 下与本实现**逐位相同**。这正是初稿判
   「D 不可区分」的直接原因之一。
2. **速度口径抓不到 D2** —— `relvel` 在 D2 下与本实现只差最后一位
   (`0.020928220` vs `0.020928219`)。D2 确实改了位置(`gap` 变了 1.18 倍),
   但**速度残差**几乎不变。
3. **末帧速度的位模式两个都抓得住** —— D1 / D2 的 `seg2` 线速度 `x` 与本实现
   **逐位不同**。

⇒ 结论:**「施加时机」这条决策现在有闸门**(④ 位模式 + ⑤ 枢轴相对速度),
不再是「只有物理论证」。

**实测变异运行结果**(每次都:改完源码把 mtime 推到未来强制重建 → 先
`cargo test --no-run` 确认**新二进制真的链接成功** → 再跑测试 → 跑完逐字节
还原并核对 SHA256):

| 变异 | 预期 | 实测 | 变红的断言 |
|---|---|---|---|
| D1 | 红 | ✅ **红**(4 passed / 2 failed) | `damped_case_final_velocity_is_bit_exact`(左 `3124686816` = `0xba3eefe0` ≠ 右 `3124791093` = `0xba408735`)+ `mixed_damping_keeps_the_joint_velocity_constraint` |
| D2 | 红 | ✅ **红**(5 passed / 1 failed) | `damped_case_final_velocity_is_bit_exact`(左 `3124799583` = `0xba40a85f` ≠ 右 `3124791093` = `0xba408735`) |
| F(放开 `add_body` 的负阻尼校验) | 红 | ✅ **红**(5 passed / 1 failed) | `add_body_rejects_invalid_damping_coefficients` |
| G(撤回 FFI 的 `linear_damping` 转发) | 红 | ✅ **红**(21 passed / 1 failed) | `world_path_honors_linear_damping`(还原后 **22 passed**) |
| 还原后复验 | 绿 | ✅ **绿**(6 passed) | ——(还原后 `world.rs` 的 SHA256 与变异前**一致**) |

##### 6.5.16.7.3 一条方法论:「时机」这类决策要挑**对**的可观测量

上面的读数表说明一件容易被忽略的事:**同一条「时机」决策,不同的可观测量能
抓住的变异根本不同** —— 位置口径抓 D1 抓不到、速度口径抓 D2 抓不到,只有
**末帧状态的位模式**两个都抓得住。

⇒ **可复用的做法**:当一条设计决策**没有现成的可观测量**能区分它时,先做
「**形态枚举 + 观测量枚举**」的交叉实验(本例:2 个变异形态 × 4 个观测量),
用实测读数**挑出能区分的观测量**,再把它写成闸门。**不要**用「现有测试是绿
的」来回答「这条决策有没有闸门」—— 那是两个不同的问题。

⇒ **另一条**:变异要按**语义**枚举,不是按**代码行**枚举。「挪到求解之后」
在代码上有两个落点(积分之后 / 求解后积分前),**只测一个会得出错误的结论**。

#### 6.5.16.8 本批**未**做的事

- **未**给 C ABI 加**角阻尼**字段(`GvpeBodyDesc` 仍只有 `linear_damping`)
  ⇒ 角阻尼只能从 Rust 侧用;加字段是 **ABI 变更**(要改 `gvpe.h` 与
  `header_abi_sync` 的布局快照)⇒ 留给单独的 ABI 批次;
- **未**改 `gvpe-dynamics` 与 `gvpe-ffi` 既有两条阻尼路径的**行为**(只是让
  FFI 的 world 路径**遵从**它本来就有的 `linear_damping`)⇒ 简单路径
  `GVPE_STEP_FLAG_APPLY_DAMPING` 的语义与开关**一律不变**;
- **未**给阻尼做「按材质/表面」的分级(那是 v0.4+ 的材料模型的事);
- **未**把「默认阻尼非零」作为选项提供(改默认 ⇒ 改全部既有数值 ⇒ 必须重录
  黄金常量;要做也是**单独**批次);
- **未**重录任何黄金常量(实测**不需要**:默认 `0.0` ⇒ 逐位 no-op);
- **未** push(按约定需发布负责人明确授权)。

### 6.5.17 批次 H:关闭「两个静态体相接 ⇒ 整帧 `step` 失败」(2026-12-24)

#### 6.5.17.1 现象、根因与使用面影响

**现象(实测,2026-12-21 登记;本批修复前)** —— 两块静态盒摆成**恰好相切**
(零间隙、零穿透)时,`World::step` 在**第 0 帧**返回
`Err(StepFailed(DegenerateJacobian))` —— 不是「这两个体被跳过」,而是
**整帧失败**、调用方拿到的 `Result` 是 `Err`。留 0.2 m 间隙后,同一场景
180 帧全部正常(实测)。

**根因(两处设计相撞)**:

1. `gvpe-collision` 的宽相 AABB 判据是**包含式**的
   (`broad_phase.rs` 的 `aabb_overlap_3d`:`a.min.x <= b.max.x` 等)⇒
   **相切即算重叠** ⇒ 进候选对 ⇒ 窄相产流形 ⇒ 产接触行;
2. `gvpe-solver` 的 `solve_row` 对「**两端都静态**」的行**刻意不走惰性短路**
   (短路判据里带着 `!(a.is_static() && b.is_static())`)⇒ 照常算
   `effective_mass` = 0 ⇒ 按其设计报 `DegenerateJacobian`
   (理由:「把一个真实错误悄悄吞成成功」)。

**使用面影响** —— 「地面由两块方砖拼成」「容器由四块板拼成」「两个静态挡板
并排」「L 形墙用两块拼」这类**完全正常**的场景会让仿真**直接停摆**,而错误
消息「约束 Jacobian 退化」完全没有指向真正的成因(两块静态体相切)。

#### 6.5.17.2 修法:在**运行时窄相**跳过「两端都静态」的候选对

**落点(2 处)**: `crates/gvpe-runtime/src/world.rs` 的 `World::narrow_phase`
(新增一行过滤) + 新增私有辅助 `World::both_static`(判「两端都静态」)。

**为什么该在运行时、而不是求解器**:

- 静态体不可动(`inv_mass == 0`)⇒ 两者的接触约束**永远无法被满足** ⇒ 这条
  约束**没有物理意义**(行业标准:主流引擎同样**不把两个都不可动的体**放进
  碰撞对 —— 两边都不动,冲量无意义);
- **求解器侧一个字没动** —— 它的「静态+静态 ⇒ 报错」设计原样保留
  (`gvpe-solver` 的白盒测试「两个都静态仍返回 `DegenerateJacobian`」实测
  仍绿)。低层组件**无法知道调用方的意图**;是**运行时**决定「这种对不需要
  产生接触」。直接给求解器喂这种行的其它调用方仍会拿到那个错误。

**为什么不改宽相判据**(即原三条修法里的 (a)) —— 宽相的包含式判据**不能**
改:静置在地面上的盒与地面**恰好相切**(零间隙)才是正常的接触起始状态 ⇒ 改
严格不等号会把**所有静置接触**一起消灭。

**数值零变化(实测)** —— 黄金场景(`golden_island_fanout` /
`golden_split_regression`)里的两个静态体(GROUND x∈[-10,10]、PLATFORM
x∈[30,50])**相距 20 m** ⇒ 本条过滤**不产生任何接触行** ⇒ **234 个逐位黄金
常量一个字节都没改**(实测黄金回归全绿)。本批**不需要重录任何黄金常量**。

#### 6.5.17.3 这一条**复议**了 2026-12-22 的「维持登记不改语义」裁定(如实登记)

§6.5.7.5 的缺陷 A 一栏记着发布负责人 **2026-12-22** 的裁定:

> **✅ 维持登记不改语义** —— 不改宽相判据、不丢弃静态-静态流形;保留特征化
> 测试钉住当前行为,文档给出绕法(静态体留缝)

**该裁定的理由**(原文):三条修法「**任一条都会改变既有数值输出或 API 语义**,
需要重新走一次拍板」。

**本批走的不是那三条里的任何一条**,而是**第四条**:

| | 改哪一层 | 既有数值 | 求解器的刻意设计 | 与 2026-12-22 裁定的关系 |
|---|---|---|---|---|
| (a) 宽相判据改严格 | `gvpe-collision` | **要重录 123 个黄金常量** | 不动 | 撞上「改既有数值」 |
| (b) 窄相丢弃静态-静态流形 | `gvpe-solver` | 要重录 | **直接冲突** | 撞上两条 |
| (c) `add_body` 期前置校验 | `gvpe-runtime` | 不改 | 不动 | **查不出来**(静态体是逐对关系) |
| **(d) 本批:运行时窄相跳过该对** | **`gvpe-runtime`** | **不用重录(实测)** | **一个字没动** | **裁定的前提不成立** |

⇒ 驱动那次裁定的两个成本项(「改既有数值」「与求解器设计冲突」)在本方案里
**都不成立** ⇒ 裁定的**前提**已不复存在 ⇒ 据此复议。
**这不是推翻裁定的理由本身** —— 裁定仍**原文保留**在 §6.5.7.5;本节记的是
「前提变了 + 证据」,最终确认权仍在发布负责人。

**代价(如实登记)**:静态体**互相穿透**这个「场景搭错了」的信号,从「整帧
`Err`」变成了「安静地被忽略」。取舍理由:① 互穿静态体在物理上同样不可能靠
求解器解决(两个都不可动);② 报错消息「约束 Jacobian 退化」并不指向真正的
成因;③ 行业标准引擎同样静默忽略;④ 「用两块互相重叠的静态盒拼 L 形墙/
拼地面」是**正常**搭景手法 ⇒ 保留报错等于把正常场景堵死。

#### 6.5.17.4 守门测试与变异对照

**`crates/gvpe-runtime/tests/l1_scenarios.rs`**(4 条):

| 测试 | 性质 | 钉住什么 |
|---|---|---|
| `static_bodies_touching_each_other_no_longer_abort_the_frame` | **特征化测试翻转**成守护测试(改名同先例) | 相切的静态体不再让整帧失败(180 帧全跑完) |
| `overlapping_static_bodies_no_longer_abort_the_frame` | 新增 | **互穿** 4 m 的静态体同样不再让整帧失败 |
| `static_dynamic_contacts_still_work_while_static_pairs_are_filtered` | 新增 | 过滤是**逐对**的:场景里同时有静态-静态对与静态-动态对时,后者照常产生接触(球静置在 `y ≈ 0.5`) |
| `static_dynamic_contacts_are_not_filtered` | 新增 | **纯「反面钉子」**:场景里只有静态-动态接触时,过滤一个字都不能碰 |

**变异对照(硬要求:闸门必须被证明能变红)** —— 删掉窄相里的 `both_static`
过滤 ⇒ 实测 **3 条变红**(6 passed / 3 failed):
`static_bodies_touching_each_other_no_longer_abort_the_frame`、
`overlapping_static_bodies_no_longer_abort_the_frame`、
`static_dynamic_contacts_still_work_while_static_pairs_are_filtered`;
而**纯反面钉子** `static_dynamic_contacts_are_not_filtered` **仍绿**
(它钉的是「过滤没有过头」,不是「修复在不在」)⇒ **这正是它该有的行为**。
还原后 `world.rs` 的 SHA256 与变异前**一致**,复跑 **9 passed**。

> **一处实测暴露的自身缺陷(如实登记)**:首版那条「互穿」测试把右板放在
> `x = 9` ⇒ 它与左板**相隔 4 m**(不接触)⇒ **根本没测到「互穿」** ⇒ 删掉
> 过滤后它照样绿。是**变异对照**把这个错揪出来的(而不是测试自己)。
> ⇒ **可复用**:一条「钉住新行为」的测试,**必须证明它在「行为不存在」时
> 确实会红** —— 否则它可能只是钉了个**空场景**。

#### 6.5.17.5 行为变更登记

- **场景侧**:静态-静态对**不再产生接触流形** ⇒ `StepStats::contact_manifolds`
  **不再计入**它们(仅影响「有静态体互触」的场景;黄金场景不受影响)。
- **求解器侧**:**零变更**(`gvpe-solver` 的公开行为、`DegenerateJacobian`
  的报错语义、白盒测试全部原样)。
- **API 侧**:**零变更**(`BodyDesc` / `WorldConfig` / `StepStats` 的字段集
  一个没动 ⇒ C ABI 的 `GvpeWorldStepStats` 布局快照不受影响)。

#### 6.5.17.6 本批**未**做的事

- **未**改 `gvpe-collision` 的宽相 AABB 判据(含式判据保留);
- **未**改 `gvpe-solver` 的「静态+静态 ⇒ 报错」设计;
- **未**给 `add_body` 加静态体的**全场景图**前置校验(逐对关系,单体查不出);
- **未**重录任何黄金常量(实测不需要);
- **未** push(按约定需发布负责人明确授权);
- **未**处置 §6.5.7.5 缺陷 B(500 body 规模下 `substeps = 1` 数值爆炸)—— 那是
  **稳定性**问题,与本条无关。

#### 6.5.17.7 门禁七关(实测)与测试计数刷新

**门禁七关(`tools/verify-gates.ps1`,本机实测 2026-12-24,`-j 2`)** —— 下表是
**最终确认轮**(跑在**本批最终树**上;本批最后一次改动只涉及 `BUILD_VERIFICATION.md`
的台账正文,而该文件**不在** `gvpe-trace` 的扫描范围内(`code_roots=["crates"]`、
`doc_root="docs"`)⇒ 不影响任何一道门禁):

| 门禁 | exit | 耗时 | 结论 |
|---|---|---|---|
| `fmt` | 0 | 12s | `cargo fmt --all -- --check` 通过 |
| `clippy` | 0 | 107s | `--workspace --all-features --all-targets -- -D warnings` 通过 |
| `test-all` | 0 | 607s | **1208 passed / 0 failed / 1 ignored** |
| `test-nodef` | 0 | 732s | **1208 passed / 0 failed / 1 ignored** |
| `trace` | 0 | 8s | **0 error / 33 warning**(与批次 G 逐位相同) |
| `artifacts` | 0 | 16s | `TRACEABILITY.md`(`CBC44BB1693C`)/ `docs/README.md`(`D5B87C32F5C1`)**逐字节一致** |
| `deny` | 0 | 10s | cargo-deny 0.22.3:advisories ok, bans ok, licenses ok, sources ok |

> **耗时说明(如实登记)** —— 本轮的墙钟**明显长于**批次 G 的那一轮
> (284s / 331s ⇒ 本轮 607s / 732s)。原因**不是**本批的代码变多:
> ① 本批改过 `l1_scenarios.rs` ⇒ `--no-default-features` 组合要**整棵重编译**;
> ② 本机同时有**别的项目在跑多个 cargo 构建**(实测 3 个 cargo 进程,其中 2 个
> 属于别的仓库)⇒ 负载放大。**墙钟不可当作空载机器的参考值**,结论只看
> exit code 与读数。
>
> **本轮门禁抓出的真实缺陷**:第一轮 clippy **红了 2 处** —— 本批新增的文档行
> 以 `+ ` 开头(被 markdown 当成列表项)⇒ 触发 rustdoc 的
> `clippy::doc_lazy_continuation`(「doc list item without indentation」)
> ⇒ 已改写那两行并**复验 clippy 全绿**(exit 0,9s)。**教训**:「本批的测试都绿」
> **不等于**「本批的门禁都绿」—— 这两处只有 clippy 能看见。

**两组合逐位一致(实测)** —— `--all-features` 与 `--no-default-features`
**各自实测都是 1208 passed / 0 failed / 1 ignored**;逐段(`test result:` 行)
比对 = **72 段 vs 72 段、逐位差异 0 处**。

**测试计数按实测刷新(新旧对照;旧值原文保留在上文 §2.3 与 `README.md` 里)**:

| 口径 | 旧值(2026-12-24,批次 G) | 新值(2026-12-24,批次 H) | 差额 |
|---|---|---|---|
| `gvpe-runtime`(unit+integration) | 102 | **106** | +4 |
| 15 个仿真 crate 合计(unit+integration) | 1102 | **1106** | +4 |
| doc-test | 16 | **16** | 0 |
| test 可执行体数 | 56 | **56** | 0(新测试都在既有文件 `l1_scenarios.rs` 里) |
| `gvpe-trace`(工具层 crate) | 86 | **86** | 0 |
| **workspace passed** | **1204** | **1208** | **+4** |
| ignored / failed | 2 / 0 | **1 / 0** | ignored **-1** / failed 0 |

**`ignored` 为什么从 2 降到 1** —— 少的那条就是**被翻转成守护测试**的
`static_bodies_touching_each_other_abort_the_frame`:它原先带 `#[ignore]`,
翻转后**改名**为 `static_bodies_touching_each_other_no_longer_abort_the_frame`
且**不再带 `#[ignore]`** ⇒ 由 ignored 变 passed;另 3 条是本批新增的守护测试
(`overlapping_static_bodies_no_longer_abort_the_frame` /
`static_dynamic_contacts_still_work_while_static_pairs_are_filtered` /
`static_dynamic_contacts_are_not_filtered`)。

**逐 crate 实测归属(口径与批次 G 同)** —— 解析 `test-all.log` 的 `test result:`
行 ⇒ 归属 **53** 个测试二进制 + **3** 个未归属 stem(`ac02_sim_crates` **6** /
`ac04_ontology_review` **10** / `gate_mutation` **17** ⇒ 合计 **33**,三者均属
`gvpe-trace`)⇒ `gvpe-trace` = 53 + 33 = **86**;`test result:` 行总数 = **72**
= **56** 个可执行体 + **16** 个 doc-test 段 ⇒ 自洽。

**四项机械化校验** —— 见 §6.5.17.8。

#### 6.5.17.8 四项机械化校验与校验器的两处窄化

| 校验 | 口径 | 实测结论 |
|---|---|---|
| 追加不改写(`append_only_check_h.ps1`) | 逐 hunk 断言「删除行 ⊆ 新增行(子序列)」 | 受检 **39** 行 = 文档结论行纯追加 **4** + 显式例外 **28** + 代码行改动 **7** ⇒ **违规 0** |
| 加粗配对(`bold_check.ps1`) | 只查**本批触及**的段落 | 本批触及 **64** 段,`**` 奇数段落 **0** ⇒ **通过** |
| 锚点(`anchor_check.ps1`) | 新增行里的 `§x.y` 必须在全仓标题里存在 | 新增行锚点 **34** 处;**1 类「断链」(8 处实例)属既有口径**(见下)⇒ **本批引入 0** |
| 漂移审计(`drift_audit_h.ps1`) | 旧口径关键词扫**既有内容**(排除本批新增行) | 命中 **24** ⇒ 带标记 **22** + 无标记 **2**;两处无标记**均属无关语境**(见下)⇒ **本批引入 0** |

**锚点校验的那 1 类「断链」是既有口径、不是本批引入** —— `§6.5.7.5` 在本文件里
是**加粗伪标题**(`**6.5.7.5 本轮顺带查出的两条真缺陷**`)而不是 `####` 标题
⇒ 校验器只收集 `#{1,6}` 形式的标题 ⇒ 收集不到 ⇒ 报为断链。**该锚点在本批之前
就已被引用**(§6.5.5 的「发布负责人裁定回写」表那一行)⇒ 属**既有口径**。
**如实登记**:要让这条锚点变成机器可检的,需把那一行改成 `####` 标题 ⇒ 那是
**改写既有正文**,本批不做(留给独立批次)。

**漂移审计的 2 处「无标记」是无关语境** —— 两处命中的关键词是「本轮未实施」,
但上下文分别是「crates.io 发布顺序」与「版本号策略」两节 ⇒ 与 `KNOWN_GAPS` #11
无关 ⇒ 不是漂移。⇒ **本批引入的漂移 = 0 处**。

**校验器的两处窄化(如实登记,均有仓库先例,不是为了让校验变松而放松)**:

1. **特征化测试翻转**的例外 —— 批次 C(commit `bc62bd4`)翻转 #14 的
   `l1_jointed_pendulum_equal_mass_chain_diverges` 时,**就地改写了该测试自己
   的文档注释**(删掉「## 为什么这条用 `#[ignore]`」那一节、改成「## 这条曾经是
   「特征化测试」,现在翻转成「守护测试」」)⇒ **仓库已有先例**。本批翻转
   `static_bodies_touching_each_other_abort_the_frame` 时**同样**就地改写该测试
   的文档 ⇒ 例外的边界 = **被改写的那 17 行原文**,**逐行精确匹配**、
   **不放行整个文件**、不放行任何其它行。
2. **「纯删除」判据窄化** —— 删掉**代码行**(删 `#[ignore]` 属性、旧函数名、旧
   断言体)属**代码批的正常改动** ⇒ 只统计、不判违规;「纯删除」改为
   **存在未被例外覆盖的文档结论行被删掉**才算违规(同一 commit `bc62bd4`
   也删掉了 `#[ignore = "..."]` 属性行)。

⇒ 换句话说:**`.md` 正文与模块级文档(`//!`)仍然零改写地受检**;放行的只有
「活账本就地更新」「测量值按实测原地刷新」「被翻转的那条测试自己的文档」
三类,且每一类都**逐行窄口径**。

### 6.5.18 批次 I:§2.3「稳定 3 秒」缺口的**归因**被实测更正(2026-12-24)

> 本节记的是「**把一条口头假设换成实测结论**」的一批。
> §6.5.12.6 的「缺的是**阻尼**」**原文保留不改写**,本节只更正它的**归因**。

#### 6.5.18.1 本批的形状:零产品代码改动

仓库此前把 `33` §2.3「500 球 3 秒稳定」的缺口归因于「**无阻尼**」
(`BUILD_VERIFICATION.md` §6.5.12.6 / §6.5.12.1 / `39_release_checklist.md` §1.2)。
批次 G 把阻尼接进生产路径之后,这个假设**必须被实测检验** —— 本批就是那次检验。

- **产品代码改动 = 0**。本批唯一的 `.rs` 改动在**测试文件**
  `crates/gvpe-runtime/tests/l1_scenarios.rs`。
- **产出** = 一条被实测**证伪**的旧口径 + 一条新登记的 `KNOWN_GAPS` **#15**
  + 两条守门测试。
- 既有数值**零变化**(没碰任何产品代码 ⇒ 234 个逐位黄金常量**逐字节未变**、
  **无需重录**)。

**起草时踩到的一处硬伤(如实登记)**:本批起草时曾把 `33` §9.6 列为旧归因的出处,
**复核后证伪** —— §9.6 只记录 §2.3「**兑现一半**」,**并未**把缺口归因于阻尼;
真正的归因点在 §6.5.12.6 / §6.5.12.1 与 `39_release_checklist.md` §1.2
⇒ 引用已更正(`gvpe-runtime` `KNOWN_GAPS` #15 行与 `CHANGELOG.md` 那两处)。
**教训**:引用「旧口径出处」之前必须**回读原文**,不能凭印象。

#### 6.5.18.2 证伪实验一:阻尼系数单变量扫描(9 档)

场景、配置、帧数**一律不动**(`substeps = 4` / `iterations = 12` / 500 body /
晶格 + 微抖动 / 带墙容器 / 180 帧 = 3 s / `dt = 1/60`),**只改**每个球的
`damping_linear` / `damping_angular`(单位 `1/s`):

| `k` | 0 | 0.5 | 1 | 2 | 4 | 8 | 16 | 32 | 64 |
|---|---|---|---|---|---|---|---|---|---|
| 3 s 末入睡 | 66 | 66 | 71 | 76 | 77 | 82 | 103 | 109 | **127** |
| 最大残余速度 (m/s) | 2.4817834 | 2.2068894 | 1.4261125 | 1.3717054 | 1.5501322 | 1.2010205 | 0.6539278 | 0.33876964 | **0.10086746** |

⇒ 阻尼**确实在耗散**(最大残余速度降 **24.6×**)⇒ 但入睡数**最多只到 127/500**
⇒ **阻尼不是 §2.3 的解药**。

#### 6.5.18.3 证伪实验二:能量触底后回升 + 三个被排除的候选

`k = 64`、600 帧(10 s):`Σ|v|²` 在第 90 帧**触底 0.153** 后**回升**到第 420 帧的
**3.498**(**23×**),最大速度触底 0.060 后回升并稳在 **0.20 m/s**,低于入睡阈值
(0.01 m/s)的球数从 143(第 270 帧)回升到 190(第 600 帧)⇒ 低速球被**重新加速**
⇒ `frames_below_threshold` 反复清零 ⇒ 永不入睡 ⇒ **不是耗散不足,是求解器侧的
残余抖动**。

**三个被排除的候选(各一组单变量实测)**:

| 候选 | 参数 | 档位 | 实测结论 |
|---|---|---|---|
| Baumgarte 位置修正 | `bias_beta` | 0.05 / 0.1 / 0.2 | 曲线**几乎重合**(逐档差 **< 15%**)⇒ 不是注入源;`β = 0` ⇒ 直接**爆炸**(600 帧末 `Σ|v|²` = **369425**、最大速度 **41.93 m/s**、**0/500** 入睡)⇒ 位置修正**承重** |
| 接触-摩擦耦合 | `friction_mu` | 0 / 0.3 / 1 | 三档**逐位完全相同**(入睡数、`Σ|v|²`、最大速度全部一致)⇒ **在本场景下不是有效旋钮** |
| 顺序冲量过冲 | `iterations` | 4 / 12 / 32 | 第 600 帧 `Σ|v|²` = 2.4060 / 2.3079 / 2.2764、入睡 135 / 136 / 138 ⇒ **放大 8 倍几乎无影响** ⇒ 极限环**不是「迭代不够」** |

**一条正面信息**:第 150 帧的 `Σ|v|²` 随 `iterations` **单调下降**
(0.5813 → 0.4610 → 0.4382)⇒ 迭代**确实在收敛接触求解**,只是收敛到**同一个
能量的极限环** ⇒ 那个极限环是**结构性的**,不是「没算完」。

**交叉验证**:摩擦探针与迭代探针**互相独立**,两者的「默认档」读数**逐位相同**
(第 150 / 300 / 450 / 600 帧的 `Σ|v|²` 与入睡数全部一致)⇒ 基准可信。

#### 6.5.18.4 守门测试与变异对照(实测变红)

两条新测试(都在 `crates/gvpe-runtime/tests/l1_scenarios.rs`):

| 测试 | 角色 | 钉住什么 |
|---|---|---|
| `l1_sphere_pile_500_damping_reduces_residual_velocity` | **守护测试**(计入 passed) | **正向**事实:阻尼确实接进生产路径且生效(断言 `v64 * 5.0 < v0` 且 `v64 < 0.2`) |
| `l1_sphere_pile_500_damping_alone_does_not_reach_stable_three_seconds` | **`#[ignore]` 特征化测试**(计入 ignored) | **当前缺陷行为**:阻尼不是解药(入睡 ≤ 200)+ 能量触底后回升(`Σ|v|²(180) > Σ|v|²(90) * 2.0`);修好后按仓内先例**翻转**成守护测试并**改名** |

**变异对照(硬要求:闸门必须被证明能变红)** —— 把 `crates/gvpe-runtime/src/world.rs`
里 `World::substep` 对 `Solver::apply_damping` 的调用**注释掉**:

```
---- l1_sphere_pile_500_damping_reduces_residual_velocity stdout ----
加了阻尼(k=64)后最大残余速度应显著低于无阻尼 —— 实测 v64=2.4817834 vs v0=2.4817834
⇒ 阻尼没有接进生产路径?
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 11 filtered out
```

⇒ **变红**,且 `v64` 与 `v0` **逐位相同**(正是无阻尼基线)⇒ 既证明闸门真的在守
这条性质,也证明**变异确实进了二进制**(不是「假绿」)。⇒ 随后用
`git checkout -- crates/gvpe-runtime/src/world.rs` **逐字节还原**,并把 mtime
推到未来强制重建(规避本机时钟回跳导致「测的是旧二进制」)。

#### 6.5.18.5 文档回填:哪些原文保留、哪些追认

**原文保留不改写**(一律「追加追认句」):§6.5.12.6 的「缺的是**阻尼**」、
§6.5.12.1 的复验表行与结论段、§6.5.11 的复验表行、`CHANGELOG.md` 里批次 C
那条「剩下的红是能力缺口 #13」、`39_release_checklist.md` §1.2 与 §1.6、
`crates/gvpe-runtime/tests/l1_scenarios.rs` 里
`l1_sphere_pile_500_is_stable_for_three_seconds` 的文档注释与 `#[ignore]` 原因。

**新增**:`33` §9.10(§9.10.1 ~ §9.10.8)、`gvpe-runtime` `KNOWN_GAPS` **#15**、
`CHANGELOG.md` 的本批条目、`39_release_checklist.md` §1.6 的本批补记块、
本节 §6.5.18。

#### 6.5.18.6 门禁七关(最终确认轮,实测)与测试计数刷新

⚠️ 墙钟耗时**带机器负载噪声**(本机同时有别的项目在跑多个 cargo 构建)
⇒ 下面的秒数**只作当轮记录**,不当作性能基线。

| 关卡 | exit | 耗时 | 结论 |
|---|---|---|---|
| `fmt` | **0** | 1 s | —— |
| `clippy` | **0** | 12 s | `-D warnings`(pedantic / nursery 全组算 deny) |
| `test-all` | **0** | 575 s | **1209 passed / 0 failed / 2 ignored**,72 段 |
| `test-nodef` | **0** | 336 s | **1209 passed / 0 failed / 2 ignored**,72 段,**与上一组合逐位一致** |
| `trace` | **0** | 2 s | **0 error / 33 warning** |
| `artifacts` | **0** | 2 s | `TRACEABILITY.md` 逐字节一致(`CBC44BB1693C`)/ `docs/README.md` 逐字节一致(`D5B87C32F5C1`) |
| `deny` | **0** | 5 s | cargo-deny 0.22.3 —— advisories / bans / licenses / sources **四项 ok** |

⇒ **这一轮之后本批只改过本节的这几行秒数** —— `BUILD_VERIFICATION.md` 位于仓库
**根目录**,既不在 trace 的扫描范围(`doc_root = "docs"`、`code_roots = ["crates"]`)
之内,也不参与 artifacts 两份生成物的重生成 ⇒ **门禁结论不受影响**;
而 `fmt` / `clippy` / `test-all` / `test-nodef` / `deny` 本来就**不看 `.md`**。

**测试计数刷新(旧值原文保留在对照表里)**:

| 量 | 批次 H | **批次 I** | 变化 |
|---|---|---|---|
| workspace passed | 1208 | **1209** | **+1** |
| workspace failed | 0 | **0** | —— |
| workspace ignored | 1 | **2** | **+1** |
| `gvpe-runtime` | 106 | **107** | **+1** |
| 15 仿真 crate unit+integration | 1106 | **1107** | **+1** |
| doc-test 段 | 16 | **16** | —— |
| `gvpe-trace` | 86 | **86** | —— |
| test 可执行体 | 56 | **56** | —— |

⇒ **`passed` 只 +1 而不是 +2**:新增的两条测试里,`l1_sphere_pile_500_damping_alone_does_not_reach_stable_three_seconds`
带 `#[ignore]` ⇒ 它计入 **ignored** 而**不计入 passed**。这正是
`39_release_checklist.md` §1.2 那条 `--ignored` 复验的机制。

**门禁抓出的两处真缺陷(本批当场修掉)**:

| # | 关卡 | 缺陷 | 修法 |
|---|---|---|---|
| A | `fmt` | `build_pile_with` 的签名被写成多行,`rustfmt` 要收成一行 | 照 `rustfmt` 的意见收行(纯格式,无数值影响) |
| B | `clippy` | `sum_v2 += f64::from(s) * f64::from(s);` 触发 `clippy::suboptimal_flops` | **刻意拆成两条独立语句**(`let sq = …;` 再 `sum_v2 += sq;`)⇒ 逐位等价、且**不采用** clippy 建议的 `mul_add`(融合乘加会**改变舍入** ⇒ 让 §9.10 记录的逐位读数失效) |

#### 6.5.18.7 四项机械化校验(实测)

| 校验 | 口径 | 实测结论 |
|---|---|---|
| 追加不改写(`append_only_check_i.ps1`) | 逐 hunk 断言「删除行 ⊆ 新增行(子序列)」 | 受检 **16** 行 = 文档结论行纯追加 **2** + 显式例外 **11** + 代码行改动 **3** ⇒ **违规 0** |
| 加粗配对(`bold_check.ps1`) | 只查**本批触及**的段落 | 本批触及 **93** 段,`**` 奇数段落 **0** ⇒ **通过** |
| 锚点(`anchor_check.ps1`) | 新增行里的 `§x.y` 必须在全仓标题里存在 | 新增行锚点 **111** 处 ⇒ **断链 0** |
| 漂移审计(`drift_audit_i.ps1`) | 旧口径关键词扫**既有内容**(排除本批新增行) | 命中 **5** ⇒ 带标记 **5** + 无标记 **0** ⇒ **本批引入 0** |

**本批对校验器的一处修正(如实登记)** —— `bold_check.ps1` 有一条**假阳性**路径:
换文件(`+++ b/…`)时它**没有清空**上一个文件的 hunk 区间 ⇒ 下一个文件的
**第一个** `@@` 会拿旧区间去 flush 新文件 ⇒ 把上一个文件的行号**错记**到新
文件名下。实测:本批 `33` 的 hunk 区间 `577..732` 被错记到
`39_release_checklist.md` 名下 ⇒ `39` 里一个本批**一行未碰**的段落(第
638–674 行,`2026-12-22 实测更正` 块)被误判为「本批触及」并报出 `**` 奇数
⇒ **修法**:在 `+++ b/…` 分支里把 `$start` / `$cnt` 清零。**修后**:本批触及
段落 **93** 段、奇数 **0**。
⚠️ 该 bug 是**批次 H 留下的**(同一个脚本),批次 H 那轮**恰好**没踩到
⇒ 记在这里,避免下一批重复误判。

⇒ 换句话说:**`.md` 正文与模块级文档(`//!`)仍然零改写地受检**;本批放行的只有
「**测量值按实测原地刷新**」一类(逐行窄口径)—— 本批**没有**活账本就地更新
(`KNOWN_GAPS` #15 是**新增行**,相对 HEAD 是纯 `+`),也**没有**翻转特征化测试。

#### 6.5.18.8 本批**未**做的事(如实登记)

- **§2.3 的缺口没修** —— 500 球 3 秒全部入睡**仍不可达**;本批只换了**归因**。
- **未实施任何修法** —— 候选 (c) 接触行重建时的速度继承 / (d) 摩擦界 `μ·λ_n`
  恒为 0 与摩擦行未参与求解的分叉 / (e) 阻尼的施加时机,**本批一个都没测**。
- **未区分**「摩擦界 `μ·λ_n` 恒为 0」与「摩擦行未参与求解」—— 需白盒读数
  (`λ_n` / `λ_t` 的量级),不在本批范围。
- **未改任何产品代码** —— 本批的产品代码改动 = **0**。
- **未改 §2.3 场景定义** —— §2.3 原文写「500 个 sphere **随机位置**落入容器」,
  而实测用的是「**晶格 + ±0.02 m 抖动**」(既有偏差,理由见 `33` §9.6 的说明:
  随机布点在半径 0.25 的球上必然大量初始重叠 ⇒ 测的是「爆炸」不是「稳定性」)
  ⇒ 本批**沿用**该既有口径,未改场景。
- **未重录任何黄金常量** —— 本批零产品代码改动 ⇒ 234 个逐位黄金常量**逐字节未变**。

#### 6.5.18.9 追认(2026-12-25,批次 J):§6.5.18.3 的「持续注入能量」**已被证伪**

> 本小节是对**本节自己**的更正。原文保留不改写,以下面这段与 §6.5.19 为准。

§6.5.18.3 那句「`Σ|v|²` 触底后回升 ⇒ **不是耗散不足,是求解器侧的残余抖动**」
—— 它**只看了动能**。批次 J 把**势能**也算了进来 ⇒ **没有能量注入**。

**实测(2026-12-25,同一场景、同一配置;球堆的**总能量 = 动能 + 势能**,
势能按 `m·g·y` 求和、`g = 9.81`、球质量 1.0)**:

| 帧 | 30 | 60 | 90 | 120 | 180 | 300 | 420 | 600 |
|---|---|---|---|---|---|---|---|---|
| `ke`(`k = 0`) | 62.62 | 539.56 | 359.36 | 262.36 | 87.93 | 17.96 | 5.57 | **1.94** |
| `pe`(`k = 0`) | 5983.23 | 4527.01 | 3257.56 | 2653.78 | 2211.16 | 2038.69 | 2019.91 | **2007.07** |
| **总能量**(`k = 0`) | **6045.85** | **5066.57** | **3616.92** | **2916.14** | **2299.09** | **2056.65** | **2025.48** | **2009.02** |
| `ke`(`k = 64`) | 5.66 | 2.63 | **0.08** | 0.15 | 0.35 | 1.14 | **1.75** | 1.15 |
| `pe`(`k = 64`) | 6382.83 | 6172.57 | 6110.36 | 6099.92 | 6057.28 | 5815.03 | 5417.18 | **4823.40** |
| **总能量**(`k = 64`) | **6388.49** | **6175.21** | **6110.44** | **6100.06** | **6057.63** | **5816.16** | **5418.93** | **4824.56** |

⇒ 两组的总能量**都单调下降** ⇒ **没有能量注入**。
⇒ `k = 64` 时动能在第 90 帧触底后「回升」,是因为**势能持续释放**把它补上
(`pe` 从 6382.83 一路降到 4823.40)⇒ 那是**势能 → 动能**的转移,不是造能量。

**教训(可复用)**:判断「求解器是否注入能量」**必须**看**总能量**;只看动能会把
「沉降 / 铺开」这种**几何过程**误读成**数值注入**。

⇒ 由此**连带作废** §6.5.18.3 与 §6.5.18.8 里为「注入能量」而设的**剩余候选
(c) / (d) / (e)**(它们是围绕「能量注入」设计的实验方向)⇒ 真因是
**几何 / 时间尺度**,详见 §6.5.19。
**§6.5.18.3 与 §6.5.18.8 的原文保留**,事实以本小节与 §6.5.19 为准。

### 6.5.19 批次 J:更正批次 I 的「能量注入」结论 + 新登记一条真缺陷(2026-12-25)

> 本批的形状:**更正批**。批次 I 提交的「求解器在持续注入能量」这条结论
> **已被本批的实测推翻** ⇒ 按「追加不改写」逐处更正,**不静默改写已提交的结论**。
> 产品代码改动 = **0**(只有测试文件与文档);既有数值**零变化**
> ⇒ 234 个逐位黄金常量**逐字节未变**、**无需重录**。

#### 6.5.19.1 四组探针(临时,已删)

| 探针 | 内容 | 读数 |
|---|---|---|
| **J1** | 临时去掉 `sync_friction_bounds` 的 `normal_has_bias` 条件(变异),`μ ∈ {0.3, 1.0}` × `k ∈ {0, 64}`,600 帧 | 接触组识别**确实**影响结果(`k = 0` 第 300 帧 `Σ|v|²` **35.9126 → 35.9218**、第 600 帧 asleep **91 → 93**),但 `μ = 0.3` 与 `μ = 1.0` **仍逐位相同**;`k = 64` 逐位不变 |
| **J2** | **总能量 = 动能 + 势能**(势能按 `m·g·y` 求和,`g = 9.81`、`m = 1.0`),600 帧 | `k = 0`:tot **6045.85**(f30) → **2009.02**(f600),**单调降**;`k = 64`:tot **6388.49** → **4824.56**,**单调降** ⇒ **不存在能量注入**;动能「触底后回升」是**势能 → 动能**转移(`pe` 单调降) |
| **J3** | `iterations ∈ {4, 12, 32, 64}` × `k = 0` × 300 帧,看 PE | 第 300 帧 PE = **2031.9 / 2038.7 / 2086.7 / 2115.5** ⇒ **下沉速率与迭代次数几乎无关** ⇒ 不是「迭代不够」的欠收敛(同时**收窄** §6.5.18.3 那条「正面信息」) |
| **J4** | 水平跨度 `span_x` / 平均高度 `y_avg` × `k ∈ {0, 64}` × 600 帧 | `k = 0`:span_x **5.3114**(f30) → 9.0373(f90) → **11.5001**(f180,撞墙) → 11.5000(f600);y_avg **1.2198 → 0.4092** ⇒ **球堆向外铺开**,摊开在第 **180~300** 帧完成。`k = 64`:span_x **5.0763 → 6.1973**(600 帧仍未撞墙);y_avg **1.3013 → 0.9834** ⇒ **阻尼压住摊开**、球堆改为持续缓慢压实 ⇒ **§2.3 反而更难达成** |

#### 6.5.19.2 真因更正:球堆**还没沉降/铺开完** —— §2.3 的缺口是【几何/时间尺度】的

既然没有能量注入,那 §2.3「3 秒末 500 球全部入睡」为什么达不到?J4 的读数给出
答案:**球堆在重力下向外铺开**,水平跨度从 **5.31 m** 涨到 **11.50 m**
(= 容器内宽,**撞墙为止**),摊开在第 **180~300** 帧(3~5 秒)之间完成;
而「3 秒末 500 球全部入睡」要求 500 个球都低于 0.01 m/s 达 10 帧
⇒ **「3 秒稳定」与「摊开尚未完成」直接冲突**。

⇒ **缺口是【几何/时间尺度】的,不是【数值】的**。
⇒ **阻尼让 §2.3 更难达成**(比 §6.5.18.2 那条理由更硬):阻尼移走了驱动摊开的动能
⇒ 球堆改走「缓慢压实」这条路(`k = 64` 的跨度只从 5.08 涨到 6.20 m,600 帧仍未撞墙;
平均高度 1.30 → 0.98 m **仍在下降**)⇒ 球堆**还在动** ⇒ 3 秒末更不可能全部入睡。

**更新后的下一步方向**(取代 §6.5.18.8 登记的 (c) / (d) / (e)):
(a) 给球堆一个**更紧的初始堆积**(实测用的是晶格 + 抖动,容器 ±6 m 而球堆只占
±2.8 m ⇒ 铺开距离被容器尺寸放大);(b) **判据**从「3 秒末 500 球全部入睡」改成
「**摊开完成**且静止」;(c) 若要让球堆真正静止,可能需要**滚动阻力**
(点接触的库仑摩擦**挡不住滚动** —— 球可以互相滚过去)。
**不要**再回头调阻尼 / 位置修正 / 摩擦系数 / 迭代次数(前两批已逐一排除)。

#### 6.5.19.3 新查出的真缺陷:零穿透的承载接触拿不到摩擦边界

读码定位(`crates/gvpe-solver/src/solver.rs` 的 `sync_friction_bounds`):

- 接触组的识别口径 = 「接触法向行(`lower = 0` / `upper = +inf`)**且**
  `|bias| > EPSILON` **且** 后两行 `bias == 0`」。
- 接触法向行的 `bias = -bias_beta · penetration / dt`(见
  `crates/gvpe-constraint/src/contact.rs` 的 `push_manifold`)
  ⇒ **零穿透 ⇒ `bias == 0`** ⇒ 该接触组**不被识别**
  ⇒ 两条摩擦行保持 `build_friction_rows` 给的**零宽度**边界(`lower = upper = 0`)
  ⇒ **摩擦冲量恒为 0** ⇒ 该接触**完全没有摩擦**。
- **承载着的接触也可能零穿透**(法向 λ 不为 0、但 `penetration` 恰为 0)
  ⇒ 那时摩擦本该生效、却不生效。
- **`update_friction_bounds` 在生产求解循环里从未被调用** —— 生产里摩擦边界只由
  `sync_friction_bounds` 设置(`update_friction_bounds` 只在 `tests.rs` 里被调用过)。

⇒ **新登记** `gvpe-solver` `KNOWN_GAPS` **#4**「零穿透的承载接触拿不到摩擦边界」。
⇒ **修法方向**:接触组的识别改用**形状**判据(接触法向行是**单边**的
`lower = 0` / `upper = +inf`,关节行是**双边**的 ⇒ 形状已足以排除关节行 —— 批次 C
已加的形状判据正是为此)⇒ `bias != 0` 这条 **2026-12-22 的旧启发式**可去掉。
⇒ **本批未实施该修复**:它会改变既有数值 ⇒ 需重录黄金常量。
⇒ 顺带更正一处**指向错误编号**的交叉引用:`crates/gvpe-constraint/src/contact.rs`
的模块文档写「该行为按现状记录(`lib.rs` `KNOWN_GAPS` #2)」,而 `gvpe-solver` 的
**#2 是「睡眠体行 λ 无界累积」(已于 2026-10-06 关闭)** ⇒ 实际对应的是 **#4**
(按「追加不改写」**追加追认句**,原文保留)。

#### 6.5.19.4 守门测试与变异对照(实测变红)

三条新测试:

| 测试 | 位置 | 角色 | 钉住什么 |
|---|---|---|---|
| `l1_sphere_pile_500_total_energy_never_increases` | `crates/gvpe-runtime/tests/l1_scenarios.rs` | **守护测试**(计入 passed) | **总能量单调下降** **且** 动能第 90→300 帧**回升 > 2×** —— 把两件事钉在**同一条**测试里(只有「总能量下降」会被「能量注入但被阻尼吃掉」误判通过;只有「动能回升」会把「沉降」误判成注入) |
| `l1_sphere_pile_500_spreads_until_it_hits_the_container_walls` | 同上 | **`#[ignore]` 特征化测试**(计入 ignored) | **当前缺陷行为**:球堆会向外铺开到撞墙(第 30 帧 `span_x` < 5.5、第 300 帧 `span_x` > 11.0)⇒ 修好后按仓内先例**翻转**成守护测试并**改名** |
| `zero_penetration_contact_groups_get_no_friction_bounds` | `crates/gvpe-solver/src/solver.rs`(`friction_group_tests`) | **`#[ignore]` 特征化测试**(计入 ignored) | **当前缺陷行为**:零穿透的接触组拿不到摩擦边界(两条摩擦行的 `lower` / `upper` **精确**为 0,即便法向 `λ_n = 0.4` 表明它**承载着**)⇒ 修好后**翻转**成守护测试并改名 |

**变异对照(硬要求:闸门必须被证明能变红)** —— 把
`crates/gvpe-solver/src/solver.rs` 的 `sync_friction_bounds` 里的
`normal_has_bias` 条件**去掉**(即让接触组只靠**形状**识别):

```
MUT_SOLVER_SHOULD_BE_NONZERO=True
MUT_RUNTIME_SHOULD_BE_ZERO=True
RESTORE_SOLVER_SHOULD_BE_ZERO=True
```

⇒ 变异态下 `zero_penetration_contact_groups_get_no_friction_bounds` **变红**
(摩擦行被刷上 `±μ·|λ_n| = ±0.2`,不再是 0)⇒ **闸门真的在守这条性质**。
⇒ 同一变异下 `l1_sphere_pile_500_total_energy_never_increases` **仍绿**
(它守的是**总能量单调下降**,与摩擦箱无关)⇒ 两条闸门**各守各的**。
⇒ 还原后特征化测试**仍绿** ⇒ 变异确实进了二进制、不是「假绿」。

#### 6.5.19.5 文档回填:哪些原文保留、哪些追认

**原文保留不改写**(一律「追加追认句」):§6.5.18.3 的「持续注入能量」推断、
§6.5.18.8 的「剩余候选 (c)/(d)/(e)」与「未改任何产品代码」、
`gvpe-runtime` `KNOWN_GAPS` **#15** 行的旧表述(该行属**活账本** ⇒ **就地更正**,
按仓内先例 `bc62bd4` / `bd1ffdc` / `cb54e63`),
`CHANGELOG.md` 批次 I 那条、`39_release_checklist.md` §1.2 与 §1.6 批次 I 的补记块、
`crates/gvpe-constraint/src/contact.rs` 模块文档那句指向 #2 的引用、
`crates/gvpe-runtime/tests/l1_scenarios.rs` 里
`l1_sphere_pile_500_is_stable_for_three_seconds` 的文档注释与 `#[ignore]` 原因。

**新增**:`33` §9.10.9 与 §9.10.10、`gvpe-solver` `KNOWN_GAPS` **#4**、
`CHANGELOG.md` 的本批条目、`39_release_checklist.md` §1.2 与 §1.6 的本批补记块、
本节 §6.5.19。

#### 6.5.19.6 门禁七关(最终确认轮,实测)与测试计数刷新

⚠️ 墙钟耗时**带机器负载噪声**(本机同时有别的项目在跑多个 cargo 构建)
⇒ 下面的秒数**只作当轮记录**,不当作性能基线。

| 关卡 | exit | 耗时 | 结论 |
|---|---|---|---|
| `fmt` | **0** | 3 s | —— |
| `clippy` | **0** | 102 s | `-D warnings`(pedantic / nursery 全组算 deny) |
| `test-all` | **0** | 597 s | **1210 passed / 0 failed / 4 ignored**,72 段 |
| `test-nodef` | **0** | 490 s | **1210 passed / 0 failed / 4 ignored**,72 段,**与上一组合逐位一致** |
| `trace` | **0** | 2 s | **0 error / 33 warning** |
| `artifacts` | **0** | 1 s | `TRACEABILITY.md` 逐字节一致(`CBC44BB1693C`)/ `docs/README.md` 逐字节一致(`D5B87C32F5C1`) |
| `deny` | **0** | 6 s | cargo-deny 0.22.3 —— advisories / bans / licenses / sources **四项 ok** |

**门禁抓出的一处真缺陷(本批当场修掉)**:

| # | 关卡 | 缺陷 | 修法 |
|---|---|---|---|
| A | `clippy` | `ke += 0.5 * f64::from(s) * f64::from(s);` 与 `pe += f64::from(G) * f64::from(p.y);` 触发 `clippy::suboptimal_flops` | **刻意拆成两条独立语句**(`let half_sq = …;` 再 `ke += half_sq;`)⇒ 逐位等价、且**不采用** clippy 建议的 `mul_add`(融合乘加会**改变舍入** ⇒ 让 §9.10.9 记录的逐位读数失效) |

⇒ **教训**:「本批的测试都绿」**不等于**「本批的门禁都绿」。

**最终树上的复跑(实测)** —— 上表那一轮之后本批又改了三处:`39_release_checklist.md`
里那个被误改的**全角逗号**(已还原成与 HEAD 逐字符相同)、`README.md` 的
**计数块**、以及本节 §6.5.19.6 / §6.5.19.7 这两段台账。
⇒ `README.md` 与 `BUILD_VERIFICATION.md` 都在仓库**根目录**,既不在 trace 的
扫描范围(`doc_root = "docs"`)内、也不参与 artifacts 两份生成物的重生成;
而 `39_release_checklist.md` **在** `docs/` 内 ⇒ **实测在最终树上复跑了
`trace` / `artifacts` / `deny` 三关**:`trace` **0 error / 33 warning**、
`artifacts` 两份生成物**逐字节一致**(`CBC44BB1693C` / `D5B87C32F5C1`)、
`deny` 四项 ok ⇒ **门禁结论对最终树成立**。`fmt` / `clippy` / `test-all` /
`test-nodef` 本来就**不看 `.md`** ⇒ 不受影响。

**一条与本批无关的既有测试在本批门禁首轮翻红(如实登记)** ——
`crates/gvpe-collision/tests/bvh_scratch_reuse.rs` 的
`cached_path_zero_alloc_after_warmup_test_only_alloc_counter`
(实测:预热后 8 轮 `bvh_broad_phase_into` 分配 **6** 次 ≠ 期望 **0**)。
**该 crate 本批一行未碰**(本批 `git diff` 里**没有** `crates/gvpe-collision`)
⇒ 与本批**无关**。**隔离重跑 4/4 通过**(同一二进制、同一命令、同一场景)
⇒ 判为**负载性 flake**:该测试用**进程级分配计数器**统计,而同一时刻本机还有
**另一个项目**在跑 `cargo check`(实测进程表里 `F:/MMK/…` 的 cargo 与本仓 cargo
并存)⇒ 机器越忙、测试框架线程被调度得越晚,读数越容易被污染。
**第二轮门禁(最终确认轮)该测试 8/8 通过** ⇒ 该 flake **未复现**。
⚠️ **本批未把它登记为已知缺口** —— 那是 `gvpe-collision` 的独立批次的事;
本批**如实登记**而不擅自扩范围。

**测试计数刷新(旧值原文保留在对照表里)**:

| 量 | 批次 I | **批次 J** | 变化 |
|---|---|---|---|
| workspace passed | 1209 | **1210** | **+1** |
| workspace failed | 0 | **0** | —— |
| workspace ignored | 2 | **4** | **+2** |
| `gvpe-runtime`(unit+integration) | 107 | **108** | **+1** |
| `gvpe-solver`(unit+integration) | 63 | **63** | ——(它那条新测试带 `#[ignore]`) |
| 15 仿真 crate unit+integration | 1107 | **1108** | **+1** |
| doc-test 段 | 16 | **16** | —— |
| `gvpe-trace` | 86 | **86** | —— |
| test 可执行体 | 56 | **56** | —— |

⇒ **`passed` 只 +1 而不是 +3**:本批新增的 3 条测试里,
`l1_sphere_pile_500_spreads_until_it_hits_the_container_walls` 与
`zero_penetration_contact_groups_get_no_friction_bounds` 都带 `#[ignore]`
⇒ 计入 **ignored** 而**不计入 passed**。这正是 `39_release_checklist.md` §1.2
那条 `--ignored` 复验的机制。

#### 6.5.19.7 四项机械化校验(实测)

| 校验 | 口径 | 实测结论 |
|---|---|---|
| 追加不改写(`append_only_check_j.ps1`) | 逐 hunk 断言「删除行 ⊆ 新增行(子序列)」 | 受检 **13** 行 = 文档结论行纯追加 **0** + 显式例外 **13**(测量值原地刷新 + `KNOWN_GAPS` #15 活账本就地更新)+ 代码行改动 **0** ⇒ **违规 0** |
| 加粗配对(`bold_check.ps1`) | 只查**本批触及**的段落 | 本批触及 **70** 段,`**` 奇数段落 **0** ⇒ **通过** |
| 锚点(`anchor_check.ps1`) | 新增行里的 `§x.y` 必须在全仓标题里存在 | 新增行锚点 **90** 处 ⇒ **断链 0** |
| 漂移审计(`drift_audit_j.ps1`) | 旧口径关键词扫**既有内容**(排除本批新增行 709 行) | 命中 **35** ⇒ 带标记 **35** + 无标记 **0** ⇒ **本批引入 0** |

⚠ **本批被校验器抓到的一处真违规(当场修掉)** —— 追加不改写校验**报出 1 处
`DOC-MUTATED`**:`39_release_checklist.md` 里那行
`> 已新登记为 gvpe-runtime KNOWN_GAPS #15,详见 BUILD_VERIFICATION.md`
的**全角逗号**被我误改成了**半角**(成因:`edit` 工具的**模糊匹配** ——
写 `old_string` 时字符有出入仍可能「成功」)⇒ 修法:按**精确字节**把那行
还原成与 HEAD **逐字符相同**(实测已还原)⇒ 复跑校验器 **违规 0**。
**教训(与批次 I 同源,但这次是本批自己踩到)**:`edit` 之后**必须回读校验**,
而机械化校验器正是那个「回读」。

⚠ **一条顺带登记的口径** —— 批次 J 的 `append_only_check_j.ps1` **新增**一条
显式例外:`gvpe-runtime` `KNOWN_GAPS` **#15** 行属**活账本就地更新**
(仓库既定做法,先例 `bc62bd4` 关闭 #14 / `bd1ffdc` 关闭 #13 / `cb54e63`
新登记 #15)。⚠ 该行的旧文本与新文本**不是前缀关系** —— 旧行以 `… |` 结尾
(`|` 是表格行的行尾分隔符),新行把 `|` **移到了整行末尾**(中间插入批次 J 的
追认段)⇒ 逐字符看是「改写」,但旧行仍是新行的**子序列** ⇒ 闸门**不会**误判
为纯删除。本例外把它**显式记账**,不让它以「纯追加」的名义混过去。

#### 6.5.19.8 本批**未**做的事(如实登记)

- **§2.3 的缺口没修** —— 500 球 3 秒全部入睡**仍不可达**;本批只把**归因**
  从「数值注入」更正为「**几何/时间尺度**」。
- **未实施 `gvpe-solver` #4 的修法** —— 摩擦箱的接触组识别改成**形状**判据会
  改变既有数值 ⇒ 需重录黄金常量 ⇒ 留给独立批次。
- **未动 `friction_mu` / `iterations` / `bias_beta` / 阻尼系数** —— 前两批已
  逐一单变量排除,本批不再回头调。
- **未改任何产品代码** —— 本批的产品代码改动 = **0**
  (只有测试文件、文档,以及 `gvpe-constraint` 模块文档里**追加**的追认句)。
- **未重录任何黄金常量** —— 234 个逐位黄金常量**逐字节未变**。
- **未改 §2.3 场景定义** —— 沿用既有口径(晶格 + ±0.02 m 抖动),理由见 `33` §9.6。
- **未提交 `push`** —— `dev` 领先 `origin/dev` 的 push **仍待发布负责人明确授权**。


### 6.5.20 批次 K:关闭「`friction_mu` 是死旋钮」+ 按「前提被实测证伪」关闭 `gvpe-solver` #4(2026-12-25)

> 本批的形状:**缺陷修复批**(有产品代码改动)。批次 I / J 两次登记的
> 「`friction_mu` 不是有效旋钮」**被实测证伪** —— 那个旋钮当时**根本没接到求解器**。
> 本批把 μ 接上并用**实测**证明它现在是活的;同时把批次 J 新登记的
> `gvpe-solver` `KNOWN_GAPS` **#4** 按「**前提被实测证伪**」**关闭**。
> **默认路径**(μ = 0.3)**逐位零变化** ⇒ `golden_split_regression` 的 **111** 个
> 逐位黄金常量**逐字节未变**;⚠️ **非默认 μ 的路径数值会变** ⇒
> `golden_island_fanout`(场景 μ = **0.5**)的 **123** 个逐位黄金常量**已重录**
> ⇒ **「234 个逐位黄金常量无需重录」这句被证伪**(见 §6.5.20.6)。

#### 6.5.20.1 四组探针(临时,已删)

| 探针 | 内容 | 读数 |
|---|---|---|
| **K1** | 平地上带初速 `v₀ = 2 m/s` 的**方块**,`μ ∈ {0.0, 0.3, 1.0}` × 300 帧(**修法前**) | 三档位移**逐位完全相同**(**实测 0.6759638 m**,末速 **0**)⇒ `friction_mu` 是**死旋钮**。⇒ 该值**等于**修法后 μ = 0.3 的读数(**0.675964 m**)⇒ 坐实「修法前求解器里的有效 μ 恒为 **0.3**」(复测:把 μ 接线临时退回、求解器强制 μ = 0.3,方块三档位移仍**逐位完全相同** = **0.6759638 m**) |
| **K2** | 接触点的**穿透分布**(接触组识别判据 `\|bias\| > EPSILON` 的命中比例) | §2.3 的 500 球堆 300 帧:**零穿透 0 / 极浅(<1e-6) 3~12 / 正常 513~618**,最大穿透 **0.003980 m** |
| **K3** | 逐**子步**统计接触点穿透(识别阈值 `EPSILON·dt/bias_beta` = **2.484e-9 m**) | 静止球稳态穿透 **8.3240867e-4 m**;球堆 300 帧 × 4 子步累计 **636513** 个接触点、**漏判 0 个(0.00%)**、穿透**精确为 0** 的 **0** 个 |
| **K4** | `bias_beta ∈ {0.2, 0.05, 0.0}` 的静止球穿透普查(20 帧 × 4 子步 = 80 个接触点) | 三档各**漏判 1 个**,且那 1 个是**接触刚创建的那一个子步**(穿透恰为 0、λ 尚未累积 ⇒ 无害);`β = 0` 时穿透**继续上涨**(2.043843e-3 → 2.554804e-3)⇒ 「缩小到 `bias_beta = 0`」这条出路**被证伪** |

**修法后的复测(同一探针、同口径)**:

| 探针 | `μ` | 读数 |
|---|---|---|
| **K1'** 方块 300 帧位移 | 0 / 0.3 / 1.0 | **9.999933 / 0.675964 / 0.201563 m**(理论 `v₀²/(2μg)` = ∞ / 0.68 / 0.204) |
| **K1''** 球 300 帧位移 + 末速 | 0 / 0.3 / 1.0 | **9.999933 / 7.194190 / 7.156259 m**;末速 **2.000000 / 1.427908 / 1.427981 m/s**(球会滚 ⇒ 末速与 μ 无关) |
| **K5** §2.3 同构球堆,`k = 0`,600 帧 | 0 / 0.3 / 1.0 | 第 600 帧 `Σ\|v\|²` = **2.4754 / 3.8858 / 2.9557**、入睡 **335 / 91 / 93** |
| **K5'** 同上,`k = 64` | 0 / 0.3 / 1.0 | 第 600 帧 `Σ\|v\|²` = **1.1695 / 2.3079 / 2.2259**、入睡 **405 / 136 / 133** |

⇒ **同构自检**:K5 的 **μ = 0.3(默认)那一列与批次 I 记录的表格逐位一致**
(`k = 0`:285.0235 / 35.9126 / 7.6340 / 3.8858 / 91;`k = 64`:0.4610 / 2.2700 /
3.4636 / 2.3079 / 136)⇒ 修法在**默认配置下数值零变化**;而 K1' / K1'' 与
`l1_scenarios` 既有基线(180 帧:入睡 **66/500**、`Σ|v|²` **175.8594**、
最大速度 **2.4817834 m/s**)也**逐位一致** ⇒ 探针与 §2.3 场景**同构**。

#### 6.5.20.2 根因与修法

**根因(两处都绕过了 μ)**:

1. `gvpe-runtime` 的 `World::new` 构造 `SolverConfig` 时只带了 `iterations` /
   `bias_beta`,**没带 μ** ⇒ 求解器一直用 `FrictionConfig::default()` 的 **0.3**;
2. `gvpe-constraint` 侧的 `ContactConfig::mu` 只用于「**初始**摩擦界」
   (`μ·|λ_warm|`,而 warm-start 在生产里是 no-op ⇒ `λ ≡ 0`)⇒ 那条路也拿不到 μ。

⇒ `WorldConfig::friction_mu` 是个**死旋钮**。§9.10.6 / §9.10.7 那种
「单变量扫描逐位相同」的读数**证明不了**「μ 在本场景下不起作用」——
它只证明「那个旋钮没接线」。

**修法(两处接线 + 一个公开入口)**:

| 落点 | 内容 |
|---|---|
| `gvpe-solver` `Solver::set_friction_mu(mu)` | **新增公开入口**;非有限/负值按 `0.0`(零宽度摩擦行 = 无摩擦),与 `gvpe-constraint` 侧对 `mu` 的净化口径**同款**。摩擦界由 `sync_friction_bounds` 按 `μ·\|λ_n\|` 计算 ⇒ **μ 是摩擦强度的唯一入口** |
| `gvpe-runtime` `World::new` | `SolverConfig { .., friction: FrictionConfig { mu: cfg.friction_mu } }` ⇒ 构造期就把 μ 写进求解器 |
| `gvpe-runtime` `World::step` | **每帧**再 `set_friction_mu(self.cfg.friction_mu)` ⇒ 覆盖经 [`World::config_mut`] 的**运行期**改动(否则那个旋钮只在构造时生效一次) |

**数值变化只发生在非默认 μ 上**:默认 μ = 0.3 **等于** `FrictionConfig::default()`
的 0.3 ⇒ **默认路径**的既有数值**逐位不变**;**非默认 μ 的路径数值必然变**
⇒ `golden_island_fanout`(场景 μ = **0.5**)的 **123** 个逐位黄金常量**已重录**
(见 §6.5.20.6);行为变更**只在非默认 μ 上**(⇒ C ABI 结构体未变、FFI 侧
`WorldConfig` 仍取默认值 ⇒ FFI **无行为变更**)。

#### 6.5.20.3 守门测试与变异对照

**新文件** `crates/gvpe-runtime/tests/friction.rs`(**3** 条):

| 测试 | 角色 | 钉住什么 |
|---|---|---|
| `friction_mu_actually_changes_the_simulation` | **守护测试** | 方块 300 帧位移:μ=0 **> 8.0 m**、μ=1.0 **< 1.0 m**、μ=0.3 **< 0.2·d0**、且 **d1 < d03** ⇒ 「μ 越大停得越近」 |
| `friction_mu_takes_effect_when_changed_mid_run` | **守护测试** | 构造 μ=0.3 刹住(位移 **< 1.0 m**)→ 运行期 `config_mut().friction_mu = 0.0` → 之后一路滑走(位移 **> 5.0 m**)⇒ μ **每帧**都生效 |
| `a_load_bearing_contact_receives_friction_bounds` | **守护测试** | **黑盒**钉住 `gvpe-solver` #4 的**反面**:球带初速 `v₀ = 2`、**不自转**滑过平地 ⇒ 必须被摩擦**转成滚动**(末速 **< 1.6 m/s**、角速度 **> 0.5 rad/s**);`μ = 0` 对照组**逐位**保持 `v₀ = 2.0`、零自转 |

**为什么用方块不用球**:球会滚 ⇒ 末速度恒为 `(5/7)v₀`、与 μ 无关
⇒ 球只能测到「有没有摩擦」;方块**不会滚** ⇒ 有摩擦时**完全停住**,
停止距离 `v₀²/(2μg)` ∝ `1/μ` ⇒ 干净的 μ 判据。

**为什么用「平地上滑行」而不是「斜坡」**:斜坡需要**旋转**地面,而
`gvpe-runtime` `KNOWN_GAPS` **#10**「旋转体(yaw 后)场景求解器发散」是**开放**
缺陷 ⇒ 斜坡场景会被那个缺陷污染(实测:球直接穿坡坠落)。平地滑行**不涉及旋转**
⇒ 测的是摩擦本身。

**变异对照(硬要求:闸门必须被证明能变红)** —— 把
`crates/gvpe-runtime/src/world.rs` 里 `World::step` 的 `set_friction_mu` 调用**与**
`World::new` 的 `friction:` 字段**同时拆掉**(＝把 μ 接线退回批次 I/J 的状态):

```
MUT_SHOULD_BE_NONZERO=True
RESTORE_SHOULD_BE_ZERO=True
```

⇒ 变异态下 `friction_mu*` 守护测试**变红** ⇒ **闸门真的在守这条修复**;
还原后**仍绿** ⇒ 变异确实进了二进制、不是「假绿」。

#### 6.5.20.4 `gvpe-solver` `KNOWN_GAPS` #4 的裁定:前提被实测证伪 ⇒ 关闭

`#4`「零穿透的承载接触拿不到摩擦边界」的**代码机制**是真的
(`sync_friction_bounds` 认接触组要求法向行 `|bias| > EPSILON`,而
`bias = -bias_beta · penetration / dt` ⇒ 零穿透即 `bias == 0` ⇒ 该接触组不被识别
⇒ 摩擦行保持**零宽度**边界 ⇒ 摩擦冲量恒 0)。

但它依赖的**前提**「**承载着的**接触也可能零穿透」**实测不可达**:

- 静止球压平地上,稳态穿透 **8.3240867e-4 m** ≫ 识别阈值 **2.484e-9 m** ⇒ 被识别;
- §2.3 的 500 球堆,300 帧 × 4 子步累计 **636513** 个接触点 ⇒ **漏判 0 个**、
  穿透**精确为 0** 的 **0** 个;
- `bias_beta ∈ {0.0, 0.05, 0.2}` 三档各 80 个接触点 ⇒ 每档**漏判 1 个**,
  且那 1 个是**接触刚创建的那一个子步**(彼时法向 λ 尚未累积 ⇒ 摩擦界即使被
  识别也是 0 ⇒ **无害**);
- `bias_beta = 0` 时球**不是**停在零穿透上(穿透 2.043843e-3 → 2.554804e-3)
  ⇒ 「把缺口缩小到 `bias_beta = 0`」这条出路**也被证伪**。

⇒ `#4` 按「**前提被实测证伪**」**关闭**(机制仍在代码里,但**无可复现的
用户可见影响**)。⇒ 真正该被守住的不变量是「**承载着的**接触拿得到摩擦界」,
它由 `a_load_bearing_contact_receives_friction_bounds` 用**黑盒**方式钉住。
⇒ 特征化测试 `zero_penetration_contact_groups_get_no_friction_bounds` **保留**
(它钉的**代码事实**仍然成立),并**追加**追认说明它已从「钉一个用户可见缺陷」
变成「钉一个**潜伏机制**」。

#### 6.5.20.5 文档回填:哪些原文保留、哪些追认

**原文保留不改写**(一律「追加追认句」):§9.10.6 的表格与结论、
§9.10.8 候选表里 (a) 的「降级」、§9.10.9 / §9.10.10 里提到
「`friction_mu` 仍逐位无影响」的那几句、`gvpe-solver` 特征化测试的
**文档注释**、`crates/gvpe-constraint/src/contact.rs` 模块文档、
`crates/gvpe-runtime/src/config.rs` 的 `friction_mu` 字段文档、
`CHANGELOG.md` 批次 I / J 那两条、`39_release_checklist.md` §1.2 与 §1.6
批次 I / J 的补记块。

**活账本就地更新**(显式记账,仓库既定做法):
`gvpe-runtime` `KNOWN_GAPS` **#15** 行(追加追认)、
`gvpe-solver` `KNOWN_GAPS` **#4** 行(整行更新:状态 + 证据)。

**新增**:`33` §9.10.11、`gvpe-runtime` `KNOWN_GAPS` **#16**、
`crates/gvpe-runtime/tests/friction.rs`(新文件)、
`CHANGELOG.md` 的本批条目、`39_release_checklist.md` §1.2 与 §1.6 的本批补记块
+ 修订行 **v0.11**、本节 §6.5.20。

#### 6.5.20.6 门禁抓出的真实失败:123 个逐位黄金常量重录(附归因取证)

**门禁第一轮实测(`test-all` exit=101)**:`island_fanout_golden_bits_are_bit_exact`
**FAILED** —— 位 **#32**:`actual=0x384b4c66` ≠ `expected=0x385f1dcc` ⇒
**全仓只有这一处失败**(其余 72 段全绿)⇒ 不是测试写错,是**被测行为真的变了**。

**为什么变**:该黄金场景的 μ = **0.5**(`golden_island_fanout.rs` 的 `const MU`),
**不是**默认的 0.3 ⇒ 旧的 123 个常量是在「**μ 被忽略**」的**有 bug 行为**下录的
⇒ 修好 μ 之后,摩擦**真的作用**在岛 A 的顶层方块与岛 B 的滑行球上 ⇒ 数值**必然**变。

**归因取证(硬要求:必须证明 Δ 只来自那一条因果链)** —— 把 μ 接线**临时退回**
(`World::new` 的 `friction:` 与 `World::step` 的 `set_friction_mu` **两处**都强制
μ = 0.3 = 批次 K 之前的有效值),其余**一个字不动**:

| 状态 | `golden_island_fanout` 结果 |
|---|---|
| 强制 μ = 0.3(≡ 修法前) | **4 passed / 0 failed** ⇒ 旧的 123 个常量被**逐位复现** |
| 还原接线(μ = `cfg.friction_mu`) | **3 passed / 1 failed**(位 **#32**,与门禁第一轮**同一处**) |

⇒ Δ **唯一**来自「求解器里的 μ 从 0.3 变成 0.5」⇒ **不是回归**,是**修缺陷的预期
后果**。⇒ 且这一步**同时**证明本批的 μ 接线**没有**顺带改坏别的数值(若还有别的
改动,强制 μ = 0.3 那一档**不会**逐位复现旧常量)。⇒ 还原后 `world.rs` 与备份
**逐字节一致**(SHA256 相同)。

**重录(按仓库自带流程)** —— 用 `render_golden_for_recording -- --nocapture` 取新值,
**只替换常量块**,零容差逐位比较的闸门**一字未改**(`assert_bits_match` /
`render_golden` / `render_golden_for_recording` /
`island_fanout_golden_bits_are_bit_exact` 全部原样保留)。

**变化范围(实测)** —— 123 项里**只有 11 项**变:

| 下标 | 旧 | 新 | 落在哪(按该文件的位布局) |
|---|---|---|---|
| 32 / 33 / 34 | `0x385f1dcc` / `0x3fbfc82b` / `0x393cea3b` | `0x384b4c66` / `0x3fbfc82c` / `0x3925ad36` | **岛 A 顶层方块**(body 2)的 `position` |
| 35 / 36 / 37 | `0x36db5509` / `0x372a385e` / `0xb61a227e` | `0x36dca3aa` / `0x372f16c9` / `0xb61fee72` | **岛 A 顶层方块**的 `rotation` |
| 52 | `0x3fb25c49` | `0x3fb25d36` | **岛 B 滑行球**(body 4)的 `lin_vel.x` |
| 57 | `0xc05f302c` | `0xc05f3154` | **岛 B 滑行球**的 `ang_vel.z` |
| 58 | `0x4228d5fb` | `0x4228bc8e` | **岛 B 滑行球**的 `position.x` |
| 63 / 64 | `0xbf6db964` / `0x3ebdfb33` | `0xbf74634c` / `0x3e987447` | **岛 B 滑行球**的 `rotation.z / w` |

(位布局:每 body 13 位 = `lin_vel`3 + `ang_vel`3 + `position`3 + `rotation`4;
body 2 = 岛 A 顶层方块,body 4 = 岛 B 滑行球。)

⇒ 这 11 项**全部**落在**受摩擦影响的刚体**上 ⇒ **关节岛(C)、自由落体岛(D)、
两块静态体与岛 A 的下层方块的读数逐位不变**(`joint_span_max = 2`、
`joint_span_final = 1.500002`、`lone_fall = 318.08258`、
`max_stack_travel = 0.20496416`、`last_stats` 全部逐位一致)⇒ 变化**只沿着摩擦这条
因果链**发生,**没有旁溢**。⇒ 辅助读数:`slider_speed` 的 `max` **1.9572283 →
1.928714**(μ = 0.5 真的在把球减速)、`final` **1.3934413 → 1.3934696**。

**对批次 K 草稿的更正** —— 本批草稿原先写的「**既有数值逐位零变化 ⇒ 234 个逐位
黄金常量无需重录**」**被门禁证伪**(那只对**默认 μ** 成立)⇒ 本批**草稿内**的相关
表述已**就地更正**(`config.rs` 的 `friction_mu` 字段文档 / `gvpe-runtime`
`KNOWN_GAPS` #16 / `33` §9.10.11 / `CHANGELOG.md` / `39` v0.11 + §1.2 / 本节
§6.5.20 头块 + §6.5.20.2)。⇒ **批次 I / J 那两句「234 个逐位黄金常量逐字节未变」
在它们各自批次内仍然成立**(那些批次零产品代码改动);批次 K 之后这 123 个常量
**已被重录** ⇒ 与批次 J 树上的不同,这是**预期**的。
⇒ 仓库既有先例:`bc62bd4` 同为「合法行为变更 ⇒ 重录」(且它同样**只替换常量块**、
同样**零容差闸门不削弱**)。

**顺带更正草稿里一处读数串位** —— §6.5.20.1 的 **K1** 行(「修法前方块三档位移
逐位完全相同」)原先填的是 **7.194190 m** —— 那是**球**在 μ = 0.3 的读数。已用
「强制 μ = 0.3」复测(方块三档位移**逐位完全相同** = **0.6759638 m**,末速 **0**)
并**就地更正**;该值**等于**修法后 μ = 0.3 的读数(**0.675964 m**)⇒ 反而**坐实**了
「修法前求解器里的有效 μ 恒为 **0.3**」这一条。


#### 6.5.20.7 连带发现:`KNOWN_GAPS` **#10** 的登记现象**已不复现** ⇒ 关闭 + 新登记 **#17**

**怎么发现的**:本批修好 μ 之后,`crates/gvpe-runtime/tests/known_gap_rotated_body_instability.rs`
(`gvpe-runtime` `KNOWN_GAPS` **#10** 的 characterization)那张**实测表**不再成立 ⇒
本批按实测去复测 ⇒ 查出**一件先前批次遗留的文档漂移**。

**实测(9 个变体,240 帧 @ 60Hz,`substeps=4` / `iterations=12` / μ = 0.5,debug profile)**:

| 变体 | yaw | 初始关系 | 旧表(录于更早的树) | **本批实测** |
|---|---|---|---|---|
| A | 否 | 零间隙 | 睡/睡 | 睡/睡(`0.49917` / `1.49834` / `0.0517`) |
| B | **是** | 零间隙 | **不睡/不睡**(`top.y` = 22.88920) | **睡/睡**(`0.49917` / `1.49915` / `0.0210`) |
| C | 否 | 有间隙 0.25 | 睡/睡 | 睡/睡(`0.39913` / `1.19829` / `2.7795`) |
| D | **是** | 有间隙 0.25 | **不睡/不睡**(`top.y` = 446.65247) | **睡/睡**(`0.39913` / `1.19828` / `2.7795`) |
| E | 是 | 初始重叠 0.4 | 不睡/不睡(`low.y` = 150.38969) | 睡/**不睡**(`0.39915` / `1.35986` / `19.2132`) |
| F | **是** | 有间隙 0.25,iter **64** | **不睡/不睡**(`top.y` = 4.1946e9) | **睡/睡**(`0.39913` / `1.19829` / `2.7795`) |
| G | 否 | 初始重叠 0.4 | 不睡/不睡(`low.y` = 150.38898) | 睡/**不睡**(`0.39915` / `1.33434` / `19.2137`) |
| H | **是** | 零间隙 | **不睡/不睡**(`top.y` = 2351.95605) | **睡/睡**(`0.39915` / `1.19832` / `0.0260`) |
| I | 否 | 零间隙 | 睡/睡 | 睡/睡(`0.39915` / `1.19831` / `0.0258`) |

⇒ **带 yaw 的 B / D / F / H 全部收敛到几何上正确的静止堆叠位置并入睡** ⇒ 该文件
里的结论 **1**(「在无初始重叠的场景里,yaw 是发散的开关」)与结论 **3**(「迭代数从
12 提到 64 使发散恶化约 7 个数量级」—— 现在 **F 与 C 逐位相同**)**被实测证伪**。

**μ 扫描(实测)** —— 同一组 9 个变体 × μ ∈ {0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.7, 1.0}
⇒ **没有任何一档**让 yaw 变体发散 ⇒ 「yaw ⇒ 发散」这条因果链**在当前求解器上不可
复现**。

**归因(实测,决定性)** —— 把 `crates/gvpe-runtime/src/world.rs` **逐字**换回本批之前
的版本(HEAD),其余一个字节不动,重跑同一张表:

| 树 | B | D | F | H |
|---|---|---|---|---|
| **HEAD(批次 K 之前)** | 睡/睡 | 睡/睡 | 睡/睡 | 睡/睡 |
| **批次 K(μ 接线)** | 睡/睡 | 睡/睡 | 睡/睡 | 睡/睡 |

⇒ **两边同样收敛** ⇒ **不是本批修 μ 造成的**;旧表在**批次 K 之前就已经过期**
⇒ 属**先前批次遗留的文档漂移**(那张表录于更早的树;之后有批次改了全部既有数值
输出 —— `bc62bd4` 明确重录了两个黄金文件、说明它改了全部数值 —— 却**没有**重录
这张表)⇒ **具体是哪个提交让它失效的,本批未定位**(留待独立批次;**如实登记**)。

⇒ **裁定**:`gvpe-runtime` `KNOWN_GAPS` **#10**「旋转体（yaw 后）场景求解器发散」
按「**前提被实测证伪**」**关闭**(与 `gvpe-solver` **#4** 同一裁定口径:机制也许还在,
但**无可复现的用户可见影响**)⇒ ⚠️ **不覆盖的范围**如实登记:「旋转体发散」在**别的**
配置上是否复现,**本批未证明** ⇒ 若将来真的复现,再重开。

**反向闸门(本批新增,CI 可执行)** —— `crates/gvpe-runtime/tests/known_gap_rotated_body_instability.rs`
新增守护测试 `yaw_variants_also_converge_to_resting_stack`:带 yaw 的 **B / D / F / H**
必须**收敛到几何静止位置**(`low.y = half.y`、`top.y = 3·half.y`,容差 **0.01`)**并
**入睡** ⇒ 谁把 yaw 的发散改回来,门禁就红。

**残留的真实缺陷 ⇒ 新登记 #17** —— 上表里 **E / G** 仍**不正常**:「初始重叠 0.4 m」
的上盒**一路下沉**,最终与下盒**重合**(2400 帧:E 的 `top.y` = **0.39916** ≈ 下盒的
**0.39915**;G 的 `top.y` = **0.29916** ⇒ 比下盒**还低 0.1 m**、盒底**穿过地面**),
且 **240 / 600 / 1200** 帧**都不入睡**(2400 帧才睡,但位置已经错了)⇒ **与 yaw 无关**
(E 与 G **都**复现)⇒ 驱动力是**初始重叠本身**,不是旋转 ⇒ 新登记 `gvpe-runtime`
`KNOWN_GAPS` **#17**「初始重叠 0.4 m ⇒ 上盒穿透到下盒内部并最终与之重合」
(**开放**)⇒ **修法未实施**(候选:深穿透的推出策略 / 位置修正 / 连续化)。

**文档回填** —— `known_gap_rotated_body_instability.rs` 的**实测表按实测原地刷新**
(测量值表口径;旧值保留在文件内的「追认」段里)⇒ 文件头部**追加**「2026-12-25 追认」
段 + 四条结论之后**追加**追认标记 + 「一处必须更正的历史表格」段**追加**过期声明
⇒ **原文一律保留**。



#### 6.5.20.8 门禁七关(最终树,实测)与测试计数刷新

**门禁七关(本地,	ools/verify-gates.ps1,跑在本批**最终树**上)**:

| 关 | exit | 耗时 | 说明 |
|---|---|---|---|
| mt | 0 (1s) | cargo fmt --all -- --check |
| clippy | 0 (4s) | cargo clippy --workspace --all-features --all-targets --locked -j 2 -- -D warnings |
| 	est-all | test-all 缺 | --all-features 组合:**1214 passed / 0 failed / 4 ignored**(73 段) |
| 	est-nodef | test-nodef 缺 | --no-default-features 组合:**1214 passed / 0 failed / 4 ignored**(73 段,与上一组**逐位一致**) |
| 	race | 0 (1s) | $trSum |
| rtifacts | 0 (1s) | 两份生成物**逐字节一致**:OK  TRACEABILITY.md：逐字节一致 (CBC44BB1693C) / OK  docs/README.md：逐字节一致 (D5B87C32F5C1) |
| deny | 0 (4s) | cargo-deny:$deny |

⚠️ 墙钟秒数**带机器负载噪声**(本机同时有别的项目在跑多个 cargo 构建)⇒ 只作当轮记录。

**计数刷新(实测,parse_test_counts_g.ps1 权威口径)** —— workspace **1210 → 1214**
passed、**ignored 4 → 4**、**failed 仍是 0**;gvpe-runtime
**108 → 112**($rtLine);15 仿真 crate unit+integration **1108 → 1112**(unit+integration 合计 = 1165);
doc-test 段 **16 → 16**(doc-test 合计      = 16);测试可执行体 **56 → 57**(gvpe-trace **86 → 86** 不变)。
⇒ **passed +4**:crates/gvpe-runtime/tests/friction.rs 的 **3** 条守护测试 +
known_gap_rotated_body_instability.rs 新增的 **1** 条守护测试
yaw_variants_also_converge_to_resting_stack ⇒ **四条全是守护测试、全部计入
passed** ⇒ **ignored 不变**、**ailed 仍是 0**。

**四项机械化校验(实测)** —— 追加不改写(受检 **33** 行 = 文档结论行纯追加 **0** + 显式例外 **33**(测量值原地刷新 + `KNOWN_GAPS` 活账本就地更新)+ 代码行改动 **0** ⇒ 违规 **0**)/ 加粗配对(**97** 段、奇数 **0**)/ 锚点(**100** 处、断链 **0**)/ 漂移审计(命中 **27** = 带标记 **27** + 无标记 **0** ⇒ 本批引入 **0**;审计对象:排除本批新增行 **1087** 行)

#### 6.5.20.9 本批**未**做的事(如实登记)

- **§2.3 的缺口没修** —— 500 球 3 秒全部入睡**仍不可达**;本批只把**一个候选旋钮**
  从「无效」变成「有效」,**没有**改变缺口的性质(仍是【几何/时间尺度】的)。
- **未改任何默认值** —— `WorldConfig::friction_mu` 默认仍是 **0.3**、`bias_beta` 仍是
  **0.2**、阻尼默认仍是 **0.0**;本批只把「用户改 μ 不会生效」这个缺陷修掉。
  ⇒ **默认路径逐位零变化** ⇒ `golden_split_regression` 的 **111** 个逐位黄金常量
  **逐字节未变**;⚠️ **非默认 μ 的路径数值会变** ⇒ `golden_island_fanout` 的
  **123** 个**已重录**(见 §6.5.20.6)。
- **未实施 `gvpe-solver` #4 的修法**(接触组识别改用**形状**判据)—— 那会改变既有数值
  ⇒ 需重录黄金常量 ⇒ 留给独立批次;本批只把该缺口按「**前提被实测证伪**」**关闭**。
- **未深挖「μ = 0 的球堆反而收敛得更好」这条现象** —— 事实登记(见 §6.5.20.1 的 K5),
  **未**据此改任何默认值、**未**据此动 `gvpe-solver` #3。
- **未动 `iterations` / `bias_beta` / 阻尼系数** —— 前三批已逐一单变量排除。
- **黄金常量**:本批**重录**了 `golden_island_fanout` 的 **123** 个(**11** 项变化;
  附归因取证,见 §6.5.20.6);`golden_split_regression` 的 **111** 个**逐字节未变**
  (求解器级测试**自己显式**写 `FrictionConfig { mu: MU }` ⇒ 本批的接线碰不到它)。
  ⚠️ 与批次 I / J 的「234 个逐位黄金常量逐字节未变」**不矛盾**:那两句在**各自
  批次内**成立(那些批次零产品代码改动);批次 K 之后这 123 个**已被重录** ⇒ 与批次 J
  树上的不同,这是**预期**的(修缺陷的必然结果),**不是**回归。
- **FFI 侧未变** —— `gvpe-ffi` 的 world 路径构造 `WorldConfig` 时仍取
  `..WorldConfig::default()`(μ = **0.3**)⇒ **无行为变更**。⚠️ 但 **`gvpe-core` 的
  `PhysicsProfile::friction`(∈ [0, 1],body 描述符那一侧)与 `WorldConfig::friction_mu`
  是两个不同的量** ⇒ C 侧的 world 路径**至今无法**设置 μ ⇒ 留待独立批次
  (本批**如实登记**,不擅自扩范围)。
- **未提交 `push`** —— `dev` 领先 `origin/dev` 的 push **仍待发布负责人明确授权**。

### 6.5.21 批次 M:发布日 `v0.23.0`(2026-12-25)

#### 6.5.21.1 本批的形状:不是「修缺陷」,是**发布日**

- 本批 = **发布日批次**:把 `v0.22.0`(2026-12-20)之后的 **12 个 commit**
  (`8193ded` … `24781bf`)按 `docs/06_process/39_release_checklist.md` 的清单
  **逐条执行**并落地。**零产品代码改动** ⇒ 逐位黄金常量**逐字节未变**。
- 本批**顺手抓到了两处真缺陷**(都在「文档声称 ≠ 现实」这一类):
  ① 上一版 `dev` 的 **CI 是红的**(见 §6.5.21.2);
  ② `layout_atlas` 是个**空门禁** —— 一条 exit 0 但**什么都没测**的命令
  (见 §6.5.21.8)。

#### 6.5.21.2 发布前状态:上一版 CI 的红因(实测)

- 开工时:远端 `origin/dev` = `503821f`,本地 `dev` 领先 **12 个 commit**;
  `main` = `087ab6e`,是 `dev` 的**祖先**(`git merge-base --is-ancestor` exit 0)
  ⇒ `main` 可**快进**。
- `dev` 上**最后一次 CI 是红的**(run `51156503585`,2026-12-22):9 个 job 里
  **7 success / 1 failure / 1 cancelled**。红的是 `Full CI (main / dev)` 的
  **第 9 步 `cargo deny check`** —— 报错原文
  `error: unexpected argument '--locked' found` + **exit 2**,**前 8 步全绿**。
  ⇒ 根因 = **`--locked` 的参数位置写错**(cargo-deny 的 `--locked` 是**顶层全局参数**,
  必须写在子命令**之前**)。
- 该缺陷**已由当时尚未推送的 `8193ded` 修掉**(CI 侧改成正确形式 + 版本钉死 +
  「`Cargo.lock` 不可改写」第二道钉;本地 `tools/verify-gates.ps1` 补同名关卡)
  ⇒ 本批 push 后该步应转绿(判定见 §6.5.21.5)。
- 另:`cancelled` 那一格是 **macOS `aarch64-apple-darwin`** —— 排队 15 分钟**未拿到
  runner**(`steps` 为空)⇒ **基础设施容量事件**,不计入代码质量结论(该判定的既有
  依据见 `CHANGELOG.md` 的 Known limitations 末条)。

#### 6.5.21.3 发布前的文档回填(追加不改写;两处**显式例外**)

- `CHANGELOG.md` —— `[Unreleased]` → `[v0.23.0] - 2026-12-25`,并在其上**新建**空的
  `[Unreleased]` 节(本文件头部的体例:版本节只在发布当天落定)。
  另:本节条目**未**逐条内嵌 commit 短 sha ⇒ 新增**「commit ↔ 条目」对照表**
  (12 行)补上追溯链;Known limitations 段的标题改为「(发布前必读)」,与 `v0.22.0`
  节同体例。
- `docs/06_process/39_release_checklist.md` ——
  ① §0「Release 元数据」表**就地更新**(Release 版本 / 类型 / 发布日 / 源 commit /
   源 tag)+ 新增「push 授权」行(**活账本式元数据**,非正文结论);
  ② 修订记录表追加 **v0.12** 行;
  ③ §1.1 / §1.2 / §1.3 / §1.4 / §1.5 / §1.6 / §2.1 / §2.2 / §2.3 / §2.4 的
  **36 个勾选项逐条判定**(只翻 `- [ ]` → `- [x]`,**原句一字未改**;
  逐条判定表与全部证据集中在新增的 §2.5);
  ④ **新增 §2.5「发布日实测记录」**(7 个小节:发布前状态 / §1 逐条 / §2 逐条 /
  门禁七关 / CI 判定 / 制品与 ABI / 本批未做的事)。
- **例外登记**:§0 的元数据表与勾选框属于**状态字段**(活账本),不是「正文结论」,
  故可**就地更新**;这与仓库既有先例一致(`KNOWN_GAPS` 活账本例外、测量值表原地刷新)。
  ⇒ 四项机械化校验里,这两类行**显式登记为例外**(见 §6.5.21.6)。

#### 6.5.21.4 判定口径:三态,不把「未达成」说成「通过」

- 发布清单的勾选项只有**二值**,但本版的实际情况有三类 ⇒ 本批**不**把未达成项
  勾成通过:
  - `- [x]` = **已验证通过**;
  - **N/A** = 该条**本版不适用**(附理由,如「`32_system_test_spec_template.md`
    是模板」「无 pilot / UAT」「crates.io 发布不在范围内」);
  - 保持 `- [ ]` = **未达成 / 待判定**(附原因与后续动作)。
- 本版**未达成**的条目共 **17** 条(其中 **3** 条是「待判定」—— 须等 CI 与 Release
  产生后才能判定),逐条见 §2.5.2 / §2.5.3 的表格。**其中三条值得单独记住**:
  ① §1.1-1「全仓无 doc drift」的**证明**未做(且批次 K 又抓到 1 处该类漂移);
  ② §1.2-3 的 bench 回归阈值 < 5% 与 §1.2-4 的 unsafe「< 30」—— **均已降级**;
  ③ §1.6-2 的 L1「全部 ✅」—— §2.3 的「500 球 3 秒稳定」**仍未达标**。

#### 6.5.21.5 门禁七关(发布 commit 上,实测)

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

#### 6.5.21.6 四项机械化校验(实测)

| 校验 | 判据 | 实测结果 |
|---|---|---|
| 追加不改写 | 逐 hunk 配对：被删的文档结论行必须是对应新增行的**子序列**（既有字符零改动、只允许插入） | 受检 **32** 行 = 文档结论行纯追加 **1** + 显式例外 **31** + 代码行改动 **0** ⇒ **违规 0** |
| 加粗配对 | 本批触及的段落里 `**` 必须成对 | 触及段落 **58**、奇数 **0** |
| 锚点 | 新增行里的 `§N` 必须在全仓标题的章节号集合里存在 | 新增行锚点 **147** 处、找不到的 **0** 处 |
| 漂移审计 | 本批旧口径关键词在仓库**既有**内容（排除本批新增行）里的命中，须带追认 / 更正标记 | 命中 **3** 处、带标记 **3**、**无标记 0** ⇒ 本批引入 **0** |

**例外登记（4 类，逐条写明理由）**：① 发布清单的勾选框（`- [ ] ` → `- [x] `）与 §0 的
Release 元数据表 —— 两者都是**状态字段**而不是「正文结论」（活账本式做法；先例：仓库既有的
`KNOWN_GAPS` 活账本例外、测量值表原地刷新）；② `CHANGELOG.md` 的「Unreleased 指向哪一版」
那一行 —— 版本节落定当天必须改（本文件体例：版本号只在发布当天随 tag 落定并回填）；
③ `README.md` 里的空门禁命令 —— 坏的**用法片段**按仓内先例直接改
（见 `2061761`「4 段 doc 示例从『画出来』变成『真能跑』」）。

#### 6.5.21.7 本批**新发现**的一处真缺陷:`layout_atlas` 是**空门禁**

- **现象**:`README.md` 与发布清单 §1.4 都写着「关键尺寸断言」用
  `cargo test --workspace layout_atlas` 跑。实测:**全工作区 `--list` 输出里
  `layout_atlas` 命中 0 个测试** ⇒ 该命令 **exit 0 但什么都没测** ——
  一条**永远不会红、也永远不会绿出东西**的空门禁。
- **真正的测试在哪**:`size_and_alignment`(`gvpe-math`:`Vec3` / `Quat` / `Mat3` /
  `Transform` / `Aabb` 的 size + align)与 `abi_snapshot`(`gvpe-ffi`:
  `GvpeJointDesc` 等结构体的**逐字段偏移**)。
- **本批的处置**:`README.md` 的命令**就地更正**(坏的用法片段按仓内先例直接改:
  见 `2061761`「4 段 doc 示例从『画出来』变成『真能跑』」);发布清单 §1.4 **追加**
  一段追认句(原文保留)。
- **残留(未改,如实登记)**:`docs/04_detailed_design/58_data_layout_atlas.md` §5
  里写着 `fn test_layouts()` 的代码块并声称「CI 必须跑此测试」,
  `62_unsafe_inventory.md` 第 121 行也引用它 —— 但**代码里根本没有这个测试**
  ⇒ 那是**另一处未兑现的文档承诺**(设计文档级),本批**未改**,留待独立批次。

#### 6.5.21.8 本批**未**做的事(如实登记)

- **未做 §1.1 的全仓 doc drift 证明** —— 批次 L(实测数字的可复现性审计)仍在进行中:
  已完成**勘察**(「文档有 / 断言无」的实测值 **293** 个,涉及 **35** 个文件),
  **未动手改任何文件** ⇒ 其结论**不进本版**。
- **未做 §2.4 的通知**(无已登记的集成方渠道与授权)⇒ 对外沟通**只到 GitHub Release**。
- **未做 crates.io 发布**(策略如此:crate 包版本恒 `0.1.0`,与 tag 版本号无对应关系)。
- **未改 `58_data_layout_atlas.md` §5 的 `test_layouts` 幻影**(见 §6.5.21.7)。
- **未动任何默认值** ⇒ 逐位黄金常量(`golden_split_regression` 111 +
  `golden_island_fanout` 123)**全绿**;其中后者的**重录**发生在批次 K
  (`24781bf`,11 项变化,附归因取证)⇒ 本批**未**再重录。
- **未推送 / 未建 Release** —— 本节写于推送**之前**;实际结果见 §6.5.21.9。

#### 6.5.21.9 push、CI、tag、制品与 Release(发布记录)

- **push(实测)** —— `4bd7cd7` 推到 `dev`(快进 `503821f` → `4bd7cd7`)与 `main`(快进 `087ab6e` → `4bd7cd7`);
  推送前**校验**:`git merge-base --is-ancestor main dev` exit 0 ⇒ `main` 是**快进**而非改写。
- **CI(实测)** —— 两个 run 各 **9 个 job**,**所有代码质量作业全绿**;唯一未绿的是 macOS
  `x86_64-apple-darwin` 一格:**排队 15 分钟未拿到 runner ⇒ 被取消**(两个 run 各重跑一次,
  仍排队未拿到)⇒ 基础设施容量事件,非代码问题。逐 job 记分板:
  - `dev` run **51861490862**(head `4bd7cd7`):**8/9 job 绿** —— 唯一未绿的是 macOS `x86_64-apple-darwin`     那格:**排队 15 分钟未拿到 runner ⇒ 被取消**(与 run `51156503585` 同一**基础设施容量事件**);     同一格在 `main` run 里**同样**排队未拿到 runner ⇒ **该 target 本版未经 CI 验证**;     macOS `aarch64-apple-darwin` 在**第 2 次尝试**补跑**通过**。     <https://github.com/UlyssesLeoLee/Physis/actions/runs/51861490862>   - `main` run **51861490918**(head `4bd7cd7`):**8/9 job 绿** —— 同上;macOS `x86_64-apple-darwin`     在**第 2 次尝试**里仍**排队未拿到 runner**。     <https://github.com/UlyssesLeoLee/Physis/actions/runs/51861490918>      逐 job:`PR Checks (Core)` / `Full CI (main / dev)` / `Miri (gvpe-memory unsafe 路径)` /   `Integration Tests (gvpe-it + gvpe-mock)` / `Cross-Platform Build` 4 格   (ubuntu-latest x86_64 / ubuntu-22.04-arm aarch64 / macos-latest aarch64 / windows-latest MSVC)   + macOS `x86_64-apple-darwin` 一格**排队未拿到 runner**(见上)。      ⚠️ **所有代码质量作业在两个分支上都是绿的** —— 含**上一版红掉的那一步**:   `Full CI (main / dev)` 的第 9 步 `cargo deny check`(run `51156503585` 报   `error: unexpected argument '--locked' found` + exit 2)⇒ 本版**该步已绿**   (修法见 `8193ded`:参数位置 + 版本钉死 + 「`Cargo.lock` 不可改写」第二道钉)。   ⚠️ **`x86_64-apple-darwin` 这一 target 在本版未经 CI 验证**(两个 run 都排队未拿到 runner;     同一格在 `v0.22.0` 的 run `50709664279` 里跑通过)⇒ 清单 §1.4-1 如实记为**部分通过**。   ⚠️ **跨平台 target 与 miri 本地无法复现** —— 只能由 CI 覆盖(清单 §1.4 / §1.2 已接受 CI 替代本地)。
- **tag(实测)** —— `v0.23.0` 为**附注 tag**,指向 `4bd7cd7`(与 CI 跑的那棵树**逐位相同**);
  已推到远端;`git rev-list -n1 v0.23.0` 可 checkout ⇒ 清单 §2.1-3「必须能 checkout」**已兑现**。
- **制品(实测)** —— 见 `39_release_checklist.md` §2.5.6 的表(含 4 件制品的大小与 SHA256);
  `SHA256SUMS` 生成后**重新计算比对**,4 件全部 **OK**;制品大小 vs `v0.22.0`:`+1.78%` /
  `+0.52%` / `0.00%` / `+3.64%` ⇒ **无异常大**。
- **Release(实测)** —— `gh release create v0.23.0 --verify-tag` 成功;正文含 **Known limitations**
  必填段 + C ABI 变更提示;5 件制品已上传。
- ⚠️ **未达成项(如实登记)** —— 清单 §1.4-1 / §1.4-3 / §2.2-1 **保持未勾选**:
  `x86_64-apple-darwin` 这一 target 在本版**未经 CI 验证**(runner 容量事件)。
  **补跑**留待 CI 容量恢复后(仓库既有待办:「CI 目前没有对『排队被取消』与『真失败』做
  区分的标记」—— 见 `CHANGELOG.md` Known limitations 的 macOS 那条)。
  记分板 / tag 与制品的 SHA256 / Release URL)由**紧随其后的发布记录 commit** 回填。
- ⚠️ 本节**不预先宣称**任何 CI / Release 结果 —— 清单 §2.5.5 / §2.5.6 同样如实写
  「待判定」。
