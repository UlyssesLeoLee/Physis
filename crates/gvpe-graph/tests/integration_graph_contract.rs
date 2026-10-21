//! `gvpe-graph` 回归 —— 容器契约 + 遍历语义。
//!
//! 背景：`gvpe-graph` 此前**没有集成测试文件**（回归覆盖全部塞在 `src/tests.rs`
//! 单元测试模块里）。本文件以"crate 外部调用方视角"重建不变量基线。
//!
//! 覆盖的不变量：
//! - **容器不变量**：`NodeId` 互异、`EdgeId` 互异、边的 `src` / `dst` 必存在。
//! - **错误契约**：各类非法输入返回哪一族 `GraphError` 变体（`src` 先于 `dst` 校验）。
//! - **邻接语义**：`neighbors` 只看**出边**、去重保序；入边不出现在邻居表里。
//! - **遍历语义**：`bounded_dfs_collect` 的 preorder 精确序列 + 深度；
//!   `bounded_bfs_collect` 的层结构；`max_depth == N` 恰好访问深度 `0..N-1`。
//! - **退化输入**：孤立节点、环、自环、多重边均不导致重复访问 / 无限循环。
//!
//! 已知缺口另立文件：`known_gap_walker_semantics.rs`。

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

use gvpe_graph::{
    Edge, EdgeId, Graph, GraphError, GraphTraverser, GraphWalker, Node, NodeId, RelationKind,
};

/// 测试用节点 payload。
#[derive(Clone, Debug)]
struct TestNode {
    /// 节点 ID。
    id: NodeId,
    /// 节点标签。
    name: &'static str,
}

impl Node for TestNode {
    fn id(&self) -> NodeId {
        self.id
    }
    fn label(&self) -> &'static str {
        self.name
    }
}

/// 测试用边 payload。
#[derive(Clone, Debug)]
struct TestEdge {
    /// 边 ID。
    id: EdgeId,
    /// 源节点。
    src: NodeId,
    /// 目标节点。
    dst: NodeId,
    /// 关系类型。
    rel: RelationKind,
}

impl Edge for TestEdge {
    fn id(&self) -> EdgeId {
        self.id
    }
    fn relation(&self) -> RelationKind {
        self.rel
    }
    fn src(&self) -> NodeId {
        self.src
    }
    fn dst(&self) -> NodeId {
        self.dst
    }
    fn label(&self) -> &'static str {
        "test-edge"
    }
}

/// 节点 ID 构造。
fn nid(v: u64) -> NodeId {
    NodeId::new(v)
}

/// 边 ID 构造。
fn eid(v: u64) -> EdgeId {
    EdgeId::new(v)
}

/// 构造测试节点。
fn node(v: u64) -> TestNode {
    TestNode {
        id: nid(v),
        name: "n",
    }
}

/// 构造测试边。
fn edge(id: u64, src: u64, dst: u64) -> TestEdge {
    TestEdge {
        id: eid(id),
        src: nid(src),
        dst: nid(dst),
        rel: RelationKind::HasProperty,
    }
}

/// 构造"菱形 + 尾巴"图：
///
/// ```text
/// 1 ──e1──▶ 2 ──e3──▶ 4
/// │          ▲          (4 为叶子)
/// └──e2──▶ 3 ──e4──▶ 5
/// ```
fn diamond_graph() -> Graph<TestNode, TestEdge> {
    let mut g: Graph<TestNode, TestEdge> = Graph::new();
    for i in 1u64..=5 {
        g.add_node(node(i)).expect("节点 ID 唯一");
    }
    g.add_edge(edge(1, 1, 2)).expect("端点存在");
    g.add_edge(edge(2, 1, 3)).expect("端点存在");
    g.add_edge(edge(3, 2, 4)).expect("端点存在");
    g.add_edge(edge(4, 3, 5)).expect("端点存在");
    g
}

// ============================================================================
// 容器不变量
// ============================================================================

#[test]
fn add_node_returns_the_node_own_id() {
    let mut g: Graph<TestNode, TestEdge> = Graph::new();
    let returned = g.add_node(node(42)).expect("首次添加");
    assert_eq!(returned, nid(42));
    assert_eq!(g.node_count(), 1);
    assert_eq!(g.edge_count(), 0);
    assert!(g.contains_node(nid(42)));
    assert!(!g.contains_node(nid(43)));
    assert!(!g.contains_edge(eid(1)));
    // 节点 payload 可取回，且 id / label 与定义一致。
    let payload = g.node_payload(nid(42)).expect("节点存在");
    assert_eq!(payload.id(), nid(42));
    assert_eq!(payload.label(), "n");
}

