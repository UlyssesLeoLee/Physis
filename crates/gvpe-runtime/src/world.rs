//! `World`：帧循环与世界状态。
//!
//! 一个 [`World`] 持有一组刚体与形状规格，[`World::step`] 走完整管线：
//!
//! ```text
//! for substep in 0..substeps:
//!     1. 同步世界形状 + AABB      （位姿 → gvpe_collision::Shape / Aabb）
//!     2. 宽相                     （AABB BVH → 候选对）
//!     3. 窄相                     （候选对 → ContactManifold）
//!     4. 流形规范化               （全序排序 + 去重，消除输入顺序依赖）
//!     5. 物理岛构建               （union-find，接触边 **+ 关节边** → 连通分量）
//!     6. 外力累积                 （重力写进 accumulated_force）
//!     7. 约束行构建               （流形 + 关节 → ConstraintRow，带 warm-start）
//!     8. 求解 + 积分              （gvpe_solver::Solver，SI 迭代）
//!     9. 护栏                     （限速 + 发散守卫）
//!    10. warm-start 快照          （本帧法向冲量写回缓存）
//! ```
//!
//! ## 关节
//!
//! [`World::add_joint`] 收 [`gvpe_constraint::JointSpec`]（球窝 / 距离 / 固定），
//! 关节在第 7 步产出约束行、**追加在接触行之后**（与
//! `gvpe_constraint::build_frame_rows` 规定的行序一致），并在第 5 步作为
//! union-find 的边参与岛构建 —— 即**刚性相连的两个 body 必落进同一岛**。
//!
//! ## 确定性
//!
//! 步进结果**逐位可复现**：第 4 步的流形规范化把同一组接触的不同输入排列
//! 收敛到同一行序；关节侧由 [`World::add_joint`] 保证 `joint_order` 恒按
//! `compare_joint_specs` 全序有序（插入即二分定位，删除保序），两者合起来
//! 使「接触行 → 关节行」的行序与调用方的 `add_joint` 顺序无关。求解器按
//! 行序做 Gauss–Seidel 扫描（行序即语义，见 `gvpe_constraint::frame` 的模块
//! 文档）；第 2 步的宽相产出经 AABB 索引成对比较，与插入顺序无关。
//! `tests::determinism::*` 用两次独立构造的等价 `World` 逐位比对位姿与速度
//! 来守这条契约。
//!
//! ## 不做什么
//!
//! - 不并行（`gvpe_island::Islands` 已产出按岛分组的批次，`gvpe-scheduler`
//!   可据此 fan-out；当前求解器吃的是**单个大 `Island`**（含全部行），
//!   岛划分目前只用于 `StepStats` 统计）；
//! - 不做连续碰撞检测（CCD）与穿透后回溯（speculative contacts）。

use gvpe_collision::{ContactManifold, Shape};
use gvpe_constraint::{
    build_joint_rows_into, canonicalize_manifolds, compare_joint_specs, ContactAnchors,
    ContactConfig, ContactConstraint, JointConfig, JointSpec, WarmStartCache,
};
use gvpe_core::BodyHandle;
use gvpe_island::{ContactPair, Islands};
use gvpe_math::{Aabb, Quat, Vec3};
use gvpe_solver::{BodySlab, ConstraintRow, Island, SleepState, Solver, SolverConfig};

use crate::config::{StepStats, WorldConfig};
use crate::error::RuntimeError;
use crate::shape::{position_is_finite, quat_is_finite, ShapeSpec};

/// body 的上一份可信状态（发散守卫的回滚点）。
#[derive(Clone, Copy, Debug)]
struct Snapshot {
    position: Vec3,
    rotation: Quat,
    lin_vel: Vec3,
    ang_vel: Vec3,
}

/// 刚体入池描述。
#[derive(Clone, Debug, PartialEq)]
pub struct BodyDesc {
    /// 形状规格（局部空间）。
    pub shape: ShapeSpec,
    /// 初始世界位置。
    pub position: Vec3,
    /// 初始世界旋转。
    pub rotation: Quat,
    /// 质量（千克）。`<= 0` 视为静态体。
    pub mass: f32,
    /// 主轴对齐对角惯量 `[Ixx, Iyy, Izz]`。静态体忽略。
    pub inertia_diag: [f32; 3],
    /// 初始线速度（米/秒）。
    pub lin_vel: Vec3,
    /// 初始角速度（弧度/秒）。
    pub ang_vel: Vec3,
}

impl BodyDesc {
    /// 球体描述（惯量按均质实心球 `2/5 * m * r²` 填）。
    #[must_use]
    pub fn sphere(position: Vec3, radius: f32, mass: f32) -> Self {
        let inertia = if mass > 0.0 {
            let i = 0.4 * mass * radius * radius;
            [i, i, i]
        } else {
            [0.0; 3]
        };
        Self {
            shape: ShapeSpec::sphere(radius),
            position,
            rotation: Quat::IDENTITY,
            mass,
            inertia_diag: inertia,
            lin_vel: Vec3::ZERO,
            ang_vel: Vec3::ZERO,
        }
    }

    /// 立方体描述（惯量按均质实心立方体 `1/6 * m * a²`（`a` = 边长）填）。
    #[must_use]
    pub fn cube(position: Vec3, half_extent: f32, mass: f32) -> Self {
        let side = half_extent * 2.0;
        let inertia = if mass > 0.0 {
            let i = side * side * mass / 6.0;
            [i, i, i]
        } else {
            [0.0; 3]
        };
        Self {
            shape: ShapeSpec::cube(half_extent),
            position,
            rotation: Quat::IDENTITY,
            mass,
            inertia_diag: inertia,
            lin_vel: Vec3::ZERO,
            ang_vel: Vec3::ZERO,
        }
    }

    /// 覆盖初始线速度。
    #[must_use]
    pub const fn with_linear_velocity(mut self, v: Vec3) -> Self {
        self.lin_vel = v;
        self
    }

    /// 覆盖初始角速度。
    #[must_use]
    pub const fn with_angular_velocity(mut self, w: Vec3) -> Self {
        self.ang_vel = w;
        self
    }
}

