//! 精筛（narrow phase）：GJK 距离 / 相交判定。
//!
//! 依据 `GVPE-DOC-06`（06_collision_design.md）§6.3：
//! - **SAT** 为 MVP Box-Box / Box-Plane / Sphere-Box 主选；
//! - **GJK** 保留给凸包（post-MVP）。
//!
//! **v0.7 实现选择**（与 design doc MVP 选型偏差，详见 crate 根 `KNOWN_GAPS`）：
//! brief 显式要求 GJK + EPA，本 crate 优先落地 GJK 通用路径
//! （适用 Sphere / Box / ConvexHull），SAT 留 v0.8 补全。
//!
//! ## 算法
//!
//! GJK 通过 **Minkowski difference** `C = A ⊖ B` 在原点处是否包含原点判定相交。
//! 维护一个 ≤ 4 顶点的 **simplex**，迭代逼近原点：
//! 1. 取初始搜索方向 `d = b.center - a.center`；
//! 2. 单纯形加入 `support_C(d) = support_A(d) - support_B(-d)`；
//! 3. 用 "closest point to origin in simplex" 算法求最近点 `v` 与其支撑子集；
//! 4. 原点在 simplex 内 → 相交；否则 `v` 给出最近距离 + 法向；
//! 5. 把 simplex **缩减**到支撑 `v` 的子集，重复 2-4。
//!
//! ### 2026-12-10 重写（商业化收口）
//!
//! 本实现此前用「voronoi 区域分类 + 未归一搜索方向」的自写变体，存在三处**会判错**
//! 的缺陷（2026-12-03 对抗审查实测，见 `docs/07_traceability/5D_TUNING_REPORT.md`
//! §11.3 / §12）：
//!
//! | 缺陷 | 后果 |
//! |---|---|
//! | 四面体只检查 3 个面（漏 `BCD`） | 原点在 `BCD` 面外侧时误判「相交」 |
//! | 面法向不按对顶点归一朝向 | 四面体绕向一变，区域分类整体反向 |
//! | 终止判据用未归一的 `direction` 长度当距离 | `do_line` 的方向被放大 `|ab|²` 倍 ⇒ 报出的 `distance` 不是真实最近距离；且可能提前终止报「分离」 |
//!
//! 现改为 **标准 closest-point 公式**（Christer Ericson, *Real-Time Collision
//! Detection*, §5.1.2 / §5.1.5 / §5.1.6）：
//!
//! - 线段 / 三角形 / 四面体都用**显式最近点** `v`（不再是「方向向量」）；
//! - 四面体**逐面**用「原点与对顶点是否分处平面两侧」判定原点是否在面外侧，
//!   朝向由对顶点决定，**不依赖顶点绕向**；
//! - 终止判据是标准进展量 `|v|² - w·v`（`w` = 新 support 点），无进展即分离，
//!   距离取 `|v|`。
//!
//! ## 数值稳定性
//!
//! - 所有浮点比较给 `eps = 1e-6` 容差；
//! - 退化单纯形（点重合 / 共线 / 共面）由 closest-point 的**除零保护 + 边回退**处理；
//! - 迭代耗尽（`MAX_ITERATIONS`）时保守返回分离（调用方应视作 numerical failure）。
//!
//! ## 契约
//!
//! `Separated` 的 `normal_a_to_b` 是**从 A 指向 B** 的单位向量：`v` 是 `A ⊖ B` 上离
//! 原点最近的点，`v = a* - b*` 即 A 相对 B 的位移方向，故 `normal_a_to_b = -v / |v|`。

use gvpe_math::Vec3;

use crate::shape::Shape;

/// 数值容差（法向、点重合判定）。
const EPS: f32 = 1e-6;

/// 四面体退化判定的**相对**阈值：`(|6V|) / (|e1|·|e2|·|e3|)` 低于它即视为共面。
///
/// 该比值是无量纲的「体积相对尺度」。实测共面样本为 `1.87e-10`，真四面体样本为
/// `2.2e-2`，中间隔着 8 个数量级，取 `1e-6` 两侧都留足余量。判为退化时
/// `reduce_simplex` 不再使用「原点在内」判定（见该函数注释）。
const TETRA_DEGENERATE_REL_EPS: f32 = 1e-6;

