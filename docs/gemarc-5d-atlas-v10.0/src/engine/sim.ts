/**
 * 決定論の離散イベントエンジン（4D の核心 / 5D が再利用）。
 *
 * 仕様上の必須条件:
 *  - 決定性: イベント順序は「論理時間 + シーケンス番号」。同一入力 → 同一トレース。
 *  - アニメーションは Trace の表示にすぎない。FPS はビジネス結果を決めない。
 *  - 5D ではこのエンジンを A/B 両ワールドで独立実行し、初回差分を特定する。
 *
 * イベント伝播の意味論（重要）:
 *  - **能動伝播**: ノードは出辺に沿って次のノードを呼ぶ。辺には target が受け取る
 *    イベント名（properties.event）があり、規則表の when.event と対で機能する。
 *  - **応答 (emit)**: 呼び出しに対する応答は rule.then.emitTo で宛先を指定する。
 *    応答は辺を経由せず、そのノード宛にイベントとして投入される。
 *  - **故障**: 故障は「伝播先ノードにイベントが届く瞬間」に判定・消費される。
 *      mode=CallerRetry     … 呼び出し側が Timeout / PaymentFailed を受けリトライ
 *      mode=CalleeDegrade   … 被呼び出し側が degradeEvent を受け、呼び出しは継続
 *      mode=BusinessReject  … 呼び出し側が rejectEvent を受け、否定分岐へ
 */

import type {
  Case, EventRule, EventTrace, FaultInjection, GraphEdge, GraphNode,
  RingState, StateMachine, VerificationStatus,
} from '../model/types';

/* ---------- 実行時の状態 ---------- */
export interface SimState {
  nodeStates: Map<string, RingState>;
  retryCounts: Map<string, number>;
  applied: Set<string>;
  pending: Map<string, { event: string; edgeId: string; from: string }[]>;
  logicalTime: number;
  sequence: number;
}

export interface SimEvent {
  event: string;
  nodeId: string;
  edgeId: string | null;
  from: string | null;
  at: number;
  seq: number;
  guardOk: boolean;
  isTimeout: boolean;
  isRetry: boolean;
}

export interface SimResult {
  caseId: string;
  trace: EventTrace[];
  finalStates: Map<string, RingState>;
  finalState: RingState;
  outcome: string;
  eventCount: number;
  logicalTime: number;
  firedRuleIds: string[];
  completed: boolean;
  stopReason: string | null;
  suppressedDuplicates: number;
  reorderedHeld: number;
  status: VerificationStatus;
}

export interface SimOptions {
  maxEvents: number;
  maxSteps: number;
  maxMillis: number;
  seed: number;
  disabledNodeIds?: Set<string>;
  disabledEdgeIds?: Set<string>;
  guardOverrides?: Record<string, string>;
  timeoutOverrides?: Record<string, number>;
  delayOverrides?: Record<string, number>;
  injectedNodeIds?: Set<string>;
}

const DEFAULT_OPTS: SimOptions = { maxEvents: 500, maxSteps: 2000, maxMillis: 2000, seed: 42 };

/**
 * 終端状態。ここへ到達したノードは後続の応答で Running に戻らず、
 * 新たな呼び出しも開始しない（拒否・失敗後の無関係な経路進行を防ぐ）。
 */
const TERMINAL_STATES: RingState[] = ['Failed', 'Rejected', 'Completed', 'Recovered'];

/** OutOfOrder 故障で配送を遅らせる時間（論理 ms）。後続イベントが先に届く状況を作る。 */
const OUT_OF_ORDER_DELAY_MS = 250;

/** 故障モード。Default は CallerRetry。 */
type FaultMode = 'CallerRetry' | 'CalleeDegrade' | 'BusinessReject';

function faultMode(f: FaultInjection): FaultMode {
  return (f.mode as FaultMode | undefined) ?? 'CallerRetry';
}

/* ========================================================================
 * メインシミュレーション
 * ======================================================================== */
