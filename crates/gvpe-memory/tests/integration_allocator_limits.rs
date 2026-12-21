//! `gvpe-memory` 回归 —— 分配器容量上限 / 复用 / 耗尽边界 / 释放后计数回落。
//!
//! 背景：`crates/gvpe-memory/tests/proptest_allocator.rs` 已覆盖**随机操作序列**下的
//! 不变式（Pool / Slab / Arena 的随机 op 序列）。本文件补的是**确定性具体值**断言：
//! 把容量、复用顺序、错误变体的具体取值钉成可核对的数字。
//!
//! 覆盖的不变量：
//! - **容量上限**：`Arena` 的 `capacity()` / `used()` 精确字节账（含对齐 padding）。
//! - **对齐**：`Arena` 分配的地址满足 `T` 的对齐要求。
//! - **耗尽边界**：`Arena` 溢出返回 `Overflow { needed, available }`，且**不消耗** cursor。
//! - **复用**：`Pool` / `Slab` 的 slot 复用是 **LIFO**（`free_list.pop()` 语义）。
//! - **释放后计数回落**：`active_count` 随 acquire / release 精确增减。
//! - **世代（generation）**：`Slab` free 后世代 +1，陈旧句柄返回具体的
//!   `GenerationMismatch { expected, got }`。

// 测试模块 lint 集中允许：与 `crates/gvpe-core/tests/integration_profile_runtime.rs` 同段说明
#![allow(dead_code)]
#![allow(unused_variables)]
#![allow(unused_parens)]
#![allow(missing_docs)]
#![allow(clippy::float_cmp)]
#![allow(clippy::cast_possible_wrap)]
#![allow(clippy::cast_lossless)]
#![allow(clippy::cast_sign_loss)]
#![allow(clippy::many_single_char_names)]
#![allow(clippy::uninlined_format_args)]
#![allow(clippy::collection_is_never_read)]
#![allow(clippy::double_parens)]
#![allow(clippy::redundant_closure)]
#![allow(clippy::redundant_closure_for_method_calls)]
#![allow(clippy::needless_borrow)]
#![allow(clippy::too_many_lines)]
#![allow(clippy::items_after_statements)]
#![allow(clippy::doc_markdown)]
#![allow(clippy::unnecessary_cast)]
#![allow(clippy::match_wildcard_for_single_variants)]
#![allow(clippy::missing_const_for_fn)]

use gvpe_memory::{Arena, ArenaError, Pool, PoolError, Slab, SlabError, SlabHandle};

// ============================================================================
// Arena：容量上限 + 精确字节账
// ============================================================================

#[test]
fn arena_capacity_and_used_accounting_is_exact() {
    let arena = Arena::with_capacity(64);
    assert!(arena.capacity() >= 64);
    assert_eq!(arena.used(), 0);

    // u32（对齐 4，大小 4）
    {
        let a = arena.alloc::<u32>(1).expect("容量充足");
        assert_eq!(*a, 1);
    }
    assert_eq!(arena.used(), 4);

    // 第二个 u32
    {
        let _b = arena.alloc::<u32>(2).expect("容量充足");
    }
    assert_eq!(arena.used(), 8);

    // u64：cursor 8 已对齐 8 → 无 padding
    {
        let _c = arena.alloc::<u64>(3).expect("容量充足");
    }
    assert_eq!(arena.used(), 16);

    // u16：cursor 16 已对齐 2 → 无 padding
    {
        let _d = arena.alloc::<u16>(4).expect("容量充足");
    }
    assert_eq!(arena.used(), 18);

    // u32：cursor 18 → 向上对齐到 20，产生 2 字节 padding
    {
        let _e = arena.alloc::<u32>(5).expect("容量充足");
    }
    assert_eq!(arena.used(), 24, "used 必须计入对齐 padding");
}

