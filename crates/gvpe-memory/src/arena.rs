//! `Arena<T>`：bump allocator，O(1) 分配 / 重置。
//!
//! 帧 scratch 场景：每帧重置，单帧内 O(1) 分配。
//!
//! **线程局部**：每个 worker 持有一个独立 `Arena`（避免锁竞争）。
//! `AtomicUsize::fetch_add` 仍可作为多线程访问的兜底（参考 `GVPE-DOC-17` §2.1）。
//!
//! **对齐保证（2026-12-21 由 miri 实测补入）**：底层字节缓冲的元素类型是 `u8`
//! （对齐 1），而 `Vec<u8>` 的基址**只保证 1 字节对齐**。若只按「缓冲区偏移」
//! 对齐，得到的是**相对偏移**对齐的地址，**绝对地址**仍可能不满足 `T` 的
//! 对齐要求 —— 往这样的地址写 `T` 是**未定义行为**。
//!
//! miri 实测（`cargo +nightly miri test -p gvpe-memory --lib`）报出：
//! `Undefined Behavior: accessing memory based on pointer with alignment 1,
//! but alignment 4 is required` —— 出错点是 [`Arena::alloc`] 里的 `ptr.write(val)`。
//!
//! 修法：构造时多分配 [`ARENA_MAX_ALIGN`] - 1 字节，把可用区起点**推进到
//! [`ARENA_MAX_ALIGN`] 的整数倍地址**上；此后「偏移按 `align` 对齐」才等价于
//! 「绝对地址按 `align` 对齐」（`align` 是 2 的幂且 `align <= ARENA_MAX_ALIGN`）。

use core::cell::UnsafeCell;
use thiserror::Error;

/// Arena 支持的最大对齐字节数（= `align_of::<u128>()` = 16）。
///
/// 覆盖 Rust 的全部原始类型与常见 POD 类型。`align_of::<T>() > 16` 的类型
/// （例如 `#[repr(align(32))]` 的类型）在 [`Arena::alloc`] / [`Arena::alloc_slice`]
/// 时返回 [`ArenaError::UnsupportedAlignment`] —— 而不是悄悄交出一个未对齐的地址。
pub const ARENA_MAX_ALIGN: usize = 16;

/// Arena 错误。
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ArenaError {
    /// 预分配耗尽。
    #[error("arena overflow: need {needed} bytes, available {available} bytes")]
    Overflow {
        /// 已尝试分配的总字节数（含对齐 padding）。
        needed: usize,
        /// 当前 `Arena` 剩余可用字节数。
        available: usize,
    },
    /// 请求的对齐超过 arena 支持的最大对齐（[`ARENA_MAX_ALIGN`]）。
    ///
    /// arena 的可用区起点在**构造时**就固定到 `ARENA_MAX_ALIGN` 对齐的地址上，
    /// 因此后续分配只能在 `align <= ARENA_MAX_ALIGN` 的范围内做「相对偏移对齐」。
    /// 更大的对齐需要重新分配缓冲区，而那会让**已交出去的 `&mut T` 全部失效** ——
    /// 故只能显式报错，不能静默降级。
    #[error("arena unsupported alignment: need {required} bytes, max {max} bytes")]
    UnsupportedAlignment {
        /// 调用方请求的对齐字节数（`align_of::<T>()`）。
        required: usize,
        /// arena 支持的最大对齐字节数（[`ARENA_MAX_ALIGN`]）。
        max: usize,
    },
}

/// `Arena<T>`：bump allocator。
///
/// 用 `UnsafeCell` 包装可变状态（不要求 `&mut self`）；单线程使用。
pub struct Arena {
    /// 底层字节缓冲。实际分配 `capacity + ARENA_MAX_ALIGN - 1` 字节,
    /// 其中前 `base_offset` 字节是**对齐 padding**,可用区从 `base_offset` 开始。
    buf: UnsafeCell<Vec<u8>>,
    /// 可用区起点相对缓冲起点的偏移（构造后不变）。
    ///
    /// 取值使 `buf.as_ptr() + base_offset` 落在 [`ARENA_MAX_ALIGN`] 的整数倍地址上。
    base_offset: usize,
    /// 可用字节数（= 构造时请求的容量，**不含**对齐 padding）。
    capacity: usize,
    /// 已用字节数（相对**对齐后的**可用区起点；含对齐 padding）。
    cursor: UnsafeCell<usize>,
}

// SAFETY: `Arena` 设计为线程局部（每个 worker 一个），不跨线程共享。
// 若需要跨线程，应使用 thread-local 或显式 `&mut self`。
// `Arena` 自身不含泛型参数 `T`（分配时由调用方指定 `T`），所以 `Send`/`Sync` 只需声明
// 内部存储（`Vec<u8>` 自身已是 `Send + Sync`）即可。
unsafe impl Send for Arena {}
// SAFETY: `Arena` 为线程局部对象（每个 worker 一个），共享 `&Arena` 不会并发访问
// 内部 `UnsafeCell` 的可变状态，故 `Sync` 成立。
unsafe impl Sync for Arena {}