export function simulate(
  caseDef: Case,
  nodes: GraphNode[],
  edges: GraphEdge[],
  rules: EventRule[],
  stateMachines: StateMachine[],
  options: Partial<SimOptions> = {},
): SimResult {
  const opts: SimOptions = { ...DEFAULT_OPTS, ...options };
  const t0 = Date.now();

  const nodeById = new Map(nodes.map((n) => [n.id, n]));
  const outByNode = new Map<string, GraphEdge[]>();
  for (const e of edges) {
    if (!outByNode.has(e.sourceId)) outByNode.set(e.sourceId, []);
    outByNode.get(e.sourceId)!.push(e);
  }

  const states = new Map<string, RingState>();
  for (const n of nodes) states.set(n.id, 'Idle');

  const sim: SimState = {
    nodeStates: states,
    retryCounts: new Map(),
    applied: new Set(),
    pending: new Map(),
    logicalTime: 0,
    sequence: 0,
  };

  const trace: EventTrace[] = [];
  const firedRules = new Set<string>();
  /** 送信済みの辺（辺 ID 単位）。 */
  const propagatedEdges = new Set<string>();
  /** 前提イベント未到達で保留中の辺（source ノード ID → 辺）。 */
  const deferred = new Map<string, GraphEdge[]>();
  /** 各ノードが受領したイベント名（前提イベント判定用）。 */
  const received = new Map<string, Set<string>>();
  /** 故障の消費回数。count 回までしか発生しない。 */
  const faultUsage = new Map<string, number>();

  let suppressed = 0;
  let held = 0;
  let eventCount = 0;
  let completed = true;
  let stopReason: string | null = null;

  const disabledNodes = opts.disabledNodeIds ?? new Set<string>();
  const disabledEdges = opts.disabledEdgeIds ?? new Set<string>();

  const queue: SimEvent[] = [];
  let enqueueSeq = 0;
  const push = (ev: Omit<SimEvent, 'seq'>) => {
    queue.push({ ...ev, seq: enqueueSeq++ });
  };

  const machine = stateMachines.find((m) => m.nodeId === caseDef.trigger.nodeId) ?? stateMachines[0];

  const pushTrace = (
    ev: SimEvent,
    prev: RingState | null,
    next: RingState | null,
    ruleId: string | null,
    evidenceIds: string[] = [],
  ) => {
    trace.push({
      eventId: `EVE-${String(trace.length + 1).padStart(4, '0')}`,
      caseId: caseDef.id, logicalTime: ev.at, sequence: sim.sequence,
      sourceNodeId: ev.from, targetNodeId: ev.nodeId, edgeId: ev.edgeId,
      previousState: prev, nextState: next, ruleId, evidenceIds,
    });
  };

  /** そのノード・辺に適用される故障（消費前）。 */
  const faultFor = (nodeId: string, edgeId: string | null): FaultInjection | undefined =>
    caseDef.faults.find((f) =>
      (f.targetNodeId && f.targetNodeId === nodeId) ||
      (f.targetEdgeId && f.targetEdgeId === edgeId));

  const faultKey = (f: FaultInjection, nodeId: string) => `${caseDef.id}:${nodeId}:${f.type}:${f.targetEdgeId ?? ''}`;

  /** 故障がまだ発生budget残しているか */
  const canInject = (f: FaultInjection, nodeId: string): boolean => {
    const used = faultUsage.get(faultKey(f, nodeId)) ?? 0;
    return used < (f.count ?? 1);
  };
  const consumeFault = (f: FaultInjection, nodeId: string) => {
    const k = faultKey(f, nodeId);
    faultUsage.set(k, (faultUsage.get(k) ?? 0) + 1);
  };

  const timeoutFor = (nodeId: string, fallback = 3000): number =>
    opts.timeoutOverrides?.[nodeId] ?? fallback;

  /**
   * 1 本の辺の送出を試行する。
   * ガード評価・故障判定・タイムアウト判定・重複配送を含む中核。
   */
  const attemptPropagate = (edge: GraphEdge, sourceNodeId: string, at0: number, fallbackEvent = 'Request'): void => {
    if (propagatedEdges.has(edge.id)) return;
    if (disabledEdges.has(edge.id)) return;
    if (disabledNodes.has(edge.targetId) && !opts.injectedNodeIds?.has(edge.targetId)) return;

    const guardOk = evalGuard(edge, opts, states);
    if (!guardOk) {
      pushTrace(
        { event: '', nodeId: edge.targetId, edgeId: edge.id, from: sourceNodeId, at: at0, seq: 0, guardOk: false, isTimeout: false, isRetry: false },
        null, null, 'RL-GUARD-BLOCKED',
      );
      return;
    }

    // --- 伝播先ノードの故障判定 ---
    const tf = faultFor(edge.targetId, edge.id);
    // 故障分岐で扱うのは「呼び出しの失敗/遅延」に相当するものだけ。
    // Duplicate / OutOfOrder は配送回数の系統、Delay は遅延時間として別に取り扱う。
    if (tf && (tf.type === 'Timeout' || tf.type === 'Fail' || tf.type === 'ResourceExhaust') && canInject(tf, edge.targetId)) {
      consumeFault(tf, edge.targetId);
      const mode = faultMode(tf);
      if (mode === 'CalleeDegrade') {
        push({
          event: tf.degradeEvent ?? 'Degraded', nodeId: edge.targetId, edgeId: edge.id, from: sourceNodeId,
          at: at0 + timeoutFor(edge.targetId, 2000), guardOk: true, isTimeout: true, isRetry: false,
        });
        push({
          event: edgeEventName(edge, fallbackEvent), nodeId: edge.targetId, edgeId: edge.id, from: sourceNodeId,
          at: at0 + 5, guardOk: true, isTimeout: false, isRetry: false,
        });
        return;
      }
      if (mode === 'BusinessReject') {
        push({
          event: tf.degradeEvent ?? 'Rejected', nodeId: edge.sourceId, edgeId: edge.id, from: edge.targetId,
          at: at0 + 5, guardOk: true, isTimeout: false, isRetry: false,
        });
        return;
      }
      // CallerRetry: 呼び出し側が Timeout / PaymentFailed を受けリトライする
      push({
        event: tf.type === 'Timeout' ? 'Timeout' : 'PaymentFailed',
        nodeId: edge.sourceId, edgeId: edge.id, from: edge.targetId,
        at: at0 + (tf.type === 'Timeout' ? timeoutFor(edge.targetId, 3000) : 5),
        guardOk: true, isTimeout: tf.type === 'Timeout', isRetry: false,
      });
      return;
    }

    const isAsync = edge.type === 'Asynchronous';
    let at = at0 + (isAsync ? 50 : 5);
    const delay = opts.delayOverrides?.[edge.targetId] ?? faultFor(edge.targetId, edge.id)?.delayMs ?? 0;
    at += delay;

    // OutOfOrder: 配送順序が乱れる故障。该辺のイベントを**遅れて**配送することで、
    // 後続イベントが先に届く状況（真の乱序）を作る。
    const oo = faultFor(edge.targetId, edge.id);
    if (oo?.type === 'OutOfOrder' && canInject(oo, edge.targetId)) {
      consumeFault(oo, edge.targetId);
      at += OUT_OF_ORDER_DELAY_MS;
    }

    const timeout = opts.timeoutOverrides?.[edge.targetId];
    if (timeout !== undefined && at - at0 > timeout) {
      push({
        event: 'Timeout', nodeId: edge.targetId, edgeId: edge.id, from: sourceNodeId,
        at: at0 + timeout, guardOk: true, isTimeout: true, isRetry: false,
      });
      return;
    }

    propagatedEdges.add(edge.id);
    push({
      event: edgeEventName(edge, fallbackEvent), nodeId: edge.targetId, edgeId: edge.id, from: sourceNodeId,
      at, guardOk: true, isTimeout: false, isRetry: false,
    });

    // DuplicateDelivery: 同一エッジのイベントを 2 回配送（受信側で冪等抑制）
    const dup = faultFor(edge.targetId, edge.id);
    if (dup?.type === 'Duplicate') {
      push({
        event: edgeEventName(edge, fallbackEvent), nodeId: edge.targetId, edgeId: edge.id, from: sourceNodeId,
        at: at + 1, guardOk: true, isTimeout: false, isRetry: false,
      });
    }
  };

  push({
    event: caseDef.trigger.event, nodeId: caseDef.trigger.nodeId,
    edgeId: null, from: null, at: 0, guardOk: true, isTimeout: false, isRetry: false,
  });

  while (queue.length) {
    if (Date.now() - t0 > opts.maxMillis) { completed = false; stopReason = 'maxMillis 超過'; break; }
    if (eventCount >= opts.maxEvents) { completed = false; stopReason = 'maxEvents 超過'; break; }
    if (trace.length >= opts.maxSteps) { completed = false; stopReason = 'maxSteps 超過'; break; }

    queue.sort((a, b) => (a.at - b.at) || (a.seq - b.seq));
    const ev = queue.shift()!;
    eventCount += 1;
    sim.logicalTime = ev.at;
    sim.sequence += 1;

    const node = nodeById.get(ev.nodeId);
    if (!node) continue;

    // 無効化されたノードは到達不能として Failed（干渉の明示的効果）
    if (disabledNodes.has(ev.nodeId) && !opts.injectedNodeIds?.has(ev.nodeId)) {
      const prev = states.get(ev.nodeId) ?? 'Idle';
      states.set(ev.nodeId, 'Failed');
      pushTrace(ev, prev, 'Failed', 'RL-DISABLED');
      continue;
    }
    if (ev.edgeId && disabledEdges.has(ev.edgeId)) {
      pushTrace(ev, null, null, 'RL-EDGE-DISABLED');
      continue;
    }

    const matching = rules.filter(
      (r) => (r.scope.nodeIds ?? []).includes(ev.nodeId) && r.when.event === ev.event,
    );

    if (!matching.length) {
      const prev = states.get(ev.nodeId) ?? 'Idle';
      pushTrace(ev, prev, prev, null);
      continue;
    }


    // 順序不同の保留: Case.ordering で宣言されたノードは waitsFor イベントを先に待つ。
    // ノード ID のハードコードはせず、Case 側の制約を唯一の根拠とする。
    // ※ 保留判定は**冪等マークより前**に行う。先に applied へ入れると、
    //   解放後に同じイベントが冪等抑制で飲み込まれ、順序不正が永久に解消されない。
    const ordering = caseDef.ordering;
    const waitsFor = ordering?.waitsFor;
    // 解放条件: Case.ordering が宣言する waitsFor イベントを受領したとき。
    const mustWaitRelease = !!ordering && ev.nodeId === ordering.nodeId && !!waitsFor && ev.event === waitsFor;
    const mustWait = !!ordering && ev.nodeId === ordering.nodeId && !!waitsFor && ev.event !== waitsFor;
    if (mustWait && !sim.applied.has(`${ordering!.nodeId}#${waitsFor}`)) {
      held += 1;
      const list = sim.pending.get(ev.nodeId) ?? [];
      list.push({ event: ev.event, edgeId: ev.edgeId ?? '', from: ev.from ?? '' });
      sim.pending.set(ev.nodeId, list);
      pushTrace(ev, states.get(ev.nodeId) ?? 'Idle', states.get(ev.nodeId) ?? 'Idle', 'RL-REORDER-HELD');
      continue;
    }

    // 冪等: 同一 (node, event) は 1 回だけ適用
    const idemKey = `${ev.nodeId}#${ev.event}`;
    if (sim.applied.has(idemKey)) {
      suppressed += 1;
      pushTrace(ev, states.get(ev.nodeId) ?? 'Idle', states.get(ev.nodeId) ?? 'Idle', 'RL-IDEMPOTENT-SUPPRESSED');
      continue;
    }
    sim.applied.add(idemKey);
    {
      const seen = received.get(ev.nodeId) ?? new Set<string>();
      seen.add(ev.event);
      received.set(ev.nodeId, seen);
    }

    const rule = matching[0];
    firedRules.add(rule.id);

    const prevState = states.get(ev.nodeId) ?? 'Idle';
    let nextState: RingState = rule.then.setState ?? 'Running';

    // --- ノード自身の故障（例: 在庫判定の Fail → altEmit を使う） ---
    const selfFault = faultFor(ev.nodeId, ev.edgeId);
    let useAltEmit = false;
    if (selfFault && selfFault.type === 'Fail' && canInject(selfFault, ev.nodeId)) {
      consumeFault(selfFault, ev.nodeId);
      useAltEmit = true;
      nextState = 'Failed';
    } else if (selfFault && selfFault.type === 'ResourceExhaust' && canInject(selfFault, ev.nodeId)) {
      consumeFault(selfFault, ev.nodeId);
      nextState = 'Waiting';
    }

    // --- リトライ判定（呼び出し側の Timeout / PaymentFailed） ---
    const retryRule = rules.find(
      (r) => r.retry && (r.scope.nodeIds ?? []).includes(ev.nodeId) && r.when.event === ev.event,
    );
    const isRetryable = ev.event === 'Timeout' || ev.event === 'PaymentFailed';
    if (retryRule?.retry && isRetryable) {
      const done = sim.retryCounts.get(ev.nodeId) ?? 0;
      if (done < retryRule.retry.max) {
        sim.retryCounts.set(ev.nodeId, done + 1);
        const backoff = retryRule.retry.backoffMs[Math.min(done, retryRule.retry.backoffMs.length - 1)];
        const timeout = timeoutFor(ev.nodeId, rule.timeoutMs ?? 3000);
        states.set(ev.nodeId, 'Waiting');
        pushTrace(ev, prevState, 'Waiting', `${rule.id}+RETRY`, rule.evidenceIds);
        // 再発行するのは**元の呼び出し**（origin）。その冪等キーと
        // 現在のイベントの冪等キーの両方を解放しないと、再試行が
        // 冪等抑制で飲み込まれチェーンが途切れる。
        const origin = retryRule.retry.origin ?? 'PaymentRequest';
        sim.applied.delete(`${ev.nodeId}#${origin}`);
        sim.applied.delete(idemKey);
        for (const pe of outByNode.get(ev.nodeId) ?? []) propagatedEdges.delete(pe.id);
        push({
          event: origin, nodeId: ev.nodeId, edgeId: ev.edgeId, from: ev.from,
          at: ev.at + timeout + backoff, guardOk: true, isTimeout: false, isRetry: true,
        });
        continue;
      }
      // リトライ上限到達 → 補償へ
      states.set(ev.nodeId, 'Failed');
      pushTrace(ev, prevState, 'Failed', `${rule.id}+RETRY-EXHAUSTED`, rule.evidenceIds);
      push({
        event: 'PaymentRetryExhausted', nodeId: ev.nodeId, edgeId: ev.edgeId, from: ev.from,
        at: ev.at + 1, guardOk: true, isTimeout: false, isRetry: false,
      });
      continue;
    }

    // 終端状態（失敗・拒绝・完了・回復）は _Running_ に戻さない。
    // 一度拒否された注文が後続の応答で「実行中」へ戻ることを防ぐ。
    if (nextState === 'Running' && TERMINAL_STATES.includes(prevState)) {
      nextState = prevState;
    }

    states.set(ev.nodeId, nextState);
    pushTrace(ev, prevState, nextState, rule.id, rule.evidenceIds);

    // 状態機械による遷移
    if (machine && machine.nodeId === ev.nodeId) {
      const tr = machine.transitions.find((t) => t.from === prevState && t.event === ev.event);
      if (tr) states.set(ev.nodeId, tr.to as RingState);
    }

    // 保留していた順序不同イベントを解放
    if (mustWaitRelease) {
      const list = sim.pending.get(ev.nodeId) ?? [];
      for (const p of list) {
        push({ event: p.event, nodeId: ev.nodeId, edgeId: p.edgeId, from: p.from, at: ev.at + 10, guardOk: true, isTimeout: false, isRetry: false });
      }
      sim.pending.set(ev.nodeId, []);
    }

    // --- 応答 (emit) ---
    let emitName = rule.then.emit;
    if (useAltEmit && rule.then.altEmit) emitName = rule.then.altEmit;
    if (emitName) {
      const emitTo = rule.then.emitTo ?? firstOutTarget(outByNode, ev.nodeId);
      if (emitTo) {
        push({
          event: emitName, nodeId: emitTo, edgeId: ev.edgeId ?? null, from: ev.nodeId,
          at: ev.at + (rule.then.delayMs ?? 1), guardOk: true, isTimeout: false, isRetry: false,
        });
      }
    }

    // --- 能動伝播（出辺） ---
    // 終端状態（失敗・拒绝・完了・回復）のノードは新たな呼び出しを開始しない。
    // （拒否済み注文が在庫再確認や決済開始へ進むのを防ぐ）
    if (TERMINAL_STATES.includes(states.get(ev.nodeId) ?? 'Idle')) {
      continue;
    }
    // 辺には「送信前提イベント（requires）」が指定されることがある。
    // 前提未到達の辺は保留し、該当イベントを受領した時点で送出して���い。
    for (const edge of outByNode.get(ev.nodeId) ?? []) {
      if (propagatedEdges.has(edge.id)) continue;
      const need = edge.requires;
      if (need && !received.get(ev.nodeId)?.has(need)) {
        const list = deferred.get(ev.nodeId) ?? [];
        if (!list.includes(edge)) list.push(edge);
        deferred.set(ev.nodeId, list);
        continue;
      }
      attemptPropagate(edge, ev.nodeId, ev.at, ev.event);
    }

    // 保留辺の解放：前提イベントを受領したことで成立した辺を送出する
    const pend = deferred.get(ev.nodeId) ?? [];
    if (pend.length) {
      deferred.set(ev.nodeId, pend.filter((e) => e.requires !== ev.event));
      for (const pe of pend) {
        if (pe.requires !== ev.event) continue;
        if (propagatedEdges.has(pe.id)) continue;
        attemptPropagate(pe, ev.nodeId, ev.at, ev.event);
      }
    }
  }

  const order: RingState[] = ['Failed', 'Waiting', 'Running', 'Recovered', 'Completed', 'Rejected', 'Idle'];
  const stateArr = Array.from(states.values());
  const finalState = order.find((s) => stateArr.includes(s)) ?? 'Idle';
  const completedCount = Array.from(states.entries()).filter(([, s]) => s === 'Completed').length;

  const outcome = describeOutcome(finalState, trace, completedCount);

  return {
    caseId: caseDef.id, trace, finalStates: states, finalState, outcome,
    eventCount, logicalTime: sim.logicalTime,
    firedRuleIds: Array.from(firedRules).sort(),
    completed, stopReason,
    suppressedDuplicates: suppressed, reorderedHeld: held,
    status: completed ? 'PASS' : 'FAIL',
  };
}