#[test]
fn arena_allocations_honor_type_alignment() {
    let arena = Arena::with_capacity(64);
    // 第一次分配落在缓冲区偏移 0，可作为基址。
    //
    // 用 `std::ptr::from_ref` 取地址而不是 `p as *const T`：后者触发
    // `clippy::ref_as_ptr`（门禁 `-D warnings` 下即 error），且从引用隐式转裸指针
    // 本来就不该出现在断言代码里。两者取到的地址完全相同。
    let base = {
        let p = arena.alloc::<u32>(0).expect("容量充足");
        std::ptr::from_ref(p) as usize
    };
    let p_u64 = {
        let p = arena.alloc::<u64>(0).expect("容量充足");
        std::ptr::from_ref(p) as usize
    };
    let p_u16 = {
        let p = arena.alloc::<u16>(0).expect("容量充足");
        std::ptr::from_ref(p) as usize
    };
    let p_u64_2 = {
        let p = arena.alloc::<u64>(0).expect("容量充足");
        std::ptr::from_ref(p) as usize
    };

    assert_eq!((p_u64 - base) % std::mem::align_of::<u64>(), 0);
    assert_eq!((p_u16 - base) % std::mem::align_of::<u16>(), 0);
    assert_eq!((p_u64_2 - base) % std::mem::align_of::<u64>(), 0);
    // 具体偏移量（含 padding）。
    assert_eq!(p_u64 - base, 8);
    assert_eq!(p_u16 - base, 16);
    assert_eq!(p_u64_2 - base, 24);
}

#[test]
fn arena_overflow_reports_concrete_needed_and_available() {
    let arena = Arena::with_capacity(16);
    let capacity = arena.capacity();
    // 反复分配 u32 直到耗尽。
    let mut err = None;
    for i in 0..100 {
        match arena.alloc::<u32>(i) {
            Ok(_) => {}
            Err(e) => {
                err = Some(e);
                break;
            }
        }
    }
    let err = err.expect("容量 16 必然耗尽");
    match err {
        ArenaError::Overflow { needed, available } => {
            assert_eq!(available, capacity, "available 应等于 arena 容量");
            assert!(
                needed > available,
                "needed {needed} 应大于 available {available}"
            );
            // 溢出后 cursor 停在"再放一个 u32 就不够"的位置，不再增长。
            assert!(arena.used() <= capacity);
            assert!(
                arena.used() + 4 > capacity,
                "used {} 之后应放不下一个 u32",
                arena.used()
            );
        }
        other => panic!("容量不足必须是 Overflow,得到 {other:?}"),
    }
}

#[test]
fn arena_try_alloc_returns_none_and_does_not_consume_cursor_on_failure() {
    let arena = Arena::with_capacity(16);
    // 先填满。
    let mut used_before_fail = None;
    for i in 0..100 {
        if arena.try_alloc::<u32>(i).is_none() {
            used_before_fail = Some(arena.used());
            break;
        }
    }
    let used_at_fail = used_before_fail.expect("容量 16 必然耗尽");
    // 再次尝试仍失败，且 used 不变。
    assert!(arena.try_alloc::<u32>(0).is_none());
    assert_eq!(arena.used(), used_at_fail);
}

#[test]
fn arena_alloc_slice_zero_len_succeeds_without_consuming_cursor() {
    let arena = Arena::with_capacity(16);
    let slice = arena.alloc_slice::<u32>(0).expect("零长切片永不失败");
    assert!(slice.is_empty());
    assert_eq!(arena.used(), 0);
}

#[test]
fn arena_alloc_slice_overflow_does_not_consume_cursor() {
    let arena = Arena::with_capacity(16);
    let err = arena
        .alloc_slice::<u64>(8)
        .expect_err("8 * 8 = 64 字节 > 16 字节容量");
    match err {
        ArenaError::Overflow { needed, available } => {
            assert!(needed >= 64);
            assert_eq!(available, arena.capacity());
        }
        other => panic!("容量不足必须是 Overflow,得到 {other:?}"),
    }
    assert_eq!(arena.used(), 0, "失败的 alloc_slice 不得消耗 cursor");
}

