//! 接触流形 → 求解器约束行：翻译层。
//!
//! 依据 [`GVPE-DOC-06`](../../../docs/02_modules/06_collision_design.md) §7.1 与
//! [`GVPE-DOC-17`](../../../docs/04_detailed_design/17_detailed_design.md) §5.2：
//! 精筛产出的 [`ContactManifold`] 在本层被翻译为
//! [`ConstraintRow`](gvpe_solver::ConstraintRow) 集合，**绝不**作为图 `Constraint`
//! 节点存在（`02_physics_ontology.md` §9 绑定规则）。
//!
//! ## 行布局：`[normal, t1, t2]` 三元组
//!
//! 每个被接受的接触点恒产出**恰好 3 行**（[`ROWS_PER_CONTACT`]）：
//!
//! | 下标 | 语义 | 构造 | `lower` / `upper` |
//! |---|---|---|---|
//! | `3i` | 法向（无拉） | [`ConstraintRow::contact_normal`](gvpe_solver::ConstraintRow::contact_normal) | `0` / `+inf` |
//! | `3i+1` | 切向 1 | [`build_friction_rows`](gvpe_solver::build_friction_rows) | `∓mu·|λ_n|` 初值 |
//! | `3i+2` | 切向 2 | 同上 | `∓mu·|λ_n|` 初值 |
//!
//! 该布局是**契约**而非实现细节：`gvpe_solver::Solver::sync_friction_bounds`
//! 以"法向行 `|bias| > f32::EPSILON` + 后两行 `bias == 0`"为启发式识别接触组，
//! 按 `3` 行步长同步摩擦 box。行数不匹配会让求解器错位。
//!
//! ## 退化契约（不 panic）
//!
//! | 输入 | 行为 |
//! |---|---|
//! | 空流形 | 0 行；`manifolds_skipped += 1` |
//! | 自指流形（`body_a == body_b`） | 0 行；`manifolds_skipped += 1` |
//! | 锚点位置非有限 | 0 行；`manifolds_skipped += 1` |
//! | 接触法向非有限 / 长度 `<= 1e-6` | 跳过该点；`contacts_skipped += 1` |
//! | 接触点位置非有限 | 跳过该点；`contacts_skipped += 1` |
//! | 力臂 `r_a` / `r_b` 非有限（极端尺度溢出） | 跳过该点；`contacts_skipped += 1` |
//! | 穿透深度非有限 | 深度按 `0.0` 处理；`contacts_sanitized += 1` |
//! | 穿透深度为负 | 夹到 `0.0`（`bias = 0`，退化为"仅阻止继续靠近"） |
//! | `dt <= 0` 或非有限 | `bias = 0`（不做位置修正） |
//! | `mu` 非有限或 `< 0` | 按 `0.0` 处理（零宽度摩擦行 = 无摩擦） |
//!
//! ## 求解器侧已知耦合（不可在本 crate 修复）
//!
//! `Solver::sync_friction_bounds` 用法向行 `bias != 0` 识别接触组，
//! 故**零穿透接触组**（`bias == 0`）不会被该启发式识别，摩擦行保持
//! `build_friction_rows` 给出 / 本层 warm-start 写入的边界。
//! 本 crate 不改 `gvpe-solver`，该行为按现状记录（`lib.rs` `KNOWN_GAPS` #2）。
//!
//! **2026-12-25 追认（批次 J）**：上面那句的**编号指向是错的** —— `gvpe-solver`
//! `KNOWN_GAPS` #2 是「睡眠体行 λ 无界累积」（已于 2026-10-06 关闭），与本条描述的
//! 行为无关；本条对应的是 **`gvpe-solver` `KNOWN_GAPS` #4**（零穿透的承载接触拿不到
//! 摩擦边界，2026-12-25 登记）。原文保留不改写。
//!
//! **2026-12-25 追认（批次 K）**：上面这段描述的**行为本身仍然成立**
//! （`bias == 0` ⇒ 接触组不被识别 ⇒ 摩擦行保持零宽度），但它所依赖的**前提**
//! 「**承载着的**接触也可能零穿透」已被批次 K 的实测**证伪**（默认配置下
//! 静止球稳态穿透 **8.3240867e-4 m**、`33` §2.3 的 500 球堆 300 帧 × 4 子步累计
//! **636513** 个接触点里**漏判 0 个**、穿透**精确为 0** 的 **0** 个；
//! `bias_beta ∈ {0, 0.05, 0.2}` 三档各 80 个接触点每档只漏判 1 个且是无害瞬态）
//! ⇒ `gvpe-solver` `KNOWN_GAPS` #4 已按「**前提被证伪**」**关闭**。原文保留不改写。

use gvpe_collision::{ContactManifold, ContactPoint, PenetrationInfo};
use gvpe_core::BodyHandle;
use gvpe_math::Vec3;
use gvpe_solver::ConstraintRow;

