//! `gvpe-solver`：GVPE 约束求解器。
//!
//! 依据 [`GVPE-DOC-07`]（`docs/02_modules/07_solver_design.md`）：
//! - **MVP 第一世代**：Sequential Impulse / PGS（自研）。
//! - 统一行格式 [`ConstraintRow`]：所有约束（接触、摩擦、未来关节）展开为该格式。
//! - Warm-starting：上一帧 `lambda` 作本帧初值（`lambda` 跨帧保留）。
//! - 摩擦：Coulomb 摩擦锥 → box 近似（`FrictionConfig` + [`crate::friction::update_friction_bounds`]）。
//! - Sleeping：连续 N 帧速度低于阈值 → [`crate::body::SleepState::Sleeping`]。
//!
//! [`GVPE-DOC-07`]: ../../../docs/02_modules/07_solver_design.md
//!
//! ## MVP 显式不做
//!
//! - XPBD（post-MVP；`ConstraintRow.compliance` 字段已预留）。
//! - 关节（除验证 `ConstraintRow` 抽象的最小关节外）。
//! - 连续碰撞检测（CCD，per §6.5）。
//!
//! ## `KNOWN_GAPS`
//!
//! | # | 缺口 | 状态 | 实测证据 |
//! |---|---|---|---|
//! | 1 | **warm-start 语义二职混用**，且在本架构下**物理上无处发力** | **开放**（根因已定位，2026-10-06） | 静止球稳态 `lambda = 3.759294`，理论值约 `0.326`（`m*(g*h+|bias|)`），**11.5×**；且与 `iterations ∈ {1,2,4,8,12}` **完全无关** ⇒ 是收敛值而非按迭代过冲。**更根本**：施加种子 ⇒ 与 `integrate` 已交付的冲量重复计数（实测 `rel_vn` 1.2→2.4）；不施加 ⇒ 种子被丢弃、零效果。**二分证明见下节** |
//! | 2 | **睡眠体行 λ 无界累积** | **已关闭** | 2026-10-06 惰性行短路修复；修法见下节。实测对照（1 kg 方块压在静态地面上，`dt = 1/60`、`iterations = 12`、120 帧）：法向 λ 修前 **222.587**（每帧固定 +1.88 线性发散）、修后 **0.318826**（≈ 理论支撑冲量 `m·g·h = 0.1635` 的 1.95×）——**698×**，且入睡之后 λ **逐位冻结** |
//! | 3 | **摩擦 box 与法向 λ 不同步** | **开放**（修 #1 时暴露） | `sync_friction_bounds` 在每轮 sweep **开头**按当时的 `lambda_n` 刷 box；若 `lambda_n` 在本轮内掉到 0，box 仍留旧值。实测出现过「法向 λ = 0 而摩擦界 = ±0.18」——**无法向冲量却有摩擦冲量，违反库仑锥** |
//! | 4 | **零穿透的承载接触拿不到摩擦边界** | **已关闭**（2026-12-25：前提被实测证伪） | `sync_friction_bounds` 的接触组识别要求「法向行 `|bias| > EPSILON`」，而接触法向行的 `bias = -bias_beta · penetration / dt` ⇒ **零穿透 ⇒ `bias == 0` ⇒ 该接触组不被识别** ⇒ 两条摩擦行保持 `build_friction_rows` 给的**零宽度**边界（`lower = upper = 0`）⇒ **摩擦冲量恒为 0**。**代码机制仍然成立**，但这条缺口所依赖的**前提**（「**承载着的**接触也可能零穿透」——法向 λ 不为 0、但 `penetration` 恰为 0）**已被实测证伪** ⇒ 默认配置下**不发作** ⇒ **2026-12-25 关闭**。**实测（2026-12-25，批次 K 探针；识别阈值 `EPSILON·dt/bias_beta` = 2.484e-9 m）**：① 静止球压平地上，稳态穿透 **8.3240867e-4 m** ≫ 阈值 ⇒ 被识别；② `33` §2.3 的 500 球球堆，300 帧 × 4 子步累计 **636513** 个接触点 ⇒ **漏判 0 个（0.00%）**、穿透**精确为 0** 的 **0** 个；③ `bias_beta ∈ {0.0, 0.05, 0.2}` 三档各 80 个接触点 ⇒ 每档**漏判 1 个**，且那 1 个是**接触刚创建的那一个子步**（穿透恰为 0，彼时法向 λ 尚未累积 ⇒ 摩擦界即使被识别也是 0 ⇒ **无害**）；④ `bias_beta = 0` 时球**不是**停在零穿透上（穿透从 2.043843e-3 继续涨到 2.554804e-3）⇒ 「把缺口缩小到 `bias_beta = 0`」这条出路**也被证伪**。**守护测试**：`crates/gvpe-runtime/tests/friction.rs` 的 `a_load_bearing_contact_receives_friction_bounds`（**黑盒**：球带初速滑行必须被摩擦**转成滚动** ⇒ 承载接触**拿到了**摩擦界；`μ = 0` 对照组必须**逐位**保持 `v₀ = 2.0 m/s`、零自转）。**特征化测试**（钉**代码事实**、仍 `#[ignore]`）：`crates/gvpe-solver/src/solver.rs` 的 `zero_penetration_contact_groups_get_no_friction_bounds`（它一旦变红 ⇒ 说明有人改了接触组的识别口径 ⇒ 那是**好**事，应按仓内先例翻转成守护测试并改名）。**修法仍未实施**（改用**形状**判据会改变既有数值 ⇒ 需重录黄金常量）⇒ 但**当前无可复现的用户可见影响**，故按「前提被证伪」关闭；若将来真的出现「承载接触落在零穿透上」的场景，再重开。**原登记（批次 J，2026-12-25）的实测一节（`33` §9.10.9）仍然有效**（那时测的是「去掉判据后球堆读数会变」），只是它**不足以**支撑「承载接触会零穿透」这个前提 ⇒ 详见 `BUILD_VERIFICATION.md` §6.5.20 与 `33` §9.10.11 |
//!
//! ### #2 的根因与修法（2026-10-06 已关闭）
//!
//! **根因**：`Solver::flush_scratch` 对静态 / 睡眠成员**只清零、不施加**冲量。
//! 于是一行若两端都不活跃，它的两个 body 在整轮 `iterations` 里速度**冻结**
//! ⇒ `jv` 恒定 ⇒ `delta_lambda = -inv_k * (jv + row.bias)` 每轮**逐位相同**，
//! 而 `solve_row` 每轮都把它加进 `row.lambda`。行切片跨 `solve` 调用持久
//! （= 本仓的 warm-start 载体），这个增长因此**逐帧复合**。
//!
//! **修法**：`Solver::solve_row` 开头加一段「惰性行短路」—— 一行两端都
//! 不活跃（静态或已入睡）时直接返回，**不求解、不动 `lambda`、不动 scratch**。
//!
//! 三个设计点，缺一不可：
//!
//! | 判据 | 为什么 |
//! |---|---|
//! | 「**两端**都不活跃」，不是「有端睡眠」 | 睡眠体压**活跃**体时该行必须求解：活跃侧要感受反作用、冲量要进活跃侧 scratch。`flush_scratch` 只丢弃睡眠侧那一份 |
//! | 两端都**静态**的行走原路 | 那样的行 `effective_mass == 0`，要照常报 [`SolverError::DegenerateJacobian`]；被短路吞成 `Ok(())` 等于把真实错误变成成功 |
//! | 短路放在两个 body **查表之后** | 失效句柄仍要照常报 [`SolverError::BodyNotFound`] |
//!
//! `lambda` 冻结在**当前值**而不是清零 —— 唤醒之后那才是这次求解该用的初值。
//!
//! **实测对照**（`crates/gvpe-solver/src/tests.rs` 的
//! `dormant_stack_normal_lambda_stays_within_support_impulse_over_many_frames`）：
//!
//! | | 修前 | 修后 |
//! |---|---|---|
//! | 120 帧后的法向 λ | **222.587296** | **0.318826** |
//! | 相对理论支撑冲量 `m·g·h = 0.1635` | 1361× | 1.95× |
//! | 入睡后的 λ 轨迹 | 每帧 +1.88 线性发散 | **逐位冻结**（一位不差） |
//!
//! 该测试是本条的守护：它**先写、后跑修**，修前实测 FAILED（末态 222.59 >
//! 判据上限 3.27）；修后 PASSED。
//!
//! **body 末态一个 bit 都没动**：`golden_island_fanout` 的 123 个 `to_bits()`
//! 与 `golden_split_regression` 的 111 个常量改动前后**逐位相同**。这不是运气
//! —— 惰性行的冲量从来不会被交付（`flush_scratch` 不施加、`integrate` 也跳过
//! 静态 / 睡眠体），所以「不求解」与「求解了但丢弃」对 body 而言**可观测等价**。
//! 变的只有 `row.lambda` 本身（虚高值不再累积），而那正是本条要修的东西。
//!
//! **注意**：`golden_split_regression` 的入睡体接触**故意取 `bias = 0`**
//! （见该文件的 `SLEEPER_BIAS_BETA`），而入睡后速度被 `tick_sleep` 归零 ⇒
//! `jv = 0` ⇒ 即使在修前那个场景里 `delta_lambda` 也恒为 0。也就是说那份
//! 黄金值**对 #2 不敏感**，它保住的是「body 末态不变」而不是「λ 守恒」。
//! 真正敏感的见证是上面那条守护测试。
//!
//! ### #1 的根因（已实测确认，勿重走）
//!
//! 标准 warm-start 由**两件事**组成，两件都要做：
//!
//! 1. 把上一子步的冲量设为 `row.lambda` 的**初值** —— 本仓做了；
//! 2. 把这份冲量**施加**到 body 速度上 —— 本仓**从来没做**。
//!
//! 只做 1 不做 2 时，`solve_row` 的残差 `jv + bias` 里不含那份冲量的贡献，
//! 收敛条件解出
//!
//! ```text
//! k * (lambda - lambda_prev) = -bias - jv_0   ⇒   lambda = lambda_prev + |bias| / k
//! ```
//!
//! 即 **λ 每子步棘轮式爬升、永不收敛到常数**。
//!
//! **已试过并撤回的修法**（2026-10-06）：在迭代循环前把 `row.lambda` 累加进
//! scratch，由第一次 `flush_scratch` 施加到 body 速度。残差方程推得自洽，且
//! `golden_split_regression` 的 `lambda_sum` 从 `> 1.0` 掉到 **0.08175**
//! （约 12× 缩减，数据强力支持根因判断）—— **但它让 `gvpe-it` 两条物理不变量
//! 由绿转红**：
//!
//! - `case_it_26_friction_impulse_within_coulomb_cone`：`stacked(2)` 逐次求解的
//!   λ 是 `0 → 0.6 → 0 → 0 → …`（第 1 次完美收敛、残差 1.2 → 0），而摩擦界仍是
//!   `±0.18` ⇒ 正是缺口 #3，且**违反库仑锥**；
//! - `case_it_23_contact_residual_decreases_monotonically`：残差序列出现 1 个逆序点。
//!
//! 那不是「测试过时」——无法向冲量却有摩擦冲量是**真物理问题**。修法已撤回，
//! 撤回理由写进了 [`Solver::solve_rows`] 的注释。
//!
//! ### 为什么这不是「再打一个补丁」能解决的
//!
//! `row.lambda` 的两个语义互相污染,才依次表现为 #2 的无界累积与 #1 的棘轮
//! 爬升:#2 修掉「睡眠体行照涨」,#1 修掉「暖初值不参与残差」,但两者都是在
//! **同一个字段**上打补丁。
//!
//! ### 更根本的一条:本架构下 warm-start **在物理上无处发力**（2026-10-06 实测）
//!
//! 上面两版修法都试过(施加 / 不施加),各失败一次,两次失败合起来给出一个
//! **二分证明**:在本仓架构下,暖启动种子只有两种命运,两条路都走不通。
//!
//! | 做法 | 实测结果 | 为什么 |
//! |---|---|---|
//! | **施加**种子(累加进 scratch 由第一次 `flush_scratch` 刷进速度) | `gvpe-it` 库仑锥不变量由绿转红 | [`Solver::solve`] 每子步末尾的 `integrate` **已经**把上一子步的冲量交付给 body 了,再施加一次是**重复计数**。实测 `stacked(2)` 的法向相对速度 `rel_vn` 从 `1.2` 跳到 `2.4` |
//! | **不施加**种子(维持现状) | `warm_start_actually_changes_the_simulation` 失败 ⇒ 种子被丢弃 | 种子只写进 `row.lambda` 而没人读它,物理上零效果 |
//!
//! **根因**:本仓是**纯速度级** sequential impulse —— 每个子步 `integrate` 都把
//! 累积冲量真正施加到 body 速度上、并在下一步 `apply_gravity` / 接触重建后
//! **继续带着这份动量**。也就是说「上一子步的冲量」本来就已经在 `body.lin_vel`
//! 里了。此时再把同一个 λ 播种进去,要么重复计数(施加),要么被丢弃(不施加)。
//!
//! 换句话说:**`row.lambda` 跨子步保留这件事,本身没有物理用途**。它既不是
//! 速度(速度在 body 里),也不该被当作累计量(累计量只在 `solve_rows` 单次调用
//! 内有意义)。它现在的全部作用就是喂给 warm-start 缓存,而那个缓存是**幻影**。
//!
//! ### 由此得到的三条出路（**2026-10-06 已拍板：选 3**）
//!
//! 拍板记录：**降级为统计**。`gvpe_runtime::WorldConfig::warm_start` 与
//! `gvpe_runtime::StepStats::warm_start_hits` 都保留，
//! 但明确标注**不改变结果**；出路 2 记为**独立专项**，不与性能批次混做。
//! 选 3 而非 1 的理由：删 `pub` 配置字段是 API 破坏，且会连带消掉
//! `gvpe-constraint` #10 的接线目标。选 3 而非 2 的理由：出路 2 要重录全部
//! 黄金值并重验全部物理不变量，风险与收益不成比例。
//!
//! **本段保留原三条出路的原文**（下），以便日后重启专项时不必重新推导。
//!
//! 1. **承认并移除**:把 warm-start 标为「本架构下无效」,删掉跨子步 λ 保留与
//!    缓存。代价:`WorldConfig::warm_start` 这个旋钮失去意义(它今天本来就无效,
//!    见 `gvpe-runtime` `KNOWN_GAPS` #7),`gvpe-constraint` #10 的接线目标消失。
//! 2. **改求解器形态**:让 `integrate` **不**交付冲量、改由 warm-start 在子步
//!    开头交付一次(即真正的 `Box2D` 式布局)。代价:动量不再自然延续,子步间
//!    需要额外处理,风险大。
//! 3. **保留但降级为统计**:λ 仍然在 `solve_rows` 内累加(那份是**有**用的),
//!    但不再跨子步保留、缓存只作诊断输出。代价最小,`warm_start_hits` 变成
//!    「本帧有多少接触被缓存命中过」这类纯统计量。
//!
//! **在拍板之前不要动代码** —— 三条路对 `case_it_26` 那个 `lambda_n = 0.6`
//! 期望值的处理各不相同(分别是「删断言」/「重算」/「改断言」),而那条断言本身
//! 是在给一个**幻影值**背书:旧行为下 step 2 的 `applied` 恒为 0,`0.6` 从未真正
//! 到达 body。
//!
//! **2026-10-06 复核（拍板后补记）**：上面这段对 `case_it_26` 的指控**需要收窄**，
//! 故本批**未改动该测试**，并把它列为出路 2 专项的前置核查项：
//!
//! - `case_it_26` 走的是 [`SolverConvergenceScenario::solve_once`] →
//!   [`Solver::solve`](crate::Solver::solve) 的**全量路径**，行切片
//!   `self.island.rows` 跨调用**持久**，`sync_friction_bounds` 在第 2 次 solve
//!   开头读到的确实是第 1 次解出的 λ ⇒ **「warm-start 生效」这句注释是对的**，
//!   `0.6` 是真实收敛出来的 λ，不是幻影。
//! - 真正的 no-op 只发生在 `gvpe-runtime` 的**分区路径**
//!   （`solve_rows` 改写桶内副本、不写回 `self.rows`），与本测试无关。
//! - 仍未核实的是**冲量是否真的到达 body**：本仓无 `applied` 字样，
//!   `physics_scenario.rs` 里也搜不到该字段，所以「step 2 的 `applied` 恒为 0」
//!   这句的**出处无法在本仓复现**。若该现象由睡眠体行 λ 不被施加导致
//!   （即本文件 `KNOWN_GAPS` #2），那它属**冲量交付**问题，与 λ 本身无关。
//!
//! 结论：`lambda_n = 0.6` 这条期望值**暂不动** —— 缺证据比错标安全。
//! 待出路 2 专项里用可复现的探针把「冲量是否到达 body」钉死后再决定其处置。
//!
//! ### 复现方式
//!
//! ```text
//! 1 kg 球（半径 0.5）静置于 y=0.5 的静态地面上，dt=1/60、bias_beta=0.2、
//! iterations=12。跑 ~40 帧后读约束行的 lambda：稳态 3.759294。
//! 把 iterations 改成 1/2/4/8/12，稳态值不变（故与迭代数无关）。
//! ```
//!
//! 配套的两个下游缺口见 `gvpe-runtime` 的 `KNOWN_GAPS` #7（求解结果未写回
//! `self.rows`，warm-start 在生产里是 no-op）与 `gvpe-constraint` 的 #10
//! （关节行 warm-start 未接 runtime）。

