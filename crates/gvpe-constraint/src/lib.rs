//! `gvpe-constraint`：接触流形 / 关节 → 求解器约束行的翻译层。
//!
//! 依据 [`GVPE-DOC-07`](../../../docs/02_modules/07_solver_design.md) §7.1、
//! [`GVPE-DOC-17`](../../../docs/04_detailed_design/17_detailed_design.md) §5.2 与
//! [`GVPE-DOC-18`](../../../docs/02_modules/18_joints_ccd_design.md) §18.1–§18.4。
//!
//! ## 本 crate 补上的那一环
//!
//! 链路上游是 `gvpe-collision`（**产出** [`ContactManifold`](gvpe_collision::ContactManifold)），
//! 下游是 `gvpe-solver`（**求解** [`ConstraintRow`](gvpe_solver::ConstraintRow)）。
//! `gvpe_collision` 的模块文档写明"不消费 `ContactManifold` 的求解器行
//! （属 `gvpe-constraint` crate，本 crate 仅产出）"，本 crate 就是那一层翻译：
//!
//! ```text
//! gvpe-collision        gvpe-constraint              gvpe-solver
//! ContactManifold  →  [normal, t1, t2] × 点数   →  Island.rows → Solver::solve
//! JointSpec        →  点行 / 距离行 / 角行
//! ```
//!
//! 约束行**绝不**作为图 `Constraint` 节点存在（`02_physics_ontology.md` §9 绑定规则）。
//!
//! ## 模块
//!
//! - [`contact`]：单流形 → 行（核心翻译 + 退化契约）；
//! - [`joint`]：关节数据表示（[`JointSpec`] / [`JointRow`]）与行生成；
//! - [`frame`]：全序规范化（顺序不变性）+ 帧级扁平行产出；
//! - [`warm_start`]：跨帧法向冲量缓存（[`WarmStartCache`]）；
//! - [`config`]：构建配置（[`ContactConfig`] / [`JointConfig`]）与统计
//!   （[`BuildStats`] / [`BuildReport`]）。
//!
//! ## 与 `gvpe_solver::ConstraintRow` 的字段对应
//!
//! | 行字段 | 本 crate 的来源（接触） | 本 crate 的来源（关节） |
//! |---|---|---|
//! | `body_a` / `body_b` | `ContactManifold::body_a` / `body_b` | `JointSpec::body_a()` / `body_b()` |
//! | `jacobian[0..3]` = `J_a_lin` | `-n` | `-axis`（点行）/ `0`（角行） |
//! | `jacobian[3..6]` = `J_a_ang` | `-(r_a × n)` | `-axis`（角行） |
//! | `jacobian[6..9]` = `J_b_lin` | `+n` | `+axis`（点行）/ `0`（角行） |
//! | `jacobian[9..12]` = `J_b_ang` | `+(r_b × n)` | `+axis`（角行） |
//! | `bias` | `-bias_beta · depth / dt` | `-bias_beta · C / dt`（角行恒 `0`） |
//! | `compliance` | 恒 `0`（Gen 1 硬接触） | `JointSpec::compliance()`（XPBD 字段预留） |
//! | `lambda` | warm-start 缓存命中值 | warm-start 缓存命中值（**生产仍恒 `0`**，见 `KNOWN_GAPS` #10） |
//! | `lower` / `upper` | 法向 `0 / +inf`；摩擦 `∓mu·|λ_n|` | 双边 `-inf / +inf` |
//!
//! 雅可比一律经 [`gvpe_solver::ConstraintRow::contact_normal`] /
//! [`gvpe_solver::build_friction_rows`] 构造，不自造布局——本 crate **不改**
//! `gvpe-solver` / `gvpe-collision` 的任何既有 pub 签名。
//!
//! ## 状态
//!
//! **v0.11 实现完成**（`feat/v0.11-constraint`）：
//!
//! - 接触翻译层：法向行 + 2 条切向行 / 点，行布局恒为 `[normal, t1, t2]` 三元组；
//! - 关节最小可用集：[`JointKind::Point`]（3 行）/ [`JointKind::Distance`]（1 行）/
//!   [`JointKind::Fixed`]（3 点行 + 3 角行）/ [`JointKind::Hinge`]（3 点行 + 2 角行）；
//! - 确定性：全序规范化（排序 + 内容去重）+ 固定拼接顺序，任意输入排列产出行序相同；
//! - 退化鲁棒：空流形 / 自指 / `NaN` 法线 / 零长法线 / 非有限深度 / 极端尺度
//!   / 缺 body / 退化关节全部不 panic，并有显式计数口径（[`BuildStats`]）；
//! - warm-start：键 = `(body_a, body_b, 点序)`，键序 `Vec` + 二分查找。
//! - 关节 warm-start：键 = 关节规格全内容（[`JointKey`]），逐行冲量按行序对齐
//!   （[`JointWarmStartCache`]）；**能力已落地但未接入运行时求解路径**，见
//!   `KNOWN_GAPS` #10。
//!
//! 详见下方 `KNOWN_GAPS`。
//!
//! ## 已知缺口（`KNOWN_GAPS`）— v0.11 → v0.12 待补
//!
//! | # | 缺口 | 状态 | 说明 |
//! |---|---|---|---|
//! | 1 | CCD（连续碰撞检测） | **明确不做** | `GVPE-DOC-18` §18.5 的保守推进属于 `gvpe-runtime` 帧阶段，不在本 crate；本 crate 只消费帧内流形 |
//! | 2 | 零穿透接触组的摩擦 box | **开放** | `Solver::sync_friction_bounds` 以"法向行 `\|bias\| > EPSILON`"识别接触组，故 `bias == 0` 的零穿透组不会被它同步，摩擦行沿用构建期边界（首帧 = 零宽度 = 无摩擦）。修它要改 `gvpe-solver`（本轮只读依赖） |
//! | 3.1 | 关节类型覆盖 | **部分关闭** | 已做 Point / Distance / Fixed / **Hinge**（铰链：3 点行 + 2 条垂直于铰链轴的角行，`GVPE-DOC-18` §7.1 的「垂直轴约束」）；`Slider` / 限位行 / 破坏性（breakable）留后续批次（数据表示按 `GVPE-DOC-18` §18.1 的 `JointRow` 预留位置扩展）。**铰链不做角度限位**：`JointRow::Hinge` 预留了限位行的位置（`GVPE-DOC-18` §18.1 的 `limit_row: Option<ConstraintRow>`），但本轮不产出 —— 限位需要**相对朝向**（当前只约束角速度、不修正角位置，见 #3.2），缺了它算不出限位角 |
//! | 3.2 | 固定关节角行语义 | **部分关闭** | 3 条角行按**世界轴**锁相对角速度且 `bias = 0`（不修正角位置误差）；相对四元数的角位置修正 + 任意初始朝向的相对角锁留 v0.12 |
//! | 4 | 恢复系数（restitution）无落点 | **开放** | `ConstraintRow` 无该字段，MVP SI 循环也不消费；`PhysicsProfile::restitution` 目前无法影响求解，需 `gvpe-solver` 侧扩展（只读依赖） |
//! | 5 | 热路径分配 | **部分关闭** | 所有批量入口是 `*_into(out)` 复用调用方缓冲；但 [`WarmStartCache`] 与单个 [`ContactConstraint`] 的内部存储仍是 `std::vec::Vec`，未接 `gvpe-memory` 的 `Arena` / `FrameScratch`（`08_memory_design.md` §7.1） |
//! | 6 | warm-start 键缺特征 ID | **部分关闭** | 键 = `(body_a, body_b, 点序)`；流形点数变化（裁剪 / 增删点）会导致点序错配，冲量错配到邻近点。精确匹配需 `gvpe-collision` 输出稳定特征 ID（需改动其 `ContactPoint`，本轮只读） |
//! | 7 | 关节 `compliance` 未被求解 | **部分关闭** | 字段已写入 `ConstraintRow::compliance`，但 `Solver` 的 MVP SI 步（`ConstraintRow::solve_single` / `Solver::solve_row`）不读该字段；XPBD 属第二世代（`07_solver_design.md` §6.2） |
//! | 8 | 性能基准 / miri | **开放** | 无 `[[bench]]`（工作区内无任何 crate 用 `[[bench]]`）；本 crate 全 safe、无 `unsafe`，miri 未跑 |
//! | 9 | `deterministic` feature | **占位** | 与 `gvpe-core` / `gvpe-collision` / `gvpe-island` 同名对齐的 DEC-006 占位开关；本 crate **无条件**确定性（无 `HashMap` 参与行序、无浮点不稳定排序、无线程） |
//! | 10 | 关节 warm-start 未接入求解路径 | **部分关闭** | **能力已落地 / 接线被上游阻塞**（2026-10-06 更新）：[`JointWarmStartCache`] + [`build_joint_rows_into_with_warm`] + [`build_frame_rows_with_warm`] 已可用（键 = 关节规格全内容，逐行对齐，键的失败模式写在 [`JointKey`] 文档里并有测试钉住），但 `gvpe-runtime` 调用的仍是冷启动的 [`build_joint_rows_into`] / [`build_frame_rows`]：生产里关节行**每个子步仍从零构建**。**本条现被上游阻塞**：接线的两半基础设施（求解结果写回 `self.rows`、warm-start 冲量真正施加到 body 速度）都还没就位 —— 见 `gvpe-runtime` `KNOWN_GAPS` #7 与 `gvpe-solver` `KNOWN_GAPS` #1/#2。**先接线会让关节行拿到虚高的 λ**（同接触行一样），故等上游修完再接。**2026-10-06 更新**：上游对 warm-start 的方向已拍板为「**降级为统计**」（保留旋钮与计数、明确标注不改变结果），故本条的**接线目标随该拍板一并冻结**，不再是「等上游修完就接」：出路 2（改求解器形态）被记为独立专项之前，接线**不做**。本 crate 侧的能力（[`JointWarmStartCache`] / [`build_joint_rows_into_with_warm`]）保持可用且有测试，等待专项立项 |
//!
//! ### 为什么「能力已落地」不等于「可以接线」（2026-10-06）
//!
//! 核查时才发现：**接触**侧的 warm-start 在生产里本来就是 no-op（缓存查得到、
//! 对结果零影响），而它之所以「看起来能工作」，是因为上游求解器把 λ 虚高了约
//! 1180×。关节侧若现在照同样的路子接线，会继承同一个缺陷。
//!
//! ## 安全政策
//!
//! - 无 `unsafe` 代码（全部 safe + 标量数学）；
//! - 所有公开类型实现 `Debug`（`workspace.lints` `missing_debug_implementations` 强制）；
//! - 所有公开项均文档化（`workspace.lints` `missing_docs` 强制）；
//! - 零依赖扩张：不依赖 `gvpe-graph` / `gvpe-vector` / `gvpe-compiler` /
//!   `gvpe-inference` / `gvpe-3dgs`（CI `AC-02` 门禁 grep 拦截）。

