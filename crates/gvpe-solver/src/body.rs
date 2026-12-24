//! `RigidBody`：刚体运行时状态。
//!
//! 依据 [`GVPE-DOC-04`] §4.5（Law → Model → Solver 可追溯表）的 `RigidBodyModel` 落地。
//! 求解器运行时所需的最小 body 状态集：质量、惯量、速度、位姿、sleep 标志。
//!
//! MVP 简化：
//! - 惯性张量按对角矩阵存储（`[I_xx, I_yy, I_zz]`），假设 body 主轴与世界轴对齐（无旋转惯量耦合）；
//!   真实斜对角张量走 gvpe-math `Mat3` 在 v0.4+ 扩展。
//! - 不存引力 / 累计外力 —— 由调用方在 `integrate` 前 push 到 `lin_acc` / `ang_acc`。
//!
//! [`GVPE-DOC-04`]: ../../../docs/01_architecture/04_architecture.md

use gvpe_core::BodyHandle;
use gvpe_math::{Quat, Transform, Vec3};
use gvpe_memory::Slab;

/// 刚体运行时状态。
///
/// 字段布局（求解器访问频率从高到低）：
/// - `lin_vel` / `ang_vel`：热路径，SI 循环每行访问。
/// - `inv_mass` / `inv_inertia_diag`：热路径。
/// - `position` / `rotation`：积分后写入。
/// - `sleep` / `frames_below_threshold`：warm path（每帧 1 次）。
#[derive(Clone, Debug, PartialEq)]
pub struct RigidBody {
    /// 句柄（与 slab 槽对应）。
    pub handle: BodyHandle,
    /// 位姿。
    pub position: Vec3,
    /// 旋转（围绕 body 中心）。
    pub rotation: Quat,
    /// 线速度（世界系）。
    pub lin_vel: Vec3,
    /// 角速度（世界系，rad/s）。
    pub ang_vel: Vec3,
    /// 质量（kg）；`0` = 静态体。
    pub mass: f32,
    /// 质量倒数；静态体为 0。
    pub inv_mass: f32,
    /// 主轴对齐对角惯性张量倒数 `[I_xx^-1, I_yy^-1, I_zz^-1]`。
    /// 静态体为 `[0, 0, 0]`。
    pub inv_inertia_diag: [f32; 3],
    /// 线性阻尼系数（单位 `1/s`）；`0.0` = 无阻尼。
    ///
    /// 衰减因子按 [`Solver::apply_damping`](crate::Solver::apply_damping) 的
    /// `1 / (1 + k * dt)` 计（`k` = 本值）。**默认 0.0** ⇒ 不施加任何阻尼
    /// ⇒ 既有全部数值**逐位不变**。
    pub damping_linear: f32,
    /// 角阻尼系数（单位 `1/s`）；`0.0` = 无阻尼。语义同上。
    pub damping_angular: f32,
    /// 累计外力（世界系）；积分前由调用方 push，积分后清零。
    pub accumulated_force: Vec3,
    /// 累计外力矩（世界系）。
    pub accumulated_torque: Vec3,
    /// 当前 sleep 状态。
    pub sleep: SleepState,
    /// 连续低于阈值的帧数（仅 active 状态递增）。
    pub frames_below_threshold: u32,
    /// 外部索引（slab slot 的 index）；与 `handle.index` 同值，作缓存。
    pub slot_index: u32,
}

impl RigidBody {
    /// 构造动态刚体。
    #[inline]
    #[must_use]
    pub fn new_dynamic(
        handle: BodyHandle,
        slot_index: u32,
        mass: f32,
        inertia_diag: [f32; 3],
    ) -> Self {
        let inv_mass = if mass > 0.0 { 1.0 / mass } else { 0.0 };
        let inv_inertia = [
            if inertia_diag[0] > 0.0 {
                1.0 / inertia_diag[0]
            } else {
                0.0
            },
            if inertia_diag[1] > 0.0 {
                1.0 / inertia_diag[1]
            } else {
                0.0
            },
            if inertia_diag[2] > 0.0 {
                1.0 / inertia_diag[2]
            } else {
                0.0
            },
        ];
        Self {
            handle,
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            lin_vel: Vec3::ZERO,
            ang_vel: Vec3::ZERO,
            mass,
            inv_mass,
            inv_inertia_diag: inv_inertia,
            damping_linear: 0.0,
            damping_angular: 0.0,
            accumulated_force: Vec3::ZERO,
            accumulated_torque: Vec3::ZERO,
            sleep: SleepState::Active,
            frames_below_threshold: 0,
            slot_index,
        }
    }