impl Arena {
    /// 构造指定容量的 arena。
    pub fn with_capacity(capacity: usize) -> Self {
        // 多分配 `ARENA_MAX_ALIGN - 1` 字节：把可用区起点推进到对齐边界。
        // `Vec::with_capacity` 至少分配这么多字节,故可用区一定落在分配范围内。
        let slack = ARENA_MAX_ALIGN - 1;
        let total = capacity.saturating_add(slack);
        let mut buf = Vec::with_capacity(total);
        // `Vec` 的元素类型是 `u8`,基址只保证 1 字节对齐;把起点向上取整到
        // `ARENA_MAX_ALIGN` 的整数倍地址,后续的「相对偏移对齐」才是真正的
        // 「绝对地址对齐」。取整后的起点最多前进 `ARENA_MAX_ALIGN - 1` 字节,
        // 故可用区 `[base_offset, base_offset + capacity)` 仍在分配内。
        let addr = buf.as_mut_ptr() as usize;
        let base_offset = (ARENA_MAX_ALIGN - (addr % ARENA_MAX_ALIGN)) % ARENA_MAX_ALIGN;
        Self {
            buf: UnsafeCell::new(buf),
            base_offset,
            capacity,
            cursor: UnsafeCell::new(0),
        }
    }

    /// 可用区基址（保证 [`ARENA_MAX_ALIGN`] 对齐）。
    fn base_ptr(&self) -> *mut u8 {
        // SAFETY: `buf` 是 `Arena` 自身的字段；`&self` 下只读出它的指针，
        // 不产生别名冲突。`base_offset` 构造后不变，故返回的指针稳定。
        unsafe { (*self.buf.get()).as_mut_ptr().add(self.base_offset) }
    }

    /// 分配一个 `T` 值的引用；返回 lifetime = arena 生命周期的 `&mut T`。
    ///
    /// # Safety
    ///
    /// 调用方必须保证：
    /// - `T` 写入时不会 panic（如 `T: Copy` 或不调用 `Drop`）；
    /// - 不持有跨 `reset()` 调用的引用；
    /// - **单线程访问**（`Arena` 自身 `Send + Sync` 仅用于 `thread_local!` 的类型约束，
    ///   不表示内部可变状态是线程安全的；多线程共享需外层同步或每个 worker 独立 `Arena`）。
    #[allow(clippy::mut_from_ref)]
    pub fn alloc<T>(&self, val: T) -> Result<&mut T, ArenaError> {
        let (slot, new_cursor) = self.reserve_aligned::<T>(1)?;

        // SAFETY: `reserve_aligned` 已检查 `new_cursor <= capacity`；
        // `slot` 落在可用区 `[0, capacity)` 内。
        // 可用区基址是 `ARENA_MAX_ALIGN` 对齐的地址,`slot` 又按
        // `align_of::<T>()` 对齐,而 `align_of::<T>()` 是 2 的幂且 `<= ARENA_MAX_ALIGN`
        // ⇒ `base + slot` 满足 `align_of::<T>()` 的对齐要求。
        unsafe {
            *self.cursor.get() = new_cursor;
            let ptr = self.base_ptr().add(slot).cast::<T>();
            ptr.write(val);
            Ok(&mut *ptr)
        }
    }

    /// 永不 panic 版本的 `alloc`：容量不足返 `None`，不消耗 cursor。
    ///
    /// 与 `alloc` 行为差异：失败时**不**回写 cursor 增量（因为从未递增）。
    #[allow(clippy::mut_from_ref)]
    pub fn try_alloc<T>(&self, val: T) -> Option<&mut T> {
        match self.reserve_aligned::<T>(1) {
            Ok((slot, new_cursor)) => {
                // SAFETY: 同 `alloc`。
                unsafe {
                    *self.cursor.get() = new_cursor;
                    let ptr = self.base_ptr().add(slot).cast::<T>();
                    ptr.write(val);
                    Some(&mut *ptr)
                }
            }
            Err(_) => None,
        }
    }

