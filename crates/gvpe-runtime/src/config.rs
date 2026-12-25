//! 世界配置与步进统计。

use gvpe_math::Vec3;

/// 世界配置。
///
/// 字段按「谁来消费」分组：`iterations` / `bias_beta` / `friction_mu` 三个
/// 会被同步到 `gvpe-solver::SolverConfig` 与 `gvpe-constraint::ContactConfig`
/// （后者额外需要 `dt`，由子步长在每步现算，见 [`crate::World::step`]）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldConfig {
    /// 场景重力（米/秒²），默认 `-9.81` 的 y 分量。
    pub gravity: Vec3,

    /// 每帧子步数（`1` = 不细分）。`0` 视作 `1`。
    ///
    /// 子步长 `h = dt / substeps`。碰撞响应对 `h` 敏感 —— 同一 `dt` 下
    /// 加大 `substeps` 通常带来更稳的接触求解，代价是线性增加的窄相开销。
    pub substeps: u32,

    /// 顺序冲量（SI）迭代次数。
    pub iterations: u32,

    /// Baumgarte 稳定化系数（接触穿透的位置修正比例，`0..=1`）。
    pub bias_beta: f32,

    /// 库仑摩擦系数 μ。
    ///
    /// **2026-12-25 追认（批次 K）**：本字段此前是**死旋钮** —— `World::new` 构造
    /// `SolverConfig` 时**没带 μ** ⇒ 求解器一直用 `FrictionConfig::default()` 的 0.3
    /// ⇒ 用户改 μ **什么都不发生**（实测：方块 300 帧位移在 `μ ∈ {0.0, 0.3, 1.0}`
    /// 三档下**逐位完全相同**）。本批已接上（[`crate::World::new`] 写入 +
    /// [`crate::World::step`] **每帧**同步 ⇒ 覆盖 [`crate::World::config_mut`] 的
    /// 运行期改动），**改它现在真的会改变仿真**（实测见
    /// `crates/gvpe-runtime/tests/friction.rs`）。默认值 **0.3** 与求解器默认值
    /// **相同** ⇒ **默认路径**的既有数值**逐位不变**;但**非默认 μ 的路径数值会变**
    /// ⇒ `golden_island_fanout`（场景 μ = **0.5**）的 **123 个逐位黄金常量已按
    /// 2026-12-25 的修法重录**（详见该文件内的重录追认与
    /// `BUILD_VERIFICATION.md` §6.5.20.6）。
    pub friction_mu: f32,

    /// 参与位置修正的最大穿透深度（米）。`<= 0` 表示不截断。
    pub max_penetration: f32,

    /// warm-start 开关。
    ///
    /// **当前状态（2026-10-06 修订）**：本字段**不改变任何求解结果**。
    /// 它只控制两件事：暖启动缓存的写入，以及 [`StepStats::warm_start_hits`]
    /// 的计数。
    ///
    /// **修订理由（禁回溯叙事的例外，此处是「当前状态陈述」而非历史记录，
    /// 故按实测改正）**：原文写的是「把上一帧法向冲量带到本帧初值」「关闭后
    /// 堆叠会明显更"软"且更易抖动」「也是判定抖动的对照开关」——这几句**已被
    /// 实测证伪**，原样保留会误导调用方去依赖一个不存在的行为：
    ///
    /// - 求解结果从不写回 `self.rows`（`solve_rows` 改写的是 `RowPartition`
    ///   桶里的副本，`capture_from` 读的是 `self.rows`，两者之间无写回），
    ///   存回去的就是本帧读进来的旧值，逐帧回溯到冷启动的 `0.0`；
    /// - **实测**：240 帧、60 位末态状态，`true` 与 `false` **逐位完全相同**，
    ///   而 `warm_start_hits` 照常累加到 **1995**。
    ///
    /// 完整根因、二分证明与实测复现方式见 `gvpe-solver` 的 `KNOWN_GAPS`
    /// #1 与本 crate 的 `KNOWN_GAPS` #7。
    ///
    /// **2026-10-06 拍板：按「降级为统计」处理** —— 保留本字段与
    /// `warm_start_hits` 计数，不删配置项（删 `pub` 字段是 API 破坏，且会
    /// 连带消掉 `gvpe-constraint` `KNOWN_GAPS` #10 的接线目标）；把「改求解器
    /// 形态（`integrate` 不交付冲量，改由子步开头 warm-start 交付一次）」记为
    /// **独立专项**，不与性能批次混做。
    ///
    /// 守护测试 `tests::warm_start_toggle_does_not_change_results` 把本行为
    /// 钉死：它**不是**对现状的背书，而是**绊线** —— 一旦它失败，说明 warm-start
    /// 真的开始生效了，此时必须重新走一次「移除 / 改形态」的拍板。
    pub warm_start: bool,

    /// 线速度上限（米/秒）；`None` = 不限速。
    ///
    /// **默认关闭**。打开后每子步末把超限速度按比例缩回上限，用于兜住
    /// 「单帧巨大穿透 + 大 `dt`」这类病态输入导致的数值爆炸；代价是它
    /// 会静默改变动量，所以不作为默认行为。
    pub max_speed: Option<f32>,

    /// 发散守卫：每子步末把位姿 / 速度出现 `NaN` / `Inf` 的 body 回滚到
    /// 上一步的可信状态，并把该 body 唤醒。
    ///
    /// 默认开启。`NaN` 会经由宽相比较把整个体**静默漏检**（所有比较对
    /// `NaN` 均为假），一个坏体会污染整帧的回滚决策，故默认拦在源头。
    pub divergence_guard: bool,

    /// 宽相 AABB 外扩量（米）。
    ///
    /// 默认 `0.0`（精确 AABB）。外扩只影响宽相的**筛出率**（假阳性变多、
    /// 假阴性不会变多），对正确性无影响 —— 因为真正的相交判定在窄相。
    pub aabb_margin: f32,
}