/// GJK 收敛最大迭代次数（防退化输入死循环）。
const MAX_ITERATIONS: usize = 64;

/// GJK 输出：分离或相交。
///
/// - `Separated { distance, normal_a_to_b }`：两 shape 不相交；`distance` 为
///   表面最近距离（>= `EPS`），`normal_a_to_b` 为从 A 指向 B 的单位法向。
/// - `Intersect`：两 shape 重叠（GJK 终止于原点落在 simplex 内）；
///   调用方应转入 [`crate::epa::epa`] 计算穿透深度。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GjkResult {
    /// 两 shape 分离。
    Separated {
        /// 表面最近距离（> 0）。
        distance: f32,
        /// 从 A 指向 B 的单位法向。
        normal_a_to_b: Vec3,
    },
    /// 两 shape 重叠。
    Intersect,
}

/// 内部 simplex 状态（≤ 4 顶点）。
///
/// 顶点按添加顺序存于固定 buffer；`size` 为当前顶点数（1..=4）。
/// 每次迭代后被**缩减**为「支撑当前最近点」的子集（Ericson §5.1）。
#[derive(Clone, Copy, Debug)]
struct Simplex {
    /// simplex 顶点。
    points: [Vec3; 4],
    /// 当前顶点数。
    size: usize,
}

impl Simplex {
    /// 空 simplex。
    const fn new() -> Self {
        Self {
            points: [Vec3::ZERO; 4],
            size: 0,
        }
    }

    /// 推入新点；返回旧 size。
    fn push(&mut self, p: Vec3) -> usize {
        self.points[self.size] = p;
        self.size += 1;
        self.size - 1
    }

    /// 用 `src` 中被 `mask` 选中的点重建 simplex（保持 `src` 的相对顺序）。
    ///
    /// `mask` 的第 `i` 位为 1 表示保留 `src[i]`；至少保留 1 个点。
    fn retain(&mut self, src: &[Vec3], mask: u8) {
        let mut n = 0usize;
        for (i, p) in src.iter().enumerate() {
            if mask & (1 << i) != 0 && n < 4 {
                self.points[n] = *p;
                n += 1;
            }
        }
        self.size = n;
    }
}

/// Minkowski difference support: `support_A(d) - support_B(-d)`。
#[inline]
fn support(a: &Shape, b: &Shape, direction: Vec3) -> Vec3 {
    a.support(direction) - b.support(-direction)
}

/// GJK 主入口。
///
/// 返回 [`GjkResult`]：`Separated` 时 `normal_a_to_b` 指向 B，`distance` >= `EPS`；
/// `Intersect` 时调用方应转 EPA。
pub fn gjk(a: &Shape, b: &Shape) -> GjkResult {
    gjk_outcome(a, b).result
}

/// GJK 结果 + 终止单纯形（供 EPA 构造初始多面体）。
///
/// 单纯形顶点是 **Minkowski 差** `A ⊖ B` 上的点（`support_A(d) - support_B(-d)`），
/// 且在 `Intersect` 时按构造包含原点 —— 这正是 EPA 初始多面体所需的前提。
/// `size` 是有效顶点数（1..=4）。
#[derive(Clone, Copy, Debug)]
pub struct GjkOutcome {
    /// 距离 / 相交判定结果。
    pub result: GjkResult,
    /// 终止单纯形顶点（仅前 `size` 个有效）。
    pub points: [Vec3; 4],
    /// 有效顶点数。
    pub size: usize,
}

