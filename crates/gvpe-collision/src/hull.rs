//! 凸包**面结构**提取：点云 → 真正的凸多面体（顶点 + 三角面 + 朝外半空间）。
//!
//! ## 为什么需要这个模块
//!
//! [`crate::Shape::ConvexHull`] 是"点云 + argmax 支撑函数"的**隐式**凸包：
//! 它能回答"沿方向 `d` 最远是谁"，但**没有任何面**。没有面就没有面法向，
//! 于是 [`crate::sat_box_box`] 一类的真分离轴测试无法覆盖
//! `ConvexHull × Box`，只能回落 GJK + EPA；而 EPA 返回的是**全局**最小平移向量，
//! 对"静置"语义无用（把大盒推走往往比把小凸包顶起来更小）。
//! 面结构是后续解析窄相的**前置原语**，本模块只负责这一步，**不**被任何既有
//! 代码路径调用。
//!
//! ## 算法：增量凸包（beneath-beyond）
//!
//! 不引第三方依赖（crate 硬约束"无新依赖"），实现教科书版增量凸包：
//!
//! 1. **净化**：丢弃非有限点；按 `to_bits()` 逐位去重完全重复点。
//! 2. **初始单纯形**：取 4 个点构成体积非零的四面体（min-x 点 → 距其最远点
//!    → 距直线距离最大点 → 距该平面距离最大点），逐级判退化。
//! 3. **不变量**：`faces` 始终是 `conv(已处理点集)` 的**闭合、顶点序朝外**的三角化。
//!    初始四面体的 4 个面按内点（见下）定绕序，满足不变量。
//! 4. **增量**：逐点 `p` 插入。收集**可见面** `V = { f : n_f·p − offset_f > eps }`。
//!    - `V` 为空 ⇒ `p ∈ conv(已处理点集)`（凸包 = 所有面半空间的交），跳过。
//!    - 否则 `V` 是边界上连通拓扑圆盘（凸多面体 + 外部点的标准结论），
//!      其边界为**地平线** `H`（恰好属于一个可见面的有向边），删掉 `V`、
//!      用 `p` 与 `H` 张锥，得到 `∂conv(已处理点集 ∪ {p})`。
//! 5. **输出**：`faces` 规范排序（按顶点索引字典序，不改绕序），法向 / 截距
//!    用 `f64` 算完再降到 `f32`。
//!
//! ### 正确性论证
//!
//! - **不变量归纳**。基：四面体 4 个面构成其闭合边界，绕序由内点定出，朝外。
//!   步：设不变量对 `S` 成立。取 `p`。
//!   - 若 `V` 空，则对每个面 `f ∈ F` 有 `n_f·p ≤ offset_f`，即 `p` 落在每个
//!     面半空间内。由 `conv(S) = ∩_{f∈F} H_f`（面半空间表��� = 多面体表���，对凸包
//!     紧致有界集成立）得 `p ∈ conv(S)`，凸包不变。
//!   - 若 `V` 非空，`p ∉ conv(S)`。对凸多面体 `P` 与外点 `p`，可见面集合 `V` 在
//!     `∂P` 上连通（球面投影 `p →` 透视中心为 `p` 的可见边界），故其边界的
//!     **地平线** `H` 是单条简单闭曲线，且 `∂P \ V` 与 `p` 张锥恰好是
//!     `conv(P ∪ {p})` 的边界。删 `V` 加锥保持闭合性与朝外绕序。
//! - **零面积锥面不会出现（`eps > 0` 下自洽）**。设地平线边 `(a,b)` 属于可见面 `f`。
//!   若 `p` 与 `a,b` 共线，则 `p ∈ plane(f)`，`n_f·p − offset_f = 0 ≤ eps`，与 `f`
//!   可见矛盾。故每个锥面面积非零（代码仍保留零面积跳过作为防御）。
//! - **共面 / 共线退化**。与某面共面的外点使该面**不**可见（`0 ≤ eps`），但其
//!   相邻面可见，于是地平线经过共面面片，该面片被**重新三角化**（仍在原平面上，
//!   面积非零），凸包依然正确。全共面 / 全共线在初始单纯形阶段即被判定为退化，
//!   直接返回显式退化标记（见 `HullDegeneracy`）。
//! - **容差契约**。所有 `f64` 谓词用 `eps = 1e-6 · scale`（`scale` = 去重点集包围盒
//!   对角线长）的**绝对**容差判可见性。这意味着距离在 `eps` 之内的点被视为"在面上"。
//!   凸包因此是真凸包的**内近似**（体积偏小 ≤ 若干 `eps`），而**不是**外近似 —
//!   宁内不外：外近似会让 SAT 给出偏大的分离量。此性质由测试
//!   `hull_halfspace_contains_all_points` 与 `hull_support_tight_on_random_directions` 实测。
//!
//! ### 内点（outward 判据）
//!
//! [`ConvexHull::interior`] 取**初始四面体四个顶点的质心**。它严格位于该四面体
//! 内部，而四面体 ⊆ 最终凸包且四面体有非空内部，故质心严格位于最终凸包内部 ——
//! 这比"所有顶点的均值"更可靠（顶点均值可能落在边界面上，例如对称形状）。
//! 用它给每个面定绕序：`n = (b−a)×(c−a)`，若 `n·(q−a) > 0` 则朝内、交换 `b/c`。
//!
//! ### 确定性
//!
//! 全程无 `HashMap` / `HashSet`，排序全部发生在**显式**的整数索引键上
//! （地平线边 `[(usize, usize)]`、最终面按 `indices` 字典序），顶点顺序 =
//! 净化后的输入顺序，插入顺序按 `(距内点距离降序, 输入索引升序)` 的全序。
//! 因此同输入 ⇒ `to_bits()` 逐位相同的输出（测试 `hull_deterministic_bitwise`）。

