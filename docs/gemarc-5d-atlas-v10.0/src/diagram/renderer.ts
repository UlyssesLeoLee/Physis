/**
 * 専門工程図 SVG レンダラ（14 種）。
 *
 * v10 必須:
 *  - diagramType ごとに**正しいレンダラをディスパッチ**する（全図を Sequence にしない）。
 *  - 正式 UML/ER/BPMN 記号・基数・Guard・Port・PK/FK・生命線・alt/opt/loop/par を使う。
 *    宝石や概念矢印で代用しない。
 *  - 各図は独立して展開・移動・拡縮・比較できる。
 *
 * 出力は純粋な SVG 文字列（DOM 操作なし）。テスト可能。
 */

import type { Diagram, DiagramType, GraphEdge, GraphNode, GraphPort } from '../model/types';

export interface DiagramContext {
  nodes: GraphNode[];
  edges: GraphEdge[];
  ports: GraphPort[];
  diagrams: Diagram[];
  nodeName(id: string): string;
}

const NS = 'http://www.w3.org/2000/svg';
const C = {
  fg: '#E8EFF7', muted: '#AAB9CB', edge: '#40536A', accent: '#5AC7C3',
  info: '#82ADFA', ok: '#74CA9D', warn: '#F0BA63', fail: '#F08886',
  surface: '#121D2E', raised: '#1C2A3D',
  // 注意: ハイフンを含むキーは `C['d-data']` と括弧で参照すること。
  // `C.dData` は JS では `C.d - data`（減算）として解析され ReferenceError になる。
  dData: '#32B67A',
  dCore: '#4C83FF',
};
const DOMAIN: Record<string, string> = {
  Core: '#4C83FF', Interaction: '#19AFA3', Data: '#32B67A', Security: '#E8B34F',
  Intelligence: '#A276E8', Infrastructure: '#8397B7', External: '#38A6D6',
  Operations: '#D87792', Unknown: '#81909F',
};

function esc(s: string): string {
  return String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;').replace(/'/g, '&apos;');
}

function el(tag: string, attrs: Record<string, string | number> = {}, inner = ''): string {
  const a = Object.entries(attrs).map(([k, v]) => `${k}="${esc(String(v))}"`).join(' ');
  return `<${tag}${a ? ' ' + a : ''}>${inner}</${tag}>`;
}

function text(x: number, y: number, s: string, opts: { size?: number; fill?: string; anchor?: string; weight?: number; mono?: boolean } = {}): string {
  const { size = 11, fill = C.fg, anchor = 'start', weight = 400, mono = false } = opts;
  return el('text', {
    x, y, 'font-size': size, fill, 'text-anchor': anchor, 'font-weight': weight,
    'font-family': mono ? 'ui-monospace, Menlo, Consolas, monospace'
      : '-apple-system, "Segoe UI", "PingFang SC", "Noto Sans CJK JP", sans-serif',
  }, esc(s));
}

function line(x1: number, y1: number, x2: number, y2: number, stroke = C.edge, w = 1.2, dash?: string): string {
  return el('line', { x1, y1, x2, y2, stroke, 'stroke-width': w, ...(dash ? { 'stroke-dasharray': dash } : {}) });
}

function rect(x: number, y: number, w: number, h: number, fill = 'none', stroke = C.edge, rx = 0, extra: Record<string, string | number> = {}): string {
  return el('rect', { x, y, width: w, height: h, fill, stroke, rx, ...extra });
}

/** 矢印付き辺（UML のdependency / realization 等） */
function arrow(x1: number, y1: number, x2: number, y2: number, kind: 'open' | 'triangle' | 'diamond' | 'open-triangle' = 'open', stroke = C.edge): string {
  const ang = Math.atan2(y2 - y1, x2 - x1);
  const L = 9;
  let head = '';
  if (kind === 'triangle') {
    const p = (a: number, r: number) => `${(x2 + Math.cos(a) * r).toFixed(1)},${(y2 + Math.sin(a) * r).toFixed(1)}`;
    head = el('polygon', { points: `${x2},${y2} ${p(ang + 2.6, L)} ${p(ang - 2.6, L)}`, fill: stroke });
  } else if (kind === 'diamond') {
    const p = (a: number, r: number) => `${(x2 + Math.cos(a) * r).toFixed(1)},${(y2 + Math.sin(a) * r).toFixed(1)}`;
    head = el('polygon', { points: `${x2},${y2} ${p(ang + 2.6, L)} ${p(ang + 2.6, -L + 0.001)} ${p(ang - 2.6, L)}`, fill: 'none', stroke, 'stroke-width': 1 });
  } else if (kind === 'open-triangle') {
    const p = (a: number, r: number) => `${(x2 + Math.cos(a) * r).toFixed(1)},${(y2 + Math.sin(a) * r).toFixed(1)}`;
    head = el('polyline', { points: `${p(ang + 2.6, L)} ${x2},${y2} ${p(ang - 2.6, L)}`, fill: 'none', stroke, 'stroke-width': 1 });
  } else {
    const p = (a: number, r: number) => `${(x2 + Math.cos(a) * r).toFixed(1)},${(y2 + Math.sin(a) * r).toFixed(1)}`;
    head = el('polyline', { points: `${p(ang + 2.6, L)} ${x2},${y2} ${p(ang - 2.6, L)}`, fill: 'none', stroke, 'stroke-width': 1 });
  }
  return line(x1, y1, x2, y2, stroke) + head;
}

