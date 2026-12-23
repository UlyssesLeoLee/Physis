//! Warm-start 缓存：跨帧复用接触法向行 / 关节行的累积冲量。
//!
//! 本模块含**两个键空间互不相交的缓存**（不共享条目、不互相查找）：
//!
//! | 缓存 | 键 | 覆盖的行 |
//! |---|---|---|
//! | [`WarmStartCache`] | [`ContactKey`] = `(body_a, body_b, 点序)` | 接触法向行（每接触点 1 个值） |
//! | [`JointWarmStartCache`] | [`JointKey`] = 关节规格全内容 | 关节的**全部行**（按行序对齐，每行 1 个值） |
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
use gvpe_math::Vec3;
use gvpe_solver::ConstraintRow;

use crate::contact::ContactConstraint;
use crate::joint::{compare_joint_specs, JointKind, JointRow, JointSpec};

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

// ============================================================================
// 关节 warm-start
// ============================================================================

/// 单个关节可能展开出的最大行数（= [`JointKind::Fixed`] 的 3 点行 + 3 角行）。
///
/// [`JointLambdas`] 用定长数组存放一个关节的**全部**行冲量，故本常量既是存储宽度，
/// 也是 [`JointWarmStartCache::record`] 的截断上限。未来若新增更宽的关节类型
/// （`Hinge` / `Slider`，见 `lib.rs` 的 `KNOWN_GAPS` #3.1）**必须**同步调大本常量，
/// 否则多出的行会被静默丢弃。测试 `max_joint_rows_covers_every_joint_kind` 钉住这条
/// 不变量，使"新关节种类比缓存宽"变成一条会失败的测试而不是静默的数据丢失。
pub const MAX_JOINT_ROWS: usize = 6;