use gvpe_math::Vec3;

/// 可见性判定的相对容差（乘以包围盒对角线长得绝对容差）。
const REL_EPS: f64 = 1e-6;

/// 凸包退化原因（显式退化标记）。
///
/// 本模块**不**用"返回空结果"表示退化，而是用 [`HullStatus`] 显式区分
/// "算不出 3D 凸包"与"算出了但输入有问题"。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HullDegeneracy {
    /// 去重后不足 4 个点（含空输入、单点、全同点）。
    TooFewPoints,
    /// 所有点共线。
    Collinear,
    /// 所有点共面（体积为 0）。
    Coplanar,
    /// 输入含 `NaN` / `±Inf`（**丢弃**非有限点并整体放弃，不产出面）。
    NonFiniteInput,
}

/// 凸包构建状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HullStatus {
    /// 成功：非退化的三维凸包。
    Full,
    /// 退化：见 [`HullDegeneracy`]。此时 `faces` 为空。
    Degenerate(HullDegeneracy),
}

/// 凸多面体的一个三角面。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HullFace {
    /// 三个顶点索引（`ConvexHull::vertices` 的下标），**朝外**绕序。
    pub indices: [usize; 3],
    /// 单位外法向。
    pub normal: Vec3,
    /// 面平面截距：面平面为 `n·x = offset`，凸包在 `n·x ≤ offset` 一侧。
    pub offset: f32,
}

/// 凸多面体（面结构）。
#[derive(Clone, Debug, PartialEq)]
pub struct ConvexHull {
    /// 凸包顶点（**原样**取自输入的 `f32` 点，逐位不变）。
    pub vertices: Vec<Vec3>,
    /// 三角面（按 `indices` 字典序排序，法向朝外）。
    pub faces: Vec<HullFace>,
    /// 凸包**内部**一点（初始四面体质心），用于法向朝外判据。
    pub interior: Vec3,
    /// 构建状态。
    pub status: HullStatus,
}

impl ConvexHull {
    /// 空壳（退化结果专用构造）。
    fn empty(status: HullStatus) -> Self {
        Self {
            vertices: Vec::new(),
            faces: Vec::new(),
            interior: Vec3::ZERO,
            status,
        }
    }