    /// 构造静态体（`inv_mass = 0` / `inv_inertia = 0`）；永不睡眠。
    #[inline]
    #[must_use]
    pub const fn new_static(handle: BodyHandle, slot_index: u32) -> Self {
        Self {
            handle,
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            lin_vel: Vec3::ZERO,
            ang_vel: Vec3::ZERO,
            mass: 0.0,
            inv_mass: 0.0,
            inv_inertia_diag: [0.0; 3],
            damping_linear: 0.0,
            damping_angular: 0.0,
            accumulated_force: Vec3::ZERO,
            accumulated_torque: Vec3::ZERO,
            sleep: SleepState::Static,
            frames_below_threshold: 0,
            slot_index,
        }
    }

    /// 是否为静态体（`inv_mass == 0`）。
    #[inline]
    #[must_use]
    pub fn is_static(&self) -> bool {
        self.inv_mass == 0.0
    }

    /// 设置线 / 角阻尼系数（单位 `1/s`；`0.0` = 无阻尼）。
    ///
    /// 衰减因子由 [`Solver::apply_damping`](crate::Solver::apply_damping) 按
    /// `1 / (1 + k * dt)` 计算 —— 与 `gvpe-dynamics` 的 `apply_damping`、
    /// `gvpe-ffi` 的 `GVPE_STEP_FLAG_APPLY_DAMPING` **同一套语义**。
    ///
    /// 负值按「无阻尼」处理（`Solver::apply_damping` 只在 `k > 0.0` 时施加）。
    pub const fn set_damping(&mut self, linear: f32, angular: f32) {
        self.damping_linear = linear;
        self.damping_angular = angular;
    }

    /// 当前 `Transform`。
    #[inline]
    #[must_use]
    pub const fn transform(&self) -> Transform {
        Transform::new(self.position, self.rotation)
    }

    /// 给定世界系向量 `w` 在 body 局部系下表示（用 `rotation.conjugate()` 反旋）。
    #[inline]
    #[must_use]
    pub fn world_to_local_vec(&self, w: Vec3) -> Vec3 {
        self.rotation.conjugate().rotate_vec3(w)
    }
}

/// 刚体 sleep 状态。
///
/// 依据 [`GVPE-DOC-07`] §6.4：连续 N 帧速度低于阈值 → `Sleeping`；
/// `Sleeping` body 从 island 活跃计数中排除，直到新接触 / 新外力唤醒。
///
/// 语义（per `02_physics_ontology.md` §6）：`Sleeping` 是 `State` 而非永久 `Property`。
///
/// [`GVPE-DOC-07`]: ../../../docs/02_modules/07_solver_design.md
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SleepState {
    /// 静态体（`inv_mass == 0`），永不睡眠，永不积分位移。
    Static,
    /// 活跃体，参与求解。
    #[default]
    Active,
    /// 睡眠体：跳过积分、跳过求解，岛内计数排除。
    Sleeping,
}

/// `BodySlab`：body 池。`Slab<RigidBody>` 的薄封装，提供 `iter` / `iter_active` 视图。
#[derive(Debug)]
pub struct BodySlab {
    slab: Slab<RigidBody>,
    /// 单调递增的槽位分配游标。
    ///
    /// **为什么不能用 `slab.active_count()`**：`active_count` 会在 `remove`
    /// 后**变小**，于是「删掉一个再新增一个」会让新 body 拿到一个已被在用
    /// body 占用的 `slot_index`。而 `Solver` 的冲量 scratch 正是按
    /// `slot_index` 索引的（见 `Solver::solve`），撞槽位等于两个 body 的
    /// 冲量被累加进同一格 —— 表现为静默的错误冲量，极难定位。
    /// 游标只增不减，配合 `Slab` 的槽位复用，保证任一时刻在用 body 的
    /// `slot_index` **两两不同**。
    next_slot: u32,
}

impl Default for BodySlab {
    fn default() -> Self {
        Self::new()
    }
}