/// 世界：body 池 + 帧循环。
///
/// ## 索引契约
///
/// [`World`] 对外暴露的 body 索引是**稠密**的 `0..body_count()`
/// （[`World::body_count`]）。它与 `gvpe_solver::BodySlab` 的 slab 槽位**不同**
/// —— slab 槽位在 free / 复用后会变，而对外索引必须保持稳定，故用
/// `order: Vec<BodyHandle>` 解耦。`add_body` 追加、`remove_body` 保序压缩
/// （删中间项只从 `order` 移除，对应元素后移；不与末尾交换，因为调用方
/// 普遍按索引持有引用，交换会让引用静默指向别的物体）。
#[derive(Debug)]
pub struct World {
    cfg: WorldConfig,
    bodies: BodySlab,
    /// 稠密索引 → body 句柄。
    order: Vec<BodyHandle>,
    /// 稠密索引 → 形状规格（与 `order` 同序等长）。
    specs: Vec<ShapeSpec>,
    /// 稠密索引 → 上一份可信状态（发散守卫回滚点）。
    good: Vec<Snapshot>,
    /// 稠密索引 → 本步世界 AABB（与 `order` 同序等长）。
    aabbs: Vec<Aabb>,
    /// 稠密索引 → 本步世界形状（与 `order` 同序等长）。
    shapes: Vec<Shape>,
    /// 稠密索引 → 该体本步是否参与碰撞（形状 / 位姿非有限时为 `false`）。
    usable: Vec<bool>,
    /// 稠密索引 → 该体本步是否有接触流形（用于唤醒"悬空却已入睡"的体）。
    touching: Vec<bool>,
    /// 末次子步的宽相候选对（索引指向稠密索引）。
    pairs: Vec<(u32, u32)>,
    /// 末次子步的接触流形。
    manifolds: Vec<ContactManifold>,
    /// 本步的接触约束行。
    rows: Vec<ConstraintRow>,
    /// 本步接触点的 warm-start 键（与 `rows` 的法向行一一对应）。
    keys: Vec<gvpe_constraint::ContactKey>,
    /// 跨帧的 warm-start 缓存。
    warm: WarmStartCache,
    /// 关节存储：`关节 id → 规格`。槽位为 `None` 表示该 id 已失效。
    ///
    /// **id 单调递增、绝不复用**（见 [`World::add_joint`]）：`BodySlab` 用
    /// generation 让过期的 body 句柄查不到东西，关节 id 复用同一套思路 ——
    /// 调用方持有一个已被 `remove_joint` 掉的 id 时，再次 `remove_joint`
    /// 得到「未找到」错误，而**不会静默作用到另一个关节上**。
    joints: Vec<Option<JointSpec>>,
    /// 下一个关节 id（只增不减，`wrapping_add`）。
    next_joint_id: u32,
    /// 活跃关节 id，按 [`compare_joint_specs`] 全序升序（确定性契约）。
    joint_order: Vec<u32>,
    /// 本子步的活跃关节规格（与 `joint_order` 同序；每子步重建、复用缓冲）。
    joint_live: Vec<JointSpec>,
    /// `BodySlab::slot_index` → 稠密索引；`u32::MAX` = 该槽位无活跃体。
    ///
    /// **必须映射的原因**：`slot_index` 来自只增不减的分配游标
    /// （[`BodySlab::slot_high_water`]），删体后会**大于**稠密体数；而
    /// `Islands` 的 `body_count` 参数是稠密数，`normalize_edges` 会把
    /// `端点 >= body_count` 的边**静默丢弃**。把 `slot_index` 直接当稠密
    /// 索引用，会让「加体 → 删体 → step」之后的接触边整条消失。
    dense_of_slot: Vec<u32>,
    /// 求解器（`dt` 每子步改写，见 `gvpe_solver::Solver::set_dt`）。
    solver: Solver,
    /// 喂给求解器的行集合（`Solver::solve` 原地改写 `row.lambda`）。
    ///
    /// 与 `rows` 分开持有：求解要**保留** `lambda` 供 warm-start 捕获，
    /// 而行缓冲每子步重建。
    island_rows: Island,
    /// 末次子步的物理岛。
    islands: Islands,
    /// 已推进帧数。
    frame: u64,
}

impl Default for World {
    fn default() -> Self {
        Self::new(WorldConfig::default())
    }
}

impl World {
    /// 用配置构造空世界。
    #[must_use]
    pub fn new(cfg: WorldConfig) -> Self {
        Self::with_capacity(cfg, 0)
    }

    /// 用配置构造空世界并预留 body 容量。
    #[must_use]
    pub fn with_capacity(cfg: WorldConfig, body_capacity: usize) -> Self {
        Self {
            cfg,
            bodies: BodySlab::with_capacity(body_capacity),
            order: Vec::with_capacity(body_capacity),
            specs: Vec::with_capacity(body_capacity),
            good: Vec::with_capacity(body_capacity),
            aabbs: Vec::with_capacity(body_capacity),
            shapes: Vec::with_capacity(body_capacity),
            usable: Vec::with_capacity(body_capacity),
            touching: Vec::with_capacity(body_capacity),
            pairs: Vec::new(),
            manifolds: Vec::new(),
            rows: Vec::new(),
            keys: Vec::new(),
            warm: WarmStartCache::new(),
            joints: Vec::new(),
            next_joint_id: 0,
            joint_order: Vec::new(),
            joint_live: Vec::new(),
            dense_of_slot: Vec::new(),
            solver: Solver::new(SolverConfig {
                iterations: cfg.iterations,
                bias_beta: cfg.bias_beta,
                ..SolverConfig::default()
            }),
            island_rows: Island::new(),
            islands: Islands::from_contacts(0, &[]),
            frame: 0,
        }
    }

    /// 配置引用。
    #[inline]
    #[must_use]
    pub const fn config(&self) -> &WorldConfig {
        &self.cfg
    }

    /// 配置可变引用。
    ///
    /// 供"每步可变"的调用方调整 [`WorldConfig`]（典型例子：FFI 层的
    /// `gvpe_ffi_step_world` 让调用方按帧指定 `substeps`）。改动在**下一次**
    /// [`World::step`] 生效 —— 当前步的 `dt` / `iterations` 已在运行中。
    #[allow(clippy::missing_const_for_fn)]
    pub fn config_mut(&mut self) -> &mut WorldConfig {
        &mut self.cfg
    }