    /// 是否为非退化的三维凸包（`status == Full`）。
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.status == HullStatus::Full
    }

    /// 沿方向 `direction` 的支撑点：面结构上的 `argmax n·x`（线性扫描顶点）。
    ///
    /// `direction` 为零向量时返回 [`Vec3::ZERO`]（无定义输入，见
    /// [`crate::Shape::support`] 同款约定）。
    #[must_use]
    pub fn support(&self, direction: Vec3) -> Vec3 {
        let mut best = Vec3::ZERO;
        let mut best_dot = f32::NEG_INFINITY;
        for &p in &self.vertices {
            let d = p.dot(direction);
            if d > best_dot {
                best_dot = d;
                best = p;
            }
        }
        best
    }

    /// 散度定理体积 `V = (1/6) Σ v₀·(v₁ × v₂)`（`f64` 累加）。
    ///
    /// 面法向朝外 ⇒ 结果为正；退化（`status != Full`）返回 `0.0`。
    #[must_use]
    pub fn volume(&self) -> f64 {
        if !self.is_valid() {
            return 0.0;
        }
        let mut acc = 0.0_f64;
        for f in &self.faces {
            let a = f64v(self.vertices[f.indices[0]]);
            let b = f64v(self.vertices[f.indices[1]]);
            let c = f64v(self.vertices[f.indices[2]]);
            acc += dot(a, cross(b, c));
        }
        acc / 6.0
    }
}

/// 凸包主入口：点云 → 面结构。
///
/// **退化契约**（不 panic，均返回显式标记）：
///
/// | 输入 | `status` |
/// |---|---|
/// | 含 `NaN` / `±Inf` | `Degenerate(NonFiniteInput)`（**整体放弃**，不留部分面） |
/// | 去重后 `< 4` 点（空 / 单点 / 全同点） | `Degenerate(TooFewPoints)` |
/// | 全部共线 | `Degenerate(Collinear)` |
/// | 全部共面 | `Degenerate(Coplanar)` |
/// | 其余 | `Full` |
///
/// 完全重复点按 `to_bits()` 逐位去重（保留首次出现位置），**不算退化**。
#[must_use]
pub fn convex_hull(points: &[Vec3]) -> ConvexHull {
    let (verts, degeneracy) = sanitize(points);
    if let Some(d) = degeneracy {
        return ConvexHull::empty(HullStatus::Degenerate(d));
    }
    if verts.len() < 4 {
        return ConvexHull::empty(HullStatus::Degenerate(HullDegeneracy::TooFewPoints));
    }
    build(&verts)
}

/// 净化：非有限检查 + 逐位去重。
///
/// 返回 `(去重点集, Some(退化原因))` 或 `(去重点集, None)`。
fn sanitize(points: &[Vec3]) -> (Vec<Vec3>, Option<HullDegeneracy>) {
    let mut out: Vec<Vec3> = Vec::with_capacity(points.len());
    let mut degenerate: Option<HullDegeneracy> = None;
    for &p in points {
        if !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite()) {
            degenerate = Some(HullDegeneracy::NonFiniteInput);
            continue;
        }
        let bits = (p.x.to_bits(), p.y.to_bits(), p.z.to_bits());
        let dup = out
            .iter()
            .any(|q| (q.x.to_bits(), q.y.to_bits(), q.z.to_bits()) == bits);
        if !dup {
            out.push(p);
        }
    }
    (out, degenerate)
}

/// 包围盒对角线长（`f64`），用作尺度基准。
fn bbox_scale(verts: &[Vec3]) -> f64 {
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    for &v in verts {
        let c = [f64v(v).0, f64v(v).1, f64v(v).2];
        for k in 0..3 {
            lo[k] = lo[k].min(c[k]);
            hi[k] = hi[k].max(c[k]);
        }
    }
    norm((hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2])).max(f64::MIN_POSITIVE)
}

