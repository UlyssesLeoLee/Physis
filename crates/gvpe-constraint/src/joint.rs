//! 关节约束：数据表示 + 行生成。
//!
//! 依据 [`GVPE-DOC-18`](../../../docs/02_modules/18_joints_ccd_design.md) §18.1–§18.2：
//! 每个关节分解为 1 个或多个 [`ConstraintRow`](gvpe_solver::ConstraintRow)，
//! 求解器**不感知关节类型**，因此本 crate 的全部关节能力 = 若干行构造函数，
//! 不需要为新关节类型改动求解器。
//!
//! ## 本轮实现的关节类型（最小可用集）
//!
//! | 类型 | 行数 | 分解 | 求解语义 |
//! |---|---|---|---|
//! | [`JointKind::Point`] | 3 | 世界轴 X/Y/Z 点约束 | 两锚点世界位置重合（球窝） |
//! | [`JointKind::Distance`] | 1 | 沿锚点连线的距离行 | `\|d\| = rest_length` |
//! | [`JointKind::Fixed`] | 6 | 3 点行 + 3 角行 | 锚点重合 + 相对角速度锁死 |
//!
//! **未实现**（`Hinge` / `Slider` / 限位行 / 破坏性 / 柔度求解路径）见
//! `lib.rs` 的 `KNOWN_GAPS` #3。
//!
//! ## 关节行的冲量边界
//!
//! 关节是**双边**约束（既可拉也可推），故行边界取 `[∓inf, +inf]`：
//! [`ConstraintRow::contact_normal`] 默认产出的是**单边**接触行
//! （`lower = 0`, `upper = +inf`，"只推不拉"），本模块逐行改写为双边。
//! 限位行（`Hinge` / `Slider`）会复用 `lower` / `upper` 钳制机制，本轮不产出。
//!
//! ## 固定关节的角行口径（已知的建模简化）
//!
//! 3 条角行按**世界轴**构造（`J_a_lin = 0`, `J_a_ang = -e`, `J_b_ang = +e`），
//! `bias = 0`：即锁的是"两 body 的世界朝向差"，且**只锁角速度**——
//! 角位置误差不做 Baumgarte 修正。后果与建议见 `lib.rs` 的 `KNOWN_GAPS` #3.2。

use core::cmp::Ordering;

use gvpe_core::BodyHandle;
use gvpe_math::{Quat, Vec3};
use gvpe_solver::ConstraintRow;

use crate::config::{baumgarte_bias, is_finite_vec3, sanitize_compliance, BuildStats, JointConfig};

/// 世界基轴（点约束 / 角行按此顺序展开，保证行序确定）。
const WORLD_AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];

/// 距离关节的最小锚点间距（长度平方下限）。
///
/// 低于该值时锚点方向不确定（`d / |d|` 病态），关节被判退化并返回 `None`。
const MIN_ANCHOR_DIST_SQ: f32 = 1e-12;

/// 关节类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JointKind {
    /// 球窝（点）关节：3 条点行把两个锚点钉在同一世界位置。
    Point,
    /// 距离关节：1 条沿连线的距离行。
    Distance,
    /// 固定关节：3 条点行 + 3 条世界轴角行。
    Fixed,
}

