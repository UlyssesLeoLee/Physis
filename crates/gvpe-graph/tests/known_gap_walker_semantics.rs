//! `gvpe-graph` 已知缺口 characterization —— 遍历器文档契约与实现的 3 处偏差。
//!
//! 本文件断言的是**当前真实行为**（实现 + 仓库内既有单元测试共同确认），
//! 并逐条标注与公开文档契约的偏差，交给集成者拍板是否修实现还是修文档。
//!
//! ---
//!
//! ## 缺口 1：DFS 回调返回 `false` 会取消**兄弟节点**，与 `should_continue` 文档相反
//!
//! `crates/gvpe-graph/src/walker.rs` 的 `TraversalEvent::should_continue` 段写：
//!
//! ```text
//! 返回 `false` **立即短路**当前遍历分支（但不取消兄弟分支——DFS 兄弟节点仍会访问；
//! 如需全遍历取消，把 `visited` 全部置 `true` 即可，或用 `bounded_dfs_collect` 一把跑完）。
//! ```
//!
//! 但实现 `walker.rs` 的 `dfs_recurse` 在回调返回 `false` 时执行的是
//! `return Ok(())` —— 直接跳出 `for edge_id in self.outgoing_edges(current)?` 循环，
//! 因此**当前节点的剩余孩子（兄弟）被跳过**。
//!
//! 仓库内既有单元测试 `crates/gvpe-graph/src/tests.rs`
//! （`dfs_callback_short_circuit`，断言 `count == 2`，注释"不继续兄弟 3"）
//! 与实现一致 —— 即**实现与既有测试一致，只有 trait 文档描述相反**。
//!
//! 精确语义（见本文件断言）：回调在节点 X（X 是 P 的孩子）返回 `false` 时，
//! **P 的剩余孩子被跳过**，但 **P 的父节点的剩余孩子仍会访问**。
//!
//! ## 缺口 2：`connected_components` 的分量顺序按**插入顺序**，非节点 ID 升序
//!
//! `crates/gvpe-graph/src/walker.rs` 的 `connected_components` 文档写：
//!
//! ```text
//! 返回 `Vec<(ComponentId, Vec<NodeId>)>`，按首次发现节点 ID 升序排序。
//! ```
//!
//! 但实现按 `all_node_ids()`（`Graph` 的实现是**插入顺序**，见 `graph.rs` 的
//! `nodes()` 迭代器）遍历，因此分量顺序 = **首次发现顺序 = 插入顺序**，
//! 与节点 ID 的数值大小无关。仅当节点恰好按 ID 升序插入时两者才重合。
//!
//! ## 缺口 3：`Graph` 不保留 `NodeId::INVALID` 哨兵
//!
//! `NodeId::INVALID`（值 `0`）被文档描述为"表示'无节点'"的哨兵，但
//! `Graph::add_node` 只校验 ID **唯一**，不校验是否为哨兵值 —— 因此
//! ID 为 0 的节点可以被正常加入，此后 `contains_node(NodeId::INVALID)` 返回 `true`。
//! 把 `NodeId::INVALID` 当作"无节点"哨兵使用的调用方会与真实节点撞库。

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

use gvpe_graph::{Edge, EdgeId, Graph, GraphTraverser, GraphWalker, Node, NodeId, RelationKind};

/// 测试用节点 payload。
#[derive(Clone, Debug)]
struct TestNode {
    /// 节点 ID。
    id: NodeId,
}

/// `Node` trait 实现。
impl Node for TestNode {
    fn id(&self) -> NodeId {
        self.id
    }
    fn label(&self) -> &'static str {
        "n"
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
}

