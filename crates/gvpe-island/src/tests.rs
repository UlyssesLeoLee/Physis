//! `gvpe-island` v0.10 单元测试。
//!
//! 覆盖：空输入 / 单体 / 多岛 / 全连通 / 三岛混合 / 退化输入（自环、重复、
//! 越界、NaN、Inf、退化 AABB）/ 顺序不变性（静态）/ 幂等重建 / 缓冲复用 /
//! 批次稳定性 / 调度器桥接 / 大规模 smoke。
//!
//! property-based 的顺序不变性覆盖在 `tests/proptest_determinism.rs`
//! （集成测试，只经 crate 公开 API 驱动）。

// 测试模块 lint 集中允许：
// - `clippy::too_many_lines`: 本文件是集中式测试集，按主题分节而非拆分多文件。
#![allow(clippy::too_many_lines)]

use gvpe_math::{Aabb, Vec3};
use pretty_assertions::assert_eq;

use crate::{BodyIndex, ContactPair, IslandBatch, IslandBuildError, IslandId, Islands};

/// 由 `(a, b)` 列表构造接触对。
fn pairs(list: &[(u32, u32)]) -> Vec<ContactPair> {
    list.iter().map(|&(a, b)| ContactPair::new(a, b)).collect()
}

/// 取某 island 的成员（`Vec<BodyIndex>`），便于断言比较。
fn members(islands: &Islands, id: IslandId) -> Vec<BodyIndex> {
    islands.members(id).to_vec()
}

/// 一个以 `origin.x` 为中心、半尺寸 0.5 的立方体 AABB。
fn box_at(x: f32) -> Aabb {
    Aabb::new(Vec3::new(x - 0.5, -0.5, -0.5), Vec3::new(x + 0.5, 0.5, 0.5))
}

// ===== 基础形态 =====

#[test]
fn empty_no_bodies() {
    let islands = Islands::from_contacts(0, &[]);
    assert!(islands.is_empty());
    assert_eq!(islands.count(), 0);
    assert_eq!(islands.body_count(), 0);
    assert_eq!(islands.largest(), None);
    assert_eq!(islands.largest_size(), 0);
    assert_eq!(islands.sizes(), &[] as &[usize]);
    assert_eq!(islands.batches(), &[] as &[IslandBatch]);
    assert_eq!(islands.island_of(0), None);
    assert_eq!(islands.stats().island_count, 0);
    assert_eq!(islands.stats().largest_size, 0);
    assert_eq!(islands.handles().len(), 0);
}

#[test]
fn single_body_singleton() {
    let islands = Islands::from_contacts(1, &[]);
    assert_eq!(islands.count(), 1);
    assert_eq!(islands.island_of(0), Some(IslandId::new(0)));
    assert_eq!(members(&islands, IslandId::new(0)), vec![0]);
    assert_eq!(islands.stats().singleton_count, 1);
    assert_eq!(islands.largest(), Some(IslandId::new(0)));
}

#[test]
fn two_disconnected_islands() {
    // {0,1} 与 {2,3} 两个独立岛。
    let islands = Islands::from_contacts(4, &pairs(&[(0, 1), (2, 3)]));
    assert_eq!(islands.count(), 2);
    assert_eq!(islands.sizes(), &[2, 2]);
    assert_eq!(islands.island_of(0), Some(IslandId::new(0)));
    assert_eq!(islands.island_of(1), Some(IslandId::new(0)));
    assert_eq!(islands.island_of(2), Some(IslandId::new(1)));
    assert_eq!(islands.island_of(3), Some(IslandId::new(1)));
    assert_eq!(islands.stats().contact_pairs_used, 2);
}

#[test]
fn chain_is_single_island() {
    // 0-1-2-3-4 链式传递闭包 → 单岛。
    let islands = Islands::from_contacts(5, &pairs(&[(0, 1), (1, 2), (2, 3), (3, 4)]));
    assert_eq!(islands.count(), 1);
    assert_eq!(members(&islands, IslandId::new(0)), vec![0, 1, 2, 3, 4]);
    assert_eq!(islands.stats().largest_size, 5);
}