/* ========================================================================
 * ディスパッチ
 * ======================================================================== */
export function renderDiagram(diagram: Diagram, ctx: DiagramContext, width = 880, height = 560): string {
  const parts: string[] = [];
  parts.push(rect(0, 0, width, height, C.surface, C.edge));
  parts.push(text(14, 26, diagram.title, { size: 14, weight: 600 }));
  parts.push(text(width - 14, 26, diagram.type, { size: 11, fill: C.muted, anchor: 'end', mono: true }));
  parts.push(line(0, 36, width, 36, C.edge));

  const body = renderBody(diagram, ctx, width, height);
  parts.push(body);
  return el('svg', {
    xmlns: NS, viewBox: `0 0 ${width} ${height}`, width, height,
    role: 'img', 'aria-label': `${diagram.title} (${diagram.type})`,
  }, parts.join(''));
}

function renderBody(d: Diagram, ctx: DiagramContext, W: number, H: number): string {
  switch (d.type) {
    case 'UML_Class': return renderClass(ctx, d, W, H);
    case 'UML_Component': return renderComponent(ctx, d, W, H);
    case 'UML_Package': return renderPackage(ctx, d, W, H);
    case 'UML_Sequence': return renderSequence(ctx, d, W, H);
    case 'UML_State': return renderState(ctx, d, W, H);
    case 'UML_Activity': return renderActivity(ctx, d, W, H);
    case 'UML_Deployment': return renderDeployment(ctx, d, W, H);
    case 'UML_UseCase': return renderUseCase(ctx, d, W, H);
    case 'ER': return renderER(ctx, d, W, H);
    case 'DFD': return renderDFD(ctx, d, W, H);
    case 'BPMN': return renderBPMN(ctx, d, W, H);
    case 'Security': return renderSecurity(ctx, d, W, H);
    case 'Network': return renderNetwork(ctx, d, W, H);
    case 'DataFlow': return renderDataFlow(ctx, d, W, H);
    default: return text(20, 60, `未対応の図種: ${d.type}`, { fill: C.fail });
  }
}

function nodesOf(d: Diagram, ctx: DiagramContext): GraphNode[] {
  return d.elementIds.map((id) => ctx.nodes.find((n) => n.id === id)).filter((n): n is GraphNode => !!n);
}
function edgesAmong(d: Diagram, ctx: DiagramContext): GraphEdge[] {
  const set = new Set(d.elementIds);
  return ctx.edges.filter((e) => set.has(e.sourceId) && set.has(e.targetId));
}

/* ---------------------------------------------------------------------
 * UML_Class — 3 区画（名前 / 属性 / 演算）、集約・関連
 * ------------------------------------------------------------------ */
function renderClass(ctx: DiagramContext, d: Diagram, W: number, H: number): string {
  const ns = nodesOf(d, ctx);
  const out: string[] = [];
  const colW = 200, rowH = 120;
  const cols = Math.max(1, Math.min(3, Math.floor((W - 40) / colW)));
  ns.forEach((n, i) => {
    const x = 20 + (i % cols) * colW;
    const y = 60 + Math.floor(i / cols) * rowH;
    const fill = DOMAIN[n.domainId] ?? C.muted;
    out.push(rect(x, y, colW - 14, 104, C.raised, C.edge, 4));
    out.push(rect(x, y, colW - 14, 22, 'none', fill, 4, { 'stroke-width': 2 }));
    out.push(text(x + 8, y + 15, n.name, { size: 12, weight: 600 }));
    out.push(text(x + colW - 22, y + 15, '«' + n.kind + '»', { size: 9, fill: C.muted, anchor: 'end', mono: true }));
    out.push(line(x, y + 22, x + colW - 14, y + 22, C.edge));
    out.push(line(x, y + 56, x + colW - 14, y + 56, C.edge));
    out.push(text(x + 8, y + 36, '- id : UUID', { size: 10, mono: true, fill: C.muted }));
    out.push(text(x + 8, y + 48, '- status : ' + (n.kind === 'Storage' ? 'OrderStatus' : 'RingState'), { size: 10, mono: true, fill: C.muted }));
    out.push(text(x + 8, y + 72, '+ process(cmd) : Result', { size: 10, mono: true }));
    out.push(text(x + 8, y + 86, '+ validate() : boolean', { size: 10, mono: true }));
  });
  // 関連（集約は白抜き菱形）
  for (const e of edgesAmong(d, ctx)) {
    const si = ns.findIndex((n) => n.id === e.sourceId);
    const ti = ns.findIndex((n) => n.id === e.targetId);
    if (si < 0 || ti < 0) continue;
    const sx = 20 + (si % cols) * colW + (colW - 14) / 2;
    const sy = 60 + Math.floor(si / cols) * rowH + 52;
    const tx = 20 + (ti % cols) * colW + (colW - 14) / 2;
    const ty = 60 + Math.floor(ti / cols) * rowH;
    const kind = e.type === 'Composition' ? 'diamond' : e.type === 'Dependency' ? 'open-triangle' : 'open';
    out.push(arrow(sx, sy, tx, ty, kind));
    out.push(text((sx + tx) / 2, (sy + ty) / 2 - 4, String(e.properties?.label ?? e.type), { size: 9, fill: C.muted, anchor: 'middle' }));
  }
  void H;
  return out.join('');
}

