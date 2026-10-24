/**
 * アプリ状態ストア + 軽量イベントバス。
 *
 * **次元の継承関係**（本図集の中心設計）:
 *   1D Prompt → 2D キャンバス → 3D 空間シーン → 4D 動的 Case → 5D 因果ラボ
 *
 * 各次元は独立したタブではなく、**同一の作業空間の段階的特化**である。
 * 直前の次元で選んだ対象が、その次元の初期フォーカスとして引き継がれる。
 * すべて同一の FactGraph / Case / Rule に対して表現が変わるだけである。
 */

import { buildGraph, graphStats, type AtlasGraph } from '../model/graph';
import { MODEL } from '../model/factory';
import type { DimensionId, EventTrace, GraphNode, RingState } from '../model/types';

export type Selection =
  | { kind: 'node'; id: string }
  | { kind: 'edge'; id: string }
  | { kind: 'port'; id: string }
  | { kind: 'requirement'; id: string }
  | { kind: 'prompt'; id: string }
  | { kind: 'case'; id: string }
  | { kind: 'screen'; id: string }
  | { kind: 'diagram'; id: string }
  | { kind: 'test'; id: string }
  | { kind: 'intervention'; id: string }
  | { kind: 'none'; id: '' };

/** 継承チェーンの各段。パンくず导航と次元の受け渡しに使う。 */
export interface ChainLink {
  dim: DimensionId;
  selection: Selection;
  /** パンくず表示名 */
  label: string;
  /** この段で実際に Monsters した対象（説明文） */
  detail: string;
}

/** 次元間.focus の受け渡しpayload。 */
export interface FocusHint {
  nodeIds: string[];
  edgeIds: string[];
  caseIds: string[];
  requirementIds: string[];
}

export const EMPTY_FOCUS: FocusHint = { nodeIds: [], edgeIds: [], caseIds: [], requirementIds: [] };

export interface AppState {
  dimension: DimensionId;
  selection: Selection;
  fact: AtlasGraph;
  /** 継承チェーン（1D → 現在次元）。パンくずの描画と次元の受け渡しに使う。 */
  chain: ChainLink[];
  /** 次の次元へ持ち越すフォーカス（現在次元から導出したもの） */
  focus: FocusHint;
  /** 4D / 5D が操作する現在ケース */
  activeCaseId: string;
  /** 4D 再生位置（イベント index） */
  playhead: number;
  playing: boolean;
  /** 5D 分岐の B 側干渉 ID */
  interventionId: string;
  /** 現在選択中のケースのトレース（キャッシュ） */
  traces: Map<string, EventTrace[]>;
  /** 現在のリング状態オーバーレイ */
  ringStates: Map<string, RingState>;
  /** 2D キャンバス表示オプション */
  canvasOpts: {
    showDomains: boolean;
    showPorts: boolean;
    showLabels: boolean;
    detail: number; // 0..3
    layerFilter: string;
    /** 2D 流程アニメーションの再生中か */
    flowPlaying: boolean;
    /** 2D 流程アニメーションの現在ステップ */
    flowStep: number;
  };
  /** プロトタイプ・タブ */
  prototypeTabId: string;
  /** 3D ビュー */
  view3d: string;
  /** GPU 状態 */
  webglOk: boolean | null;
  /** 実行記録 */
  lastRun: { label: string; status: string; detail: string; at: string } | null;
}

type Listener = (s: AppState) => void;

class Store {
  state: AppState;
  private listeners = new Map<Listener, string>();

  constructor() {
    const fact = buildGraph(MODEL.nodes, MODEL.edges, MODEL.ports);
    this.state = {
      dimension: '1D',
      selection: { kind: 'none', id: '' },
      fact,
      chain: [],
      focus: EMPTY_FOCUS,
      activeCaseId: MODEL.cases[0].id,
      playhead: 0,
      playing: false,
      interventionId: MODEL.interventions[0].id,
      traces: new Map(),
      ringStates: new Map(),
      canvasOpts: {
        showDomains: true, showPorts: false, showLabels: true,
        detail: 2, layerFilter: 'all', flowPlaying: false, flowStep: 0,
      },
      prototypeTabId: 'SC-0001',
      view3d: 'Overview',
      webglOk: null,
      lastRun: null,
    };
  }

