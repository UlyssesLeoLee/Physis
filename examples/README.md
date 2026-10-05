# Physis 使用示例

本目录放**可直接运行**的 Rust 侧示例,对应 `README.md` 的 "How to use" 一节。

## 目录结构

```
examples/
  README.md          <- 本文件
  rust/
    Cargo.toml       <- 独立 workspace(见下方"为什么是独立 workspace")
    src/bin/
      free_fall.rs   <- 示例 1:半隐式 Euler 自由落体(gvpe-math + gvpe-dynamics)
      broad_phase.rs <- 示例 2:SAP broad phase 粗筛(gvpe-math + gvpe-collision)
```

## 怎么跑

```bash
# 前置:Rust 1.98.1(仓库根 rust-toolchain.toml 已钉死 channel = "1.98.1",会自动选中)

cargo run --manifest-path examples/rust/Cargo.toml --bin free_fall
cargo run --manifest-path examples/rust/Cargo.toml --bin broad_phase
```

两个示例都以 `exit code 0` 结束;若 API 演化导致示例腐坏,`free_fall` 与
`broad_phase` 里的 `assert!` 会先失败。CI 的 `pr-checks` job 每次 PR 都会跑
这两条命令(见 `.github/workflows/ci.yml` 的 "Examples (Rust 使用示例)" 步骤)。

### `free_fall` 的实测输出

```
step |      t |      y |  vel_y
-----+--------+--------+--------
   0 |  0.0000 |  0.000 |  0.000
  10 |  0.1667 | -0.150 | -1.635
  20 |  0.3333 | -0.572 | -3.270
  30 |  0.5000 | -1.267 | -4.905
  40 |  0.6667 | -2.235 | -6.540
  50 |  0.8333 | -3.474 | -8.175
  60 |  1.0000 | -4.987 | -9.810

OK: t=1s y = -4.9867（半隐式闭式解 -4.9868）
    解析解 -4.9050，差 -0.0817 = a*dt/2
```

注意 y 值比解析解 `-4.905` 低约 `0.0817`,恰为 `a*dt/2 = -9.81/120`。
这是半隐式 Euler 的**一阶位置误差**(速度是二阶精度),不是 bug。
详见 `src/bin/free_fall.rs` 顶部注释。

## 为什么 `examples/rust` 是独立 workspace

仓库根 `Cargo.toml` 是**虚拟 manifest**(只有 `[workspace]`,没有 `[package]`),
所以根目录的 `examples/` 不会被 cargo 当作 example target —— 根 workspace 根本
没有 `[[example]]` 机制可用。

如果直接在 `examples/rust/` 放一个 `Cargo.toml` 而不做处理,cargo 会报:

```
error: current package believes it's in a workspace when it's not:
workspace: <repo>/Cargo.toml
```

cargo 给出的三种解法里,只有一种**不需要**改仓库根 `Cargo.toml`:

1. 把包加进根 manifest 的 `workspace.members` —— 会把示例变成 workspace 成员,
   于是 `cargo build --workspace` 也会编译它(需要改根 `Cargo.toml`);
2. 把包加进根 manifest 的 `workspace.exclude` —— 同样需要改根 `Cargo.toml`;
3. **在本包的 manifest 里加一张空的 `[workspace]` 表** —— 本包自成一个 workspace
   根,不再向上查找,不需要改任何其他文件。

本目录采用方案 3,所以 `examples/rust/Cargo.toml` 顶部第一段就是 `[workspace]`。

代价:示例不参与根 workspace 的 `cargo build/test/clippy --workspace`、不受
`[workspace.lints]` 约束、也不共用 `Cargo.lock`。因此 CI 里用显式的
`--manifest-path` 单独跑(见上)。

## 当前示例覆盖的 API 边界

| 示例 | 依赖的 crate | 覆盖的 API |
|---|---|---|
| `free_fall` | `gvpe-math` / `gvpe-dynamics` | `Vec3` / `Quat` / `RigidBodyState::dynamic` / `predict` / `integrate_semi_implicit` / `finalize` / `validate_dt` / `RigidBodyState::validate` |
| `broad_phase` | `gvpe-math` / `gvpe-collision` | `Aabb::new` / `broad_phase` |

**不在**示例范围内的:场景构建、`gvpe-solver` 的接触求解、跨引擎 C ABI 集成。
原因见 `README.md` 的 "How to use → C ABI:当前能做什么、不能做什么"。