    /// 批量分配 `len` 个 `T` 值的切片。
    ///
    /// 要求 `T: Copy` —— arena 不为 `T` 调用 `drop`，调用方需自行管理元素生命周期。
    /// 容量不足返 [`ArenaError::Overflow`]，不消耗 cursor。
    #[allow(clippy::mut_from_ref)]
    pub fn alloc_slice<T: Copy>(&self, len: usize) -> Result<&mut [T], ArenaError> {
        if len == 0 {
            // 零长切片永远不失败；返回空切片。
            return Ok(&mut []);
        }
        let (slot, new_cursor) = self.reserve_aligned::<T>(len)?;
        // SAFETY: `reserve_aligned` 已校验 `new_cursor <= capacity` 且 `len * size_of::<T>()`
        // 在 `checked_mul` 下未溢出，因此 `[slot, new_cursor)` 范围合法。
        // 对齐理由同 `alloc`。
        unsafe {
            *self.cursor.get() = new_cursor;
            let ptr = self.base_ptr().add(slot).cast::<T>();
            Ok(core::slice::from_raw_parts_mut(ptr, len))
        }
    }

    /// 计算 `count` 个 `T` 所需的对齐偏移 + 新的 cursor。
    ///
    /// 内部辅助函数：集中处理 `checked_mul` / `checked_add` 防止整数 wrap。
    /// 返回 `(aligned_offset, new_cursor)`；容量不足返 [`ArenaError::Overflow`]。
    ///
    /// # Safety
    ///
    /// 调用方负责保证 `count > 0`（本方法不校验），以及最终把 `new_cursor` 写回 cursor。
    fn reserve_aligned<T>(&self, count: usize) -> Result<(usize, usize), ArenaError> {
        let size = core::mem::size_of::<T>();
        let align = core::mem::align_of::<T>();

        // 可用区基址只保证 `ARENA_MAX_ALIGN` 对齐 ⇒ 更大的对齐无法靠
        // 「相对偏移对齐」达成,必须显式报错(见 `ArenaError::UnsupportedAlignment`)。
        if align > ARENA_MAX_ALIGN {
            return Err(ArenaError::UnsupportedAlignment {
                required: align,
                max: ARENA_MAX_ALIGN,
            });
        }

        // count * size_of::<T>() 溢出检查
        let total_bytes = size.checked_mul(count).ok_or(ArenaError::Overflow {
            needed: usize::MAX,
            available: 0,
        })?;

        // SAFETY: 单线程使用，&self 访问内部可变状态是安全的。
        let cursor_ref = self.cursor.get();
        // SAFETY: `cursor_ref` 指向 `Arena` 自身的 `cursor` 字段，读当前游标值不产生别名。
        let current = unsafe { *cursor_ref };

        // 对齐推进（对 align 是 2 的幂，行为良好；非 2 的幂走 slow path）。
        // `current` 是**相对对齐后基址**的偏移,基址是 `ARENA_MAX_ALIGN` 对齐的,
        // 且 `align` 是 2 的幂且 `align <= ARENA_MAX_ALIGN` ⇒ `align | ARENA_MAX_ALIGN`
        // ⇒ 偏移按 `align` 对齐 ⇔ 绝对地址按 `align` 对齐。
        let aligned = if align.is_power_of_two() {
            (current + align - 1) & !(align - 1)
        } else {
            current + ((align - (current % align)) % align)
        };

        // aligned + total_bytes 溢出检查
        let new_cursor = aligned
            .checked_add(total_bytes)
            .ok_or(ArenaError::Overflow {
                needed: usize::MAX,
                available: self.capacity,
            })?;

        if new_cursor > self.capacity {
            return Err(ArenaError::Overflow {
                needed: new_cursor,
                available: self.capacity,
            });
        }

        Ok((aligned, new_cursor))
    }

    /// 重置 cursor（O(1)）。**不**调用 `T::drop`（调用方需自行管理）。
    ///
    /// 重置后**先前交出的 `&mut T` 全部失效**（它们指向已被复用的字节）——
    /// 调用方负责不再持有它们。
    pub fn reset(&mut self) {
        self.cursor = UnsafeCell::new(0);
    }

    /// 当前已分配字节数。
    pub fn used(&self) -> usize {
        // SAFETY: 单线程使用。
        unsafe { *self.cursor.get() }
    }

    /// 容量。
    pub fn capacity(&self) -> usize {
        self.capacity
    }
}

impl Default for Arena {
    fn default() -> Self {
        Self::with_capacity(64 * 1024) // 默认 64 KB
    }
}

impl core::fmt::Debug for Arena {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        // SAFETY: 单线程使用，读 cursor 是只读操作。
        let used = unsafe { *self.cursor.get() };
        // SAFETY: `self.buf.get()` 指向 `Arena` 自身的 `buf` 字段，读取 `capacity()` 是只读操作。
        // 这里刻意打印**原始**容量（= 可用容量 + 对齐 padding），便于排查 padding 开销。
        let raw_capacity = unsafe { (*self.buf.get()).capacity() };
        f.debug_struct("Arena")
            .field("used", &used)
            .field("capacity", &self.capacity)
            .field("raw_capacity", &raw_capacity)
            .field("base_offset", &self.base_offset)
            .finish()
    }
}
