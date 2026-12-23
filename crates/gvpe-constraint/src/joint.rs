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
//! | [`JointKind::Hinge`] | 5 | 3 点行 + 2 角行 | 锚点重合 + 相对角速度锁死「垂直于铰链轴」的两个分量 |
//!
//! **铰链的实现要点**（`GVPE-DOC-18` §7.1 / §18.2 的「垂直轴约束」）：
//! 铰链角行的雅可比是 `-axis / +axis`（[`angular_row`]），`axis` 是**任意**
//! 方向向量、不是只认世界基轴 ⇒ 铰链**不需要改求解器**，只需给两条角行各挑
//! 一个与铰链轴垂直的单位向量（[`perpendicular_basis`]，确定性构造）。
//!
//! **未实现**（`Slider` / 限位行 / 破坏性 / 柔度求解路径）见
//! `lib.rs` 的 `KNOWN_GAPS` #3。
//!
//! ## 关节行的冲量边界
//!
//! 关节是**双边**约束（既可拉也可推），故行边界取 `[∓inf, +inf]`：
//! [`ConstraintRow::contact_normal`] 默认产出的是**单边**接触行
//! （`lower = 0`, `upper = +inf`，"只推不拉"），本模块逐行改写为双边。
//! 限位行（`Slider`）会复用 `lower` / `upper` 钳制机制，本轮不产出。
//!
//! ## 固定关节与铰链的角行口径（已知的建模简化）
//!
//! 固定关节的 3 条角行按**世界轴**构造（`J_a_lin = 0`, `J_a_ang = -e`, `J_b_ang = +e`），
//! `bias = 0`：即锁的是"两 body 的世界朝向差"，且**只锁角速度**——
//! 角位置误差不做 Baumgarte 修正。后果与建议见 `lib.rs` 的 `KNOWN_GAPS` #3.2。
//!
//! 铰链的 2 条角行同理：`bias = 0`，只锁角速度、不修正角位置误差。
//! 铰链轴放在 **body A 局部系**（随 body A 旋转，标准关节语义）；两条角行的
//! 轴向量由 `perpendicular_basis(world_axis)` 给出 —— **约束子空间只取决于
//! 「垂直于铰链轴的那个平面」**，与基向量本身的选择无关（同一个 2 维子空间有
//! 无数组基），故这个确定性构造不改变物理语义。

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

/// 铰链轴的最小长度平方（退化门槛）。
///
/// 低于该值时铰链轴的方向不确定（归一化病态），关节被判退化并返回 `None`。
const MIN_AXIS_LEN_SQ: f32 = 1e-12;

