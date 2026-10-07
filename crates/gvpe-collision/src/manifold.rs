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
//! v0.20 新增 [`manifold_convex_hull_box`]：`ConvexHull × Obb` 多点流形
//! （SAT 分离轴 → 两形状支撑面 → Sutherland–Hodgman 裁剪 → ≤ 4 点）。**独立新增
//! 路径**，既有 [`clip_box_box_manifold`] / [`narrow_phase_manifold`] 函数体一字
//! 未改，本原语不被任何既有窄相调用（窄相派发接入属 `gvpe-runtime`）。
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

// ============================================================================
// v0.20：ConvexHull × Obb 多点接触流形
//
// **独立新增路径**：上面 `clip_box_box_manifold` / `clip_obb_pair` /
// `clip_by_side_planes` / `clip_by_plane` / `reduce_to_max_spread` 等既有函数体
// **一字未改**；本节是新写的一份独立实现（自己的裁剪缓冲与裁剪函数），不被任何
// 既有窄相路径调用。窄相派发接入属 `gvpe-runtime`，不在本轮范围。
//
// **本节不修复静置穿透**（同 v0.19 的诚实结论）：SAT 与本流形给出的都是**全局**
// 最小平移向量，小凸包落在大盒里时穿透量级由大盒决定。求解器约束行与静置稳定化
// 都还没接，"做完这批凸包依然不会静置不穿地"。
// ============================================================================

/// v0.20 裁剪缓冲容量：入射面 4 顶点 + 至多 [`HULL_MAX_SIDE_PLANES`] 个侧平面
/// 各至多净增 1 个交点 = 16。
///
/// 凸多边形对单个半平面做 Sutherland–Hodgman 时最多净增 1 个顶点，故该上界是
/// 精确界而非经验值。
const HULL_CLIP_CAP: usize = 16;

/// v0.20 参考支撑面边界环参与侧平面构造的边数上限。
///
/// 环长超过该上限时只取环上**前** [`HULL_MAX_SIDE_PLANES`] 条边（确定性的连续
/// 前缀），此时约束集是真实侧平面集合的**真子集** ⇒ 裁剪结果是真实交集的
/// **超集**（保守：多给点，不会漏给点）。
const HULL_MAX_SIDE_PLANES: usize = 12;

/// 共面三角面聚类阈值：`f.normal · dir` 与最佳值之差超过它即不并入支撑面簇。
const HULL_COPLANAR_DROP: f32 = 1e-3;

/// 深度公式分母 `|f · n|` 的退化阈值（沿用 Box 路径同款取值语义）。
const HULL_DENOM_EPS: f32 = 1e-4;

/// v0.20 专用固定容量点缓冲。
///
/// **不复用**既有 [`PointBuf`]：两条路径各自独立演进（既有缓冲一行未改），
/// 耦合会让"逐位基线零差异"失去可证性。
#[derive(Clone, Copy, Debug)]
struct HullPointBuf {
    pts: [Vec3; HULL_CLIP_CAP],
    len: usize,
}

impl HullPointBuf {
    /// 空缓冲。
    const fn new() -> Self {
        Self {
            pts: [Vec3::ZERO; HULL_CLIP_CAP],
            len: 0,
        }
    }

    /// 压入（满则丢弃，裁剪环节允许保守截断）。
    fn push(&mut self, p: Vec3) {
        if self.len < HULL_CLIP_CAP {
            self.pts[self.len] = p;
            self.len += 1;
        }
    }

    /// 有效切片。
    fn as_slice(&self) -> &[Vec3] {
        &self.pts[..self.len]
    }
}

