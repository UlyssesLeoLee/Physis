//! BVH 可复用缓冲（`BvhScratch`）的**逐位等价**与**容量复用**验证。
//!
//! 背景：BVH 路径此前每子步重建整棵树，`build_bvh` 每次调用都 `with_capacity` 新建
//! 节点池，且**每个内部节点**再 `to_vec()` 一次排索引 —— 一棵树约 `n` 次分配。
//! `BvhScratch` 把节点池 / 索引排列 / 质心 / 遍历栈四块缓冲交给调用方持有后，
//! 这些分配全部消失。
//!
//! 本文件锁住那条不变量：**改成可复用缓冲后，输出逐元素同序不变**。
//!
//! - fresh 路径 = [`bvh_broad_phase`]：拷贝语义、每次新分配（未改动的对照口径）；
//! - cached 路径 = [`bvh_broad_phase_into`]：`scratch` 复用；
//! - 两者在正常场景、退化输入电池、复用漂移三处都必须**逐元素相等**。
//!
//! 伪随机源为本文件自带的 xorshift32，**不引入任何新依赖**。

use std::alloc::{GlobalAlloc, Layout, System};
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

use gvpe_collision::{bvh_broad_phase, bvh_broad_phase_into, BodyIndex, BvhScratch};
use gvpe_math::{Aabb, Vec3};

// ============================================================================
// 测试专用全局分配计数器
//
// **只存在于本测试二进制**：`#[global_allocator]` 定义在集成测试 crate 里，
// 不进入 `gvpe-collision` 的库构建 / 发布产物，对生产代码零影响。
// ============================================================================

/// 透传 `System` 的分配器，仅在被"布防"时累加分配次数。
struct CountingAlloc;

/// 布防标志：为 `false` 时完全不计数（避免测试框架自身的分配污染读数）。
static ARMED: AtomicBool = AtomicBool::new(false);

/// 布防期间观察到的分配次数。
static ALLOC_COUNT: AtomicU64 = AtomicU64::new(0);

/// 串行化本文件的全部测试：分配计数是**进程级**的，若另一条测试线程同时在
/// 分配，读数会被污染。各测试都很短，串行化的代价可忽略。
static SERIAL: Mutex<()> = Mutex::new(());

// SAFETY: `CountingAlloc` 无状态，行为与 `System` 完全一致；除原子计数外不引入
// 任何额外约束，`alloc` / `dealloc` 的契约由 `System` 直接保证。
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if ARMED.load(Ordering::SeqCst) {
            ALLOC_COUNT.fetch_add(1, Ordering::SeqCst);
        }
        // SAFETY: 原样转发 `System` 的契约。
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if ARMED.load(Ordering::SeqCst) {
            ALLOC_COUNT.fetch_add(1, Ordering::SeqCst);
        }
        // SAFETY: 原样转发 `System` 的契约。
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: 原样转发 `System` 的契约。
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static TEST_ALLOC: CountingAlloc = CountingAlloc;

/// 布防 → 跑 `f` → 撤防，返回期间观察到的分配次数。
fn count_allocs<R>(f: impl FnOnce() -> R) -> (R, u64) {
    ALLOC_COUNT.store(0, Ordering::SeqCst);
    ARMED.store(true, Ordering::SeqCst);
    let out = f();
    ARMED.store(false, Ordering::SeqCst);
    (out, ALLOC_COUNT.load(Ordering::SeqCst))
}

// ============================================================================
// helpers
// ============================================================================

/// xorshift32（Marsaglia）：本文件自带的确定性伪随机源。
struct Xorshift32(u32);

impl Xorshift32 {
    /// 构造：`0` 是 xorshift 的不动点，故强制置最低位。
    const fn new(seed: u32) -> Self {
        Self(seed | 1)
    }