    /// 已推进帧数。
    #[inline]
    #[must_use]
    pub const fn frame(&self) -> u64 {
        self.frame
    }

    /// body 总数（稠密索引上界）。
    #[inline]
    #[must_use]
    pub const fn body_count(&self) -> u32 {
        self.order.len() as u32
    }

    /// 是否无 body。
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// 设置重力（立即生效，作用于后续 [`World::step`]）。
    pub const fn set_gravity(&mut self, gravity: Vec3) {
        self.cfg.gravity = gravity;
    }

    /// 场景总动能（焦耳）。
    ///
    /// `Σ ½·m·|v|² + ½·ω·I·ω`（静态体贡献恒为 0）。用于测试里的能量守恒 /
    /// 能量不增断言。
    #[must_use]
    pub fn total_kinetic_energy(&self) -> f32 {
        let mut sum = 0.0_f32;
        for body in self.bodies.iter() {
            if body.is_static() {
                continue;
            }
            let lin = 0.5 * body.mass * body.lin_vel.length_squared();
            // 逐级 `mul_add`（同 `gvpe_solver::effective_mass` 的写法）：
            // 平方项与惯性缩放的累加顺序不变，只把两次舍入压成一次。
            let [ix, iy, iz] = body.inv_inertia_diag;
            let (wx, wy, wz) = (body.ang_vel.x, body.ang_vel.y, body.ang_vel.z);
            let rot = ix.mul_add(wx * wx, iy.mul_add(wy * wy, iz * wz * wz));
            sum += 0.5_f32.mul_add(rot, lin);
        }
        sum
    }

    /// 场景总动量（千克·米/秒，矢量）。
    #[must_use]
    pub fn total_momentum(&self) -> Vec3 {
        let mut sum = Vec3::ZERO;
        for body in self.bodies.iter() {
            if body.is_static() {
                continue;
            }
            sum = sum + body.lin_vel * body.mass;
        }
        sum
    }

    /// 稠密索引 → body 句柄。
    #[inline]
    #[must_use]
    pub fn handle(&self, index: u32) -> Option<BodyHandle> {
        self.order.get(index as usize).copied()
    }

    /// 稠密索引 → 形状规格。
    #[inline]
    #[must_use]
    pub fn shape_spec(&self, index: u32) -> Option<&ShapeSpec> {
        self.specs.get(index as usize)
    }

    /// 稠密索引 → 位姿。
    #[must_use]
    pub fn transform(&self, index: u32) -> Option<(Vec3, Quat)> {
        let handle = self.order.get(index as usize)?;
        self.bodies.get(*handle).map(|b| (b.position, b.rotation))
    }

    /// 稠密索引 → 速度（线速度, 角速度）。
    #[must_use]
    pub fn velocity(&self, index: u32) -> Option<(Vec3, Vec3)> {
        let handle = self.order.get(index as usize)?;
        self.bodies.get(*handle).map(|b| (b.lin_vel, b.ang_vel))
    }

    /// 稠密索引 → sleep 状态。
    #[must_use]
    pub fn sleep_state(&self, index: u32) -> Option<SleepState> {
        let handle = self.order.get(index as usize)?;
        self.bodies.get(*handle).map(|b| b.sleep)
    }

    /// 稠密索引 → 是否处于 `Sleeping`。
    ///
    /// [`Self::sleep_state`] 的布尔便利形式。存在的意义是让**不依赖
    /// `gvpe-solver`** 的调用方（典型：`gvpe-ffi`）也能查询睡眠状态，
    /// 而不必为了一个 `bool` 把求解器的类型引进自己的依赖图。
    #[inline]
    #[must_use]
    pub fn is_sleeping(&self, index: u32) -> Option<bool> {
        self.sleep_state(index).map(|s| s == SleepState::Sleeping)
    }

    /// 稠密索引 → 质量（静态体为 `0`）。
    #[must_use]
    pub fn mass(&self, index: u32) -> Option<f32> {
        let handle = self.order.get(index as usize)?;
        self.bodies.get(*handle).map(|b| b.mass)
    }

    /// 追加一个 body，返回其稠密索引。
    ///
    /// 失败条件（不 panic）：形状规格不合法（[`RuntimeError::InvalidShape`]）、
    /// 位姿 / 速度含 `NaN`（[`RuntimeError::InvalidShape`]）、
    /// 质量非有限、body 数超 `u32::MAX`。
    pub fn add_body(&mut self, desc: BodyDesc) -> Result<u32, RuntimeError> {
        if !desc.shape.is_valid() {
            return Err(RuntimeError::InvalidShape(
                "尺寸非正 / 非有限 / 凸包点云为空",
            ));
        }
        if !position_is_finite(desc.position)
            || !quat_is_finite(desc.rotation)
            || !position_is_finite(desc.lin_vel)
            || !position_is_finite(desc.ang_vel)
        {
            return Err(RuntimeError::InvalidShape("位姿 / 速度含 NaN 或 Inf"));
        }
        if !desc.mass.is_finite() {
            return Err(RuntimeError::InvalidShape("质量非有限"));
        }
        if self.order.len() >= u32::MAX as usize {
            return Err(RuntimeError::BodyCountOverflow {
                count: self.order.len(),
                max: u32::MAX,
            });
        }

        let (handle, _slot) = if desc.mass > 0.0 {
            self.bodies.insert_dynamic(desc.mass, desc.inertia_diag)
        } else {
            self.bodies.insert_static()
        }
        .map_err(RuntimeError::from)?;

        let body = self
            .bodies
            .get_mut(handle)
            .ok_or(RuntimeError::InvalidShape("刚插入的 body 取不到"))?;
        body.position = desc.position;
        body.rotation = if desc.rotation == Quat::new(0.0, 0.0, 0.0, 0.0) {
            Quat::IDENTITY
        } else {
            desc.rotation.normalize()
        };
        body.lin_vel = desc.lin_vel;
        body.ang_vel = desc.ang_vel;

        let index = self.order.len() as u32;
        self.order.push(handle);
        self.specs.push(desc.shape);
        self.good.push(Snapshot {
            position: desc.position,
            rotation: body.rotation,
            lin_vel: desc.lin_vel,
            ang_vel: desc.ang_vel,
        });
        Ok(index)
    }

