/**
 * プロトタイプ・モデル（Prototype workbench の真源）。
 *
 * v10 `prototype_workbench` 要件:
 *  - 状態モデル: Page / Component / Action / Guard / State / Fixture / Route / Variant を版管理
 *  - 宣言的 Action DSL と deterministic Mock/Fixture（正常 / エラー / タイムアウト / 回復）
 *  - Prototype JSON は Konva Stage.toJSON だけでなく、Page/Action/Fixture を含む
 *  - 5D のエラー/待機/成功/補償状態はプロトタイプの実 DOM 状態へ写像される
 *  - ターゲット本番 API は呼ばない
 */

export type WidgetType =
  | 'Button' | 'Input' | 'Textarea' | 'Select' | 'Radio' | 'Checkbox'
  | 'Tabs' | 'List' | 'Table' | 'Card' | 'Dialog' | 'Drawer' | 'Toast'
  | 'Navigation' | 'Loading' | 'Empty' | 'Error';

export type ActionOp =
  | 'Navigate' | 'OpenTab' | 'SwitchTab' | 'SetState' | 'SetVariable' | 'ShowHide'
  | 'Validate' | 'SubmitMock' | 'OpenDialog' | 'CloseDialog' | 'Filter'
  | 'Sort' | 'Load' | 'Fail' | 'Retry' | 'TriggerCase';

export interface ProtoAction {
  id: string; // ACT-xxxx
  /** 発火元 widget id */
  from: string;
  /** 発火イベント（click / change / submit ...） */
  on: 'click' | 'change' | 'submit' | 'input' | 'load';
  op: ActionOp;
  /** パラメータ（Page/Component/Variable 名など） */
  params: Record<string, unknown>;
  /** Guard（条件を満たさないときは実行しない） */
  guard?: string;
  /** 遷移先状態 */
  setState?: string;
}

export interface ProtoGuard {
  id: string;
  expr: string;
  desc: string;
}

export interface ProtoFixture {
  id: string; // FX-xxxx
  name: string;
  /** データ本体 */
  data: Record<string, unknown>;
  /** 遅延（ms）— タイムアウト演出 */
  delayMs?: number;
  /** 失敗モード */
  outcome?: 'success' | 'error' | 'timeout' | 'empty';
  errorMessage?: string;
}

export interface ProtoWidget {
  id: string; // CW-xxxx
  type: WidgetType;
  name: string;
  x: number; y: number; w: number; h: number;
  props: Record<string, unknown>;
  /** バインド変数 */
  bind?: string;
  /** イベント発火 */
  actions: string[]; // ACT ids
  /** 可視性条件 */
  visibleWhen?: string;
}

export interface ProtoPage {
  id: string; // PG-xxxx
  name: string;
  route: string;
  /** 開いたときに実行する Action */
  onLoad?: string;
  widgets: ProtoWidget[];
  actions: ProtoAction[];
  fixtures: ProtoFixture[];
  /** バインド変数 */
  variables: Record<string, string>;
  /** 状態（ScreenState） */
  states: string[];
  /** 現在の状態（ランタイム） */
  currentState: string;
  /** 紐づく要件 / Case */
  requirementIds: string[];
  caseIds: string[];
}

export interface ProtoVariant {
  id: string;
  name: string;
  width: number;
  height: number;
}

export const PROTO_VARIANTS: ProtoVariant[] = [
  { id: 'VAR-DESKTOP', name: 'Desktop', width: 1280, height: 800 },
  { id: 'VAR-TABLET', name: 'Tablet', width: 768, height: 1024 },
  { id: 'VAR-MOBILE', name: 'Mobile', width: 390, height: 844 },
];

export const PROTO_GUARDS: ProtoGuard[] = [
  { id: 'GRD-0001', expr: "variables.submitAttempted == 'true'", desc: '送信が 1 度以上試行されている' },
  { id: 'GRD-0002', expr: "state == 'Submitting'", desc: '送信中である' },
  { id: 'GRD-0003', expr: "fixture.outcome == 'error'", desc: 'モックがエラーを返す' },
  { id: 'GRD-0004', expr: "fixture.outcome == 'timeout'", desc: 'モックがタイムアウトする' },
];

