//! `gvpe-island` property-based 测试：确定性不变性。
//!
//! 目标（per GVPE-DOC-09 §6.1 + crate「确定性优先」硬约束）：**同一接触对集合
//! 无论以什么顺序喂进来，island 编号、成员顺序、批次顺序、统计必须完全一致**。
//!
//! 本文件是集成测试（`tests/`），只经 crate 公开 API 驱动 —— 顺带验证公开 API
//! 足以支撑调用方（含调度器）拿到全部信息。
//!
//! 打乱方式：xorshift64 确定性 PRNG 做 Fisher–Yates 洗牌（种子由 proptest 生成），
//! 不引入额外依赖，也不依赖 `rand` 的实现细节。

// 测试模块 lint 集中允许：
// - `dead_code`: proptest 宏展开时看不见 helper 的引用。
// - `clippy::many_single_char_names`: proptest 与洗牌实现的惯用短名。
// - `clippy::needless_collect` / `clippy::redundant_closure`: proptest 策略组合风格。
#![allow(dead_code)]
#![allow(clippy::many_single_char_names)]
#![allow(clippy::needless_collect)]
#![allow(clippy::redundant_closure)]

use gvpe_island::{ContactPair, IslandId, Islands};
use proptest::prelude::*;

/// 接触对策略：`body_count` 个 body 内的任意端点对（含自环 / 重复 / 反向）。
fn contact_pairs_strategy(body_count: u32) -> impl Strategy<Value = Vec<ContactPair>> {
    let n = body_count.max(1);
    proptest::collection::vec((0..n, 0..n), 0..48)
        .prop_map(|raw| {
            raw.into_iter()
                .map(|(a, b)| ContactPair::new(a, b))
                .collect()
        })
}

/// 确定性洗牌：xorshift64 + Fisher–Yates。
fn shuffle<T>(items: &mut [T], seed: u64) {
    let mut state = if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed };
    for i in (1..items.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let j = (state % (i as u64 + 1)) as usize;
        items.swap(i, j);
    }
}

/// 提取"调用方可见"的完整结果摘要（用于不变性比对）。
fn summary(islands: &Islands) -> (Vec<Option<IslandId>>, Vec<Vec<u32>>, Vec<usize>) {
    let map = (0..islands.body_count())
        .map(|b| islands.island_of(b))
        .collect();
    let members = (0..islands.count())
        .map(|idx| {
            islands
                .members(IslandId::new(u32::try_from(idx).unwrap_or(u32::MAX)))
                .to_vec()
        })
        .collect();
    (map, members, islands.sizes().to_vec())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 96, ..ProptestConfig::default() })]

    /// 顺序不变性主用例：任意 body 数 + 任意接触对集合 + 任意洗牌 → 结果逐字段一致。
    #[test]
    fn order_invariance_under_shuffle(
        body_count in 0u32..24,
        pairs in contact_pairs_strategy(24),
        seed in any::<u64>(),
    ) {
        let mut shuffled = pairs.clone();
        shuffle(&mut shuffled, seed);

        let a = Islands::from_contacts(body_count, &pairs);
        let b = Islands::from_contacts(body_count, &shuffled);

        prop_assert_eq!(&a, &b, "洗牌后必须与原顺序完全一致");
        prop_assert_eq!(summary(&a), summary(&b));
        prop_assert_eq!(a.stats(), b.stats());
    }

    /// 端点翻转不变性：每条边同时以 (a,b) 与 (b,a) 出现 → 连通分量不变。
    ///
    /// 注意断言边界：这里比较的是**连通性**，不是整个 `Islands`（`PartialEq` 含
    /// `IslandStats`）。`self_loops_discarded` / `out_of_range_discarded` 的语义是
    /// "被丢弃的输入条目数"，而本用例的输入把每条边复制成两份，任何**坏**输入
    /// （自环 / 越界）因此必然被丢弃两遍 —— 计数翻倍是正确行为，不是确定性缺陷。
    /// 规范化后真正生效的边集合则必须完全一致，故断言 `contact_pairs_used` 相等。
    #[test]
    fn invariance_under_pair_flip(
        body_count in 0u32..24,
        pairs in contact_pairs_strategy(12),
    ) {
        let mut flipped = Vec::with_capacity(pairs.len() * 2);
        for p in &pairs {
            flipped.push(*p);
            flipped.push(p.flipped());
        }
        let a = Islands::from_contacts(body_count, &pairs);
        let b = Islands::from_contacts(body_count, &flipped);
        prop_assert_eq!(summary(&a), summary(&b), "边翻转 + 复制不得改变连通分量");
        prop_assert_eq!(
            a.stats().contact_pairs_used, b.stats().contact_pairs_used,
            "规范化去重后生效的边数必须一致"
        );
        prop_assert_eq!(a.stats().island_count, b.stats().island_count);
        prop_assert_eq!(a.stats().largest_size, b.stats().largest_size);
    }

    /// 编号规范：island 0 必含 body 0；island 编号按各分量最小成员严格升序。
    #[test]
    fn island_ids_are_canonical(
        body_count in 1u32..24,
        pairs in contact_pairs_strategy(24),
    ) {
        let islands = Islands::from_contacts(body_count, &pairs);
        let count = islands.count();

        // 1) 每个 body 恰好属于一个 island；members 与 island_of 互相一致
        let mut owner: Vec<Option<usize>> = vec![None; body_count as usize];
        for idx in 0..count {
            let id = IslandId::new(u32::try_from(idx).unwrap_or(u32::MAX));
            for &body in islands.members(id) {
                prop_assert!(islands.island_of(body) == Some(id), "成员与反向查询必须一致");
                prop_assert!(owner[body as usize].is_none(), "body 不得属于两个岛");
                owner[body as usize] = Some(idx);
            }
        }
        for body in 0..body_count {
            prop_assert!(owner[body as usize].is_some(), "每个 body 都必须归属某岛");
        }

        // 2) island 0 必含 body 0
        prop_assert_eq!(islands.island_of(0), Some(IslandId::new(0)));

        // 3) 编号按分量最小成员严格升序（规范序）
        let mut last_min = None;
        for idx in 0..count {
            let id = IslandId::new(u32::try_from(idx).unwrap_or(u32::MAX));
            let m = islands.members(id);
            prop_assert!(!m.is_empty(), "不得有空批次");
            let min_body = m[0];
            prop_assert!(m.windows(2).all(|w| w[0] < w[1]), "成员必升序");
            if let Some(prev) = last_min {
                prop_assert!(prev < min_body, "island 编号须按最小成员升序");
            }
            last_min = Some(min_body);
        }

        // 4) sizes 与批次长度一致，统计自洽
        prop_assert_eq!(islands.sizes().len(), count);
        let sum: usize = islands.sizes().iter().sum();
        prop_assert_eq!(sum, body_count as usize);
        prop_assert_eq!(islands.stats().body_count, body_count);
        prop_assert_eq!(islands.stats().island_count, count as u32);
        prop_assert_eq!(islands.largest_size(), islands.stats().largest_size as usize);
    }

    /// 幂等重建：同输入连续 rebuild 两次 → 与首次构建逐字段相等。
    #[test]
    fn rebuild_is_idempotent(
        body_count in 0u32..24,
        pairs in contact_pairs_strategy(24),
    ) {
        let mut islands = Islands::from_contacts(body_count, &pairs);
        islands.rebuild(body_count, &pairs);
        islands.rebuild(body_count, &pairs);
        prop_assert_eq!(islands, Islands::from_contacts(body_count, &pairs));
    }
}