/// 关节描述（数据表示，不含求解状态）。
///
/// 三种变体共享 `body_a` / `body_b` / `anchor_a` / `anchor_b` / `compliance`；
/// `anchor_a` / `anchor_b` 是**body 局部系**下的锚点坐标，
/// 构建时按 body 旋转转到世界系（`GVPE-DOC-18` §18.2 的 anchor 语义）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum JointSpec {
    /// 球窝（点）关节。
    Point {
        /// body A 句柄。
        body_a: BodyHandle,
        /// body B 句柄。
        body_b: BodyHandle,
        /// body A 局部系锚点。
        anchor_a: Vec3,
        /// body B 局部系锚点。
        anchor_b: Vec3,
        /// 柔度（XPBD 风格；`0` = 硬约束）。
        compliance: f32,
    },
    /// 距离关节。
    Distance {
        /// body A 句柄。
        body_a: BodyHandle,
        /// body B 句柄。
        body_b: BodyHandle,
        /// body A 局部系锚点。
        anchor_a: Vec3,
        /// body B 局部系锚点。
        anchor_b: Vec3,
        /// 静止长度（`>= 0`；非有限 / 负值按 `0.0` 处理）。
        rest_length: f32,
        /// 柔度（XPBD 风格；`0` = 硬约束）。
        compliance: f32,
    },
    /// 固定关节。
    Fixed {
        /// body A 句柄。
        body_a: BodyHandle,
        /// body B 句柄。
        body_b: BodyHandle,
        /// body A 局部系锚点。
        anchor_a: Vec3,
        /// body B 局部系锚点。
        anchor_b: Vec3,
        /// 柔度（XPBD 风格；`0` = 硬约束）。
        compliance: f32,
    },
}

impl JointSpec {
    /// 关节类型。
    #[inline]
    #[must_use]
    pub const fn kind(&self) -> JointKind {
        match self {
            Self::Point { .. } => JointKind::Point,
            Self::Distance { .. } => JointKind::Distance,
            Self::Fixed { .. } => JointKind::Fixed,
        }
    }

    /// body A 句柄。
    #[inline]
    #[must_use]
    pub const fn body_a(&self) -> BodyHandle {
        match *self {
            Self::Point {
                body_a,
                body_b: _,
                anchor_a: _,
                anchor_b: _,
                compliance: _,
            }
            | Self::Distance {
                body_a,
                body_b: _,
                anchor_a: _,
                anchor_b: _,
                rest_length: _,
                compliance: _,
            }
            | Self::Fixed {
                body_a,
                body_b: _,
                anchor_a: _,
                anchor_b: _,
                compliance: _,
            } => body_a,
        }
    }

    /// body B 句柄。
    #[inline]
    #[must_use]
    pub const fn body_b(&self) -> BodyHandle {
        match *self {
            Self::Point { body_b, .. }
            | Self::Distance { body_b, .. }
            | Self::Fixed { body_b, .. } => body_b,
        }
    }

    /// body A 局部系锚点。
    #[inline]
    #[must_use]
    pub const fn anchor_a(&self) -> Vec3 {
        match *self {
            Self::Point { anchor_a, .. }
            | Self::Distance { anchor_a, .. }
            | Self::Fixed { anchor_a, .. } => anchor_a,
        }
    }

    /// body B 局部系锚点。
    #[inline]
    #[must_use]
    pub const fn anchor_b(&self) -> Vec3 {
        match *self {
            Self::Point { anchor_b, .. }
            | Self::Distance { anchor_b, .. }
            | Self::Fixed { anchor_b, .. } => anchor_b,
        }
    }

    /// 柔度原值（未净化；行生成时经 [`sanitize_compliance`] 归一到 `>= 0` 有限值）。
    #[inline]
    #[must_use]
    pub const fn compliance(&self) -> f32 {
        match *self {
            Self::Point { compliance, .. }
            | Self::Distance { compliance, .. }
            | Self::Fixed { compliance, .. } => compliance,
        }
    }

    /// 静止长度（仅 [`JointKind::Distance`] 有效，其余返回 `None`）。
    #[inline]
    #[must_use]
    pub const fn rest_length(&self) -> Option<f32> {
        match *self {
            Self::Distance { rest_length, .. } => Some(rest_length),
            _ => None,
        }
    }
}

/// 两个 body 的位姿快照（关节行构建所需的全部 body 状态）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyFrames {
    /// body A 世界位置。
    pub position_a: Vec3,
    /// body A 世界旋转。
    pub rotation_a: Quat,
    /// body B 世界位置。
    pub position_b: Vec3,
    /// body B 世界旋转。
    pub rotation_b: Quat,
}