    /// 移除稠密索引 `index` 处的 body（**保序压缩**）。
    ///
    /// 失败条件：`index >= body_count()`（[`RuntimeError::BodyOutOfBounds`]）。
    pub fn remove_body(&mut self, index: u32) -> Result<(), RuntimeError> {
        let i = index as usize;
        let handle = *self
            .order
            .get(i)
            .ok_or_else(|| RuntimeError::BodyOutOfBounds {
                index,
                count: self.body_count(),
            })?;
        self.bodies.remove(handle).map_err(RuntimeError::from)?;
        self.order.remove(i);
        self.specs.remove(i);
        self.good.remove(i);
        // 接触流形引用 body 句柄，删体后必须丢弃，否则下步会拿到悬垂句柄。
        // 宽相缓存（aabbs / shapes / usable / pairs）按稠密索引寻址，
        // 下一子步的 `sync_shapes` 会整体重建，此处不需同步删。
        self.manifolds
            .retain(|m| m.body_a != handle && m.body_b != handle);
        // 关节同样按 `BodyHandle` 引用 body，删体后必须一并清理。
        // 不清理**不会**导致静默错绑（generation 校验会挡住，`build_joint_rows_into`
        // 把它计入 `joints_skipped`），但会让 `joint_count` 虚高、且每子步为
        // 死句柄做一次无用查找 —— 故在此就地作废。
        //
        // 注意：这里只能把槽位置 `None`，**不能** `retain` 压缩 `joints` ——
        // id 就是下标，压缩会让所有更大的 id 静默错位。
        for slot in &mut self.joints {
            if let Some(spec) = *slot {
                if spec.body_a() == handle || spec.body_b() == handle {
                    *slot = None;
                }
            }
        }
        self.joint_order
            .retain(|&id| self.joints.get(id as usize).and_then(|s| *s).is_some());
        Ok(())
    }

    /// 添加关节，返回其 id。
    ///
    /// `spec` 的 `body_a` / `body_b` 取自 [`World::handle`]（稠密索引 →
    /// [`BodyHandle`]），`anchor_a` / `anchor_b` 是**body 局部系**坐标，
    /// 构建时按 body 旋转转到世界系。
    ///
    /// ## id 契约
    ///
    /// 返回的 id **单调递增、绝不复用**。这与 `BodySlab` 的 generation 是
    /// 同一套防「静默错绑」的设计：调用方可以把 id 长期持有，过期后再次
    /// [`World::remove_joint`] 得到 [`RuntimeError::JointNotFound`]，
    /// 而不会作用到后来创建的另一个关节上。
    ///
    /// ## 拒绝条件
    ///
    /// 下列情形返回 [`RuntimeError`]，**不**接受后再静默丢弃：
    ///
    /// - `body_a == body_b`（自环；`build_joint_row` 也会拒绝，提前拦下
    ///   是为了让调用方在 `add_joint` 处就拿到错误）；
    /// - 任一句柄在本世界中查不到（[`RuntimeError::JointBodyNotFound`]）；
    /// - 锚点非有限；
    /// - 距离关节的 `rest_length` 非有限（负值**允许**，按 `0.0` 处理 ——
    ///   这与 `build_joint_row` 的既有净化规则一致）；
    /// - 与一个既有活跃关节在 `compare_joint_specs` 下完全相等
    ///   （内容相同的重复关节只会让同一约束被施加两次刚度）。
    ///
    /// # Errors
    ///
    /// 见上；另见 [`RuntimeError::BodyCountOverflow`] 之外的入参类变体。
    pub fn add_joint(&mut self, spec: JointSpec) -> Result<u32, RuntimeError> {
        if spec.body_a() == spec.body_b() {
            return Err(RuntimeError::InvalidJoint("关节两端不能是同一个 body"));
        }
        for handle in [spec.body_a(), spec.body_b()] {
            if self.bodies.get(handle).is_none() {
                return Err(RuntimeError::JointBodyNotFound {
                    index: handle.index,
                    generation: handle.generation,
                });
            }
        }
        if !position_is_finite(spec.anchor_a()) || !position_is_finite(spec.anchor_b()) {
            return Err(RuntimeError::InvalidJoint("关节锚点必须逐分量有限"));
        }
        if let JointSpec::Distance { rest_length, .. } = spec {
            if !rest_length.is_finite() {
                return Err(RuntimeError::InvalidJoint("距离关节的静止长度必须有限"));
            }
        }
        // `joint_order` 恒按 `compare_joint_specs` 全序升序，二分定位同时
        // 完成「插入点」与「是否已存在」的判定（比较相等即内容相同）。
        let pos = self.joint_order.partition_point(|&id| {
            self.joints[id as usize]
                .is_some_and(|s| compare_joint_specs(&s, &spec) == core::cmp::Ordering::Less)
        });
        if let Some(&existing) = self.joint_order.get(pos) {
            if let Some(existing_spec) = self.joints[existing as usize] {
                if compare_joint_specs(&existing_spec, &spec) == core::cmp::Ordering::Equal {
                    return Err(RuntimeError::InvalidJoint("与既有活跃关节完全重复"));
                }
            }
        }
        let id = self.next_joint_id;
        self.next_joint_id = self.next_joint_id.wrapping_add(1);
        if self.joints.len() <= id as usize {
            self.joints.resize(id as usize + 1, None);
        }
        self.joints[id as usize] = Some(spec);
        self.joint_order.insert(pos, id);
        Ok(id)
    }