/// [`gjk`] 的内部实现：额外带回终止单纯形。
///
/// 本函数是 [`gjk`] 的唯一实现体；[`gjk`] 只取 `.result`，因此两者输出逐位一致。
pub fn gjk_outcome(a: &Shape, b: &Shape) -> GjkOutcome {
    // 初始方向：A 中心 → B 中心。两中心重合时退化为 +X 方向。
    let a_center = shape_center(a);
    let b_center = shape_center(b);
    let initial_dir = (b_center - a_center).normalize();
    let dir = if initial_dir == Vec3::ZERO {
        Vec3::X
    } else {
        initial_dir
    };

    let mut simplex = Simplex::new();
    let first = support(a, b, dir);
    simplex.push(first);
    // `v`：当前 simplex 上离原点**最近**的点（标准 GJK 状态量）。
    let mut v = first;

    for _ in 0..MAX_ITERATIONS {
        let v_len_sq = v.dot(v);
        if v_len_sq <= EPS * EPS {
            // 原点落在 simplex 上 → 相交。
            return outcome(GjkResult::Intersect, &simplex);
        }

        // 朝原点方向取新 support 点。
        let w = support(a, b, -v);

        // 进展量：`(v - w)·v = |v|² - w·v`。新点若不能把最近点推近原点
        // （改善量 ≤ EPS·|v|），说明 Minkowski 差上离原点最近的点就是 `v`
        // ⇒ 分离，距离 = |v|。
        let progress = v_len_sq - w.dot(v);
        if progress <= EPS * v_len_sq.sqrt() {
            return outcome(separated_from_closest(v), &simplex);
        }

        // 去重：support 退化到已有点 ⇒ 搜索无进展。
        if simplex.points[..simplex.size]
            .iter()
            .any(|p| (*p - w).length_squared() <= EPS * EPS)
        {
            return outcome(separated_from_closest(v), &simplex);
        }

        // 理论上不可达：`reduce_simplex` 之后 size ≤ 3（原点在四面体内时已提前
        // 返回）。这里只是**绝不让热路径 panic** 的防御。
        if simplex.size >= 4 {
            return outcome(separated_from_closest(v), &simplex);
        }

        simplex.push(w);

        // 求 simplex 上离原点最近的点，并把 simplex 缩减到支撑它的子集。
        let (closest, inside) = reduce_simplex(&mut simplex);
        if inside {
            return outcome(GjkResult::Intersect, &simplex);
        }
        v = closest;
    }

    // 达到迭代上限：保守返回分离（避免误报 overlap；调用方应视作 numerical failure）。
    outcome(separated_from_closest(v), &simplex)
}

/// 打包结果 + 当前单纯形快照。
#[inline]
fn outcome(result: GjkResult, simplex: &Simplex) -> GjkOutcome {
    GjkOutcome {
        result,
        points: simplex.points,
        size: simplex.size,
    }
}

/// 由最近点 `v` 构造 `Separated` 结果（`distance = |v|`）。
///
/// `v` 是 `A ⊖ B` 上离原点最近的点：`v = a* - b*`，即 A 相对 B 的位移方向，
/// 因此**从 A 指向 B** 的法向是 `-v / |v|`。
#[inline]
fn separated_from_closest(v: Vec3) -> GjkResult {
    let dist = v.length();
    if dist <= EPS {
        // 最近点即原点 → 退化（贴合）→ 判相交（防止「零距离」假报分离）。
        GjkResult::Intersect
    } else {
        GjkResult::Separated {
            distance: dist,
            normal_a_to_b: -v / dist,
        }
    }
}

/// 求形状中心（仅用于初始方向估计，不影响算法正确性）。
fn shape_center(s: &Shape) -> Vec3 {
    match s {
        // Sphere / Box 中心字段同名，合并分支。
        Shape::Sphere { center, .. } | Shape::Box { center, .. } => *center,
        Shape::ConvexHull { points } => {
            // 凸包中心 = 顶点均值（粗略；GJK 仅用作初始方向估计）
            if points.is_empty() {
                Vec3::ZERO
            } else {
                let mut sum = Vec3::ZERO;
                for p in points {
                    sum = sum + *p;
                }
                sum / (points.len() as f32)
            }
        }
    }
}