/// 关节标识：**[`JointSpec`] 的全部内容**（`body_a` / `body_b` / `kind` /
/// `anchor_a` / `anchor_b` / `rest_length` / `compliance`）。
///
/// ## 为什么是"全内容"，而不是更小的键
///
/// 关节在本层**没有**调用方提供的 id（见文末"为什么不用 FFI 的关节 id"），键只能由
/// 规格自身推出来。本 crate 已经在 [`crate::canonicalize_joint_specs`] 里用
/// [`crate::compare_joint_specs`] 把"内容完全相同"的规格**去重**成同一个关节，
/// 因此选全内容等于复用这条既有的同一性判定：
///
/// ```text
/// JointKey::of(a) == JointKey::of(b)  ⟺  compare_joint_specs(a, b) == Ordering::Equal
/// ```
///
/// 该等价不是靠两处独立实现碰巧对上，而是由 [`Ord::cmp`] **直接委托**
/// `compare_joint_specs` 保证（[`JointKey::spec`] 回构规格后比较），故不存在
/// "排序键改了、缓存键没改"的漂移。落在同一个等价类里的规格，本来就是帧级流水线
/// 会合并成一项的东西——所以**本键不引入任何新的碰撞面**。
///
/// 被否掉的两个更小的键，各自会静默错配成什么：
///
/// | 候选键 | 静默错配场景 |
/// |---|---|
/// | `(body_a, body_b)` | C ABI 的关节 id **单调递增、绝不复用**，故同一对 body 上先后存在两个关节是常态；两个互不相干的关节互相继承对方的冲量 |
/// | `(body_a, body_b, kind)` | 同一对 body 上两个 [`JointKind::Point`]（锚点不同）、或 [`JointKind::Point`] 与 [`JointKind::Fixed`] 共存，键相同而冲量互换 |
///
/// ## 失败模式（必须显式知道的两类）
///
/// 1. **内容完全相同的两个关节共用一个键 → last-writer-wins**：同一对 body、同一
///    kind、同一对锚点、同柔度的两个关节，物理上是两个约束，键却相同，于是记录时
///    后者覆盖前者、回填时两者拿到同一份冲量。走标准帧级流水线（先
///    [`crate::canonicalize_joint_specs`]）时这类规格**已被去重，最多存活一个**，
///    故不发生；只有**跳过规范化**、直接对未经规范化的 `&[JointSpec]` 调用
///    [`crate::build_joint_rows_into_with_warm`] 才可能踩到。表现是"冲量被互换"，
///    不是"冲量被丢弃"——两者都会改变解，但互换更隐蔽。
/// 2. **规格任一字段变化 → 冷启动**：锚点移动、`rest_length` 调参、`compliance`
///    改软硬都会产生新键，上一帧的冲量作废。这一侧是安全的（丢 warm start，
///    绝不把旧冲量套到新几何上），但意味着"改一个锚点 = 该关节这一帧冷启动"。
///
/// 另两条边界：
///
/// - **body 槽位回收**：键含 `BodyHandle` 的 `generation`，槽位回收再用时 generation
///   递增 → 新键 → 冷启动。只有 generation 数值回绕到旧值时才可能继承陈旧冲量
///   （`u32` 回绕，实践上不可达）。
/// - **端点不做归一化**：与 [`ContactKey`] 同理，关节行的雅可比以 `body_a` 为 A 侧
///   构造，交换 `body_a` / `body_b` 不是等价变换，故键是**有向**的：
///   `(A, B)` 与 `(B, A)` 是不同的键。
///
/// ## 为什么不用 FFI 的关节 id
///
/// `gvpe-ffi` 的 `next_joint_id` 正是"单调递增、绝不复用"的稳定关节 id，但那个 id
/// 握在 FFI 自己的关节表里：[`JointSpec`] 与 `gvpe_runtime::World` 都没有携带它。
/// 要把它用到本层，必须给 `JointSpec` 加字段（`pub enum` 加字段对所有构造点都是
/// 破坏性变更）或改 `gvpe-runtime` / `gvpe-ffi`（均非本 crate 的所有权范围）。
/// 故本轮用"规格全内容"这一层**可得的最强**身份，并把上面第 1 类失败模式显式写出
/// 并测试，而不是悄悄发一个会错配的键。
#[derive(Clone, Copy, Debug)]
pub struct JointKey {
    /// body A 句柄（行的 A 侧；**有向**，不做端点归一化）。
    pub body_a: BodyHandle,
    /// body B 句柄（行的 B 侧）。
    pub body_b: BodyHandle,
    /// 关节类型。
    pub kind: JointKind,
    /// body A 局部系锚点。
    pub anchor_a: Vec3,
    /// body B 局部系锚点。
    pub anchor_b: Vec3,
    /// 静止长度（**仅** [`JointKind::Distance`] 有效；其余 kind 由
    /// [`JointKey::of`] 归一为 `0.0`）。
    pub rest_length: f32,
    /// 柔度（XPBD 风格；`0` = 硬约束）。
    pub compliance: f32,
    /// 铰链轴（**仅** [`JointKind::Hinge`] 有效；其余 kind 由 [`JointKey::of`]
    /// 归一为 [`Vec3::ZERO`]）。
    ///
    /// **为什么键里必须有轴**：同一对 body 上两个**铰链轴不同**的铰链是**两个
    /// 不同的物理约束**（角行的轴不同 ⇒ 锁住的自由度不同）。若键不含轴,
    /// 它们会被判成同一个键 ⇒ warm-start 的冲量互相顶掉 ⇒ 静默的物理错误。
    ///
    /// **它不影响既有键的顺序**：本类型的 [`Ord`] **委托** `compare_joint_specs`
    /// （见 [`JointKey::spec`]),而 `compare_joint_specs` 把轴排在**最后**,
    /// 既有变体的轴一律为 `None` ⇒ 既有键之间的相对顺序逐位不变。
    pub axis: Vec3,
}

