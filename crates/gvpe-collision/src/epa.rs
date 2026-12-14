//! EPA（Expanding Polytope Algorithm）：穿透深度计算。
//!
//! 依据 `GVPE-DOC-06`（06_collision_design.md）§6.3：EPA 与 GJK 配对，凸包落地后
//! 启用穿透深度计算。v0.7 提前实现（brief 显式要求），用于 GJK 输出
//! [`crate::narrow_phase::GjkResult::Intersect`] 后计算 [`PenetrationInfo`]。
//!
//! ## 算法
//!
//! 1. **播种**：以 GJK 的终止单纯形（`narrow_phase::gjk_outcome` 的 `points`）为初始
//!    多面体顶点。单纯形顶点按构造就是 Minkowski 差 `A ⊖ B` 上的点，且相交时包含
//!    原点；不足 4 点时用**垂直于当前单纯形仿射包络**的支撑点补成四面体，并用
//!    `contains_origin_strict` 验证原点确实落在四面体**内部**（见下文播种一节）。
//! 2. 迭代：找距原点最近的面，沿面法向 support 扩展；
//! 3. 终止条件：support 点距面距离 < `EPS`；
//! 4. 返回最近面法向 + 距离作为穿透法向 + 深度。
//!
//! ## 为什么初始多面体必须来自 GJK 单纯形（v0.17 修正）
//!
//! v0.7~v0.16 的实现用一组**硬编码的单位四面体**
//! `(1,0,0) / (0,1,0) / (0,0,1) / (0,0,0)` 作初始多面体，与实际的 Minkowski 差
//! 无关。这有两个致命后果：
//!
//! - **不在 CSO 内**：EPA 要求初始多面体 ⊆ `A ⊖ B`，否则"最近面"量到的是硬编码
//!   四面体的距离，不是形状的距离。实测球×球斜向浅穿透（`r=1`，中心差
//!   `(1.9, 0.3, 0.4)`，真穿透 `0.0353`）返回深度 `0.57735` = `1/√3`、法向
//!   `(0.57735, 0.57735, 0.57735)` —— 正是硬编码四面体
//!   (1,0,0)-(0,1,0)-(0,0,1) 这个面到原点的距离与该面的法向，**与输入形状无关**。
//! - **原点在多面体顶点上**：`(0,0,0)` 是硬编码顶点，含它的面距离恒为 0，于是
//!   "最近面"在前若干轮是距离 0 的退化面，其法向同样与输入形状无关（浅穿透实测
//!   法向垂直球心连线的分量达 `0.64~0.86`）。
//!
//! EPA 的地平线扩张只会**增大**多面体，永远无法把伸到 CSO 外的初始四面体收回来，
//! 因此扩张会朝一个错误的边界收敛（实测 `r=1` 中心距 1.99、真穿透 0.01 的配置，
//! `closest.distance` 从 0 一路收敛到 ≈0.667）。这不是迭代上限或容差问题，是播种
//! 错误 —— 迭代再多也不会收敛（实测：把收敛阈值从 `1e-6` 收到 `1e-8`、迭代上限从
//! 64 提到 128，深度仍停在同一个错误值上）。
//!
//! ## 收敛精度（实测，球 × 球 oracle）
//!
//! 光滑边界（球面）上多面体只能内接于 CSO，面上一点相对切平面的矢高 ≈ `R·θ²/2`，
//! 故**法向角误差 ≈ `sqrt(2·gap/R)`**：深度能收敛到远低于 `gap`，法向角度误差则受
//! `sqrt(gap)` 限制。实测（`MAX_ITERATIONS = 64`，球 × 球浅穿透）：深度相对误差
//! 恒为 `2.3e-6 ~ 3.6e-6`（多面体内接 ⇒ 只低估不超出），法向垂直球心连线分量
//! `2.6e-3`（约 0.15°）。把迭代上限提到 128 可把法向分量降到约 `1e-3`，代价是
//! EPA 耗时翻倍 —— 未在本轮改动，留给需要更高法向精度的调用方决定。
//!
//! ## 多面体重构
//!
//! 每轮 support 扩展后会"局部重构"：移除所有"朝向新点"的 face（顶点在新点
//! 一侧），再用新点 + 每个被移除 face 的地平线边构造新 face。参考
//! Christer Ericson "Real-Time Collision Detection" §5.5。
//!
//! `Face::new` 在顶点序给出的法向朝向原点时**交换两个索引**而非只翻转法向，
//! 保证 `indices` 始终是朝外 CCW 绕序 —— 地平线边沿 `indices` 原序传给新 face 才是
//! 朝外的（v0.7~v0.16 只翻法向不换索引，导致地平线边序与法向不一致）。
//!
//! ## 数值稳定性
//!
//! - 退化（coplanar）面会被跳过；
//! - 迭代上限 `MAX_ITERATIONS = 64` 防止数值病态下死循环；
//! - 面数 / 顶点数爆炸（`MAX_FACES` / `MAX_VERTS`）时保守返回当轮最近面；
//! - 法向未归一化时距离计算会触发单位化并按比例放缩。

