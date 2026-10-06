//! 接触流形数据结构 + 多接触点生成。
//!
//! 依据 `GVPE-DOC-06`（06_collision_design.md）§7.1：
//! 精筛输出以 [`ContactManifold`] 形式馈入 `gvpe-constraint` 的 `ContactConstraint` 行
//! —— **绝不**作为图 `Constraint` 节点（依据 `02_physics_ontology.md` §9 绑定规则）。
//!
//! ## 接触点容量
//!
//! design doc §7.1 写 `points: SmallVec<[ContactPoint; 4]>`。本 crate 不引入
//! `smallvec` 依赖，等价地用**固定内联数组 + 计数**实现 [`ContactPoints`]
//! （容量 4，无堆分配，`Deref<Target = [ContactPoint]>` 使 `len()` / 索引 / 迭代
//! 与 `Vec` 用法一致）。
//!
//! ## 多接触点生成
//!
//! [`clip_box_box_manifold`] 用 **Sutherland–Hodgman 裁剪**生成 Box-Box 的
//! 多点流形（≤ 4 点）：参考面（reference face）+ 入射面（incident face）→
//! 对参考面 4 个侧平面裁剪 → 每点独立计算沿最小穿透轴的深度 → 裁剪结果超过
//! 4 点时按最大面积/最大间距规则归约。
//!
//! [`narrow_phase_manifold`] 是阶段化入口：Box-Box 走裁剪多点路径，其余形状组合
//! 回退 GJK + EPA 的单点路径。
//!
//! ## 确定性（DEC-006）
//!
//! 多点输出按接触点位置的字典序排序后返回，**同一输入恒定同序**（不依赖
//! `HashMap` / 排序不稳定性）；`deterministic` feature 与本行为一致。

use core::ops::{Deref, Index, Range, RangeFull};

use gvpe_core::BodyHandle;
use gvpe_math::Vec3;

use crate::sat::{self, orient_axis, Obb};
use crate::shape::Shape;

/// 多点流形容量上限（per design doc §7.1 的 `[ContactPoint; 4]`）。
pub const MAX_CONTACT_POINTS: usize = 4;

/// 单接触点。
///
/// 字段语义（per `06_collision_design.md` §7.1）：
/// - `position`：世界空间接触点位置。
/// - `normal`：世界空间接触法向（从 A 指向 B；**单位长度**）。
/// - `penetration`：穿透深度（**非负**；正值 = 物体重叠量）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactPoint {
    /// 接触点世界坐标。
    pub position: Vec3,
    /// 接触法向（`a → b` 方向；单位长度）。
    pub normal: Vec3,
    /// 穿透深度（`>= 0`）。
    pub penetration: f32,
}

/// 内联接触点缓冲：固定容量 [`MAX_CONTACT_POINTS`]，无堆分配。
///
/// 等价于 design doc §7.1 的 `SmallVec<[ContactPoint; 4]>`：
/// - `Deref<Target = [ContactPoint]>` → `len()` / `is_empty()` / 索引 / `iter()`
///   / `first()` 等切片方法与 `Vec` 用法一致；
/// - [`ContactPoints::push`] 在满时**拒绝**插入并返 `false`（不静默截断）。
#[derive(Clone, Copy, Debug)]
pub struct ContactPoints {
    /// 内联缓冲（`len` 之后的槽位内容无意义）。
    buf: [ContactPoint; MAX_CONTACT_POINTS],
    /// 有效接触点数（`<= MAX_CONTACT_POINTS`）。
    len: usize,
}

impl ContactPoints {
    /// 空流形。
    #[inline]
    #[must_use]
    pub const fn new() -> Self {
        Self {
            buf: [ContactPoint {
                position: Vec3::ZERO,
                normal: Vec3::ZERO,
                penetration: 0.0,
            }; MAX_CONTACT_POINTS],
            len: 0,
        }
    }

