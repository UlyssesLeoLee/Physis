# Changelog

本文件记录 Physis(GVPE)所有值得注意的变更。

格式遵循 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/),
版本号遵循 [语义化版本](https://semver.org/lang/zh-CN/)。

## 关于版本号与日期(重要)

- **本仓库当前没有任何 git tag**(`git tag -l` 实测输出为空),因此**尚不存在
  已发布的版本**。下方唯一的小节是 `[Unreleased]`。
- 本文件**不预填发布日期与发布版本号**。发布版本号取决于
  `BUILD_VERIFICATION.md` §6 记录的版本号策略决策(包版本恒 `0.1.0` 与
  路线图 v0.x 两套编号并存,尚未收敛),该决策未做出前不编造版本号。
- 条目内容取自 git 提交历史,括号内为 commit 短 sha 便于追溯。

## [Unreleased] — 待发布

> 下面按"从最早的 v0.3/v0.7/v0.9 基础能力,到 v0.10 的 C ABI 扩展"汇总。
> 每条都能在 git 历史中找到对应 commit;没有 commit 支撑的内容不写入本文件。

### Added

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

**可移植性 / 工程门禁(本轮)**

- 仓库根 `examples/`:两个已实测跑通的 Rust 侧使用示例(自由落体 / SAP 广相),
  并接入 CI 每次 PR 自动运行(`.github/workflows/ci.yml` 的
  "Examples (Rust 使用示例)" 步骤)。
- 仓库根 `CHANGELOG.md`(本文件)与仓库根 `examples/README.md`。
- `docs/06_process/39_release_checklist.md` 从空模板改为可执行清单。

### Fixed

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

### Changed

- MSRV 门禁改为只依赖 `cargo +1.75.0` 显式指定 toolchain,不再用
  `rustup override set`(override 若在步骤中途失败会残留在 runner 上),
  并补上此前缺失的**默认 feature 组合**检查。
- MSRV 步骤移除 1.75 的 clippy 组件安装 —— 该 job 从不在 1.75 上跑 clippy。
- 跨平台矩阵补记逐 target 的配对依据(其中 `macos-latest` 是 arm64 主机,
  `x86_64-apple-darwin` 一行属交叉编译)。
- `rustfmt.toml` 的 nightly-only 死配置已登记到 `BUILD_VERIFICATION.md` §3
  (实测:6 个选项在 stable 上被静默忽略,CI 与本地 nightly 的 fmt 结果可能不一致;
  本轮未改配置,仅记录)。

### Known limitations(发布前必读)

- **C 端无法构建场景**。`gvpe_ffi_runtime_create()` 无参数且内部固定使用
  `RuntimeDescriptor::empty()`,因此从 C 拿到的 runtime **恒为 0 body**;
  同时没有 `add_body` / `remove_body` / `set_gravity` 入口。结果是 C 侧的
  `step` 不会积分任何东西,`collision_query` / `*_transform` 也因索引越界而
  不可用。C ABI 目前只验证了**形状与 panic 安全边界**。
- **不产出 `cdylib`**。`gvpe-ffi` 的 `crate-type` 是
  `["staticlib", "rlib"]`,没有动态库,无法 `dlopen` / Unity `DllImport`。
- **MSRV 门禁不覆盖测试目标**。`cargo check` 不编译 `#[cfg(test)]` / `tests/`
  / `benches`;且因 `proptest 1.11.0` 声明 `rust-version = 1.85` > MSRV 1.75,
  直接加 `--all-targets` 会让门禁恒为红。修复路径见
  `BUILD_VERIFICATION.md` §2.11.3。
- **无 lockfile**。`.gitignore` 忽略 `Cargo.lock`,MSRV 门禁与 `cargo deny`
  每次重新解析依赖,结果随上游漂移(`BUILD_VERIFICATION.md` §2.8.2)。
- **`cargo deny` 从未本地执行过**。`deny.toml` 的静态审查结论与预期告警见
  `BUILD_VERIFICATION.md` §2.8.1。
- **跨平台 5 个 target 从未本地编译过**。本机只装了 host target 的 std,
  逐 target 核查见 `BUILD_VERIFICATION.md` §2.12。
- **版本号体系未收敛**。13 个 crate 的包版本恒为 `0.1.0`,而文档 / 路线图
  使用 v0.3–v0.10;两者并存且不互相映射(`BUILD_VERIFICATION.md` §6)。

[Unreleased]: https://github.com/UlyssesLeoLee/Physis/compare/HEAD...HEAD