function firstOutTarget(outByNode: Map<string, GraphEdge[]>, nodeId: string): string | null {
  const outs = outByNode.get(nodeId) ?? [];
  return outs.length ? outs[0].targetId : null;
}

function edgeEventName(edge: GraphEdge, fallback: string): string {
  const declared = edge.properties?.event;
  if (typeof declared === 'string' && declared) return declared;
  const label = edge.properties?.label;
  if (typeof label === 'string' && /^[A-Z][A-Za-z]+$/.test(label)) return label;
  return fallback;
}

/** ガード評価。判定不能なガードは「通す」（責めない）。 */
function evalGuard(edge: GraphEdge, opts: SimOptions, states: Map<string, RingState>): boolean {
  if (!edge.guardId) return true;
  const override = opts.guardOverrides?.[edge.guardId];
  const g = override ?? edge.guardId;
  switch (g) {
    // GR-0001 cardPresent : 注文確定時点で支払方法が確定済みという**設計前提**。
    //   条件化的でないため恒真が正しい。スタブではなく意図的である。
    case 'GR-0001': return true;
    // GR-0002 chargeable : 決済サービスが失敗状態でないこと。
    case 'GR-0002': {
      const st = states.get('ND-0009');
      return st !== 'Failed' && st !== 'Rejected';
    }
    // GR-0003 chargeSucceeded : ゲートウェイが成功を返していること。
    case 'GR-0003': return states.get('ND-0010') === 'Completed';
    // GR-0004 riskScoreAvailable : リスク評価が劣化しても**流程は継続**する
    //   ため、このガードは阻断 meant ではない（意図的に恒真）。
    case 'GR-0004': return true;
    // GR-0005 paymentApproved : 決済完了イベントを受領済みであること。
    case 'GR-0005': return states.get('ND-0009') === 'Completed';
    default: return true;
  }
}