impl JointKey {
    /// 显式构造关节键。
    ///
    /// **参数多于 7 个是有意的**:本构造器的参数与 [`JointKey`] 的字段**一一对应**
    /// （顺序也一致),而字段集合**就是键的身份** —— 少传一个就意味着键缺一维身份
    /// ⇒ 两个不同的关节规格会被判成同一个键 ⇒ warm-start 的冲量互相顶掉 ⇒
    /// 静默的物理错误（见 [`JointKey::axis`] 的说明）。
    /// 故这里**不**用「打包成一个结构体参数」来规避 lint —— 那会把同样的字段
    /// 换个地方放,并不降低误用风险。
    #[inline]
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        body_a: BodyHandle,
        body_b: BodyHandle,
        kind: JointKind,
        anchor_a: Vec3,
        anchor_b: Vec3,
        rest_length: f32,
        compliance: f32,
        axis: Vec3,
    ) -> Self {
        Self {
            body_a,
            body_b,
            kind,
            anchor_a,
            anchor_b,
            rest_length,
            compliance,
            axis,
        }
    }

    /// 从 [`JointSpec`] 派生键（本 crate 推荐的口径）。
    ///
    /// 非 [`JointKind::Distance`] 规格的 `rest_length` 归一为 `0.0`：它不参与行
    /// 生成，却会参与 [`Ord::cmp`]，留着未净化值会让"同一个 Point 规格"派生出两个键。
    #[must_use]
    pub fn of(spec: &JointSpec) -> Self {
        Self {
            body_a: spec.body_a(),
            body_b: spec.body_b(),
            kind: spec.kind(),
            anchor_a: spec.anchor_a(),
            anchor_b: spec.anchor_b(),
            rest_length: spec.rest_length().unwrap_or(0.0),
            compliance: spec.compliance(),
            axis: spec.axis().unwrap_or(Vec3::ZERO),
        }
    }

    /// 回构 [`JointSpec`]（[`Ord::cmp`] 用它委托 `compare_joint_specs`）。
    ///
    /// 字段是 [`JointKey::of`] 的逆运算，因此
    /// `JointKey::of(&key.spec()) == key` 对任何 `rest_length` 都成立——含非
    /// [`JointKind::Distance`] 规格里那个"无效但已归一"的 `0.0`。
    #[must_use]
    pub fn spec(&self) -> JointSpec {
        match self.kind {
            JointKind::Point => JointSpec::Point {
                body_a: self.body_a,
                body_b: self.body_b,
                anchor_a: self.anchor_a,
                anchor_b: self.anchor_b,
                compliance: self.compliance,
            },
            JointKind::Distance => JointSpec::Distance {
                body_a: self.body_a,
                body_b: self.body_b,
                anchor_a: self.anchor_a,
                anchor_b: self.anchor_b,
                rest_length: self.rest_length,
                compliance: self.compliance,
            },
            JointKind::Fixed => JointSpec::Fixed {
                body_a: self.body_a,
                body_b: self.body_b,
                anchor_a: self.anchor_a,
                anchor_b: self.anchor_b,
                compliance: self.compliance,
            },
            JointKind::Hinge => JointSpec::Hinge {
                body_a: self.body_a,
                body_b: self.body_b,
                anchor_a: self.anchor_a,
                anchor_b: self.anchor_b,
                axis: self.axis,
                compliance: self.compliance,
            },
        }
    }
}

/// [`JointKey`] 的相等即 [`compare_joint_specs`] 的 `Ordering::Equal`
/// （故含 `NaN` 的字段退化为"相等"，与 `compare_joint_specs` 的口径逐位一致）。
impl PartialEq for JointKey {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

/// `Eq` 成立：全序比较对同一键恒返回 `Equal`（含 `NaN` 字段，故自反）。
impl Eq for JointKey {}

/// 全序**直接委托** [`compare_joint_specs`]，使键的等价类恒等于帧级规范化的去重类。
///
/// 刻意不 `derive(Hash)`：`Vec3` 未实现 `Hash`，而本缓存是"按键序维护的 `Vec` +
/// 二分查找"，不需要哈希。给含 `f32` 的键手写 `Hash` 还会引入
/// `-0.0 == 0.0` 但哈希不同、`NaN` 哈希随 payload 变化等不一致风险。
impl Ord for JointKey {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        compare_joint_specs(&self.spec(), &other.spec())
    }
}

impl PartialOrd for JointKey {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// 一个关节的**全部行**的累积冲量（按行序对齐）。
///
/// 为什么不只存一个标量：关节会展开成多行且行语义不同——[`JointKind::Fixed`] 的
/// 前 3 行是点行（世界轴 X/Y/Z 的平移约束）、后 3 行是角行（锁相对角速度）。
/// 把点行的冲量套到角行上，正是本项目吃过的"静默重映射"那类 bug 的关节版，故
/// 一行一个值、按行序逐位对齐。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointLambdas {
    /// 行序对齐的冲量（`values[..len]` 有效）。
    values: [f32; MAX_JOINT_ROWS],
    /// 有效长度（`<= MAX_JOINT_ROWS`）。
    len: usize,
}

impl Default for JointLambdas {
    #[inline]
    fn default() -> Self {
        Self {
            values: [0.0; MAX_JOINT_ROWS],
            len: 0,
        }
    }
}

impl JointLambdas {
    /// 空冲量集（`len = 0`）。
    #[inline]
    #[must_use]
    pub const fn new() -> Self {
        Self {
            values: [0.0; MAX_JOINT_ROWS],
            len: 0,
        }
    }