    /// 从切片构造；超过 [`MAX_CONTACT_POINTS`] 的部分**截断**。
    #[must_use]
    pub fn from_slice(points: &[ContactPoint]) -> Self {
        let mut out = Self::new();
        for p in points.iter().take(MAX_CONTACT_POINTS) {
            out.push(*p);
        }
        out
    }

    /// 追加一个接触点；已满返回 `false` 且**不修改**缓冲。
    pub fn push(&mut self, point: ContactPoint) -> bool {
        if self.len >= MAX_CONTACT_POINTS {
            return false;
        }
        self.buf[self.len] = point;
        self.len += 1;
        true
    }

    /// 接触点数。
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    /// 是否无接触点。
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// 容量（恒为 [`MAX_CONTACT_POINTS`]）。
    #[inline]
    #[must_use]
    pub fn capacity(&self) -> usize {
        MAX_CONTACT_POINTS
    }

    /// 有效切片。
    #[inline]
    #[must_use]
    pub fn as_slice(&self) -> &[ContactPoint] {
        &self.buf[..self.len]
    }

    /// 可变有效切片。
    #[inline]
    #[must_use]
    pub fn as_mut_slice(&mut self) -> &mut [ContactPoint] {
        &mut self.buf[..self.len]
    }
}

impl Default for ContactPoints {
    /// 空流形（等价 [`ContactPoints::new`]）。
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

// `Deref` 目标为切片 → `len()` / 索引 / `iter()` / `first()` 等与 `Vec` 一致。
impl Deref for ContactPoints {
    type Target = [ContactPoint];

    #[inline]
    fn deref(&self) -> &Self::Target {
        self.as_slice()
    }
}

impl Index<usize> for ContactPoints {
    type Output = ContactPoint;

    #[inline]
    fn index(&self, i: usize) -> &Self::Output {
        &self.as_slice()[i]
    }
}

impl Index<Range<usize>> for ContactPoints {
    type Output = [ContactPoint];

    #[inline]
    fn index(&self, r: Range<usize>) -> &Self::Output {
        &self.as_slice()[r]
    }
}

impl Index<RangeFull> for ContactPoints {
    type Output = [ContactPoint];

    #[inline]
    fn index(&self, r: RangeFull) -> &Self::Output {
        let _ = r;
        self.as_slice()
    }
}

impl<'a> IntoIterator for &'a ContactPoints {
    type Item = &'a ContactPoint;
    type IntoIter = core::slice::Iter<'a, ContactPoint>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

// 手写 `PartialEq`：只比较 `len` 个有效槽位（内联缓冲的空闲槽位内容无意义）。
impl PartialEq for ContactPoints {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

/// 接触流形。
///
/// 描述一对 body 之间的接触点集合，`points` 为容量 4 的内联缓冲
/// （[`ContactPoints`]，等价 design doc §7.1 的 `SmallVec<[ContactPoint; 4]>`）。
#[derive(Clone, Debug, PartialEq)]
pub struct ContactManifold {
    /// 参与接触的 body A。
    pub body_a: BodyHandle,
    /// 参与接触的 body B。
    pub body_b: BodyHandle,
    /// 接触点列表（`0..=4` 个）。
    pub points: ContactPoints,
}

impl ContactManifold {
    /// 构造单点接触流形。
    #[inline]
    #[must_use]
    pub fn single(body_a: BodyHandle, body_b: BodyHandle, point: ContactPoint) -> Self {
        let mut points = ContactPoints::new();
        points.push(point);
        Self {
            body_a,
            body_b,
            points,
        }
    }

    /// 构造多点接触流形；`points` 超过 4 个时**截断**。
    #[inline]
    #[must_use]
    pub fn multi(body_a: BodyHandle, body_b: BodyHandle, points: &[ContactPoint]) -> Self {
        Self {
            body_a,
            body_b,
            points: ContactPoints::from_slice(points),
        }
    }