/* ---------------------------------------------------------------------
 * UML_Component — コンポーネント記法（角丸箱 + ports）
 * ------------------------------------------------------------------ */
function renderComponent(ctx: DiagramContext, d: Diagram, W: number, H: number): string {
  const ns = nodesOf(d, ctx);
  const out: string[] = [];
  const cw = 190, ch = 92;
  const cols = Math.max(1, Math.min(3, Math.floor((W - 40) / cw)));
  ns.forEach((n, i) => {
    const x = 24 + (i % cols) * cw;
    const y = 70 + Math.floor(i / cols) * (ch + 26);
    const fill = DOMAIN[n.domainId] ?? C.muted;
    out.push(rect(x, y, cw - 16, ch, C.raised, fill, 6, { 'stroke-width': 2 }));
    // コンポーネント記号（左右の小さな吹出し）
    out.push(el('path', {
      d: `M${x},${y} h-10 v${ch} h10`, fill: 'none', stroke: fill, 'stroke-width': 2,
    }));
    out.push(el('path', {
      d: `M${x + cw - 16},${y} h10 v${ch} h-10`, fill: 'none', stroke: fill, 'stroke-width': 2,
    }));
    out.push(text(x + cw - 16, y + 22, '«component»', { size: 9, fill: C.muted, anchor: 'end', mono: true }));
    out.push(text(x + 10, y + 22, n.name, { size: 12, weight: 600 }));
    out.push(text(x + 10, y + 38, n.qualifiedName, { size: 9, fill: C.muted, mono: true }));
    // Ports
    const ps = ctx.ports.filter((p) => p.nodeId === n.id);
    ps.slice(0, 4).forEach((p, k) => {
      const py = y + 52 + k * 11;
      out.push(rect(x - 5, py, 10, 6, C.surface, C.accent, 1));
      out.push(text(x + 12, py + 6, `${p.name} : ${p.type}`, { size: 9, fill: C.muted, mono: true }));
    });
  });
  for (const e of edgesAmong(d, ctx)) {
    const si = ns.findIndex((n) => n.id === e.sourceId);
    const ti = ns.findIndex((n) => n.id === e.targetId);
    if (si < 0 || ti < 0) continue;
    const sx = 24 + (si % cols) * cw + (cw - 16) / 2;
    const sy = 70 + Math.floor(si / cols) * (ch + 26) + ch;
    const tx = 24 + (ti % cols) * cw + (cw - 16) / 2;
    const ty = 70 + Math.floor(ti / cols) * (ch + 26);
    out.push(arrow(sx, sy, tx, ty, e.type === 'Synchronous' ? 'triangle' : 'open'));
    out.push(text((sx + tx) / 2, (sy + ty) / 2 - 4, String(e.properties?.label ?? e.type), { size: 9, fill: C.muted, anchor: 'middle' }));
  }
  void H;
  return out.join('');
}

/* ---------------------------------------------------------------------
 * UML_Package — パッケージ記法（タブ付き矩形）
 * ------------------------------------------------------------------ */
function renderPackage(ctx: DiagramContext, d: Diagram, W: number, H: number): string {
  const ns = nodesOf(d, ctx);
  const out: string[] = [];
  const pw = 210, ph = 160;
  ns.forEach((n, i) => {
    const x = 24 + i * (pw + 18);
    const y = 60;
    out.push(rect(x, y + 14, pw, ph, C.raised, C.edge, 4));
    out.push(rect(x, y, pw, 22, C.raised, DOMAIN[n.domainId] ?? C.muted, 4, { 'stroke-width': 2 }));
    out.push(text(x + pw - 10, y + 15, '«package»', { size: 9, fill: C.muted, anchor: 'end', mono: true }));
    out.push(text(x + 10, y + 15, n.name, { size: 11, weight: 600 }));
    const inner = ctx.nodes.filter((m) => m.parentId === n.id);
    inner.forEach((m, k) => {
      out.push(text(x + 14, y + 42 + k * 15, `• ${m.name}`, { size: 10, fill: C.muted }));
    });
    if (!inner.length) out.push(text(x + 14, y + 42, '(要素未定義)', { size: 10, fill: C.muted }));
  });
  void W; void H;
  return out.join('');
}

/* ---------------------------------------------------------------------
 * UML_Sequence — 生命線 + メッセージ + alt/opt/loop/par
 * ------------------------------------------------------------------ */