use gvpe_math::Vec3;

use crate::narrow_phase::{gjk_outcome, GjkOutcome, GjkResult};
use crate::shape::Shape;

/// 数值容差（与 `narrow_phase::EPS` 同值；分开以避免模块间常量耦合）。
const EPS: f32 = 1e-6;

/// EPA 扩张迭代上限（防数值病态下死循环）。
const MAX_ITERATIONS: usize = 64;

/// 多面体面数上限（爆炸保护）。
const MAX_FACES: usize = 256;

/// 多面体顶点数上限（爆炸保护）。
const MAX_VERTS: usize = 128;

/// 初始四面体"严格包含原点"的判定余量（相对最大棱长）。
///
/// 播种时要验证原点落在四面体**内部**而非边界上：边界上时"最近面距离 = 0"，
/// 扩张方向不唯一，EPA 会朝错误的面收敛。余量取相对值以保证尺度无关。
const SEED_CONTAIN_REL_EPS: f32 = 1e-4;

/// 四面体的 4 个面：(三个顶点, 对面顶点)。
const TETRA_FACES: [(usize, usize, usize, usize); 4] =
    [(0, 1, 2, 3), (0, 1, 3, 2), (0, 2, 3, 1), (1, 2, 3, 0)];

/// EPA 穿透信息。
///
/// - `normal_a_to_b`：从 A 指向 B 的**单位**法向；
/// - `penetration`：穿透深度（>= `EPS`）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PenetrationInfo {
    /// 穿透法向（A → B 方向）。
    pub normal_a_to_b: Vec3,
    /// 穿透深度。
    pub penetration: f32,
}

/// 多面体维护：顶点 + 三角面（按 CCW 朝外法向顺序）。
#[derive(Clone, Debug)]
struct Polytope {
    /// 顶点列表。
    vertices: Vec<Vec3>,
    /// 三角面列表（每面 3 个顶点索引 + 缓存法向）。
    faces: Vec<Face>,
}

#[derive(Clone, Copy, Debug)]
struct Face {
    /// 顶点索引（CCW，朝外法向）。
    indices: [usize; 3],
    /// 面法向（朝外）。
    normal: Vec3,
    /// 原点到面的距离（>= 0）。
    distance: f32,
}

impl Face {
    /// 构造面；自动计算法向 + 距离，并把顶点序规范成**朝外 CCW**。
    ///
    /// 若顶点退化（cross 接近 0）返回 `None`，调用方应跳过。
    fn new(vertices: &[Vec3], a: usize, b: usize, c: usize) -> Option<Self> {
        let va = vertices[a];
        let vb = vertices[b];
        let vc = vertices[c];
        let normal = (vb - va).cross(vc - va);
        let len = normal.length();
        if len < EPS {
            return None;
        }
        let n = normal / len;
        // 面过 va, vb, vc；距离 = |n · (va - origin)| = |n · va|（origin = 0）
        let distance = n.dot(va);
        if distance < 0.0 {
            // 给定顶点序的法向朝向原点（朝内）→ 交换 b/c 恢复朝外绕序，
            // 同时翻转法向。**必须换索引**：地平线边沿 `indices` 原序构造新面，
            // 只翻法向不换索引会让新面朝向内侧。
            Some(Self {
                indices: [a, c, b],
                normal: -n,
                distance: -distance,
            })
        } else {
            Some(Self {
                indices: [a, b, c],
                normal: n,
                distance,
            })
        }
    }