/// 回归测试(2026-12-21 由 miri 实测新增):**绝对地址**必须满足 `T` 的对齐要求。
///
/// 背景:miri 报出 `Undefined Behavior: accessing memory based on pointer with
/// alignment 1, but alignment 4 is required` —— 出错点是 `Arena::alloc` 里的
/// `ptr.write(val)`。根因:底层缓冲是 `Vec<u8>`(元素对齐 1),基址**只保证 1 字节
/// 对齐**;而旧实现只按「缓冲区偏移」对齐,得到的是**相对偏移**对齐的地址 ——
/// **绝对地址**仍可能不满足 `T` 的对齐要求。
///
/// 为什么旧测试查不出来:`arena_allocations_honor_type_alignment` 比较的是
/// **相对第一个分配地址的偏移**(`p_u64 - base`),相对量对齐不代表绝对地址对齐 ——
/// 整个缓冲区一起错位时,相对量照样"对齐"。本测试直接断言绝对地址。
#[test]
fn arena_absolute_addresses_meet_alignment_requirement() {
    let arena = Arena::with_capacity(1024);

    let p_u32 = arena.alloc::<u32>(1).expect("容量充足");
    assert_eq!(
        std::ptr::from_ref(p_u32) as usize % std::mem::align_of::<u32>(),
        0,
        "u32 的绝对地址必须 4 字节对齐"
    );

    let p_u64 = arena.alloc::<u64>(2).expect("容量充足");
    assert_eq!(
        std::ptr::from_ref(p_u64) as usize % std::mem::align_of::<u64>(),
        0,
        "u64 的绝对地址必须 8 字节对齐"
    );

    // u128 的对齐是 16 —— 正好是 arena 支持的最大对齐。
    let p_u128 = arena.alloc::<u128>(3).expect("容量充足");
    assert_eq!(
        std::ptr::from_ref(p_u128) as usize % std::mem::align_of::<u128>(),
        0,
        "u128 的绝对地址必须 16 字节对齐"
    );

    let slice = arena.alloc_slice::<u64>(4).expect("容量充足");
    assert_eq!(
        slice.as_ptr() as usize % std::mem::align_of::<u64>(),
        0,
        "切片的绝对地址必须满足元素对齐"
    );
}

/// 超过 arena 最大对齐(16)的类型必须**显式报错**,而不是给出一个未对齐的地址。
#[test]
fn arena_rejects_alignment_beyond_max() {
    #[repr(align(32))]
    #[derive(Clone, Copy)]
    struct Align32(u64);

    let arena = Arena::with_capacity(256);
    match arena.alloc::<Align32>(Align32(1)) {
        Err(ArenaError::UnsupportedAlignment { required, max }) => {
            assert_eq!(required, 32);
            assert_eq!(max, 16);
        }
        Ok(_) => panic!("对齐 32 超过 arena 上限 16,必须报错"),
        Err(other) => panic!("期望 UnsupportedAlignment,得到 {other:?}"),
    }
    // 失败不得消耗 cursor。
    assert_eq!(arena.used(), 0);
}

#[test]
fn arena_reset_restores_full_capacity_for_reuse() {
    let mut arena = Arena::with_capacity(32);
    let capacity = arena.capacity();
    // 填满。
    while arena.try_alloc::<u32>(1).is_some() {}
    assert_eq!(arena.used(), capacity);

    arena.reset();
    assert_eq!(arena.used(), 0);
    // 重置后可以重新分配到原容量。
    let mut count = 0usize;
    while arena.try_alloc::<u32>(1).is_some() {
        count += 1;
    }
    assert_eq!(count, capacity / 4);
}

// ============================================================================
// Pool：复用顺序 + 容量 + 错误变体
// ============================================================================

#[test]
fn pool_acquire_returns_sequential_indices() {
    let mut pool: Pool<u32> = Pool::new();
    assert_eq!(pool.acquire(10), 0);
    assert_eq!(pool.acquire(20), 1);
    assert_eq!(pool.acquire(30), 2);
    assert_eq!(pool.capacity(), 3);
    assert_eq!(pool.active_count(), 3);
}