impl Default for WorldConfig {
    /// 与 `gvpe_solver::SolverConfig::default()` /
    /// `gvpe_constraint::ContactConfig::default()` 对齐：`iterations = 10`、
    /// `bias_beta = 0.2`、`mu = 0.3`、`max_penetration = 1.0`。
    fn default() -> Self {
        Self {
            gravity: Vec3::new(0.0, -9.81, 0.0),
            substeps: 1,
            iterations: 10,
            bias_beta: 0.2,
            friction_mu: 0.3,
            max_penetration: 1.0,
            warm_start: true,
            max_speed: None,
            divergence_guard: true,
            aabb_margin: 0.0,
        }
    }
}

/// 单次 [`crate::World::step`] 的统计快照。
///
/// 字段语义均为**本帧累计值**（`step` 跨全部子步累加），不是末个子步的值。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StepStats {
    /// 实际执行的子步数。
    pub substeps: u32,
    /// 宽相产出的候选对总数（跨子步累加）。
    pub broad_phase_pairs: u32,
    /// 窄相产出的接触流形数（跨子步累加）。
    pub contact_manifolds: u32,
    /// 约束行总数（跨子步累加）。
    pub constraint_rows: u32,
    /// 末次子步的物理岛数量。
    pub island_count: u32,
    /// 末次子步的最大岛规模（body 数）。
    pub largest_island: u32,
    /// 发散守卫回滚的 body 次数（跨子步累加）。
    pub guard_rollbacks: u32,
    /// 限速触发的 body 次数（跨子步累加）。
    pub speed_clamps: u32,
    /// warm-start 命中缓存的接触点数（末次子步）。
    ///
    /// **纯统计量（2026-10-06 拍板）**：本计数器**不代表任何求解效果** ——
    /// [`WorldConfig::warm_start`] 开关在本架构下不改变结果（见该字段文档）。
    /// 它保留下来是为了观测「接触持续性」：数值持续增长说明接触在跨子步保持
    /// 同一批 key。**不要**用它推断收敛质量或抖动来源。
    pub warm_start_hits: u32,
    /// 关节产出的约束行数（跨子步累加；已含在 [`Self::constraint_rows`] 里）。
    pub joint_rows: u32,
    /// 被丢弃的关节数（跨子步累加）。
    ///
    /// 正常帧应为 `0`。非 `0` 说明有关节在构建期被判为退化
    /// （锚点随位姿发散、距离关节两端重合等）；由于
    /// [`World::add_joint`](crate::World::add_joint) 已在入口拦下自环 /
    /// 死句柄 / 非有限锚点，这里的非零值对应的是**运行中才出现**的退化。
    pub joints_skipped: u32,

    /// 按岛 fan-out **退回整份扁平行序**求解的次数（跨子步累加）。
    ///
    /// 正常帧**恒为 `0`**。子步的求解路径是
    /// 「`resize_scratch` 一次 → 逐个岛桶 `solve_rows` → 整世界阶段一次」
    /// （`KNOWN_GAPS` #2）。桶是由**本子步刚刷新过的** `rows` / `islands` /
    /// `bodies` 建的，因此分区在本管线里**不可达失败**（论证见
    /// `world.rs` 中 `solve_partitioned` 的文档）。一旦这个计数器非 `0`，
    /// 说明那条"不可能"真的发生了：要么岛映射与 body 集脱节，要么某行的两个
    /// 端点解析到了不同的岛。
    ///
    /// **为什么退回而不是继续按岛解**：分区失败恰恰说明"哪行属于哪个岛"已经
    /// 不可信，此时按岛求解就是把一份可能错位的映射喂给求解器 —— 那正是本仓
    /// 吃过两次亏的那类静默错误（被静默丢弃的边、被静默重映射的索引）。退回
    /// 整份行序是本批次之前的行为，**位级正确**，代价只是这一子步没按岛拆。
    ///
    /// 它必须是**公开计数器**而不是 `debug_assert`：静默退回会掩盖一次真实的
    /// 索引域失配，而这种失配在结果里看不出来。
    ///
    /// **未覆盖**：C ABI 侧尚未映射本计数（`gvpe-ffi` 本批未动）。
    pub partition_fallbacks: u32,
}