#[test]
fn three_island_mixture() {
    // {0,1,2} / {3} / {4,5} / {6} 共 4 个岛（含 singleton 混合）。
    let islands = Islands::from_contacts(7, &pairs(&[(0, 1), (1, 2), (4, 5)]));
    assert_eq!(islands.count(), 4);
    assert_eq!(islands.sizes(), &[3, 1, 2, 1]);
    assert_eq!(members(&islands, IslandId::new(0)), vec![0, 1, 2]);
    assert_eq!(members(&islands, IslandId::new(1)), vec![3]);
    assert_eq!(members(&islands, IslandId::new(2)), vec![4, 5]);
    assert_eq!(members(&islands, IslandId::new(3)), vec![6]);
    assert_eq!(islands.stats().singleton_count, 2);
    assert_eq!(islands.largest(), Some(IslandId::new(0)));
}

#[test]
fn island_id_ordered_by_min_member() {
    // 6 个 body 只有 (4,5) 一条接触 → 必然是 5 个岛 {0}{1}{2}{3}{4,5}。
    // 编号必须按"分量最小成员"升序分配：边先出现的是 {4,5}，但它拿 4 号而不是 0 号。
    let islands = Islands::from_contacts(6, &pairs(&[(4, 5)]));
    assert_eq!(islands.count(), 5);
    assert_eq!(islands.sizes(), &[1, 1, 1, 1, 2]);
    assert_eq!(islands.island_of(0), Some(IslandId::new(0)));
    assert_eq!(islands.island_of(1), Some(IslandId::new(1)));
    assert_eq!(islands.island_of(4), Some(IslandId::new(4)));
    assert_eq!(islands.island_of(5), Some(IslandId::new(4)));
    assert_eq!(members(&islands, IslandId::new(0)), vec![0]);
    assert_eq!(members(&islands, IslandId::new(4)), vec![4, 5]);
    assert_eq!(islands.largest(), Some(IslandId::new(4)));
}

#[test]
fn star_topology_single_island() {
    // 中心 0 + 9 个叶子 → 1 个岛（长链代表元归一化的压力用例）。
    let contacts = pairs(&(1..=9).map(|i| (0u32, i)).collect::<Vec<_>>());
    let islands = Islands::from_contacts(10, &contacts);
    assert_eq!(islands.count(), 1);
    assert_eq!(
        members(&islands, IslandId::new(0)),
        (0..10).collect::<Vec<_>>()
    );
}

#[test]
fn largest_tie_breaks_lowest_id() {
    // 两个 size 相同的大岛 → largest 必须是编号小者。
    let islands = Islands::from_contacts(6, &pairs(&[(0, 1), (2, 3)]));
    assert_eq!(islands.sizes(), &[2, 2, 1, 1]);
    assert_eq!(islands.largest(), Some(IslandId::new(0)));
    assert_eq!(islands.largest_size(), 2);
}

// ===== 退化输入 =====

#[test]
fn self_loop_discarded() {
    let islands = Islands::from_contacts(3, &pairs(&[(1, 1), (0, 2)]));
    assert_eq!(islands.stats().self_loops_discarded, 1);
    // 自环不改变连通性：{0,2} 与 {1}。
    assert_eq!(islands.count(), 2);
    assert_eq!(members(&islands, IslandId::new(0)), vec![0, 2]);
    assert_eq!(members(&islands, IslandId::new(1)), vec![1]);
}

#[test]
fn duplicate_and_reversed_pairs_deduped() {
    let contacts = pairs(&[(0, 1), (1, 0), (0, 1), (1, 0), (0, 1)]);
    let islands = Islands::from_contacts(2, &contacts);
    assert_eq!(islands.count(), 1);
    assert_eq!(islands.stats().contact_pairs_used, 1);
    assert_eq!(islands.stats().self_loops_discarded, 0);
    assert_eq!(members(&islands, IslandId::new(0)), vec![0, 1]);
}

#[test]
fn out_of_range_contacts_discarded() {
    let islands = Islands::from_contacts(2, &pairs(&[(0, 5), (7, 8), (0, 1)]));
    assert_eq!(islands.stats().out_of_range_discarded, 2);
    assert_eq!(islands.stats().contact_pairs_used, 1);
    assert_eq!(islands.count(), 1);
    assert_eq!(members(&islands, IslandId::new(0)), vec![0, 1]);
}

#[test]
fn out_of_range_queries_are_none_or_empty() {
    let islands = Islands::from_contacts(2, &[]);
    assert_eq!(islands.island_of(2), None);
    assert_eq!(islands.island_of(u32::MAX), None);
    assert_eq!(islands.members(IslandId::new(2)), &[] as &[BodyIndex]);
    assert_eq!(
        islands.members(IslandId::new(u32::MAX)),
        &[] as &[BodyIndex]
    );
}