#[test]
fn pool_reuses_released_slot_in_lifo_order() {
    let mut pool: Pool<u32> = Pool::new();
    pool.acquire(1);
    pool.acquire(2);
    pool.acquire(3);
    // 释放 0 与 1；`free_list.pop()` ⇒ 后释放的先被复用（LIFO）。
    pool.release(0).expect("槽位非空");
    pool.release(1).expect("槽位非空");
    assert_eq!(pool.active_count(), 1);
    assert_eq!(pool.capacity(), 3, "释放不回收槽位，容量不变");

    assert_eq!(pool.acquire(100), 1, "LIFO：先复用最后释放的槽位");
    assert_eq!(pool.acquire(200), 0, "再复用先前释放的槽位");
    assert_eq!(pool.active_count(), 3);
}

#[test]
fn pool_active_count_falls_back_after_release() {
    let mut pool: Pool<u32> = Pool::new();
    for i in 0..5 {
        pool.acquire(i);
    }
    assert_eq!(pool.active_count(), 5);
    pool.release(2).expect("槽位非空");
    assert_eq!(pool.active_count(), 4);
    pool.release(0).expect("槽位非空");
    pool.release(4).expect("槽位非空");
    assert_eq!(pool.active_count(), 2);
    assert_eq!(pool.capacity(), 5, "容量不随释放收缩");
}

#[test]
fn pool_double_release_and_oob_report_concrete_errors() {
    let mut pool: Pool<u32> = Pool::new();
    pool.acquire(7);
    pool.release(0).expect("首次释放");
    // 二次释放 → EmptySlot。
    assert_eq!(
        pool.release(0).expect_err("二次释放"),
        PoolError::EmptySlot(0)
    );
    // 越界释放 → OutOfBounds(index, len)。
    assert_eq!(
        pool.release(99).expect_err("越界释放"),
        PoolError::OutOfBounds(99, 1)
    );
    // 已释放槽位读取 → EmptySlot。
    assert_eq!(pool.get(0).expect_err("槽位已空"), PoolError::EmptySlot(0));
}

#[test]
fn pool_get_or_insert_with_fills_only_once() {
    let mut pool: Pool<u32> = Pool::new();
    pool.acquire(5);
    pool.release(0).expect("释放");
    let first = pool.get_or_insert_with(0, || 42).expect("槽位存在");
    assert_eq!(*first, 42);
    let second = pool.get_or_insert_with(0, || 99).expect("槽位存在");
    assert_eq!(*second, 42, "已填充的槽位不得被覆盖");
    assert_eq!(pool.active_count(), 1);
}

#[test]
fn pool_iteration_visits_active_slots_in_index_order() {
    let mut pool: Pool<u32> = Pool::new();
    for i in 0..4 {
        pool.acquire(i * 10);
    }
    pool.release(1).expect("释放");
    let visited: Vec<(u32, u32)> = pool.iter().map(|(i, v)| (i, *v)).collect();
    assert_eq!(visited, vec![(0, 0), (2, 20), (3, 30)]);
}

// ============================================================================
// Slab：世代 + 复用 + 陈旧句柄
// ============================================================================

#[test]
fn slab_allocate_free_and_reallocate_advances_generation() {
    let mut slab: Slab<u32> = Slab::new();
    let h0 = slab.allocate(10);
    assert_eq!(
        h0,
        SlabHandle {
            index: 0,
            generation: 0
        }
    );
    let h1 = slab.allocate(20);
    assert_eq!(
        h1,
        SlabHandle {
            index: 1,
            generation: 0
        }
    );
    assert_eq!(slab.active_count(), 2);
    assert_eq!(slab.capacity(), 2);

    // 释放 slot 0 → 世代 +1。
    slab.free(h0).expect("句柄有效");
    assert_eq!(slab.active_count(), 1);
    assert_eq!(slab.capacity(), 2, "释放不回收槽位");

    // 复用 slot 0，但世代已推进。
    let h0_again = slab.allocate(30);
    assert_eq!(h0_again.index, 0, "复用同一 slot 索引");
    assert_eq!(h0_again.generation, 1, "复用后世代 +1");
    assert_ne!(h0, h0_again);
}