    /// 移除关节（按 [`World::add_joint`] 返回的 id）。
    ///
    /// 重复移除同一个 id 返回 [`RuntimeError::JointNotFound`]（id 不复用，
    /// 故不存在「误删到别的关节」的可能）。删体导致的**连带作废**不走这里 ——
    /// 那由 [`World::remove_body`] 直接清掉，`remove_joint` 只接受活跃 id。
    ///
    /// # Errors
    ///
    /// `id` 越界或该槽位已失效时返回 [`RuntimeError::JointNotFound`]。
    pub fn remove_joint(&mut self, id: u32) -> Result<(), RuntimeError> {
        let count = self.joint_order.len();
        let Some(slot) = self.joints.get_mut(id as usize) else {
            return Err(RuntimeError::JointNotFound { id, count });
        };
        if slot.is_none() {
            return Err(RuntimeError::JointNotFound { id, count });
        }
        *slot = None;
        self.joint_order.retain(|&existing| existing != id);
        Ok(())
    }

    /// 活跃关节数。
    #[inline]
    #[must_use]
    pub const fn joint_count(&self) -> usize {
        self.joint_order.len()
    }

    /// 按 id 取关节规格（`None` = 不存在或已失效）。
    #[inline]
    #[must_use]
    pub fn joint(&self, id: u32) -> Option<JointSpec> {
        self.joints.get(id as usize).copied().flatten()
    }