#[test]
fn contact_pair_helpers() {
    let p = ContactPair::new(3, 1);
    assert_eq!(p.normalized(), ContactPair::new(1, 3));
    assert_eq!(p.normalized().flipped(), p);
    assert!(ContactPair::new(2, 2).is_self_loop());
    assert!(!p.is_self_loop());
    assert_eq!(ContactPair::from((7u32, 8u32)), ContactPair::new(7, 8));
    let round: (BodyIndex, BodyIndex) = p.into();
    assert_eq!(round, (3, 1));
}

#[test]
fn from_contacts_checked_rejects_overflow() {
    let err = Islands::from_contacts_checked(usize::MAX, &[]);
    assert_eq!(
        err,
        Err(IslandBuildError::BodyCountOverflow(usize::MAX, u32::MAX))
    );
    let ok = Islands::from_contacts_checked(3, &pairs(&[(0, 2)]));
    assert_eq!(ok.expect("3 body 合法").count(), 2);
}

// ===== AABB 入口（含 NaN / Inf）=====

#[test]
fn from_aabbs_disjoint() {
    let islands = Islands::from_aabbs(&[box_at(0.0), box_at(10.0), box_at(20.0)]);
    assert_eq!(islands.count(), 3);
    assert_eq!(islands.sizes(), &[1, 1, 1]);
    assert_eq!(islands.stats().non_finite_bodies, 0);
}

#[test]
fn from_aabbs_overlapping() {
    // box(0) 与 box(0.5) 重叠；box(20) 独立。
    let islands = Islands::from_aabbs(&[box_at(0.0), box_at(0.5), box_at(20.0)]);
    assert_eq!(islands.count(), 2);
    assert_eq!(members(&islands, IslandId::new(0)), vec![0, 1]);
    assert_eq!(members(&islands, IslandId::new(1)), vec![2]);
    assert_eq!(islands.stats().contact_pairs_used, 1);
}

#[test]
fn from_aabbs_nan_body_is_singleton() {
    let nan_box = Aabb::new(Vec3::new(f32::NAN, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0));
    let islands = Islands::from_aabbs(&[box_at(0.0), nan_box]);
    // NaN body 不与任何 body 连边 → 独立 singleton。
    assert_eq!(islands.count(), 2);
    assert_eq!(islands.island_of(1), Some(IslandId::new(1)));
    assert_eq!(members(&islands, IslandId::new(1)), vec![1]);
    assert_eq!(islands.stats().non_finite_bodies, 1);
    assert_eq!(islands.stats().contact_pairs_used, 0);
}

#[test]
fn from_aabbs_inf_body_is_singleton() {
    let inf_box = Aabb::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(f32::INFINITY, 1.0, 1.0));
    let islands = Islands::from_aabbs(&[box_at(0.0), box_at(0.4), inf_box]);
    assert_eq!(islands.count(), 2);
    assert_eq!(members(&islands, IslandId::new(0)), vec![0, 1]);
    assert_eq!(members(&islands, IslandId::new(1)), vec![2]);
    assert_eq!(islands.stats().non_finite_bodies, 1);
}

#[test]
fn from_aabbs_inverted_box_does_not_connect() {
    // min > max 的退化 AABB：`Aabb::overlaps` 比较自然为 false。
    let inverted = Aabb::new(Vec3::new(10.0, 10.0, 10.0), Vec3::new(-10.0, -10.0, -10.0));
    let islands = Islands::from_aabbs(&[box_at(0.0), inverted]);
    assert_eq!(islands.count(), 2);
    assert_eq!(islands.stats().non_finite_bodies, 0);
    assert_eq!(islands.stats().contact_pairs_used, 0);
}

#[test]
fn from_aabbs_matches_handcrafted_pairs() {
    // box_at 半宽 0.5，中心分别在 x=0.0 / 0.2 / 0.4：两两中心距 0.4 与 0.4 均 < 1.0
    // （即重叠厚度 0.6），所以三对全重叠：{0-1, 0-2, 1-2}。box_at(50.0) 与谁都不重叠。
    let aabbs = [box_at(0.0), box_at(0.2), box_at(0.4), box_at(50.0)];
    let from_boxes = Islands::from_aabbs(&aabbs);
    let from_pairs = Islands::from_contacts(4, &pairs(&[(0, 1), (0, 2), (1, 2)]));
    assert_eq!(from_boxes, from_pairs);
}

