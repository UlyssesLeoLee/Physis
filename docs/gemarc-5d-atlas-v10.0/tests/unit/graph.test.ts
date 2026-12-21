/**
 * 図モデルとグラフクエリの単体テスト。
 * v10 adversarial: 2D 図窓タイプ誤用 / FactGraph 改変 / 自己ループ・多重辺の誤り。
 */
import { test } from 'node:test';
import assert from 'node:assert/strict';

import { MODEL } from '../../src/model/factory.ts';
import {
  buildGraph, graphStats, findCycles, findPath, findImpactSubgraph,
  ancestors, descendants, neighbors, outEdges, inEdges, subgraph, applyDelta,
} from '../../src/model/graph.ts';

const fact = buildGraph(MODEL.nodes, MODEL.edges, MODEL.ports);

test('FactGraph: ノード/エッジ/ポート数がモデルと一致する', () => {
  const s = graphStats(fact);
  assert.equal(s.nodeCount, MODEL.nodes.length);
  assert.equal(s.edgeCount, MODEL.edges.length);
  assert.equal(s.portCount, MODEL.ports.length);
});

test('FactGraph: 全エッジの端点が実在ノードを指す', () => {
  for (const e of MODEL.edges) {
    assert.ok(fact.nodes.has(e.sourceId), `source 不明: ${e.id}`);
    assert.ok(fact.nodes.has(e.targetId), `target 不明: ${e.id}`);
  }
});

test('MultiEdge: 同一 (source,target,type) の多重辺を保持する', () => {
  const nodes = MODEL.nodes.slice(0, 2);
  const e1 = { ...MODEL.edges[0], id: 'ED-T1' };
  const e2 = { ...MODEL.edges[0], id: 'ED-T2' };
  const g = buildGraph(nodes, [e1, e2], []);
  assert.equal(g.edges.size, 2);
  const s = graphStats(g);
  assert.equal(s.multiEdgeCount, 1);
});

test('SelfLoop: 自己ループを保持し、閉路として検出する', () => {
  const n = MODEL.nodes[0];
  const loop = { ...MODEL.edges[0], id: 'ED-LOOP', sourceId: n.id, targetId: n.id };
  const g = buildGraph([n], [loop], []);
  const s = graphStats(g);
  assert.equal(s.selfLoopCount, 1);
  const cycles = findCycles(g);
  assert.ok(cycles.some((c) => c.length === 1 && c[0] === n.id), '自己ループが閉路に含まれない');
});

test('Cycles: 実際の閉路を検出する（在庫→決済→バス→フルフィルメント→補償）', () => {
  const cycles = findCycles(fact);
  assert.ok(cycles.length > 0, '閉路が 1 つも検出されない');
});

test('findPath: 接続された経路を返す', () => {
  const p = findPath(fact, 'ND-0002', 'ND-0009');
  assert.ok(p, 'Storefront UI → Payment Service の経路が無い');
  assert.equal(p.nodeIds[0], 'ND-0002');
  assert.equal(p.nodeIds[p.nodeIds.length - 1], 'ND-0009');
  assert.equal(p.edgeIds.length, p.nodeIds.length - 1);
});

test('ancestors / descendants: 到達範囲が正しい', () => {
  const desc = descendants(fact, 'ND-0004');
  assert.ok(desc.has('ND-0009'), 'Order Intake の下流に Payment がない');
  assert.ok(desc.has('ND-0012'), 'Order Intake の下流に Fulfilment がない');
  const anc = ancestors(fact, 'ND-0004');
  assert.ok(anc.has('ND-0002'), 'Order Intake の上流に Storefront がない');
});

test('neighbors: 無向辺も隣接として扱う', () => {
  const n = neighbors(fact, 'ND-0012');
  assert.ok(n.length > 0);
});

test('findImpactSubgraph: 指定ノードから到達可能な集合を返す', () => {
  const impact = findImpactSubgraph(fact, 'ND-0004');
  assert.ok(impact.has('ND-0004'));
  assert.ok(impact.has('ND-0012'));
});

test('subgraph: 部分グラフ射影が外側のノードを含まない', () => {
  const keep = new Set(['ND-0004', 'ND-0005']);
  const g = subgraph(fact, keep);
  assert.equal(g.nodes.size, 2);
  assert.ok(Array.from(g.edges.values()).every((e) => keep.has(e.sourceId) && keep.has(e.targetId)));
});