#[test]
fn duplicate_node_id_is_rejected() {
    let mut g: Graph<TestNode, TestEdge> = Graph::new();
    g.add_node(node(1)).expect("首次添加");
    let err = g.add_node(node(1)).expect_err("重复 ID 必须被拒");
    assert!(
        matches!(err, GraphError::DuplicateNode(id) if id == nid(1)),
        "期望 DuplicateNode，实际 {err:?}"
    );
    // 失败不得改变容器状态。
    assert_eq!(g.node_count(), 1);
}

#[test]
fn duplicate_edge_id_is_rejected() {
    let mut g: Graph<TestNode, TestEdge> = Graph::new();
    g.add_node(node(1)).expect("节点");
    g.add_node(node(2)).expect("节点");
    g.add_edge(edge(7, 1, 2)).expect("首次添加");
    let err = g.add_edge(edge(7, 1, 2)).expect_err("重复边 ID 必须被拒");
    assert!(
        matches!(err, GraphError::DuplicateEdge(id) if id == eid(7)),
        "期望 DuplicateEdge，实际 {err:?}"
    );
    assert_eq!(g.edge_count(), 1);
}

#[test]
fn edge_with_unknown_endpoint_is_rejected() {
    let mut g: Graph<TestNode, TestEdge> = Graph::new();
    g.add_node(node(1)).expect("节点");

    // 源端点未知。
    let err = g.add_edge(edge(1, 99, 1)).expect_err("未知 src 必须被拒");
    assert!(
        matches!(err, GraphError::UnknownEndpoint(id, "src") if id == nid(99)),
        "期望 UnknownEndpoint(src=99)，实际 {err:?}"
    );

    // 目标端点未知。
    let err = g.add_edge(edge(1, 1, 98)).expect_err("未知 dst 必须被拒");
    assert!(
        matches!(err, GraphError::UnknownEndpoint(id, "dst") if id == nid(98)),
        "期望 UnknownEndpoint(dst=98)，实际 {err:?}"
    );

    // 两端都未知时，src 先被校验。
    let err = g.add_edge(edge(1, 97, 96)).expect_err("未知端点必须被拒");
    assert!(
        matches!(err, GraphError::UnknownEndpoint(id, "src") if id == nid(97)),
        "期望优先报 src，实际 {err:?}"
    );

    // 失败不得留下边。
    assert_eq!(g.edge_count(), 0);
}

#[test]
fn unknown_lookup_returns_matching_error_variants() {
    let g: Graph<TestNode, TestEdge> = Graph::new();
    assert!(matches!(
        g.node_payload(nid(1)).expect_err("节点不存在"),
        GraphError::UnknownNode(id) if id == nid(1)
    ));
    assert!(matches!(
        g.edge_payload(eid(1)).expect_err("边不存在"),
        GraphError::UnknownEdge(id) if id == eid(1)
    ));
    assert!(matches!(
        g.outgoing_edges(nid(1)).expect_err("节点不存在"),
        GraphError::UnknownNode(id) if id == nid(1)
    ));
    assert!(matches!(
        g.incoming_edges(nid(1)).expect_err("节点不存在"),
        GraphError::UnknownNode(id) if id == nid(1)
    ));
    assert!(matches!(
        g.neighbors(nid(1)).expect_err("节点不存在"),
        GraphError::UnknownNode(id) if id == nid(1)
    ));
}

#[test]
fn empty_graph_reports_empty_state() {
    let g: Graph<TestNode, TestEdge> = Graph::new();
    assert!(g.is_empty());
    assert_eq!(g.node_count(), 0);
    assert_eq!(g.edge_count(), 0);
    assert_eq!(g.stats().node_count, 0);
    assert_eq!(g.stats().edge_count, 0);
    assert_eq!(g.all_node_ids().len(), 0);
}

#[test]
fn stats_track_container_growth() {
    let g = diamond_graph();
    assert_eq!(g.node_count(), 5);
    assert_eq!(g.edge_count(), 4);
    assert_eq!(g.stats().node_count, 5);
    assert_eq!(g.stats().edge_count, 4);
    assert!(!g.is_empty());
}

// ============================================================================
// 邻接语义
// ============================================================================

