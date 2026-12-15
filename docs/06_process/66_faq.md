# GVPE 集成方 FAQ

> 面向集成方（Unity / Unreal / Godot / 自研引擎）的高频问题。
> 答案全部来自本仓已有代码与文档，**不写没有出处的结论**；每条都注明依据。
>
> 本文件被 `docs/06_process/43_hypercare_plan_template.md` §7「知识库更新」引用。

## Q1：怎么给引擎添加一个刚体？C ABI 有 `add_body` 吗？

v0.9 skeleton 阶段 **C ABI 侧没有 `gvpe_ffi_add_body` 入口**。
集成测试因此走 `gvpe-ffi` 的 `mock` feature 下的 `GvpeRuntime::with_descriptor`
灌入 `RuntimeDescriptor`（`gvpe-core`）来构造场景。

依据：`crates/gvpe-it/src/scenario.rs` §「设计」。

## Q2：`WorldConfig::warm_start` 开关打开会改变求解结果吗？

**不会。** 该字段当前只控制 warm-start 缓存的写入与 `StepStats::warm_start_hits`
的计数，**不改变任何求解结果**：求解结果从不写回 `self.rows`，`solve_rows`
改写的是 `RowPartition` 桶里的副本，逐帧回溯到冷启动的 `0.0`。

实测：240 帧、60 位末态状态，`true` 与 `false` **逐位完全相同**，而
`warm_start_hits` 照常累加。

守护测试：`crates/gvpe-runtime/src/tests.rs` 的
`warm_start_toggle_does_not_change_results` —— 它是**绊线**，一旦失败说明
warm-start 真的开始生效，必须重新走一次拍板。

依据：`crates/gvpe-runtime/src/config.rs` `warm_start` 字段文档。

## Q3：`deterministic` feature 打开后引擎就是位级确定的吗？

**不是。** `deterministic` 目前在多个 crate 上都只是**占位开关**
（同名对齐 DEC-006）。当前的无条件确定性来自实现纪律本身 ——
不用 `HashMap` 参与行序、不用不稳定浮点排序、不开线程 ——
而不是来自这个 feature。

依据：`crates/gvpe-island/src/lib.rs` §「已知缺口」第 7 条；
`crates/gvpe-constraint/src/lib.rs` §「已知缺口」第 9 条。

## Q4：关节（joint）能通过 C ABI 加进去吗？

**还不能。** 关节已在帧循环内接入（`World::add_joint` / `World::remove_joint`，
`gvpe-constraint::JointSpec` 球窝 / 距离 / 固定），但 **C ABI 侧尚无关节入口**
（`gvpe-ffi` 本批未动）。关节在管线第 7 步产出约束行，追加在接触行之后。

依据：`crates/gvpe-runtime/src/lib.rs` §「已知缺口」第 1 条。

## Q5：关节行是复用上一帧的冲量（warm start）吗？

**不是。** 关节 warm-start 的能力（`JointWarmStartCache` /
`build_joint_rows_into_with_warm`）已就位且有测试钉住，但生产路径
`gvpe-runtime` 调用的仍是冷启动的 `build_joint_rows_into` /
`build_frame_rows` —— 关节行**每个子步仍从零构建**。

接线被上游阻塞：求解结果写回 `self.rows`、warm-start 冲量真正施加到 body 速度
这两半基础设施都还没就位；先接线会让关节行拿到虚高的 λ。已按「降级为统计」
拍板，接线作为独立专项冻结。

依据：`crates/gvpe-constraint/src/lib.rs` §「已知缺口」第 10 条。

## Q6：接触行会被穿透吗？

当前**没有连续碰撞检测（CCD）**。大 `dt` 下可能穿透。发散守卫只保证
「不发散」，不保证「不穿透」。

依据：`crates/gvpe-runtime/src/lib.rs` §「已知缺口」第 3 条。

## Q7：求解器迭代次数 / 子步数在哪里调？

`WorldConfig`：`iterations`（SI 迭代次数，默认 10）、`substeps`（每帧子步数，
默认 1）、`bias_beta`（Baumgarte 系数，默认 0.2）、`friction_mu`（默认 0.3）、
`max_penetration`（默认 1.0）。子步长 `h = dt / substeps`；碰撞响应对 `h` 敏感。

依据：`crates/gvpe-runtime/src/config.rs`；默认值与
`gvpe_solver::SolverConfig::default()` / `gvpe_constraint::ContactConfig::default()`
对齐。

## Q8：遇到发散 / NaN 怎么办？

`WorldConfig::divergence_guard` 默认开启：每子步末把位姿 / 速度出现 `NaN` / `Inf`
的 body 回滚到上一步的可信状态并唤醒该 body。`NaN` 会经由宽相比较把整个体
**静默漏检**（所有比较对 `NaN` 均为假），故默认拦在源头。

`WorldConfig::max_speed` 默认关闭；打开后每子步末把超限速度按比例缩回上限，
代价是**静默改变动量**，不作为默认行为。

依据：`crates/gvpe-runtime/src/config.rs`。

## Q9：怎么确认我的改动没有破坏确定性？

本仓用**逐位比较**钉住行为（`to_bits()` 级断言），见
`crates/gvpe-runtime/tests/golden_island_fanout.rs`（123 个逐位断言，覆盖
4 岛场景 480 帧 × 4 子步）与 `crates/gvpe-solver/tests/golden_split_regression.rs`。
测试策略见 `docs/03_cross_cutting/15_testing_strategy.md` §13.2。

## Q10：设计文档在哪？某个行为对应哪份设计？

`docs/README.md` 是设计文档索引（机器生成）。每个设计文档有 `GVPE-DOC-<编号>` 标识，
代码在文档注释里用该编号回指设计依据。这条链由 `gvpe-trace` 门禁机检，
追踪矩阵见 `docs/07_traceability/TRACEABILITY.md`。