    /// 从一行关节的 [`ConstraintRow::lambda`] 构造（非有限值按 `0.0` 入场）。
    #[must_use]
    pub fn from_rows(rows: &[ConstraintRow]) -> Self {
        let take = rows.len().min(MAX_JOINT_ROWS);
        let mut values = [0.0f32; MAX_JOINT_ROWS];
        for (slot, row) in values.iter_mut().zip(rows.iter()).take(take) {
            *slot = sanitize_lambda(row.lambda);
        }
        Self { values, len: take }
    }

    /// 从裸值构造（非有限值按 `0.0` 入场；超过 [`MAX_JOINT_ROWS`] 截断）。
    #[must_use]
    pub fn from_values(values: &[f32]) -> Self {
        let take = values.len().min(MAX_JOINT_ROWS);
        let mut out = [0.0f32; MAX_JOINT_ROWS];
        for (slot, value) in out.iter_mut().zip(values.iter()).take(take) {
            *slot = sanitize_lambda(*value);
        }
        Self {
            values: out,
            len: take,
        }
    }

    /// 有效行数。
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// 是否为空（无有效行）。
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// 有效值的切片（`&values[..len]`）。
    #[inline]
    #[must_use]
    pub fn values(&self) -> &[f32] {
        &self.values[..self.len()]
    }

    /// 取第 `index` 行的缓存冲量（越界返回 `None`）。
    #[inline]
    #[must_use]
    pub fn get(&self, index: usize) -> Option<f32> {
        self.values().get(index).copied()
    }

    /// 取第 `index` 行可安全用作**初值**的冲量。
    ///
    /// 守卫口径 = "该行自身可行区间内的有限值"，与接触路径同源但符号口径不同：
    ///
    /// - 接触法向行是**单边**的（`lower = 0`），负冲量按定义不可能合法，故
    ///   [`contact`] 路径要求 `is_finite() && > 0.0`；
    /// - 关节行是**双边**的（`lower = -inf`，见 `joint` 模块"关节行的冲量边界"），
    ///   负冲量是合法的"拉"方向冲量，故这里只要求 `is_finite()`。对关节额外加
    ///   `> 0.0` 会静默丢掉全部拉向冲量，把 warm-start 的收益砍掉一半。
    ///
    /// 记录时（[`JointLambdas::from_rows`] / [`from_values`]）已把非有限值净化成
    /// `0.0`，这里的 `is_finite()` 是第二道防线，也是这条策略唯一的落点。
    #[inline]
    #[must_use]
    pub fn warm_lambda(&self, index: usize) -> f32 {
        self.get(index)
            .filter(|lambda| lambda.is_finite())
            .unwrap_or(0.0)
    }
}

/// 冲量净化：非有限值按定义值 `0.0` 入场（与 [`WarmStartCache::record`] 同一口径）。
#[inline]
#[must_use]
fn sanitize_lambda(lambda: f32) -> f32 {
    if lambda.is_finite() {
        lambda
    } else {
        0.0
    }
}

/// 把缓存冲量回填到关节行（按行序逐位对齐）。
///
/// **行数不符 → 整体冷启动**（一行都不写）。行数由 `kind` 唯一决定，而 `kind` 是键的
/// 一部分，故键命中时行数本应恒等；这条长度守卫防的是"调用方手工塞了一个宽度不对的
/// [`JointLambdas`]"这种情况——宁可丢 warm start，也不能把第 1 行的冲量套到第 0 行
/// （那正是本项目吃过的"静默重映射"那类 bug）。
pub fn apply_joint_warm_start(row: &mut JointRow, lambdas: &JointLambdas) {
    let rows = row.rows_mut();
    if lambdas.len() != rows.len() {
        return;
    }
    for (index, r) in rows.iter_mut().enumerate() {
        r.lambda = lambdas.warm_lambda(index);
    }
}

/// 关节 warm-start 缓存条目：键 → 该关节全部行的冲量。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointWarmStartEntry {
    /// 关节键。
    pub key: JointKey,
    /// 该关节的逐行冲量。
    pub lambdas: JointLambdas,
}

