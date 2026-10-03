//! 构建配置与产出统计。
//!
//! 依据 [`GVPE-DOC-07`](../../../docs/02_modules/07_solver_design.md) §7.1：
//! 所有约束在进入求解器前必须转换为 `ConstraintRow`；本模块只定义**转换所需参数**
//! 与**转换结果的计数口径**，不含几何计算。

use core::fmt;

/// 接触行构建配置。
///
/// 字段与 `gvpe_solver::SolverConfig` / `gvpe_solver::FrictionConfig` 的对应关系：
/// - `bias_beta` ↔ `SolverConfig::bias_beta`（Baumgarte 稳定化系数）；
/// - `dt` ↔ `SolverConfig::dt`（bias 计算需要，本 crate **不**消费 `SolverConfig`
///   本身，避免与求解器配置绑死）；
/// - `mu` ↔ `FrictionConfig::mu`（库仑摩擦锥 box 近似的 μ）。
///
/// **本 crate 不读 `restitution`**：`gvpe_solver::ConstraintRow` 没有恢复系数字段，
/// MVP SI 循环（`07_solver_design.md` §6.1）也不消费该量，硬塞进 `bias` 会污染
/// 位置修正语义。恢复系数的落点见 `lib.rs` 的 `KNOWN_GAPS` #4。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactConfig {
    /// Baumgarte 系数（接触穿透位置修正比例，取值 `0..=1`）。
    ///
    /// 进入 `ConstraintRow::bias` 的形式为 `-bias_beta * depth / dt`
    /// （负号约定见 `gvpe_solver::ConstraintRow::contact_normal` 文档）。
    pub bias_beta: f32,
    /// 时间步长（秒）。用于把穿透深度换算成位置修正速度。
    ///
    /// 非有限或 `<= 0` 时**不产生 bias**（`bias = 0`），见模块文档"退化契约"。
    pub dt: f32,
    /// 摩擦系数 μ（Coulomb）。摩擦行 box 上下界初值 = `±mu * |lambda_normal|`。
    ///
    /// 非有限或 `< 0` 时按 `0.0` 处理（产出零宽度摩擦行 = 无摩擦）。
    pub mu: f32,
    /// 参与 Baumgarte 修正的穿透深度上限。
    ///
    /// 超出部分**不计入** `bias`，用于深穿透（如隧穿后的单帧巨大重叠）时限制
    /// 单帧冲量，避免求解器数值发散。取值 `<= 0` 时不做截断。
    pub max_penetration: f32,
}

impl Default for ContactConfig {
    /// 与 `gvpe_solver::SolverConfig::default()` 对齐：`bias_beta = 0.2`、
    /// `dt = 1/60`；`mu` 与 `gvpe_solver::FrictionConfig::default()` 对齐（`0.3`）。
    ///
    /// `max_penetration` 取 `1.0`（米量级，参考 `06_collision_design.md` 的场景尺度）。
    fn default() -> Self {
        Self {
            bias_beta: 0.2,
            dt: 1.0 / 60.0,
            mu: 0.3,
            max_penetration: 1.0,
        }
    }
}

/// 关节行构建配置。
///
/// 字段与 [`ContactConfig`] 同源同义（`bias_beta` / `dt`），单独成类型是为了让
/// 接触与关节的调参在类型层面互不串味。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointConfig {
    /// Baumgarte 系数（关节位置误差修正比例）。
    pub bias_beta: f32,
    /// 时间步长（秒）。
    ///
    /// 非有限或 `<= 0` 时不产生 bias（`bias = 0`）。
    pub dt: f32,
}

impl Default for JointConfig {
    /// 与 [`ContactConfig::default`] 的 `bias_beta` / `dt` 对齐。
    fn default() -> Self {
        Self {
            bias_beta: 0.2,
            dt: 1.0 / 60.0,
        }
    }
}

/// 单次构建的输入 / 跳过量计数。
///
/// 退化输入的契约是"**不 panic + 计入本结构**"：调用方无需比对行数即可判断
/// 是否有接触 / 关节因为退化被丢弃。全部计数是**只增不减的累加值**，
/// 合并多个入口的统计用 [`BuildStats::merge`]。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BuildStats {
    /// 进入构建入口的接触流形总数。
    pub manifolds_seen: u32,
    /// 被整体丢弃的流形数（空流形 / 自指流形 / body 位置非有限 / 查不到 body）。
    pub manifolds_skipped: u32,
    /// 成功产出法向行的接触点数。
    pub contacts_accepted: u32,
    /// 未产出任何行的接触点数（法向非有限 / 零长 / 接触点位置非有限）。
    pub contacts_skipped: u32,
    /// 字段被替换为定义值的接触点数（如非有限穿透深度按 `0.0` 处理）。
    pub contacts_sanitized: u32,
    /// 进入构建入口的关节数。
    pub joints_seen: u32,
    /// 成功产出行的关节数。
    pub joints_built: u32,
    /// 被丢弃的关节数（自指 / 锚点或位姿非有限 / 距离关节锚点重合）。
    pub joints_skipped: u32,
}

impl BuildStats {
    /// 累加另一份统计（原地合并）。
    pub fn merge(&mut self, other: Self) {
        self.manifolds_seen += other.manifolds_seen;
        self.manifolds_skipped += other.manifolds_skipped;
        self.contacts_accepted += other.contacts_accepted;
        self.contacts_skipped += other.contacts_skipped;
        self.contacts_sanitized += other.contacts_sanitized;
        self.joints_seen += other.joints_seen;
        self.joints_built += other.joints_built;
        self.joints_skipped += other.joints_skipped;
    }