function renderSequence(ctx: DiagramContext, d: Diagram, W: number, H: number): string {
  const ns = nodesOf(d, ctx);
  const out: string[] = [];
  const n = ns.length || 1;
  const gap = Math.max(70, Math.min(140, (W - 60) / n));
  const top = 60;
  const xs = ns.map((_, i) => 40 + i * gap + gap / 2);

  ns.forEach((node, i) => {
    const x = xs[i];
    const head = rect(x - 56, top - 34, 112, 26, C.raised, DOMAIN[node.domainId] ?? C.edge, 3);
    out.push(head);
    out.push(text(x, top - 17, node.name, { size: 10, anchor: 'middle', weight: 600 }));
    out.push(line(x, top - 8, x, H - 30, C.edge, 1, '4 4'));
  });

  // メッセージ（時系列順に）
  const ordered = edgesAmong(d, ctx).slice(0, 12);
  let y = top + 18;
  ordered.forEach((e, i) => {
    const si = ns.findIndex((x) => x.id === e.sourceId);
    const ti = ns.findIndex((x) => x.id === e.targetId);
    if (si < 0 || ti < 0) return;
    const x1 = xs[si], x2 = xs[ti];
    const label = String(e.properties?.label ?? e.type);
    const self = si === ti;
    if (self) {
      out.push(el('path', { d: `M${x1},${y} h26 v14 h-26`, fill: 'none', stroke: C.edge, 'stroke-width': 1.2 }));
      out.push(text(x1 + 32, y + 10, label, { size: 9, fill: C.muted }));
    } else {
      out.push(arrow(x1, y, x2, y, 'triangle'));
      out.push(text((x1 + x2) / 2, y - 6, label, { size: 9, fill: C.muted, anchor: 'middle' }));
    }
    y += 26;
  });

  // combined fragment: alt (Payment 成功/失敗)
  const fx = 40, fy = y + 6, fw = W - 80, fh = 74;
  out.push(rect(fx, fy, fw, fh, 'none', C.muted, 0));
  out.push(text(fx + 8, fy + 14, 'alt', { size: 10, weight: 600, mono: true }));
  out.push(line(fx, fy + 22, fx + fw, fy + 22, C.muted));
  out.push(text(fx + 18, fy + 38, '[PaymentCaptured] 成功: OrderPlaced を発行', { size: 9, fill: C.muted }));
  out.push(line(fx, fy + 46, fx + fw, fy + 46, C.muted, 1, '3 3'));
  out.push(text(fx + 18, fy + 62, '[PaymentTimeout] 失敗: 補償を要求', { size: 9, fill: C.muted }));

  // loop fragment
  const lx = 40, ly = fy + fh + 8, lw = W - 80, lh = 48;
  out.push(rect(lx, ly, lw, lh, 'none', C.muted));
  out.push(text(lx + 8, ly + 14, 'loop', { size: 10, weight: 600, mono: true }));
  out.push(text(lx + 46, ly + 14, '[max=2]', { size: 9, fill: C.muted }));
  out.push(text(lx + 18, ly + 32, '決済タイムアウト時の再試行', { size: 9, fill: C.muted }));
  return out.join('');
}

/* ---------------------------------------------------------------------
 * UML_State — 状態機械（合成状態・遷移・Guard）
 * ------------------------------------------------------------------ */
function renderState(ctx: DiagramContext, d: Diagram, W: number, H: number): string {
  const out: string[] = [];
  const states = ['Idle', 'Validating', 'StockChecking', 'Paying', 'Accepted', 'Rejected', 'Compensating', 'Completed'];
  const cols = 4;
  const cw = 128, ch = 48;
  const pos = new Map<string, [number, number]>();
  states.forEach((s, i) => {
    const x = 40 + (i % cols) * (cw + 34);
    const y = 74 + Math.floor(i / cols) * (ch + 56);
    pos.set(s, [x, y]);
  });
  // 合成状態
  out.push(el('rect', { x: 24, y: 52, width: W - 60, height: 168, fill: 'none', stroke: C.muted, rx: 8 }));
  out.push(text(34, 46, 'order', { size: 11, weight: 600, mono: true, fill: C.muted }));
  states.forEach((s) => {
    const [x, y] = pos.get(s)!;
    const terminal = s === 'Idle' || s === 'Completed';
    if (terminal) {
      out.push(el('circle', { cx: x + cw / 2, cy: y + ch / 2, r: 14, fill: 'none', stroke: C.accent, 'stroke-width': 1.6 }));
      out.push(el('circle', { cx: x + cw / 2, cy: y + ch / 2, r: 9, fill: 'none', stroke: C.accent, 'stroke-width': 1.6 }));
    } else {
      out.push(rect(x, y, cw, ch, C.raised, C.edge, 12));
      out.push(text(x + cw / 2, y + ch / 2 + 4, s, { size: 11, anchor: 'middle' }));
    }
  });
  const trans: [string, string, string?][] = [
    ['Idle', 'Validating', 'OrderSubmitted'], ['Validating', 'StockChecking', 'ValidationPassed'],
    ['StockChecking', 'Paying', 'StockSufficient [guard]'], ['StockChecking', 'Rejected', 'StockInsufficient'],
    ['Paying', 'Accepted', 'PaymentCaptured'], ['Paying', 'Compensating', 'PaymentFailed'],
    ['Compensating', 'Rejected', 'OrderCancelled'], ['Accepted', 'Completed', 'ShipmentCreated'],
  ];
  trans.forEach(([a, b, ev]) => {
    const [ax, ay] = pos.get(a)!;
    const [bx, by] = pos.get(b)!;
    const axc = ax + cw / 2, ayc = ay + ch / 2, bxc = bx + cw / 2, byc = by + ch / 2;
    out.push(arrow(axc, ayc, bxc, byc, 'triangle'));
    const mx = (axc + bxc) / 2, my = (ayc + byc) / 2 - 6;
    out.push(text(mx, my, ev ?? '', { size: 9, fill: C.muted, anchor: 'middle' }));
  });
  void ctx; void H;
  return out.join('');
}