    /// 按 `compare_joint_specs` 全序升序遍历活跃关节（行序即语义）。
    ///
    /// 迭代顺序**与 `add_joint` 的调用顺序无关** —— 这条确定性契约由
    /// `joint_order` 在插入时即保序维持。
    pub fn joints(&self) -> impl Iterator<Item = (u32, JointSpec)> + '_ {
        self.joint_order.iter().filter_map(|&id| {
            self.joints
                .get(id as usize)
                .copied()
                .flatten()
                .map(|s| (id, s))
        })
    }

    /// `slot_index` → 稠密索引；该槽位无活跃体时返回 `None`。
    ///
    /// 依赖 [`World::dense_of_slot`] 由当前子步的 `build_islands` 填好。
    #[inline]
    fn dense_of_slot(&self, slot_index: u32) -> Option<u32> {
        match self.dense_of_slot.get(slot_index as usize) {
            Some(&dense) if dense != u32::MAX => Some(dense),
            _ => None,
        }
    }

    /// 改写稠密索引处的位姿（teleport）。
    ///
    /// 保持速度不变；同时刷新该体的发散守卫回滚点（teleport 是调用方的
    /// 显式意图，不应被回滚撤销）。
    pub fn set_transform(
        &mut self,
        index: u32,
        position: Vec3,
        rotation: Quat,
    ) -> Result<(), RuntimeError> {
        let i = index as usize;
        let handle = *self
            .order
            .get(i)
            .ok_or_else(|| RuntimeError::BodyOutOfBounds {
                index,
                count: self.body_count(),
            })?;
        if !position_is_finite(position) || !quat_is_finite(rotation) {
            return Err(RuntimeError::InvalidShape("位姿含 NaN 或 Inf"));
        }
        let rotation = if rotation == Quat::new(0.0, 0.0, 0.0, 0.0) {
            Quat::IDENTITY
        } else {
            rotation.normalize()
        };
        if let Some(body) = self.bodies.get_mut(handle) {
            body.position = position;
            body.rotation = rotation;
        }
        if let Some(slot) = self.good.get_mut(i) {
            slot.position = position;
            slot.rotation = rotation;
        }
        Ok(())
    }

    /// 改写稠密索引处的速度。
    pub fn set_velocity(
        &mut self,
        index: u32,
        lin_vel: Vec3,
        ang_vel: Vec3,
    ) -> Result<(), RuntimeError> {
        let i = index as usize;
        let handle = *self
            .order
            .get(i)
            .ok_or_else(|| RuntimeError::BodyOutOfBounds {
                index,
                count: self.body_count(),
            })?;
        if !position_is_finite(lin_vel) || !position_is_finite(ang_vel) {
            return Err(RuntimeError::InvalidShape("速度含 NaN 或 Inf"));
        }
        if let Some(body) = self.bodies.get_mut(handle) {
            body.lin_vel = lin_vel;
            body.ang_vel = ang_vel;
            // 注入速度视作外部唤醒：否则 body 可能在下落中途睡着，
            // 之后 `Solver::integrate` 会整段跳过它，注入的速度永远不生效。
            body.sleep = if body.is_static() {
                SleepState::Static
            } else {
                SleepState::Active
            };
        }
        if let Some(slot) = self.good.get_mut(i) {
            slot.lin_vel = lin_vel;
            slot.ang_vel = ang_vel;
        }
        Ok(())
    }

    /// 推进一帧（`substeps` 个子步，每步 `dt / substeps`）。
    ///
    /// `dt == 0.0` 是合法 no-op。`dt` 非有限或为负返回
    /// [`RuntimeError::InvalidTimeStep`]（**不** panic）。
    pub fn step(&mut self, dt: f32) -> Result<StepStats, RuntimeError> {
        if !dt.is_finite() || dt < 0.0 {
            return Err(RuntimeError::InvalidTimeStep { dt });
        }
        let mut stats = StepStats::default();
        if dt == 0.0 || self.order.is_empty() {
            return Ok(stats);
        }
        let substeps = self.cfg.substeps.max(1);
        let h = dt / substeps as f32;
        stats.substeps = substeps;
        self.solver.set_dt(h);
        for _ in 0..substeps {
            self.substep(h, &mut stats)?;
        }
        self.frame = self.frame.wrapping_add(1);
        Ok(stats)
    }

    /// 单个子步的完整管线。
    fn substep(&mut self, h: f32, stats: &mut StepStats) -> Result<(), RuntimeError> {
        self.sync_shapes();
        self.broad_phase(stats);
        self.narrow_phase();
        canonicalize_manifolds(&mut self.manifolds);
        self.build_islands(stats);
        self.apply_gravity();
        self.build_rows(h, stats);
        self.solver.solve(&mut self.island_rows, &mut self.bodies)?;
        self.wake_unsupported();
        self.apply_guards(stats);
        if self.cfg.warm_start {
            let next = WarmStartCache::capture_from(&self.keys, &self.rows);
            self.warm = next;
        }
        Ok(())
    }

    /// 同步世界形状与 AABB（稠密索引 → `aabbs` / `shapes` / `usable`）。
    fn sync_shapes(&mut self) {
        self.aabbs.clear();
        self.shapes.clear();
        self.usable.clear();
        let m = self.cfg.aabb_margin;
        let margin = Vec3::new(m, m, m);
        for (i, handle) in self.order.iter().copied().enumerate() {
            let (position, rotation) = self
                .bodies
                .get(handle)
                .map_or((Vec3::ZERO, Quat::IDENTITY), |b| (b.position, b.rotation));
            let spec = &self.specs[i];
            if let (Some(bb), Some(shape)) = (
                spec.aabb(position, rotation),
                spec.to_world(position, rotation),
            ) {
                self.aabbs.push(expand(bb, margin));
                self.shapes.push(shape);
                self.usable.push(true);
            } else {
                // 形状合法但位姿发散（divergence guard 尚未回滚 / 本步刚发散）：
                // 退化为零体积盒并在窄相跳过 —— NaN 参与的宽相比较对一切为假，
                // 与其让它静默漏检，不如显式标记不可用。
                self.aabbs.push(Aabb::ZERO);
                self.shapes.push(Shape::Sphere {
                    center: Vec3::ZERO,
                    radius: f32::MIN_POSITIVE,
                });
                self.usable.push(false);
            }
        }
    }

    /// 宽相：AABB BVH 产出候选对。
    fn broad_phase(&mut self, stats: &mut StepStats) {
        self.pairs = gvpe_collision::bvh_broad_phase(&self.aabbs);
        stats.broad_phase_pairs += self.pairs.len() as u32;
    }

    /// 窄相：候选对 → 接触流形。
    fn narrow_phase(&mut self) {
        self.manifolds.clear();
        self.touching.clear();
        self.touching.resize(self.order.len(), false);
        for &(ia, ib) in &self.pairs {
            let (a, b) = (ia as usize, ib as usize);
            if !self.usable.get(a).copied().unwrap_or(false)
                || !self.usable.get(b).copied().unwrap_or(false)
            {
                continue;
            }
            let (Some(ha), Some(hb)) = (self.order.get(a), self.order.get(b)) else {
                continue;
            };
            if let Some(manifold) =
                crate::narrow::narrow_phase(*ha, *hb, &self.shapes[a], &self.shapes[b])
            {
                if !manifold.is_empty() {
                    self.touching[a] = true;
                    self.touching[b] = true;
                    self.manifolds.push(manifold);
                }
            }
        }
    }

    /// 物理岛构建（union-find 连通分量）。
    ///
    /// 边集 = **接触边 ∪ 关节边**。关节边不可省：刚性相连的两个 body 若
    /// 落进不同岛，未来的岛级并行（`KNOWN_GAPS` #2）会让同一个约束在两个
    /// 独立求解器里各求一次，互相看不见对方的解。
    fn build_islands(&mut self, stats: &mut StepStats) {
        // 槽位高水位只增不减，故 `dense_of_slot` 必须按它开长度、而不是按
        // `body_count`；值填的是**稠密索引**，`rebuild` 的 `body_count`
        // 参数才是稠密数 —— 两者必须同域。
        let high_water = self.bodies.slot_high_water();
        self.dense_of_slot.clear();
        self.dense_of_slot.resize(high_water, u32::MAX);
        for (dense, handle) in self.order.iter().copied().enumerate() {
            if let Some(body) = self.bodies.get(handle) {
                if (body.slot_index as usize) < high_water {
                    self.dense_of_slot[body.slot_index as usize] = dense as u32;
                }
            }
        }

        let mut pairs: Vec<ContactPair> =
            Vec::with_capacity(self.manifolds.len() + self.joint_order.len());
        for manifold in &self.manifolds {
            let (Some(ba), Some(bb)) = (
                self.bodies.get(manifold.body_a),
                self.bodies.get(manifold.body_b),
            ) else {
                continue;
            };
            // 端点一律转成稠密索引：直接用 `slot_index` 会在删体后越界，
            // 被 `normalize_edges` 当成"越界边"静默丢弃（实测：两球重叠却
            // 报 2 个岛）。
            let (Some(a), Some(b)) = (
                self.dense_of_slot(ba.slot_index),
                self.dense_of_slot(bb.slot_index),
            ) else {
                continue;
            };
            pairs.push(ContactPair { a, b });
        }
        for (_, spec) in self.joints() {
            let (Some(ba), Some(bb)) = (
                self.bodies.get(spec.body_a()),
                self.bodies.get(spec.body_b()),
            ) else {
                continue;
            };
            let (Some(a), Some(b)) = (
                self.dense_of_slot(ba.slot_index),
                self.dense_of_slot(bb.slot_index),
            ) else {
                continue;
            };
            pairs.push(ContactPair { a, b });
        }
        self.islands.rebuild(self.body_count(), &pairs);
        stats.island_count = self.islands.count() as u32;
        stats.largest_island = self.islands.largest_size() as u32;
    }

    /// 把重力写进 `accumulated_force`。
    ///
    /// `Solver::integrate` 按 `accumulated_force * inv_mass * dt` 缩放，
    /// 故要得到 `Δv = g·dt` 需 `F = m·g`。
    fn apply_gravity(&mut self) {
        let g = self.cfg.gravity;
        for body in self.bodies.iter_mut() {
            if body.is_static() {
                continue;
            }
            body.accumulated_force = body.accumulated_force + g * body.mass;
        }
    }

    /// 接触流形 → 约束行（带 warm-start）。
    fn build_rows(&mut self, h: f32, stats: &mut StepStats) {
        let cfg = ContactConfig {
            bias_beta: self.cfg.bias_beta,
            dt: h,
            mu: self.cfg.friction_mu,
            max_penetration: self.cfg.max_penetration,
        };
        let warm = if self.cfg.warm_start {
            Some(&self.warm)
        } else {
            None
        };
        self.rows.clear();
        self.keys.clear();
        for manifold in &self.manifolds {
            let (Some(ba), Some(bb)) = (
                self.bodies.get(manifold.body_a),
                self.bodies.get(manifold.body_b),
            ) else {
                continue;
            };
            let anchors = ContactAnchors::new(ba.position, bb.position);
            let constraint =
                ContactConstraint::build_with_warm_start(manifold, anchors, &cfg, warm);
            if let Some(cache) = warm {
                stats.warm_start_hits += constraint
                    .keys()
                    .iter()
                    .filter(|k| cache.get(k).is_some())
                    .count() as u32;
            }
            self.keys.extend_from_slice(constraint.keys());
            self.rows.extend_from_slice(constraint.rows());
        }
        // 关节行**追加在接触行之后** —— 与 `gvpe_constraint::build_frame_rows`
        // 规定的行序一致，求解器按行序做 Gauss–Seidel 扫描（行序即语义）。
        // 接触侧仍是上面的手写循环而非 `build_frame_rows` 调用，是为了保住
        // `warm_start_hits` 的逐接触记账（`BuildReport` 不带该计数）。
        let joint_cfg = JointConfig {
            bias_beta: self.cfg.bias_beta,
            dt: h,
        };
        let before_joints = self.rows.len();
        self.joint_live.clear();
        self.joint_live.reserve(self.joint_order.len());
        for &id in &self.joint_order {
            if let Some(spec) = self.joints[id as usize] {
                self.joint_live.push(spec);
            }
        }
        let report =
            build_joint_rows_into(&self.joint_live, &self.bodies, &joint_cfg, &mut self.rows);
        stats.joint_rows += (self.rows.len() - before_joints) as u32;
        stats.joints_skipped += report.stats.joints_skipped;
        self.island_rows.rows.clear();
        self.island_rows.rows.extend_from_slice(&self.rows);
        stats.constraint_rows += self.rows.len() as u32;
        stats.contact_manifolds += self.manifolds.len() as u32;
    }

    /// 唤醒「已入睡但本步无任何接触」的体（前提：重力非零）。
    ///
    /// ## 为什么需要
    ///
    /// `gvpe_solver::Solver::solve` 在 `integrate` 之后才 `tick_sleep`，
    /// 而 `tick_sleep` 只看速度阈值、不看有没有支撑接触。于是存在这条死路：
    /// 体在**零重力**下静止 → 速度恒为 0 → 入 `Sleeping` → 之后调用方把
    /// 重力改成非零 → `Solver::integrate` 整段跳过 `Sleeping` 的体 →
    /// 重力**永远不生效**。实测复现：`set_gravity` 后再跑 600 帧，位置
    /// 一毫米不动。
    ///
    /// ## 判据
    ///
    /// 重力非零 **且** 该体本步 `touching == false` → 它在自由空间里，
    /// 却被判为"静止"。这不是静止，是卡死。静置在支撑面上的体每步都有
    /// 接触流形（`touching == true`），不受本规则影响。
    ///
    /// 静态体（`SleepState::Static`）不在 `Sleeping` 态，天然被排除。
    fn wake_unsupported(&mut self) {
        if self.cfg.gravity == Vec3::ZERO {
            return;
        }
        for (i, handle) in self.order.iter().copied().enumerate() {
            if self.touching.get(i).copied().unwrap_or(true) {
                continue;
            }
            if let Some(body) = self.bodies.get_mut(handle) {
                if body.sleep == SleepState::Sleeping {
                    body.sleep = SleepState::Active;
                    body.frames_below_threshold = 0;
                }
            }
        }
    }

    /// 护栏：限速 + 发散守卫。
    fn apply_guards(&mut self, stats: &mut StepStats) {
        if let Some(max_speed) = self.cfg.max_speed {
            if max_speed.is_finite() && max_speed > 0.0 {
                for body in self.bodies.iter_mut() {
                    if body.is_static() {
                        continue;
                    }
                    let speed = body.lin_vel.length();
                    if speed.is_finite() && speed > max_speed {
                        body.lin_vel = body.lin_vel * (max_speed / speed);
                        stats.speed_clamps += 1;
                    }
                }
            }
        }
        if !self.cfg.divergence_guard {
            return;
        }
        for (i, handle) in self.order.iter().copied().enumerate() {
            let Some(body) = self.bodies.get_mut(handle) else {
                continue;
            };
            let diverged = !position_is_finite(body.position)
                || !position_is_finite(body.lin_vel)
                || !position_is_finite(body.ang_vel)
                || !quat_is_finite(body.rotation);
            if !diverged {
                self.good[i] = Snapshot {
                    position: body.position,
                    rotation: body.rotation,
                    lin_vel: body.lin_vel,
                    ang_vel: body.ang_vel,
                };
                continue;
            }
            let snapshot = self.good[i];
            body.position = snapshot.position;
            body.rotation = snapshot.rotation;
            body.lin_vel = snapshot.lin_vel;
            body.ang_vel = snapshot.ang_vel;
            body.accumulated_force = Vec3::ZERO;
            body.accumulated_torque = Vec3::ZERO;
            body.sleep = if body.is_static() {
                SleepState::Static
            } else {
                SleepState::Active
            };
            stats.guard_rollbacks += 1;
        }
    }
}