/// 选初始四面体：min-x 点、距其最远点、距该直线最远点、距该平面最远点。
///
/// 逐级用面积 / 体积阈值判退化；`min-x` 用 `(x, y, z, 输入索引)` 全序挑选，
/// 保证同一输入的选择唯一（确定性）。
fn initial_tetra(verts: &[Vec3], eps: f64) -> Result<[usize; 4], HullDegeneracy> {
    let a = arg_min_lex_x(verts);
    let b = arg_max_dist(verts, a);
    if dist2(verts, a, b) <= eps * eps {
        return Err(HullDegeneracy::TooFewPoints);
    }
    let ab = sub(f64v(verts[b]), f64v(verts[a]));
    let c = arg_max_area(verts, a, b);
    let ac = sub(f64v(verts[c]), f64v(verts[a]));
    if norm(cross(ab, ac)) <= eps * eps {
        return Err(HullDegeneracy::Collinear);
    }
    let base = cross(ab, ac);
    let d = arg_max_volume(verts, a, base);
    if dot(base, sub(f64v(verts[d]), f64v(verts[a]))).abs() <= eps * eps * eps {
        return Err(HullDegeneracy::Coplanar);
    }
    Ok([a, b, c, d])
}

/// `(x, y, z, 索引)` 全序最小的点。
fn arg_min_lex_x(verts: &[Vec3]) -> usize {
    let mut best = 0;
    let mut best_key = (f64v(verts[0]).0, f64v(verts[0]).1, f64v(verts[0]).2);
    for (i, &v) in verts.iter().enumerate().skip(1) {
        let c = f64v(v);
        if (c.0, c.1, c.2) < best_key {
            best_key = (c.0, c.1, c.2);
            best = i;
        }
    }
    best
}

/// 距 `p` 最远的点（`partial_cmp` on `f64`，平方距离避免开方）。
fn arg_max_dist(verts: &[Vec3], p: usize) -> usize {
    let mut best = 0;
    let mut best_d = f64::NEG_INFINITY;
    for i in 0..verts.len() {
        let d = dist2(verts, p, i);
        if d > best_d {
            best_d = d;
            best = i;
        }
    }
    best
}

/// 使三角形 `(a, b, c)` 面积最大的 `c`（按 `|(b−a)×(c−a)|`）。
fn arg_max_area(verts: &[Vec3], a: usize, b: usize) -> usize {
    let ab = sub(f64v(verts[b]), f64v(verts[a]));
    let mut best = 0;
    let mut best_d = f64::NEG_INFINITY;
    for (i, &v) in verts.iter().enumerate() {
        let d = norm(cross(ab, sub(f64v(v), f64v(verts[a]))));
        if d > best_d {
            best_d = d;
            best = i;
        }
    }
    best
}

/// 使四面体 `(a, b, c, d)` 体积最大的 `d`（按 `|(b−a)×(c−a)·(d−a)|`）。
fn arg_max_volume(verts: &[Vec3], a: usize, base: Pt) -> usize {
    let va = f64v(verts[a]);
    let mut best = 0;
    let mut best_d = f64::NEG_INFINITY;
    for (i, &v) in verts.iter().enumerate() {
        let d = dot(base, sub(f64v(v), va)).abs();
        if d > best_d {
            best_d = d;
            best = i;
        }
    }
    best
}

/// 四面体 4 个面（按内点定绕序，朝外）。
fn tetra_faces(t: [usize; 4], verts: &[Vec3], interior: Pt) -> Vec<[usize; 3]> {
    let raw = [
        [t[0], t[1], t[2]],
        [t[0], t[2], t[3]],
        [t[0], t[3], t[1]],
        [t[1], t[3], t[2]],
    ];
    raw.iter()
        .map(|f| orient_outward(verts, *f, interior))
        .collect()
}

/// 把 `(a, b, c)` 的绕序定成**朝外**（相对内点 `q`）。
fn orient_outward(verts: &[Vec3], f: [usize; 3], q: Pt) -> [usize; 3] {
    let a = f64v(verts[f[0]]);
    let n = cross(sub(f64v(verts[f[1]]), a), sub(f64v(verts[f[2]]), a));
    if dot(n, sub(q, a)) > 0.0 {
        [f[0], f[2], f[1]]
    } else {
        f
    }
}