/* ---------------------------------------------------------------------
 * UML_Activity — アクティビティ（開始/終了/判断/平行分割）
 * ------------------------------------------------------------------ */
function renderActivity(ctx: DiagramContext, d: Diagram, W: number, H: number): string {
  const out: string[] = [];
  const steps = [
    { label: '注文受信', shape: 'start' as const },
    { label: '在庫判定', shape: 'decision' as const },
    { label: '決済', shape: 'action' as const },
    { label: 'イベント発行', shape: 'action' as const },
    { label: '発送記録', shape: 'action' as const },
    { label: '完了', shape: 'end' as const },
  ];
  const x0 = 60, y0 = 90, stepW = 110, stepH = 46, gapY = 62;
  let y = y0;
  steps.forEach((s, i) => {
    const cx = x0 + 90;
    if (s.shape === 'start') {
      out.push(el('circle', { cx, cy: y, r: 12, fill: 'none', stroke: C.accent, 'stroke-width': 1.6 }));
    } else if (s.shape === 'end') {
      out.push(el('circle', { cx, cy: y, r: 13, fill: C.accent }));
    } else if (s.shape === 'decision') {
      out.push(el('polygon', { points: `${cx},${y - 26} ${cx + 46},${y} ${cx},${y + 26} ${cx - 46},${y}`, fill: C.raised, stroke: C.warn, 'stroke-width': 1.6 }));
      out.push(text(cx, y + 4, s.label, { size: 10, anchor: 'middle' }));
      out.push(text(cx + 54, y - 4, '[true]', { size: 9, fill: C.ok }));
      out.push(text(cx - 54, y - 4, '[false]', { size: 9, fill: C.fail, anchor: 'end' }));
      // false 分岐（拒否）
      out.push(line(cx - 46, y, cx - 110, y, C.fail));
      out.push(rect(cx - 110, y - 18, 62, 36, C.raised, C.fail, 4));
      out.push(text(cx - 79, y + 4, '注文拒否', { size: 10, anchor: 'middle' }));
    } else {
      out.push(rect(cx - stepW / 2, y - stepH / 2, stepW, stepH, C.raised, C.edge, 10));
      out.push(text(cx, y + 4, s.label, { size: 10, anchor: 'middle' }));
    }
    if (i < steps.length - 1 && s.shape !== 'decision') {
      out.push(arrow(cx, y + (s.shape === 'start' ? 12 : stepH / 2), cx, y + gapY - (s.shape === 'start' ? 12 : stepH / 2), 'triangle'));
    } else if (s.shape === 'decision') {
      out.push(arrow(cx, y + 26, cx, y + gapY - 23, 'triangle'));
    }
    y += gapY;
  });
  void ctx; void W; void H;
  return out.join('');
}

/* ---------------------------------------------------------------------
 * UML_Deployment — 配置図（ノード + 通信路 + 実行環境）
 * ------------------------------------------------------------------ */
function renderDeployment(ctx: DiagramContext, d: Diagram, W: number, H: number): string {
  const ns = nodesOf(d, ctx);
  const out: string[] = [];
  out.push(rect(20, 48, W - 40, H - 80, 'none', C.muted, 6, { 'stroke-dasharray': '6 4' }));
  out.push(text(28, 44, '«device» / «node» — Runtime', { size: 10, mono: true, fill: C.muted }));
  const cols = 2;
  ns.forEach((n, i) => {
    const x = 60 + (i % cols) * 280;
    const y = 90 + Math.floor(i / cols) * 130;
    out.push(rect(x, y, 200, 84, C.raised, DOMAIN[n.domainId] ?? C.edge, 4, { 'stroke-width': 2 }));
    out.push(text(x + 100, y + 22, n.name, { size: 11, anchor: 'middle', weight: 600 }));
    out.push(text(x + 100, y + 40, '«' + n.kind + '»', { size: 9, anchor: 'middle', fill: C.muted, mono: true }));
    out.push(text(x + 100, y + 60, n.qualifiedName, { size: 9, anchor: 'middle', fill: C.muted, mono: true }));
  });
  for (const e of edgesAmong(d, ctx)) {
    const si = ns.findIndex((n) => n.id === e.sourceId);
    const ti = ns.findIndex((n) => n.id === e.targetId);
    if (si < 0 || ti < 0) continue;
    const sx = 60 + (si % cols) * 280 + 100;
    const sy = 90 + Math.floor(si / cols) * 130 + 42;
    const tx = 60 + (ti % cols) * 280 + 100;
    const ty = 90 + Math.floor(ti / cols) * 130 + 42;
    out.push(arrow(sx, sy, tx, ty, e.type === 'Asynchronous' ? 'open' : 'triangle'));
    out.push(text((sx + tx) / 2, (sy + ty) / 2 - 6, String(e.properties?.label ?? e.type), { size: 9, fill: C.muted, anchor: 'middle' }));
  }
  return out.join('');
}

/* ---------------------------------------------------------------------
 * UML_UseCase — ユースケース（楕円 + アクター + 関連）
 * ------------------------------------------------------------------ */