/* ---------- 5D: FactGraph 不変 ---------- */
test('applyDelta: 干渉を適用しても FactGraph のエッジ集合は不変', () => {
  const before = Array.from(fact.edges.keys()).sort();
  const beforeCount = fact.edges.size;
  const d = applyDelta(fact, [
    { op: 'DisableNode', targetId: 'ND-0017' },
    { op: 'ChangeTimeout', targetId: 'ND-0009', params: { timeoutMs: 1000 } },
  ]);
  assert.notEqual(d.graph, fact, '干渉が同じグラフオブジェクトを書き換えている');
  const after = Array.from(fact.edges.keys()).sort();
  assert.deepEqual(after, before, 'FactGraph の Edge ID 集合が変わった');
  assert.equal(fact.edges.size, beforeCount);
});

test('applyDelta: InsertElement は A→B を実際に A→X→B に再配線する', () => {
  const target = MODEL.edges.find((e) => e.id === 'ED-0009')!;
  const d = applyDelta(fact, [{
    op: 'InsertElement', targetId: target.id,
    element: { elementId: 'XE-0001', kind: 'CircuitBreaker' },
  }]);
  assert.equal(d.rewrites.length, 1, 'Edge rewrite が記録されていない');
  assert.deepEqual(d.rewrites[0].removedEdgeIds, ['ED-0009']);
  const added = d.rewrites[0].addedEdges;
  assert.equal(added.length, 2, 'A→X と X→B の 2 本になっていない');
  assert.equal(added[0].sourceId, target.sourceId);
  assert.equal(added[0].targetId, 'XE-0001');
  assert.equal(added[1].sourceId, 'XE-0001');
  assert.equal(added[1].targetId, target.targetId);
  assert.ok(d.addedNodeIds.includes('XE-0001'), '追加要素ノードが登録されていない');
  // 旧 Edge は delta 内では無効化されるが、FactGraph には残る
  assert.ok(fact.edges.has('ED-0009'), 'FactGraph から旧 Edge が消えている');
});

test('applyDelta: InsertElement は delta グラフから旧 Edge を除去する（再配線であって追加ではない）', () => {
  // 変異テスト M2 の守護線。ここが緩いと「旧 Edge が残る」不具合（FND-4）が
  // 再発しても門禁では検出できない。
  const target = MODEL.edges.find((e) => e.id === 'ED-0009')!;
  const d = applyDelta(fact, [{
    op: 'InsertElement', targetId: target.id,
    element: { elementId: 'XE-0001', kind: 'CircuitBreaker' },
  }]);
  assert.ok(!d.graph.edges.has('ED-0009'), '旧 Edge が delta グラフに残っている（再配線になっていない）');
  assert.ok(d.disabledEdgeIds.includes('ED-0009'), '旧 Edge が disabledEdgeIds に記録されていない');
  const via = Array.from(d.graph.edges.values()).filter((e) => e.id.includes('VIA-XE-0001'));
  assert.equal(via.length, 2, 'A→X→B の 2 本が delta グラフに存在しない');
  assert.ok(via.some((e) => e.sourceId === target.sourceId && e.targetId === 'XE-0001'));
  assert.ok(via.some((e) => e.sourceId === 'XE-0001' && e.targetId === target.targetId));
  assert.equal(fact.edges.size, MODEL.edges.length, 'FactGraph の辺数が変わっている');
});

test('applyDelta: ReplaceRoute も旧 Edge を delta グラフから除去する', () => {
  const target = MODEL.edges.find((e) => e.id === 'ED-0005')!;
  const d = applyDelta(fact, [{ op: 'ReplaceRoute', targetId: target.id, params: { via: ['ND-0007'] } }]);
  assert.ok(!d.graph.edges.has('ED-0005'), '旧 Edge が delta グラフに残っている');
  assert.ok(d.disabledEdgeIds.includes('ED-0005'), '旧 Edge が disabledEdgeIds に記録されていない');
});

test('applyDelta: DisableNode / DisableEdge が対象を記録する', () => {
  const d = applyDelta(fact, [
    { op: 'DisableNode', targetId: 'ND-0017' },
    { op: 'DisableEdge', targetId: 'ED-0014' },
  ]);
  assert.deepEqual(d.disabledNodeIds, ['ND-0017']);
  assert.deepEqual(d.disabledEdgeIds, ['ED-0014']);
});

test('applyDelta: BypassNode は迂回辺を作る', () => {
  const d = applyDelta(fact, [{ op: 'BypassNode', targetId: 'ND-0006' }]);
  const bypassed = Array.from(d.graph.edges.values()).filter((e) => e.properties?.bypassed === 'ND-0006');
  assert.ok(bypassed.length > 0, '迂回辺が作られていない');
});