impl BodyFrames {
    /// 构造位姿快照。
    #[inline]
    #[must_use]
    pub const fn new(
        position_a: Vec3,
        rotation_a: Quat,
        position_b: Vec3,
        rotation_b: Quat,
    ) -> Self {
        Self {
            position_a,
            rotation_a,
            position_b,
            rotation_b,
        }
    }

    /// 位姿是否都有限（位置三分量 + 四元数四分量）。
    #[inline]
    #[must_use]
    pub fn is_finite(&self) -> bool {
        is_finite_vec3(self.position_a)
            && is_finite_vec3(self.position_b)
            && is_finite_quat(self.rotation_a)
            && is_finite_quat(self.rotation_b)
    }
}

/// 四元数分量是否都有限。
#[inline]
fn is_finite_quat(q: Quat) -> bool {
    q.x.is_finite() && q.y.is_finite() && q.z.is_finite() && q.w.is_finite()
}

/// 关节行的统一包装。
///
/// 行顺序是契约：[`JointKind::Fixed`] 的 `rows()` 前 3 条是点行、后 3 条是角行，
/// 与 `GVPE-DOC-18` §18.1 的 `{ anchor_rows, angular_rows }` 字段顺序一致。
// `large_enum_variant`：关节行在帧内每帧重建（`08_memory_design.md` §7.1 的热路径），
// 盒装变体会在每关节每帧引入一次堆分配并丢掉 `Copy`；行内联存储的代价仅是
// `Fixed` 变体比 `Point` 大 252 字节（`ConstraintRow` = 84 字节 × 3），换不来
// 分配器压力上的任何收益——故按项豁免，而不是改数据结构。
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum JointRow {
    /// 球窝关节：3 条点行。
    Point {
        /// 世界轴 X/Y/Z 上的点约束行。
        anchor_rows: [ConstraintRow; 3],
    },
    /// 距离关节：1 条距离行。
    Distance {
        /// 沿锚点连线的行。
        row: ConstraintRow,
        /// 该行对应的静止长度（已净化）。
        rest_length: f32,
    },
    /// 固定关节：3 条点行 + 3 条世界轴角行。
    Fixed {
        /// `[点行 X, 点行 Y, 点行 Z, 角行 X, 角行 Y, 角行 Z]`。
        rows: [ConstraintRow; 6],
    },
}

impl JointRow {
    /// 关节类型。
    #[inline]
    #[must_use]
    pub const fn kind(&self) -> JointKind {
        match self {
            Self::Point { .. } => JointKind::Point,
            Self::Distance { .. } => JointKind::Distance,
            Self::Fixed { .. } => JointKind::Fixed,
        }
    }

    /// 全部行（点行在前，角行在后）。
    #[inline]
    #[must_use]
    pub fn rows(&self) -> &[ConstraintRow] {
        match self {
            Self::Point { anchor_rows } => anchor_rows,
            Self::Distance { row, .. } => core::slice::from_ref(row),
            Self::Fixed { rows } => rows,
        }
    }

    /// 全部行可变引用。
    #[inline]
    pub fn rows_mut(&mut self) -> &mut [ConstraintRow] {
        match self {
            Self::Point { anchor_rows } => anchor_rows,
            Self::Distance { row, .. } => core::slice::from_mut(row),
            Self::Fixed { rows } => rows,
        }
    }

    /// 点行（`Fixed` 取前 3 条；`Distance` 无点行，返回空切片）。
    #[inline]
    #[must_use]
    pub fn anchor_rows(&self) -> &[ConstraintRow] {
        match self {
            Self::Point { anchor_rows } => anchor_rows,
            Self::Distance { .. } => &[],
            Self::Fixed { rows } => &rows[..3],
        }
    }