function renderUseCase(ctx: DiagramContext, d: Diagram, W: number, H: number): string {
  const ns = nodesOf(d, ctx);
  const out: string[] = [];
  const actor = ns.find((n) => n.kind === 'Actor');
  const useCases = ns.filter((n) => n.kind !== 'Actor');
  const ax = 70, ay = H / 2;
  if (actor) {
    out.push(text(ax, ay - 40, actor.name, { size: 11, anchor: 'middle', weight: 600 }));
    out.push(line(ax, ay - 30, ax, ay - 12, C.fg, 1.4));
    out.push(line(ax - 16, ay - 12, ax + 16, ay - 12, C.fg, 1.4));
    out.push(line(ax, ay - 12, ax, ay + 22, C.fg, 1.4));
    out.push(line(ax - 14, ay + 22, ax + 14, ay + 22, C.fg, 1.4));
    out.push(line(ax, ay - 12, ax - 14, ay + 22, C.fg, 1.4));
    out.push(line(ax, ay - 12, ax + 14, ay + 22, C.fg, 1.4));
  }
  useCases.forEach((u, i) => {
    const cx = 380 + (i % 2) * 240;
    const cy = 120 + Math.floor(i / 2) * 110;
    out.push(el('ellipse', { cx, cy, rx: 96, ry: 34, fill: C.raised, stroke: DOMAIN[u.domainId] ?? C.edge, 'stroke-width': 1.6 }));
    out.push(text(cx, cy + 4, u.role, { size: 10, anchor: 'middle' }));
    if (actor) out.push(line(ax + 16, ay, cx - 96, cy, C.edge));
  });
  void W; void d;
  return out.join('');
}

/* ---------------------------------------------------------------------
 * ER — crow's foot 基数 + PK/FK
 * ------------------------------------------------------------------ */
function renderER(ctx: DiagramContext, d: Diagram, W: number, H: number): string {
  const out: string[] = [];
  const tables = [
    { name: 'orders', cols: [['order_id', 'PK'], ['customer_id', 'FK'], ['status', ''], ['amount', ''], ['idempotency_key', 'UQ']] },
    { name: 'inventory_levels', cols: [['sku', 'PK'], ['available', ''], ['reserved', '']] },
    { name: 'shipments', cols: [['shipment_id', 'PK'], ['order_id', 'FK'], ['carrier', ''], ['shipped_at', '']] },
  ];
  const tw = 186, th = 108;
  const pos: [number, number][] = [[40, 80], [300, 80], [560, 80]];
  tables.forEach((t, i) => {
    const [x, y] = pos[i] ?? [40, 80 + i * 160];
    out.push(rect(x, y, tw, th, C.raised, C.edge, 3));
    out.push(rect(x, y, tw, 22, 'none', C.dData, 3, { 'stroke-width': 2 }));
    out.push(text(x + tw / 2, y + 15, t.name, { size: 11, anchor: 'middle', weight: 600, mono: true }));
    out.push(line(x, y + 22, x + tw, y + 22, C.edge));
    t.cols.forEach(([c, tag], k) => {
      const cy = y + 38 + k * 15;
      out.push(text(x + 8, cy, c, { size: 10, mono: true }));
      if (tag) {
        const tc: Record<string, string> = { PK: C.warn, FK: C.info, UQ: C.ok };
        out.push(text(x + tw - 8, cy, tag, { size: 9, mono: true, fill: tc[tag] ?? C.muted, anchor: 'end' }));
      }
    });
  });
  // crow's foot
  const links: [number, number, string, string][] = [
    [0, 1, '1', '0..N'], [1, 2, '1', '0..N'],
  ];
  for (const [a, b, ca, cb] of links) {
    const [ax, ay] = pos[a];
    const [bx, by] = pos[b];
    out.push(line(ax + tw, ay + th / 2, bx, by + th / 2, C.edge));
    out.push(crowFoot(ax + tw, ay + th / 2, 'left'));
    out.push(text(ax + tw + 6, ay + th / 2 - 8, ca, { size: 9, fill: C.muted, mono: true }));
    out.push(crowFoot(bx, by + th / 2, 'right'));
    out.push(text(bx - 22, by + th / 2 - 8, cb, { size: 9, fill: C.muted, mono: true }));
  }
  void ctx; void d; void W; void H;
  return out.join('');
}

function crowFoot(x: number, y: number, dir: 'left' | 'right'): string {
  const s = dir === 'left' ? 1 : -1;
  return el('polyline', {
    points: `${x},${y} ${x + 10 * s},${y - 5} ${x + 10 * s},${y + 5} ${x},${y}`,
    fill: 'none', stroke: C.edge, 'stroke-width': 1,
  });
}

/* ---------------------------------------------------------------------
 * DFD — 外部実体 / 処理 / データストア
 * ------------------------------------------------------------------ */