/// `ConvexHull × Obb` 多点接触流形（≤ 4 点）。
///
/// **A = `hull`，B = `obb`** —— 法向一律是 `hull → obb`（与
/// [`crate::sat::sat_convex_hull_box`] 的 `normal_a_to_b` 同约定），参考支撑面
/// 恒取在 **A（凸包）** 上。因此 [`ContactManifold::body_a`] / `body_b` 是
/// **占位句柄** `{0,0}` / `{1,0}`：窄相派发接入 `gvpe-runtime` 前无法知道真实
/// body，调用方需自行改写这两个字段。
///
/// ## 算法
///
/// 1. [`crate::sat::sat_convex_hull_box`] 取最小穿透轴 `n`（A → B，单位向量）；
/// 2. **参考支撑面**：`hull` 中法向最贴合 `n` 的**共面三角面簇**（余弦差
///    < [`HULL_COPLANAR_DROP`]），消掉簇内出现 2 次的对角线得边界顶点环；
/// 3. **入射面**：`obb` 中法向最反平行于 `n` 的面（4 顶点，复用既有
///    `incident_face_vertices`，与 Box 路径逐位同源）；
/// 4. 用参考支撑面边界环的**侧平面**（每条边 × 面法向）裁剪入射面；
/// 5. 逐点深度 = 沿 `n` 打到参考支撑面平面的距离（`>= 0`，夹紧），接触点位置
///    取入射点与该投影的**中点**（与 Box 路径同款约定）；
/// 6. 归约到 ≤ 4 点 + 按位置字典序排序（复用既有 `reduce_to_max_spread` /
///    `sort_contact_points`，保证确定性）。
///
/// ## 与 `clip_box_box_manifold` 的逐位关系
///
/// 喂立方体 8 顶点给 [`crate::convex_hull`] 得到的凸包**几何上就是该 OBB**，
/// 此时本函数与 [`clip_box_box_manifold`] 的输出**逐位相同**（含穿透深度）。
/// 这不是巧合：两条路径的深度公式、侧平面构造、入射面顶点、归约与排序全部同源，
/// 差别只在参考面怎么找（盒按基轴索引 / 凸包按共面簇）。差分测试见
/// `tests_v020::hull_cube_hull_matches_box_box_manifold_bitwise`。
///
/// 逐位一致**只在两条路径选到同一条最小穿透轴时成立**。轴的选择由各自 SAT 的候选
/// 枚举顺序 + 并列规则决定，SAT 枚举集合不同（15 根 vs `F + 3 + E×3` 根）⇒
/// 一般配置下两条路径可能选到不同但同样"最深"的轴，届时法向/位置不同。这是
/// **既有的、有定义的**行为，不是缺陷；测试用轴对齐立方体配置（两条路径必然同轴）
/// 验证逐位一致，旋转配置下另用容差做差分。
///
/// ## 退化 / 非有限契约（均不 panic）
///
/// | 输入 | 行为 |
/// |---|---|
/// | 退化 hull（`status != Full`）/ 空面 / 含非有限值 | [`crate::sat::sat_convex_hull_box`] 返 `None` ⇒ 本函数返 `None` |
/// | 两者分离 | 同上（`Separated`）⇒ 返 `None` |
/// | 零体积 OBB（半尺寸 0） | 半尺寸 0 在 OBB 契约内**合法**：入射面 4 顶点重合，裁剪产出**至多 4 个重合点**，`penetration` 仍非负、位置仍有限；不会 panic |
/// | 支撑面环长 `< 3`（非流形 / 退化支撑面） | 跳过侧平面裁剪，直接用入射面 4 顶点出点 |
/// | 边界边与面法向平行 | 该侧平面跳过（退化支撑面） |
/// | 裁剪后多边形为空（极端深穿透） | 退化为入射 OBB 沿 `n` 的支撑点**单点**流形（与 Box 路径同款回退） |
/// | SAT 最小轴是棱-棱叉积（非面法向） | 支撑面按"法向最贴合该轴"选取，产出仍然有定义但**不是**严格支撑面裁剪 |
///
/// ## 本函数**不**修复静置穿透
///
/// SAT / 本流形给出的是**全局**最小平移向量：斜置小凸包落在大盒里时，穿透量级
/// 由大盒决定而非"把凸包顶起来"的量。窄相派发接入（`gvpe-runtime`）、求解器约束
/// 行、静置稳定化三件事都还没做 —— **做完这批凸包依然不会静置不穿地**。本模块
/// 明确**不含**任何"偏好深穿透方向"启发式（v0.19 已实测那类偏置治不了病）。
#[must_use]
pub fn manifold_convex_hull_box(
    hull: &crate::hull::ConvexHull,
    obb: &Obb,
) -> Option<ContactManifold> {
    let (depth, n) = match sat::sat_convex_hull_box(hull, obb)? {
        crate::sat::SatResult::Separated { .. } => return None,
        crate::sat::SatResult::Overlapping {
            penetration,
            normal_a_to_b,
        } => (penetration, normal_a_to_b),
    };
    let cycle = hull_support_cycle(hull, n);
    // 参考支撑面平面截距：`n` 方向上的支撑点投影（= 该支撑面在最贴合 `n` 的
    // 平面上的截距）。用既有 `ConvexHull::support` 实测 argmax，避免重算。
    let face_offset = n.dot(hull.support(n));
    let mut poly = HullPointBuf::new();
    for p in incident_face_vertices(obb, n) {
        poly.push(p);
    }
    clip_to_support_side_planes(hull, &cycle, n, &mut poly);
    if poly.len == 0 {
        // 退化（极端深穿透 / 数值病态）：退化为入射 OBB 沿 n 的支撑点单点流形
        let mut single = HullPointBuf::new();
        single.push(sat::support_along(obb, n));
        poly = single;
    }
    let points = hull_contact_points(poly.as_slice(), n, face_offset, depth);
    let mut reduced = reduce_to_max_spread(&points);
    sort_contact_points(&mut reduced);
    Some(ContactManifold::multi(
        BodyHandle::new(0, 0),
        BodyHandle::new(1, 0),
        &reduced,
    ))
}

