//! `gvpe-runtime`：帧循环与世界生命周期。
//!
//! 依据 `GVPE-DOC-17`（`17_detailed_design.md`）§9「`gvpe-runtime`：帧循环与
//! 上下文生命周期」与 `GVPE-DOC-09` 的 island fan-out 顺序，本 crate 是
//! **唯一** 把「宽相 → 窄相 → 约束行 → 求解 → 写回」串起来的层。
//!
//! ## 存在理由
//!
//! 在本 crate 落地前，帧循环以 `gvpe-ffi::RuntimeInner` 的半隐式 Euler
//! 积分内嵌在 FFI 层里：`gvpe-collision` 能出流形、`gvpe-constraint` 能出行、
//! `gvpe-solver` 能求解，但**没有任何一层把它们接起来** —— 也就是说求解器与
//! 接触约束此前从未真正参与过步进。把循环放回独立的库层有三个直接好处：
//!
//! 1. `gvpe-ffi` 回归成薄绑定层（per `30_integration_test_spec_template.md`
//!    §依赖矩阵「`gvpe-ffi` 仅依赖 `gvpe-runtime` + 必要的 `gvpe-core`」）；
//! 2. 物理行为可以在纯 Rust 侧被测试，不必绕 C ABI；
//! 3. island 批次已经就绪，**按岛 fan-out 的求解已接上**（仍是串行，见
//!    `KNOWN_GAPS` #2）；接 `gvpe-scheduler` 的真并行时不需要再拆管线。
//!
//! ## 用法
//!
//! ```
//! use gvpe_math::Vec3;
//! use gvpe_runtime::{BodyDesc, World, WorldConfig};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let mut world = World::new(WorldConfig::default());
//! world.add_body(BodyDesc::cube(Vec3::new(0.0, -0.5, 0.0), 10.0, 0.0))?;
//! let ball = world.add_body(BodyDesc::sphere(Vec3::new(0.0, 3.0, 0.0), 0.5, 1.0))?;
//! for _ in 0..240 {
//!     world.step(1.0 / 60.0)?;
//! }
//! let (pos, _) = world.transform(ball).expect("ball 仍在池中");
//! assert!(pos.y < 1.0, "4 秒后球应已落到地面附近，实际 y = {:?}", pos.y);
//! # Ok(())
//! # }
//! ```
//!
//! ## 已知缺口（`KNOWN_GAPS`）— DDD Review 必查
//!
//! 状态取值：**已关闭** / **部分关闭** / **开放**。
//!
//! | # | 缺口 | 状态 | 说明 |
//! |---|---|---|---|
//! | 1 | 关节（joint）接入帧循环 | **已关闭**（2026-10-06） | [`World::add_joint`] / [`World::remove_joint`] 收 `gvpe_constraint::JointSpec`（球窝 / 距离 / 固定 / **铰链**）。关节在管线第 7 步产出约束行、**追加在接触行之后**（与 `build_frame_rows` 行序一致），并在第 5 步作为 union-find 边参与岛构建 → 刚性相连的两体必落进同一岛。关节 id 单调递增、绝不复用（`remove_body` 连带作废引用它的关节）。**未覆盖**：C ABI 侧已有关节入口（`gvpe_ffi_add_joint` / `gvpe_ffi_remove_joint` / `gvpe_ffi_joint_count`，`GvpeJointDesc` 覆盖球窝 / 距离 / 固定三种），但**批量读写与预热冲量导入**未覆盖（见 `gvpe-ffi` `KNOWN_GAPS` #4） |
//! | 2 | 岛级并行未启用 | **开放**（2026-10-06 已完成按岛 fan-out，仍缺线程） | 求解已按物理岛**分区串行**跑完：`World::substep` 的求解阶段是「`resize_scratch` 一次 → 按岛号升序逐桶 `Solver::solve_rows` → `Solver::integrate_and_sleep` 一次」。分区由 [`RowPartition`] 承担，每岛一桶（含无行的空岛），以类型不变量 + 构造期断言保证「不丢不重 / 桶内为输入行序的子序列且逐位忠实 / 两端点同岛」。**数值零变化**：123 个 `to_bits()` 的 golden 回归（`tests/golden_island_fanout.rs`）钉住 4 岛场景（接触 + 摩擦 + 堆叠 + 入睡体 + 关节 + 空桶）在 480 帧 × 4 子步下逐位不变。**本批不引入线程**：`gvpe-scheduler` 的 `pool()` 返回具体 `SequentialPool`，其文档自述"不创建任何 OS 线程"，故这一批买到的是**保正确性的分解 + 上线程的接缝，没有任何加速**。**剩下的那一步**才是真并行：把 `Solver::solve_rows` 放到多个 OS 线程上按岛并发（届时各岛不共享 body 是前提，也是本仓已钉住的前提）。**不得**按岛逐个调 [`gvpe_solver::Solver::solve`] —— 它内部 `integrate` / `tick_sleep` 遍历整个 `BodySlab`，逐岛调会让每个 body 被积分 N 次。**2026-10-06 补充:真线程卡在一个具体的借用边界上,不是「还没写」** —— `Solver::solve_row` 只收 `&BodySlab`(纯只读,Jacobian 组装不需要可变),但 `Solver::solve_rows` 在每轮末尾调 `flush_scratch`,后者用 `bodies.get_mut(...)` **把累积冲量写进 body 速度**。即「累积」与「施加」被缠在同一次调用里,而所有岛共用**同一块** `BodySlab`(一个 `Vec<RigidBody>` + generation 槽位表)。两岛的行成员确实不相交(这是本条已钉住的前提),但编译器无法从「独占 `&mut BodySlab`」推出这一点,`std::thread::scope` 因此用不上。三条出路:(a) 把 `BodySlab` 分片(波及所有 crate 的 body 访问路径);(b) 新增一条只读求解路径,让每线程的 `Solver` 只往自己的 scratch 累积、末尾由主线程统一施加(可零 unsafe,但多一个 API 与一次合并遍历);(c) interior mutability / unsafe 拆借用(**违反本仓无 unsafe 原则,不予采纳**)。在此之前 fan-out 的价值仍只是「保正确性的分解 + 上线程的接缝」,**零加速** |
//! | 3 | CCD / speculative contacts | **开放** | 无连续碰撞检测，大 `dt` 下可穿透。护栏只保证「不发散」，不保证「不穿透」 |
//! | 4 | 宽相每子步重建 BVH + `slot_to_dense` 每子步分配 | **部分关闭**（2026-10-06） | 两处每子步堆分配都已消掉（BVH 1005 → 0、`slot_to_dense` 每帧 4 → 0），**构建成本本身未摊销**。BVH 仍每子步从零建树。**按岛 fan-out 引入的第 2 处每子步分配**：`World::slot_to_dense`。**2026-10-06 已缓存**：热路径 `solve_partitioned` 走 `SlotDenseCache::get_or_fill`，有效性判据是**真实输入**（`self.order` 的快照逐位相等 + 映射长度 == `slot_high_water`）而**不是** epoch 计数器——后者漏一个改动点就静默返回过期值，正是本仓被咬过两次的那类错误。`order` 全仓只有两个改动点（`add_body` 的 `push` / `remove_body` 的 `remove`），且 `Slab::free` 必定紧邻 `order.remove`；两半守卫各有守护测试，且都**实证过改坏后会失败**（去掉 `order` 那一半 → `remove_body_invalidates_cache` 报出 `[0,1,2,3]` vs `[0,MAX,1,2]` 的静默左移；去掉长度那一半 → 白盒测试失败）。因为 `order` 只在增删体时变，稳态下每帧 `substeps` 次调用**全部命中**，每帧 0 次分配（原为每子步 1 次）。**公开的只读 `partition_rows_by_island` 仍现算**：它每帧一次而非每子步一次，且不该为了填缓存把纯查询放宽成 `&mut self`；两条路共用同一份填充逻辑，不存在算出不同结果的可能。**BVH 部分已修**（同批）：`build_bvh` 无复用入口的问题由 `bvh_broad_phase_into` + `BvhScratch` 解决，`World::broad_phase` 已接线，`pairs` 改为就地清空重填。**实测 n=997 时单次从 1005 次堆分配降到 0**（预热后），pair 集合与顺序逐元素相同。**剩下的真缺口**：BVH 仍是每子步从零建树（`O(n log² n)`），缓冲复用只消掉了分配没有摊销构建成本；要摊销需把树提升为可持久化结构，而那会改变 pair 顺序 → 改变行序 → 需要重录全部黄金值 |
//! | 5 | 恢复系数（restitution）未消费 | **开放** | `gvpe_solver::ConstraintRow` 无该字段（`gvpe-constraint` 侧 `KNOWN_GAPS` #4 同一根因）。当前碰撞是**完全非弹性**的 |
//! | 6 | 惯量张量仅对角 | **开放** | 沿用 `gvpe_solver::RigidBody` 的 MVP 简化（主轴对齐世界轴），斜对角惯量走 `gvpe-math::Mat3` 扩展 |
//! | 7 | **warm-start 在生产里是 no-op**（求解结果从不写回 `self.rows`） | **开放**（根因已定位，2026-10-06） | [`gvpe_solver::Solver::solve_rows`] 改写的是 [`RowPartition`] 桶里的**副本**，而 `WarmStartCache::capture_from(&self.keys, &self.rows)` 读的是 `self.rows`,两者之间**没有写回** ⇒ 存回去的就是本帧暖启动时读进来的旧值,逐帧回溯到冷启动的 `0.0`。**实测**:240 帧、60 位末态状态,`warm_start = true` 与 `false` **逐位完全相同**,而 `warm_start_hits` 照常累加到 **1995**。**成因早于按岛 fan-out**(已核 `f27ec00` 同样无写回)。**为何长期没被发现**:既有两条测试一条只断言 `warm_start_hits > 0`(查没查)、一条只断言关闭后 `== 0`(关没关),**没有一条**断言它改变了结果 —— 测的是量具的读数,不是被测的量。**依赖**:修它会立刻暴露 `gvpe-solver` 的 `KNOWN_GAPS` #1/#2(λ 虚高吃掉注入速度),故必须与之一并解决,单独修会让默认行为变差。**2026-10-06 拍板：按「降级为统计」处理** —— 保留 `WorldConfig::warm_start` 与 `warm_start_hits`,但明确标注二者**不改变结果**（已写进该字段文档与 `StepStats::warm_start_hits` 文档）。不选「承认并移除」是因为删 `pub` 配置字段是 API 破坏、且会连带消掉 `gvpe-constraint` `KNOWN_GAPS` #10 的接线目标;不选「改求解器形态」是因为它要重录全部黄金值并重验全部物理不变量（`case_it_26` 的库仑锥断言首当其冲),不适合与性能批次混做,已记为**独立专项**。**本项随之转为「已知并接受的现状」,不再是待修缺陷**,但守护测试 `tests::warm_start_toggle_does_not_change_results` 仍钉住该行为:它一旦失败即说明 warm-start 真的生效了,必须重新走一次拍板 |
//! | 8 | 凸包面提取在窄相热路径上**无法跨帧缓存** | **开放**（2026-10-07 登记） | [`narrow::narrow_phase`] 的 `ConvexHull × Box` 臂每子步对每个候选对调 [`gvpe_collision::convex_hull`] 重跑一次面提取。**实测**（release, 8 点立方体 → 12 面, warmup 100 对）**≈ 2.83 µs/次**、一对两凸包 ≈ 5.7 µs；debug profile 同条件 **13.6 µs/次**。**不能缓存的原因**：[`ShapeSpec::ConvexHull`] 的点云是**局部空间**的，[`ShapeSpec::to_world`] 每子步把它旋转 + 平移成世界坐标，于是每帧面对的是**一批不同的点**，`convex_hull` 的增量面提取无法复用。**规模实测**（`tests_v019::sat_scale_1000_face_hull_vs_box_report`）：1000 面凸包 × Box 的 5503 根候选轴在 release 下 **8.50 ms**，说明面数是主要成本项。**三条出路**：(a) 把 `ConvexHull` 的面结构在**局部空间**建一次并缓存，每帧只变换面法向与截距 —— 需要 `Shape` 持有缓存而非纯点云，属形状表示变更；(b) 给 `sync_shapes` 加一个「本帧位姿未变则跳过重建」的门（静态体白赚，动态体无效）；(c) 接受现状。**当前按 (c) 走**，因为宽相已经把绝大多数远距离对挡在外面，实测凸包场景（1 体 + 地面）下这一项不构成瓶颈 |
//! | 9 | GJK 对点云凸包的**距离读数是坏的** | **开放**（2026-10-07 定位） | [`gvpe_collision::narrow_phase`] 的 `do_line` 在「原点落在 AB 方向的 voronoi region」分支里写 `*direction = cross.cross(ab)`（`gvpe-collision/src/narrow_phase.rs:281`）。按 BAC-CAB，`(ab×ao)×ab = ao·\|ab\|² − ab·(ao·ab)` = `\|ab\|² × ao_perp` —— **从未归一化**。该分支的代码注释断言「标准 GJK 推导下 `\|direction\| = \|v_closest\|`」，**该断言不成立**（只有 `do_point` 与 `do_line` 的端点分支满足）。**后果**：`Separated` 的 `distance` 被放大 `\|ab\|²` 倍。**实测**：地面盒（半尺寸 10）× 凸包、实际穿透 **0.10 m** 的配置，`gjk` 报 `Separated { distance: 608.4279 }` —— 物理上不可能（任两点最大可达约 25 m）。**方向是对的**（`normal_a_to_b = direction / distance` 仍是真单位向量，搜索方向的**符号**也保持，故收敛判据 `new_point.dot(direction) <= 0` 不受影响），**坏的是量**。**为什么至今没炸**：Box×Box 走解析裁剪、Sphere 走解析闭式，Box×Box/Sphere×Box/Sphere×Sphere 三条已接的路径都不经过 GJK；`ConvexHull × Box` 在 v0.21 之前经过，而它当时**已经因为更早的失败**（GJK 误报分离 ⇒ 流形恒 0）而不产接触。**仍未覆盖**：`ConvexHull × Sphere` / `ConvexHull × ConvexHull` 两条组合仍走 GJK + EPA，其 `Separated` 的 `distance` 与去重早退（`:153-158`）的判定都建立在坏量上，**调用方不得依赖其距离值**。**修法**：把 `do_line` 的方向改成 `-closest`（线段上距原点最近点取反）并让 `direction` 单位化，或在收敛判定处改用独立的最近点距离而非 `\|direction\|` —— 后者改动更小且不影响法向。**不在本批修**：会改 `narrow_phase` 的既有数值输出，而 `tests_v019` / `tests_v020` 有一批以当前 GJK 行为为基线的断言，需单独走一轮基线重录 |
//! | 10 | **旋转体（yaw 后）场景求解器发散** | **已关闭**（2026-12-25：前提被实测证伪） | **实测**（240 帧 @ 60Hz，`substeps=4`，`mu=0.5`，debug profile）：两个堆叠盒叠在盒地面上，**只把 yaw 从 0 改成 30°**、其它一律不动 —— 无 yaw 的对照组 A（立方）与 C（板状）都收敛到几何上正确的静止堆叠位置（`low.y` = 盒半高、`top.y` = 低盒顶面 + 盒半高）并**入睡**；带 yaw 的 B（立方）末态 `top.y` = **22.88920**、D（板状）末态 `low.y` = **98.13714** / `top.y` = **446.65247**，两者**都不入睡**。**发散是确定性的**：同场景跑两次末态逐位相同。**迭代数从 12 提到 64 使发散恶化约 7 个数量级**（D 的 `top.y` 446 → F 的 **4.1946e9**）——「迭代越多越糟」是**发散求解器**的签名，不是抖动、不是精度不够。**#6（惯量张量仅对角）解释不了它**：本场景惯量是**各向同性**的（`BodyDesc::cube` 三轴相等），而各向同性时 `R·(c·Id)⁻¹·Rᵀ = c⁻¹·Id` **精确成立**（见 `gvpe-solver/tests/known_gap_inertia_diagonal_only.rs`），故根因必在惯量路径之外。**读数须知**：「初始重叠 0.4 m」的变体（上下盒初始就穿透）在**有 yaw 与无 yaw 时发散程度几乎相同**（实测 `\|v\|max` 58.6560 vs 58.6557）—— 那条路是由**初始穿透**驱动的，与 yaw 无关；「yaw 是开关」的结论只在**无初始重叠**的场景成立。**根因尚未证明**：候选是接触几何一侧（窄相选点 → 接触臂 `r` → 角雅可比 `r×n` → `effective_mass`），或求解器的冲量复合路径。**守护测试**：`tests/known_gap_rotated_body_instability.rs`（characterization：断言对照组收敛到静止位置并入睡、发散是确定性的、用例表保持单变量对照结构；缺陷指标只打印不断言，以免把缺陷钉成契约）。**修法未实施**：把 `inv_inertia_diag` 当作局部空间量处理会改全部既有数值输出，需重录 `golden_island_fanout` 的 123 个逐位常量 **2026-12-25 追认(批次 K,实测):登记的那个现象**已不复现** —— 本文件那 9 个变体(`crates/gvpe-runtime/tests/known_gap_rotated_body_instability.rs`)现在**全部收敛**:带 yaw 的 **B / D / F / H** 都**收敛到几何上正确的静止堆叠位置并入睡**(旧实测表记的是 B `top.y` = **22.88920** / D = **446.65247** / F = **4.1946e9** / H = **2351.95605**,全部**不睡**)⇒ **「yaw 是发散的开关」这条结论已被实测证伪** ⇒ 按「**前提被实测证伪**」**关闭**(与 `gvpe-solver` #4 同一裁定口径)。**归因(实测)**:把 `crates/gvpe-runtime/src/world.rs` **逐字**换回本批之前的版本(HEAD)实测**同样收敛** ⇒ **不是本批修 μ 造成的**,而是**旧表早已过期**(属先前批次遗留的**文档漂移**:那张表录于更早的树,之后有批次改了全部既有数值输出却**没有**重录它)⇒ 本批只按实测刷新该表并**追加**追认,原文保留。**μ 扫描(实测)**:同一组 9 个变体 × μ ∈ {0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.7, 1.0} ⇒ **没有任何一档**让 yaw 变体发散 ⇒ 「yaw ⇒ 发散」这条因果链**在当前求解器上不可复现**。**反向闸门(本批新增)**:该文件的 `yaw_variants_also_converge_to_resting_stack`(守护测试)钉住「带 yaw 的 B / D / F / H 必须收敛到几何静止位置并入睡」⇒ 谁把发散改回来,门禁就红。⚠️ **本条不覆盖的范围**:「旋转体发散」在**别的**配置上是否复现,**本批未证明**;若将来真的复现,再重开。**残留的真实缺陷已另立 #17**(初始重叠 ⇒ 上盒穿透) |
//! | 15 | **球堆不收敛**:接触求解器在极限环里持续注入能量 ⇒ `33` §2.3「稳定 3 秒」不可达,**阻尼不是解药** | **开放**（2026-12-24 定位） | **现象**:`33` §2.3「500 个 sphere 稳定 3 秒」不可达 —— 3 秒末只有 **66/500** 入睡。**旧口径已被实测证伪**:仓库此前把这条缺口归因于「**无阻尼**」（`BUILD_VERIFICATION.md` §6.5.12.6 / §6.5.12.1 / `39_release_checklist.md` §1.2 —— 注:该用例 `#[ignore]` 原因所指向的 `33` §9.6 **只记录「兑现一半」,本身并未把缺口归因于阻尼**）。**证伪实测（2026-12-24）**:阻尼能力落地（`#13` 已关闭）后对**同一场景**做**阻尼系数单变量扫描**（其余一律不动,180 帧 = 3 s）⇒ 入睡数 **66(k=0) → 71(1) → 76(2) → 77(4) → 82(8) → 103(16) → 109(32) → 127(64)**,最大残余速度 **2.4817834 → 0.10086746 m/s**（降 **24.6×**）⇒ **阻尼确实在耗散,但离 500/500 差得很远 ⇒ 阻尼不是解药**。**真阻因（实测）**:把时间尺度拉到 600 帧（10 s）、`k = 64` ⇒ `Σ|v|²` 在第 90 帧**触底 0.153** 后**回升**到第 420 帧的 **3.498**（**23×**）,最大速度触底 0.060 后回升并稳在 **0.20 m/s**;低于入睡阈值（0.01 m/s）的球数也从 143（第 270 帧）回升到 190（第 600 帧）⇒ 低速球被**重新加速** ⇒ `frames_below_threshold` 反复清零 ⇒ 永不入睡 ⇒ **不是耗散不足,是求解器侧的残余抖动**。**已排除的候选**:Baumgarte `bias_beta`（[`WorldConfig::bias_beta`],默认 **0.2**）—— 实测 `β ∈ {0.05, 0.1, 0.2}` 三档在 `k = 64` 下曲线**几乎重合**（第 150 / 300 / 450 / 600 帧的 `Σ|v|²` 逐档相差 **< 15%**）⇒ **位置修正不是注入源**;而 `β = 0` ⇒ 穿透无从纠正 ⇒ 直接**爆炸**（600 帧末 `Σ|v|²` = **369425**、最大速度 **41.93 m/s**、**0/500** 入睡）⇒ 位置修正本身是**承重**的。**守门测试**:`crates/gvpe-runtime/tests/l1_scenarios.rs` 的 `l1_sphere_pile_500_damping_reduces_residual_velocity`（守护测试,钉「阻尼确实生效」;**变异对照**:撤掉 `Solver::apply_damping` 的调用 ⇒ 变红）+ `l1_sphere_pile_500_damping_alone_does_not_reach_stable_three_seconds`（`#[ignore]` 特征化测试,钉「阻尼不是解药」+「能量触底后回升」）。**修法未实施**:下一步应在**接触-摩擦耦合 / 顺序冲量过冲**方向做单变量实验（候选:库仑摩擦系数 `friction_mu`、迭代次数 `iterations`）,**而不是继续调阻尼** ⇒ 详见 `BUILD_VERIFICATION.md` §6.5.18 与 `33` §9.10。**2026-12-24 追认(实测)**:库仑摩擦系数 `friction_mu` **已被单变量排除** —— `μ ∈ {0, 0.3, 1}` 在 `k ∈ {0, 64}` 下 600 帧读数**逐位完全相同**（入睡数、`Σ|v|²`、最大速度全部一致）⇒ **摩擦系数在本场景下不是有效旋钮** ⇒ 候选「接触-摩擦耦合」**降级**;本批**未**区分「摩擦界 `μ·λ_n` 恒为 0」与「摩擦行未参与求解」（需白盒读数,列为下一步细分候选）。**2026-12-24 追认(实测)**:迭代次数 `iterations` **也被单变量排除** —— `iterations ∈ {4, 12, 32}` 在 `k = 64` 下第 600 帧的 `Σ|v|²` 为 **2.4060 / 2.3079 / 2.2764**、入睡数 **135 / 136 / 138**（放大 8 倍几乎无影响）⇒ **极限环不是「迭代不够」造成的** ⇒ 候选「顺序冲量过冲」**降级**;正面信息:第 150 帧的 `Σ|v|²` 随迭代次数**单调下降**(0.5813 → 0.4610 → 0.4382)⇒ 迭代**确实在收敛接触求解**,只是收敛到**同一个能量的极限环** ⇒ 该极限环是**结构性的**。**剩余候选**:(c) 接触行重建时的速度继承(**首要**,本批未测)/(d) 摩擦界 `μ·λ_n` 恒为 0 与摩擦行未参与求解的分叉/(e) **阻尼的施加时机**(挪到求解**之后**能否盖住被注入的能量;成本极低)。**2026-12-25 追认(实测更正,批次 J)**:上面那句「**不是耗散不足,是求解器侧的残余抖动**」与「**极限环**」这一整套说法**已被实测证伪** —— 批次 I 只看了**动能** `Σ|v|²`,**没算势能**。实测(2026-12-25)球堆的**总能量(动能+势能)在 600 帧里单调下降**:`k = 0` **6045.85**(f30)→**2009.02**(f600);`k = 64` **6388.49**(f30)→**4824.56**(f600)⇒ **不存在能量注入**;动能的「触底后回升」是**势能→动能**的转移(球堆重心持续下降,`pe` 单调降)。**真阻因(更正)**:球堆**不是不收敛,而是它的「沉降/铺开」过程本身就要好几秒** —— 实测**水平跨度**从 **5.31 m** 涨到 **11.50 m**(= 容器内宽,撞墙为止),摊开在第 **180~300** 帧之间完成 ⇒ **「3 秒末 500 球全部入睡」与「摊开尚未完成」直接冲突** ⇒ **§2.3 的缺口是【几何/时间尺度】的,不是【数值能量】的**。**守门测试(批次 J 新增)**:`crates/gvpe-runtime/tests/l1_scenarios.rs` 的 `l1_sphere_pile_500_total_energy_never_increases`(守护测试,钉「总能量单调下降 ⇒ 无注入」且「动能确实回升」—— 两件事别混谈)+ `l1_sphere_pile_500_spreads_until_it_hits_the_container_walls`(`#[ignore]` 特征化测试,钉「摊开到撞墙要到第 180~300 帧」)。**另新登记**:`gvpe-solver` `KNOWN_GAPS` **#4**「零穿透的承载接触拿不到摩擦边界」(摩擦箱只在法向行 `|bias| > EPSILON` 时才开 ⇒ 零穿透接触恒无摩擦;**修法**:接触组识别改用**形状**判据)。**修法未实施**:下一步应在**「摊开速率」与「沉降完成判据」**方向做实验(候选:更紧的初始堆积 / 更矮的容器以缩短摊开距离、判据从「3 秒全部入睡」改成「摊开完成即达标」、或引入**滚动阻力**),而不是继续调阻尼 / 位置修正 / 摩擦系数 / 迭代次数 ⇒ 详见 `BUILD_VERIFICATION.md` §6.5.19 与 `33` §9.10.10**2026-12-25 追认(批次 K,实测更正)**:上面那句「**库仑摩擦系数 `friction_mu` 已被单变量排除** —— `μ ∈ {0, 0.3, 1}` 逐位完全相同 ⇒ **摩擦系数在本场景下不是有效旋钮**」**已被实测证伪** —— 那不是「μ 在本场景下不起作用」,而是 **`WorldConfig::friction_mu` 当时根本没接到求解器**(死旋钮):`World::new` 构造 `SolverConfig` 时只带了 `iterations` / `bias_beta` ⇒ 求解器一直用 `FrictionConfig::default()` 的 0.3 ⇒ 三档**必然**逐位相同。批次 K 已把 μ 接进求解器(`Solver::set_friction_mu` + `World::new` 写入 + `World::step` 每帧同步)⇒ **μ 现在是有效旋钮**。**但 §2.3 的缺口没有被这一步修好**:缺口**仍是【几何/时间尺度】的**(球堆向外铺开、撞墙),与 μ 无关 ⇒ 上面「真阻因(更正)」那条结论**不受影响**。⇒ 详见 `33` §9.10.11 与 `BUILD_VERIFICATION.md` §6.5.20 |
//! | 11 | **两个静态体相接 ⇒ 整帧 `step` 失败**（`DegenerateJacobian`） | **已关闭**（2026-12-24 落地） | **现象**：两块静态盒摆成**恰好相切**（零间隙、零穿透）时，`World::step` 在**第 0 帧**返回 `Err(StepFailed(DegenerateJacobian))` —— 不是「跳过这两个体」，而是**整帧失败**、调用方拿到 `Err`。实测留 0.2 m 间隙后同一场景 180 帧全部正常。**根因（两处设计相撞）**：① `gvpe-collision` 的宽相 AABB 判据是**包含式**的（`broad_phase.rs` 的 `aabb_overlap_3d`：`a.min.x <= b.max.x` 等）⇒ **相切即算重叠** ⇒ 进候选对 ⇒ 窄相产流形 ⇒ 产接触行；② `gvpe-solver` 的 `solve_row` 对「**两端都静态**」的行**刻意不走惰性短路**（短路判据带着 `!(a.is_static() && b.is_static())`），照常算 `effective_mass` = 0 ⇒ 按设计报 `DegenerateJacobian`（「把一个真实错误悄悄吞成成功」）。**使用面影响**：「地面由两块方砖拼成」「容器由四块板拼成」「两个静态挡板并排」这类**完全正常**的场景会让仿真**直接停摆**，而错误消息「约束 Jacobian 退化」完全没指向真正的成因。**特征化测试**：`tests/l1_scenarios.rs` 的 `static_bodies_touching_each_other_abort_the_frame`（`#[ignore]`，钉住当前行为）+ `static_bodies_with_a_gap_run_fine`（钉住可用绕法）。**修法三选一（需拍板，本批未实施）**：(a) 宽相 AABB 判据改**严格**不等号 ⇒ 相切不再算重叠 —— 但会改变 pair 集合 ⇒ 改变行序 ⇒ **需重录 `golden_island_fanout` 的 123 个逐位常量**；(b) 窄相丢弃「两端都静态」的流形 —— 与 `gvpe-solver` 刻意保留的设计**直接冲突**，等于把真实错误吞成成功；(c) `add_body` 期前置校验并给出可读原因（不改变运行期语义）—— 但静态体是**逐对**关系，单体校验查不出来，需全场景图检查。**2026-12-24 关闭** —— **落点**：[`World::narrow_phase`] 里**跳过「两端都静态」的候选对**（新增私有辅助 [`World::both_static`]），与 `joint_linked`（#12 的修法）同款。**为什么在运行时而不是求解器**：静态体不可动 ⇒ 两者的接触约束**永远无法被满足**（`effective_mass == 0`）⇒ 该约束**没有物理意义**（行业标准：主流引擎同样不把两个都不可动的体放进碰撞对）；而「两块静态盒恰好相切 / 互相重叠」是**正常**搭景手法（地面拼砖、容器拼板、L 形墙拼两块）⇒ 让它整帧 `Err` 不能接受。**求解器侧一个字没动** —— 它的「静态+静态 ⇒ 报错」设计原样保留（低层组件不知道调用方的意图，是**运行时**决定「这种对不需要接触」）。**数值零变化**：黄金场景的两个静态体相距 20 m ⇒ 本条过滤不产生任何接触行 ⇒ **234 个逐位黄金常量一个字节都没改**（实测全绿）。**代价（如实登记）**：静态体**互相穿透**这个「场景搭错了」的信号，从「整帧 `Err`」变成「安静地被忽略」。**守门测试**：`tests/l1_scenarios.rs` 的 `static_bodies_touching_each_other_no_longer_abort_the_frame`（**特征化测试翻转**成守护测试，改名同仓内先例）+ `overlapping_static_bodies_no_longer_abort_the_frame` + `static_dynamic_contacts_still_work_while_static_pairs_are_filtered` + `static_dynamic_contacts_are_not_filtered`（**纯反面钉子**：钉「过滤没有过头」）。**变异对照**：删掉窄相里的过滤 ⇒ 实测 3 条变红、纯反面钉子仍绿 ⇒ 闸门真的在守这个修复。**复议了 2026-12-22 的「维持登记不改语义」裁定**（该裁定的理由是「三条修法**都会**改变既有数值或 API 语义」；本方案两条都不成立 ⇒ 前提不复存在），裁定原文保留在 `BUILD_VERIFICATION.md` §6.5.7.5，详见 §6.5.17.3 |
//!
//! | 12 | **关节相连的两个体会互撞**（铰链场景必炸） | **已关闭**（2026-12-22 落地） | **现象**：两个由铰链相连的 box **端对端相接**（共享一个面）时，一相对转动就必然互相穿模；而「接触禁止穿透」与「关节要求锚点重合」在枢轴处是**互相矛盾**的两条约束 —— 求解器在两者之间来回拉扯，表现为场景发散。**实测（铰链摆场景，静态根 + 2 杆 + 2 铰链）**：过滤前第 1 帧就把枢轴拉开 `1.76e-1 m`，3 帧内 `worst_pivot_gap` 达 `5.24e11 m`、`worst_out_of_plane` 达 `5.94e10 m`；把接触去掉（两段留 `5 cm`）后同一场景稳定摆动 ⇒ 真因是**接触**、不是铰链角行（把铰链换成球窝关节逐位相同）。**修法**：按业界标准做法让**关节相连的两个体不参与彼此碰撞**（`PhysX` `disableCollision` / Bullet `noCollisionConnected`）—— 落地在 [`World::joint_links`] + 窄相过滤（[`World::narrow_phase`]），关节集合变化时（`add_joint` / `remove_joint` / `remove_body`）同步维护。**过滤后实测**：同一场景 `contact_manifolds = 0`、枢轴间隙稳定在 `8.5e-4 m`、摆动正常。**取舍**：目前**默认开启、不可逐关节关闭** —— 「相连体仍要互撞」的场景暂不支持（需要时另立专项） |
//! | 13 | **求解路径无阻尼** ⇒ 理想摆「最终静止」不可达 | **已关闭**（2026-12-23 落地） | `gvpe-runtime` / `gvpe-solver` 这条生产路径**全仓没有任何阻尼参数**：[`BodyDesc`] 无阻尼字段、[`World::step`] 不施加阻尼（实测单杆单摆 180 帧能量在 `-0.046 J … +0.026 J` 之间**周期性**振荡、不收敛到 0 ⇒ 摆锤一直在摆）。**别处有阻尼但用不上**：`gvpe-dynamics` 的 `apply_damping` 与 FFI 的 `GVPE_STEP_FLAG_APPLY_DAMPING` 走的是**另一条**积分路径（FFI 侧的 `BodyState::integrate`），**不经过关节求解器** ⇒ 有关节的场景无法用它们。**影响**：`33_typical_game_scenarios.md` §2.4 的「最终静止」当前**不可达** —— 缺的是**阻尼能力**、不是铰链能力。补它要改 `World` 的积分路径 ⇒ 会改全部既有数值 ⇒ **需重录 123 个逐位黄金常量** ⇒ 独立批次。**2026-12-23 关闭** —— **落点**：[`BodyDesc`] 新增 `damping_linear` / `damping_angular`（单位 `1/s`，**默认 `0.0`**）→ `World::add_body` 把它搬进 `gvpe_solver::RigidBody`（**跟着 body 走**，不另开平行索引表）→ `World::substep` 在 `apply_gravity` 之后、**约束求解之前**调 `gvpe_solver::Solver::apply_damping`（衰减 `v *= 1/(1+k·dt)`，与 `gvpe-dynamics` 的 `apply_damping`、FFI 的 `GVPE_STEP_FLAG_APPLY_DAMPING` **同一套语义**）。**为什么放在求解之前**：求解器看到的是**阻尼后**的速度 ⇒ 两端阻尼系数不同的关节体在子步结束时**约束仍被满足**（放在求解之后会留下残余相对速度，要到下一子步才补得回来）。**既有数值零变化**：默认 `k = 0` ⇒ 该步是**逐位 no-op** ⇒ **234 个逐位黄金常量（123 + 111）全部不需要重录**（实测：黄金回归全绿）。**守门测试**：`crates/gvpe-runtime/tests/damping.rs`（零阻尼逐位恒等 / 阻尼使能量衰减 / 铰链仍咬合 / **带阻尼场景末帧速度的逐位黄金** / **两端阻尼系数不同时的枢轴相对速度** / **入口拒绝负的与非有限的阻尼系数**）+ `crates/gvpe-solver/src/solver.rs` 的白盒 `damping_tests`（衰减语义 / 零阻尼逐位 no-op / 静态体与入睡体跳过 / 负阻尼按无阻尼处理）。**「施加时机」这条决策有闸门**（实测：把阻尼挪到「求解之后」的两个落点——积分之后 / 求解后积分前——各自能抓住，靠的是末帧速度的**逐位黄金** + **枢轴相对速度**两个观测量；详见 `BUILD_VERIFICATION.md` §6.5.16.7.2）。**FFI 侧余项（未做）**：C ABI **没有角阻尼字段** ⇒ 角阻尼只能从 Rust 侧用；另 FFI 的 world 路径此前**静默丢弃** `linear_damping`，本批已接上（**行为变更**，见 `CHANGELOG.md`） |
//! | 14 | **多关节链（3+ 体）失稳** | **已关闭**（2026-12-23 落地） | **现象**：**链**式关节场景（静态根 + 2 段以上）会失稳 —— 枢轴间隙在若干帧内越过 `1e-2 m` 并发散。**实测（`substeps = 4` / `iterations = 12`，180 帧）**：静态根 + 2 球链第 **60** 帧失稳、+ 3 球链第 **13** 帧、§2.4 的 2 杆链第 **21** 帧。**与 `Hinge` 无关**：把关节换成球窝（`Point`）后**逐位相同** ⇒ 是**既有的点关节链**问题，不是本批新增能力带来的。**与子步/迭代数无关**：`substeps` 4 / 8 / 16、`iterations` 12 / 32 **都在同一帧**炸 ⇒ 不是「步长太大」或「迭代不够」那种可调参数问题。**已有的 2 体点关节与单杆单摆都稳定**（实测 180 帧无发散）⇒ 问题出在「链」这条路径上（中间体同时被两个关节行拉扯）。**2026-12-22 补充：本批修掉 `gvpe-solver` 的摩擦组误判（`sync_friction_bounds` 把关节行当成摩擦行）之后，这条**仍然**在第 **21** 帧发散**（`#[ignore]` 的特征化测试 `l1_jointed_pendulum_equal_mass_chain_diverges` 的读数未变：`blew_at = Some(21)`、`worst_gap = 0.010903596`）⇒ **它不是那条误判的后果**，另有成因**。**2026-12-23 关闭 —— 根因是 `gvpe-solver` 的求解器形态是「块 Jacobi」而不是 Gauss–Seidel**：`solve_rows` 的行内循环里，一行解出来的冲量**只累加进 scratch、当轮不改速度** ⇒ 同一轮迭代里**所有行看到同一份速度**。链上「中间体同时被两组关节行耦合」，同轮里两组的修正按同一份（过时的）速度各算各的 ⇒ 互相打架 ⇒ 振荡发散。**实测证据**：修前等质量链第 **21** 帧发散，第 **22** 帧单帧能量注入 **+15.75 J**、两个枢轴间隙从 `1.2e-3` 跳到 `1.1e-1`（其后逐帧 ×5~10 指数增长），角速度每帧近乎翻号（周期 ≈ 2 帧）；`guard_rollbacks` / `speed_clamps` **全程 0** ⇒ 能量由**求解器自身**注入、不是发散守卫或限速的副作用。把行内循环改成**逐行 flush**（真 GS）后同一场景 **600 帧稳定**：最坏能量漂移 `+0.082 J`（无注入）、最大枢轴间隙 `4.3e-3 m`、无守卫回滚。**修法**：[`Solver::flush_row_bodies`] —— 行内逐行把本行两个 body 的待施加冲量**立刻**落到速度上（语义与「整轮 flush 全部成员」**逐位等价**，代价 O(1)）。**这也纠正了实现与设计文档的偏离**：`docs/04_detailed_design/17_detailed_design.md` §6 的参考实现明写 `apply_impulse(state, &rows[i], applied);   // 即座に速度へ反映（Gauss-Seidel, Jacobi ではない）`，`gvpe-solver` 与 `gvpe-runtime` 的模块文档也都声称「按行序做 Gauss–Seidel 扫描（行序即语义）」—— **三处文档一致，只有实现是 Jacobi**。**代价**：全部既有数值改变 ⇒ 123 个逐位黄金常量**已重录**（其中 11 项变化）；另有两处测试的**观测量**需要更正（见 `BUILD_VERIFICATION.md` §6.5.11）。**守护测试**：白盒 `gvpe-solver` `later_row_sees_impulse_applied_by_earlier_row`（钉住「后一行必须看到前一行已施加的冲量」）+ 黑盒 `l1_scenarios` 的 `l1_jointed_pendulum_equal_mass_chain_stays_stable`（原 `#[ignore]` 特征化测试**翻转**成守护测试） |
//! | 16 | **`WorldConfig::friction_mu` 是死旋钮**（改了 μ，仿真一点都不变） | **已关闭**（2026-12-25 落地） | **现象**：`WorldConfig::friction_mu`（默认 **0.3**）是公开的摩擦系数旋钮，但**改它对仿真没有任何影响** —— 实测（2026-12-25，批次 K 探针）：平地上带初速 `v₀ = 2 m/s` 的**方块**，`μ ∈ {0.0, 0.3, 1.0}` 三档的 300 帧位移**逐位完全相同** ⇒ 用户改 μ **什么都不发生**。**根因（两处都绕过了 μ）**：① `World::new` 构造 `SolverConfig` 时只带了 `iterations` / `bias_beta`，**没带 μ** ⇒ 求解器一直用 `FrictionConfig::default()` 的 **0.3**；② `gvpe-constraint` 侧的 `ContactConfig::mu` 只用于「**初始**摩擦界」（`μ·|λ_warm|`，而 warm-start 在生产里是 no-op ⇒ `λ ≡ 0`）⇒ 两处 μ 都被绕过。**修法（2026-12-25 落地）**：`gvpe_solver::Solver::set_friction_mu(mu)`（新增公开入口，非有限/负值按 `0.0`）⇒ `World::new` 把 `cfg.friction_mu` 写进 `SolverConfig::friction` ⇒ `World::step` **每帧**再同步一次（覆盖 [`World::config_mut`] 的运行期改动）。**修后实测（方块，300 帧位移）**：μ = 0 → **9.999933 m**（永不停）、μ = 0.3 → **0.675964 m**（完全停住，理论 `v₀²/(2μg)` = 0.68）、μ = 1.0 → **0.201563 m**（理论 0.204）⇒ **μ 真的是有效旋钮了**。**数值变化只发生在非默认 μ 上**：默认值 `0.3` **等于** `FrictionConfig::default()` 的 `0.3` ⇒ **默认路径**的既有数值**逐位不变**（`golden_split_regression` 的 **111** 个逐位黄金常量**逐字节未变**）；**非默认 μ 的路径数值会变** ⇒ `golden_island_fanout`（场景 μ = **0.5**）的 **123** 个逐位黄金常量**已于 2026-12-25 重录**（**11** 项变化；归因取证见 `BUILD_VERIFICATION.md` §6.5.20.6）；行为变更只在**非默认 μ** 上。**守门测试**：`crates/gvpe-runtime/tests/friction.rs`（**新文件**）的 `friction_mu_actually_changes_the_simulation`（方块位移：μ=0 > 8.0 m、μ=1.0 < 1.0 m、μ=0.3 < 0.2·d0、d1 < d03）+ `friction_mu_takes_effect_when_changed_mid_run`（构造 μ=0.3 刹住 → 运行期 `config_mut().friction_mu = 0.0` → 之后一路滑走 > 5 m）+ `a_load_bearing_contact_receives_friction_bounds`（**黑盒**：球带初速滑行必须被摩擦**转成滚动** ⇒ 承载接触**拿到了**摩擦界；`μ = 0` 对照组必须**逐位**保持 `v₀ = 2.0 m/s`、零自转）。**变异对照**：拆掉 `World::step` 的 `set_friction_mu` **且**拆掉 `World::new` 的 `friction:` 字段 ⇒ 守护测试**变红**；还原后**仍绿**。**为什么用方块不用球**：球会滚 ⇒ 末速度恒为 `(5/7)v₀`、与 μ 无关；方块不会滚 ⇒ 有摩擦时**完全停住**、停止距离 `v₀²/(2μg)` ∝ `1/μ` ⇒ 干净的 μ 判据。**⚠ 连带更正**：`33` §9.10.6「`friction_mu` 逐位无影响 ⇒ 不是有效旋钮」那条旧口径**被本批证伪** —— 那是**死旋钮**的产物，不是「μ 在本场景下不起作用」 ⇒ 详见 `33` §9.10.11 与 `BUILD_VERIFICATION.md` §6.5.20 |
//! | 17 | **初始重叠 0.4 m ⇒ 上盒穿透到下盒内部并最终与之重合**(与 yaw 无关) | **开放**（2026-12-25 登记） | **现象**：两个堆叠盒初始就**重叠 0.4 m** 时,求解器**没有**把穿透推出去,反而让上盒一路**下沉**,最终与下盒**重合**。**实测（240 帧 @ 60Hz,`substeps=4` / `iterations=12` / μ=0.5,debug profile）**：E（**带 yaw**）`\|v\|max` = **19.2132**、`top.y` = **1.35986**、上盒**不入睡**;G（**不带 yaw**）`\|v\|max` = **19.2137**、`top.y` = **1.33434**、上盒**不入睡** ⇒ 下盒入睡、上盒**迟迟不入睡**(240 / 600 / 1200 帧都不睡);到 **2400** 帧虽然睡了,但位置已经错了 —— E 的 `top.y` = **0.39916** ≈ 下盒的 **0.39915** ⇒ 上盒与下盒**完全重合**;G 的 `top.y` = **0.29916** ⇒ 比下盒**还低 0.1 m**、盒底已**穿过地面**(地面顶面 y = 0、盒半高 0.4 ⇒ 静止时应为 0.4)。**与 yaw 无关**：E 与 G **都**复现 ⇒ 驱动力是**初始重叠本身**,不是旋转 ⇒ 这正是 `KNOWN_GAPS` **#10** 关闭后**残留**的那部分真实缺陷。**守门测试**：`crates/gvpe-runtime/tests/known_gap_rotated_body_instability.rs` 的 B 类打印(`rotated_body_instability_is_measured_not_asserted`)钉住当前读数;本批新增的 `yaw_variants_also_converge_to_resting_stack` **刻意不覆盖** E / G(初始重叠)⇒ 避免把缺陷钉成契约。**修法未实施**(候选:深穿透的推出策略 / 位置修正 / 连续化)⇒ 详见 `BUILD_VERIFICATION.md` §6.5.20.9 |
//!
//! ### #9 口径更正（2026-12-16 追加；上表 #9 原行保留，不改写）
//!
//! 上表 #9 描述的机制**在当前代码里已不存在**：
//!
//! - 它引用的 `*direction = cross.cross(ab)` 在 `crates/gvpe-collision/src/narrow_phase.rs`
//!   里**已 0 处命中**；`do_line` 已被 1.2.1 的标准 closest-point 重写整体替换为 `reduce_simplex`
//!   （Ericson §5.1），`Separated` 的 `distance` 现在取**最近点长度**（`narrow_phase.rs:247-251`），
//!   不再是「未归一化的方向向量长度」。
//! - 实测证据：`crates/gvpe-collision/tests/gjk_epa_ci_regressions.rs:174-183` 对
//!   `ConvexHull × Box` 的分离情形断言 **GJK 分离距离 == 独立暴力真值（容差 1e-5）**，
//!   该回归在 `dev` 上**绿**。上表 #9 记录的 `Separated { distance: 608.4279 }` 是重写**之前**的读数。
//!
//! **仍未单独实测**：`ConvexHull × Sphere` / `ConvexHull × ConvexHull` 两条组合的分离距离
//! 没有对应的独立真值断言（现有回归只覆盖 hull × box）。机制上读数已由最近点长度给出、与形状无关，
//! 但按「缺标比错标安全」，这两条组合**不据此宣告已验证**。
//!
//! ### #7 的修法已实现但**不可单独上线**
//!
//! 修法是 `World::write_back_solved_lambdas`:按 `RowPartition::bucket` 的
//! `source` 把桶内 `lambda` 写回 `self.rows`（退回路径用 `flat` 的同序下标）。
//! 只写 `lambda`(`lower` / `upper` 每子步由 `sync_friction_bounds` 重算,
//! 不跨帧携带)。
//!
//! 配套的守护测试 `warm_start_actually_changes_the_simulation` 已**实证有效**
//! ——注释掉写回立刻 FAILED(缓存仍命中、末态仍逐位相同)。
//!
//! **但它不能单独上线**:一旦写回生效,warm-start 真的参与下一帧初值,于是
//! `gvpe-solver` 侧两个 λ 缺陷立刻显形 —— 既有测试
//! `set_velocity_wakes_a_sleeping_body` 由绿转红(被踢的球 `vy` 3.0 → 0
//! 且原地重新入睡)。详见 `gvpe-solver` 的 `KNOWN_GAPS` #1 / #2。
//!
//! ## 安全政策
//!
//! - 本 crate **零 `unsafe`**：帧循环只做值类型搬运与 Vec 缓冲复用；
//! - `unsafe` 全部收敛在 `gvpe-ffi` 的句柄层，本 crate 不出现在其调用栈的
//!   FFI 边界内；
//! - 所有公开类型实现 `Debug`（`workspace.lints` 的
//!   `missing_debug_implementations` 强制）；所有公开项文档化
//!   （`missing_docs` 强制）；
//! - 退化输入（非法形状 / `NaN` 位姿 / 负 `dt`）一律返回
//!   [`RuntimeError`]，**不 panic**。

mod config;
mod error;
mod narrow;
mod shape;
mod world;

#[cfg(test)]
mod tests;

pub use config::{StepStats, WorldConfig};
pub use error::RuntimeError;
pub use shape::ShapeSpec;
pub use world::{BodyDesc, RowBucket, RowPartition, RowPartitionError, World};

// **v0.14**：`JointSpec` 已经是 [`World::add_joint`] 的**公开签名参数**，但在此之前
// 下游 crate 无法命名这个类型（只能靠类型推断把字面量传进去）—— 一道真实的
// API 缺口。这里补再导出，让 `gvpe-ffi` 一类只依赖 `gvpe-runtime` 的 crate 能
// 直接构造关节，而不必为此引入 `gvpe-constraint` 依赖（后者会把它拉进依赖图）。
//
// `compare_joint_specs` 一并再导出：它是关节的**身份判据**（内容相等即同一
// 关节），去重与重复拒绝都要用。
pub use gvpe_constraint::{compare_joint_specs, JointSpec};