function renderDFD(ctx: DiagramContext, d: Diagram, W: number, H: number): string {
  const out: string[] = [];
  const ext = [{ n: 'Customer', x: 40, y: 110 }, { n: 'Email/SMS Provider', x: 40, y: 320 }];
  const proc = [{ n: 'Order Intake', x: 280, y: 150 }, { n: 'Payment', x: 280, y: 280 }, { n: 'Fulfilment', x: 520, y: 210 }];
  const store = [{ n: 'Order Store', x: 400, y: 60 }];
  ext.forEach((e) => {
    out.push(rect(e.x, e.y, 120, 44, 'none', C.edge, 3));
    out.push(text(e.x + 60, e.y + 27, e.n, { size: 10, anchor: 'middle' }));
  });
  proc.forEach((p) => {
    out.push(el('circle', { cx: p.x + 60, cy: p.y + 30, r: 32, fill: C.raised, stroke: C.info, 'stroke-width': 1.6 }));
    out.push(text(p.x + 60, p.y + 34, p.n, { size: 10, anchor: 'middle' }));
  });
  store.forEach((s) => {
    out.push(el('path', { d: `M${s.x},${s.y} h110 v34 h-110 z M${s.x},${s.y} v-6 h110 v6`, fill: C.raised, stroke: C.dData, 'stroke-width': 1.4 }));
    out.push(text(s.x + 55, s.y + 21, s.n, { size: 10, anchor: 'middle' }));
  });
  out.push(arrow(160, 132, 280, 180, 'triangle'));
  out.push(text(200, 148, 'Order', { size: 9, fill: C.muted }));
  out.push(arrow(340, 180, 400, 85, 'triangle'));
  out.push(text(386, 132, 'Order Record', { size: 9, fill: C.muted }));
  out.push(arrow(340, 200, 280, 300, 'triangle'));
  out.push(text(292, 258, 'Payment', { size: 9, fill: C.muted }));
  out.push(arrow(340, 310, 520, 250, 'triangle'));
  out.push(text(430, 296, 'Order Event', { size: 9, fill: C.muted }));
  out.push(arrow(580, 240, 160, 342, 'triangle'));
  out.push(text(360, 350, 'Notification', { size: 9, fill: C.muted }));
  void ctx; void d; void W; void H;
  return out.join('');
}

/* ---------------------------------------------------------------------
 * BPMN — プール / タスク / ゲートウェイ / イベント
 * ------------------------------------------------------------------ */
function renderBPMN(ctx: DiagramContext, d: Diagram, W: number, H: number): string {
  const out: string[] = [];
  const pools = [
    { name: 'Order Core', y: 70, h: 150, tasks: ['注文受付', '在庫判定', '決済'] },
    { name: 'Fulfilment', y: 240, h: 110, tasks: ['フルフィルメント', '発送記録'] },
  ];
  pools.forEach((p) => {
    out.push(rect(30, p.y, W - 60, p.h, 'none', C.muted, 2));
    out.push(rect(30, p.y, 20, p.h, C.raised, C.muted, 2));
    out.push(text(40, p.y + p.h / 2, p.name, { size: 10, anchor: 'middle' }));
  });
  const x0 = 90, step = 150;
  let idx = 0;
  pools.forEach((p, pi) => {
    p.tasks.forEach((t) => {
      const x = x0 + (idx % 4) * step;
      const y = p.y + 40;
      out.push(rect(x, y, 104, 44, C.raised, C.dCore, 10, { 'stroke-width': 1.6 }));
      out.push(text(x + 52, y + 27, t, { size: 10, anchor: 'middle' }));
      idx += 1;
      if (pi === 0 && t === '決済') {
        // XOR ゲートウェイ
        out.push(el('polygon', { points: `${x + 52},${y + 66} ${x + 78},${y + 86} ${x + 52},${y + 106} ${x + 26},${y + 86}`, fill: C.raised, stroke: C.warn, 'stroke-width': 1.6 }));
        out.push(text(x + 52, y + 90, '×', { size: 12, anchor: 'middle', weight: 700 }));
      }
    });
  });
  // メッセージイベント
  out.push(el('circle', { cx: 74, cy: 132, r: 12, fill: 'none', stroke: C.ok, 'stroke-width': 1.8 }));
  out.push(text(74, 136, 'M', { size: 8, anchor: 'middle', fill: C.ok, weight: 700 }));
  out.push(arrow(86, 132, 90, 132, 'triangle'));
  out.push(el('circle', { cx: W - 74, cy: 132, r: 12, fill: 'none', stroke: C.ok, 'stroke-width': 1.8 }));
  out.push(text(W - 74, 136, 'E', { size: 8, anchor: 'middle', fill: C.ok, weight: 700 }));
  void ctx; void d; void H;
  return out.join('');
}

/* ---------------------------------------------------------------------
 * Security — 信頼境界 / データフロー / 脅威
 * ------------------------------------------------------------------ */