// ===== 确定性 / 重建 =====

#[test]
fn static_order_invariance() {
    let forward = pairs(&[(0, 1), (1, 2), (3, 4), (4, 5), (6, 7)]);
    let reversed_input = pairs(&[(7, 6), (5, 4), (4, 3), (2, 1), (1, 0)]);
    let shuffled = pairs(&[(4, 5), (1, 2), (6, 7), (0, 1), (3, 4)]);
    let a = Islands::from_contacts(8, &forward);
    let b = Islands::from_contacts(8, &reversed_input);
    let c = Islands::from_contacts(8, &shuffled);
    assert_eq!(a, b);
    assert_eq!(a, c);
    assert_eq!(a.sizes(), &[3, 3, 2]);
    assert_eq!(members(&a, IslandId::new(0)), vec![0, 1, 2]);
    assert_eq!(members(&a, IslandId::new(1)), vec![3, 4, 5]);
    assert_eq!(members(&a, IslandId::new(2)), vec![6, 7]);
}

#[test]
fn idempotent_rebuild_same_input() {
    let contacts = pairs(&[(0, 1), (1, 2), (4, 5)]);
    let first = Islands::from_contacts(7, &contacts);
    let mut second = first.clone();
    second.rebuild(7, &contacts);
    assert_eq!(first, second);
    second.rebuild(7, &contacts);
    assert_eq!(first, second);
}

#[test]
fn rebuild_reuses_buffer_capacity() {
    let mut islands = Islands::from_contacts(6, &pairs(&[(0, 1), (2, 3), (4, 5)]));
    let (map_cap_before, batches_cap_before) = islands.capacities_for_test();
    assert!(map_cap_before >= 6);
    assert!(batches_cap_before >= 3);

    // 输入不变 → 结果不变（幂等）
    let before = islands.clone();
    islands.rebuild(6, &pairs(&[(0, 1), (2, 3), (4, 5)]));
    assert_eq!(islands, before);

    // 输入变化 → 结果跟着变，但容量只增不减（缓冲复用，不重新分配）
    islands.rebuild(6, &pairs(&[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5)]));
    let (map_cap_after, batches_cap_after) = islands.capacities_for_test();
    assert!(map_cap_after >= map_cap_before);
    assert!(batches_cap_after >= batches_cap_before);
    assert_eq!(islands.count(), 1);
}

#[test]
fn rebuild_with_changed_contacts() {
    // 帧 1：{0,1} | {2,3}
    let mut islands = Islands::from_contacts(4, &pairs(&[(0, 1), (2, 3)]));
    assert_eq!(islands.count(), 2);
    // 帧 2：新增 (1,2) → 全部并成一个岛
    islands.rebuild(4, &pairs(&[(0, 1), (2, 3), (1, 2)]));
    assert_eq!(islands.count(), 1);
    assert_eq!(members(&islands, IslandId::new(0)), vec![0, 1, 2, 3]);
    // 帧 3：全部接触消失 → 4 个 singleton
    islands.rebuild(4, &[]);
    assert_eq!(islands.count(), 4);
    assert_eq!(islands.sizes(), &[1, 1, 1, 1]);
    assert_eq!(islands.stats().singleton_count, 4);
}

#[test]
fn rebuild_body_count_grow_and_shrink() {
    let mut islands = Islands::from_contacts(2, &pairs(&[(0, 1)]));
    islands.rebuild(6, &pairs(&[(0, 1), (4, 5)]));
    assert_eq!(islands.body_count(), 6);
    assert_eq!(islands.count(), 4);
    assert_eq!(islands.sizes(), &[2, 1, 1, 2]);
    assert_eq!(islands.island_of(5), Some(IslandId::new(3)));
    islands.rebuild(1, &[]);
    assert_eq!(islands.body_count(), 1);
    assert_eq!(islands.count(), 1);
    assert_eq!(islands.island_of(1), None);
}

#[test]
fn rebuild_to_zero_bodies() {
    let mut islands = Islands::from_contacts(4, &pairs(&[(0, 1)]));
    islands.rebuild(0, &pairs(&[(0, 1)]));
    assert!(islands.is_empty());
    assert_eq!(islands.stats().island_count, 0);
    assert_eq!(islands.island_of(0), None);
}

// ===== 调度器消费面 =====