    /// 是否有任何输入被丢弃或改写（正常帧应为 `false`）。
    pub fn has_degenerate(&self) -> bool {
        self.manifolds_skipped > 0
            || self.contacts_skipped > 0
            || self.contacts_sanitized > 0
            || self.joints_skipped > 0
    }
}

/// 一次批量构建的产出摘要。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BuildReport {
    /// 退化 / 跳过量明细。
    pub stats: BuildStats,
    /// 追加到目标缓冲的 `ConstraintRow` 总行数。
    pub rows: u32,
    /// 其中法向行数（= 被接受的接触点数）；摩擦行为 `2 × contacts_accepted`。
    pub normal_rows: u32,
}

impl BuildReport {
    /// 累加另一份摘要（原地合并）。
    pub fn merge(&mut self, other: Self) {
        self.stats.merge(other.stats);
        self.rows += other.rows;
        self.normal_rows += other.normal_rows;
    }
}

impl fmt::Display for BuildReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "BuildReport {{ rows: {}, normal_rows: {}, contacts_skipped: {}, \
             contacts_sanitized: {}, manifolds_skipped: {}, joints_built: {}, joints_skipped: {} }}",
            self.rows,
            self.normal_rows,
            self.stats.contacts_skipped,
            self.stats.contacts_sanitized,
            self.stats.manifolds_skipped,
            self.stats.joints_built,
            self.stats.joints_skipped
        )
    }
}

// ============================================================================
// 内部：有限性 / 数值净化助手（退化契约的落点）
// ============================================================================

/// 三个分量是否都有限（`gvpe_math::Vec3` 未提供 `is_finite`，故逐分量判断）。
#[inline]
pub fn is_finite_vec3(v: gvpe_math::Vec3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}

/// 法向单位化；退化（非有限 / 长度过小）返 `None`。
///
/// 长度阈值 `1e-6`（`1e-12` 的长度平方）取自 `gvpe_collision` 的接触点规模
/// （米量级）与数值噪声底噪之间的经验折中；该阈值是**定义值**：法向长度
/// `<= 1e-6` 的接触点一律丢弃并计入 [`BuildStats::contacts_skipped`]。
#[inline]
pub fn sanitize_normal(n: gvpe_math::Vec3) -> Option<gvpe_math::Vec3> {
    /// 长度平方下限。
    const MIN_LEN_SQ: f32 = 1e-12;
    if !is_finite_vec3(n) {
        return None;
    }
    let len_sq = n.length_squared();
    if !len_sq.is_finite() || len_sq <= MIN_LEN_SQ {
        return None;
    }
    let inv_len = 1.0 / len_sq.sqrt();
    let unit = n * inv_len;
    // 二次防御：单位化后仍含非有限分量（例如 `len_sq` 极小导致 `1/len` 溢出）。
    if is_finite_vec3(unit) {
        Some(unit)
    } else {
        None
    }
}

/// 穿透深度净化：非有限 → `0.0`（计入 `sanitized`），负值 → `0.0`，上限截断。
#[inline]
pub fn sanitize_depth(raw: f32, max_penetration: f32, sanitized: &mut bool) -> f32 {
    let mut depth = raw;
    if !depth.is_finite() {
        depth = 0.0;
        *sanitized = true;
    }
    if depth < 0.0 {
        depth = 0.0;
    }
    if max_penetration.is_finite() && max_penetration > 0.0 && depth > max_penetration {
        depth = max_penetration;
    }
    depth
}

/// Baumgarte bias：`+bias_beta * error / dt`。
///
/// ## 符号约定（从 `gvpe_solver` 的 SI 步反推，不靠记忆）
///
/// [`Solver::solve_row`](gvpe_solver::Solver) 的单行步进是
/// `delta_lambda = -inv_k * (J·v + bias)`，累加冲量不再变化时（`delta_lambda = 0`）
/// 有 `J·v = -bias`，即 **`bias` 决定目标修正速率的相反数**。据此：
///
/// - **双边约束**（关节点行 / 距离行）：`error` 传约束值 `C`（偏离为正），
///   目标速率 `Ċ = -bias_beta·C/dt`（朝 0 收敛）→ `bias = +bias_beta·C/dt`；
/// - **单边约束**（接触法向行）：沿行法向的约束值是 `C_n = -penetration`
///   （重叠时为负），目标速率 `Ċ_n = +bias_beta·pen/dt`（分离），
///   故 `error` 传 `-penetration` → `bias = -bias_beta·pen/dt`，
///   与 [`ConstraintRow::contact_normal`](gvpe_solver::ConstraintRow::contact_normal)
///   文档里的 `Box2D` 式约定一致。
///
/// `dt` 非有限或 `<= 0` 时返回 `0.0`（不做位置修正），避免除零产生 `inf` / `NaN`
/// 污染求解器行。
#[inline]
pub fn baumgarte_bias(bias_beta: f32, error: f32, dt: f32) -> f32 {
    if !dt.is_finite() || dt <= 0.0 {
        return 0.0;
    }
    if !bias_beta.is_finite() {
        return 0.0;
    }
    let bias = bias_beta * error / dt;
    if bias.is_finite() {
        bias
    } else {
        0.0
    }
}

/// 柔度净化：非有限 → `0.0`（硬约束），负值 → `0.0`。
#[inline]
pub fn sanitize_compliance(raw: f32) -> f32 {
    if raw.is_finite() && raw > 0.0 {
        raw
    } else {
        0.0
    }
}
