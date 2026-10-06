//! `gvpe-runtime` 错误类型。
//!
//! ## 与 `55_error_code_catalog.md` §2.9 的对应关系
//!
//! 该表在本 crate 落地前标注为「预留表，crate 重新激活时启用」（见该文件
//! 第 173 行）。实际变体按帧循环的真实失败面收敛：
//!
//! | 目录表变体 | 本 crate 落地情况 |
//! |---|---|
//! | `RuntimeError::StepFailed`（`0x000A_0010`） | **保留**，由 [`RuntimeError::StepFailed`] 承载，并包一层 [`SolverError`] 以便定位到具体原因 |
//! | `RuntimeError::NotInit` / `AlreadyInit` / `AbiMismatch` | **不适用** —— 本 crate 不持有全局单例，也没有跨边界 ABI 版本协商；调用方持有 [`World`] 值，生命周期由值语义保证 |
//!
//! 新增的入参 / 形状类变体在目录表中没有对应行（表的粒度是 ABI 级错误码，
//! 而这些是调用方可直接改参数修正的错误，不需要独立 FFI 错误码）。

use thiserror::Error;

use gvpe_solver::SolverError;

/// 帧循环 / 世界状态错误。
///
/// 不实现 `Eq` —— [`RuntimeError::InvalidTimeStep`] 携带 `f32`（`dt` 原值
/// 必须能带进错误信息才有诊断价值），而 `f32` 不满足 `Eq` 的全等语义
/// （`NaN != NaN` 会让 `Eq` 的自反律失真）。改用 `PartialEq`。
#[derive(Debug, Error, PartialEq)]
pub enum RuntimeError {
    /// body 索引越界（`idx >= body_count`）。
    #[error("body 索引 {index} 越界（body_count = {count}）")]
    BodyOutOfBounds {
        /// 越界索引。
        index: u32,
        /// 当前 body 总数。
        count: u32,
    },

    /// 形状规格不合法（尺寸非正 / 非有限 / 凸包点云为空）。
    #[error("形状规格不合法：{0}")]
    InvalidShape(&'static str),

    /// 时间步长非法（非有限或为负）。
    #[error("时间步长非法：dt = {dt}（必须有限且 >= 0）")]
    InvalidTimeStep {
        /// 传入的 `dt`。
        dt: f32,
    },

    /// body 数量超出 `u32::MAX`（`gvpe-island` 的 `BodyIndex` 上限）。
    #[error("body 数量 {count} 超出 u32::MAX ({max})，无法用 BodyIndex 寻址")]
    BodyCountOverflow {
        /// 实际 body 数。
        count: usize,
        /// 可表示上限。
        max: u32,
    },

    /// 关节规格不合法（自环 / 锚点非有限 / 静止长度非有限 / 与既有关节重复）。
    ///
    /// 与 [`RuntimeError::InvalidShape`] 同源：都是「调用方改一下参数即可修正」
    /// 的入参类错误，不需要独立 FFI 错误码。
    #[error("关节规格不合法：{0}")]
    InvalidJoint(&'static str),

    /// 关节引用的 body 句柄在本世界中不存在（未添加，或已被 `remove_body` 释放）。
    ///
    /// 句柄带 generation，故「槽位被复用」不会被误判成有效引用 ——
    /// 拿旧句柄来建关节会落到本变体，而不是静默绑到新 body 上。
    #[error("关节引用的 body 句柄 {index}:{generation} 在本世界中不存在")]
    JointBodyNotFound {
        /// 句柄 index。
        index: u32,
        /// 句柄 generation。
        generation: u32,
    },

    /// 关节 id 不存在或已失效（`remove_joint` 专用）。
    #[error("关节 id {id} 不存在或已失效（joint_count = {count}）")]
    JointNotFound {
        /// 请求的关节 id。
        id: u32,
        /// 当前活跃关节数。
        count: usize,
    },

    /// 步进内部失败（聚合自下层求解器）。
    ///
    /// 对应 `55_error_code_catalog.md` §2.9 的 `RuntimeError::StepFailed`
    /// （`0x000A_0010`）。
    #[error("步进失败：{0}")]
    StepFailed(#[from] SolverError),
}
