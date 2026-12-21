/**
 * 実行ランナー — 4D/5D が共有する、決定論のトレース生成器。
 * 同じ入力（Case + 干渉）からは常に同じ Trace が出る（seed 記録つき）。
 */

import { MODEL } from '../model/factory';
import { applyDelta, buildGraph, type AtlasGraph, type DeltaResult } from '../model/graph';
import { compareBranches, simulate, type BranchComparison, type SimResult } from './sim';
import type { Case, Intervention, RingState } from '../model/types';

export interface RunOptions {
  caseId: string;
  /** 干渉（5D の B 側）。空なら baseline。 */
  interventions?: Intervention[];
  /** 干渉の適用結果（FactGraph は不変）。 */
  delta?: DeltaResult;
}

export interface RunOutcome {
  caseId: string;
  result: SimResult;
  graph: AtlasGraph;
  delta: DeltaResult | null;
  fingerprint: string;
}

export function runCase(opts: RunOptions): RunOutcome {
  const c = MODEL.cases.find((x) => x.id === opts.caseId) ?? MODEL.cases[0];
  const graph = opts.delta ? opts.delta.graph : buildFact();
  const result = simulate(
    c,
    Array.from(graph.nodes.values()),
    Array.from(graph.edges.values()),
    MODEL.rules,
    MODEL.stateMachines,
    {
      maxEvents: 500, maxSteps: 2000, maxMillis: 2000, seed: 42,
      disabledNodeIds: opts.delta ? new Set(opts.delta.disabledNodeIds) : undefined,
      disabledEdgeIds: opts.delta ? new Set(opts.delta.disabledEdgeIds) : undefined,
      guardOverrides: opts.delta?.guardOverrides,
      timeoutOverrides: opts.delta?.timeoutOverrides,
      delayOverrides: opts.delta?.delayOverrides,
      injectedNodeIds: opts.delta ? new Set(opts.delta.addedNodeIds) : undefined,
    },
  );
  return { caseId: c.id, result, graph, delta: opts.delta ?? null, fingerprint: fingerprint(result) };
}

let factCache: AtlasGraph | null = null;
export function buildFact(): AtlasGraph {
  if (!factCache) factCache = buildGraph(MODEL.nodes, MODEL.edges, MODEL.ports);
  return factCache;
}

/** トレースの指紋（同一トレース判定用） */
export function fingerprint(r: SimResult): string {
  const s = r.trace.map((t) => `${t.logicalTime}:${t.targetNodeId ?? '-'}:${t.nextState ?? '-'}:${t.ruleId ?? '-'}`).join('|');
  return simpleHash(s);
}

export function simpleHash(s: string): string {
  let hsh = 5381;
  for (let i = 0; i < s.length; i++) hsh = ((hsh << 5) + hsh + s.charCodeAt(i)) | 0;
  return (hsh >>> 0).toString(16).padStart(8, '0');
}

/* ---------- 5D: A/B 分岐 ---------- */
export interface BranchOutcome {
  caseId: string;
  baseline: RunOutcome;
  variant: RunOutcome;
  comparison: BranchComparison;
  delta: DeltaResult;
  /** 変異の記録（FactGraph 不変の証明用） */
  factEdgeCountBefore: number;
  factEdgeCountAfter: number;
  factEdgeIdsBefore: string[];
  factEdgeIdsAfter: string[];
}

export function runBranch(caseId: string, interventionIds: string[]): BranchOutcome {
  const fact = buildFact();
  const factEdgeIdsBefore = Array.from(fact.edges.keys()).sort();
  const factEdgeCountBefore = fact.edges.size;

  const interventions = MODEL.interventions.filter((iv) => interventionIds.includes(iv.id));
  const delta = applyDelta(fact, interventions.map((iv) => ({
    op: iv.op, targetId: iv.targetId, params: iv.params,
    element: iv.element ? { elementId: iv.element.elementId, kind: iv.element.kind } : undefined,
  })));

  const baseline = runCase({ caseId });
  const variant = runCase({ caseId, delta });
  const comparison = compareBranches(baseline.result, variant.result);

  // FactGraph が不変であることを実測で検証する
  const factAfter = buildFact();
  const factEdgeIdsAfter = Array.from(factAfter.edges.keys()).sort();

  return {
    caseId, baseline, variant, comparison, delta,
    factEdgeCountBefore, factEdgeCountAfter: factAfter.edges.size,
    factEdgeIdsBefore, factEdgeIdsAfter,
  };
}

/** リング状態マップ（3D オーバーレイ用） */
export function ringStatesOf(r: SimResult, upto: number): Map<string, RingState> {
  const m = new Map<string, RingState>();
  for (const t of r.trace.slice(0, upto + 1)) {
    if (t.targetNodeId && t.nextState) m.set(t.targetNodeId, t.nextState);
  }
  return m;
}

/** 指定ケースの実行（4D 用） */
export function runActiveCase(caseId: string): RunOutcome {
  return runCase({ caseId });
}

export function allCases(): Case[] { return MODEL.cases; }