#![deny(unsafe_op_in_unsafe_fn, missing_debug_implementations, missing_docs)]
#![warn(non_ascii_idents)]
// 与 `gvpe-island` / `gvpe-collision` 对齐：
// - `missing_const_for_fn`: 原始 allow 理由是本 crate 声明的 MSRV 1.75,
//   `Vec::new()` 等在该版本尚未稳定为 `const`，故不强行 const 化。
//   MSRV 已于 2026-10-06 迁到 1.98.1，该理由已不成立（本地实测 rustc 1.98.1
//   下 `const fn` 内 `Vec::new()` 编译通过）。`allow` 属性本批保留不动。
#![allow(clippy::missing_const_for_fn)]

mod config;
mod contact;
mod frame;
mod joint;
mod warm_start;

pub use config::{BuildReport, BuildStats, ContactConfig, JointConfig};
pub use contact::{build_single_point_rows, ContactAnchors, ContactConstraint, ROWS_PER_CONTACT};
pub use frame::{
    build_contact_rows_into, build_frame_rows, build_frame_rows_with_warm, build_joint_rows_into,
    build_joint_rows_into_with_warm, canonicalize_joint_specs, canonicalize_manifolds,
    compare_manifolds, FrameWarmStart,
};
pub use joint::{
    build_joint_row, compare_joint_specs, flatten_joint_rows, flatten_joint_specs, BodyFrames,
    JointKind, JointRow, JointSpec,
};
pub use warm_start::{
    apply_joint_warm_start, ContactKey, JointKey, JointLambdas, JointWarmStartCache,
    JointWarmStartEntry, WarmStartCache, WarmStartEntry, MAX_JOINT_ROWS,
};

#[cfg(test)]
mod tests;