    /// 追加接触点；已满 4 个返回 `false` 且不修改。
    pub fn push(&mut self, point: ContactPoint) -> bool {
        self.points.push(point)
    }

    /// 接触点数。
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// 是否无接触点。
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }
}

/// Box-Box 多接触点流形（Sutherland–Hodgman 裁剪）。
///
/// 返回 `None` 的条件（非 panic）：
/// - `a` / `b` 任一不是 [`Shape::Box`]（回退 GJK 路径）；
/// - 输入含非有限值（`NaN` / `Inf`）；
/// - SAT 判定两盒**分离**（无接触）。
///
/// ## 算法
///
/// 1. 15 轴 SAT 取**最小穿透轴** `n`（单位向量，定向为"参考体 → 入射体"）；
/// 2. **参考面**：参考盒中法向与 `n` 最对齐的面 `f`，`c = f · face_center`；
/// 3. **入射面**：入射盒中法向与 `f` 最反平行的面（4 顶点）；
/// 4. 用参考面的 4 个侧平面裁剪入射面（最多 8 点）；
/// 5. 每点深度 = 沿 `n` 打到参考面平面的距离（`>= 0`，夹紧），接触点位置取
///    入射点与该投影的**中点**；
/// 6. 超过 4 点时按"最深点 + 最大间距三点"归约；最后按位置字典序排序（确定性）。
///
/// ## 例子
///
/// ```
/// use gvpe_core::BodyHandle;
/// use gvpe_collision::{clip_box_box_manifold, Shape};
/// use gvpe_math::{Quat, Vec3};
///
/// let a = Shape::Box { center: Vec3::ZERO, half_extents: Vec3::splat(1.0), rotation: Quat::IDENTITY };
/// let b = Shape::Box {
///     center: Vec3::new(1.5, 0.0, 0.0),
///     half_extents: Vec3::splat(1.0),
///     rotation: Quat::IDENTITY,
/// };
/// let m = clip_box_box_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &a, &b)
///     .expect("重叠的盒应产出流形");
/// assert!(!m.is_empty());
/// assert!(m.len() <= 4);
/// ```
#[must_use]
pub fn clip_box_box_manifold(
    body_a: BodyHandle,
    body_b: BodyHandle,
    a: &Shape,
    b: &Shape,
) -> Option<ContactManifold> {
    let a_obb = sat::as_box(a)?;
    let b_obb = sat::as_box(b)?;
    let result = clip_obb_pair(body_a, body_b, &a_obb, &b_obb)?;
    Some(result)
}

/// 阶段化精筛入口：产出接触流形（Box-Box 走多点裁剪，其余走 GJK + EPA 单点）。
///
/// 形状组合策略：
/// - Box × Box → [`clip_box_box_manifold`]（多点，≤ 4 点）；
/// - 其余组合 → [`crate::gjk`]；`Separated` 返 `None`；`Intersect` 转
///   [`crate::epa`] 产出单点流形。
///
/// 返回 `None` 的条件（非 panic）：形状分离、EPA 数值失败、或输入含非有限值。
/// `epa` 返回 `None` 的数值病态场景在此统一收敛为 `None`（不 panic）。
#[must_use]
pub fn narrow_phase_manifold(
    body_a: BodyHandle,
    body_b: BodyHandle,
    a: &Shape,
    b: &Shape,
) -> Option<ContactManifold> {
    if matches!(a, Shape::Box { .. }) && matches!(b, Shape::Box { .. }) {
        return clip_box_box_manifold(body_a, body_b, a, b);
    }
    // 非有限输入直接拒绝（GJK / EPA 对 NaN 无定义输出）
    if !a.is_finite() || !b.is_finite() {
        return None;
    }
    let outcome = crate::narrow_phase::gjk_outcome(a, b);
    match outcome.result {
        crate::GjkResult::Separated { .. } => None,
        crate::GjkResult::Intersect => {
            // 复用同一份 GJK 结果（含终止单纯形）喂 EPA，避免重复跑 GJK。
            let info = crate::epa::epa_with_outcome(a, b, &outcome)?;
            let point = ContactPoint {
                position: a.support(info.normal_a_to_b),
                normal: info.normal_a_to_b,
                penetration: info.penetration,
            };
            Some(ContactManifold::single(body_a, body_b, point))
        }
    }
}

// ============================================================================
// 内部：OBB × OBB 裁剪
// ============================================================================

/// 裁剪缓冲容量：4 入射点 + 4 平面 × 每平面最多 +1 交点 = 8，留 16 冗余。
const CLIP_CAP: usize = 16;

/// 固定容量点缓冲（避免裁剪过程堆分配）。
#[derive(Clone, Copy, Debug)]
struct PointBuf {
    pts: [Vec3; CLIP_CAP],
    len: usize,
}

impl PointBuf {
    /// 空缓冲。
    const fn new() -> Self {
        Self {
            pts: [Vec3::ZERO; CLIP_CAP],
            len: 0,
        }
    }