export const PROTO_PAGES: ProtoPage[] = [
  /* ---------------- SC-0001 Storefront ---------------- */
  {
    id: 'PG-0001', name: 'Storefront', route: '/',
    widgets: [
      { id: 'CW-0001', type: 'Navigation', name: 'TopNav', x: 20, y: 16, w: 600, h: 40, props: { items: ['商品', 'カート', 'アカウント'] }, actions: [] },
      { id: 'CW-0002', type: 'Input', name: 'SearchBox', x: 20, y: 72, w: 320, h: 34, props: { label: '商品を検索', placeholder: 'キーワード' }, bind: 'searchKeyword', actions: ['ACT-0002'] },
      { id: 'CW-0003', type: 'Card', name: 'ProductList', x: 20, y: 124, w: 600, h: 220, props: { title: '商品一覧', fixture: 'FX-0001' }, actions: [] },
      { id: 'CW-0004', type: 'Button', name: 'AddToCart', x: 20, y: 360, w: 180, h: 36, props: { label: 'カートに入れる' }, actions: ['ACT-0001'] },
      { id: 'CW-0005', type: 'Toast', name: 'CartToast', x: 420, y: 360, w: 200, h: 40, props: { message: 'カートに追加しました' }, actions: [] },
      { id: 'CW-0006', type: 'Loading', name: 'ListLoading', x: 20, y: 124, w: 600, h: 220, props: { label: '読み込み中…' }, actions: [] },
      { id: 'CW-0007', type: 'Empty', name: 'ListEmpty', x: 20, y: 124, w: 600, h: 220, props: { message: '該当する商品がありません' }, actions: [] },
    ],
    actions: [
      { id: 'ACT-0001', from: 'CW-0004', on: 'click', op: 'Navigate', params: { page: 'PG-0002' }, setState: 'Ready' },
      { id: 'ACT-0002', from: 'CW-0002', on: 'change', op: 'Filter', params: { fixture: 'FX-0001', field: 'keyword' }, setState: 'Ready' },
    ],
    fixtures: [
      { id: 'FX-0001', name: '商品一覧', data: { items: [{ sku: 'SKU-001', name: ' Polaris  Mug', price: 1200 }, { sku: 'SKU-002', name: 'Meridian Pen', price: 800 }] }, delayMs: 120, outcome: 'success' },
      { id: 'FX-0002', name: '商品一覧(空)', data: { items: [] }, delayMs: 60, outcome: 'empty' },
      { id: 'FX-0003', name: '商品一覧(エラー)', data: {}, delayMs: 80, outcome: 'error', errorMessage: '商品情報を取得できませんでした' },
    ],
    variables: { searchKeyword: '', cartCount: '0' },
    states: ['Loading', 'Ready', 'Empty', 'Error'],
    currentState: 'Ready',
    requirementIds: ['REQ-001'],
    caseIds: ['CS-0001'],
  },
  /* ---------------- SC-0002 Checkout ---------------- */
  {
    id: 'PG-0002', name: 'Checkout', route: '/checkout',
    widgets: [
      { id: 'CW-0010', type: 'Textarea', name: 'OrderNote', x: 20, y: 20, w: 460, h: 90, props: { label: 'ご注文内容', placeholder: 'ご注文内容を入力' }, bind: 'orderNote', actions: ['ACT-0004'] },
      { id: 'CW-0011', type: 'Radio', name: 'PaymentMethod', x: 20, y: 124, w: 460, h: 72, props: { label: 'お支払い方法', options: ['カード', 'コード決済'], value: 'カード' }, bind: 'paymentMethod', actions: ['ACT-0005'] },
      { id: 'CW-0012', type: 'Input', name: 'ItemCount', x: 20, y: 210, w: 200, h: 34, props: { label: '商品点数', value: '1' }, bind: 'itemCount', actions: ['ACT-0006'] },
      { id: 'CW-0013', type: 'Button', name: 'SubmitOrder', x: 20, y: 260, w: 220, h: 36, props: { label: '注文を確定する' }, actions: ['ACT-0003'] },
      { id: 'CW-0014', type: 'Dialog', name: 'ConfirmDialog', x: 160, y: 120, w: 320, h: 160, props: { title: '注文を確定しますか？', body: 'この操作は確定します。' }, actions: [] },
      { id: 'CW-0015', type: 'Error', name: 'SubmitError', x: 20, y: 306, w: 460, h: 56, props: { message: '在庫が不足しています（409 INSUFFICIENT_STOCK）' }, actions: [] },
      { id: 'CW-0016', type: 'Loading', name: 'Submitting', x: 20, y: 306, w: 460, h: 56, props: { label: '注文を処理しています…' }, actions: [] },
      { id: 'CW-0017', type: 'Toast', name: 'SuccessToast', x: 300, y: 260, w: 220, h: 40, props: { message: '注文を受け付けました' }, actions: [] },
    ],
    actions: [
      { id: 'ACT-0003', from: 'CW-0013', on: 'click', op: 'SubmitMock', params: { fixture: 'FX-0004', onSuccess: 'Navigate:PG-0003', onError: 'SetState:Rejected', onTimeout: 'SetState:Waiting' }, guard: "variables.submitAttempted != 'true'", setState: 'Submitting' },
      { id: 'ACT-0004', from: 'CW-0010', on: 'input', op: 'SetVariable', params: { name: 'orderNote' }, setState: 'Editing' },
      { id: 'ACT-0005', from: 'CW-0011', on: 'change', op: 'SetVariable', params: { name: 'paymentMethod' }, setState: 'Editing' },
      { id: 'ACT-0006', from: 'CW-0012', on: 'change', op: 'Validate', params: { field: 'itemCount', rule: 'min:1' }, setState: 'Validating' },
    ],
    fixtures: [
      { id: 'FX-0004', name: '注文作成(成功)', data: { orderId: 'ORD-2026-000123', status: 'Accepted' }, delayMs: 260, outcome: 'success' },
      { id: 'FX-0005', name: '注文作成(在庫不足)', data: { code: '409', message: '在庫が不足しています' }, delayMs: 180, outcome: 'error', errorMessage: '在庫が不足しています（409 INSUFFICIENT_STOCK）' },
      { id: 'FX-0006', name: '注文作成(タイムアウト)', data: {}, delayMs: 3000, outcome: 'timeout', errorMessage: '決済ゲートウェイが応答しません' },
    ],
    variables: { orderNote: '', paymentMethod: 'カード', itemCount: '1', submitAttempted: 'false' },
    states: ['Editing', 'Validating', 'Submitting', 'Accepted', 'Rejected', 'Waiting'],
    currentState: 'Editing',
    requirementIds: ['REQ-001', 'REQ-004'],
    caseIds: ['CS-0001', 'CS-0002'],
  },
  /* ---------------- SC-0003 Order Status ---------------- */
  {
    id: 'PG-0003', name: 'Order Status', route: '/orders/:id',
    widgets: [
      { id: 'CW-0020', type: 'Card', name: 'StatusCard', x: 20, y: 20, w: 460, h: 180, props: { title: '注文 ORD-2026-000123', fixture: 'FX-0007' }, actions: [] },
      { id: 'CW-0021', type: 'Table', name: 'HistoryTable', x: 20, y: 216, w: 460, h: 160, props: { columns: ['時刻', '状態'], rows: [['09:12', 'Accepted'], ['09:13', 'Shipped']] }, actions: [] },
      { id: 'CW-0022', type: 'Button', name: 'CancelOrder', x: 20, y: 392, w: 200, h: 36, props: { label: '注文をキャンセル' }, actions: ['ACT-0007'] },
      { id: 'CW-0023', type: 'Toast', name: 'CancelToast', x: 240, y: 392, w: 240, h: 40, props: { message: 'キャンセルを受け付けました' }, actions: [] },
    ],
    actions: [
      { id: 'ACT-0007', from: 'CW-0022', on: 'click', op: 'SetState', params: { state: 'Cancelled' }, setState: 'Cancelled' },
      { id: 'ACT-0008', from: 'CW-0020', on: 'load', op: 'Load', params: { fixture: 'FX-0007' }, setState: 'Paid' },
    ],
    fixtures: [
      { id: 'FX-0007', name: '注文状態', data: { orderId: 'ORD-2026-000123', status: 'Shipped', amount: 2000 }, delayMs: 140, outcome: 'success' },
    ],
    variables: { orderId: 'ORD-2026-000123' },
    states: ['Loading', 'Paid', 'Shipped', 'Cancelled'],
    currentState: 'Shipped',
    requirementIds: ['REQ-006'],
    caseIds: ['CS-0001'],
  },
];

