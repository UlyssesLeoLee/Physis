//! 帧级批量构建：流形 / 关节规格的规范化排序 + 扁平行产出。
//!
//! ## 确定性契约（DEC-006，顺序不变性）
//!
//! 求解器按行存储顺序做 Gauss-Seidel 扫描，**行序即语义**：同样一组接触，
//! 输入顺序不同 → 行序不同 → 收敛轨迹不同 → 逐位输出不可复现。
//! 本模块用两步消除顺序依赖：
//!
//! 1. [`canonicalize_manifolds`] / [`canonicalize_joint_specs`] 按**全序**排序并
//!    去掉内容完全相同的重复项。比较键覆盖 body 对 + 几何量（法向 / 深度 /
//!    锚点 / 静止长度），内容相同即视为同一项，故排序结果与输入排列无关；
//!    - 排序用 `slice::sort_by`（非稳定排序）：因为比较键是**内容的全序**，
//!      相等键的元素内容相同、互换不改变输出，故非稳定排序不影响确定性；
//! 2. [`build_frame_rows`] 按"接触行 → 关节行"固定顺序拼接
//!    （`GVPE-DOC-18` §18.4 的 `island_constraint_rows` 同一顺序）。
//!
//! **不变量**：对同一组流形 / 关节，任意输入排列 + 调用
//! [`canonicalize_manifolds`](canonicalize_manifolds) 之后，
//! [`build_frame_rows`] 产出的行序列逐位相同。
//!
//! ## 分配纪律
//!
//! 所有批量入口是 `*_into(out)` 形态：复用调用方持有的缓冲，
//! 容量足够时**不分配**（per `08_memory_design.md` §7.1 的每帧零分配要求）。
//! 未复用缓冲的零分配缺口见 `lib.rs` 的 `KNOWN_GAPS` #5。

use core::cmp::Ordering;

use gvpe_collision::ContactManifold;
use gvpe_math::Vec3;
use gvpe_solver::{BodySlab, ConstraintRow};

use crate::config::{BuildReport, ContactConfig, JointConfig};
use crate::contact::{ContactAnchors, ContactConstraint};
use crate::joint::{build_joint_row, BodyFrames, JointSpec};
use crate::warm_start::{apply_joint_warm_start, JointKey, JointWarmStartCache, WarmStartCache};

/// 浮点全序比较（`NaN` 视为与一切相等，保证比较器是全序预序、可安全排序）。
#[inline]
fn cmp_f32(a: f32, b: f32) -> Ordering {
    a.partial_cmp(&b).unwrap_or(Ordering::Equal)
}

/// `Vec3` 逐分量全序比较。
#[inline]
fn cmp_vec3(a: Vec3, b: Vec3) -> Ordering {
    cmp_f32(a.x, b.x)
        .then_with(|| cmp_f32(a.y, b.y))
        .then_with(|| cmp_f32(a.z, b.z))
}

/// `BodyHandle` 全序比较（`BodyHandle` 未实现 `Ord`）。
#[inline]
fn cmp_handle(a: gvpe_core::BodyHandle, b: gvpe_core::BodyHandle) -> Ordering {
    a.index
        .cmp(&b.index)
        .then_with(|| a.generation.cmp(&b.generation))
}

/// 接触流形的全序比较。
///
/// 比较顺序：`(body_a, body_b, 点数, 逐点 (position, normal, penetration))`。
/// 内容完全相同的两个流形比较结果为 [`Ordering::Equal`]，这正是
/// [`canonicalize_manifolds`] 去重的判据。
pub fn compare_manifolds(a: &ContactManifold, b: &ContactManifold) -> Ordering {
    cmp_handle(a.body_a, b.body_a)
        .then_with(|| cmp_handle(a.body_b, b.body_b))
        .then_with(|| a.points.len().cmp(&b.points.len()))
        .then_with(|| {
            a.points
                .iter()
                .zip(b.points.iter())
                .map(|(pa, pb)| {
                    cmp_vec3(pa.position, pb.position)
                        .then_with(|| cmp_vec3(pa.normal, pb.normal))
                        .then_with(|| cmp_f32(pa.penetration, pb.penetration))
                })
                .find(|ord| *ord != Ordering::Equal)
                .unwrap_or(Ordering::Equal)
        })
}

/// 规范化流形序列：按 [`compare_manifolds`] 排序 + 去掉完全相同的重复项。
///
/// 返回被去重掉的流形数。**会就地重排**（这是消除顺序依赖的必要步骤）。
pub fn canonicalize_manifolds(manifolds: &mut Vec<ContactManifold>) -> u32 {
    manifolds.sort_by(compare_manifolds);
    let before = manifolds.len();
    manifolds.dedup_by(|a, b| compare_manifolds(a, b) == Ordering::Equal);
    (before - manifolds.len()) as u32
}

