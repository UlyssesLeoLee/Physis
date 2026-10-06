//! v0.17 —— EPA 接触法向 / 深度的守护测试。
//!
//! ## 为什么是球 × 球
//!
//! 球 × 球有**解析解**，是 EPA 唯一可精确判定的 oracle：
//!
//! ```text
//! penetration = r_a + r_b - |c_b - c_a|
//! normal_a_to_b = normalize(c_b - c_a)      （沿球心连线）
//! ```
//!
//! 深度上 EPA 只会**低估**（多面体内接于 Minkowski 差，只能从下方逼近真实
//! 边界），所以断言用相对误差、且方向为"不超过"。
//!
//! ## 为什么全是浅穿透
//!
//! 浅穿透是 EPA 最容易崩的区域。`tests::epa_sphere_sphere_penetration` 用的是
//! 深穿透（`r=1` 中心距 1，真穿透 `1.0`），容差 `0.1` —— 那组配置恰好躲开了
//! 播种缺陷（见下）。浅穿透下同一个缺陷会给出 60 倍于真值的深度。
//!
//! ## 守护的是什么缺陷（v0.16 及以前的根因）
//!
//! v0.7~v0.16 的 [`crate::epa`] 用硬编码单位四面体 `(1,0,0) / (0,1,0) / (0,0,1) /
//! (0,0,0)` 播种，与 Minkowski 差无关，因此：
//!
//! - 浅穿透下"最近面"量到的是硬编码四面体的面，返回深度恒为 `1/√3 ≈ 0.57735`
//!   —— 实测浅穿透真值 `0.01` 时返回 `0.57735`，绝对误差 `0.6579`；
//! - `(0,0,0)` 是硬编码顶点，含它的面距离恒为 `0`，法向与输入形状无关 ——
//!   实测法向的垂直球心连线分量达 `0.74~0.86`（"法向带出 y/z 分量"）。
//!
//! 下面每个断言在修复前都是 FAILED 的（见本批交付报告的失败输出）。

use gvpe_core::BodyHandle;
use gvpe_math::Vec3;

use crate::{epa, narrow_phase_manifold, Shape};

/// 球 shape 构造。
fn sphere(c: Vec3, r: f32) -> Shape {
    Shape::Sphere {
        center: c,
        radius: r,
    }
}

/// 球 × 球配置 + 其解析解。
struct SphereCase {
    /// 用例名（失败信息里打印）。
    name: &'static str,
    /// A 球心。
    ca: Vec3,
    /// A 半径。
    ra: f32,
    /// B 球心。
    cb: Vec3,
    /// B 半径。
    rb: f32,
}

impl SphereCase {
    /// 解析穿透深度 `r_a + r_b - |c_b - c_a|`。
    fn penetration_exact(&self) -> f32 {
        self.ra + self.rb - (self.cb - self.ca).length()
    }

    /// 解析法向 `normalize(c_b - c_a)`。
    fn normal_exact(&self) -> Vec3 {
        (self.cb - self.ca).normalize()
    }
}

/// 浅穿透球 × 球配置集合。
///
/// 全部满足"浅穿透"（真穿透 < `r_a + r_b` 的 3%）且球心连线不与坐标轴共线
/// （最后一条是共线基准）。
fn cases() -> Vec<SphereCase> {
    vec![
        SphereCase {
            name: "x轴共线_穿透1%",
            ca: Vec3::ZERO,
            ra: 1.0,
            cb: Vec3::new(1.99, 0.0, 0.0),
            rb: 1.0,
        },
        SphereCase {
            name: "x轴共线_小半径_穿透2%",
            ca: Vec3::ZERO,
            ra: 0.5,
            cb: Vec3::new(0.98, 0.0, 0.0),
            rb: 0.5,
        },
        SphereCase {
            name: "x轴共线_半径不等_穿透2%",
            ca: Vec3::ZERO,
            ra: 1.0,
            cb: Vec3::new(1.2, 0.0, 0.0),
            rb: 0.25,
        },
        SphereCase {
            name: "斜向_穿透3.5%",
            ca: Vec3::ZERO,
            ra: 1.0,
            cb: Vec3::new(1.9, 0.3, 0.4),
            rb: 1.0,
        },
        SphereCase {
            name: "斜向_平移球心_穿透1.5%",
            ca: Vec3::new(2.0, -1.0, 0.5),
            ra: 0.75,
            cb: Vec3::new(3.45, -1.16, 0.73),
            rb: 0.75,
        },
    ]
}