impl BodySlab {
    /// 构造空 slab。
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slab: Slab::new(),
            next_slot: 0,
        }
    }

    /// 预分配容量。
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            slab: Slab::with_capacity(capacity),
            next_slot: 0,
        }
    }

    /// 分配 dynamic body。
    pub fn insert_dynamic(
        &mut self,
        mass: f32,
        inertia_diag: [f32; 3],
    ) -> Result<(gvpe_core::BodyHandle, u32), crate::SolverError> {
        let slot_index = self.take_slot();
        let h = self.slab.allocate(RigidBody::new_dynamic(
            gvpe_core::BodyHandle::INVALID, // 由 body_slab 重新映射；此处用 INVALID 占位
            slot_index,
            mass,
            inertia_diag,
        ));
        // 重新构造以写入正确 handle
        let body = self
            .slab
            .get_mut(h)
            .map_err(|_| crate::SolverError::BodyNotFound {
                index: h.index,
                generation: h.generation,
            })?;
        body.handle = h.into_core_handle();
        Ok((body.handle, slot_index))
    }

    /// 分配 static body。
    pub fn insert_static(&mut self) -> Result<(gvpe_core::BodyHandle, u32), crate::SolverError> {
        let slot_index = self.take_slot();
        let h = self.slab.allocate(RigidBody::new_static(
            gvpe_core::BodyHandle::INVALID,
            slot_index,
        ));
        let body = self
            .slab
            .get_mut(h)
            .map_err(|_| crate::SolverError::BodyNotFound {
                index: h.index,
                generation: h.generation,
            })?;
        body.handle = h.into_core_handle();
        Ok((body.handle, slot_index))
    }

    /// 取下一个槽位号并推进游标。
    ///
    /// `u32::MAX` 处回绕到 `0` 而不是 panic：撞槽位的前提是「同一时刻有
    /// 40 亿个在用 body」，那之前内存早已耗尽，回绕与不回的差别不可观测，
    /// 而 panic 会把一个理论上不可达的 OOM 表现变成可触发路径。
    const fn take_slot(&mut self) -> u32 {
        let slot = self.next_slot;
        self.next_slot = self.next_slot.wrapping_add(1);
        slot
    }

    /// 槽位分配游标（下一个将被分配的 `slot_index`）。
    ///
    /// 求解器据此给冲量 scratch 定尺寸 —— **不能用** [`Self::len`]：
    /// `len` 是活跃 body 数，而 scratch 必须按**槽位上界**开，
    /// 否则 `slot_index >= len` 的 body 冲量会被静默丢弃。
    #[inline]
    #[must_use]
    pub const fn slot_high_water(&self) -> usize {
        self.next_slot as usize
    }

    /// 取出 body 引用。
    pub fn get(&self, handle: gvpe_core::BodyHandle) -> Option<&RigidBody> {
        let sh = gvpe_memory::SlabHandle {
            index: handle.index,
            generation: handle.generation,
        };
        self.slab.get(sh).ok()
    }

    /// 取出 body 可变引用。
    pub fn get_mut(&mut self, handle: gvpe_core::BodyHandle) -> Option<&mut RigidBody> {
        let sh = gvpe_memory::SlabHandle {
            index: handle.index,
            generation: handle.generation,
        };
        self.slab.get_mut(sh).ok()
    }

    /// 释放 body。
    pub fn remove(&mut self, handle: gvpe_core::BodyHandle) -> Result<(), crate::SolverError> {
        let sh = gvpe_memory::SlabHandle {
            index: handle.index,
            generation: handle.generation,
        };
        self.slab
            .free(sh)
            .map_err(|_| crate::SolverError::BodyNotFound {
                index: handle.index,
                generation: handle.generation,
            })
    }

    /// 当前 body 总数（活跃 slot 数）。
    #[must_use]
    pub fn len(&self) -> usize {
        self.slab.active_count()
    }

    /// 是否无 body。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slab.active_count() == 0
    }

    /// 活跃 body 迭代器（filter by `SleepState::Active`）。
    pub fn iter_active(&self) -> impl Iterator<Item = &RigidBody> {
        self.slab.iter().filter_map(|(_, b)| {
            if matches!(b.sleep, SleepState::Active) {
                Some(b)
            } else {
                None
            }
        })
    }

    /// 全部 body 迭代器。
    pub fn iter(&self) -> impl Iterator<Item = &RigidBody> {
        self.slab.iter().map(|(_, b)| b)
    }

    /// 全部 body 可变迭代器。
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut RigidBody> {
        self.slab.iter_mut().map(|(_, b)| b)
    }
}

// ───────── gvpe_memory::SlabHandle ↔ gvpe_core::BodyHandle 互转 ─────────
//
// 避免在 `gvpe-memory` / `gvpe-core` 之间引入循环依赖；`SlabHandle` 与 `BodyHandle`
// 字段同形（index: u32, generation: u32），可直接位重建。
trait SlabHandleExt {
    fn into_core_handle(self) -> gvpe_core::BodyHandle;
}

impl SlabHandleExt for gvpe_memory::SlabHandle {
    #[inline]
    fn into_core_handle(self) -> gvpe_core::BodyHandle {
        gvpe_core::BodyHandle::new(self.index, self.generation)
    }
}