  /** name は購読に識別名を付ける。失敗時の原因特定に使う（錯乱時の無言を無くす）。 */
  subscribe(fn: Listener, name = 'anonymous'): () => void {
    this.listeners.set(fn, name);
    return () => this.listeners.delete(fn);
  }

  emit(): void {
    // 購読者の例外を**隔離**する。1 つのビューが mount に失敗しても
    // 他のビュー（3D / 4D / 5D）やステータスバーが巻き添えで止まらない。
    for (const [fn, name] of this.listeners) {
      try {
        fn(this.state);
      } catch (err) {
        console.error('[atlas] listener error (isolated) in "' + name + '":', err);
      }
    }
  }

  set(patch: Partial<AppState>): void {
    this.state = { ...this.state, ...patch };
    this.emit();
  }

  /**
   * 選択を設定し、**継承チェーンを更新**する。
   * 同一次元の段は置き換え、より下位（後続）の段は破棄する
   * （上位に戻ったときに下流の文脈が残らないよう）。
   */
  select(sel: Selection, opts: { record?: boolean } = {}): void {
    const record = opts.record !== false;
    const dim = this.state.dimension;
    let chain = this.state.chain;
    if (record && sel.kind !== 'none') {
      const link: ChainLink = {
        dim,
        selection: sel,
        label: describeSelection(sel),
        detail: describeSelectionDetail(sel),
      };
      const idx = chain.findIndex((c) => c.dim === dim);
      if (idx >= 0) chain = [...chain.slice(0, idx), link];
      else chain = [...chain, link];
    }
    this.state = {
      ...this.state,
      selection: sel,
      chain,
      focus: deriveFocus(sel),
      // Case 選択は 4D/5D が操作する基線ケースも同時に更新する
      ...(sel.kind === 'case' ? { activeCaseId: sel.id } : {}),
    };
    this.emit();
  }

  /**
   * 次元を移動する。**上位の段からフォーカスを引き継ぐ**。
   * - 2D は 1D の選択（要件 / Prompt）から関連ノードをfocusする
   * - 3D は 2D の選択（Node / Edge）からカメラをfocusする
   * - 4D は 3D の選択（Node）から関連 Case を絞る
   * - 5D は 4D の選択（Case）を基線にする
   */
  goto(dim: DimensionId, sel?: Selection): void {
    const prev = this.state.dimension;
    let chain = this.state.chain;
    if (sel && sel.kind !== 'none') {
      const link: ChainLink = {
        dim: prev,
        selection: sel,
        label: describeSelection(sel),
        detail: describeSelectionDetail(sel),
      };
      const idx = chain.findIndex((c) => c.dim === prev);
      chain = idx >= 0 ? [...chain.slice(0, idx), link] : [...chain, link];
    }
    // 下位（chain 上で dim より後ろ）の段は破棄する
    const dimOrder: DimensionId[] = ['1D', '2D', '3D', '4D', '5D'];
    const di = dimOrder.indexOf(dim);
    if (di >= 0) {
      const keep = chain.filter((c) => {
        const ci = dimOrder.indexOf(c.dim);
        return ci < 0 || ci < di;
      });
      chain = keep;
    }
    this.state = { ...this.state, dimension: dim, chain, focus: deriveFocus(this.state.selection) };
    this.emit();
  }

  /** パンくずの某段へ戻る（選択ごと復元） */
  restoreChain(index: number): void {
    const link = this.state.chain[index];
    if (!link) return;
    const dimOrder: DimensionId[] = ['1D', '2D', '3D', '4D', '5D'];
    const di = dimOrder.indexOf(link.dim);
    const chain = this.state.chain.slice(0, di >= 0 ? di + 1 : index + 1);
    this.state = {
      ...this.state,
      dimension: link.dim,
      selection: link.selection,
      chain,
      focus: deriveFocus(link.selection),
    };
    this.emit();
  }

  node(id: string): GraphNode | undefined {
    return this.state.fact.nodes.get(id);
  }

  stats() {
    return graphStats(this.state.fact);
  }
}

export const store = new Store();

/* ========================================================================
 * 継承チェーンの派生規則
 * 「上位の次元で何を選んだか」から「下位の次元で何にフォーカスするか」を決める。
 * ======================================================================== */