use crate::config::{
    baumgarte_bias, is_finite_vec3, sanitize_depth, sanitize_normal, BuildStats, ContactConfig,
};
use crate::warm_start::{ContactKey, WarmStartCache};

/// 每个接触点产出的行数（`normal + 2` 切向）。
pub const ROWS_PER_CONTACT: usize = 3;

/// 一次流形构建所需的 body 世界位置快照。
///
/// 本 crate **不**持有 body 状态（那是 `gvpe_solver::BodySlab` 的职责），
/// 只在构建瞬间读两个世界位置算力臂 `r = point.position - body.position`。
/// 这样翻译层保持纯函数、可单测，也不与求解器的 body 存储耦合。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactAnchors {
    /// body A 的世界位置。
    pub pos_a: Vec3,
    /// body B 的世界位置。
    pub pos_b: Vec3,
}

impl ContactAnchors {
    /// 构造锚点快照。
    #[inline]
    #[must_use]
    pub const fn new(pos_a: Vec3, pos_b: Vec3) -> Self {
        Self { pos_a, pos_b }
    }

    /// 位置是否都有限。
    #[inline]
    #[must_use]
    pub fn is_finite(&self) -> bool {
        is_finite_vec3(self.pos_a) && is_finite_vec3(self.pos_b)
    }
}

/// 一个 [`ContactManifold`] 的行展开结果。
///
/// 行布局恒为 `[normal, t1, t2]` 三元组重复（见模块文档）。
/// [`keys`](Self::keys) 与法向行一一对应（`keys[i]` ↔ `rows[3 * i]`），
/// 供 [`WarmStartCache::capture`] 跨帧配对。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ContactConstraint {
    body_a: BodyHandle,
    body_b: BodyHandle,
    rows: Vec<ConstraintRow>,
    keys: Vec<ContactKey>,
    stats: BuildStats,
}

impl ContactConstraint {
    /// 翻译单个流形（冷启动，不带 warm-start）。
    #[must_use]
    pub fn build(manifold: &ContactManifold, anchors: ContactAnchors, cfg: &ContactConfig) -> Self {
        Self::build_with_warm_start(manifold, anchors, cfg, None)
    }

    /// 翻译单个流形，可用上一帧缓存填充 `lambda`。
    ///
    /// `warm` 命中时：法向行 `lambda = clamp(cache_lambda, 0, +inf)`，
    /// 两条摩擦行的 `lower` / `upper` 初值 = `±mu · |lambda|`；
    /// 未命中时法向 `lambda = 0`、摩擦行零宽度（与
    /// [`build_friction_rows`](gvpe_solver::build_friction_rows) 的冷启动一致）。
    #[must_use]
    pub fn build_with_warm_start(
        manifold: &ContactManifold,
        anchors: ContactAnchors,
        cfg: &ContactConfig,
        warm: Option<&WarmStartCache>,
    ) -> Self {
        let mut out = Self {
            body_a: manifold.body_a,
            body_b: manifold.body_b,
            rows: Vec::with_capacity(manifold.points.len() * ROWS_PER_CONTACT),
            keys: Vec::with_capacity(manifold.points.len()),
            stats: BuildStats::default(),
        };
        out.stats.manifolds_seen = 1;
        push_manifold(&mut out, manifold, anchors, cfg, warm);
        out
    }

    /// 由 [`PenetrationInfo`]（EPA 输出）直接构造单点接触。
    ///
    /// `position` 是接触点世界坐标（调用方通常取
    /// `shape_a.support(info.normal_a_to_b)`，与
    /// [`narrow_phase_manifold`](gvpe_collision::narrow_phase_manifold) 的取法一致）；
    /// [`PenetrationInfo`] 本身不带接触点位置，故由调用方提供。
    #[must_use]
    pub fn from_penetration(
        body_a: BodyHandle,
        body_b: BodyHandle,
        position: Vec3,
        info: &PenetrationInfo,
        anchors: ContactAnchors,
        cfg: &ContactConfig,
    ) -> Self {
        let point = ContactPoint {
            position,
            normal: info.normal_a_to_b,
            penetration: info.penetration,
        };
        let manifold = ContactManifold::single(body_a, body_b, point);
        Self::build(&manifold, anchors, cfg)
    }

    /// 流形的 body A（法向起点侧）。
    #[inline]
    #[must_use]
    pub fn body_a(&self) -> BodyHandle {
        self.body_a
    }

    /// 流形的 body B（法向终点侧）。
    #[inline]
    #[must_use]
    pub fn body_b(&self) -> BodyHandle {
        self.body_b
    }

    /// 约束行（`[normal, t1, t2]` 三元组重复）。
    #[inline]
    #[must_use]
    pub fn rows(&self) -> &[ConstraintRow] {
        &self.rows
    }

    /// 约束行可变引用（供调用方在提交求解器前注入上一帧 `lambda`）。
    #[inline]
    pub fn rows_mut(&mut self) -> &mut [ConstraintRow] {
        &mut self.rows
    }

