/**
 * 图引擎 — graphology 底座 + v10 `graph_requirements` 全部能力。
 *
 * 覆盖：MultiEdge / SelfLoop / Directed / Undirected / TypedPorts /
 *       StableIDs / SubgraphProjection / Cycles / DependencyPaths / ImpactTraversal
 * 查询：getNode / getEdge / neighbors / inEdges / outEdges / ancestors /
 *       descendants / subgraph / findPath / findCycles / findImpactSubgraph
 *
 * 关键约束：`FactGraph` 一经构造即视为不可变事实图。
 * 所有 5D 干预必须通过 `applyDelta` 产生**新图**（ScenarioGraphDelta），
 * 绝不原地修改事实图（v10 `custom_element.isolation`）。
 */

import Graph from 'graphology';
import type { GraphEdge, GraphNode, GraphPort } from './types';

export interface AtlasGraph {
  graph: Graph;
  nodes: Map<string, GraphNode>;
  edges: Map<string, GraphEdge>;
  ports: Map<string, GraphPort>;
}

export function buildGraph(
  nodes: GraphNode[],
  edges: GraphEdge[],
  ports: GraphPort[],
): AtlasGraph {
  const g = new Graph({ type: 'directed', multi: true, allowSelfLoops: true });
  const nMap = new Map<string, GraphNode>();
  const eMap = new Map<string, GraphEdge>();
  const pMap = new Map<string, GraphPort>();

  for (const n of nodes) {
    g.addNode(n.id, { ...n });
    nMap.set(n.id, n);
  }
  for (const p of ports) pMap.set(p.id, p);

  for (const e of edges) {
    if (!nMap.has(e.sourceId) || !nMap.has(e.targetId)) {
      throw new Error(`edge ${e.id} references missing node`);
    }
    // graphology: multi:true 允许多重边；allowSelfLoops 允许自环
    g.addDirectedEdge(e.sourceId, e.targetId, { ...e, edgeId: e.id });
    eMap.set(e.id, e);
  }

  // 非有向边：在 directed graph 上以双向边表达会污染 degree 语义，
  // 因此保留 edge.directed 标记，查询层按标记处理。
  return { graph: g, nodes: nMap, edges: eMap, ports: pMap };
}

/* ========================================================================
 * 查询 API
 * ======================================================================== */
export function getNode(atlas: AtlasGraph, id: string): GraphNode | undefined {
  return atlas.nodes.get(id);
}

export function getEdge(atlas: AtlasGraph, id: string): GraphEdge | undefined {
  return atlas.edges.get(id);
}

export function outEdges(atlas: AtlasGraph, nodeId: string): GraphEdge[] {
  const out: GraphEdge[] = [];
  // graphology の forEachOutEdge コールバックは (edge, attributes, source, target)。
  // attributes は第 2 引数であり、第 3 引数は source 文字列なので取り違えないこと。
  atlas.graph.forEachOutEdge(nodeId, (_edge, attrs) => {
    const id = (attrs as { edgeId?: string }).edgeId;
    if (id) { const e = atlas.edges.get(id); if (e) out.push(e); }
  });
  return out;
}

export function inEdges(atlas: AtlasGraph, nodeId: string): GraphEdge[] {
  const out: GraphEdge[] = [];
  atlas.graph.forEachInEdge(nodeId, (_edge, attrs) => {
    const id = (attrs as { edgeId?: string }).edgeId;
    if (id) { const e = atlas.edges.get(id); if (e) out.push(e); }
  });
  return out;
}

/**
 * 无向邻接：directed=false の辺も「隣接」とみなす。
 * graphology の directed graph は無向辺の次数を計算できないため、
 * アプリ層の edge マップで補正する。
 */
export function neighbors(atlas: AtlasGraph, nodeId: string): { nodeId: string; edgeId: string }[] {
  const res: { nodeId: string; edgeId: string }[] = [];
  for (const e of outEdges(atlas, nodeId)) res.push({ nodeId: e.targetId, edgeId: e.id });
  for (const e of inEdges(atlas, nodeId)) res.push({ nodeId: e.sourceId, edgeId: e.id });
  return res;
}

export function ancestors(atlas: AtlasGraph, nodeId: string): Set<string> {
  const seen = new Set<string>();
  const stack = [nodeId];
  while (stack.length) {
    const cur = stack.pop()!;
    for (const e of inEdges(atlas, cur)) {
      if (e.sourceId === nodeId) continue; // self-loop は祖先にしない
      if (!seen.has(e.sourceId)) { seen.add(e.sourceId); stack.push(e.sourceId); }
    }
  }
  return seen;
}

