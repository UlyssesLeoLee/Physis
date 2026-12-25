//! `gvpe-collision`：GVPE 碰撞检测模块。
//!
//! 依据 `GVPE-DOC-06`（06_collision_design.md）：
//!
//! - **粗筛**：[`broad_phase`] —— Sweep-and-Prune（SAP）主入口，沿 X 轴 sweep + 3D 二次检查；
//!   [`bvh_broad_phase`] —— 并存的 AABB BVH 路径（median split 构建 + 显式栈遍历）。
//! - **精筛**：[`narrow_phase::gjk`] —— GJK（Minkowski difference + 单纯形迭代）；
//!   [`epa::epa`] —— 穿透深度（与 GJK 配对）；
//!   [`sat_box_box`] / [`sat_plane_box`] / [`sat_sphere_box`] —— SAT 专路径（design doc §6.3 MVP 选型）。
//! - **接触流形**：[`ContactManifold`] / [`ContactPoint`] / [`ContactPoints`]（per §7.1，容量 4）；
//!   生成入口 [`narrow_phase_manifold`] / [`clip_box_box_manifold`]。
//!
//! ## Crate 级 lint 允许说明
//!
//! `gvpe-collision` 的几何/数学代码风格与 lint 约定：
//! - `clippy::many_single_char_names`：GJK / EPA / SAP 算法用 `a` / `b` / `p` / `n` / `i` 是数学文献惯例
//!   （Minkowski 差、单纯形顶点、支撑函数返回值等），保留可读性
//! - `clippy::doc_markdown`：模块级 doc 不需要严格 markdown 反引号
//! - 上述 allow 范围限定为 lib.rs 入口文档与子模块的文档引用，不影响实际代码 lint 质量