/// 构建主循环：初始四面体 → 按全序插入其余点 → 定稿输出。
fn build(verts: &[Vec3]) -> ConvexHull {
    let eps = bbox_scale(verts) * REL_EPS;
    let tetra = match initial_tetra(verts, eps) {
        Ok(t) => t,
        Err(d) => return ConvexHull::empty(HullStatus::Degenerate(d)),
    };
    let interior = tetra_centroid(verts, tetra);
    let q = f64v(interior);
    let mut faces = tetra_faces(tetra, verts, q);
    for i in insertion_order(verts, tetra, q) {
        insert_point(verts, &mut faces, i, eps, q);
    }
    finalize(verts, faces, interior)
}

/// 初始四面体四顶点的 `f64` 质心（严格位于凸包内部）。
fn tetra_centroid(verts: &[Vec3], t: [usize; 4]) -> Vec3 {
    let mut acc = [0.0_f64; 3];
    for &i in &t {
        let c = f64v(verts[i]);
        acc[0] += c.0;
        acc[1] += c.1;
        acc[2] += c.2;
    }
    let s = 0.25_f64;
    Vec3::new(
        (acc[0] * s) as f32,
        (acc[1] * s) as f32,
        (acc[2] * s) as f32,
    )
}

/// 其余点的插入顺序：`(距内点距离降序, 输入索引升序)` 全序（`f64` 有限 ⇒ 可比较）。
fn insertion_order(verts: &[Vec3], tetra: [usize; 4], q: Pt) -> Vec<usize> {
    let mut rest: Vec<usize> = (0..verts.len()).filter(|i| !tetra.contains(i)).collect();
    let d = |i: usize| norm(sub(f64v(verts[i]), q));
    rest.sort_by(|&a, &b| {
        d(b).partial_cmp(&d(a))
            .unwrap_or(core::cmp::Ordering::Equal)
            .then_with(|| a.cmp(&b))
    });
    rest
}

/// 插入点 `p`：删可见面 + 地平线张锥。
fn insert_point(verts: &[Vec3], faces: &mut Vec<[usize; 3]>, p: usize, eps: f64, q: Pt) {
    let pv = f64v(verts[p]);
    let visible: Vec<usize> = faces
        .iter()
        .enumerate()
        .filter(|(_, &f)| is_visible(verts, f, pv, eps))
        .map(|(i, _)| i)
        .collect();
    if visible.is_empty() {
        return;
    }
    // `visible[i] == true` 表示该面要被**删除**；保留的是取反。
    let removed: Vec<bool> = {
        let mut m = vec![false; faces.len()];
        for &i in &visible {
            m[i] = true;
        }
        m
    };
    let horizon = horizon_edges(faces, &visible);
    let mut next: Vec<[usize; 3]> = faces
        .iter()
        .zip(&removed)
        .filter(|(_, &gone)| !gone)
        .map(|(f, _)| *f)
        .collect();
    for (a, b) in horizon {
        next.push(orient_outward(verts, [a, b, p], q));
    }
    *faces = next;
}

/// 可见性：`n·p − offset > eps`（`n` 由 `f` 的绕序定出，无需缓存）。
fn is_visible(verts: &[Vec3], f: [usize; 3], p: Pt, eps: f64) -> bool {
    let a = f64v(verts[f[0]]);
    let n_raw = cross(sub(f64v(verts[f[1]]), a), sub(f64v(verts[f[2]]), a));
    let len = norm(n_raw);
    if len <= 0.0 {
        return false;
    }
    let n = scale(n_raw, 1.0 / len);
    dot(n, sub(p, a)) > eps
}

/// 地平线：可见面有向边的并集中，反向边**不**在并集内的那些。
fn horizon_edges(faces: &[[usize; 3]], visible: &[usize]) -> Vec<(usize, usize)> {
    let mut edges: Vec<(usize, usize)> = Vec::with_capacity(visible.len() * 3);
    for &fi in visible {
        let f = faces[fi];
        edges.push((f[0], f[1]));
        edges.push((f[1], f[2]));
        edges.push((f[2], f[0]));
    }
    edges.sort_unstable();
    let mut horizon: Vec<(usize, usize)> = Vec::new();
    for e in &edges {
        if edges.binary_search(&(e.1, e.0)).is_err() {
            horizon.push(*e);
        }
    }
    horizon
}