//!
//! ## 求解流程
//!
//! ```text
//! warm-start (use previous lambda)
//!   → N × GS sweep over rows within island
//!   → project impulse bounds each sweep
//!   → integrate (apply accumulated impulse, force/torque, then position/rotation)
//!   → tick sleeping
//! ```
//!
//! ## 模块
//!
//! - [`body`]：刚体状态 [`RigidBody`] + 池 [`BodySlab`] + sleep 状态 [`SleepState`]。
//! - [`constraint`]：单行 [`ConstraintRow`]。
//! - [`solver`]：求解器主入口 [`Solver`] + [`Island`] + [`SolverConfig`]。
//! - [`friction`]：Coulomb box 近似。
//! - [`sleep`]：sleeping 状态机 + [`SleepConfig`]。
//! - [`error`]：求解器错误 [`SolverError`]。

#![deny(unsafe_op_in_unsafe_fn, missing_debug_implementations, missing_docs)]
#![warn(non_ascii_idents)]

mod body;
mod constraint;
mod error;
mod friction;
mod sleep;
mod solver;

pub use body::{BodySlab, RigidBody, SleepState};
pub use constraint::ConstraintRow;
pub use error::SolverError;
pub use friction::{
    build_friction_rows, friction_bounds, tangent_pair, update_friction_bounds, FrictionConfig,
};
pub use sleep::{force_sleep, tick_sleep, wake_up, SleepConfig};
pub use solver::{effective_mass, j_dot_v, Island, Solver, SolverConfig};

#[cfg(test)]
mod tests;