#![allow(clippy::many_single_char_names)]
#![allow(clippy::doc_markdown)]
#![allow(clippy::branches_sharing_code)]
#![allow(clippy::uninlined_format_args)]
//!
//! ## 与 `06_collision_design.md` 的偏差
//!
//! | 维度 | design doc MVP 选型 | 当前实现 | 备注 |
//! |---|---|---|---|
//! | 精筛算法 | SAT（§6.3） | GJK + EPA **+ SAT 专路径** | SAT 落地 Box-Box / Plane-Box / Sphere-Box 三条专路径；GJK+EPA 保留为通用兜底（支持 ConvexHull） |
//! | Plane 形状 | MVP（§6.2） | `Shape` 枚举未含 Plane | Plane 非闭合，GJK 不适用；本 crate 改以独立 [`Plane`] 结构承载，仅供 [`sat_plane_box`] 专路径使用，不进 `Shape` 枚举 |
//! | Convex Hull | post-MVP（§6.2） | 已落地 | point cloud → 隐式凸包 MVP 实现（GJK / EPA 路径） |
//! | Multi-point manifold | —（§7.1 用 `SmallVec<[ContactPoint; 4]>`） | **多点（≤ 4）** | 固定内联缓冲 [`ContactPoints`]（无 `smallvec` 依赖）+ Box-Box 裁剪生成 |
//! | 粗筛算法 | SAP（§6.1） | SAP 主入口 **+ BVH 并存路径** | [`broad_phase`] 保持 SAP 签名与语义；[`bvh_broad_phase`] 为并存的新增路径 |
//!
//! 详见下方 `KNOWN_GAPS`。
//!
//! ## 不做（per `06_collision_design.md` §3 + `02_physics_ontology.md` §9）
//!
//! - 不消费 `ContactManifold` 的求解器行（属 `gvpe-constraint` crate，本 crate 仅产出）；
//! - 不写 `Constraint` 节点到图（运行时约束不是图节点）；
//! - 不做三角网 / Heightfield 精筛（post-MVP）；
//! - 不暴露 SAP / BVH 的内部状态（active list / 节点池 / EPA polytope 全部私有）。
//!
//! ## 安全政策
//!
//! - 无 `unsafe` 代码（GJK / EPA / SAT / SAP / BVH 全部 safe + 标量数学）；
//! - 所有公开类型实现 `Debug`（`workspace.lints` `missing_debug_implementations` 强制）；
//! - 所有公开项均文档化（`workspace.lints` `missing_docs` 强制）。
//!
//! ## 已知缺口（KNOWN_GAPS）— DDD Review 必查
//!
//! 状态取值：**已关闭** / **部分关闭** / **开放**。
//!
//! | # | 缺口 | 状态 | 说明 |
//! |---|---|---|---|
//! | 1 | design doc §6.3 MVP 选型为 SAT，实现为 GJK+EPA | **部分关闭** | [`sat_box_box`] / [`sat_plane_box`] / [`sat_sphere_box`] 三条 SAT 专路径已落地（15 轴最小穿透轴 / 最小分离量）；GJK+EPA 保留为通用兜底。SAT 专路径覆盖面 = design doc 列的 3 个组合，其余形状组合仍走 GJK |
//! | 2 | Plane 形状未实现（非闭合，GJK 不适用） | **部分关闭** | 新增独立 [`Plane`] 结构 + [`sat_plane_box`] 半空间测试（Box-Plane 场景可用）。`Shape` 枚举不含 Plane 变体（约束"不改已有 pub 类型"），故纯 GJK 路径仍不支持 Plane |
//! | 3 | Single-point manifold（design doc §7.1 要求 ≤ 4 点） | **已关闭** | [`ContactPoints`] 固定内联容量 4（等价 `SmallVec<[ContactPoint; 4]>`，无新依赖）+ [`clip_box_box_manifold`]（Sutherland–Hodgman 裁剪）+ [`narrow_phase_manifold`] 阶段化入口；输出按位置字典序排序保证确定性 |
//! | 4 | `gvpe-memory` 未实际消费 | **开放** | broad / narrow 内部仍用 `Vec` 暂存候选对与节点池。BVH 路径的节点池与遍历栈为栈上固定容量 + `Vec`，未接 `Arena` / `Pool` 的"零分配热路径" |
//! | 5 | 未与 `gvpe-core::ShapeDesc` 桥接 | **开放** | 本 crate 维持自有 [`Shape`] 枚举（需 OBB 旋转 + 凸包点云）；`gvpe-shape` 适配器不在本 crate 域内 |
//! | 6 | 未做 miri 测试 | **开放** | 本 crate 全 safe 代码、无 `unsafe`；miri 验证不在本 crate 的测试编排内 |
//! | 7 | 未做性能基准 | **部分关闭** | 新增 `tests_v010::bvh_perf_report` 以 `std::time::Instant` 实测 SAP vs BVH（N = 100 / 1000 / 10000 × grid / slab / dense）并 `--nocapture` 打印构建 / 遍历 / 总耗时与 pair 数；未引入 `[[bench]]` + `criterion`（工作区内无任何 crate 用 `[[bench]]`，引入会拉高 CI 编译时间，见测试模块文档）。结论见下方"性能实测结论" |
//! | 8 | `deterministic` feature 占位（DEC-006） | **部分关闭** | 内部按 IEEE 754 严格运算；本轮新增的 BVH / SAT / 多点流形路径显式消除了排序不稳定来源（稳定排序 + 固定归约 + 位置字典序输出），`deterministic` feature 下同输入恒同输出。跨平台逐位一致未实测 |
//! | 9 | ConvexHull 无面结构 ⇒ `ConvexHull × Box` 只能回落 GJK + EPA，而 EPA 的**全局 MTV** 对「静置」语义无用 | **已关闭**（2026-10-07） | 四步链路全部走完：v0.18 [`convex_hull`] 面结构原语（顶点 + 朝外三角面 + 半空间截距，退化有显式标记）→ v0.19 [`sat_convex_hull_box`] / [`sat_convex_hull_hull`]（候选轴 = A 面法向 ∪ B 面法向 ∪ 边-边叉积 `E×3`，完备性由 `tests_v019::sat_axis_set_is_complete_vs_dense_directions` 用 40,000 方向两阶段精修 oracle 判决：`candidate_above_sampled == 0`、稠密 argmax 与候选轴夹角实测 < 2.0°）→ v0.20 [`manifold_convex_hull_box`]（支撑面 + Sutherland–Hodgman 裁剪 → ≤ 4 点，位置字典序定序）→ **v0.21 `gvpe-runtime` 窄相派发接入**（`narrow::narrow_phase` 新增 `ConvexHull × Box` 与 `Box × ConvexHull` 两条臂，并改写 `manifold_convex_hull_box` 填的占位句柄 `{0,0}`/`{1,0}` 为真实 `BodyHandle`）。**实测闭环**（`gvpe-runtime/tests/hull_resting.rs`，240 帧 @ 60Hz = 4 秒）：接入前末态 y = **−77.811615**、接触流形全程 **0**（= 自由落体 ½·9.8·16 = 78.4，GJK 在该配对上误报 `Separated`）；接入后末态 y = **0.564604**、接触流形峰值 **4**、全程 min y 与盒对照组**逐位相同**（0.395750）。**本条当初的归因（EPA 全局 MTV 对静置无用）经实测证伪**：真因是 GJK 在点云凸包 × 盒上误报分离、接触流形恒 0，EPA 根本没被调用到。`Shape::ConvexHull` 的隐式 argmax 语义**不变**，`sat_*` 的签名也**不变** —— 新原语是独立新增行 |
//!
//! ### #7 口径更正（2026-12-21 追加；上表 #7 原行保留，不改写）
//!
//! 上表 #7 里那句「工作区内无任何 crate 用 `[[bench]]`」**已过时**：
//! `gvpe-runtime` 于 2026-12-21 新增了 `[[bench]] name = "step_throughput"`
//! （`harness = false`，**不引入 criterion**、不新增任何依赖）。
//! 它测的是**帧步进吞吐**（`33_typical_game_scenarios.md` §5 的 L1 性能基线），
//! 不覆盖本 crate 的 SAP vs BVH 对比 —— 后者仍由 `tests_v010::bvh_perf_report`
//! 承担，且该 crate 的性能结论**未变**。
//!
//! ### 宽相 AABB 判据是**包含式**的（2026-12-21 追加）
//!
//! `broad_phase.rs` 的 `aabb_overlap_3d` 用的是 `a.min.x <= b.max.x` 这类
//! **含等号**的判据 ⇒ **两个 AABB 恰好相切即算重叠**，会产出候选对。
//!
//! **实测后果**（2026-12-21）：两块**静态**盒恰好相切时，候选对 → 窄相流形
//! → 接触行 → `gvpe-solver` 因「两端都静态」按设计报 `DegenerateJacobian`
//! ⇒ **整帧 `step` 失败**。完整根因与三条修法见 `gvpe-runtime` 的
//! `KNOWN_GAPS` #11 与 `crates/gvpe-runtime/tests/l1_scenarios.rs` 的
//! 特征化测试 `static_bodies_touching_each_other_abort_the_frame`。
//!
//! 本 crate 侧尚未改动该判据 —— 改它会改变 pair 集合 ⇒ 改变行序 ⇒
//! 需重录 `golden_island_fanout` 的 123 个逐位常量，属**需拍板**的独立批次。
//!
//! ### **（2026-12-24 追认：#11 已关闭，但本 crate 的判据仍然不动）**
//!
//! 批次 H 在**运行时**（`gvpe-runtime` 的 `World::narrow_phase`）关闭了
//! `gvpe-runtime` 的 `KNOWN_GAPS` #11：候选对里**两端都静态**的那一对
//! **不产生接触流形** ⇒ 上面描述的「**整帧 `step` 失败**」这个后果
//! **不再发生**（实测：相切的静态盒、互穿 4 m 的静态盒各跑 180 帧
//! 全部正常，不再返回 `Err`）。
//!
//! **但本 crate 侧的宽相 AABB 判据一个字没改** —— 包含式判据正是
//! **「静置在地面上的盒恰好相切」**这个正常接触起始状态所依赖的东西；
//! 改成严格不等号会把**所有静置接触**一起消灭。
//! ⇒ 上面那段「实测后果」描述的是**修复前**的行为，原文保留。
//!
//! 另：上面引用的特征化测试已**改名**为
//! `static_bodies_touching_each_other_no_longer_abort_the_frame`
//! （**特征化测试翻转成守护测试**，不再带 `#[ignore]`）；详见
//! `BUILD_VERIFICATION.md` §6.5.17。
//!
//! ## 退化 / 非有限输入契约
//!
//! | 入口 | 非有限（`NaN` / `Inf`）输入行为 |
//! |---|---|
//! | [`broad_phase`] | 不 panic；含 `NaN` 的 AABB 与任何 AABB 均不重叠（不产出 pair） |
//! | [`bvh_broad_phase`] | 同 [`broad_phase`]（两者逐对一致） |
//! | [`sat_box_box`] / [`sat_plane_box`] / [`sat_sphere_box`] | 返 `None`（形状组合不支持或输入非有限），调用方回退 GJK+EPA |
//! | [`clip_box_box_manifold`] / [`narrow_phase_manifold`] | 返 `None`（不产出 `NaN` 接触点） |
//! | [`convex_hull`] | 不 panic；返 `Degenerate(NonFiniteInput)`（丢弃非有限点并整体放弃）。全共线 / 全共面 / 去重后 < 4 点各有独立标记，见 [`HullDegeneracy`] |
//! | [`gjk`] / [`epa`] | 不 panic；`NaN` 输入产生 `NaN` 字段（无定义输出）。调用方应先用 [`Shape::is_finite`] 校验 |
//!
//! 零半径、零体积 AABB、极端尺度（`1e-30` / `1e30`）均不 panic，行为见各模块文档。
//!
//! ## 性能实测结论（debug 模式，N = 10000，实测自 `tests_v010::bvh_perf_report`）
//!
//! | 场景 | 布局 | SAP | BVH（构建 + 遍历） | 结论 |
//! |---|---|---|---|---|
//! | `slab` | X 区间全同、Y/Z 分布 | 783.531 ms | 38.855 + 2.469 = 41.324 ms | BVH 约 **19x** 更快：SAP 的 active list 恒为 n（X 轴全重叠）→ `O(n²)`；BVH 沿 Y/Z 逐层剪枝 |
//! | `grid` | 网格 + 抖动 | 25.418 ms | 44.614 + 5.838 = 50.452 ms | SAP 更快：BVH **构建**成本（median split `O(n log² n)`）超过遍历节省 |
//! | `dense`（N=1000） | 全部重叠 | 12.672 ms | 1.060 + 35.310 = 36.370 ms | 两者同为 `O(k)` 输出主导，BVH 多付构建成本 |
//!
//! **选型含义**：[`bvh_broad_phase`] 每次调用都重建整棵树，未暴露可跨帧复用的持久
//! 树，因此其收益**只体现在 SAP 的对抗性布局**（X 区间高度重叠）上；常规网格布局
//! 下 SAP 仍更快。若要让 BVH 在常规布局下也占优，需要把树提升为可持久化结构
//! （构建成本跨帧摊销）—— 该改动不在本轮范围内（见 `KNOWN_GAPS` #4 相关的
//! "零分配热路径"议题）。

