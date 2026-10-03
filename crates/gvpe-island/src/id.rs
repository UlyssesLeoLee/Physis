//! island 标识类型与接触对类型。
//!
//! 本模块只放"值类型"，不含任何算法；算法在 [`crate::Islands`] 与私有
//! [`crate::union_find`] 中。
//!
//! ## 确定性约定
//!
//! - [`IslandId`] 是 `u32` 的 newtype，`#[repr(transparent)]`，无隐式 padding；
//! - [`ContactPair`] 的两个端点字段是 `pub`，允许调用方直接构造字面量；
//!   crate 内所有算法入口都先过 [`ContactPair::normalized`]（保证 `a <= b`）
//!   再排序去重，因此 `(a,b)` / `(b,a)` 两种写法视为同一条边。

use core::fmt;

use gvpe_core::IslandHandle;

/// body 索引：取值区间为 `0..body_count` 的**稠密**下标。
///
/// 与 `gvpe_collision::BodyIndex` 同为 `u32`，但两者是各自独立的类型别名 ——
/// 本 crate 只做拓扑（谁和谁连着），不消费几何，因此不依赖 `gvpe-collision`。
/// 世代校验（use-after-free）由调用方在把 `gvpe_core::BodyHandle` 解析成索引时完成。
pub type BodyIndex = u32;

/// island 编号。
///
/// **编号规则（确定性硬要求）**：构建时按"连通分量的最小 body 索引"升序分配
/// `0, 1, 2, ...`。即 island 0 一定包含 body 0，island 1 是"除 island 0 之外"
/// 分量中最小 body 索引最小者，以此类推。因此编号是
/// `(body_count, 接触对集合)` 的**纯函数**，与接触对的输入顺序、平台、
/// 线程调度都无关（机制见 [`crate::Islands`] 模块文档）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct IslandId(u32);

impl IslandId {
    /// 构造 island 编号。
    ///
    /// 编号语义由 [`Islands::from_contacts`](crate::Islands::from_contacts) 保证；
    /// 本构造器供调用方在"已持有编号"的场景（缓存 / 序列化 / 跨帧比对）下使用。
    #[inline]
    #[must_use]
    pub const fn new(index: u32) -> Self {
        Self(index)
    }

    /// 取出裸编号（`0..island_count`）。
    #[inline]
    #[must_use]
    pub const fn index(self) -> u32 {
        self.0
    }

    /// 转成 `gvpe_core::IslandHandle`，供 `gvpe_scheduler::Stage::run(&[IslandHandle])` 消费。
    ///
    /// **语义提醒**：`gvpe_core::IslandHandle::INVALID` 的判据是 `index == 0`，
    /// 而本 crate 的 island 0 是**合法**编号（`Default` 亦为 0）。跨 crate
    /// 传递时不要用 `IslandHandle::is_invalid()` 判空，用
    /// `Vec<IslandHandle>::is_empty()` 判空。
    #[inline]
    #[must_use]
    pub const fn to_handle(self) -> IslandHandle {
        IslandHandle::new(self.0)
    }

    /// 从 `gvpe_core::IslandHandle` 还原 island 编号（无损）。
    #[inline]
    #[must_use]
    pub const fn from_handle(handle: IslandHandle) -> Self {
        Self(handle.0)
    }
}

impl fmt::Display for IslandId {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "island#{}", self.0)
    }
}

/// 接触对：body `a` 与 body `b` 之间存在接触（或关节）约束。
///
/// 一条 `ContactPair` 在拓扑上等价于无向边 `a — b`。**自环（`a == b`）不会**
/// 把 body 与任何其他 body 连起来，构建时被计入
/// [`IslandStats::self_loops_discarded`](crate::IslandStats) 后丢弃。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContactPair {
    /// 端点 A 的 body 索引。
    pub a: BodyIndex,
    /// 端点 B 的 body 索引。
    pub b: BodyIndex,
}

impl ContactPair {
    /// 构造接触对（**不做**归一化；算法入口内部会调用 [`normalized`](Self::normalized)）。
    #[inline]
    #[must_use]
    pub const fn new(a: BodyIndex, b: BodyIndex) -> Self {
        Self { a, b }
    }

    /// 归一化：保证 `a <= b`。
    ///
    /// 自环 `(x, x)` 归一化后不变。这样 `(a,b)` 与 `(b,a)` 折叠成同一条边，
    /// 是"重复接触对不影响结果"这一不变量的基础。
    #[inline]
    #[must_use]
    pub const fn normalized(self) -> Self {
        if self.a <= self.b {
            self
        } else {
            Self {
                a: self.b,
                b: self.a,
            }
        }
    }

    /// 翻转端点顺序（`(a,b)` → `(b,a)`）。
    #[inline]
    #[must_use]
    pub const fn flipped(self) -> Self {
        Self {
            a: self.b,
            b: self.a,
        }
    }

    /// 是否自环（`a == b`）。
    #[inline]
    #[must_use]
    pub const fn is_self_loop(self) -> bool {
        self.a == self.b
    }
}

impl From<(BodyIndex, BodyIndex)> for ContactPair {
    #[inline]
    fn from(pair: (BodyIndex, BodyIndex)) -> Self {
        Self::new(pair.0, pair.1)
    }
}

impl From<ContactPair> for (BodyIndex, BodyIndex) {
    #[inline]
    fn from(pair: ContactPair) -> Self {
        (pair.a, pair.b)
    }
}
