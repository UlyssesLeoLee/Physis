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
//! **v0.10 实现完成**（`feat/v0.10-island`）:
//!
//! - 并查集连通分量构建（[ `Islands::from_contacts` ] = 生产主入口，
//!   [ `Islands::from_aabbs` ] = 自包含 AABB 入口）;
//! - 确定性 island 编号 + 稳定批次顺序（机制见 `islands` 模块文档
//!   "确定性机制"四条）;
//! - 查询面：[ `Islands::island_of` ] / `count` / `sizes` / `largest` /
//!   `members` / `stats` / [ `Islands::batches` ]（调度器消费单元）/
//!   `handles`（桥接 `gvpe_scheduler::Stage::run(&[IslandHandle])`）;
//! - 退化输入全定义不 panic（NaN / Inf AABB、零 body、单 body、自环、重复对、越界）;
//! - 下一帧重建：[ `Islands::rebuild` ] = **全量重建 + 缓冲容量复用**（非增量）;
//! - 27 个单元测试 + 4 个 property-based 测试（顺序不变性 / 编号规范 /
//!   分组一致性）。
//!
//! 详见下方 `KNOWN_GAPS`。
//!
//! ## 已知缺口（`KNOWN_GAPS`）— v0.10 → v0.11 待补
//!
//! | # | 缺口 | 状态 | v0.10 现状 | v0.11 候选 |
//! |---|---|---|---|---|
//! | 1 | 帧间重建 | **开放** | [ `Islands::rebuild` ] = **全量重建** + `island_of_body` / `batches` 容量复用;无跨帧增量并查集、无未变部分复用 | 边集合差分 + 上一帧 `body → island` 表复用;稳态下只重算受影响分量 |
//! | 2 | 热路径分配 | **开放** | 边归一化临时缓冲（`Vec<ContactPair>`）**每帧分配一次**;两个大数组已复用容量 | 把边缓冲提升为 `Islands` 字段,或接 `gvpe-memory::Arena`（per GVPE-DOC-08 §7.1 `FrameScratch`）|
//! | 3 | 声明未消费的依赖 | **开放** | `gvpe-memory` 已在骨架声明但本轮**未实际使用**（内部存储用 `std::vec::Vec`）;`thiserror` 仅用于 `IslandBuildError` 一处 | 与 #2 一并落地（成员存储改 `Arena`，则 `Islands` 需重新论证 `Send + Sync`）|
//! | 4 | sleeping 语义 | **开放** | `IslandStats::singleton_count` 已暴露,但**无**"全 sleeping 岛整体跳过"的判定 | 接受调用方传入 sleeping 掩码,产出 `Islands::skipped_batches()` |
//! | 5 | 关节边 | **开放** | 只消费无向拓扑边,区分不出"接触"与"关节",也**不**区分边的类型 | 引入 `EdgeKind` 以便关节连接跨 island 时按设计断开或合并 |
//! | 6 | 重叠判定来源 | **开放** | [ `Islands::from_aabbs` ] 自带最小 SAP（为使 AABB 入口自洽 + 定义 NaN 行为）;生产应消费 `gvpe-collision::broad_phase` | 视依赖面决策是否改为薄适配层（会新增 `gvpe-collision` 依赖）|
//! | 7 | `deterministic` feature | **开放** | 与 `gvpe-core` / `gvpe-collision` 同名对齐 per DEC-006 的**占位**开关;本 crate 无条件确定性（无浮点排序 / 无 `HashMap` / 无线程）| 若 v0.11 引入并行构建,以此开关切换"串行规范序"与"并行分块后按代表元归并" |
//! | 8 | 性能基准 / miri | **开放** | **未做**（无 `[[bench]]`;未跑 miri）| v0.11 补 criterion 基准（10k body 扫描耗时）与 miri |

#![deny(unsafe_op_in_unsafe_fn, missing_debug_implementations, missing_docs)]
#![warn(non_ascii_idents)]
// 与 `gvpe-memory` / `gvpe-collision` 对齐：
// - `missing_const_for_fn`: 原始 allow 理由是本 crate 声明的 MSRV 1.75,
//   `Vec::new()` 等在该版本尚未稳定为 `const`，故不强行 const 化。
//   MSRV 已于 2026-10-06 迁到 1.98.1，该理由已不成立（本地实测 rustc 1.98.1
//   下 `const fn` 内 `Vec::new()` 编译通过）。`allow` 属性本批保留不动。
#![allow(clippy::missing_const_for_fn)]

mod id;
mod islands;
mod union_find;

pub use id::{BodyIndex, ContactPair, IslandId};
pub use islands::{IslandBatch, IslandBuildError, IslandStats, Islands};

#[cfg(test)]
mod tests;