/** 選択の表示名 */
export function describeSelection(sel: Selection): string {
  if (sel.kind === 'none') return '—';
  switch (sel.kind) {
    case 'node': return MODEL.nodes.find((n) => n.id === sel.id)?.name ?? sel.id;
    case 'edge': {
      const e = MODEL.edges.find((x) => x.id === sel.id);
      return e ? `${e.sourceId} → ${e.targetId}` : sel.id;
    }
    case 'port': return MODEL.ports.find((p) => p.id === sel.id)?.name ?? sel.id;
    case 'requirement': return sel.id;
    case 'prompt': return `${sel.id} v${MODEL.prompts.find((p) => p.id === sel.id)?.version ?? ''}`;
    case 'case': return `${sel.id} ${MODEL.cases.find((c) => c.id === sel.id)?.kind ?? ''}`;
    case 'screen': return MODEL.screens.find((s) => s.id === sel.id)?.name ?? sel.id;
    case 'diagram': return MODEL.diagrams.find((d) => d.id === sel.id)?.title ?? sel.id;
    case 'test': return sel.id;
    case 'intervention': return `${sel.id} ${MODEL.interventions.find((i) => i.id === sel.id)?.op ?? ''}`;
  }
}

/** 選択の説明文（パンくずの補助表示） */
export function describeSelectionDetail(sel: Selection): string {
  if (sel.kind === 'none') return '未選択';
  switch (sel.kind) {
    case 'node': return MODEL.nodes.find((n) => n.id === sel.id)?.role ?? '';
    case 'requirement': return MODEL.requirements.find((r) => r.id === sel.id)?.intent ?? '';
    case 'case': return MODEL.cases.find((c) => c.id === sel.id)?.description ?? '';
    case 'intervention': return MODEL.interventions.find((i) => i.id === sel.id)?.note ?? '';
    default: return '';
  }
}

/**
 * 上位次元の選択から、下位次元のフォーカス対象を導出する。
 * - 要件 / Prompt → 関係するノード（追跡マトリクスの実 ID で辿る）
 * - Node / Edge → そのノード自身と接続ノード
 * - Case → その Case が発火するノード
 */
export function deriveFocus(sel: Selection): FocusHint {
  const empty: FocusHint = { nodeIds: [], edgeIds: [], caseIds: [], requirementIds: [] };

  if (sel.kind === 'none') return empty;

  if (sel.kind === 'requirement') {
    const row = MODEL.traceability.find((t) => t.requirementId === sel.id);
    if (!row) return empty;
    return {
      nodeIds: row.nodeIds,
      edgeIds: row.edgeIds,
      caseIds: row.caseIds,
      requirementIds: [sel.id],
    };
  }

  if (sel.kind === 'prompt') {
    const p = MODEL.prompts.find((x) => x.id === sel.id);
    if (!p) return empty;
    const nodeIds = p.nodeEdgeIds.filter((x) => x.startsWith('ND-'));
    const edgeIds = p.nodeEdgeIds.filter((x) => x.startsWith('ED-'));
    return { nodeIds, edgeIds, caseIds: p.caseIds, requirementIds: p.requirementIds };
  }

  if (sel.kind === 'node') {
    const outs = MODEL.edges.filter((e) => e.sourceId === sel.id);
    const ins = MODEL.edges.filter((e) => e.targetId === sel.id);
    const related = new Set<string>([sel.id]);
    for (const e of [...outs, ...ins]) { related.add(e.sourceId); related.add(e.targetId); }
    return {
      nodeIds: Array.from(related),
      edgeIds: [...outs, ...ins].map((e) => e.id),
      caseIds: MODEL.cases.filter((c) => c.trigger.nodeId === sel.id || c.faults.some((f) => f.targetNodeId === sel.id)).map((c) => c.id),
      requirementIds: [],
    };
  }

  if (sel.kind === 'edge') {
    const e = MODEL.edges.find((x) => x.id === sel.id);
    if (!e) return empty;
    return {
      nodeIds: [e.sourceId, e.targetId],
      edgeIds: [e.id],
      caseIds: MODEL.cases.filter((c) => c.faults.some((f) => f.targetEdgeId === sel.id)).map((c) => c.id),
      requirementIds: [],
    };
  }

  if (sel.kind === 'case') {
    const c = MODEL.cases.find((x) => x.id === sel.id);
    if (!c) return empty;
    const nodes = new Set<string>([c.trigger.nodeId]);
    for (const f of c.faults) {
      if (f.targetNodeId) nodes.add(f.targetNodeId);
      if (f.targetEdgeId) {
        const e = MODEL.edges.find((x) => x.id === f.targetEdgeId);
        if (e) { nodes.add(e.sourceId); nodes.add(e.targetId); }
      }
    }
    return {
      nodeIds: Array.from(nodes),
      edgeIds: c.faults.map((f) => f.targetEdgeId ?? '').filter(Boolean),
      caseIds: [sel.id],
      requirementIds: c.requirementIds,
    };
  }

  if (sel.kind === 'intervention') {
    const iv = MODEL.interventions.find((x) => x.id === sel.id);
    if (!iv) return empty;
    const target = MODEL.nodes.find((n) => n.id === iv.targetId);
    return {
      nodeIds: target ? [target.id] : [],
      edgeIds: [],
      caseIds: MODEL.scenarioDeltas.filter((d) => d.ops.some((o) => o.id === iv.id)).map((d) => d.caseId),
      requirementIds: [],
    };
  }

  return empty;
}