#[test]
fn outgoing_and_incoming_edges_follow_insertion_order() {
    let g = diamond_graph();
    assert_eq!(
        g.outgoing_edges(nid(1)).expect("节点存在"),
        &[eid(1), eid(2)]
    );
    assert_eq!(g.outgoing_edges(nid(2)).expect("节点存在"), &[eid(3)]);
    assert!(g.outgoing_edges(nid(4)).expect("节点存在").is_empty());
    assert_eq!(g.incoming_edges(nid(2)).expect("节点存在"), &[eid(1)]);
    assert_eq!(g.incoming_edges(nid(4)).expect("节点存在"), &[eid(3)]);
    assert!(g.incoming_edges(nid(1)).expect("节点存在").is_empty());
}

#[test]
fn neighbors_are_outgoing_only_and_deduplicated() {
    let g = diamond_graph();
    // 出边邻居，按首次出现顺序。
    assert_eq!(g.neighbors(nid(1)).expect("节点存在"), vec![nid(2), nid(3)]);
    assert_eq!(g.neighbors(nid(2)).expect("节点存在"), vec![nid(4)]);
    // 有入边但无出边的节点：邻居表为空（图为**有向**图）。
    assert_eq!(g.neighbors(nid(4)).expect("节点存在"), Vec::<NodeId>::new());
    assert_eq!(g.neighbors(nid(5)).expect("节点存在"), Vec::<NodeId>::new());
}

#[test]
fn neighbors_deduplicate_multi_edges_and_keep_self_loop() {
    let mut g: Graph<TestNode, TestEdge> = Graph::new();
    g.add_node(node(1)).expect("节点");
    g.add_node(node(2)).expect("节点");
    // 两条 1 → 2（不同边 ID，允许多重边）。
    g.add_edge(edge(1, 1, 2)).expect("边");
    g.add_edge(edge(2, 1, 2)).expect("边");
    // 自环 1 → 1。
    g.add_edge(edge(3, 1, 1)).expect("边");

    // 去重后只剩 2 和 1（自环的 dst = 1 也是邻居）。
    assert_eq!(g.neighbors(nid(1)).expect("节点存在"), vec![nid(2), nid(1)]);
}

#[test]
fn node_and_edge_iterators_follow_insertion_order() {
    let g = diamond_graph();
    let node_ids: Vec<NodeId> = g.nodes().map(|(id, _)| id).collect();
    assert_eq!(node_ids, vec![nid(1), nid(2), nid(3), nid(4), nid(5)]);
    assert_eq!(g.all_node_ids(), node_ids);

    let edge_ids: Vec<EdgeId> = g.edges().map(|(id, _)| id).collect();
    assert_eq!(edge_ids, vec![eid(1), eid(2), eid(3), eid(4)]);

    // payload 与 ID 对应。
    let payload = g.edge_payload(eid(3)).expect("边存在");
    assert_eq!(payload.src(), nid(2));
    assert_eq!(payload.dst(), nid(4));
    assert_eq!(payload.relation(), RelationKind::HasProperty);
}

// ============================================================================
// 遍历语义
// ============================================================================

#[test]
fn bounded_dfs_collect_yields_exact_preorder_and_depths() {
    let g = diamond_graph();
    let order = g.bounded_dfs_collect(nid(1), 10).expect("DFS");
    // preorder：1 →(e1) 2 →(e3) 4 → 回到 1 的第二个孩子 3 →(e4) 5
    assert_eq!(
        order.order,
        vec![
            (nid(1), 0),
            (nid(2), 1),
            (nid(4), 2),
            (nid(3), 1),
            (nid(5), 2),
        ]
    );
    assert_eq!(order.visited_count, 5);
    assert_eq!(order.visited_count, order.order.len());
    assert_eq!(
        order.nodes().collect::<Vec<NodeId>>(),
        vec![nid(1), nid(2), nid(4), nid(3), nid(5)]
    );
}

#[test]
fn bounded_bfs_collect_yields_exact_layer_structure() {
    let g = diamond_graph();
    let order = g.bounded_bfs_collect(nid(1), 10).expect("BFS");
    assert_eq!(
        order.layers,
        vec![vec![nid(1)], vec![nid(2), nid(3)], vec![nid(4), nid(5)],]
    );
    assert_eq!(
        order.order,
        vec![
            (nid(1), 0),
            (nid(2), 1),
            (nid(3), 1),
            (nid(4), 2),
            (nid(5), 2),
        ]
    );
    // layers 展平后与 order 的节点序列一致。
    let flat: Vec<NodeId> = order.layers.iter().flatten().copied().collect();
    assert_eq!(flat, order.nodes().collect::<Vec<NodeId>>());
}