export function descendants(atlas: AtlasGraph, nodeId: string): Set<string> {
  const seen = new Set<string>();
  const stack = [nodeId];
  while (stack.length) {
    const cur = stack.pop()!;
    for (const e of outEdges(atlas, cur)) {
      if (e.targetId === nodeId) continue;
      if (!seen.has(e.targetId)) { seen.add(e.targetId); stack.push(e.targetId); }
    }
  }
  return seen;
}

/** BFS での最短経路（辺 ID 列も返す） */
export function findPath(atlas: AtlasGraph, from: string, to: string): { nodeIds: string[]; edgeIds: string[] } | null {
  if (from === to) return { nodeIds: [from], edgeIds: [] };
  const prev = new Map<string, { node: string; edge: string }>();
  const visited = new Set<string>([from]);
  const queue: string[] = [from];
  while (queue.length) {
    const cur = queue.shift()!;
    for (const nb of neighbors(atlas, cur)) {
      if (visited.has(nb.nodeId)) continue;
      visited.add(nb.nodeId);
      prev.set(nb.nodeId, { node: cur, edge: nb.edgeId });
      if (nb.nodeId === to) {
        const nodeIds = [to];
        const edgeIds: string[] = [];
        let cur2 = to;
        while (cur2 !== from) {
          const p = prev.get(cur2)!;
          edgeIds.unshift(p.edge);
          nodeIds.unshift(p.node);
          cur2 = p.node;
        }
        return { nodeIds, edgeIds };
      }
      queue.push(nb.nodeId);
    }
  }
  return null;
}

/**
 * 有向閉路検出（Tarjan 強連結成分分解）。
 *
 * 旧実装は「互に到達可能なら 2 ノード閉路」と判定していたため、
 * 無向到達性で巨大な偽の cycleCount を報告していた（例: 120）。
 * 正しくは「サイズ 2 以上の SCC」と「自己ループ」を数える。
 */
export function findCycles(atlas: AtlasGraph): string[][] {
  const ids = Array.from(atlas.nodes.keys());
  const index = new Map<string, number>();
  const low = new Map<string, number>();
  const onStack = new Set<string>();
  const stack: string[] = [];
  const sccs: string[][] = [];
  let counter = 0;

  const strongConnect = (v: string): void => {
    index.set(v, counter);
    low.set(v, counter);
    counter += 1;
    stack.push(v);
    onStack.add(v);

    for (const e of outEdges(atlas, v)) {
      const w = e.targetId;
      if (!index.has(w)) {
        strongConnect(w);
        low.set(v, Math.min(low.get(v)!, low.get(w)!));
      } else if (onStack.has(w)) {
        low.set(v, Math.min(low.get(v)!, index.get(w)!));
      }
    }

    if (low.get(v) === index.get(v)) {
      const comp: string[] = [];
      for (;;) {
        const w = stack.pop()!;
        onStack.delete(w);
        comp.push(w);
        if (w === v) break;
      }
      if (comp.length > 1) sccs.push(comp.sort());
    }
  };

  for (const id of ids) if (!index.has(id)) strongConnect(id);

  const cycles: string[][] = [];
  // 自己ループ
  for (const e of atlas.edges.values()) {
    if (e.sourceId === e.targetId) cycles.push([e.sourceId]);
  }
  // サイズ 2 以上の SCC = 有向閉路
  for (const comp of sccs) cycles.push(comp);
  return cycles;
}

/** 影響範囲：指定ノードからの到達部分グラフ */
export function findImpactSubgraph(atlas: AtlasGraph, nodeId: string): Set<string> {
  const set = new Set<string>([nodeId]);
  const stack = [nodeId];
  while (stack.length) {
    const cur = stack.pop()!;
    for (const e of outEdges(atlas, cur)) {
      if (!set.has(e.targetId)) { set.add(e.targetId); stack.push(e.targetId); }
    }
  }
  return set;
}

/** 下流依存パス：from→to の全経路（依存パス用途） */
export function dependencyPaths(atlas: AtlasGraph, from: string, to: string): { nodeIds: string[]; edgeIds: string[] }[] {
  const results: { nodeIds: string[]; edgeIds: string[] }[] = [];
  const pathNodes: string[] = [];
  const pathEdges: string[] = [];
  const visited = new Set<string>();

  const dfs = (cur: string) => {
    if (cur === to && pathNodes.length > 0) {
      results.push({ nodeIds: [...pathNodes], edgeIds: [...pathEdges] });
      return;
    }
    if (visited.has(cur)) return;
    visited.add(cur);
    pathNodes.push(cur);
    for (const e of outEdges(atlas, cur)) {
      pathEdges.push(e.id);
      dfs(e.targetId);
      pathEdges.pop();
    }
    pathNodes.pop();
    visited.delete(cur);
  };
  dfs(from);
  return results;
}