/// 参考支撑面的边界顶点环（顶点索引，朝外 CCW 绕序）。
///
/// 取法向与 `dir` 最贴合的共面三角面簇（`f.normal · dir` 落在最佳值的
/// [`HULL_COPLANAR_DROP`] 邻域内），消掉簇内出现 2 次的对角线后即为边界环。
/// 环长 `< 3`（退化 / 非流形）返空切片，调用方跳过侧平面裁剪。
fn hull_support_cycle(hull: &crate::hull::ConvexHull, dir: Vec3) -> Vec<usize> {
    let mut best_dot = f32::NEG_INFINITY;
    for f in &hull.faces {
        let d = f.normal.dot(dir);
        if d > best_dot {
            best_dot = d;
        }
    }
    let directed = collect_cluster_edges(hull, dir, best_dot);
    if directed.is_empty() {
        return Vec::new();
    }
    walk_boundary_cycle(hull.vertices.len(), &directed)
}

/// 支撑面簇内的全部**有向**边（三角面朝外绕序 `k → k+1`）。
fn collect_cluster_edges(
    hull: &crate::hull::ConvexHull,
    dir: Vec3,
    best_dot: f32,
) -> Vec<[usize; 2]> {
    let cutoff = best_dot - HULL_COPLANAR_DROP;
    let mut out: Vec<[usize; 2]> = Vec::new();
    for f in &hull.faces {
        if f.normal.dot(dir) < cutoff {
            continue;
        }
        for (a, b) in [(0_usize, 1_usize), (1, 2), (2, 0)] {
            out.push([f.indices[a], f.indices[b]]);
        }
    }
    out
}

/// 边界环：无向键在簇内**恰好出现 1 次**的有向边即边界边，按 `next[]` 走环。
///
/// 非流形输入（同一顶点有多条边界出边）时**首个胜**（枚举顺序固定 ⇒ 确定性）。
/// 走环步数上界 `vertex_count + 1`，坏数据下不会死循环。
fn walk_boundary_cycle(vertex_count: usize, directed: &[[usize; 2]]) -> Vec<usize> {
    let undirected = |e: [usize; 2]| -> [usize; 2] {
        if e[0] < e[1] {
            [e[0], e[1]]
        } else {
            [e[1], e[0]]
        }
    };
    let mut keys: Vec<[usize; 2]> = directed.iter().copied().map(undirected).collect();
    keys.sort_unstable();

    let mut next: Vec<usize> = vec![usize::MAX; vertex_count];
    for e in directed {
        let key = undirected(*e);
        if run_len(&keys, key) == 1 && next[e[0]] == usize::MAX {
            next[e[0]] = e[1];
        }
    }

    let start = next.iter().position(|&v| v != usize::MAX);
    let mut cycle: Vec<usize> = Vec::new();
    if let Some(s) = start {
        let mut cur = s;
        for _ in 0..=vertex_count {
            if next[cur] == usize::MAX {
                break;
            }
            cycle.push(cur);
            cur = next[cur];
            if cur == s {
                break;
            }
        }
    }
    if cycle.len() < 3 {
        return Vec::new();
    }
    cycle
}