/* ---------- ドメインポール ---------- */
export const DOMAIN_COLOR: Record<string, string> = {
  Core: '#4C83FF', Interaction: '#19AFA3', Data: '#32B67A', Security: '#E8B34F',
  Intelligence: '#A276E8', Infrastructure: '#8397B7', External: '#38A6D6',
  Operations: '#D87792', Unknown: '#81909F',
};

export const RING_COLOR: Record<RingState, string> = {
  Idle: '#81909F', Running: '#82ADFA', Waiting: '#F0BA63', Completed: '#74CA9D',
  Failed: '#F08886', Recovered: '#5AC7C3', Rejected: '#F0BA63', Unknown: '#81909F',
};

export const KIND_LABEL: Record<string, string> = {
  Actor: 'アクタ', Input: '入力', Processor: 'プロセッサ', Decision: '判断',
  Storage: 'ストア', Message: 'メッセージ', Interface: 'インタフェース',
  Security: 'セキュリティ', Agent: 'エージェント', Composition: '合成', Output: '出力',
};

/* ---------- ユーティリティ ---------- */
export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K, attrs: Record<string, string | number | boolean | ((e: never) => void)> = {}, children: (Node | string | null | undefined)[] | string = [],): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === 'class') e.className = String(v);
    else if (k === 'html') e.innerHTML = String(v);
    else if (k === 'text') e.textContent = String(v);
    else if (typeof v === 'boolean') {
      // 真偽属性（checked / selected / disabled / hidden ...）は
      // setAttribute すると「空文字 = true」になるため、**プロパティ**に代入する。
      // setAttribute('checked','') は checked=true を意味し、
      // 「未選択」を表現できない（5D の干渉チェックが全部ONになっていた原因）。
      (e as unknown as Record<string, unknown>)[k] = v;
    }
    else if (k.startsWith('on') && typeof v === 'function') {
      // イベントハンドラは **関数として** 割り当てる。
      // setAttribute('onclick', fn) では関数の *ソース文字列* が属性値になり、
      // HTML 仕様ではインライン属性の内容が「関数本体」としてコンパイルされるため、
      // 矢印関数が生成されるだけで **一度も呼ばれない**（無言で全ハンドラ失效）。
      (e as unknown as Record<string, unknown>)[k.toLowerCase()] = v;
    }
    else if (k.startsWith('on') && typeof v === 'string') e.setAttribute(k, v);
    else if (typeof v === 'number' || typeof v === 'string') e.setAttribute(k, String(v));
  }
  // null / undefined は「描画しない」意味。文字列化すると "null" が画面に出るため除外する。
  for (const c of (Array.isArray(children) ? children : [children])) {
    if (c === null || c === undefined) continue;
    e.append(c);
  }
  return e;
}

export function clear(el: HTMLElement): void {
  while (el.firstChild) el.removeChild(el.firstChild);
}

export function fmtTime(ms: number): string {
  return `t=${ms}ms`;
}

export function shortId(id: string): string {
  return id.length > 12 ? id.slice(0, 10) + '…' : id;
}