    /// 下一个 `u32`。
    const fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// 下一个 `[0, 1)` 浮点（取高 24 位，跨平台逐位一致）。
    fn next_unit(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// 稀疏场景：网格 + 抖动。半尺寸 0.55 > 网格间距的一半，相邻格**必然**重叠，
/// 故 `n >= 2` 时 pair 集非空（避免"pair 集相等"退化为空集相等）。
fn sparse_scene(n: usize, seed: u32) -> Vec<Aabb> {
    let mut r = Xorshift32::new(seed);
    let side = (n as f32).sqrt().ceil().max(1.0);
    (0..n)
        .map(|i| {
            let center = Vec3::new(
                (i as f32) % side,
                (i as f32 / side).floor(),
                (r.next_unit() - 0.5) * 0.2,
            );
            Aabb::from_center_half_extents(center, Vec3::splat(0.55))
        })
        .collect()
}

/// SAP 最坏场景：X 区间全同（薄板），Y/Z 网格分布。
fn slab_scene(n: usize, seed: u32) -> Vec<Aabb> {
    let mut r = Xorshift32::new(seed);
    let side = (n as f32).sqrt().ceil().max(1.0);
    (0..n)
        .map(|i| {
            let center = Vec3::new(
                (r.next_unit() - 0.5) * 4.0,
                (i as f32) % side,
                (i as f32 / side).floor(),
            );
            Aabb::from_center_half_extents(center, Vec3::new(1000.0, 0.55, 0.55))
        })
        .collect()
}

/// 稠密场景：全部重叠，pair 数 = `n(n-1)/2`。
fn dense_scene(n: usize) -> Vec<Aabb> {
    (0..n)
        .map(|_| Aabb::from_center_half_extents(Vec3::ZERO, Vec3::splat(0.5)))
        .collect()
}

/// 聚簇场景：簇内大量**完全相同**的质心（`n = 257`，非 2 的幂 → median split
/// 高度不均衡），专门压"稳定排序 + 大量 Equal 键"这条路径。
fn cluster_scene(n: usize, seed: u32) -> Vec<Aabb> {
    let mut r = Xorshift32::new(seed);
    (0..n)
        .map(|i| {
            // 每 8 个一簇，簇内坐标完全相同 → 质心大量相等。
            let cluster = (i / 8) as f32;
            let base = Vec3::new(
                (cluster * 3.7) % 29.0,
                (cluster * 7.1) % 23.0,
                (r.next_unit() * 4.0).floor() * 5.0,
            );
            Aabb::from_center_half_extents(base, Vec3::splat(0.9))
        })
        .collect()
}

/// 随机云场景：质心序列**完全无序**（`sparse_scene` 沿选中轴本就近似有序，
/// 会让 `sort_by` 走"已排序"捷径而绕开归并路径 —— 这里专门压那条路径）。
fn cloud_scene(n: usize, seed: u32) -> Vec<Aabb> {
    let mut r = Xorshift32::new(seed);
    (0..n)
        .map(|_| {
            let center = Vec3::new(
                r.next_unit() * 64.0,
                r.next_unit() * 64.0,
                r.next_unit() * 64.0,
            );
            Aabb::from_center_half_extents(center, Vec3::splat(0.6))
        })
        .collect()
}

/// 随机云 + 少量注入 `NaN` 质心：验证"比较器非传递"时 scratch 路径仍逐位一致。
fn cloud_scene_with_nan(n: usize, seed: u32) -> Vec<Aabb> {
    let mut r = Xorshift32::new(seed);
    (0..n)
        .map(|i| {
            // 每 17 个注入一个 NaN 分量（进/出无序位置都有）。
            let x = if i % 17 == 3 {
                f32::NAN
            } else {
                r.next_unit() * 64.0
            };
            let center = Vec3::new(x, r.next_unit() * 64.0, r.next_unit() * 64.0);
            Aabb::from_center_half_extents(center, Vec3::splat(0.6))
        })
        .collect()
}

/// fresh 路径结果（每次新分配，作为对照口径）。
fn fresh(bodies: &[Aabb]) -> Vec<(BodyIndex, BodyIndex)> {
    bvh_broad_phase(bodies)
}

// ============================================================================
// 1. fresh vs cached 逐元素同序 + 复用不漂移
// ============================================================================

#[test]
fn cached_matches_fresh_pairs_exactly() {
    let _guard = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let cases: [(&str, Vec<Aabb>); 5] = [
        ("sparse-997", sparse_scene(997, 0x1234_5678)),
        ("slab-512", slab_scene(512, 0x9abc_def0)),
        ("dense-128", dense_scene(128)),
        ("cluster-257", cluster_scene(257, 0x0bad_c0de)),
        // 关键：质心完全无序，强制走"真归并"路径（而非 std 的"已排序"捷径）。
        ("cloud-997", cloud_scene(997, 0x2468_ace0)),
    ];

    let mut scratch = BvhScratch::default();
    let mut cached: Vec<(BodyIndex, BodyIndex)> = Vec::new();

    for (name, bodies) in &cases {
        let expect = fresh(bodies);
        assert!(!expect.is_empty(), "{name}: 场景必须产出非空 pair 集");

        bvh_broad_phase_into(bodies, &mut scratch, &mut cached);
        assert_eq!(cached, expect, "{name}: 首轮 fresh vs cached 不一致");

        // 连续 5 次 cached：证明复用既不漂移、也不跨轮累积。
        for round in 1..=5 {
            bvh_broad_phase_into(bodies, &mut scratch, &mut cached);
            assert_eq!(cached, expect, "{name}: 第 {round} 轮复用后与 fresh 不一致");
        }
        eprintln!(
            "[equivalence] {name}: n={} pairs={} cached={}",
            bodies.len(),
            expect.len(),
            cached.len()
        );
    }

    // 场景交替：拿上一场景的 scratch 跑下一场景，结果仍须逐位相等。
    for (name, bodies) in cases.iter().rev() {
        bvh_broad_phase_into(bodies, &mut scratch, &mut cached);
        assert_eq!(cached, fresh(bodies), "{name}: 交替场景后与 fresh 不一致");
    }
}

// ============================================================================
// 2. 退化输入电池
// ============================================================================

#[test]
fn cached_matches_fresh_on_degenerate_inputs() {
    let _guard = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let nan = f32::NAN;
    let inf = f32::INFINITY;
    let unit = Aabb::new(Vec3::ZERO, Vec3::splat(1.0));
    let zero_volume = Aabb::from_point(Vec3::new(0.25, 0.25, 0.25));
    let all_same = |n: usize| -> Vec<Aabb> {
        (0..n)
            .map(|_| Aabb::from_point(Vec3::new(3.0, 4.0, 5.0)))
            .collect()
    };

    let cases: Vec<(&str, Vec<Aabb>)> = vec![
        ("empty", vec![]),
        ("single", vec![unit]),
        ("two-identical", vec![unit, unit]),
        ("all-same-point-64", all_same(64)),
        (
            "zero-volume-only",
            (0..8).map(|_| zero_volume).collect::<Vec<Aabb>>(),
        ),
        (
            "nan-min-only",
            vec![
                Aabb::new(Vec3::new(nan, 0.0, 0.0), Vec3::splat(1.0)),
                Aabb::new(Vec3::new(nan, 1.0, 2.0), Vec3::splat(3.0)),
            ],
        ),
        (
            "nan-max-mixed-with-finite",
            vec![
                unit,
                Aabb::new(Vec3::ZERO, Vec3::new(nan, 1.0, 1.0)),
                Aabb::new(Vec3::splat(2.0), Vec3::splat(4.0)),
                Aabb::new(Vec3::splat(-4.0), Vec3::new(-1.0, nan, 1.0)),
            ],
        ),
        (
            "plus-inf-min",
            vec![
                Aabb::new(Vec3::new(inf, 0.0, 0.0), Vec3::new(inf, 1.0, 1.0)),
                unit,
            ],
        ),
        (
            "minus-inf-max",
            vec![
                Aabb::new(Vec3::new(-inf, -1.0, -1.0), Vec3::new(-inf, 0.0, 0.0)),
                unit,
            ],
        ),
        (
            "inf-both-sides-centroid-nan",
            vec![
                // center = (-inf + inf) * 0.5 = NaN → 比较器退化为 Equal。
                Aabb::new(Vec3::new(-inf, -1.0, -1.0), Vec3::new(inf, 1.0, 1.0)),
                unit,
                Aabb::new(Vec3::splat(-2.0), Vec3::splat(2.0)),
                Aabb::new(Vec3::splat(0.5), Vec3::splat(6.0)),
            ],
        ),
        (
            "inverted-min-gt-max",
            vec![
                Aabb::new(Vec3::splat(2.0), Vec3::splat(-2.0)),
                unit,
                Aabb::new(Vec3::splat(1.0), Vec3::splat(0.0)),
            ],
        ),
        (
            "nan-heavy-mix",
            vec![
                Aabb::new(Vec3::new(nan, nan, nan), Vec3::new(nan, nan, nan)),
                unit,
                Aabb::new(Vec3::new(nan, 0.0, 0.0), Vec3::new(inf, 1.0, 1.0)),
                zero_volume,
                Aabb::new(Vec3::new(-inf, 0.0, 0.0), Vec3::new(nan, 1.0, 1.0)),
                Aabb::new(Vec3::splat(0.5), Vec3::splat(0.5)),
            ],
        ),
    ];

    let mut scratch = BvhScratch::default();
    let mut cached: Vec<(BodyIndex, BodyIndex)> = Vec::new();

    for (name, bodies) in &cases {
        let expect = fresh(bodies);
        // 3 轮 cached：同一 scratch + 同一个 out 上反复调用。
        for round in 0..3 {
            bvh_broad_phase_into(bodies, &mut scratch, &mut cached);
            assert_eq!(
                cached, expect,
                "{name}: 第 {round} 轮 fresh vs cached 不一致（fresh={expect:?} cached={cached:?}）"
            );
        }
        eprintln!(
            "[degenerate] {name}: n={} fresh(len={})={expect:?} cached(len={})={cached:?}",
            bodies.len(),
            expect.len(),
            cached.len()
        );
    }
}

/// `out` 必须**先 `clear()` 再填**：`bodies.len() < 2` 的提前返回路径也不例外。
#[test]
fn cached_clears_out_even_on_early_return() {
    let _guard = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut scratch = BvhScratch::default();
    let mut out: Vec<(BodyIndex, BodyIndex)> = vec![(7, 9), (1, 2), (3, 4)];

    // 空输入：走 `len < 2` 提前返回，out 仍须被清空。
    bvh_broad_phase_into(&[], &mut scratch, &mut out);
    assert!(out.is_empty(), "空输入后 out 必须为空，实际={out:?}");

    // 单个 body：同样提前返回。
    let one = [Aabb::from_point(Vec3::ZERO)];
    bvh_broad_phase_into(&one, &mut scratch, &mut out);
    assert!(out.is_empty(), "单 body 后 out 必须为空，实际={out:?}");

    // 预置垃圾后再跑真场景，不得累积。
    let bodies = sparse_scene(64, 0x2468_1357);
    let expect = fresh(&bodies);
    bvh_broad_phase_into(&bodies, &mut scratch, &mut out);
    assert_eq!(out, expect);
    out.push((99, 100));
    bvh_broad_phase_into(&bodies, &mut scratch, &mut out);
    assert_eq!(out, expect, "重复调用后 out 不得累积");
}

// ============================================================================
// 3. 容量复用（可观测证据）
// ============================================================================

#[test]
fn scratch_capacity_is_retained() {
    let _guard = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let big = dense_scene(256); // pair 数 = 256*255/2 = 32640
    let small = sparse_scene(64, 0x0000_beef); // pair 数远小于 big

    let mut scratch = BvhScratch::default();
    let mut out: Vec<(BodyIndex, BodyIndex)> = Vec::new();

    // 第 1 轮：大输入（允许分配，建立容量）。
    bvh_broad_phase_into(&big, &mut scratch, &mut out);
    let out_cap = out.capacity();
    let caps = scratch.capacities();
    let big_len = out.len();
    assert!(out_cap >= big_len, "out 容量应容得下 pair");
    assert!(caps.iter().all(|&c| c > 0), "scratch 五块缓冲都应已分配");
    assert_eq!(out, fresh(&big));

    // 第 2 轮：**更小**的输入 —— 容量必须原封不动，长度必须变小。
    bvh_broad_phase_into(&small, &mut scratch, &mut out);
    assert_eq!(
        out.capacity(),
        out_cap,
        "更小输入后 out 容量必须保留（{out_cap} -> {}）",
        out.capacity()
    );
    assert_eq!(scratch.capacities(), caps, "scratch 缓冲容量必须保留");
    assert!(
        out.len() < big_len,
        "更小输入应产出更少 pair（{} -> {}）",
        big_len,
        out.len()
    );
    assert_eq!(out, fresh(&small), "更小输入的结果仍须与 fresh 一致");

    // 第 3 轮：回到大输入 —— 容量依旧不变（说明第 2 轮没有"缩容"）。
    bvh_broad_phase_into(&big, &mut scratch, &mut out);
    assert_eq!(out.capacity(), out_cap);
    assert_eq!(scratch.capacities(), caps);
    assert_eq!(out.len(), big_len);
    assert_eq!(out, fresh(&big));

    eprintln!(
        "[capacity] out: big(len={big_len}, cap={out_cap}) -> small(len={}) -> big(len={big_len}, cap={out_cap})",
        small.len()
    );
    eprintln!(
        "[capacity] scratch [nodes, indices, centroids, sort_buf, stack] = {caps:?}（三轮不变）"
    );
}

// ============================================================================
// 4. 分配次数实测（**测试专用**分配计数器，见文件头说明）
// ============================================================================

#[test]
fn cached_path_zero_alloc_after_warmup_test_only_alloc_counter() {
    let _guard = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let cases: [(&str, Vec<Aabb>); 5] = [
        ("sparse-512", sparse_scene(512, 0x5eed_0001)),
        ("slab-512", slab_scene(512, 0x5eed_0002)),
        ("dense-128", dense_scene(128)),
        ("cluster-257", cluster_scene(257, 0x5eed_0003)),
        // 关键：质心完全无序，强制走"真归并"路径（而非 std 的"已排序"捷径）。
        ("cloud-997", cloud_scene(997, 0x5eed_0004)),
    ];

    // **阳性对照**：先确认这台计数器确实抓得到分配，否则下面的 0 毫无意义。
    let (probe, control) = count_allocs(|| {
        let v: Vec<u64> = Vec::with_capacity(1024); // 必分配
        v.len()
    });
    assert_eq!(probe, 0);
    assert!(
        control >= 1,
        "分配计数器失效：阳性对照只观察到 {control} 次分配"
    );
    eprintln!("[alloc] 阳性对照：一次 `Vec::with_capacity(1024)` 记到 {control} 次分配");

    let rounds = 8;
    let mut scratch = BvhScratch::default();
    let mut out: Vec<(BodyIndex, BodyIndex)> = Vec::new();

    for (name, bodies) in &cases {
        // 预热：首轮建立 scratch / out 容量（允许分配）。
        bvh_broad_phase_into(bodies, &mut scratch, &mut out);
        let expect = fresh(bodies); // 对照结果在布防前算好（它自己会分配）。
        assert_eq!(out, expect, "{name}: 预热轮就与 fresh 不一致");
        assert!(!expect.is_empty(), "{name}: 场景必须产出非空 pair 集");

        // 布防后连跑 8 轮：只允许出现 scratch / out 容量不足导致的分配。
        let ((), allocs) = count_allocs(|| {
            for _ in 0..rounds {
                bvh_broad_phase_into(bodies, &mut scratch, &mut out);
            }
        });
        assert_eq!(out, expect, "{name}: 稳态输出必须与 fresh 一致");
        eprintln!(
            "[alloc] {name}: n={} pairs={} —— 预热后 {rounds} 轮 bvh_broad_phase_into 分配 {allocs} 次",
            bodies.len(),
            expect.len()
        );
        assert_eq!(
            allocs, 0,
            "{name}: 预热后必须零分配，实测 {allocs} 次 / {rounds} 轮"
        );
    }
}

/// `build_bvh_into` 与 `bvh_broad_phase_into` 交替调用同一 scratch 也须稳定。
#[test]
fn build_into_and_broad_phase_into_share_one_scratch() {
    let _guard = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let bodies = cluster_scene(129, 0xfeed_face);
    let expect = fresh(&bodies);
    let mut scratch = BvhScratch::default();
    let mut out: Vec<(BodyIndex, BodyIndex)> = Vec::new();

    for round in 0..4 {
        // `&Bvh` 的借用止于本轮语句末，随后即可再次可变借用同一个 scratch。
        let tree = gvpe_collision::build_bvh_into(&bodies, &mut scratch);
        let _ = tree;
        bvh_broad_phase_into(&bodies, &mut scratch, &mut out);
        assert_eq!(out, expect, "第 {round} 轮交替调用后与 fresh 不一致");
    }
}

/// 高强度差分：数百个随机规模 × 随机种子的场景，逐个 fresh vs cached 全序比较。
///
/// `build_bvh_into` 的 `InPlace` 路径用手写归并（零分配）替代 `slice::sort_by`，
/// 逐位一致靠的是"稳定排序置换唯一 + 比较器构成严格弱序"。这个测试是对该论断的
/// 经验性加固：场景在 4 种生成器间轮换（无序云 / 重键聚簇 / SAP 薄板 / 高重叠），
/// 规模覆盖 1..=257（含非 2 的幂 → median split 高度不均衡），任一置换分歧都会
/// 在 `assert_eq!` 上暴露。
#[test]
fn many_random_scenes_match_fresh_exactly() {
    let _guard = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut scratch = BvhScratch::default();
    let mut out: Vec<(BodyIndex, BodyIndex)> = Vec::new();
    let mut total_pairs = 0usize;

    for step in 0..300u32 {
        let n = (step as usize * 37) % 257 + 1;
        let seed = step.wrapping_mul(2_654_435_761).wrapping_add(12_345);
        let bodies = match step % 4 {
            0 => cloud_scene(n, seed),
            1 => cluster_scene(n, seed),
            2 => slab_scene(n, seed),
            _ => dense_scene(n / 8 + 1),
        };
        let expect = fresh(&bodies);
        bvh_broad_phase_into(&bodies, &mut scratch, &mut out);
        assert_eq!(
            out,
            expect,
            "step={step} n={bodies_len} 场景与 fresh 不一致",
            bodies_len = bodies.len()
        );
        total_pairs += expect.len();
    }
    eprintln!("[fuzz-diff] 300 个随机场景全部逐元素同序，累计 pair 数 = {total_pairs}");
}

/// 大规模随机云 + 注入 `NaN` 质心：**两侧行为必须一致，包括 panic**。
///
/// 背景：Rust 的 `slice::sort_by` 在比较器**非传递**（`NaN` 与谁都 `Equal`）时
/// 会 panic —— `"user-provided comparison function does not correctly implement a
/// total order"`。这是 `build_bvh` 早就有的行为（它也走 `sort_by`），**不是**本次
/// 改动引入的；`build_bvh_into` 对含 `NaN` 的子集显式退回 std 排序正是为了
/// 保住这份行为。
///
/// 因此本测试不假设"返不返 pair"，只断言 fresh 与 cached **表现一致**：要么两侧
/// 都返回同序 pair，要么两侧都 panic —— 后者同样算行为一致。
#[test]
fn cloud_nan_behaves_identically_to_fresh() {
    let _guard = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let bodies = cloud_scene_with_nan(999, 0x1357_bdf9);
    let mut scratch = BvhScratch::default();
    let mut out: Vec<(BodyIndex, BodyIndex)> = Vec::new();

    let fresh_res = panic::catch_unwind(AssertUnwindSafe(|| fresh(&bodies)));
    let cached_res = panic::catch_unwind(AssertUnwindSafe(|| {
        bvh_broad_phase_into(&bodies, &mut scratch, &mut out);
        out.clone()
    }));

    match (&fresh_res, &cached_res) {
        (Ok(a), Ok(b)) => {
            assert_eq!(a, b, "两侧都返 pair 时必须逐元素同序");
            eprintln!("[nan-cloud] 两侧均未 panic，pairs={}", a.len());
        }
        (Err(_), Err(_)) => {
            // 静音 panic 回显（`catch_unwind` 已捕获，仅避免污染 --nocapture 日志）。
            let _ = panic::take_hook();
            eprintln!("[nan-cloud] 两侧同样 panic（std 总序校验），行为一致");
        }
        _ => panic!("fresh 与 cached 行为不一致：仅一侧 panic"),
    }
}