#[test]
fn slab_stale_handle_reports_concrete_generation_mismatch() {
    let mut slab: Slab<u32> = Slab::new();
    let h = slab.allocate(1);
    slab.free(h).expect("句柄有效");
    // 陈旧句柄 → expected = 当前世代 1，got = 句柄携带的世代 0。
    assert_eq!(
        slab.get(h).expect_err("陈旧句柄必须被拒"),
        SlabError::GenerationMismatch {
            expected: 1,
            got: 0
        }
    );
    assert_eq!(
        slab.get_mut(h).expect_err("陈旧句柄必须被拒"),
        SlabError::GenerationMismatch {
            expected: 1,
            got: 0
        }
    );
    assert!(!slab.is_valid(h));
}

#[test]
fn slab_double_free_is_rejected_by_generation_mismatch() {
    let mut slab: Slab<u32> = Slab::new();
    let h = slab.allocate(1);
    slab.free(h).expect("首次释放");
    assert_eq!(
        slab.free(h).expect_err("二次释放"),
        SlabError::GenerationMismatch {
            expected: 1,
            got: 0
        }
    );
}

#[test]
fn slab_out_of_bounds_handle_is_rejected() {
    let mut slab: Slab<u32> = Slab::new();
    slab.allocate(1);
    assert_eq!(
        slab.free(SlabHandle {
            index: 42,
            generation: 0
        })
        .expect_err("越界句柄"),
        SlabError::OutOfBounds(42, 1)
    );
    assert_eq!(
        slab.get(SlabHandle {
            index: 42,
            generation: 0
        })
        .expect_err("越界句柄"),
        SlabError::OutOfBounds(42, 1)
    );
}

#[test]
fn slab_reuses_freed_slots_in_lifo_order() {
    let mut slab: Slab<u32> = Slab::new();
    for i in 0..3 {
        slab.allocate(i);
    }
    slab.free(SlabHandle {
        index: 0,
        generation: 0,
    })
    .expect("释放");
    slab.free(SlabHandle {
        index: 1,
        generation: 0,
    })
    .expect("释放");
    assert_eq!(slab.active_count(), 1);

    // LIFO：先复用最后释放的 slot 1。
    let reused = slab.allocate(100);
    assert_eq!(reused.index, 1);
    assert_eq!(reused.generation, 1);
    let reused = slab.allocate(200);
    assert_eq!(reused.index, 0);
    assert_eq!(reused.generation, 1);
}

#[test]
fn slab_iteration_skips_freed_slots_and_keeps_live_generation() {
    let mut slab: Slab<u32> = Slab::new();
    slab.allocate(10);
    slab.allocate(20);
    let freed = slab.allocate(30);
    slab.free(freed).expect("释放");

    let visited: Vec<(SlabHandle, u32)> = slab.iter().map(|(h, v)| (h, *v)).collect();
    assert_eq!(visited.len(), 2);
    assert_eq!(visited[0].0.index, 0);
    assert_eq!(visited[0].1, 10);
    assert_eq!(visited[1].0.index, 1);
    assert_eq!(visited[1].1, 20);

    // 复用后 iter 报告的句柄世代必须与当前 slot 一致。
    let reused = slab.allocate(40);
    let live: Vec<SlabHandle> = slab.active_handles();
    assert!(live.contains(&reused));
    assert!(
        !live.contains(&freed),
        "已释放的旧句柄不得出现在 active_handles 中"
    );
    for h in &live {
        assert!(slab.is_valid(*h), "active_handles 中的句柄必须全部有效");
    }
}