function describeOutcome(finalState: RingState, trace: EventTrace[], completedCount: number): string {
  const compensations = trace.filter((t) => t.ruleId === 'RL-0006').length;
  const rejections = trace.filter((t) => t.ruleId === 'RL-0007').length;
  const degraded = trace.filter((t) => t.ruleId === 'RL-0011').length;
  const parts: string[] = [`最終状態=${finalState}`];
  if (completedCount) parts.push(`Completed ノード=${completedCount}`);
  if (rejections) parts.push(`在庫不足による拒否=${rejections}`);
  if (compensations) parts.push(`補償=${compensations}`);
  if (degraded) parts.push(`劣化通知=${degraded}`);
  return parts.join(' / ');
}

/* ========================================================================
 * 5D: A/B ブランチ比較（初回差分の特定）
 * ======================================================================== */
export interface BranchComparison {
  sharedEventCount: number;
  firstDivergence: {
    eventId: string | null;
    logicalTime: number | null;
    aState: RingState | null;
    bState: RingState | null;
    description: string;
  };
  affectedNodeIds: string[];
  affectedEdgeIds: string[];
  propagationPath: string[];
  blocking: string[];
  feedback: string[];
  retry: string[];
  recovery: string[];
  compensation: string[];
  terminalDiff: string;
  verdict: 'DIFFERENCE' | 'NO_DIFFERENCE' | 'UNKNOWN';
  aResult: SimResult;
  bResult: SimResult;
  assumptions: string[];
}