    /// 该面是否"朝向"点 `p`（p 在面外侧）。
    ///
    /// 用距离符号判定：p 在面外 ⇔ n · (p - va) > 0 ⇔ n · p - distance > 0。
    fn faces_toward(&self, p: Vec3) -> bool {
        self.normal.dot(p) - self.distance > EPS
    }
}

/// Minkowski 差 `A ⊖ B` 在 `direction` 上的支撑点。
#[inline]
fn cso_support(a: &Shape, b: &Shape, direction: Vec3) -> Vec3 {
    a.support(direction) - b.support(-direction)
}

/// EPA 主入口。
///
/// `a` / `b` 为参与重叠的两个 shape。返回 [`PenetrationInfo`]；
/// 若迭代到上限仍未收敛（数值病态），返回 `None` 由调用方决定兜底策略。
pub fn epa(a: &Shape, b: &Shape) -> Option<PenetrationInfo> {
    epa_with_outcome(a, b, &gjk_outcome(a, b))
}

/// [`epa`] 的内部实现：复用调用方已算好的 GJK 结果，避免重复跑 GJK。
pub fn epa_with_outcome(a: &Shape, b: &Shape, outcome: &GjkOutcome) -> Option<PenetrationInfo> {
    // 相交：以 GJK 终止单纯形播种。
    if matches!(outcome.result, GjkResult::Intersect) {
        if let Some(tetra) = seed_tetrahedron(a, b, &outcome.points[..outcome.size]) {
            return expand(a, b, &tetra);
        }
        // 回退（2026-12-13，真实 CI run 49173299479 实测抓出）：严格种子全部构造
        // 失败时，**GJK 自己的见证四面体**仍可直接用 —— 浅穿透下原点离边界极近，
        // `contains_origin_strict` 的余量要求无法满足，但 GJK 已判定原点在该单纯形
        // 内。这里用余量 = 0 的 [`contains_origin_inclusive`] 复核后播种。
        //
        // 安全性：`reduce_simplex` 的退化保护（见 `narrow_phase`）保证 GJK 返回
        // `Intersect` 且 `size == 4` 时该四面体**非共面**，因此不会出现「共面四面体
        // 四个面一致判不外排」的假相交种子。
        if outcome.size == 4 {
            let tetra = [
                outcome.points[0],
                outcome.points[1],
                outcome.points[2],
                outcome.points[3],
            ];
            if contains_origin_inclusive(&tetra) {
                return expand(a, b, &tetra);
            }
        }
        // 播种失败（Minkowski 差退化到低维，无法构造含原点的四面体）→ 数值病态。
        return None;
    }
    // **契约外**输入：调用方应保证 a ∩ b ≠ ∅，此处 GJK 已判分离。
    // 保留 v0.7~v0.16 的历史行为（硬编码单位四面体播种），使这一路径的输出不变。
    epa_legacy(a, b)
}