/// `key` 在**已排序** `keys` 中的出现次数（二分定位 run 长度）。
fn run_len(keys: &[[usize; 2]], key: [usize; 2]) -> usize {
    let lo = keys.partition_point(|k| *k < key);
    let hi = keys.partition_point(|k| *k <= key);
    hi - lo
}

/// 用参考支撑面边界环的侧平面裁剪入射多边形（原地 Sutherland–Hodgman）。
fn clip_to_support_side_planes(
    hull: &crate::hull::ConvexHull,
    cycle: &[usize],
    face_normal: Vec3,
    poly: &mut HullPointBuf,
) {
    if cycle.len() < 3 {
        return;
    }
    let use_edges = cycle.len().min(HULL_MAX_SIDE_PLANES);
    for k in 0..use_edges {
        let v0 = hull.vertices[cycle[k]];
        let v1 = hull.vertices[cycle[(k + 1) % cycle.len()]];
        if let Some((plane_normal, offset)) = side_plane(v1 - v0, face_normal, v0) {
            clip_hull_by_plane(poly, plane_normal, offset);
        }
        if poly.len == 0 {
            return;
        }
    }
}

/// 支撑面边界边 `v0 → v1` 的侧平面 `(法向, 截距)`：保留 `n · p <= offset` 一侧。
///
/// 法向取 `normalize(edge × face_normal)`，指向支撑面**外**侧（与既有
/// `clip_by_plane` 的"保留法向正侧"约定一致，从而两条路径的裁剪算式逐位同形）。
/// 边与面法向平行（退化支撑面）或法向非有限时返 `None`（跳过该平面）。
fn side_plane(edge: Vec3, face_normal: Vec3, v0: Vec3) -> Option<(Vec3, f32)> {
    let raw = edge.cross(face_normal);
    let len_sq = raw.length_squared();
    // 显式挡 `NaN`（`len_sq <= 0.0` 对 `NaN` 为假，会漏过去）。
    if len_sq <= 0.0 || !len_sq.is_finite() {
        return None;
    }
    let plane_normal = raw.normalize();
    let offset = plane_normal.dot(v0);
    if !offset.is_finite() {
        return None;
    }
    Some((plane_normal, offset))
}

/// 单平面裁剪：保留 `plane_normal · p <= offset` 一侧（v0.20 **新写**的一份）。
///
/// 算式与既有 `clip_by_plane` 同形（`d = n·p - offset`，越界时线性插值），
/// 但缓冲类型与函数体独立 —— 这既是"不改既有代码"的约束，也是两条路径在立方体
/// 上逐位一致的前提之一。
fn clip_hull_by_plane(poly: &mut HullPointBuf, plane_normal: Vec3, offset: f32) {
    if poly.len == 0 {
        return;
    }
    let src: [Vec3; HULL_CLIP_CAP] = poly.pts;
    let n = poly.len;
    let mut out = HullPointBuf::new();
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

/// 逐点深度 + 接触点位置（与 Box 路径同款约定）。
///
/// `denom = f · n`，此处 `f == n`（凸包参考面不把轴吸附到基轴上）⇒
/// `denom = |n|²`。退化（近零）时退回 SAT 整体最小平移量，与 Box 路径同款。
fn hull_contact_points(poly: &[Vec3], n: Vec3, face_offset: f32, depth: f32) -> Vec<ContactPoint> {
    let denom = n.dot(n);
    let mut out: Vec<ContactPoint> = Vec::with_capacity(poly.len());
    for &p in poly {
        let penetration = if denom.abs() > HULL_DENOM_EPS {
            // 沿 -n 打到参考支撑面平面：t = (c - f·p) / (f·n)
            let t = (face_offset - n.dot(p)) / denom;
            t.max(0.0)
        } else {
            depth.max(0.0)
        };
        // 接触点取入射点与参考面投影之间的**中点**（与 Box 路径同款：给求解器
        // 更稳定的力臂；不改变 penetration 语义）。
        out.push(ContactPoint {
            position: p + n * (penetration * 0.5),
            normal: n,
            penetration,
        });
    }
    out
}