#[test]
fn max_depth_n_visits_exactly_depth_zero_to_n_minus_one() {
    let g = diamond_graph();

    // max_depth = 1 → 只有起点。
    let dfs = g.bounded_dfs_collect(nid(1), 1).expect("DFS");
    assert_eq!(dfs.order, vec![(nid(1), 0)]);

    // max_depth = 2 → 深度 0 与 1。
    let dfs = g.bounded_dfs_collect(nid(1), 2).expect("DFS");
    assert_eq!(dfs.order, vec![(nid(1), 0), (nid(2), 1), (nid(3), 1)]);

    // max_depth = 3 → 深度 0..2（已覆盖全图）。
    let dfs = g.bounded_dfs_collect(nid(1), 3).expect("DFS");
    assert_eq!(dfs.visited_count, 5);
    assert!(dfs.order.iter().all(|(_, d)| *d < 3));

    // BFS 侧同一语义。
    let bfs = g.bounded_bfs_collect(nid(1), 1).expect("BFS");
    assert_eq!(bfs.layers, vec![vec![nid(1)]]);
    let bfs = g.bounded_bfs_collect(nid(1), 2).expect("BFS");
    assert_eq!(bfs.layers, vec![vec![nid(1)], vec![nid(2), nid(3)]]);
    let bfs = g.bounded_bfs_collect(nid(1), 3).expect("BFS");
    assert_eq!(bfs.layers.len(), 3);
    assert!(bfs.order.iter().all(|(_, d)| *d < 3));
}

#[test]
fn zero_max_depth_is_rejected_by_both_traversals() {
    let g = diamond_graph();
    assert!(matches!(
        g.bounded_dfs(nid(1), 0, |_| true)
            .expect_err("max_depth=0 必须被拒"),
        GraphError::ZeroMaxDepth(0)
    ));
    assert!(matches!(
        g.bounded_bfs(nid(1), 0, |_| true)
            .expect_err("max_depth=0 必须被拒"),
        GraphError::ZeroMaxDepth(0)
    ));
    assert!(matches!(
        g.bounded_dfs_collect(nid(1), 0)
            .expect_err("max_depth=0 必须被拒"),
        GraphError::ZeroMaxDepth(0)
    ));
    assert!(matches!(
        g.bounded_bfs_collect(nid(1), 0)
            .expect_err("max_depth=0 必须被拒"),
        GraphError::ZeroMaxDepth(0)
    ));
}

#[test]
fn unknown_start_node_is_rejected() {
    let g = diamond_graph();
    assert!(matches!(
        g.bounded_dfs_collect(nid(999), 5).expect_err("起点必须存在"),
        GraphError::UnknownNode(id) if id == nid(999)
    ));
    assert!(matches!(
        g.bounded_bfs_collect(nid(999), 5).expect_err("起点必须存在"),
        GraphError::UnknownNode(id) if id == nid(999)
    ));
}

#[test]
fn isolated_node_yields_single_visit_and_single_layer() {
    let mut g: Graph<TestNode, TestEdge> = Graph::new();
    g.add_node(node(1)).expect("节点");
    g.add_node(node(2)).expect("节点");
    // 节点 2 孤立（无入边也无出边）。

    let dfs = g.bounded_dfs_collect(nid(2), 10).expect("DFS");
    assert_eq!(dfs.order, vec![(nid(2), 0)]);
    assert_eq!(dfs.visited_count, 1);

    let bfs = g.bounded_bfs_collect(nid(2), 10).expect("BFS");
    assert_eq!(bfs.layers, vec![vec![nid(2)]]);
    assert_eq!(bfs.order, vec![(nid(2), 0)]);
}

#[test]
fn cycle_does_not_revisit_nodes() {
    // 7 → 8 → 7
    let mut g: Graph<TestNode, TestEdge> = Graph::new();
    g.add_node(node(7)).expect("节点");
    g.add_node(node(8)).expect("节点");
    g.add_edge(edge(1, 7, 8)).expect("边");
    g.add_edge(edge(2, 8, 7)).expect("边");

    let dfs = g.bounded_dfs_collect(nid(7), 10).expect("DFS");
    assert_eq!(dfs.order, vec![(nid(7), 0), (nid(8), 1)]);
    assert_eq!(dfs.visited_count, 2);

    let bfs = g.bounded_bfs_collect(nid(7), 10).expect("BFS");
    assert_eq!(bfs.order, vec![(nid(7), 0), (nid(8), 1)]);
}