/// EPA 扩张：初始多面体为给定的四面体（顶点须 ⊆ Minkowski 差且严格包含原点）。
fn expand(a: &Shape, b: &Shape, tetra: &[Vec3; 4]) -> Option<PenetrationInfo> {
    let mut poly = Polytope {
        vertices: tetra.to_vec(),
        faces: Vec::with_capacity(MAX_FACES),
    };
    for &(x, y, z, _) in &TETRA_FACES {
        if let Some(f) = Face::new(&poly.vertices, x, y, z) {
            poly.faces.push(f);
        }
    }
    // 4 个面缺一即退化（面共线）→ 无法定义内部。
    if poly.faces.len() != 4 {
        return None;
    }

    for _ in 0..MAX_ITERATIONS {
        // 找最近面
        let closest = *poly.faces.iter().min_by(|x, y| {
            x.distance
                .partial_cmp(&y.distance)
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;

        // 沿法向 support
        let p = cso_support(a, b, closest.normal);

        // 终止判定：新点距面 < EPS
        let d = closest.normal.dot(p) - closest.distance;
        if d < EPS {
            return Some(PenetrationInfo {
                normal_a_to_b: closest.normal,
                penetration: closest.distance,
            });
        }

        // 局部重构：移除所有"朝向 p"的面，收集地平线边，添加新面
        let p_idx = poly.vertices.len();
        poly.vertices.push(p);
        let mut edges: Vec<(usize, usize)> = Vec::new();
        let mut i = 0;
        while i < poly.faces.len() {
            if poly.faces[i].faces_toward(p) {
                let f = poly.faces.remove(i);
                add_edge(&mut edges, f.indices[0], f.indices[1]);
                add_edge(&mut edges, f.indices[1], f.indices[2]);
                add_edge(&mut edges, f.indices[2], f.indices[0]);
            } else {
                i += 1;
            }
        }
        // 边按 (min, max) 去重（每条边出现 2 次 = 共享面；只保留 1 次 = 边界）
        for (a, b) in edges {
            if let Some(f) = Face::new(&poly.vertices, a, b, p_idx) {
                poly.faces.push(f);
            }
        }

        // 数值稳定性：面数 / 顶点数爆炸 → 终止
        if poly.faces.len() > MAX_FACES || poly.vertices.len() > MAX_VERTS {
            return Some(PenetrationInfo {
                normal_a_to_b: closest.normal,
                penetration: closest.distance,
            });
        }
    }

    // 迭代上限：保守返回最近面
    let closest = poly.faces.iter().min_by(|x, y| {
        x.distance
            .partial_cmp(&y.distance)
            .unwrap_or(std::cmp::Ordering::Equal)
    })?;
    Some(PenetrationInfo {
        normal_a_to_b: closest.normal,
        penetration: closest.distance,
    })
}

/// 播种时的候选初始支撑方向（仅在 GJK 单纯形不可用时作为重建的起点）。
const SEED_DIRECTIONS: [Vec3; 6] = [
    Vec3::new(1.0, 0.0, 0.0),
    Vec3::new(0.0, 1.0, 0.0),
    Vec3::new(0.0, 0.0, 1.0),
    Vec3::new(-1.0, 0.0, 0.0),
    Vec3::new(0.0, -1.0, 0.0),
    Vec3::new(0.0, 0.0, -1.0),
];

/// 由 GJK 终止单纯形构造**严格包含原点**的初始四面体。
///
/// 顶点全部取自 Minkowski 差 `A ⊖ B`（EPA 的必要前提）。单纯形可能不足 4 点
/// —— 球心共线于某轴时 GJK 会终止在"原点严格位于两点连线上"的线段上
/// （见 `narrow_phase::closest_on_segment` 的线段内部解）—— 此时需要补点。
///
/// **单纯形退化时不能靠补点修复**：若原点在两点的连线上，则原点的重心坐标里
/// 新增顶点的权重必为 0（`conv{a, b, w₁, w₂}` 的任何含原点的表示都把权重压在
/// `a`/`b` 张成的直线上），补多少点都只能让原点落在边界上。因此这里改为
/// **丢掉除见证点外的顶点，从支撑点重建**。
///
/// 每次构造都用 [`contains_origin_strict`] 精确验证，不满足就换下一个候选 ——
/// 判定是精确几何检查，不是容差拟合。返回 `None` 表示 Minkowski 差退化到低维
/// （如零半径球），无法构造合法初始多面体。
fn seed_tetrahedron(a: &Shape, b: &Shape, seed: &[Vec3]) -> Option<[Vec3; 4]> {
    let mut full: Vec<Vec3> = Vec::with_capacity(4);
    for &p in seed {
        if !full.iter().any(|q| (*q - p).length_squared() <= EPS * EPS) {
            full.push(p);
        }
        if full.len() == 4 {
            break;
        }
    }
    if full.is_empty() {
        return None;
    }

    // 候选种子，按"最可能正确"排序：完整单纯形 → 仅见证点 → 固定方向的支撑点。
    let mut candidates: Vec<Vec<Vec3>> = vec![full.clone(), vec![full[0]]];
    for d in SEED_DIRECTIONS {
        candidates.push(vec![cso_support(a, b, d)]);
    }

    for base in candidates {
        for basis in 0..2 {
            let mut candidate = base.clone();
            if !grow_to_tetrahedron(a, b, &mut candidate, basis) {
                continue;
            }
            let ok = contains_origin_strict(&candidate);
            if ok {
                return Some([candidate[0], candidate[1], candidate[2], candidate[3]]);
            }
        }
    }
    None
}

/// 把单纯形补足到 4 个互异顶点；返回是否成功。
fn grow_to_tetrahedron(a: &Shape, b: &Shape, pts: &mut Vec<Vec3>, try_idx: usize) -> bool {
    while pts.len() < 4 {
        let Some(d) = expansion_direction(pts, try_idx) else {
            return false;
        };
        let mut added = false;
        for cand in [d, -d] {
            let w = cso_support(a, b, cand);
            if pts.iter().any(|q| (*q - w).length_squared() <= EPS * EPS) {
                continue;
            }
            pts.push(w);
            added = true;
            break;
        }
        if !added {
            return false;
        }
    }
    true
}

/// 当前单纯形仿射包络的正交方向（用于取支撑点补点）。
///
/// - 1 点：与该点不平行的方向；
/// - 2 点：垂直于两点连线；
/// - 3 点：三角形面法向，且取**与原点同侧**的一侧 —— 新顶点必须落在原点所在
///   那一侧，四面体的内部才是"底面与顶点之间"那块，原点才可能在内部
///   （取对侧会把原点整个排除在四面体之外）。
fn expansion_direction(pts: &[Vec3], try_idx: usize) -> Option<Vec3> {
    match pts.len() {
        1 => perpendicular_to(pts[0], try_idx),
        2 => {
            let ab = pts[1] - pts[0];
            if ab.length_squared() <= EPS * EPS {
                return None;
            }
            perpendicular_to(ab, try_idx)
        }
        3 => {
            let ab = pts[1] - pts[0];
            let ac = pts[2] - pts[0];
            let n = ab.cross(ac);
            if n.length_squared() <= EPS * EPS {
                return None;
            }
            let n = n.normalize();
            // 原点在 +n 侧 → 取 +n；否则取 −n（与原点同侧）。
            Some(if n.dot(Vec3::ZERO - pts[0]) > 0.0 {
                n
            } else {
                -n
            })
        }
        _ => None,
    }
}

/// 与 `v` 垂直的单位向量；`try_idx` 在该正交平面内选取两个正交基之一。
///
/// `v` 必须非零。`v` 恰与坐标轴平行时退化为返回 `None`（调用方换基重试）。
fn perpendicular_to(v: Vec3, try_idx: usize) -> Option<Vec3> {
    if v.length_squared() <= EPS * EPS {
        return None;
    }
    let v = v.normalize();
    // 取与 v 最不平行的坐标轴（避免去投影后塌成零向量）。
    let mut axis = Vec3::X;
    let mut best = v.x.abs();
    if v.y.abs() < best {
        best = v.y.abs();
        axis = Vec3::Y;
    }
    if v.z.abs() < best {
        axis = Vec3::Z;
    }
    let e1 = axis - v * axis.dot(v);
    if e1.length_squared() <= EPS * EPS {
        return None;
    }
    let e1 = e1.normalize();
    if try_idx == 0 {
        Some(e1)
    } else {
        Some(v.cross(e1))
    }
}

/// 四面体是否**严格**包含原点（原点落在每个面的内侧且留有余量）。
fn contains_origin_strict(pts: &[Vec3]) -> bool {
    contains_origin_with_rel_tol(pts, SEED_CONTAIN_REL_EPS)
}

/// 四面体是否包含原点，**允许原点贴在面上**（余量 = 0）。
///
/// 浅穿透时原点离 Minkowski 差边界极近，[`contains_origin_strict`] 的余量要求
/// 无法满足（2026-12-13 真实 CI run 49173299479 实测：穿透 `0.0555` 时原点距
/// face 0 仅 `2.48e-4`，而 `tol = 1e-4 × scale ≈ 3.5e-4`），但那并不代表种子
/// 非法。本判定只作为「严格种子全部构造失败」后的回退门槛。
fn contains_origin_inclusive(pts: &[Vec3]) -> bool {
    contains_origin_with_rel_tol(pts, 0.0)
}

/// [`contains_origin_strict`] / [`contains_origin_inclusive`] 的共同实现：
/// `rel_tol` 是相对 `scale`（最长边）的内侧余量。
fn contains_origin_with_rel_tol(pts: &[Vec3], rel_tol: f32) -> bool {
    let quad = [pts[0], pts[1], pts[2], pts[3]];
    let mut scale = 0.0f32;
    for i in 0..4 {
        for j in (i + 1)..4 {
            scale = scale.max((quad[i] - quad[j]).length());
        }
    }
    if !scale.is_finite() || scale <= 0.0 {
        return false;
    }
    let tol = rel_tol * scale;
    for &(i, j, k, opp) in &TETRA_FACES {
        let raw = (quad[j] - quad[i]).cross(quad[k] - quad[i]);
        if raw.length() <= EPS {
            // 面退化（共线）→ 无内部可言。
            return false;
        }
        let n = raw.normalize();
        // 朝外 = 背离对面顶点
        let n = if n.dot(quad[opp] - quad[i]) > 0.0 {
            -n
        } else {
            n
        };
        // 内部点满足 n · (x - quad[i]) < 0；要求严格小于 -tol。
        if n.dot(Vec3::ZERO - quad[i]) > -tol {
            return false;
        }
    }
    true
}

/// v0.7~v0.16 的历史播种：硬编码单位四面体。
///
/// **仅供契约外输入**（`epa` 被调用时两 shape 实际分离）使用，以保持该路径输出
/// 不变。相交输入走 [`seed_tetrahedron`]，不再经过这里。
fn epa_legacy(a: &Shape, b: &Shape) -> Option<PenetrationInfo> {
    let mut poly = Polytope {
        vertices: vec![
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(0.0, 0.0, 0.0),
        ],
        faces: Vec::with_capacity(MAX_FACES),
    };
    // 顶点序：0(1,0,0), 1(0,1,0), 2(0,0,1), 3(0,0,0)
    // 面：0-1-2, 0-3-1, 0-2-3, 1-3-2
    let candidates = [[0usize, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]];
    for [a, b, c] in candidates {
        if let Some(f) = Face::new(&poly.vertices, a, b, c) {
            poly.faces.push(f);
        }
    }
    if poly.faces.is_empty() {
        return None;
    }
    for _ in 0..MAX_ITERATIONS {
        let closest = *poly.faces.iter().min_by(|x, y| {
            x.distance
                .partial_cmp(&y.distance)
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;
        let p = a.support(closest.normal) - b.support(-closest.normal);
        let d = closest.normal.dot(p) - closest.distance;
        if d < EPS {
            return Some(PenetrationInfo {
                normal_a_to_b: closest.normal,
                penetration: closest.distance,
            });
        }
        let p_idx = poly.vertices.len();
        poly.vertices.push(p);
        let mut edges: Vec<(usize, usize)> = Vec::new();
        let mut i = 0;
        while i < poly.faces.len() {
            if poly.faces[i].faces_toward(p) {
                let f = poly.faces.remove(i);
                add_edge(&mut edges, f.indices[0], f.indices[1]);
                add_edge(&mut edges, f.indices[1], f.indices[2]);
                add_edge(&mut edges, f.indices[2], f.indices[0]);
            } else {
                i += 1;
            }
        }
        for (a, b) in edges {
            if let Some(f) = Face::new(&poly.vertices, a, b, p_idx) {
                poly.faces.push(f);
            }
        }
        if poly.faces.len() > MAX_FACES || poly.vertices.len() > MAX_VERTS {
            return Some(PenetrationInfo {
                normal_a_to_b: closest.normal,
                penetration: closest.distance,
            });
        }
    }
    let closest = poly.faces.iter().min_by(|x, y| {
        x.distance
            .partial_cmp(&y.distance)
            .unwrap_or(std::cmp::Ordering::Equal)
    })?;
    Some(PenetrationInfo {
        normal_a_to_b: closest.normal,
        penetration: closest.distance,
    })
}

/// 边合并：若 `edges` 已含 `{a, b}`（顺序无关）则移除（共享边 = 内部，非边界），
/// 否则按 `a, b` 原序添加 —— **原序**用于新面 `(a, b, p_idx)` 的 CCW 朝向构造。
fn add_edge(edges: &mut Vec<(usize, usize)>, a: usize, b: usize) {
    let key = if a < b { (a, b) } else { (b, a) };
    if let Some(pos) = edges
        .iter()
        .position(|&e| if e.0 < e.1 { e } else { (e.1, e.0) } == key)
    {
        edges.remove(pos);
    } else {
        edges.push((a, b));
    }
}