/// AABB 各向外扩 `margin`。
fn expand(bb: Aabb, margin: Vec3) -> Aabb {
    Aabb::new(bb.min - margin, bb.max + margin)
}

// ───────────────────────── 白盒测试 ─────────────────────────
//
// 发散守卫的触发前提是 body 状态含 `NaN`，而公开 API（`add_body` /
// `set_transform` / `set_velocity`）已在入口处拦截这类输入。因此这里直接
// 操作私有状态注入 `NaN`，验证守卫本身确实会回滚 —— 守卫是纵深防御，
// 不能因为"正常路径走不到"就既不实现也不测。

#[cfg(test)]
mod tests {
    use super::*;

    /// 往指定 body 的位姿里注入 `NaN`，绕过公开 API 的校验。
    fn poison(world: &mut World, index: u32) {
        let handle = world.order[index as usize];
        let body = world.bodies.get_mut(handle).expect("body 在池中");
        body.position = Vec3::new(f32::NAN, f32::NAN, f32::NAN);
    }

    #[test]
    fn divergence_guard_rolls_back_to_last_good_state() {
        // `substeps = 1` 让"回滚"可逐位断言：多子步时守卫在每个子步末各跑
        // 一次，第一次回滚后第二个子步会正常积分，末态自然不再等于回滚点。
        let mut w = World::new(WorldConfig {
            substeps: 1,
            ..WorldConfig::default()
        });
        w.add_body(BodyDesc::cube(Vec3::new(0.0, -0.5, 0.0), 5.0, 0.0))
            .unwrap();
        let ball = w
            .add_body(BodyDesc::sphere(Vec3::new(0.0, 3.0, 0.0), 0.5, 1.0))
            .unwrap();

        // 先跑几帧建立可信回滚点。
        for _ in 0..5 {
            w.step(1.0 / 60.0).unwrap();
        }
        let good = w.transform(ball).unwrap();

        poison(&mut w, ball);
        let stats = w.step(1.0 / 60.0).unwrap();
        assert_eq!(stats.guard_rollbacks, 1, "含 NaN 的 body 应被回滚一次");
        assert_eq!(
            w.transform(ball).unwrap(),
            good,
            "回滚后应恢复到上一份可信状态"
        );
        // 质量不是确定性契约（它在 `add_body` 时定死、之后无人改写），
        // 这里要抓的是"回滚没有把 body 的物理量改坏"，故用容差而非逐位。
        assert!(
            (w.mass(ball).unwrap() - 1.0).abs() < 1.0e-6,
            "回滚后质量应仍为 1，实际 {}",
            w.mass(ball).unwrap()
        );
    }

