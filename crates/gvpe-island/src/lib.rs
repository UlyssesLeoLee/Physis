//! `gvpe-island`: 并行 island 检测与管理。
//!
//! 依据 `docs/01_architecture/09_parallel_design.md`（`GVPE-DOC-09`）: 把互相
//! 接触的 body 聚成 **island**（连通分量）,使 `gvpe-scheduler` 能在 island 粒度上
//! 并行调度,而不是在 body 粒度上串行。
//!
//! 本 crate 只负责 **拓扑层**（谁和谁连着 / 分几个岛 / 岛大小）;积分、投影、
//! 接触流形求解仍由 `gvpe-dynamics` / `gvpe-solver` / `gvpe-collision` 负责。
//!
//! 设计约束（对齐 workspace 其余 crate）:
//!
//! - **确定性优先**: island 编号必须稳定（同输入 → 同编号）,否则调度顺序不可复现。
//! - **零依赖扩张**: 只能依赖 `gvpe-core` / `gvpe-math` / `gvpe-memory`,
//!   **不得**依赖 `gvpe-graph` / `gvpe-vector` / `gvpe-compiler` / `gvpe-inference`
//!   / `gvpe-3dgs`（CI `AC-02` 门禁会 grep 拦截）。
//! - **`missing_docs` = deny**: 每个 `pub` 项都要有文档。
//!
//! ## 状态
//!
//! v0.11 骨架占位;实现由 `feat/v0.11-island` 分支补齐。