/// 规范化关节规格序列：按 [`crate::compare_joint_specs`] 排序 + 去掉重复项。
///
/// 返回被去重掉的规格数。**会就地重排**。
pub fn canonicalize_joint_specs(specs: &mut Vec<JointSpec>) -> u32 {
    specs.sort_by(crate::compare_joint_specs);
    let before = specs.len();
    specs.dedup_by(|a, b| crate::compare_joint_specs(a, b) == Ordering::Equal);
    (before - specs.len()) as u32
}

/// 批量构建接触行并追加到 `out`。
///
/// body 世界位置从 [`BodySlab`] 查询；查不到的流形被丢弃并计入
/// `manifolds_skipped`（**不 panic**）。`out` 不清空。
pub fn build_contact_rows_into(
    manifolds: &[ContactManifold],
    bodies: &BodySlab,
    cfg: &ContactConfig,
    warm: Option<&WarmStartCache>,
    out: &mut Vec<ConstraintRow>,
) -> BuildReport {
    let mut report = BuildReport::default();
    for manifold in manifolds {
        let (Some(body_a), Some(body_b)) =
            (bodies.get(manifold.body_a), bodies.get(manifold.body_b))
        else {
            report.stats.manifolds_seen += 1;
            report.stats.manifolds_skipped += 1;
            continue;
        };
        let anchors = ContactAnchors::new(body_a.position, body_b.position);
        let constraint = ContactConstraint::build_with_warm_start(manifold, anchors, cfg, warm);
        report.stats.merge(constraint.stats());
        report.normal_rows += constraint.point_count() as u32;
        report.rows += constraint.rows().len() as u32;
        out.extend_from_slice(constraint.rows());
    }
    report
}

/// 批量构建关节行并追加到 `out`（**冷启动**，不查任何 warm-start 缓存）。
///
/// body 位姿从 [`BodySlab`] 查询；缺 body / 退化的关节被丢弃并计入
/// `joints_skipped`。`out` 不清空。
///
/// 报告中 `normal_rows` 恒为 `0`（关节行没有"法向行"概念），
/// 行数全部计入 `rows`。
///
/// 等价于 [`build_joint_rows_into_with_warm`] 传 `None`。本函数签名**不**接受缓存：
/// 它是 `lib.rs` 的 `KNOWN_GAPS` #10 描述的生产路径（`gvpe-runtime` 调用的就是它），
/// 加参数会破坏既有调用方，故 warm-start 另开一个入口。
pub fn build_joint_rows_into(
    specs: &[JointSpec],
    bodies: &BodySlab,
    cfg: &JointConfig,
    out: &mut Vec<ConstraintRow>,
) -> BuildReport {
    build_joint_rows_into_with_warm(specs, bodies, cfg, None, out)
}

/// 批量构建关节行并追加到 `out`，带关节 warm-start 回填。
///
/// 与 [`build_joint_rows_into`] 的唯一差别：`warm` 命中时按
/// [`apply_joint_warm_start`] 把上一帧的逐行冲量写进行初值；未命中（空缓存 /
/// 键不在缓存 / 缓存行数与本关节行数不符）时该关节**冷启动**（`lambda = 0`）。
/// body 位姿 / 退化丢弃 / 计数口径 / `out` 不清空，全部与冷启动路径一致。
///
/// # 尚未接入运行时求解路径
///
/// `gvpe-runtime` 目前调用的是冷启动的 [`build_joint_rows_into`]，**本函数还没有
/// 生产消费者**；关节行在生产里仍然每个子步从零开始构建。本函数与
/// [`crate::JointWarmStartCache`] 是"先把能力落地、把接线留给后续 PR"的产物，
/// 详见 `lib.rs` 的 `KNOWN_GAPS` #10。
///
/// # 键的同一性前提
///
/// 键由 [`JointKey::of`] 从规格全内容派生。**调用方应先做
/// [`canonicalize_joint_specs`]**：未经规范化的输入里若含两个内容完全相同的规格，
/// 两者共用一个键、互相覆盖冲量（[`JointKey`] 文档"失败模式"第 1 条）。
pub fn build_joint_rows_into_with_warm(
    specs: &[JointSpec],
    bodies: &BodySlab,
    cfg: &JointConfig,
    warm: Option<&JointWarmStartCache>,
    out: &mut Vec<ConstraintRow>,
) -> BuildReport {
    let mut report = BuildReport::default();
    for spec in specs {
        report.stats.joints_seen += 1;
        let (Some(body_a), Some(body_b)) = (bodies.get(spec.body_a()), bodies.get(spec.body_b()))
        else {
            report.stats.joints_skipped += 1;
            continue;
        };
        let frames = BodyFrames::new(
            body_a.position,
            body_a.rotation,
            body_b.position,
            body_b.rotation,
        );
        match build_joint_row(spec, &frames, cfg) {
            Some(mut joint_row) => {
                if let Some(cache) = warm {
                    if let Some(lambdas) = cache.get(&JointKey::of(spec)) {
                        apply_joint_warm_start(&mut joint_row, lambdas);
                    }
                }
                report.stats.joints_built += 1;
                report.rows += joint_row.rows().len() as u32;
                out.extend_from_slice(joint_row.rows());
            }
            None => report.stats.joints_skipped += 1,
        }
    }
    report
}