    #[test]
    fn divergence_guard_wakes_the_rolled_back_body() {
        let mut w = World::new(WorldConfig {
            substeps: 4,
            iterations: 12,
            ..WorldConfig::default()
        });
        w.add_body(BodyDesc::cube(Vec3::new(0.0, -1.0, 0.0), 1.0, 0.0))
            .unwrap();
        let ball = w
            .add_body(BodyDesc::sphere(Vec3::new(0.0, 0.5, 0.0), 0.5, 1.0))
            .unwrap();
        for _ in 0..300 {
            w.step(1.0 / 60.0).unwrap();
        }
        assert_eq!(
            w.sleep_state(ball).unwrap(),
            SleepState::Sleeping,
            "前置条件：静置的球应已入睡"
        );

        poison(&mut w, ball);
        let stats = w.step(1.0 / 60.0).unwrap();
        assert_eq!(stats.guard_rollbacks, 1);
        assert_eq!(
            w.sleep_state(ball).unwrap(),
            SleepState::Active,
            "回滚后必须唤醒 —— 否则回滚到静止速度的体仍被 integrate 跳过"
        );
    }

    #[test]
    fn divergence_guard_can_be_disabled() {
        let mut w = World::new(WorldConfig {
            substeps: 1,
            divergence_guard: false,
            ..WorldConfig::default()
        });
        w.add_body(BodyDesc::cube(Vec3::new(0.0, -0.5, 0.0), 5.0, 0.0))
            .unwrap();
        let ball = w
            .add_body(BodyDesc::sphere(Vec3::new(0.0, 3.0, 0.0), 0.5, 1.0))
            .unwrap();
        for _ in 0..5 {
            w.step(1.0 / 60.0).unwrap();
        }
        poison(&mut w, ball);
        let stats = w.step(1.0 / 60.0).unwrap();
        assert_eq!(stats.guard_rollbacks, 0, "守卫关闭时不应回滚");
        let (p, _) = w.transform(ball).unwrap();
        assert!(p.y.is_nan(), "守卫关闭时 NaN 会传播（这正是关闭它的代价）");
    }

    #[test]
    fn unusable_shape_marks_body_out_of_collision() {
        // 位姿发散的 body 在窄相前应被标记为 `usable = false`，
        // 而不是让含 NaN 的 AABB 参与宽相（NaN 比较恒为假 → 静默漏检）。
        let mut w = World::new(WorldConfig {
            substeps: 1,
            divergence_guard: false,
            ..WorldConfig::default()
        });
        w.add_body(BodyDesc::cube(Vec3::new(0.0, -0.5, 0.0), 5.0, 0.0))
            .unwrap();
        let ball = w
            .add_body(BodyDesc::sphere(Vec3::new(0.0, 0.5, 0.0), 0.5, 1.0))
            .unwrap();
        poison(&mut w, ball);
        let stats = w.step(1.0 / 60.0).unwrap();
        assert_eq!(
            stats.contact_manifolds, 0,
            "位姿发散的体不得产出任何接触流形"
        );
    }

    /// 零重力下入睡的体，在重力出现后必须被唤醒。
    ///
    /// 没有 `wake_unsupported` 时的实测：改重力后再跑 600 帧，位置一毫米
    /// 不动 —— `Solver::integrate` 整段跳过 `Sleeping` 的体，重力永远不生效。
    #[test]
    fn gravity_wakes_a_body_that_slept_in_free_space() {
        let mut w = World::new(WorldConfig {
            gravity: Vec3::ZERO,
            substeps: 4,
            iterations: 12,
            ..WorldConfig::default()
        });
        let free = w
            .add_body(BodyDesc::sphere(Vec3::new(0.0, 10.0, 0.0), 0.5, 1.0))
            .unwrap();
        let resting = w
            .add_body(BodyDesc::sphere(Vec3::new(3.0, 0.5, 0.0), 0.5, 1.0))
            .unwrap();
        w.add_body(BodyDesc::cube(Vec3::new(3.0, -1.0, 0.0), 1.0, 0.0))
            .unwrap();

        for _ in 0..300 {
            w.step(1.0 / 60.0).unwrap();
        }
        assert_eq!(
            w.sleep_state(free).unwrap(),
            SleepState::Sleeping,
            "前置条件：自由空间中零速度的体应入睡"
        );
        assert_eq!(
            w.sleep_state(resting).unwrap(),
            SleepState::Sleeping,
            "前置条件：有支撑的体也应入睡"
        );

        w.set_gravity(Vec3::new(0.0, -9.81, 0.0));
        for _ in 0..60 {
            w.step(1.0 / 60.0).unwrap();
        }
        let (p, _) = w.transform(free).unwrap();
        assert!(p.y < 9.5, "自由空间中醒来的体应开始下落，实际 {}", p.y);
        assert_eq!(
            w.sleep_state(resting).unwrap(),
            SleepState::Sleeping,
            "有支撑接触的体不应被误唤醒"
        );
    }
}