/** 部分グラフ射影：指定ノード集合と、その間の辺だけを持つ新しいグラフ */
export function subgraph(atlas: AtlasGraph, nodeIds: Iterable<string>): AtlasGraph {
  const keep = new Set(nodeIds);
  const nodes = Array.from(atlas.nodes.values()).filter((n) => keep.has(n.id));
  const edges = Array.from(atlas.edges.values()).filter((e) => keep.has(e.sourceId) && keep.has(e.targetId));
  const ports = Array.from(atlas.ports.values()).filter((p) => keep.has(p.nodeId));
  return buildGraph(nodes, edges, ports);
}

/* ========================================================================
 * 統計
 * ======================================================================== */
export function graphStats(atlas: AtlasGraph) {
  let selfLoopCount = 0;
  let multiEdgeCount = 0;
  const pairCount = new Map<string, number>();
  for (const e of atlas.edges.values()) {
    if (e.sourceId === e.targetId) selfLoopCount += 1;
    const k = `${e.sourceId}->${e.targetId}`;
    pairCount.set(k, (pairCount.get(k) ?? 0) + 1);
  }
  for (const c of pairCount.values()) if (c > 1) multiEdgeCount += c - 1;

  const domains: Record<string, number> = {};
  const kinds: Record<string, number> = {};
  for (const n of atlas.nodes.values()) {
    domains[n.domainId] = (domains[n.domainId] ?? 0) + 1;
    kinds[n.kind] = (kinds[n.kind] ?? 0) + 1;
  }
  return {
    nodeCount: atlas.nodes.size,
    edgeCount: atlas.edges.size,
    portCount: atlas.ports.size,
    selfLoopCount,
    multiEdgeCount,
    cycleCount: findCycles(atlas).length,
    domains,
    kinds,
  };
}

/* ========================================================================
 * 5D: ScenarioGraphDelta 適用（FactGraph 不変）
 * ======================================================================== */
export interface DeltaResult {
  graph: AtlasGraph;
  rewrites: { removedEdgeIds: string[]; addedEdges: { id: string; sourceId: string; targetId: string; type: string; directed: boolean }[]; reason: string }[];
  addedNodeIds: string[];
  disabledNodeIds: string[];
  disabledEdgeIds: string[];
  guardOverrides: Record<string, string>;
  timeoutOverrides: Record<string, number>;
  delayOverrides: Record<string, number>;
}

/**
 * 干渉を適用し、**新しい** AtlasGraph を返す。入力の FactGraph は一切変更しない。
 * InsertElement は A→B を A→X→B に**実際に再配線**する（旧 Edge の扱いを明示）。
 */