/// 把 simplex 缩减为「支撑最近点」的子集，返回 `(最近点, 原点是否在 simplex 内)`。
///
/// 纯 closest-point 求解（Ericson §5.1），**不依赖顶点绕向**：
/// - size = 1：最近点即该点；
/// - size = 2：线段最近点（§5.1.2）；
/// - size = 3：三角形最近点（§5.1.5），返回重心区域对应的支撑子集；
/// - size = 4：四面体（§5.1.6）—— 逐面判定原点是否在面外侧，在外侧的面里取
///   最近点；四个面都不外排 ⇒ 原点在四面体内。
fn reduce_simplex(simplex: &mut Simplex) -> (Vec3, bool) {
    let pts = simplex.points;
    match simplex.size {
        1 => (pts[0], false),
        2 => {
            let src = [pts[0], pts[1]];
            let (closest, mask) = closest_on_segment(src[0], src[1]);
            simplex.retain(&src, mask);
            (closest, false)
        }
        3 => {
            let src = [pts[0], pts[1], pts[2]];
            let (closest, mask) = closest_on_triangle(src[0], src[1], src[2]);
            simplex.retain(&src, mask);
            (closest, false)
        }
        4 => {
            // 退化保护（2026-12-13，真实 CI run 49173299479 实测抓出）：
            // 四点**共面**时，「原点是否在四面体内」无定义 —— 对顶点 `d` 也在该平面上，
            // `origin_outside_of_plane` 的 `sign_d ≈ 0`，于是 `sign_origin * sign_d ≈ 0`
            // 不满足 `< 0`，四个面**一致判「不外排」**，直接落到 `None` 分支误报
            // `Intersect`。实测该 case 的 `|6V| / (|e1||e2||e3|) = 1.87e-10`。
            //
            // 退化时**不**使用「原点在内」判定，改为在四个三角面上取最近点：
            // 原点若真在 Minkowski 差内（最近点 ≈ 0），下一轮 `v_len_sq <= EPS²`
            // 会正确判相交；否则继续迭代收敛到分离。方向保守，不产生假相交。
            let e1 = pts[1] - pts[0];
            let e2 = pts[2] - pts[0];
            let e3 = pts[3] - pts[0];
            let six_v = e1.dot(e2.cross(e3));
            let scale = e1.length() * e2.length() * e3.length();
            let degenerate = scale <= 0.0 || six_v.abs() <= TETRA_DEGENERATE_REL_EPS * scale;

            let mut best = Vec3::ZERO;
            let mut best_len_sq = f32::INFINITY;
            let mut best_face: Option<(usize, u8)> = None;

            for (face_idx, tri) in TETRA_FACE_TRIS.iter().enumerate() {
                let pa = pts[tri[0]];
                let pb = pts[tri[1]];
                let pc = pts[tri[2]];
                let pd = pts[TETRA_FACE_OPP[face_idx]];
                // 退化四面体上每个面都无法把原点「排在外面」（对顶点共面），
                // 因此跳过平面判定，一律参与最近点比较。
                if !degenerate && !origin_outside_of_plane(pa, pb, pc, pd) {
                    continue;
                }
                let (q, mask) = closest_on_triangle(pa, pb, pc);
                let q_len_sq = q.dot(q);
                if q_len_sq < best_len_sq {
                    best_len_sq = q_len_sq;
                    best = q;
                    best_face = Some((face_idx, mask));
                }
            }

            match best_face {
                // 至少一个面把原点排在外面（或四面体退化）→ 最近点在该面的支撑子集上。
                Some((face_idx, mask)) => {
                    let tri = TETRA_FACE_TRIS[face_idx];
                    let src = [pts[tri[0]], pts[tri[1]], pts[tri[2]]];
                    simplex.retain(&src, mask);
                    (best, false)
                }
                // 四个面都不外排 ⇒ 原点在四面体内（含边界）。
                None => (Vec3::ZERO, true),
            }
        }
        _ => (Vec3::ZERO, false),
    }
}

/// 四面体的 4 个面（三角形顶点索引）。
const TETRA_FACE_TRIS: [[usize; 3]; 4] = [[0, 1, 2], [0, 2, 3], [0, 3, 1], [1, 3, 2]];

/// 与 [`TETRA_FACE_TRIS`] 一一对应的「对顶点」索引（决定面的朝外方向）。
const TETRA_FACE_OPP: [usize; 4] = [3, 1, 2, 0];

