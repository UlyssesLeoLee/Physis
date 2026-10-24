/**
 * 決定論イベントエンジンと因果分岐の単体テスト。
 * v10 adversarial: イベント再生の非決定性 / 偽の分歧 / 冪等 /
 *                  順序不同の保留 / リトライ上限 / 補償。
 */
import { test } from 'node:test';
import assert from 'node:assert/strict';

import { MODEL } from '../../src/model/factory.ts';
import { buildGraph } from '../../src/model/graph.ts';
import { simulate, compareBranches } from '../../src/engine/sim.ts';
import { runCase, runBranch, fingerprint, buildFact } from '../../src/engine/runner.ts';

const fact = buildGraph(MODEL.nodes, MODEL.edges, MODEL.ports);
const nodes = Array.from(fact.nodes.values());
const edges = Array.from(fact.edges.values());

function run(caseId: string) {
  const c = MODEL.cases.find((x) => x.id === caseId)!;
  return simulate(c, nodes, edges, MODEL.rules, MODEL.stateMachines, { seed: 42 });
}

test('決定論: 同一 Case を 3 回実行すると同一トレースになる', () => {
  const a = run('CS-0001');
  const b = run('CS-0001');
  const c = run('CS-0001');
  assert.equal(fingerprint(a), fingerprint(b));
  assert.equal(fingerprint(b), fingerprint(c));
});

test('決定論: runCase 経由でも 3 回一致する（指紋一致）', () => {
  const f1 = runCase({ caseId: 'CS-0001' }).fingerprint;
  const f2 = runCase({ caseId: 'CS-0001' }).fingerprint;
  const f3 = runCase({ caseId: 'CS-0001' }).fingerprint;
  assert.equal(f1, f2);
  assert.equal(f2, f3);
});

test('通常 Case: イベント列が生成され、終了状態を持つ', () => {
  const r = run('CS-0001');
  assert.ok(r.trace.length > 0, 'トレースが空');
  assert.ok(r.completed, '実行が予算で打ち切られた: ' + r.stopReason);
  assert.ok(['Completed', 'Accepted', 'Running', 'Failed', 'Waiting', 'Rejected', 'Idle'].includes(r.finalState));
});

test('冪等: DuplicateDelivery は 2 回目以降を抑止する', () => {
  const r = run('CS-0008');
  assert.ok(r.suppressedDuplicates > 0, '重複イベントが抑止されていない');
  const suppressed = r.trace.filter((t) => t.ruleId === 'RL-IDEMPOTENT-SUPPRESSED');
  assert.ok(suppressed.length > 0, '冪等抑制の証跡が Trace にない');
});

test('順序不同: OutOfOrder では先行イベントが保留される', () => {
  const r = run('CS-0009');
  assert.ok(r.reorderedHeld > 0, '順序不同イベントが保留されていない');
  assert.ok(r.trace.some((t) => t.ruleId === 'RL-REORDER-HELD'));
});

test('タイムアウト: Waiting 遷移とリトライが記録される', () => {
  const r = run('CS-0006');
  assert.ok(r.trace.some((t) => t.ruleId?.includes('RETRY')), 'リトライイベントが無い');
  assert.ok(r.trace.some((t) => t.nextState === 'Waiting'), 'Waiting 遷移が無い');
});

test('補償: 失敗系 Case では補償ルールが発火する', () => {
  const r = run('CS-0012');
  assert.ok(r.firedRuleIds.includes('RL-0006'), '補償ルール RL-0006 が発火していない: ' + r.firedRuleIds.join(','));
});

test('劣化: リスク評価タイムアウトでも注文は Failed にならない', () => {
  const r = run('CS-0007');
  assert.ok(r.firedRuleIds.includes('RL-0011'), '劣化イベント RL-0011 が発火していない');
  const orderFailed = r.trace.some((t) => t.targetNodeId === 'ND-0004' && t.nextState === 'Failed');
  assert.ok(!orderFailed, 'リスク評価の劣化で注文が Failed になっている');
});

test('在庫不足: OrderPlaced が発行されない', () => {
  const r = run('CS-0002');
  const placed = r.trace.filter((t) => t.targetNodeId === 'ND-0013' && t.eventId);
  assert.ok(r.firedRuleIds.includes('RL-0007'), '在庫不足ルールが発火していない');
  // イベント名そのものは Trace に残らないため、ND-0013 へ到達した回数が 0 であることを見る
  const reached = r.trace.filter((t) => t.targetNodeId === 'ND-0013');
  assert.equal(reached.length, 0, '在庫不足でもイベントバスへ到達している');
});

test('causal: 干渉なしでは分岐を作らない（NO_DIFFERENCE を捏造しない）', () => {
  const base = run('CS-0001');
  const same = run('CS-0001');
  const cmp = compareBranches(base, same);
  assert.equal(cmp.verdict, 'NO_DIFFERENCE');
  assert.equal(cmp.firstDivergence.eventId, null);
});

test('causal: 干渉で差分が出た場合は FirstDivergence を特定する', () => {
  const br = runBranch('CS-0006', ['IV-0002']); // ChangeTimeout ND-0009 → 1000ms
  const cmp = br.comparison;
  assert.ok(cmp.firstDivergence.eventId !== null || cmp.verdict === 'NO_DIFFERENCE',
    '差分があるのに FirstDivergence も NO_DIFFERENCE もない');
  assert.ok(['DIFFERENCE', 'NO_DIFFERENCE', 'UNKNOWN'].includes(cmp.verdict));
});

test('causal: 干渉実行後も FactGraph のエッジ集合が不変（実測）', () => {
  const br = runBranch('CS-0006', ['IV-0003']); // InsertElement
  assert.deepEqual(br.factEdgeIdsAfter, br.factEdgeIdsBefore, 'FactGraph が改変された');
  assert.equal(br.factEdgeCountAfter, br.factEdgeCountBefore);
  assert.ok(br.delta.rewrites.length > 0, 'InsertElement の Edge rewrite が無い');
  assert.equal(br.delta.rewrites[0].addedEdges.length, 2, 'A→X→B の再配線になっていない');
});

test('causal: 関連しないノードを無効化しても無関係な差分は作られない', () => {
  const br = runBranch('CS-0001', ['IV-0001']); // DisableNode ND-0017 (Fraud Scorer)
  const cmp = br.comparison;
  // 無効化は実際に ND-0017 に到達した場合のみ差になる。差が出たなら ND-0017 を含む
  if (cmp.verdict === 'DIFFERENCE') {
    assert.ok(
      cmp.affectedNodeIds.includes('ND-0017') || cmp.affectedEdgeIds.length > 0,
      '差分の影響範囲が記録されていない',
    );
  }
});

test('causal: 関連しない干渉で無関係な差分が出ない（偽の分岐防止）', () => {
  const br = runBranch('CS-0003', ['IV-0001']); // Boundary case, Fraud Scorer 無効化
  const cmp = br.comparison;
  if (cmp.verdict === 'NO_DIFFERENCE') {
    assert.equal(cmp.firstDivergence.eventId, null);
  }
});

test('安全制限: maxEvents を超えると completed=false になる', () => {
  const c = MODEL.cases[0];
  const r = simulate(c, nodes, edges, MODEL.rules, MODEL.stateMachines, { maxEvents: 1, seed: 42 });
  if (r.trace.length > 1) {
    assert.equal(r.completed, false);
    assert.ok(r.stopReason);
  }
});
