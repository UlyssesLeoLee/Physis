//! 形状规格与世界空间投影。
//!
//! [`ShapeSpec`] 是**局部空间**的碰撞体描述（尺寸 / 顶点），位姿由
//! [`crate::World`] 的 body 状态提供。本模块负责两件事：
//!
//! 1. [`ShapeSpec::aabb`] —— 产出世界空间 AABB，供 `gvpe-collision` 宽相使用；
//! 2. [`ShapeSpec::to_world`] —— 投影成 `gvpe_collision::Shape`，供窄相
//!    （GJK / EPA / 盒盒裁剪）使用。
//!
//! ## 为什么自带 `ShapeSpec` 而不复用 `gvpe_core::ShapeDesc`
//!
//! `gvpe_collision::shape` 模块已说明该边界：碰撞窄相需要 **OBB 的旋转**与
//! **凸包点云**，`gvpe_core::ShapeDesc`（Sphere / Box3 / Plane）两者都不带。
//! 本 crate 沿用同一策略，在帧循环侧持有一份可增长的规格，避免把窄相
//! 专属数据塞进跨 FFI 的 `ShapeDesc`。
//!
//! ## 不支持 `Plane`
//!
//! 无限平面没有有限 AABB，无法参与宽相的成对筛选；`Plane` 的窄相支持
//! 记在 `gvpe-collision` 的 `KNOWN_GAPS` 里。本 crate 同样不提供 —— 需要
//! 地面时用大尺寸 `Box3` 代替（这是 `06_collision_design.md` 的 MVP 建议做法）。

use gvpe_math::{Aabb, Quat, Vec3};

/// 形状规格（局部空间几何）。
///
/// 构造时不做校验 —— 校验发生在 [`ShapeSpec::is_valid`]，由
/// [`crate::World::add_body`] 在入池前调用并把不合法形状转成
/// [`crate::RuntimeError::InvalidShape`]。
#[derive(Clone, Debug, PartialEq)]
pub enum ShapeSpec {
    /// 球。
    Sphere {
        /// 半径（米）。
        radius: f32,
    },
    /// 盒（局部轴对齐；世界空间为 OBB）。
    Box3 {
        /// 半尺寸（米），三分量均为正。
        half_extents: Vec3,
    },
    /// 凸包（局部空间点云）。
    ConvexHull {
        /// 顶点（局部空间）。空点云视为不合法。
        points: Vec<Vec3>,
    },
}

impl ShapeSpec {
    /// 构造球规格。
    #[inline]
    #[must_use]
    pub const fn sphere(radius: f32) -> Self {
        Self::Sphere { radius }
    }

    /// 构造盒规格（三分量相同半尺寸的立方体）。
    #[inline]
    #[must_use]
    pub const fn cube(half_extent: f32) -> Self {
        Self::Box3 {
            half_extents: Vec3::new(half_extent, half_extent, half_extent),
        }
    }

    /// 构造盒规格（三分量可不同）。
    #[inline]
    #[must_use]
    pub const fn box3(half_extents: Vec3) -> Self {
        Self::Box3 { half_extents }
    }

    /// 规格是否可用于碰撞检测。
    ///
    /// 判定口径：尺寸 / 顶点**全部有限**，且球半径与盒半尺寸严格为正、
    /// 凸包点云非空。`NaN` 一律判否 —— 宽相 AABB 一旦含 `NaN`，后续
    /// 所有比较都为假，该体将被静默漏检，比直接拒绝危险得多。
    #[must_use]
    pub fn is_valid(&self) -> bool {
        match self {
            Self::Sphere { radius } => radius.is_finite() && *radius > 0.0,
            Self::Box3 { half_extents } => {
                half_extents.x.is_finite()
                    && half_extents.y.is_finite()
                    && half_extents.z.is_finite()
                    && half_extents.x > 0.0
                    && half_extents.y > 0.0
                    && half_extents.z > 0.0
            }
            Self::ConvexHull { points } => {
                !points.is_empty()
                    && points
                        .iter()
                        .all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite())
            }
        }
    }

    /// 世界空间 AABB（宽相用）。
    ///
    /// 返回 `None` 当且仅当 [`Self::is_valid`] 为假 —— **不返回** 含 `NaN`
    /// 的 AABB。盒的算法是把 8 个角点经旋转平移后取分量 min / max（旋转
    /// AABB 必然是轴对齐的松包围，这是精确性 / 成本的既定取舍）。
    #[must_use]
    pub fn aabb(&self, position: Vec3, rotation: Quat) -> Option<Aabb> {
        if !position_is_finite(position) || !quat_is_finite(rotation) {
            return None;
        }
        match self {
            Self::Sphere { radius } => {
                let r = Vec3::new(*radius, *radius, *radius);
                Some(Aabb::from_center_half_extents(position, r))
            }
            Self::Box3 { half_extents } => {
                // 8 个角点：每个分量取 ±half_extents，经旋转后取 min / max。
                let mut min = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
                let mut max = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
                for sx in [-1.0_f32, 1.0] {
                    for sy in [-1.0_f32, 1.0] {
                        for sz in [-1.0_f32, 1.0] {
                            let local = Vec3::new(
                                half_extents.x * sx,
                                half_extents.y * sy,
                                half_extents.z * sz,
                            );
                            let world = rotation.rotate_vec3(local) + position;
                            min = Vec3::new(
                                min.x.min(world.x),
                                min.y.min(world.y),
                                min.z.min(world.z),
                            );
                            max = Vec3::new(
                                max.x.max(world.x),
                                max.y.max(world.y),
                                max.z.max(world.z),
                            );
                        }
                    }
                }
                Some(Aabb::new(min, max))
            }
            Self::ConvexHull { points } => {
                let mut rotated: Vec<Vec3> = Vec::with_capacity(points.len());
                for p in points {
                    rotated.push(rotation.rotate_vec3(*p) + position);
                }
                Aabb::from_points(&rotated)
            }
        }
    }

    /// 投影成 `gvpe_collision::Shape`（窄相用）。
    ///
    /// 契约与 [`Self::aabb`] 一致：不合法规格返回 `None`，绝不把 `NaN`
    /// 交给 GJK / EPA。
    #[must_use]
    pub fn to_world(&self, position: Vec3, rotation: Quat) -> Option<gvpe_collision::Shape> {
        if !self.is_valid() || !position_is_finite(position) || !quat_is_finite(rotation) {
            return None;
        }
        let world = match self {
            Self::Sphere { radius } => gvpe_collision::Shape::Sphere {
                center: position,
                radius: *radius,
            },
            Self::Box3 { half_extents } => gvpe_collision::Shape::Box {
                center: position,
                half_extents: *half_extents,
                rotation,
            },
            Self::ConvexHull { points } => gvpe_collision::Shape::ConvexHull {
                points: points
                    .iter()
                    .map(|p| rotation.rotate_vec3(*p) + position)
                    .collect(),
            },
        };
        Some(world)
    }
}

/// `Vec3` 三分量是否全有限。
#[inline]
#[must_use]
pub const fn position_is_finite(v: Vec3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}

/// 四元数四分量是否全有限。
#[inline]
#[must_use]
pub const fn quat_is_finite(q: Quat) -> bool {
    q.x.is_finite() && q.y.is_finite() && q.z.is_finite() && q.w.is_finite()
}