/// 关节 warm-start 缓存（跨帧）。
///
/// 典型用法：帧内用 [`crate::build_joint_rows_into_with_warm`] 构建 → 求解 →
/// [`record_rows`](Self::record_rows)（或 [`capture_from`](Self::capture_from)）回写，
/// 下一帧构建时以 `Some(&cache)` 传入。
///
/// 与 [`WarmStartCache`] 一样：存储是**按键序维护的 `Vec`**（不用 `HashMap`），
/// 查找是二分，遍历顺序与写入顺序无关（DEC-006）。
///
/// **尚未接入运行时求解路径**：`gvpe-runtime` 目前仍调用
/// [`crate::build_joint_rows_into`]（冷启动），本缓存还没有生产消费者。见
/// `lib.rs` 的 `KNOWN_GAPS` #10。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JointWarmStartCache {
    /// 按 [`JointKey`] 升序维护的条目（`entries.windows(2)` 恒满足前者 `<` 后者）。
    entries: Vec<JointWarmStartEntry>,
}

impl JointWarmStartCache {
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
    pub fn iter(&self) -> core::slice::Iter<'_, JointWarmStartEntry> {
        self.entries.iter()
    }

    /// 查一个关节的逐行冲量（`None` = 未命中 = 冷启动）。
    #[inline]
    #[must_use]
    pub fn get(&self, key: &JointKey) -> Option<&JointLambdas> {
        self.entries
            .binary_search_by(|probe| probe.key.cmp(key))
            .ok()
            .map(|idx| &self.entries[idx].lambdas)
    }

    /// 查一个关节第 `index` 行的冲量（未命中或越行返回 `None`）。
    #[inline]
    #[must_use]
    pub fn joint_lambda(&self, key: &JointKey, index: usize) -> Option<f32> {
        self.get(key).and_then(|lambdas| lambdas.get(index))
    }

    /// 记录（或覆盖）一个关节的逐行冲量，保持键序。
    ///
    /// 非有限值按 `0.0` 记录；超过 [`MAX_JOINT_ROWS`] 截断（静默丢弃多出的行，
    /// 故 [`apply_joint_warm_start`] 的长度守卫会让该条目整体不生效，而不是错位生效）。
    pub fn record(&mut self, key: JointKey, lambdas: &[f32]) {
        let value = JointLambdas::from_values(lambdas);
        match self.entries.binary_search_by(|probe| probe.key.cmp(&key)) {
            Ok(idx) => self.entries[idx].lambdas = value,
            Err(idx) => self.entries.insert(
                idx,
                JointWarmStartEntry {
                    key,
                    lambdas: value,
                },
            ),
        }
    }

    /// 从一行已求解的关节 [`ConstraintRow`] 记录冲量（取 `row.lambda`）。
    pub fn record_rows(&mut self, key: JointKey, rows: &[ConstraintRow]) {
        let value = JointLambdas::from_rows(rows);
        match self.entries.binary_search_by(|probe| probe.key.cmp(&key)) {
            Ok(idx) => self.entries[idx].lambdas = value,
            Err(idx) => self.entries.insert(
                idx,
                JointWarmStartEntry {
                    key,
                    lambdas: value,
                },
            ),
        }
    }

    /// 从扁平行 + `(键, 行数)` 数组捕获。
    ///
    /// `rows` 必须是 `build_joint_rows_into*` 的**关节段**产出（扁平行缓冲里接触行在
    /// 前，故调用方需自行切出关节段；或直接把该函数产出的缓冲整段传入并让
    /// `keys[i].1` 与之对齐）。触到 `rows` 末尾时**截断而非 panic**，剩余键不记录。
    #[must_use]
    pub fn capture_from(keys: &[(JointKey, u32)], rows: &[ConstraintRow]) -> Self {
        let mut cache = Self::with_capacity(keys.len());
        let mut offset = 0usize;
        for (key, count) in keys {
            let want = (*count as usize).min(MAX_JOINT_ROWS);
            let available = rows.len().saturating_sub(offset);
            let take = want.min(available);
            let mut values = [0.0f32; MAX_JOINT_ROWS];
            for (slot, row) in values.iter_mut().zip(rows[offset..offset + take].iter()) {
                *slot = row.lambda;
            }
            cache.record(*key, &values[..take]);
            offset += take;
            if take < want {
                break;
            }
        }
        cache
    }
}

impl<'a> IntoIterator for &'a JointWarmStartCache {
    type Item = &'a JointWarmStartEntry;
    type IntoIter = core::slice::Iter<'a, JointWarmStartEntry>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.entries.iter()
    }
}