    /// 压入（满则丢弃，裁剪环节允许保守截断）。
    fn push(&mut self, p: Vec3) {
        if self.len < CLIP_CAP {
            self.pts[self.len] = p;
            self.len += 1;
        }
    }

    /// 有效切片。
    fn as_slice(&self) -> &[Vec3] {
        &self.pts[..self.len]
    }
}

/// OBB 对的裁剪核心（输入已保证是两个有效 OBB）。
fn clip_obb_pair(
    body_a: BodyHandle,
    body_b: BodyHandle,
    a: &Obb,
    b: &Obb,
) -> Option<ContactManifold> {
    let sat_result = sat::box_box_axis(a, b)?;
    // 分离 → 无接触
    if sat_result.best.sep > 0.0 {
        return None;
    }
    let depth = -sat_result.best.sep;

    // 1) 参考体 / 入射体
    let (ref_obb, inc_obb, ref_is_a) = if sat_result.best_from_a {
        (a, b, true)
    } else {
        (b, a, false)
    };
    // `n` 定向为"参考体 → 入射体"
    let n = orient_axis(ref_obb.center, inc_obb.center, sat_result.best.axis);

    // 2) 参考面法向 f：参考盒中最贴合 n 的面法向
    let (f, f_index) = face_toward(ref_obb, n);
    // 3) 入射面：入射盒中最反平行于 f 的面
    let inc_face = incident_face_vertices(inc_obb, f);

    // 4) 对参考面 4 个侧平面裁剪
    let mut poly = PointBuf::new();
    for &p in &inc_face {
        poly.push(p);
    }
    clip_by_side_planes(ref_obb, f_index, &mut poly);
    if poly.len == 0 {
        // 退化（极端深穿透 / 数值病态）：退化为入射盒沿 n 的支撑点单点流形
        let support = sat::support_along(inc_obb, n);
        let mut single = PointBuf::new();
        single.push(support);
        poly = single;
    }

    // 5) 逐点深度
    let face_center = ref_obb.center + f * ref_obb.half[f_index];
    let c = f.dot(face_center);
    let denom = f.dot(n);
    let mut candidates: Vec<ContactPoint> = Vec::with_capacity(CLIP_CAP);
    for &p in poly.as_slice() {
        let penetration = if denom.abs() > 1e-4 {
            // 沿 -n 打到参考面平面：t = (c - f·p) / (f·n)
            let t = (c - f.dot(p)) / denom;
            t.max(0.0)
        } else {
            // 退化（参考面与 n 近正交 = 边-边轴）：退回 SAT 整体最小平移量
            depth.max(0.0)
        };
        // 接触点取入射点与参考面投影之间的**中点**（两面之间的等距位置，
        // 给求解器更稳定的力臂；不改变 penetration 语义）。
        // 参考面投影 = p + penetration * n（`n` 定向为参考体 → 入射体）。
        let position = p + n * (penetration * 0.5);
        let normal = if ref_is_a { n } else { -n };
        candidates.push(ContactPoint {
            position,
            normal,
            penetration,
        });
    }

    // 6) 归约到 ≤ 4 点 + 确定性排序
    let mut reduced = reduce_to_max_spread(&candidates);
    sort_contact_points(&mut reduced);
    Some(ContactManifold::multi(body_a, body_b, &reduced))
}

/// 参考盒中法向与 `dir` 最对齐的面：返回 `(面法向, 所在基轴索引)`。
fn face_toward(obb: &Obb, dir: Vec3) -> (Vec3, usize) {
    let mut best_index = 0;
    let mut best_abs = 0.0_f32;
    for i in 0..3 {
        let d = obb.axes[i].dot(dir).abs();
        if d > best_abs {
            best_abs = d;
            best_index = i;
        }
    }
    let axis = obb.axes[best_index];
    let sign = if axis.dot(dir) >= 0.0 { axis } else { -axis };
    (sign, best_index)
}

/// 入射盒中法向与 `ref_normal` 最反平行的面的 4 顶点（逆时针）。
fn incident_face_vertices(obb: &Obb, ref_normal: Vec3) -> [Vec3; 4] {
    let (face_normal, index) = face_toward(obb, -ref_normal);
    // 面上的两个切向基轴索引
    let tangents: [usize; 2] = match index {
        0 => [1, 2],
        1 => [0, 2],
        _ => [0, 1],
    };
    let center = obb.center + face_normal * obb.half[index];
    let s0 = if obb.axes[tangents[0]].dot(face_normal) >= 0.0 {
        obb.half[tangents[0]]
    } else {
        -obb.half[tangents[0]]
    };
    let s1 = if obb.axes[tangents[1]].dot(face_normal) >= 0.0 {
        obb.half[tangents[1]]
    } else {
        -obb.half[tangents[1]]
    };
    let t0 = obb.axes[tangents[0]] * s0;
    let t1 = obb.axes[tangents[1]] * s1;
    [
        center - t0 - t1,
        center + t0 - t1,
        center + t0 + t1,
        center - t0 + t1,
    ]
}

/// 用参考面的 4 个侧平面裁剪多边形（原地，Sutherland–Hodgman）。
fn clip_by_side_planes(obb: &Obb, f_index: usize, poly: &mut PointBuf) {
    for j in 0..3 {
        if j == f_index {
            continue; // 面法向轴不是切向
        }
        // 侧面在切向轴 j 上的区间：[c - half, c + half]（c = axes[j]·center）
        let c = obb.axes[j].dot(obb.center);
        // 上侧面：keep dot(+axes[j], p) <= c + half
        // 下侧面：keep dot(-axes[j], p) <= half - c  ⇔ dot(+axes[j], p) >= c - half
        for (sign, offset) in [(1.0_f32, c + obb.half[j]), (-1.0_f32, obb.half[j] - c)] {
            clip_by_plane(poly, obb.axes[j] * sign, offset);
            if poly.len == 0 {
                return;
            }
        }
    }
}

/// 单平面裁剪：保留 `plane_normal · p <= offset` 的一侧。
fn clip_by_plane(poly: &mut PointBuf, plane_normal: Vec3, offset: f32) {
    if poly.len == 0 {
        return;
    }
    let src: [Vec3; CLIP_CAP] = poly.pts;
    let n = poly.len;
    let mut out = PointBuf::new();
    for i in 0..n {
        let prev = src[(i + n - 1) % n];
        let cur = src[i];
        let d_prev = plane_normal.dot(prev) - offset;
        let d_cur = plane_normal.dot(cur) - offset;
        if d_cur <= 0.0 {
            if d_prev > 0.0 {
                out.push(lerp_plane(prev, cur, d_prev, d_prev - d_cur));
            }
            out.push(cur);
        } else if d_prev <= 0.0 {
            out.push(lerp_plane(prev, cur, d_prev, d_prev - d_cur));
        }
    }
    *poly = out;
}

/// 平面交点线性插值（`d` 为到平面的有符号距离）。
#[inline]
fn lerp_plane(p: Vec3, q: Vec3, d_p: f32, d_denom: f32) -> Vec3 {
    if d_denom.abs() <= 0.0 {
        return p;
    }
    Vec3::lerp(p, q, d_p / d_denom)
}

/// 把候选点归约到 ≤ [`MAX_CONTACT_POINTS`] 个（最大间距启发式）。
///
/// `n <= 4` 时原样返回；否则：最深点 → 距其最远点 → 距连线最远点 → 距三角形
/// 边最远点。确定性：所有比较用严格 `<` / `>`，并列时取先出现者。
pub fn reduce_to_max_spread(points: &[ContactPoint]) -> Vec<ContactPoint> {
    if points.len() <= MAX_CONTACT_POINTS {
        return points.to_vec();
    }
    // 1) 最深点
    let mut idx = 0;
    for (i, p) in points.iter().enumerate() {
        if p.penetration > points[idx].penetration {
            idx = i;
        }
    }
    let mut chosen = vec![idx];
    let p0 = points[idx].position;

    // 2) 距 p0 最远
    let mut far = 0;
    for (i, p) in points.iter().enumerate() {
        if !chosen.contains(&i)
            && (p.position - p0).length_squared() > (points[far].position - p0).length_squared()
        {
            far = i;
        }
    }
    chosen.push(far);
    let p1 = points[far].position;

    // 3) 距连线 p0-p1 最远（面积最大）
    let mut area = 0.0_f32;
    for (i, p) in points.iter().enumerate() {
        if !chosen.contains(&i) {
            let a = (p1 - p0).cross(p.position - p0).length_squared();
            if a > area {
                area = a;
                far = i;
            }
        }
    }
    chosen.push(far);
    let p2 = points[far].position;

    // 4) 距三角形边最远
    for _ in 0..MAX_CONTACT_POINTS - chosen.len() {
        let mut best = usize::MAX;
        let mut best_d = -1.0_f32;
        for (i, p) in points.iter().enumerate() {
            if chosen.contains(&i) {
                continue;
            }
            let d = (distance_to_triangle(p.position, p0, p1, p2)).min(f32::MAX);
            if d > best_d {
                best_d = d;
                best = i;
            }
        }
        if best == usize::MAX {
            break;
        }
        chosen.push(best);
    }
    let mut out: Vec<ContactPoint> = chosen.into_iter().map(|i| points[i]).collect();
    out.sort_by(|a, b| a.penetration.total_cmp(&b.penetration));
    out
}

/// 点到三角形的近似距离（到三条边的最小距离；落在三角形外时为下界）。
fn distance_to_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> f32 {
    let ab = distance_to_segment(p, a, b);
    let bc = distance_to_segment(p, b, c);
    let ca = distance_to_segment(p, c, a);
    ab.min(bc).min(ca)
}

/// 点到线段的最短距离（`t` 夹紧到 `[0, 1]`）。
fn distance_to_segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let denom = ab.length_squared();
    if denom <= 1e-24 {
        return p.distance(a);
    }
    let t = (p - a).dot(ab) / denom;
    // MSRV 1.98.1（2026-10-06 由 1.75 迁入）：`f32::clamp` 自 1.50 起稳定,
    // 行为对 NaN 输入不 panic —— 这条选型依据与 MSRV 无关,1.98.1 下继续沿用。
    let t = t.clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// 接触点按位置字典序排序（确定性；相同位置按深度、再按法向分量）。
fn sort_contact_points(points: &mut [ContactPoint]) {
    points.sort_by(|x, y| {
        x.position
            .x
            .total_cmp(&y.position.x)
            .then(x.position.y.total_cmp(&y.position.y))
            .then(x.position.z.total_cmp(&y.position.z))
            .then(x.penetration.total_cmp(&y.penetration))
    });
}