/* ========================================================================
 * Action DSL 評価器（決定的・副作用なし）
 * ======================================================================== */
export interface RuntimeState {
  pageId: string;
  state: string;
  variables: Record<string, string>;
  openTabIds: string[];
  activeTabId: string;
  visibleDialogs: string[];
  toasts: string[];
  /** 実行済み Action の記録（Trace） */
  trace: { actionId: string; op: ActionOp; at: number; detail: string }[];
  lastFixtureOutcome: 'success' | 'error' | 'timeout' | 'empty' | null;
}

export function newRuntime(page: ProtoPage): RuntimeState {
  return {
    pageId: page.id,
    state: page.currentState,
    variables: { ...page.variables },
    openTabIds: [page.id],
    activeTabId: page.id,
    visibleDialogs: [],
    toasts: [],
    trace: [],
    lastFixtureOutcome: null,
  };
}

export interface EvalResult {
  state: RuntimeState;
  events: { type: 'navigate' | 'toast' | 'error' | 'timeout' | 'state'; text: string; pageId?: string }[];
}

export function evalGuard(expr: string | undefined, rt: RuntimeState): boolean {
  if (!expr) return true;
  // 限定された式評価（eval を使わない: v10 forbidden_at_runtime に任意 eval 禁止）
  const norm = expr.replace(/\s+/g, '');
  const m = norm.match(/^variables\.([A-Za-z0-9_]+)(==|!=)('?)([^']*)\3$/);
  if (m) {
    const lhs = rt.variables[m[1]] ?? '';
    const rhs = m[4];
    return m[2] === '==' ? lhs === rhs : lhs !== rhs;
  }
  const m2 = norm.match(/^state==('?)([^']*)\1$/);
  if (m2) return rt.state === m2[2];
  const m3 = norm.match(/^fixture\.outcome==('?)([^']*)\1$/);
  if (m3) return (rt.lastFixtureOutcome ?? '') === m3[2];
  return true; // 未知の式は「通す」— 阻塞させない（判定不能を失敗扱いしない）
}