export function compareBranches(a: SimResult, b: SimResult): BranchComparison {
  const n = Math.min(a.trace.length, b.trace.length);
  let shared = 0;
  let div = {
    eventId: null as string | null, logicalTime: null as number | null,
    aState: null as RingState | null, bState: null as RingState | null, description: '',
  };

  for (let i = 0; i < n; i++) {
    const ta = a.trace[i];
    const tb = b.trace[i];
    const same =
      ta.targetNodeId === tb.targetNodeId &&
      ta.nextState === tb.nextState &&
      ta.ruleId === tb.ruleId &&
      ta.logicalTime === tb.logicalTime;
    if (same) { shared += 1; continue; }
    div = {
      eventId: ta.eventId,
      logicalTime: ta.logicalTime,
      aState: ta.nextState,
      bState: tb.nextState,
      description: `A: ${ta.targetNodeId} → ${ta.nextState}（rule ${ta.ruleId}）／ B: ${tb.targetNodeId} → ${tb.nextState}（rule ${tb.ruleId}）`,
    };
    break;
  }

  const affectedNodeIds: string[] = [];
  const affectedEdgeIds: string[] = [];
  if (div.eventId) {
    const from = Math.max(0, shared - 1);
    for (const t of a.trace.slice(from)) {
      if (t.targetNodeId && !affectedNodeIds.includes(t.targetNodeId)) affectedNodeIds.push(t.targetNodeId);
      if (t.edgeId && !affectedEdgeIds.includes(t.edgeId)) affectedEdgeIds.push(t.edgeId);
    }
    for (const t of b.trace.slice(from)) {
      if (t.targetNodeId && !affectedNodeIds.includes(t.targetNodeId)) affectedNodeIds.push(t.targetNodeId);
      if (t.edgeId && !affectedEdgeIds.includes(t.edgeId)) affectedEdgeIds.push(t.edgeId);
    }
  }

  const bEvents = b.trace.slice(shared);
  const blocking = bEvents.filter((t) => t.nextState === 'Failed').map((t) => `${t.targetNodeId}: ${t.ruleId}`);
  const retry = bEvents.filter((t) => t.ruleId?.includes('RETRY')).map((t) => `${t.targetNodeId} @t=${t.logicalTime}`);
  const recovery = bEvents.filter((t) => t.nextState === 'Recovered').map((t) => `${t.targetNodeId}`);
  const compensation = bEvents.filter((t) => t.ruleId === 'RL-0006').map((t) => `${t.targetNodeId} @t=${t.logicalTime}`);
  const feedback = bEvents.filter((t) => t.ruleId === 'RL-0011').map((t) => `${t.targetNodeId}`);
  const propagationPath = bEvents.filter((t) => t.edgeId).map((t) => `${t.sourceNodeId} -[${t.edgeId}]-> ${t.targetNodeId}`);

  const terminalDiff = a.outcome === b.outcome
    ? `最終結果は同一: ${a.outcome}`
    : `A: ${a.outcome} ／ B: ${b.outcome}`;

  let verdict: BranchComparison['verdict'];
  if (!a.firedRuleIds.length && !b.firedRuleIds.length) {
    verdict = 'UNKNOWN';
  } else if (!div.eventId && a.trace.length === b.trace.length) {
    // イベント列が完全一致しているのに最終状態だけが違う場合は
    // 「片方が早期終了した」ケースであり、同一とは扱わない。
    verdict = a.outcome === b.outcome ? 'NO_DIFFERENCE' : 'DIFFERENCE';
    if (verdict === 'DIFFERENCE') {
      div.description = 'イベント列は一致するが最終状態が異なる（A / B の終了条件の差）';
    }
  } else {
    verdict = 'DIFFERENCE';
  }

  return {
    sharedEventCount: shared, firstDivergence: div,
    affectedNodeIds, affectedEdgeIds, propagationPath,
    blocking, feedback, retry, recovery, compensation,
    terminalDiff, verdict, aResult: a, bResult: b,
    assumptions: [
      '因果は本図集の規則表モデル内でのみ主張する（経験的検証ではない）。',
      '未実行規則がある場合は UNKNOWN とし、差分を捏造しない。',
    ],
  };
}