#![deny(unsafe_op_in_unsafe_fn, missing_debug_implementations, missing_docs)]
#![warn(non_ascii_idents)]
// 与 gvpe-memory / gvpe-ffi 对齐：
// - `missing_const_for_fn`: 原始 allow 理由是同 crate 声明的 MSRV 1.75,当时
//   `Vec::new()` 等在该版本尚未稳定为 `const`。MSRV 已于 2026-10-06 迁到
//   1.98.1（声明 = 实际构建 = CI 门禁验证）,该理由已不成立：本地实测
//   rustc 1.98.1 (48a229cea 2026-09-01) 下 `const fn` 内 `Vec::new()` 编译通过。
//   `allow` 属性本批保留不动（撤除属代码改动）。
// - `module_name_repetitions`: workspace 全局 allow。
#![allow(clippy::missing_const_for_fn, clippy::module_name_repetitions)]

mod broad_phase;
mod bvh;
mod epa;
mod hull;
mod manifold;
mod narrow_phase;
mod sat;
mod shape;

pub use broad_phase::{broad_phase, BodyIndex};
pub use bvh::bvh_broad_phase;
// BVH 可复用缓冲入口：节点池 / 索引排列 / 质心 / 遍历栈四块缓冲交给调用方持有，
// 稳态零分配；`Bvh` 随 `build_bvh_into` 的 `&Bvh` 返回值一并导出（否则触发
// `private_interfaces`）。`bvh_broad_phase` 的签名与语义不变。
pub use bvh::{build_bvh_into, bvh_broad_phase_into, Bvh, BvhScratch};
pub use epa::{epa, PenetrationInfo};
// v0.18 面结构原语：点云 → 真凸多面体（顶点 + 朝外三角面 + 半空间截距）。
// **新增独立路径，不被任何既有代码调用**（`Shape::ConvexHull` 的隐式 argmax 语义不变）；
// 是后续 ConvexHull × Box 真 SAT 窄相的前置条件，本轮只落地面提取。
pub use hull::{convex_hull, ConvexHull, HullDegeneracy, HullFace, HullStatus};
pub use manifold::{
    clip_box_box_manifold, narrow_phase_manifold, ContactManifold, ContactPoint, ContactPoints,
    MAX_CONTACT_POINTS,
};
// v0.20：ConvexHull × Obb 多点接触流形（SAT 分离轴 + 支撑面 + 裁剪，≤ 4 点）。
// **独立新增行**，既有 `pub use manifold::{...}` 一字未改；本原语不被任何既有
// 窄相路径调用（窄相派发接入属 `gvpe-runtime`），**不**修复静置穿透。
pub use manifold::manifold_convex_hull_box;
pub use narrow_phase::{gjk, GjkResult};
// `Obb` / `as_box` / `closest_point_on_obb` 在 `sat` 模块内已是 `pub`，此前仅
// 未从 crate 根导出，导致下游（`gvpe-runtime` 的解析球-盒窄相）无法复用这组
// 已测试的 OBB 工具而只能自行重写。此处补导出，**不改动任何既有签名或语义**。
pub use sat::{
    as_box, closest_point_on_obb, sat_box_box, sat_plane_box, sat_sphere_box, Obb, Plane, SatResult,
};
// v0.19：ConvexHull 面结构 SAT 专路径（凸包 × OBB / 凸包 × 凸包）。
// **独立新增行**，既有 `pub use sat::{...}` 一字未改。
pub use sat::{sat_convex_hull_box, sat_convex_hull_hull};
pub use shape::Shape;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_v010;
#[cfg(test)]
mod tests_v017;
#[cfg(test)]
mod tests_v018;
#[cfg(test)]
mod tests_v019;
#[cfg(test)]
mod tests_v020;