/// 原点是否在三角形 `abc` 所在平面的**外侧**（相对对顶点 `d`）。
///
/// 判据（Ericson `PointOutsideOfPlane`）：原点与对顶点 `d` 分处平面两侧。
/// 朝向由 `d` 决定，**不依赖 `abc` 的绕向** —— 这正是旧实现判错的根因之一。
fn origin_outside_of_plane(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> bool {
    let n = (b - a).cross(c - a);
    let sign_origin = (-a).dot(n);
    let sign_d = (d - a).dot(n);
    sign_origin * sign_d < 0.0
}

/// 线段 `ab` 上离原点最近的点 + 支撑子集掩码（bit0 = a，bit1 = b）。
fn closest_on_segment(a: Vec3, b: Vec3) -> (Vec3, u8) {
    let ab = b - a;
    let ab_len_sq = ab.dot(ab);
    if ab_len_sq <= EPS * EPS {
        // 退化：两点重合。
        return (a, 0b01);
    }
    let t = (-a).dot(ab) / ab_len_sq;
    if t <= 0.0 {
        (a, 0b01)
    } else if t >= 1.0 {
        (b, 0b10)
    } else {
        (a + ab * t, 0b11)
    }
}

/// 三角形 `abc` 上离原点最近的点 + 支撑子集掩码（bit0 = a，bit1 = b，bit2 = c）。
///
/// 区域分类按 Ericson §5.1.5 的重心坐标判据；每个分支都带**除零保护**，
/// 退化（共线 / 重合）时回退到「三条边里最近的」。
fn closest_on_triangle(a: Vec3, b: Vec3, c: Vec3) -> (Vec3, u8) {
    let ab = b - a;
    let ac = c - a;
    let ap = -a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        // 顶点 A 区域。
        return (a, 0b001);
    }

    let bp = -b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        // 顶点 B 区域。
        return (b, 0b010);
    }

    let vc = d3.mul_add(-d2, d1 * d4);
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        // 边 AB 区域。
        let den = d1 - d3;
        if den > 0.0 {
            let v = d1 / den;
            return (a + ab * v, 0b011);
        }
        return (a, 0b001);
    }

    let cp = -c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        // 顶点 C 区域。
        return (c, 0b100);
    }

    let vb = d1.mul_add(-d6, d5 * d2);
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        // 边 AC 区域。
        let den = d2 - d6;
        if den > 0.0 {
            let w = d2 / den;
            return (a + ac * w, 0b101);
        }
        return (a, 0b001);
    }

    let va = d5.mul_add(-d4, d3 * d6);
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        // 边 BC 区域。
        let den = (d4 - d3) + (d5 - d6);
        if den > 0.0 {
            let w = (d4 - d3) / den;
            return (b + (c - b) * w, 0b110);
        }
        return (b, 0b010);
    }

    let denom = va + vb + vc;
    if denom.abs() <= EPS * EPS {
        // 退化三角形（共线 / 重合）：面区域的重心坐标无定义 → 回退到三条边。
        return closest_on_triangle_degenerate(a, b, c);
    }
    let inv = 1.0 / denom;
    let v = vb * inv;
    let w = vc * inv;
    let face = a + ab * v + ac * w;

    // 数值保护（2026-12-10 守护用例实测抓出）：**近**退化三角形上（分母极小但未
    // 触发上面的阈值），重心坐标会跑出 [0, 1]，面区域的解落在三角形**外**，可能
    // 比边上的最近点更远 —— 那就不是「最近点」。三角形上离原点最近的点必然是
    // 「面区域解」与「三条边上的最近点」里更近的那个，故两者取小。
    let (edge_q, edge_mask) = closest_on_triangle_degenerate(a, b, c);
    if face.dot(face) <= edge_q.dot(edge_q) {
        (face, 0b111)
    } else {
        (edge_q, edge_mask)
    }
}

/// 把线段掩码（bit0 / bit1 = 该线段的两个端点）翻译成三角形掩码。
fn map_segment_mask(seg_mask: u8, lo_bit: u8, hi_bit: u8) -> u8 {
    let mut out = 0u8;
    if seg_mask & 0b01 != 0 {
        out |= lo_bit;
    }
    if seg_mask & 0b10 != 0 {
        out |= hi_bit;
    }
    out
}