/// 一帧的扁平行产出：接触行在前、关节行在后。
///
/// 行序即语义（见模块文档"确定性契约"），故本函数是本 crate 推荐的帧级入口。
/// `out` 不清空。
///
/// `warm` **只喂给接触路径**：关节行是冷启动的（v0.14 起的既有行为，本函数签名不变）。
/// 要给关节行也喂缓存，用 [`build_frame_rows_with_warm`]。
pub fn build_frame_rows(
    manifolds: &[ContactManifold],
    joint_specs: &[JointSpec],
    bodies: &BodySlab,
    contact_cfg: &ContactConfig,
    joint_cfg: &JointConfig,
    warm: Option<&WarmStartCache>,
    out: &mut Vec<ConstraintRow>,
) -> BuildReport {
    build_frame_rows_with_warm(
        manifolds,
        joint_specs,
        bodies,
        contact_cfg,
        joint_cfg,
        FrameWarmStart::new(warm, None),
        out,
    )
}

/// 一帧两张 warm-start 缓存的借用视图（[`build_frame_rows_with_warm`] 的单一入参）。
///
/// 两张缓存的键空间不相交（[`crate::ContactKey`] vs [`JointKey`]），不共享条目、
/// 不互相查找；本视图只是把它们并排放进一个参数，不引入任何耦合。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameWarmStart<'a> {
    /// 接触法向行缓存（键 = `(body_a, body_b, 点序)`）。
    pub contacts: Option<&'a WarmStartCache>,
    /// 关节逐行冲量缓存（键 = 关节规格全内容）。
    pub joints: Option<&'a JointWarmStartCache>,
}

impl<'a> FrameWarmStart<'a> {
    /// 全冷启动视图（等价于旧 [`build_frame_rows`] 对关节行的口径）。
    pub const NONE: Self = Self {
        contacts: None,
        joints: None,
    };

    /// 构造视图。
    #[inline]
    #[must_use]
    pub const fn new(
        contacts: Option<&'a WarmStartCache>,
        joints: Option<&'a JointWarmStartCache>,
    ) -> Self {
        Self { contacts, joints }
    }

    /// 接触缓存（解引用形式，便于直接传给 `build_contact_rows_into`）。
    #[inline]
    #[must_use]
    pub const fn contacts(&self) -> Option<&'a WarmStartCache> {
        self.contacts
    }

    /// 关节缓存。
    #[inline]
    #[must_use]
    pub const fn joints(&self) -> Option<&'a JointWarmStartCache> {
        self.joints
    }
}

/// 一帧的扁平行产出：接触行在前、关节行在后；两张 warm-start 缓存各自独立。
///
/// 等价于 [`build_frame_rows`] 额外多接一张关节缓存：接触路径用 `warm.contacts`，
/// 关节路径用 `warm.joints`；`warm.joints = None` 时关节行冷启动，即
/// [`build_frame_rows`] 的既有行为。
///
/// 同 [`build_joint_rows_into_with_warm`]：**尚未接入运行时求解路径**，
/// `gvpe-runtime` 仍调用 [`build_frame_rows`]（见 `lib.rs` 的 `KNOWN_GAPS` #10）。
pub fn build_frame_rows_with_warm(
    manifolds: &[ContactManifold],
    joint_specs: &[JointSpec],
    bodies: &BodySlab,
    contact_cfg: &ContactConfig,
    joint_cfg: &JointConfig,
    warm: FrameWarmStart<'_>,
    out: &mut Vec<ConstraintRow>,
) -> BuildReport {
    let mut report = build_contact_rows_into(manifolds, bodies, contact_cfg, warm.contacts, out);
    report.merge(build_joint_rows_into_with_warm(
        joint_specs,
        bodies,
        joint_cfg,
        warm.joints,
        out,
    ));
    report
}