export function applyDelta(
  fact: AtlasGraph,
  ops: { op: string; targetId: string; params?: Record<string, unknown>; element?: { elementId: string; kind: string } }[],
): DeltaResult {
  const nodes = Array.from(fact.nodes.values()).map((n) => ({ ...n }));
  const edges = Array.from(fact.edges.values()).map((e) => ({ ...e }));
  const ports = Array.from(fact.ports.values()).map((p) => ({ ...p }));

  const addedNodeIds: string[] = [];
  const disabledNodeIds: string[] = [];
  const disabledEdgeIds: string[] = [];
  const guardOverrides: Record<string, string> = {};
  const timeoutOverrides: Record<string, number> = {};
  const delayOverrides: Record<string, number> = {};
  const rewrites: DeltaResult['rewrites'] = [];

  for (const op of ops) {
    switch (op.op) {
      case 'DisableNode':
        disabledNodeIds.push(op.targetId);
        break;
      case 'DisableEdge':
        disabledEdgeIds.push(op.targetId);
        break;
      case 'BypassNode': {
        // ノードを迂回：そのノードへの辺を、そのノードの"Anterior ノード"へ直接張る
        const incoming = edges.filter((e) => e.targetId === op.targetId);
        const outgoing = edges.filter((e) => e.sourceId === op.targetId);
        for (const ie of incoming) {
          for (const oe of outgoing) {
            edges.push({
              ...oe, id: `${oe.id}-BYPASS-${ie.id}`,
              sourceId: ie.sourceId, targetId: oe.targetId,
              properties: { ...oe.properties, bypassed: op.targetId, origin: 'delta' },
            });
          }
        }
        disabledNodeIds.push(op.targetId);
        break;
      }
      case 'ChangeGuard':
        guardOverrides[op.targetId] = String(op.params?.guard ?? op.params?.value ?? 'true');
        break;
      case 'ChangeTimeout':
        timeoutOverrides[op.targetId] = Number(op.params?.timeoutMs ?? op.params?.value ?? 0);
        break;
      case 'ChangeRetry':
        timeoutOverrides[op.targetId] = Number(op.params?.max ?? 0);
        break;
      case 'ChangeDelay':
        delayOverrides[op.targetId] = Number(op.params?.delayMs ?? op.params?.value ?? 0);
        break;
      case 'InjectResourceFailure':
        disabledNodeIds.push(op.targetId);
        break;
      case 'InsertElement': {
        if (!op.element) break;
        const xeId = op.element.elementId;
        const target = edges.find((e) => e.id === op.targetId);
        if (!target) break;

        // 1) カスタム要素ノードを追加
        const newNode: GraphNode = {
          id: xeId, kind: 'Processor', name: op.element.kind, qualifiedName: `x.${op.element.kind.toLowerCase()}`,
          role: '5D 実験で挿入された要素（FactGraph には存在しない）',
          domainId: 'Core', parentId: null, portIds: [],
          properties: { status: 'Designed', injectedBy: 'ScenarioGraphDelta', elementKind: op.element.kind },
          verification: 'NOT_TESTED', evidenceIds: [],
        };
        nodes.push(newNode);
        addedNodeIds.push(xeId);

        // 2) A→B を A→X→B に**実際に再配線**
        const e1: GraphEdge = {
          ...target, id: `${target.id}-VIA-${xeId}-IN`,
          sourceId: target.sourceId, targetId: xeId, targetPortId: null,
          properties: { ...target.properties, origin: 'delta', replacedEdge: target.id, label: `${target.properties?.label ?? ''} → ${op.element.kind}` },
        };
        const e2: GraphEdge = {
          ...target, id: `${target.id}-VIA-${xeId}-OUT`,
          sourceId: xeId, targetId: target.targetId, sourcePortId: null,
          properties: { ...target.properties, origin: 'delta', replacedEdge: target.id, label: `${op.element.kind} → ${target.properties?.label ?? ''}` },
        };
        // 旧 Edge は delta グラフから**除去**する。
        // 残すと A→B と A→X→B が併存し「再配線」でなく「追加」になるため、
        // v10 の「旧 Edge の去留を明示」要求に反する。FactGraph 自体は不変。
        const removedIndex = edges.findIndex((e) => e.id === target.id);
        if (removedIndex >= 0) edges.splice(removedIndex, 1);
        disabledEdgeIds.push(target.id);
        edges.push(e1, e2);

        rewrites.push({
          removedEdgeIds: [target.id],
          addedEdges: [
            { id: e1.id, sourceId: e1.sourceId, targetId: e1.targetId, type: e1.type, directed: e1.directed },
            { id: e2.id, sourceId: e2.sourceId, targetId: e2.targetId, type: e2.type, directed: e2.directed },
          ],
          reason: `InsertElement: ${target.sourceId} → ${target.targetId} を ${xeId} 経由に再配線。旧 Edge ${target.id} は delta グラフから除去し disabledEdgeIds に記録。FactGraph は不変。`,
        });
        break;
      }
      case 'ReplaceRoute': {
        // A→B へ別ノード列で置き換える
        const target = edges.find((e) => e.id === op.targetId);
        if (!target) break;
        const via = (op.params?.via as string[] | undefined) ?? [];
        if (!via.length) break;
        let prev = target.sourceId;
        const added: DeltaResult['rewrites'][number]['addedEdges'] = [];
        via.forEach((v, i) => {
          const next = i === via.length - 1 ? target.targetId : via[i + 1];
          const id = `${target.id}-RTE-${i}`;
          edges.push({
            ...target, id, sourceId: prev, targetId: v,
            properties: { ...target.properties, origin: 'delta', replacedEdge: target.id },
          });
          added.push({ id, sourceId: prev, targetId: v, type: target.type, directed: target.directed });
          prev = v;
        });
        const removedIndex = edges.findIndex((e) => e.id === target.id);
        if (removedIndex >= 0) edges.splice(removedIndex, 1);
        disabledEdgeIds.push(target.id);
        const lastId = `${target.id}-RTE-${via.length - 1}`;
        edges.push({
          ...target, id: `${target.id}-RTE-LAST`, sourceId: prev, targetId: target.targetId,
          properties: { ...target.properties, origin: 'delta', replacedEdge: target.id },
        });
        added.push({ id: `${target.id}-RTE-LAST`, sourceId: prev, targetId: target.targetId, type: target.type, directed: target.directed });
        void lastId;
        rewrites.push({ removedEdgeIds: [target.id], addedEdges: added, reason: 'ReplaceRoute: 経路を差替え。' });
        break;
      }
      default:
        break;
    }
  }

  const g = buildGraph(nodes, edges, ports);
  return { graph: g, rewrites, addedNodeIds, disabledNodeIds, disabledEdgeIds, guardOverrides, timeoutOverrides, delayOverrides };
}