    /// 角行（仅 `Fixed`；其余返回空切片）。
    #[inline]
    #[must_use]
    pub fn angular_rows(&self) -> &[ConstraintRow] {
        match self {
            Self::Fixed { rows } => &rows[3..],
            _ => &[],
        }
    }

    /// 行数（`Point = 3` / `Distance = 1` / `Fixed = 6`）。
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.rows().len()
    }

    /// 行是否为空（本 crate 产出的关节恒非空，恒返回 `false`）。
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows().is_empty()
    }

    /// 清零所有行的 `lambda`。
    pub fn clear_impulses(&mut self) {
        for row in self.rows_mut() {
            row.clear_impulse();
        }
    }
}

/// 把关节行追加到扁平行缓冲（`GVPE-DOC-18` §18.4 的 `island_constraint_rows` 拼接侧）。
///
/// `out` **不清空**：接触行与关节行可以在同一缓冲里按任意顺序拼接，
/// 求解器只迭代扁平行、不区分来源。
pub fn flatten_joint_rows(joints: &[JointRow], out: &mut Vec<ConstraintRow>) -> u32 {
    let mut added = 0;
    for joint in joints {
        for row in joint.rows() {
            out.push(*row);
            added += 1;
        }
    }
    added
}

/// 把关节规格追加到扁平行缓冲（等价"逐个 [`build_joint_row`] 后
/// [`flatten_joint_rows`]"，但不产生中间 `Vec`）。
///
/// 返回实际追加的行数（退化关节贡献 `0`）。
pub fn flatten_joint_specs(
    specs: &[JointSpec],
    frames: &[BodyFrames],
    cfg: &JointConfig,
    out: &mut Vec<ConstraintRow>,
) -> BuildStats {
    let mut stats = BuildStats::default();
    for (spec, frame) in specs.iter().zip(frames.iter()) {
        stats.joints_seen += 1;
        match build_joint_row(spec, frame, cfg) {
            Some(row) => {
                for r in row.rows() {
                    out.push(*r);
                }
                stats.joints_built += 1;
            }
            None => stats.joints_skipped += 1,
        }
    }
    stats
}

/// 关节规格的全序比较（确定性排序键）。
///
/// 比较顺序：`(body_a, body_b, kind, anchor_a, anchor_b, rest_length, compliance)`。
/// 浮点比较对 `NaN` 退化为 `Equal`（含 `NaN` 的规格在构建期被丢弃，不影响行序）。
pub fn compare_joint_specs(a: &JointSpec, b: &JointSpec) -> Ordering {
    cmp_handle(a.body_a(), b.body_a())
        .then_with(|| cmp_handle(a.body_b(), b.body_b()))
        .then_with(|| a.kind().cmp(&b.kind()))
        .then_with(|| cmp_vec3(a.anchor_a(), b.anchor_a()))
        .then_with(|| cmp_vec3(a.anchor_b(), b.anchor_b()))
        .then_with(|| cmp_f32(a.rest_length(), b.rest_length()))
        .then_with(|| cmp_f32(Some(a.compliance()), Some(b.compliance())))
}

/// `BodyHandle` 全序比较（`BodyHandle` 未实现 `Ord`）。
#[inline]
fn cmp_handle(a: BodyHandle, b: BodyHandle) -> Ordering {
    a.index
        .cmp(&b.index)
        .then_with(|| a.generation.cmp(&b.generation))
}

/// `Vec3` 逐分量全序比较。
#[inline]
fn cmp_vec3(a: Vec3, b: Vec3) -> Ordering {
    cmp_f32(Some(a.x), Some(b.x))
        .then_with(|| cmp_f32(Some(a.y), Some(b.y)))
        .then_with(|| cmp_f32(Some(a.z), Some(b.z)))
}