/// `Edge` trait 实现。
impl Edge for TestEdge {
    fn id(&self) -> EdgeId {
        self.id
    }
    fn relation(&self) -> RelationKind {
        RelationKind::HasProperty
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
    TestNode { id: nid(v) }
}

/// 构造测试边。
fn edge(id: u64, src: u64, dst: u64) -> TestEdge {
    TestEdge {
        id: eid(id),
        src: nid(src),
        dst: nid(dst),
    }
}

// ============================================================================
// 缺口 1：DFS 回调 `false` 的真实短路范围
// ============================================================================

#[test]
fn known_gap_dfs_callback_false_cancels_siblings_of_that_node() {
    // 图：1 → 2、1 → 3、2 → 4
    let mut g: Graph<TestNode, TestEdge> = Graph::new();
    for i in 1u64..=4 {
        g.add_node(node(i)).expect("节点");
    }
    g.add_edge(edge(1, 1, 2)).expect("边");
    g.add_edge(edge(2, 1, 3)).expect("边");
    g.add_edge(edge(3, 2, 4)).expect("边");

    // 回调在节点 2（1 的孩子）返回 false。
    let mut visited: Vec<NodeId> = Vec::new();
    g.bounded_dfs(nid(1), 10, |event| {
        visited.push(event.node_id);
        event.node_id != nid(2)
    })
    .expect("DFS");

    // 真实行为：节点 3（2 的兄弟）**未**被访问。
    // （与 `walker.rs` 的 `should_continue` 文档"DFS 兄弟节点仍会访问"相反。）
    assert_eq!(visited, vec![nid(1), nid(2)]);
}

#[test]
fn known_gap_dfs_callback_false_still_visits_grandparent_siblings() {
    // 图：1 → 2、1 → 3、2 → 4
    let mut g: Graph<TestNode, TestEdge> = Graph::new();
    for i in 1u64..=4 {
        g.add_node(node(i)).expect("节点");
    }
    g.add_edge(edge(1, 1, 2)).expect("边");
    g.add_edge(edge(2, 1, 3)).expect("边");
    g.add_edge(edge(3, 2, 4)).expect("边");

    // 回调在**更深**的节点 4（2 的孩子）返回 false。
    let mut visited: Vec<NodeId> = Vec::new();
    g.bounded_dfs(nid(1), 10, |event| {
        visited.push(event.node_id);
        event.node_id != nid(4)
    })
    .expect("DFS");

    // 真实行为：2 的剩余孩子被跳过，但 1 的另一个孩子 3 仍被访问。
    assert_eq!(visited, vec![nid(1), nid(2), nid(4), nid(3)]);
}

// ============================================================================
// 缺口 2：connected_components 的分量顺序 = 插入顺序
// ============================================================================

#[test]
fn known_gap_connected_components_order_is_insertion_order_not_id_ascending() {
    // 节点 ID **非升序**插入：30 → 10 → 20（三个孤立节点）。
    let mut g: Graph<TestNode, TestEdge> = Graph::new();
    g.add_node(node(30)).expect("节点");
    g.add_node(node(10)).expect("节点");
    g.add_node(node(20)).expect("节点");

    let comps = g.connected_components();
    assert_eq!(comps.len(), 3);

    // 真实行为：按**插入顺序**分配 ComponentId（0, 1, 2）。
    assert_eq!(comps[0].0.get(), 0);
    assert_eq!(comps[0].1, vec![nid(30)]);
    assert_eq!(comps[1].0.get(), 1);
    assert_eq!(comps[1].1, vec![nid(10)]);
    assert_eq!(comps[2].0.get(), 2);
    assert_eq!(comps[2].1, vec![nid(20)]);

    // 文档 `walker.rs` 声称"按首次发现节点 ID 升序排序"——升序时首分量应为 10。
    // 本断言把该偏差显式钉住，避免无声漂移。
    assert_ne!(
        comps[0].1,
        vec![nid(10)],
        "分量顺序若改为 ID 升序，本测试需同步更新"
    );
}

// ============================================================================
// 缺口 3：NodeId::INVALID 未被 Graph 保留
// ============================================================================

#[test]
fn known_gap_graph_does_not_reserve_node_id_invalid() {
    let mut g: Graph<TestNode, TestEdge> = Graph::new();
    // 哨兵值 0 的节点可以被正常加入（`add_node` 只查重，不查哨兵）。
    g.add_node(node(0)).expect("ID 0 未被保留，可加入");
    assert_eq!(g.node_count(), 1);
    assert!(g.contains_node(NodeId::INVALID));
    // 因此把 `NodeId::INVALID` 当"无节点"哨兵会与该真实节点撞库。
    let payload = g
        .node_payload(NodeId::INVALID)
        .expect("哨兵值已被真实节点占用");
    assert_eq!(payload.id(), NodeId::INVALID);
}