export function runAction(
  page: ProtoPage,
  action: ProtoAction,
  rt: RuntimeState,
  now: number,
): EvalResult {
  const events: EvalResult['events'] = [];
  const next: RuntimeState = {
    ...rt,
    variables: { ...rt.variables },
    openTabIds: [...rt.openTabIds],
    visibleDialogs: [...rt.visibleDialogs],
    toasts: [...rt.toasts],
    trace: [...rt.trace],
  };

  if (!evalGuard(action.guard, next)) {
    next.trace.push({ actionId: action.id, op: action.op, at: now, detail: 'guard 未充足のため未実行' });
    return { state: next, events };
  }

  switch (action.op) {
    case 'Navigate': {
      const target = String(action.params.page ?? '');
      events.push({ type: 'navigate', text: `${target} へ遷移`, pageId: target });
      next.trace.push({ actionId: action.id, op: action.op, at: now, detail: `navigate ${target}` });
      break;
    }
    case 'OpenTab': {
      const target = String(action.params.page ?? '');
      if (!next.openTabIds.includes(target)) next.openTabIds.push(target);
      next.activeTabId = target;
      events.push({ type: 'navigate', text: `タブ ${target} を開く`, pageId: target });
      next.trace.push({ actionId: action.id, op: action.op, at: now, detail: `openTab ${target}` });
      break;
    }
    case 'SwitchTab': {
      const target = String(action.params.page ?? '');
      next.activeTabId = target;
      next.trace.push({ actionId: action.id, op: action.op, at: now, detail: `switchTab ${target}` });
      break;
    }
    case 'SetState': {
      const st = String(action.params.state ?? action.setState ?? '');
      next.state = st;
      events.push({ type: 'state', text: `状態 → ${st}` });
      next.trace.push({ actionId: action.id, op: action.op, at: now, detail: `setState ${st}` });
      break;
    }
    case 'SetVariable': {
      const name = String(action.params.name ?? '');
      next.variables[name] = String(action.params.value ?? next.variables[name] ?? '');
      next.trace.push({ actionId: action.id, op: action.op, at: now, detail: `setVariable ${name}` });
      break;
    }
    case 'ShowHide': {
      const target = String(action.params.widget ?? '');
      const show = action.params.show !== false;
      next.variables[`__vis_${target}`] = show ? '1' : '0';
      next.trace.push({ actionId: action.id, op: action.op, at: now, detail: `showHide ${target}=${show}` });
      break;
    }
    case 'Validate': {
      const field = String(action.params.field ?? '');
      const rule = String(action.params.rule ?? '');
      const value = next.variables[field] ?? '';
      let ok = true;
      const min = rule.match(/min:(\d+)/);
      if (min) ok = Number(value) >= Number(min[1]);
      next.variables[`__valid_${field}`] = ok ? '1' : '0';
      next.state = ok ? 'Validating' : 'Editing';
      events.push({ type: ok ? 'state' : 'error', text: ok ? `${field} 検証 OK` : `${field} 検証 NG` });
      next.trace.push({ actionId: action.id, op: action.op, at: now, detail: `validate ${field} ${ok ? 'ok' : 'ng'}` });
      break;
    }
    case 'SubmitMock': {
      const fx = page.fixtures.find((f) => f.id === action.params.fixture);
      const outcome = fx?.outcome ?? 'success';
      next.lastFixtureOutcome = outcome;
      next.variables.submitAttempted = 'true';
      if (outcome === 'success') {
        next.state = 'Accepted';
        events.push({ type: 'state', text: 'Accepted' });
        applyOutcomeParams(action, 'onSuccess', next, events);
      } else if (outcome === 'error') {
        next.state = 'Rejected';
        events.push({ type: 'error', text: fx?.errorMessage ?? 'エラー' });
        applyOutcomeParams(action, 'onError', next, events);
      } else if (outcome === 'timeout') {
        next.state = 'Waiting';
        events.push({ type: 'timeout', text: fx?.errorMessage ?? 'タイムアウト' });
        applyOutcomeParams(action, 'onTimeout', next, events);
      } else {
        next.state = 'Ready';
        applyOutcomeParams(action, 'onEmpty', next, events);
      }
      next.trace.push({ actionId: action.id, op: action.op, at: now, detail: `submitMock ${fx?.id ?? '?'} → ${outcome}` });
      break;
    }
    case 'OpenDialog': {
      const w = String(action.params.widget ?? '');
      if (!next.visibleDialogs.includes(w)) next.visibleDialogs.push(w);
      next.trace.push({ actionId: action.id, op: action.op, at: now, detail: `openDialog ${w}` });
      break;
    }
    case 'CloseDialog': {
      const w = String(action.params.widget ?? '');
      next.visibleDialogs = next.visibleDialogs.filter((x) => x !== w);
      next.trace.push({ actionId: action.id, op: action.op, at: now, detail: `closeDialog ${w}` });
      break;
    }
    case 'Load': {
      const fx = page.fixtures.find((f) => f.id === action.params.fixture);
      next.lastFixtureOutcome = fx?.outcome ?? 'success';
      next.trace.push({ actionId: action.id, op: action.op, at: now, detail: `load ${fx?.id ?? '?'}` });
      break;
    }
    case 'Fail': {
      next.state = 'Rejected';
      events.push({ type: 'error', text: String(action.params.message ?? '失敗') });
      next.trace.push({ actionId: action.id, op: action.op, at: now, detail: 'fail' });
      break;
    }
    case 'Retry': {
      next.state = 'Submitting';
      events.push({ type: 'state', text: '再試行' });
      next.trace.push({ actionId: action.id, op: action.op, at: now, detail: 'retry' });
      break;
    }
    case 'TriggerCase': {
      next.variables.__triggeredCase = String(action.params.caseId ?? '');
      next.trace.push({ actionId: action.id, op: action.op, at: now, detail: `triggerCase ${action.params.caseId}` });
      break;
    }
    case 'Filter': {
      const fx = page.fixtures.find((f) => f.id === action.params.fixture);
      const field = String(action.params.field ?? '');
      const kw = (next.variables.searchKeyword ?? '').toLowerCase();
      const items = Array.isArray((fx?.data as { items?: unknown[] })?.items) ? (fx!.data as { items: unknown[] }).items : [];
      const filtered = kw ? items.filter((it) => JSON.stringify(it).toLowerCase().includes(kw)) : items;
      next.variables.__filteredCount = String(filtered.length);
      next.state = filtered.length ? 'Ready' : 'Empty';
      events.push({ type: 'state', text: `フィルタ結果 ${filtered.length} 件` });
      next.trace.push({ actionId: action.id, op: action.op, at: now, detail: `filter ${field}=${kw} → ${filtered.length}` });
      break;
    }
    case 'Sort': {
      next.trace.push({ actionId: action.id, op: action.op, at: now, detail: `sort ${action.params.field ?? ''}` });
      break;
    }
  }

  if (action.setState && action.op !== 'SetState' && action.op !== 'SubmitMock' && action.op !== 'Validate' && action.op !== 'Filter') {
    next.state = action.setState;
  }
  return { state: next, events };
}