#[test]
fn self_loop_does_not_revisit_node() {
    // 9 → 9（自环）+ 9 → 10
    let mut g: Graph<TestNode, TestEdge> = Graph::new();
    g.add_node(node(9)).expect("节点");
    g.add_node(node(10)).expect("节点");
    g.add_edge(edge(1, 9, 9)).expect("边");
    g.add_edge(edge(2, 9, 10)).expect("边");

    let dfs = g.bounded_dfs_collect(nid(9), 10).expect("DFS");
    assert_eq!(dfs.order, vec![(nid(9), 0), (nid(10), 1)]);

    let bfs = g.bounded_bfs_collect(nid(9), 10).expect("BFS");
    assert_eq!(bfs.order, vec![(nid(9), 0), (nid(10), 1)]);
}

#[test]
fn multi_edge_between_same_pair_visits_dst_once() {
    // 11 → 12 两条边（不同 ID）。
    let mut g: Graph<TestNode, TestEdge> = Graph::new();
    g.add_node(node(11)).expect("节点");
    g.add_node(node(12)).expect("节点");
    g.add_edge(edge(1, 11, 12)).expect("边");
    g.add_edge(edge(2, 11, 12)).expect("边");

    let dfs = g.bounded_dfs_collect(nid(11), 10).expect("DFS");
    assert_eq!(dfs.order, vec![(nid(11), 0), (nid(12), 1)]);
    assert_eq!(dfs.visited_count, 2);

    let bfs = g.bounded_bfs_collect(nid(11), 10).expect("BFS");
    assert_eq!(bfs.order, vec![(nid(11), 0), (nid(12), 1)]);
}

// ============================================================================
// TraversalEvent 载荷
// ============================================================================

#[test]
fn traversal_event_carries_via_edge_and_depth() {
    let g = diamond_graph();
    let mut events: Vec<(NodeId, Option<EdgeId>, usize, bool)> = Vec::new();
    g.bounded_dfs(nid(1), 10, |event| {
        events.push((
            event.node_id,
            event.via_edge,
            event.depth,
            event.edge.is_some(),
        ));
        true
    })
    .expect("DFS");

    assert_eq!(events.len(), 5);
    // 根节点：无入边、无边载荷、深度 0。
    assert_eq!(events[0], (nid(1), None, 0, false));
    // 非根节点：有入边、有边载荷。
    assert_eq!(events[1], (nid(2), Some(eid(1)), 1, true));
    assert_eq!(events[2], (nid(4), Some(eid(3)), 2, true));
    assert_eq!(events[3], (nid(3), Some(eid(2)), 1, true));
    assert_eq!(events[4], (nid(5), Some(eid(4)), 2, true));
}

#[test]
fn traversal_event_depth_limit_helper_matches_depth_semantics() {
    let g = diamond_graph();
    let mut flags: Vec<(NodeId, bool)> = Vec::new();
    g.bounded_dfs(nid(1), 2, |event| {
        flags.push((event.node_id, event.is_at_depth_limit(2)));
        true
    })
    .expect("DFS");

    // max_depth = 2 时：深度 0 的节点 `0 + 1 >= 2` 为 false，深度 1 的节点为 true。
    assert_eq!(flags, vec![(nid(1), false), (nid(2), true), (nid(3), true)]);
}

// ============================================================================
// 连通分量（有向视角：通过出边可达）
// ============================================================================

#[test]
fn connected_components_use_outgoing_reachability() {
    // 分量：{1,2,4} / {3,5} / {6 孤点}
    let mut g: Graph<TestNode, TestEdge> = Graph::new();
    for i in 1u64..=6 {
        g.add_node(node(i)).expect("节点");
    }
    g.add_edge(edge(1, 1, 2)).expect("边");
    g.add_edge(edge(2, 2, 4)).expect("边");
    g.add_edge(edge(3, 3, 5)).expect("边");

    let comps = g.connected_components();
    assert_eq!(comps.len(), 3);
    assert_eq!(comps[0].0.get(), 0);
    assert_eq!(comps[0].1, vec![nid(1), nid(2), nid(4)]);
    assert_eq!(comps[1].0.get(), 1);
    assert_eq!(comps[1].1, vec![nid(3), nid(5)]);
    assert_eq!(comps[2].0.get(), 2);
    assert_eq!(comps[2].1, vec![nid(6)]);
}

#[test]
fn connected_components_on_empty_graph_is_empty() {
    let g: Graph<TestNode, TestEdge> = Graph::new();
    assert!(g.connected_components().is_empty());
}