/// 关节类型。
///
/// **变体顺序是契约**：`JointKind` 参与关节规格的全序比较
/// （[`compare_joint_specs`]），而全序决定关节行的行序 —— 行序变了，
/// warm-start 的冲量回填就会落到别的关节上。新增变体**必须追加在末尾**,
/// 否则既有变体之间的相对顺序会变,已入库的黄金常量会失效。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JointKind {
    /// 球窝（点）关节：3 条点行把两个锚点钉在同一世界位置。
    Point,
    /// 距离关节：1 条沿连线的距离行。
    Distance,
    /// 固定关节：3 条点行 + 3 条世界轴角行。
    Fixed,
    /// 铰链关节：3 条点行 + **2 条**角行（绕铰链轴的正交方向）。
    ///
    /// 相对固定关节**少一条角行** —— 固定关节锁死 3 个角自由度,铰链只锁
    /// 2 个,留下「绕铰链轴自转」这一个自由度。
    ///
    /// **实现说明**：角行的雅可比是 `-axis / +axis`（[`angular_row`]),
    /// `axis` 是**任意**方向向量,不是只认世界轴 —— 所以铰链不需要改求解器,
    /// 只需给两条角行各挑一个与铰链轴垂直的单位向量。
    Hinge,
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
    /// 铰链关节。
    ///
    /// **语义**：两个锚点被钉在同一世界位置（3 条点行）,而相对朝向只被锁死
    /// 「绕铰链轴垂直的两个方向」上的分量（2 条角行）—— 留出绕铰链轴自转
    /// 这一个自由度。固定关节锁 3 个角自由度,铰链锁 2 个,差的就是这一条。
    Hinge {
        /// body A 句柄。
        body_a: BodyHandle,
        /// body B 句柄。
        body_b: BodyHandle,
        /// body A 局部系锚点（铰链的枢轴点）。
        anchor_a: Vec3,
        /// body B 局部系锚点（铰链的枢轴点）。
        anchor_b: Vec3,
        /// **body A 局部系**下的铰链轴方向（不要求单位长度,构建时归一化）。
        ///
        /// 放在 body A 的局部系 ⇒ 轴随 body A 的旋转一起转（标准关节语义）。
        /// 退化情形：零向量或含非有限分量 ⇒ 关节被判退化,`build_joint_row`
        /// 返回 `None`（**不 panic**）。
        axis: Vec3,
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
            Self::Hinge { .. } => JointKind::Hinge,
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
            }
            | Self::Hinge {
                body_a,
                body_b: _,
                anchor_a: _,
                anchor_b: _,
                axis: _,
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
            | Self::Fixed { body_b, .. }
            | Self::Hinge { body_b, .. } => body_b,
        }
    }

    /// body A 局部系锚点。
    #[inline]
    #[must_use]
    pub const fn anchor_a(&self) -> Vec3 {
        match *self {
            Self::Point { anchor_a, .. }
            | Self::Distance { anchor_a, .. }
            | Self::Fixed { anchor_a, .. }
            | Self::Hinge { anchor_a, .. } => anchor_a,
        }
    }

    /// body B 局部系锚点。
    #[inline]
    #[must_use]
    pub const fn anchor_b(&self) -> Vec3 {
        match *self {
            Self::Point { anchor_b, .. }
            | Self::Distance { anchor_b, .. }
            | Self::Fixed { anchor_b, .. }
            | Self::Hinge { anchor_b, .. } => anchor_b,
        }
    }

    /// 柔度原值（未净化；行生成时经 [`sanitize_compliance`] 归一到 `>= 0` 有限值）。
    #[inline]
    #[must_use]
    pub const fn compliance(&self) -> f32 {
        match *self {
            Self::Point { compliance, .. }
            | Self::Distance { compliance, .. }
            | Self::Fixed { compliance, .. }
            | Self::Hinge { compliance, .. } => compliance,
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

    /// 铰链轴（**body A 局部系**；仅 [`JointKind::Hinge`] 有效，其余返回 `None`）。
    ///
    /// 与 [`rest_length`](Self::rest_length) 同理：非铰链规格归一为 `None`,
    /// 使「同一个非铰链规格」在排序键里**只派生出一个键**
    /// （见 [`compare_joint_specs`] 与 [`crate::warm_start::JointKey::of`]）。
    #[inline]
    #[must_use]
    pub const fn axis(&self) -> Option<Vec3> {
        match *self {
            Self::Hinge { axis, .. } => Some(axis),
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
    /// 铰链关节：3 条点行 + 2 条角行。
    ///
    /// 枚举体的大小由**最大变体**决定 —— `Fixed` 的 6 行仍是最大值,
    /// `Hinge` 的 5 行不会让 `JointRow` 变大（`ConstraintRow` = 84 字节）。
    Hinge {
        /// `[点行 X, 点行 Y, 点行 Z, 角行 u, 角行 v]`。
        ///
        /// `u` / `v` 是铰链轴的正交单位向量对（确定性构造,见
        /// [`build_joint_row`] 的说明）—— 绕这两个方向的相对角速度被锁死,
        /// 绕铰链轴的相对角速度自由。
        rows: [ConstraintRow; 5],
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
            Self::Hinge { .. } => JointKind::Hinge,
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
            Self::Hinge { rows } => rows,
        }
    }

    /// 全部行可变引用。
    #[inline]
    pub fn rows_mut(&mut self) -> &mut [ConstraintRow] {
        match self {
            Self::Point { anchor_rows } => anchor_rows,
            Self::Distance { row, .. } => core::slice::from_mut(row),
            Self::Fixed { rows } => rows,
            Self::Hinge { rows } => rows,
        }
    }

    /// 点行（`Fixed` / `Hinge` 取前 3 条；`Distance` 无点行，返回空切片）。
    #[inline]
    #[must_use]
    pub fn anchor_rows(&self) -> &[ConstraintRow] {
        match self {
            Self::Point { anchor_rows } => anchor_rows,
            Self::Distance { .. } => &[],
            Self::Fixed { rows } => &rows[..3],
            Self::Hinge { rows } => &rows[..3],
        }
    }

    /// 角行（仅 `Fixed` / `Hinge`；其余返回空切片）。
    #[inline]
    #[must_use]
    pub fn angular_rows(&self) -> &[ConstraintRow] {
        match self {
            Self::Fixed { rows } => &rows[3..],
            Self::Hinge { rows } => &rows[3..],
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
/// 比较顺序：`(body_a, body_b, kind, anchor_a, anchor_b, rest_length, compliance, axis)`。
///
/// **`axis` 排在最后**是刻意的：它只对 [`JointKind::Hinge`] 有值,其余规格一律
/// `None` ⇒ 既有变体之间的相对顺序**逐位不变**（已入库的黄金常量不受影响）。
/// 但它**必须**参与比较 —— 同一对 body 上两个铰链轴不同的关节是**两个不同的
/// 物理约束**,若不比较轴,它们会被判成「完全相同」而互相顶掉。
///
/// 浮点比较对 `NaN` 退化为 `Equal`（含 `NaN` 的规格在构建期被丢弃，不影响行序）。
pub fn compare_joint_specs(a: &JointSpec, b: &JointSpec) -> Ordering {
    cmp_handle(a.body_a(), b.body_a())
        .then_with(|| cmp_handle(a.body_b(), b.body_b()))
        .then_with(|| a.kind().cmp(&b.kind()))
        .then_with(|| cmp_vec3(a.anchor_a(), b.anchor_a()))
        .then_with(|| cmp_vec3(a.anchor_b(), b.anchor_b()))
        .then_with(|| cmp_f32(a.rest_length(), b.rest_length()))
        .then_with(|| cmp_f32(Some(a.compliance()), Some(b.compliance())))
        .then_with(|| cmp_axis(a.axis(), b.axis()))
}

/// 铰链轴的全序比较（`None` < `Some`;`Some` 逐分量比较）。
#[inline]
fn cmp_axis(a: Option<Vec3>, b: Option<Vec3>) -> Ordering {
    match (a, b) {
        (Some(x), Some(y)) => cmp_vec3(x, y),
        (Some(_), None) => Ordering::Greater,
        (None, Some(_)) => Ordering::Less,
        (None, None) => Ordering::Equal,
    }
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
        JointSpec::Hinge { axis, .. } => {
            // 局部铰链轴 → 世界铰链轴（随 body A 旋转）→ 归一化。
            let world_axis_raw = frames.rotation_a.rotate_vec3(axis);
            if !is_finite_vec3(world_axis_raw) {
                return None;
            }
            let axis_len_sq = world_axis_raw.length_squared();
            if !axis_len_sq.is_finite() || axis_len_sq <= MIN_AXIS_LEN_SQ {
                return None;
            }
            let world_axis = world_axis_raw * (1.0 / axis_len_sq.sqrt());
            let (u, v) = perpendicular_basis(world_axis)?;
            // 行序：[点行 X, 点行 Y, 点行 Z, 角行 u, 角行 v]。
            //
            // **为什么只锁 2 条角行**：固定关节锁 3 条（相对朝向完全固定），
            // 铰链锁 2 条 —— 剩下的「绕铰链轴」那一个角自由度就是摆动的来源。
            let rows: [ConstraintRow; 5] = core::array::from_fn(|i| {
                if i < 3 {
                    point_row(
                        &ctx,
                        WORLD_AXES[i],
                        point_error(world_a, world_b, WORLD_AXES[i]),
                    )
                } else {
                    angular_row(body_a, body_b, if i == 3 { u } else { v }, compliance)
                }
            });
            Some(JointRow::Hinge { rows })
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
///
/// **`axis` 是任意方向向量**，不是只认世界基轴 —— 铰链关节正是靠这一点
/// 用「与铰链轴垂直的两个方向」当角行轴，而无需改动求解器。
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

/// 铰链轴的正交补基：两个单位向量 `(u, v)`，都与 `axis` 垂直且彼此正交。
///
/// **确定性是硬要求** —— 同一根铰链轴必须永远得到**同一对**基向量，否则
/// 关节行序与 warm-start 键会在帧间漂移。构造法（无随机、无依赖库的迭代序）：
///
/// 1. 取与 `axis` 点积**绝对值最小**的世界轴 `seed`（并列时取索引小者）；
/// 2. `u = normalize(cross(axis, seed))`；
/// 3. `v = cross(axis, u)`。
///
/// **为什么不会退化**：`axis` 是单位向量，三个世界轴与它的点积绝对值中
/// **最大**的那个至少是 `1/√3` ⇒ 被选中的 `seed` 与 `axis` 的夹角
/// ≥ `arccos(1/√3) ≈ 54.7°` ⇒ `|cross| ≥ √(2/3) ≈ 0.816`，远离零。
/// 仍保留长度门槛作为兜底。
fn perpendicular_basis(axis: Vec3) -> Option<(Vec3, Vec3)> {
    let mut seed = WORLD_AXES[0];
    let mut best = axis.dot(WORLD_AXES[0]).abs();
    for w in WORLD_AXES.iter().skip(1) {
        let d = axis.dot(*w).abs();
        // 严格小于 ⇒ 并列时保留索引更小的世界轴（确定性）。
        if d < best {
            best = d;
            seed = *w;
        }
    }
    let u_raw = axis.cross(seed);
    let u_len_sq = u_raw.length_squared();
    if !u_len_sq.is_finite() || u_len_sq <= MIN_AXIS_LEN_SQ {
        return None;
    }
    let u = u_raw * (1.0 / u_len_sq.sqrt());
    let v = axis.cross(u);
    if !is_finite_vec3(u) || !is_finite_vec3(v) {
        return None;
    }
    Some((u, v))
}