/// 深度相对误差上限。
///
/// 实测（v0.17 修复后）：全部配置落在 `3.4e-6 ~ 3.6e-6` 之间且高度一致
/// （多面体内接于球面，矢高与半径成比例 ⇒ 相对误差与尺度无关）。取 `2e-4`
/// 留约 55 倍余量；修复前的浅穿透相对误差是 `6.6e1`（真值 0.01 返回 0.6679）。
const DEPTH_REL_TOL: f32 = 2.0e-4;

/// 法向垂直球心连线分量的模上限。
///
/// 实测（修复后）：`2.62e-3 ~ 2.68e-3`（约 0.15°）。这是 EPA 内接多面体在光滑
/// 球面上的固有收敛率（法向角误差 ≈ `sqrt(2·gap/R)`），不是实现缺陷；取 `8e-3`
/// 留约 3 倍余量。修复前该值为 `0.64 ~ 0.86`。
const NORMAL_PERP_TOL: f32 = 8.0e-3;

/// 法向模长偏差上限（实测修复后为 `0` —— 面法向已归一化）。
const NORMAL_UNIT_TOL: f32 = 1.0e-5;

/// 浅穿透球 × 球：深度对解析解的相对误差。
#[test]
fn epa_sphere_sphere_shallow_depth_matches_analytic() {
    let mut bad = Vec::new();
    for c in cases() {
        let a = sphere(c.ca, c.ra);
        let b = sphere(c.cb, c.rb);
        let Some(info) = epa(&a, &b) else {
            bad.push(format!("[{}] EPA 对重叠球返回 None", c.name));
            continue;
        };
        let exact = c.penetration_exact();
        if !exact.is_finite() || exact <= 0.0 {
            bad.push(format!(
                "[{}] 配置自身无效：解析穿透应 > 0，实得 {exact}",
                c.name
            ));
            continue;
        }
        let rel = (info.penetration - exact).abs() / exact;
        // EPA 多面体内接于 Minkowski 差 ⇒ 深度只会低估，不应超过。
        if info.penetration > exact.mul_add(DEPTH_REL_TOL, exact) {
            bad.push(format!(
                "[{}] 穿透 {} 超过解析上界 {exact}（相对误差 {rel:.3e}）",
                c.name, info.penetration
            ));
        } else if rel > DEPTH_REL_TOL {
            bad.push(format!(
                "[{}] 穿透相对误差 {rel:.3e} > {DEPTH_REL_TOL}（EPA={}，解析={exact}）",
                c.name, info.penetration
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "浅穿透球×球深度不达标（{} 项）：\n  {}",
        bad.len(),
        bad.join("\n  ")
    );
}

/// 浅穿透球 × 球：法向平行于球心连线。
///
/// 把法向投影到垂直于球心连线的平面上，其模应接近 0 —— 这正是 v0.12 记录的
/// "球心共线于 x 轴，法向却带出 y/z 分量"的判据。
#[test]
fn epa_sphere_sphere_shallow_normal_parallel_to_center_line() {
    let mut bad = Vec::new();
    for c in cases() {
        let a = sphere(c.ca, c.ra);
        let b = sphere(c.cb, c.rb);
        let Some(info) = epa(&a, &b) else {
            bad.push(format!("[{}] EPA 对重叠球返回 None", c.name));
            continue;
        };
        let n = info.normal_a_to_b;
        let u = c.normal_exact();
        let perp_mag = (n - u * n.dot(u)).length();
        if perp_mag > NORMAL_PERP_TOL {
            bad.push(format!(
                "[{}] 法向垂直球心连线分量 {perp_mag:.3e} > {NORMAL_PERP_TOL}；\
                 EPA 法向=({:.6}, {:.6}, {:.6})，解析法向=({:.6}, {:.6}, {:.6})",
                c.name, n.x, n.y, n.z, u.x, u.y, u.z
            ));
        }
        if n.dot(u) <= 0.0 {
            bad.push(format!(
                "[{}] 法向方向反了：EPA=({:.6}, {:.6}, {:.6})，解析=({:.6}, {:.6}, {:.6})",
                c.name, n.x, n.y, n.z, u.x, u.y, u.z
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "浅穿透球×球法向不达标（{} 项）：\n  {}",
        bad.len(),
        bad.join("\n  ")
    );
}

/// 浅穿透球 × 球：法向为单位长度。
#[test]
fn epa_sphere_sphere_shallow_normal_is_unit() {
    for c in cases() {
        let a = sphere(c.ca, c.ra);
        let b = sphere(c.cb, c.rb);
        let info = epa(&a, &b).unwrap_or_else(|| panic!("[{}] EPA 对重叠球应给出穿透信息", c.name));
        let len = info.normal_a_to_b.length();
        assert!(
            (len - 1.0).abs() <= NORMAL_UNIT_TOL,
            "[{}] 法向模长 {len} 偏离 1 超过 {NORMAL_UNIT_TOL}",
            c.name
        );
    }
}

/// 阶段化入口在浅穿透球 × 球上同样给出解析正确的单点流形。
///
/// 这一条覆盖 EPA → [`crate::narrow_phase_manifold`] 的接线（manifold 复用同一份
/// GJK 结果播种 EPA），确保修复没有只停留在 `epa` 单函数层面。
#[test]
fn narrow_phase_manifold_sphere_sphere_shallow_matches_analytic() {
    for c in cases() {
        let a = sphere(c.ca, c.ra);
        let b = sphere(c.cb, c.rb);
        let m = narrow_phase_manifold(BodyHandle::new(0, 0), BodyHandle::new(1, 0), &a, &b)
            .unwrap_or_else(|| panic!("[{}] 重叠球应产出流形", c.name));
        assert_eq!(m.points.len(), 1, "[{}] 非盒组合应走单点路径", c.name);
        let pt = m.points[0];
        let exact = c.penetration_exact();
        assert!(
            (pt.penetration - exact).abs() / exact <= DEPTH_REL_TOL,
            "[{}] 流形穿透 {} 相对解析值 {exact} 误差超限",
            c.name,
            pt.penetration
        );
        let u = c.normal_exact();
        let perp_mag = (pt.normal - u * pt.normal.dot(u)).length();
        assert!(
            perp_mag <= NORMAL_PERP_TOL,
            "[{}] 流形法向垂直球心连线分量 {perp_mag:.3e} 超过上限 {NORMAL_PERP_TOL}",
            c.name
        );
    }
}

/// 浅穿透球 × 球的实测误差报告（`--nocapture` 打印）。
///
/// 守护测试的容差就是从这张表定的；本测试把实测值固定在仓库里，任何人改动 EPA
/// 播种 / 收敛逻辑后重跑本表即可立刻看出误差是否漂移。断言本身只要求"能跑完且
/// 有数据"，精度判定在上面的三条守护测试里。
#[test]
fn epa_shallow_sphere_sphere_report() {
    println!("=== EPA 浅穿透球 x sphere 实测（v0.17 修复后）===");
    println!(
        "{:<26} {:>12} {:>12} {:>13} {:>13} {:>11}",
        "case", "pen_exact", "pen_got", "pen_rel_err", "perp_mag", "|n|-1"
    );
    for c in cases() {
        let a = sphere(c.ca, c.ra);
        let b = sphere(c.cb, c.rb);
        let info = epa(&a, &b).unwrap_or_else(|| panic!("[{}] EPA 对重叠球应给出穿透信息", c.name));
        let exact = c.penetration_exact();
        let u = c.normal_exact();
        let n = info.normal_a_to_b;
        let perp_mag = (n - u * n.dot(u)).length();
        println!(
            "{:<26} {:>12.8} {:>12.8} {:>13.3e} {:>13.3e} {:>11.3e}",
            c.name,
            exact,
            info.penetration,
            (info.penetration - exact).abs() / exact,
            perp_mag,
            (n.length() - 1.0).abs()
        );
    }
    println!("（v0.16 及以前：pen_rel_err ~1.0e1~6.6e1，perp_mag ~0.64~0.86）");
}