/**
 * onSuccess / onError / onTimeout パラメータの適用。
 * 値は `Navigate:PG-0003` / `SetState:Rejected` のような `Op:Value` 形式。
 * 区切りは最初の ':' を使う（固定オフセットの slice は範囲外で 1 文字ずれる）。
 */
function applyOutcomeParams(
  action: ProtoAction,
  key: 'onSuccess' | 'onError' | 'onTimeout' | 'onEmpty',
  next: RuntimeState,
  events: EvalResult['events'],
): void {
  const raw = String(action.params[key] ?? '');
  if (!raw) return;
  const sep = raw.indexOf(':');
  const op = sep >= 0 ? raw.slice(0, sep) : raw;
  const value = sep >= 0 ? raw.slice(sep + 1) : '';
  if (op === 'Navigate' && value) {
    events.push({ type: 'navigate', text: raw, pageId: value });
  } else if (op === 'SetState' && value) {
    next.state = value;
    events.push({ type: 'state', text: `状態 → ${value}` });
  } else if (op === 'TriggerCase' && value) {
    next.variables.__triggeredCase = value;
  }
}

/** 実行可能な Action を ID から引く */
export function actionById(page: ProtoPage, id: string): ProtoAction | undefined {
  return page.actions.find((a) => a.id === id);
}

export function pageById(id: string): ProtoPage | undefined {
  return PROTO_PAGES.find((p) => p.id === id);
}

/** Prototype JSON（Stage.toJSON ではなくページ/アクションを含む） */
export function serializePrototype(pages: ProtoPage[] = PROTO_PAGES): string {
  return JSON.stringify({
    version: 'prototype-v1',
    pages,
    guards: PROTO_GUARDS,
    variants: PROTO_VARIANTS,
  }, null, 2);
}