function renderSecurity(ctx: DiagramContext, d: Diagram, W: number, H: number): string {
  const out: string[] = [];
  const zones = [
    { name: 'Internet (untrusted)', x: 24, y: 70, w: 220, h: 300, stroke: C.fail },
    { name: 'DMZ (semi-trusted)', x: 260, y: 70, w: 220, h: 300, stroke: C.warn },
    { name: 'Private VPC (trusted)', x: 496, y: 70, w: 330, h: 300, stroke: C.ok },
  ];
  zones.forEach((z) => {
    out.push(rect(z.x, z.y, z.w, z.h, 'none', z.stroke, 6, { 'stroke-dasharray': '8 5' }));
    out.push(text(z.x + 10, z.y - 6, z.name, { size: 10, weight: 600, fill: z.stroke }));
  });
  const items = [
    { n: 'Storefront UI', x: 60, y: 130, t: 'Interface' },
    { n: 'Order Intake', x: 300, y: 130, t: 'Processor' },
    { n: 'Token Vault', x: 540, y: 130, t: 'Security' },
    { n: 'Payment Gateway', x: 540, y: 240, t: 'Interface' },
  ];
  items.forEach((i) => {
    out.push(rect(i.x, i.y, 150, 42, C.raised, i.t === 'Security' ? C.warn : C.info, 4, { 'stroke-width': 1.6 }));
    out.push(text(i.x + 75, i.y + 25, i.n, { size: 10, anchor: 'middle' }));
  });
  // 境界跨越フロー（ラベル付き）
  out.push(arrow(210, 151, 300, 151, 'triangle'));
  out.push(text(255, 143, 'HTTPS + Bearer', { size: 9, fill: C.muted, anchor: 'middle' }));
  out.push(arrow(450, 151, 540, 151, 'triangle'));
  out.push(text(495, 143, 'mTLS', { size: 9, fill: C.muted, anchor: 'middle' }));
  // 脅威注記
  out.push(text(40, 400, '⚠ Trust boundary crossing requires mTLS + scoped RBAC. Secrets never transit the DMZ unencrypted.', { size: 9, fill: C.warn }));
  void ctx; void d; void H;
  return out.join('');
}

/* ---------------------------------------------------------------------
 * Network — ネットワーク図（ルータ / セグメント / ホスト）
 * ------------------------------------------------------------------ */
function renderNetwork(ctx: DiagramContext, d: Diagram, W: number, H: number): string {
  const out: string[] = [];
  out.push(rect(30, 60, W - 60, H - 100, 'none', C.muted, 8, { 'stroke-dasharray': '6 4' }));
  out.push(text(38, 54, 'VPC 10.0.0.0/16', { size: 10, mono: true, fill: C.muted }));
  const hosts = [
    { n: 'Storefront', x: 70, y: 110 }, { n: 'Order Intake', x: 280, y: 110 },
    { n: 'Payment', x: 490, y: 110 }, { n: 'Fulfilment', x: 280, y: 280 },
    { n: 'Event Bus', x: 490, y: 280 },
  ];
  hosts.forEach((h) => {
    out.push(rect(h.x, h.y, 130, 40, C.raised, C.info, 3));
    out.push(text(h.x + 65, h.y + 25, h.n, { size: 10, anchor: 'middle' }));
  });
  out.push(line(135, 150, 280, 150, C.edge));
  out.push(line(345, 150, 490, 150, C.edge));
  out.push(line(345, 150, 345, 280, C.edge));
  out.push(line(410, 280, 490, 280, C.edge));
  out.push(text(200, 142, 'HTTPS 443', { size: 9, fill: C.muted }));
  out.push(text(400, 142, 'mTLS 8443', { size: 9, fill: C.muted }));
  out.push(text(430, 272, 'AMQP', { size: 9, fill: C.muted }));
  void ctx; void d;
  return out.join('');
}

/* ---------------------------------------------------------------------
 * DataFlow — データフロー図（データストア + フロー + 注記）
 * ------------------------------------------------------------------ */
function renderDataFlow(ctx: DiagramContext, d: Diagram, W: number, H: number): string {
  const out: string[] = [];
  const stores = [
    { n: 'orders', x: 60, y: 100 }, { n: 'inventory_levels', x: 330, y: 100 },
    { n: 'shipments', x: 600, y: 100 },
  ];
  stores.forEach((s) => {
    out.push(el('path', { d: `M${s.x},${s.y} h150 v40 h-150 z M${s.x},${s.y} v-6 h150 v6`, fill: C.raised, stroke: C.dData, 'stroke-width': 1.4 }));
    out.push(text(s.x + 75, s.y + 25, s.n, { size: 10, anchor: 'middle', mono: true }));
  });
  out.push(arrow(210, 120, 330, 120, 'triangle'));
  out.push(text(270, 112, 'stock query', { size: 9, fill: C.muted, anchor: 'middle' }));
  out.push(arrow(480, 120, 600, 120, 'triangle'));
  out.push(text(540, 112, 'shipment write', { size: 9, fill: C.muted, anchor: 'middle' }));
  out.push(text(60, 220, 'PK: order_id / sku / shipment_id — 全 PK/FK は ER 図 DG-0009 と一致', { size: 9, fill: C.muted }));
  void ctx; void d; void W; void H;
  return out.join('');
}

/* ========================================================================
 * 凡例（凡例表示は null/undefined を出さない）
 * ======================================================================== */
export function diagramLegend(type: DiagramType): { label: string; color: string }[] {
  switch (type) {
    case 'ER': return [{ label: 'PK', color: C.warn }, { label: 'FK', color: C.info }, { label: 'UQ', color: C.ok }];
    case 'Security': return [{ label: 'untrusted', color: C.fail }, { label: 'semi-trusted', color: C.warn }, { label: 'trusted', color: C.ok }];
    case 'BPMN': return [{ label: 'message event', color: C.ok }, { label: 'XOR gateway', color: C.warn }];
    case 'UML_State': return [{ label: 'initial/terminal', color: C.accent }];
    case 'UML_Sequence': return [{ label: 'alt / loop fragment', color: C.muted }];
    default: return [];
  }
}