/// 退化三角形（共线 / 重合）的最近点：取三条边里离原点最近的那个。
fn closest_on_triangle_degenerate(a: Vec3, b: Vec3, c: Vec3) -> (Vec3, u8) {
    let (q_ab, m_ab) = closest_on_segment(a, b);
    let (q_ac, m_ac) = closest_on_segment(a, c);
    let (q_bc, m_bc) = closest_on_segment(b, c);

    let candidates = [
        (q_ab, map_segment_mask(m_ab, 0b001, 0b010)),
        (q_ac, map_segment_mask(m_ac, 0b001, 0b100)),
        (q_bc, map_segment_mask(m_bc, 0b010, 0b100)),
    ];

    let mut best = candidates[0];
    let mut best_len_sq = best.0.dot(best.0);
    for cand in candidates.iter().skip(1) {
        let len_sq = cand.0.dot(cand.0);
        if len_sq < best_len_sq {
            best_len_sq = len_sq;
            best = *cand;
        }
    }
    best
}

#[cfg(test)]
mod gjk_closest_point_tests {
    //! GJK 单纯形求解的**独立判据**回归守护（2026-12-10 重写配套）。
    //!
    //! 这些用例不重复实现里的判据，而是用**另一套公式**（重心坐标 / 暴力枚举）
    //! 交叉验证，避免「实现和测试犯同一个错」。
    use super::{closest_on_segment, closest_on_triangle, reduce_simplex, Simplex};
    use gvpe_math::Vec3;

    /// 重心坐标法：原点是否在四面体 `pa/pb/pc/pd` 内（与实现的面外侧判据无关）。
    ///
    /// 返回 `None` 表示**结论不明确**（退化体积，或某个权重落在容差带内）——
    /// 这类样本不参与断言，避免把「边界上的数值噪声」当成实现错误。
    fn origin_inside_tetra(pa: Vec3, pb: Vec3, pc: Vec3, pd: Vec3) -> Option<bool> {
        let v0 = pb - pa;
        let v1 = pc - pa;
        let v2 = pd - pa;
        let w = -pa;
        let det = v0.dot(v1.cross(v2));
        if det.abs() < 1e-6 {
            return None; // 退化（体积近 0）
        }
        let ub = w.dot(v1.cross(v2)) / det;
        let uc = v0.dot(w.cross(v2)) / det;
        let ud = v0.dot(v1.cross(w)) / det;
        let ua = 1.0 - ub - uc - ud;
        let band = 1e-3;
        if [ua, ub, uc, ud].iter().any(|x| x.abs() < band) {
            return None; // 落在边界容差带内
        }
        Some(ua > 0.0 && ub > 0.0 && uc > 0.0 && ud > 0.0)
    }

    /// 暴力枚举：单纯形（≤ 4 点）上离原点最近的点，枚举所有顶点 / 边 / 面。
    fn brute_force_closest(points: &[Vec3]) -> Vec3 {
        let mut best = points[0];
        let mut best_len_sq = best.dot(best);
        let mut consider = |q: Vec3| {
            let len_sq = q.dot(q);
            if len_sq < best_len_sq {
                best_len_sq = len_sq;
                best = q;
            }
        };
        for &p in points {
            consider(p);
        }
        for i in 0..points.len() {
            for j in (i + 1)..points.len() {
                consider(closest_on_segment(points[i], points[j]).0);
            }
        }
        if points.len() >= 3 {
            for i in 0..points.len() {
                for j in (i + 1)..points.len() {
                    for k in (j + 1)..points.len() {
                        consider(closest_on_triangle(points[i], points[j], points[k]).0);
                    }
                }
            }
        }
        best
    }

    /// 确定性伪随机（无外部依赖）。
    struct Lcg(u64);

    impl Lcg {
        fn next_unit(&mut self) -> f32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let unit = ((self.0 >> 40) as f32) / ((1u32 << 24) as f32);
            unit.mul_add(2.0, -1.0)
        }