    /// 接触点键（`keys[i]` ↔ 法向行 `rows[3 * i]`）。
    #[inline]
    #[must_use]
    pub fn keys(&self) -> &[ContactKey] {
        &self.keys
    }

    /// 构建统计（跳过量 / 净化量）。
    #[inline]
    #[must_use]
    pub fn stats(&self) -> BuildStats {
        self.stats
    }

    /// 被接受的接触点数（= 法向行数）。
    #[inline]
    #[must_use]
    pub fn point_count(&self) -> usize {
        self.keys.len()
    }

    /// 是否无行产出。
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// 行数。
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// 取第 `i` 个接触点的法向行（`i` 越界返回 `None`）。
    #[inline]
    #[must_use]
    pub fn normal_row(&self, i: usize) -> Option<&ConstraintRow> {
        self.rows.get(i * ROWS_PER_CONTACT)
    }

    /// 取第 `i` 个接触点的两条摩擦行（`i` 越界或该点被跳过返回 `None`）。
    #[inline]
    #[must_use]
    pub fn friction_rows(&self, i: usize) -> Option<[&ConstraintRow; 2]> {
        let base = i * ROWS_PER_CONTACT;
        Some([self.rows.get(base + 1)?, self.rows.get(base + 2)?])
    }

    /// 清零所有行的 `lambda`（关闭 warm-starting 时使用）。
    pub fn clear_impulses(&mut self) {
        for row in &mut self.rows {
            row.clear_impulse();
        }
    }

    /// 消耗自身取出行（`keys` / `stats` 随之丢弃）。
    #[inline]
    #[must_use]
    pub fn into_rows(self) -> Vec<ConstraintRow> {
        self.rows
    }
}

/// 把一个流形的所有可用接触点追加进 `out`（流形级退化的判定在此）。
fn push_manifold(
    out: &mut ContactConstraint,
    manifold: &ContactManifold,
    anchors: ContactAnchors,
    cfg: &ContactConfig,
    warm: Option<&WarmStartCache>,
) {
    if manifold.points.is_empty() || manifold.body_a == manifold.body_b || !anchors.is_finite() {
        out.stats.manifolds_skipped += 1;
        return;
    }

    let mu = if cfg.mu.is_finite() && cfg.mu > 0.0 {
        cfg.mu
    } else {
        0.0
    };

    for (index, point) in manifold.points.iter().enumerate() {
        let Some(normal) = sanitize_normal(point.normal) else {
            out.stats.contacts_skipped += 1;
            continue;
        };
        if !is_finite_vec3(point.position) {
            out.stats.contacts_skipped += 1;
            continue;
        }
        let r_a = point.position - anchors.pos_a;
        let r_b = point.position - anchors.pos_b;
        if !is_finite_vec3(r_a) || !is_finite_vec3(r_b) {
            out.stats.contacts_skipped += 1;
            continue;
        }

        let mut sanitized = false;
        let depth = sanitize_depth(point.penetration, cfg.max_penetration, &mut sanitized);
        if sanitized {
            out.stats.contacts_sanitized += 1;
        }
        // 单边行：沿行法向的约束值 `C_n = -depth`（重叠为负），故 `error` 取负，
        // 得到 `bias = -bias_beta * depth / dt`（见 `config::baumgarte_bias` 的符号约定）。
        let bias = baumgarte_bias(cfg.bias_beta, -depth, cfg.dt);

        let key = ContactKey::new(manifold.body_a, manifold.body_b, index as u32);
        let warm_lambda = warm.and_then(|cache| cache.get(&key)).unwrap_or(0.0);
        // 单边行：负冲量不物理（法向行 `lower = 0`），非有限值按冷启动处理。
        let lambda = if warm_lambda.is_finite() && warm_lambda > 0.0 {
            warm_lambda
        } else {
            0.0
        };

        let mut normal_row =
            ConstraintRow::contact_normal(manifold.body_a, manifold.body_b, normal, r_a, r_b, bias);
        normal_row.lambda = lambda;
        let friction_limit = mu * lambda.abs();
        out.rows.push(normal_row);
        for mut friction_row in
            gvpe_solver::build_friction_rows(manifold.body_a, manifold.body_b, normal, r_a, r_b)
        {
            friction_row.lower = -friction_limit;
            friction_row.upper = friction_limit;
            out.rows.push(friction_row);
        }
        out.keys.push(key);
        out.stats.contacts_accepted += 1;
    }
}

/// 追加单点接触的便捷入口（等价 [`ContactManifold::single`] + [`ContactConstraint::build`]）。
#[must_use]
pub fn build_single_point_rows(
    body_a: BodyHandle,
    body_b: BodyHandle,
    point: ContactPoint,
    anchors: ContactAnchors,
    cfg: &ContactConfig,
) -> Vec<ConstraintRow> {
    let manifold = ContactManifold::single(body_a, body_b, point);
    ContactConstraint::build(&manifold, anchors, cfg).into_rows()
}