#[test]
fn batches_are_stable_and_complete() {
    let islands = Islands::from_contacts(7, &pairs(&[(0, 1), (1, 2), (4, 5)]));
    let batches = islands.batches();
    assert_eq!(batches.len(), islands.count());
    for (idx, batch) in batches.iter().enumerate() {
        // 下标 == 编号，顺序稳定
        assert_eq!(
            batch.island,
            IslandId::new(u32::try_from(idx).unwrap_or(u32::MAX))
        );
        // 成员严格升序
        assert!(
            batch.bodies.windows(2).all(|w| w[0] < w[1]),
            "成员必升序: {batch:?}"
        );
    }
    // 展平后恰好覆盖 0..body_count 且无重复
    let flat: Vec<BodyIndex> = batches
        .iter()
        .flat_map(|b| b.bodies.iter().copied())
        .collect();
    let mut sorted = flat.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted, (0..7).collect::<Vec<_>>());
    assert_eq!(flat.len(), 7);
}

#[test]
fn into_batches_moves_ownership() {
    let islands = Islands::from_contacts(4, &pairs(&[(0, 1), (2, 3)]));
    let batches = islands.into_batches();
    assert_eq!(batches.len(), 2);
    assert_eq!(batches[0].bodies, vec![0, 1]);
    assert_eq!(batches[1].bodies, vec![2, 3]);
}

#[test]
fn handles_bridge_roundtrip() {
    let islands = Islands::from_contacts(5, &pairs(&[(0, 1), (2, 3)]));
    let handles = islands.handles();
    assert_eq!(handles.len(), 3);
    let ids: Vec<IslandId> = handles.iter().map(|&h| IslandId::from_handle(h)).collect();
    assert_eq!(
        ids,
        vec![IslandId::new(0), IslandId::new(1), IslandId::new(2)]
    );
    // to_handle 无损
    assert_eq!(IslandId::new(7).to_handle().0, 7);
    assert_eq!(Islands::from_contacts(0, &[]).handles().len(), 0);
}

#[test]
fn stats_consistency() {
    let islands = Islands::from_contacts(7, &pairs(&[(0, 1), (1, 2), (4, 5), (4, 4), (9, 9)]));
    let stats = islands.stats();
    assert_eq!(stats.body_count, 7);
    assert_eq!(
        stats.island_count,
        u32::try_from(islands.count()).unwrap_or(u32::MAX)
    );
    assert_eq!(stats.largest_size, 3);
    assert_eq!(stats.largest_island, Some(IslandId::new(0)));
    assert_eq!(stats.singleton_count, 2); // {3} 与 {6}
    assert_eq!(stats.contact_pairs_used, 3);
    assert_eq!(stats.self_loops_discarded, 1);
    assert_eq!(stats.out_of_range_discarded, 1);
    assert_eq!(stats.non_finite_bodies, 0);
    let total: usize = islands.sizes().iter().sum();
    assert_eq!(total, 7);
}

// ===== 大规模 smoke + 类型性质 =====

#[test]
fn large_scale_smoke_10k() {
    // 10_000 body = 1000 个 size 10 的岛（每岛 9 条链式边）。
    const ISLANDS: usize = 1000;
    const PER: usize = 10;
    const TOTAL: usize = ISLANDS * PER;
    let mut contacts = Vec::with_capacity(ISLANDS * (PER - 1));
    for island in 0..ISLANDS {
        let base = u32::try_from(island * PER).unwrap_or(u32::MAX);
        for k in 1..PER {
            contacts.push(ContactPair::new(
                base + u32::try_from(k - 1).unwrap_or(u32::MAX),
                base + u32::try_from(k).unwrap_or(u32::MAX),
            ));
        }
    }
    let islands = Islands::from_contacts(u32::try_from(TOTAL).unwrap_or(u32::MAX), &contacts);
    assert_eq!(
        islands.body_count(),
        u32::try_from(TOTAL).unwrap_or(u32::MAX)
    );
    assert_eq!(islands.count(), ISLANDS);
    assert!(islands.sizes().iter().all(|&s| s == PER));
    assert_eq!(islands.stats().singleton_count, 0);
    // 顺序不变性：整体反转输入后仍完全一致
    contacts.reverse();
    let reversed = Islands::from_contacts(u32::try_from(TOTAL).unwrap_or(u32::MAX), &contacts);
    assert_eq!(islands, reversed);
}

#[test]
fn islands_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Islands>();
    assert_send_sync::<IslandId>();
    assert_send_sync::<ContactPair>();
    assert_send_sync::<IslandBatch>();
}