        fn next_vec(&mut self) -> Vec3 {
            Vec3::new(self.next_unit(), self.next_unit(), self.next_unit())
        }
    }

    /// 核心守护：四面体的「原点在内」判定必须与重心坐标法一致。
    ///
    /// 旧实现只查 3 个面（漏 `BCD`）且依赖顶点绕向 —— 这条用例会直接抓出那类错误。
    #[test]
    fn tetrahedron_inside_flag_matches_barycentric_reference() {
        let mut rng = Lcg(0x5EED_1234_ABCD_0001);
        for case in 0..2000 {
            let mut simplex = Simplex::new();
            let pts = [
                rng.next_vec(),
                rng.next_vec(),
                rng.next_vec(),
                rng.next_vec(),
            ];
            for p in pts {
                simplex.push(p);
            }
            let expected_inside = origin_inside_tetra(pts[0], pts[1], pts[2], pts[3]);
            let (closest, inside) = reduce_simplex(&mut simplex);
            if let Some(expected) = expected_inside {
                assert_eq!(
                    inside, expected,
                    "case {case}: 四面体 {pts:?} 的「原点在内」判定与重心坐标法不一致"
                );
            }
            if !inside {
                // 缩减后必须仍是原单纯形的非空子集，且最近点不劣于任何顶点。
                assert!(
                    (1..=3).contains(&simplex.size),
                    "case {case}: 面外侧时 simplex 必须缩减到 1..=3 点，实测 {}",
                    simplex.size
                );
                let brute = brute_force_closest(&pts);
                assert!(
                    closest.dot(closest) <= brute.dot(brute) + 1e-5,
                    "case {case}: 最近点 {closest:?} 比暴力枚举 {brute:?} 更远"
                );
            }
        }
    }

    /// 三角形最近点必须与暴力枚举（顶点 + 三条边）一致，含共线 / 重合退化。
    #[test]
    fn triangle_closest_point_matches_brute_force_including_degenerate() {
        let mut rng = Lcg(0x5EED_1234_ABCD_0002);
        for case in 0..2000 {
            let pa = rng.next_vec();
            let pb = rng.next_vec();
            let pc = if case % 8 == 0 {
                // 强制重合。
                pa
            } else if case % 4 == 0 {
                // 强制共线：pc 落在 pa→pb 连线上。
                pa + (pb - pa) * 0.5
            } else {
                rng.next_vec()
            };
            let (closest, mask) = closest_on_triangle(pa, pb, pc);
            let brute = brute_force_closest(&[pa, pb, pc]);
            assert!(
                closest.dot(closest) <= brute.dot(brute) + 1e-5,
                "case {case}: 三角形最近点 {closest:?} 比暴力枚举 {brute:?} 更远"
            );
            assert!(mask != 0, "case {case}: 支撑子集掩码不得为空");
        }
    }

    /// 线段最近点：端点钳制 + 退化重合。
    #[test]
    fn segment_closest_point_clamps_and_handles_coincident_points() {
        let (q, mask) = closest_on_segment(Vec3::new(1.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0));
        assert_eq!(mask, 0b01, "原点在 a 侧区域应只保留 a");
        assert!((q - Vec3::new(1.0, 0.0, 0.0)).length() < 1e-6);

        let (q, mask) = closest_on_segment(Vec3::new(-1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(mask, 0b11, "原点在线段内部应保留两端点");
        assert!(q.length() < 1e-6, "原点应落在线段上，实测 {q:?}");

        let (q, mask) = closest_on_segment(Vec3::new(2.0, 2.0, 2.0), Vec3::new(2.0, 2.0, 2.0));
        assert_eq!(mask, 0b01, "重合点应退化为单点");
        assert!((q - Vec3::new(2.0, 2.0, 2.0)).length() < 1e-6);
    }

    /// 四面体**绕向无关**：把顶点顺序整体重排后，「原点在内」判定不得改变。
    #[test]
    fn tetrahedron_inside_flag_is_winding_independent() {
        let mut rng = Lcg(0x5EED_1234_ABCD_0003);
        for case in 0..500 {
            let pts = [
                rng.next_vec(),
                rng.next_vec(),
                rng.next_vec(),
                rng.next_vec(),
            ];
            let Some(expected) = origin_inside_tetra(pts[0], pts[1], pts[2], pts[3]) else {
                continue; // 边界 / 退化样本不参与绕向断言
            };

            let orders: [[usize; 4]; 3] = [[1, 0, 2, 3], [0, 2, 1, 3], [3, 2, 1, 0]];
            for order in orders {
                let mut simplex = Simplex::new();
                for &idx in &order {
                    simplex.push(pts[idx]);
                }
                let (_, inside) = reduce_simplex(&mut simplex);
                assert_eq!(
                    inside, expected,
                    "case {case}: 绕向 {order:?} 改变了「原点在内」判定（pts = {pts:?}）"
                );
            }
        }
    }
}