/// 定稿：顶点压缩（只保留被面引用的凸包顶点）+ 法向 / 截距 + 排序。
///
/// 压缩步骤：`used[i] = true` 表示顶点 `i` 被至少一个面引用；按**升序**遍历
/// 建 `remap`，于是压缩后的顶点顺序是凸包顶点在输入中的原始相对顺序（确定性）。
fn finalize(verts: &[Vec3], mut raw: Vec<[usize; 3]>, interior: Vec3) -> ConvexHull {
    raw.sort_unstable();
    raw.dedup();
    let raw = drop_degenerate(&raw, verts);
    let (out_verts, remap) = compact_vertices(verts, &raw);
    let faces: Vec<HullFace> = raw
        .iter()
        .map(|f| {
            let idx = [remap[f[0]], remap[f[1]], remap[f[2]]];
            let a = f64v(out_verts[idx[0]]);
            let n_raw = cross(
                sub(f64v(out_verts[idx[1]]), a),
                sub(f64v(out_verts[idx[2]]), a),
            );
            let n = scale(n_raw, 1.0 / norm(n_raw));
            HullFace {
                indices: idx,
                normal: Vec3::new(n.0 as f32, n.1 as f32, n.2 as f32),
                offset: dot(n, a) as f32,
            }
        })
        .collect();
    ConvexHull {
        vertices: out_verts,
        faces,
        interior,
        status: HullStatus::Full,
    }
}

/// 剔除零面积面（数值防御；理论上 `eps > 0` 下不会出现，见模块文档）。
fn drop_degenerate(raw: &[[usize; 3]], verts: &[Vec3]) -> Vec<[usize; 3]> {
    raw.iter()
        .filter(|f| {
            let a = f64v(verts[f[0]]);
            let n_raw = cross(sub(f64v(verts[f[1]]), a), sub(f64v(verts[f[2]]), a));
            norm(n_raw) > 0.0
        })
        .copied()
        .collect()
}

/// 顶点压缩：返回 `(新顶点表, old_index → new_index 映射)`。
fn compact_vertices(verts: &[Vec3], faces: &[[usize; 3]]) -> (Vec<Vec3>, Vec<usize>) {
    let mut used = vec![false; verts.len()];
    for f in faces {
        for &i in f {
            used[i] = true;
        }
    }
    let mut remap = vec![0_usize; verts.len()];
    let mut out: Vec<Vec3> = Vec::new();
    for (i, &u) in used.iter().enumerate() {
        if u {
            remap[i] = out.len();
            out.push(verts[i]);
        }
    }
    (out, remap)
}

/// 内部 `f64` 三维点（输入仍是 `f32`，提升精度只为谓词稳定）。
type Pt = (f64, f64, f64);

/// `Vec3` → `Pt`。
fn f64v(v: Vec3) -> Pt {
    (f64::from(v.x), f64::from(v.y), f64::from(v.z))
}

/// `Pt` 相减。
fn sub(a: Pt, b: Pt) -> Pt {
    (a.0 - b.0, a.1 - b.1, a.2 - b.2)
}

/// `Pt` 叉积（`mul_add` 融合乘加，减少一次舍入）。
fn cross(a: Pt, b: Pt) -> Pt {
    (
        a.1.mul_add(b.2, -(a.2 * b.1)),
        a.2.mul_add(b.0, -(a.0 * b.2)),
        a.0.mul_add(b.1, -(a.1 * b.0)),
    )
}

/// `Pt` 点积。
fn dot(a: Pt, b: Pt) -> f64 {
    a.2.mul_add(b.2, a.1.mul_add(b.1, a.0 * b.0))
}

/// `Pt` 模长。
fn norm(a: Pt) -> f64 {
    dot(a, a).sqrt()
}

/// `Pt` 标量乘。
fn scale(a: Pt, k: f64) -> Pt {
    (a.0 * k, a.1 * k, a.2 * k)
}

/// 两点平方距离（`f64`）。
fn dist2(verts: &[Vec3], a: usize, b: usize) -> f64 {
    norm(sub(f64v(verts[a]), f64v(verts[b])))
}
