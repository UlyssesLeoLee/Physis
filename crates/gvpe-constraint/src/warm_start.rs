//! Warm-start 缓存：跨帧复用接触法向行的累积冲量。
//!
//! 依据 [`GVPE-DOC-07`](../../../docs/02_modules/07_solver_design.md) §6.1 /
//! [`GVPE-DOC-17`](../../../docs/04_detailed_design/17_detailed_design.md) §5.2：
//! `build_rows_from_manifold` 用 `prev_lambdas.get(&p.key())` 填充 `lambda`，
//! 求解器随后在帧末保留 `lambda` 供下一帧作初值。
//!
//! ## 确定性（DEC-006）
//!
//! 存储用**按 [`ContactKey`] 升序维护的 `Vec`**，不用 `HashMap`：
//! - 查找是二分（`O(log n)`），与输入顺序无关；
//! - [`WarmStartCache::iter`] 的遍历顺序是键序，与写入顺序无关；
//! - 逐位一致的前提是"同一组接触在两帧之间用同一个键"，而键序稳定只是**必要**
//!   条件之一（另一条件：流形内点序稳定，由 `gvpe_collision` 的位置字典序排序保证）。
//!
//! 写入是 O(n) 线性插入（每帧 O(接触数)），不追求零分配；零分配热路径的落点见
//! `lib.rs` 的 `KNOWN_GAPS` #5。

use core::cmp::Ordering;

use gvpe_core::BodyHandle;
use gvpe_solver::ConstraintRow;

use crate::contact::ContactConstraint;

/// 接触点标识：`(body 对, 流形内点序)`。
///
/// **有序端点不做归一化**：`ContactPoint::normal` 的方向语义是 `a → b`，
/// 交换 `body_a` / `body_b` 会同时翻转法向与雅可比，两者不可互换，
/// 因此键按 `(body_a, body_b, point_index)` 的**有向**三元组构造。
///
/// 字段顺序即排序键顺序：`index` 优先于 `generation`（先用槽位后用世代），
/// 保证与 `BodyHandle` 的字段布局一致且全序唯一。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ContactKey {
    /// 流形的 body A（法向起点侧）。
    pub body_a: BodyHandle,
    /// 流形的 body B（法向终点侧）。
    pub body_b: BodyHandle,
    /// 点在流形内的序号（`0..MAX_CONTACT_POINTS`）。
    pub point_index: u32,
}

impl ContactKey {
    /// 构造接触点键。
    #[inline]
    #[must_use]
    pub const fn new(body_a: BodyHandle, body_b: BodyHandle, point_index: u32) -> Self {
        Self {
            body_a,
            body_b,
            point_index,
        }
    }
}

/// `BodyHandle` 的全序比较（`BodyHandle` 未实现 `Ord`，且本 crate 不能为外部类型实现）。
#[inline]
fn cmp_handle(a: BodyHandle, b: BodyHandle) -> Ordering {
    a.index
        .cmp(&b.index)
        .then_with(|| a.generation.cmp(&b.generation))
}

impl Ord for ContactKey {
    /// 全序：`(body_a.index, body_a.generation, body_b.index, body_b.generation, point_index)`。
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        cmp_handle(self.body_a, other.body_a)
            .then_with(|| cmp_handle(self.body_b, other.body_b))
            .then_with(|| self.point_index.cmp(&other.point_index))
    }
}

impl PartialOrd for ContactKey {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// 缓存条目：键 → 法向累积冲量。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WarmStartEntry {
    /// 接触点键。
    pub key: ContactKey,
    /// 该接触点法向行的累积冲量（首帧 / 无匹配时为 `0.0`）。
    pub lambda: f32,
}

/// 跨帧 warm-start 缓存。
///
/// 典型用法：每帧 [`build`](crate::ContactConstraint) 完成后
/// [`capture`](Self::capture) 一份，下一帧构建时以 `Some(&cache)` 传入
/// [`ContactConstraint::build_with_warm_start`]。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WarmStartCache {
    /// 按 [`ContactKey`] 升序维护的条目（`entries.windows(2)` 恒满足前者 `<` 后者）。
    entries: Vec<WarmStartEntry>,
}

impl WarmStartCache {
    /// 空缓存。
    #[inline]
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// 预分配容量（避免首帧扩容）。
    #[inline]
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: Vec::with_capacity(capacity),
        }
    }

    /// 条目数。
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 是否为空。
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 清空（不释放容量）。
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// 预留容量。
    pub fn reserve(&mut self, additional: usize) {
        self.entries.reserve(additional);
    }

    /// 按键序迭代条目。
    pub fn iter(&self) -> core::slice::Iter<'_, WarmStartEntry> {
        self.entries.iter()
    }

    /// 查一个接触点的法向冲量。
    #[inline]
    #[must_use]
    pub fn get(&self, key: &ContactKey) -> Option<f32> {
        self.entries
            .binary_search_by(|probe| probe.key.cmp(key))
            .ok()
            .map(|idx| self.entries[idx].lambda)
    }

    /// 记录（或覆盖）一个接触点的法向冲量，保持键序。
    ///
    /// `lambda` 非有限时按 `0.0` 记录（定义值），不把 `NaN` 写进缓存。
    pub fn record(&mut self, key: ContactKey, lambda: f32) {
        let lambda = if lambda.is_finite() { lambda } else { 0.0 };
        match self.entries.binary_search_by(|probe| probe.key.cmp(&key)) {
            Ok(idx) => self.entries[idx].lambda = lambda,
            Err(idx) => self.entries.insert(idx, WarmStartEntry { key, lambda }),
        }
    }

    /// 从已求解的 [`ContactConstraint`] 捕获法向冲量。
    ///
    /// 行布局恒为 `[normal, t1, t2]` 三元组（见 `contact` 模块文档），
    /// 故第 `i` 个接触点的法向行下标为 `3 * i`。
    #[must_use]
    pub fn capture(constraint: &ContactConstraint) -> Self {
        let mut cache = Self::with_capacity(constraint.keys().len());
        for (i, key) in constraint.keys().iter().enumerate() {
            let normal_row = constraint.rows()[i * crate::ROWS_PER_CONTACT];
            cache.record(*key, normal_row.lambda);
        }
        cache
    }

    /// 从扁平行 + 键数组捕获（`rows` 必须是 `build_*` 的产出布局）。
    ///
    /// `keys.len() * 3 > rows.len()` 时只捕获能完整取到法向行的部分
    /// （即 `keys.len().min(rows.len() / 3)` 个），不 panic。
    #[must_use]
    pub fn capture_from(keys: &[ContactKey], rows: &[ConstraintRow]) -> Self {
        let complete = core::cmp::min(keys.len(), rows.len() / crate::ROWS_PER_CONTACT);
        let mut cache = Self::with_capacity(complete);
        for (i, key) in keys.iter().take(complete).enumerate() {
            cache.record(*key, rows[i * crate::ROWS_PER_CONTACT].lambda);
        }
        cache
    }
}

impl<'a> IntoIterator for &'a WarmStartCache {
    type Item = &'a WarmStartEntry;
    type IntoIter = core::slice::Iter<'a, WarmStartEntry>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.entries.iter()
    }
}