/// 浮点全序比较（`NaN` 视为与一切相等）。
#[inline]
fn cmp_f32(a: Option<f32>, b: Option<f32>) -> Ordering {
    match (a, b) {
        (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
        (Some(_), None) => Ordering::Greater,
        (None, Some(_)) => Ordering::Less,
        (None, None) => Ordering::Equal,
    }
}

/// 点行构造的共享上下文（把 8 个参数收进一个 `Copy` 结构，避免逐行传参）。
#[derive(Clone, Copy, Debug)]
struct PointCtx {
    /// body A 句柄。
    body_a: BodyHandle,
    /// body B 句柄。
    body_b: BodyHandle,
    /// body A 中心到 A 侧锚点的力臂（世界系）。
    r_a: Vec3,
    /// body B 中心到 B 侧锚点的力臂（世界系）。
    r_b: Vec3,
    /// 净化后的柔度。
    compliance: f32,
    /// 构建配置（按值传入：`JointConfig` 仅 8 字节且是 `Copy`）。
    cfg: JointConfig,
}

/// 关节行构建主入口。
///
/// 返回 `None` 的条件（**不 panic**，与 `contact` 模块同一口径）：
/// - `body_a == body_b`（自指关节）；
/// - 位姿快照或锚点含非有限分量；
/// - 距离关节的两锚点世界位置重合（方向未定义）。
///
/// # 例子
///
/// ```
/// use gvpe_constraint::{BodyFrames, JointConfig, JointKind, JointSpec};
/// use gvpe_core::BodyHandle;
/// use gvpe_math::{Quat, Vec3};
///
/// let spec = JointSpec::Point {
///     body_a: BodyHandle::new(0, 0),
///     body_b: BodyHandle::new(1, 0),
///     anchor_a: Vec3::new(0.0, 0.0, 1.0),
///     anchor_b: Vec3::ZERO,
///     compliance: 0.0,
/// };
/// // B 的中心比 A 沿 +X 偏移 1.0，锚点因此相差 1.0 → 存在位置误差
/// let frames = BodyFrames::new(
///     Vec3::ZERO,
///     Quat::IDENTITY,
///     Vec3::new(1.0, 0.0, 0.0),
///     Quat::IDENTITY,
/// );
/// let row = gvpe_constraint::build_joint_row(&spec, &frames, &JointConfig::default())
///     .expect("非退化点关节应产出行");
/// assert_eq!(row.kind(), JointKind::Point);
/// assert_eq!(row.len(), 3);
/// ```
#[must_use]
pub fn build_joint_row(
    spec: &JointSpec,
    frames: &BodyFrames,
    cfg: &JointConfig,
) -> Option<JointRow> {
    if spec.body_a() == spec.body_b() || !frames.is_finite() {
        return None;
    }
    if !is_finite_vec3(spec.anchor_a()) || !is_finite_vec3(spec.anchor_b()) {
        return None;
    }

    // 局部锚点 → 世界锚点（`Quat::rotate_vec3` 为纯旋转，不含平移）。
    let world_a = frames.rotation_a.rotate_vec3(spec.anchor_a()) + frames.position_a;
    let world_b = frames.rotation_b.rotate_vec3(spec.anchor_b()) + frames.position_b;
    if !is_finite_vec3(world_a) || !is_finite_vec3(world_b) {
        return None;
    }
    let r_a = world_a - frames.position_a;
    let r_b = world_b - frames.position_b;
    if !is_finite_vec3(r_a) || !is_finite_vec3(r_b) {
        return None;
    }

    let body_a = spec.body_a();
    let body_b = spec.body_b();
    let compliance = sanitize_compliance(spec.compliance());
    let ctx = PointCtx {
        body_a,
        body_b,
        r_a,
        r_b,
        compliance,
        cfg: *cfg,
    };

    match *spec {
        JointSpec::Point { .. } => Some(JointRow::Point {
            anchor_rows: build_point_rows(&ctx, world_a, world_b),
        }),
        JointSpec::Fixed { .. } => {
            let rows: [ConstraintRow; 6] = core::array::from_fn(|i| {
                if i < 3 {
                    point_row(
                        &ctx,
                        WORLD_AXES[i],
                        point_error(world_a, world_b, WORLD_AXES[i]),
                    )
                } else {
                    angular_row(body_a, body_b, WORLD_AXES[i - 3], compliance)
                }
            });
            Some(JointRow::Fixed { rows })
        }
        JointSpec::Distance { rest_length, .. } => {
            let rest = if rest_length.is_finite() && rest_length > 0.0 {
                rest_length
            } else {
                0.0
            };
            let delta = world_b - world_a;
            let len_sq = delta.length_squared();
            if !len_sq.is_finite() || len_sq <= MIN_ANCHOR_DIST_SQ {
                return None;
            }
            let len = len_sq.sqrt();
            let dir = delta * (1.0 / len);
            if !is_finite_vec3(dir) {
                return None;
            }
            let error = len - rest;
            // 双边：约束值 `C = len - rest`，目标速率 `Ċ = -bias_beta·C/dt`。
            let bias = baumgarte_bias(cfg.bias_beta, error, cfg.dt);
            let mut row = ConstraintRow::contact_normal(body_a, body_b, dir, r_a, r_b, bias);
            row.lower = f32::NEG_INFINITY;
            row.upper = f32::INFINITY;
            row.compliance = compliance;
            Some(JointRow::Distance {
                row,
                rest_length: rest,
            })
        }
    }
}

/// 3 条世界轴点行（球窝关节）。
fn build_point_rows(ctx: &PointCtx, world_a: Vec3, world_b: Vec3) -> [ConstraintRow; 3] {
    core::array::from_fn(|i| {
        point_row(
            ctx,
            WORLD_AXES[i],
            point_error(world_a, world_b, WORLD_AXES[i]),
        )
    })
}

/// 点约束的位置误差 `C = (world_b - world_a) · axis`。
///
/// 双边约束：`error` 直接作为约束值传入 `baumgarte_bias`，得
/// `bias = +bias_beta·C/dt`（目标速率 `Ċ = -bias_beta·C/dt`，朝 0 收敛）。
#[inline]
fn point_error(world_a: Vec3, world_b: Vec3, axis: Vec3) -> f32 {
    (world_b - world_a).dot(axis)
}

/// 单条点行：世界轴 `axis` 上的双边点约束。
///
/// 复用 [`ConstraintRow::contact_normal`] 构造雅可比（保证与接触行同一布局），
/// 再把单边边界改写为双边 `[-inf, +inf]`。
fn point_row(ctx: &PointCtx, axis: Vec3, error: f32) -> ConstraintRow {
    let bias = baumgarte_bias(ctx.cfg.bias_beta, error, ctx.cfg.dt);
    let mut row =
        ConstraintRow::contact_normal(ctx.body_a, ctx.body_b, axis, ctx.r_a, ctx.r_b, bias);
    row.lower = f32::NEG_INFINITY;
    row.upper = f32::INFINITY;
    row.compliance = ctx.compliance;
    row
}

/// 单条角行：绕世界轴 `axis` 锁相对角速度（`bias = 0`，不修正角位置误差）。
///
/// 雅可比布局 `[J_a_lin(3), J_a_ang(3), J_b_lin(3), J_b_ang(3)]`：
/// 线性块全零，角块为 `-axis` / `+axis`，故 `J·v = axis · (ω_b - ω_a)`。
fn angular_row(
    body_a: BodyHandle,
    body_b: BodyHandle,
    axis: Vec3,
    compliance: f32,
) -> ConstraintRow {
    ConstraintRow {
        body_a,
        body_b,
        jacobian: [
            0.0, 0.0, 0.0, -axis.x, -axis.y, -axis.z, 0.0, 0.0, 0.0, axis.x, axis.y, axis.z,
        ],
        bias: 0.0,
        compliance,
        lambda: 0.0,
        lower: f32::NEG_INFINITY,
        upper: f32::INFINITY,
    }
}
