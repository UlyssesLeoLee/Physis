# 构建验证清单 (Build Verification Checklist)

> 本文件记录**在干净 clone 上**应跑过的清单,作为集成 / 验收前的强制门。
> 每合并一个相关 crate 到 main,务必按本清单跑一遍。

> 修订历史:
> | 版本 | 日期 | 修订人 | 摘要 |
> |---|---|---|---|
> | v0.1 | 2026-08-26 | 架构师（Mavis 接手 agent per DEC-008） | 初版 (v0.5 基线) |
> | v0.2 | 2026-09-19 | 架构师（Mavis 接手 agent per DEC-008） | 同步当前 12 crate / 357 tests 状态;补 mock / it 跑测步骤;补 gvpe-ffi mock feature 启用 |
> | v0.3 | 2026-10-03 | 架构师（Mavis 接手 agent per DEC-008） | 同步 13 crate / 509 tests 实测状态（v0.10 四域并入后）;补 gvpe-ffi v0.10 入口与 gvpe-island 说明 |

## 1. 前置条件

- Rust toolchain ≥ **1.75**(推荐 stable 最新,**不**需要 nightly)。
  - `rustup default stable`
  - 可通过 `rust-toolchain.toml` 自动选择
- Cargo 1.75+
- Git
- Windows / Linux / macOS 任一(已实测 Windows + Rust 1.95 stable;Linux / macOS CI 阶段再补)。

## 2. 验证步骤

### 2.1 工具链确认

```bash
rustc --version   # 应 ≥ rustc 1.75.0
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

# MSRV 验证(可选,但 CI 必跑)
rustup install 1.75.0
cargo +1.75.0 check --workspace
```

### 2.3 全部测试 (~3-5 min,509 tests)

```bash
cargo test --workspace
```

如果失败,**不**直接 merge。优先看 `build_*.log`(`cargo test` 默认 stdout)。

### 2.4 关键 crate 单独跑

| Crate | 命令 | 用途 |
|---|---|---|
| `gvpe-math` | `cargo test -p gvpe-math` | 62 tests,基础数学 |
| `gvpe-core` | `cargo test -p gvpe-core` | 63 tests,Profile/Descriptor/Handle |
| `gvpe-memory` | `cargo test -p gvpe-memory` | 26 tests,Arena/Pool/Slab |
| `gvpe-shape` | `cargo test -p gvpe-shape` | 12 tests |
| `gvpe-collision` | `cargo test -p gvpe-collision` | 84 tests,SAP + BVH broad + GJK/EPA + SAT + 多点接触 |
| `gvpe-dynamics` | `cargo test -p gvpe-dynamics` | 19 tests,刚体动力学 |
| `gvpe-solver` | `cargo test -p gvpe-solver` | 34 tests,Sequential Impulse + warm-start + sleep |
| `gvpe-scheduler` | `cargo test -p gvpe-scheduler` | 16 tests,任务图 + 4 阶段 |
| `gvpe-island` | `cargo test -p gvpe-island` | 36 tests,union-find island + 顺序不变性 proptest |
| `gvpe-graph` | `cargo test -p gvpe-graph` | 13 tests,接口预留 |
| `gvpe-ffi` | `cargo test -p gvpe-ffi` | 65 tests,ABI 内嵌单测(27)+ ABI 布局快照(38) |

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

## 3. 已知坑

- `cargo check` 首次会从 crates.io 拉取依赖,约 1-2 分钟(取决于网络)。
- CI 多平台矩阵见 `.github/workflows/ci.yml`;v0.10.2 修订(2026-10-03)仅在
  **Windows + Rust 1.98.1 stable** 实测过,MSRV 1.75 / 跨平台 / `cargo deny`
  **未经本地验证**,需以 CI 结果为准。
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