/**
 * 2D — 全要素無限キャンバス + 独立專業図レビュー。
 *
 * v10 `2D.canvas` 要求:
 *  Pan/Zoom, Minimap, Search, Layer, Filter, Focus, Group, Collapse,
 *  MultiSelect, Undo/Redo, Node/Edge/Port 個別選択, 関係と要件追跡
 *
 * 実装: SVG（world space）+ viewBox 変換。DOM なので個別の当たり判定と
 *       テキスト表示が正確で、Accessibility（キーボード選択）も満たしやすい。
 */

import { MODEL } from '../../model/factory';
import { h, clear, store, DOMAIN_COLOR, KIND_LABEL, type AppState } from '../state';

interface NodePos { x: number; y: number; }
interface Viewport { x: number; y: number; k: number; }

export function mountCanvas2D(root: HTMLElement, opts: {
  onOpenDiagram: (id: string) => void;
}): () => void {
  clear(root);

  const positions = new Map<string, NodePos>();
  const collapsed = new Set<string>();
  const selected = new Set<string>();
  const selectedEdge = new Set<string>();
  const selectedPort = new Set<string>();
  const undoStack: (Map<string, NodePos>)[] = [];
  const redoStack: (Map<string, NodePos>)[] = [];
  let vp: Viewport = { x: 0, y: 0, k: 1 };
  let filterDomain = 'all';
  let searchText = '';
  let focusMode = false;

  /* ---------- 初期レイアウト（ドメイン列 × 垂直） ---------- */
  {
    const byDomain = new Map<string, string[]>();
    for (const n of MODEL.nodes) {
      if (!byDomain.has(n.domainId)) byDomain.set(n.domainId, []);
      byDomain.get(n.domainId)!.push(n.id);
    }
    const domains = Array.from(byDomain.keys());
    domains.forEach((d, di) => {
      byDomain.get(d)!.forEach((id, i) => {
        positions.set(id, { x: 60 + di * 250, y: 70 + i * 96 });
      });
    });
  }

  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('role', 'application');
  svg.setAttribute('aria-label', '2D 無限キャンバス — 全設計要素');
  svg.style.touchAction = 'none';
  root.append(svg);

  const gWorld = document.createElementNS('http://www.w3.org/2000/svg', 'g');
  svg.append(gWorld);

  /* ---------- 流程アニメーション層（2D は 1D の上に築く） ---------- */
  // 2D の認知負荷を下げるため、業務フローを**手順どおりに再生**する。
  // 利用者が自分でグラフ上の経路を探す必要をなくす。
  const gFlow = document.createElementNS('http://www.w3.org/2000/svg', 'g');
  gFlow.setAttribute('data-layer', 'flow');
  svg.append(gFlow);

  const flowSteps = buildFlowSteps();
  const flowState = { step: -1, playing: false, raf: 0, timer: 0, t: 0 };
  const flowPanel = h('div', {
    class: 'flow-panel',
    style: 'position:absolute;left:12px;bottom:12px;max-width:340px;background:rgba(18,29,46,.94);border:1px solid #40536A;border-radius:10px;padding:10px 12px;z-index:6',
  });
  const flowTitle = h('div', { class: 'small muted', text: '業務フロー（1D から継承）' });
  const flowBody = h('div', { class: 'small', style: 'margin:4px 0 8px' });
  const flowBar = h('div', { class: 'row' });
  flowPanel.append(flowTitle, flowBody, flowBar);

  /** 業務フローの手順（WF-0001）— 2D は 1D の要件/Prompt からこの経路を受け継ぐ */
  interface FlowStep {
    seq: number; nodeId: string; nodeName: string; action: string;
    edgeId: string | null; label: string; desc: string;
  }
  function buildFlowSteps(): FlowStep[] {
    const wf = MODEL.workflows[0];
    const steps: FlowStep[] = [];
    let prevNode: string | null = null;
    for (const s of wf.steps) {
      const node = MODEL.nodes.find((n) => n.id === s.nodeId);
      const edge = prevNode
        ? MODEL.edges.find((e) => e.sourceId === prevNode && e.targetId === s.nodeId)
        : null;
      steps.push({
        seq: s.seq,
        nodeId: s.nodeId,
        nodeName: node?.name ?? s.nodeId,
        action: s.action,
        edgeId: edge?.id ?? null,
        label: edge ? String(edge.properties?.label ?? edge.type) : '開始',
        desc: node?.role ?? '',
      });
      prevNode = s.nodeId;
    }
    return steps;
  }

  /* ---------- ツールバー ---------- */
  const toolbar = h('div', { class: 'stage-toolbar' });
  const minimap = h('div', {
    style: 'position:absolute;right:12px;bottom:12px;width:190px;height:130px;background:rgba(18,29,46,.92);border:1px solid #40536A;border-radius:10px;overflow:hidden;z-index:5',
  });
  const searchInput = h('input', {
    class: 'global-search', style: 'width:200px', placeholder: '検索（ID / 名称 / 役割）',
    'aria-label': 'キャンバス検索',
  }) as HTMLInputElement;

  const domainSelect = h('select', { 'aria-label': 'ドメインフィルタ' }) as HTMLSelectElement;
  domainSelect.append(h('option', { value: 'all', text: 'すべてのドメイン' }));
  for (const d of Object.keys(DOMAIN_COLOR)) domainSelect.append(h('option', { value: d, text: d }));

  toolbar.append(
    h('button', { class: 'tool', text: '⟲ Undo', onclick: () => doUndo() }),
    h('button', { class: 'tool', text: '⟳ Redo', onclick: () => doRedo() }),
    h('div', { class: 'tool-sep' }),
    searchInput,
    domainSelect,
    h('button', { class: 'tool', text: 'Focus 選択周辺', onclick: () => { focusMode = !focusMode; draw(); } }),
    h('button', { class: 'tool', text: 'リセット', onclick: () => { vp = { x: 0, y: 0, k: 1 }; draw(); } }),
    h('button', { class: 'tool', text: 'すべて折りたたむ', onclick: () => { for (const c of MODEL.containers) if (c.kind === 'Building') collapsed.add(c.id); draw(); } }),
    h('button', { class: 'tool', text: 'すべて展開', onclick: () => { collapsed.clear(); draw(); } }),
    h('div', { class: 'tool-sep' }),
    h('button', { class: 'tool', text: '▶ フロー演示', title: '業務フローを手順どおりに再生（認知負荷を下げる）', onclick: () => flowToggle() }),
    h('button', { class: 'tool', text: '⭯ フロー初期化', onclick: () => flowReset() }),
    h('div', { class: 'tool-sep' }),
    h('span', { class: 'tool-label', text: 'Shift+クリックで複数選択 / ドラッグで移動 / ホイールで拡大縮小' }),
  );

  const wrap = h('div', { style: 'position:absolute;inset:0;display:flex;flex-direction:column' });
  wrap.append(toolbar);
  const canvasHost = h('div', { class: 'stage-canvas' });
  canvasHost.append(svg, minimap, flowPanel);
  wrap.append(canvasHost);
  root.append(wrap);

  /* ---------- インタラクション ---------- */
  let dragging: { kind: 'pan' | 'node'; id?: string; startX: number; startY: number; origin: NodePos | Viewport; moved: boolean } | null = null;

  svg.addEventListener('pointerdown', (e) => {
    const target = e.target as Element;
    const nodeG = target.closest('[data-node]') as HTMLElement | null;
    const edgeG = target.closest('[data-edge]') as HTMLElement | null;
    const portG = target.closest('[data-port]') as HTMLElement | null;
    const r = svg.getBoundingClientRect();

    if (portG) {
      const id = portG.dataset.port!;
      selectedPort.clear(); selectedPort.add(id);
      selected.clear(); selectedEdge.clear();
      store.select({ kind: 'port', id });
      draw();
      return;
    }
    if (nodeG) {
      const id = nodeG.dataset.node!;
      if (e.shiftKey) {
        if (selected.has(id)) selected.delete(id); else selected.add(id);
      } else if (!selected.has(id)) {
        selected.clear(); selected.add(id);
      }
      selectedEdge.clear(); selectedPort.clear();
      store.select({ kind: 'node', id });
      const p = positions.get(id)!;
      dragging = { kind: 'node', id, startX: e.clientX, startY: e.clientY, origin: { ...p }, moved: false };
      try { (e.target as Element).setPointerCapture(e.pointerId); } catch { /* best-effort */ }
      draw();
      return;
    }
    if (edgeG) {
      const id = edgeG.dataset.edge!;
      selectedEdge.clear(); selectedEdge.add(id);
      selected.clear(); selectedPort.clear();
      store.select({ kind: 'edge', id });
      draw();
      return;
    }
    dragging = { kind: 'pan', startX: e.clientX, startY: e.clientY, origin: { ...vp }, moved: false };
    try { svg.setPointerCapture(e.pointerId); } catch { /* best-effort */ }
  });

  svg.addEventListener('pointermove', (e) => {
    if (!dragging) return;
    const dx = (e.clientX - dragging.startX) / vp.k;
    const dy = (e.clientY - dragging.startY) / vp.k;
    if (Math.abs(e.clientX - dragging.startX) + Math.abs(e.clientY - dragging.startY) > 3) dragging.moved = true;
    if (dragging.kind === 'pan') {
      vp = { ...vp, x: dragging.origin.x + dx, y: dragging.origin.y + dy };
    } else if (dragging.kind === 'node' && dragging.id) {
      positions.set(dragging.id, { x: dragging.origin.x + dx, y: dragging.origin.y + dy });
    }
    draw();
  });

  svg.addEventListener('pointerup', () => {
    if (dragging?.kind === 'node' && dragging.moved && dragging.id) {
      undoStack.push(new Map(positions));
      redoStack.length = 0;
    }
    dragging = null;
  });

  svg.addEventListener('wheel', (e) => {
    e.preventDefault();
    const factor = e.deltaY < 0 ? 1.12 : 1 / 1.12;
    const r = svg.getBoundingClientRect();
    const mx = e.clientX - r.left, my = e.clientY - r.top;
    const nk = Math.max(0.25, Math.min(3, vp.k * factor));
    vp = {
      k: nk,
      x: mx - ((mx - vp.x) / vp.k) * nk,
      y: my - ((my - vp.y) / vp.k) * nk,
    };
    draw();
  }, { passive: false });

  searchInput.addEventListener('input', () => { searchText = searchInput.value.trim().toLowerCase(); draw(); });
  domainSelect.addEventListener('change', () => { filterDomain = domainSelect.value; draw(); });

  function doUndo() {
    const prev = undoStack.pop();
    if (!prev) return;
    redoStack.push(new Map(positions));
    positions.clear();
    for (const [k, v] of prev) positions.set(k, v);
    draw();
  }
  function doRedo() {
    const next = redoStack.pop();
    if (!next) return;
    undoStack.push(new Map(positions));
    positions.clear();
    for (const [k, v] of next) positions.set(k, v);
    draw();
  }

  /* ---------- 描画 ---------- */
  const NS = 'http://www.w3.org/2000/svg';
  function svgEl(tag: string, attrs: Record<string, string | number> = {}, text?: string): SVGElement {
    const e = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, String(v));
    if (text !== undefined) e.textContent = text;
    return e;
  }

  function isHidden(nodeId: string): boolean {
    // 折りたたみ: Building 配下の Floor が隠れる
    const n = MODEL.nodes.find((x) => x.id === nodeId);
    if (!n) return false;
    for (const c of MODEL.containers) {
      if (c.kind !== 'Building') continue;
      const floors = MODEL.containers.filter((f) => f.parentId === c.id);
      for (const f of floors) {
        if (collapsed.has(c.id) && f.nodeIds.includes(nodeId)) return true;
      }
    }
    return false;
  }

  function matchesSearch(n: { id: string; name: string; role: string; qualifiedName: string }): boolean {
    if (!searchText) return true;
    return (n.id + ' ' + n.name + ' ' + n.role + ' ' + n.qualifiedName).toLowerCase().includes(searchText);
  }

  function draw(): void {
    while (gWorld.firstChild) gWorld.removeChild(gWorld.firstChild);
    gWorld.setAttribute('transform', `translate(${vp.x},${vp.y}) scale(${vp.k})`);

    const visible = MODEL.nodes.filter((n) => {
      if (filterDomain !== 'all' && n.domainId !== filterDomain) return false;
      if (isHidden(n.id)) return false;
      return true;
    });
    const visibleIds = new Set(visible.map((n) => n.id));

    // Focus: 選択周辺のみ強調（他は減光）
    const focusSet = new Set<string>();
    if (focusMode && selected.size) {
      for (const id of selected) {
        focusSet.add(id);
        for (const e of MODEL.edges) {
          if (e.sourceId === id) focusSet.add(e.targetId);
          if (e.targetId === id) focusSet.add(e.sourceId);
        }
      }
    }

    // 背景コンテナ
    for (const c of MODEL.containers) {
      if (c.kind !== 'Building' && c.kind !== 'Floor') continue;
      const kids = MODEL.nodes.filter((n) => n.parentId === c.id && visibleIds.has(n.id));
      if (!kids.length) continue;
      const xs = kids.map((n) => positions.get(n.id)!.x);
      const ys = kids.map((n) => positions.get(n.id)!.y);
      const x = Math.min(...xs) - 34, y = Math.min(...ys) - 30;
      const w = Math.max(...xs) - Math.min(...xs) + 190, hh = Math.max(...ys) - Math.min(...ys) + 86;
      const g = svgEl('g', { opacity: 0.55 });
      g.append(svgEl('rect', {
        x, y, width: w, height: hh, rx: 10, fill: 'none',
        stroke: DOMAIN_COLOR[c.kind === 'Building' ? 'Core' : 'Infrastructure'] ?? '#40536A',
        'stroke-width': 1, 'stroke-dasharray': '6 4',
      }));
      g.append(svgEl('text', {
        x: x + 10, y: y - 6, fill: '#AAB9CB', 'font-size': 11, 'font-family': 'ui-monospace, monospace',
      }, `«${c.kind}» ${c.name}`));
      gWorld.append(g);
    }

    // エッジ
    for (const e of MODEL.edges) {
      if (!visibleIds.has(e.sourceId) || !visibleIds.has(e.targetId)) continue;
      const s = positions.get(e.sourceId)!;
      const t = positions.get(e.targetId)!;
      const x1 = s.x + 78, y1 = s.y + 24, x2 = t.x + 78, y2 = t.y + 24;
      const mx = (x1 + x2) / 2, my = (y1 + y2) / 2 - 28;
      const isSel = selectedEdge.has(e.id);
      const dim = focusMode && focusSet.size > 0 && !focusSet.has(e.sourceId) && !focusSet.has(e.targetId);
      const g = svgEl('g', {
        'data-edge': e.id, opacity: dim ? 0.16 : 1,
        style: 'cursor:pointer',
      });
      const path = svgEl('path', {
        d: `M${x1},${y1} Q${mx},${my} ${x2},${y2}`,
        fill: 'none',
        stroke: isSel ? '#5AC7C3' : '#40536A',
        'stroke-width': isSel ? 2.4 : 1.3,
        'marker-end': 'url(#arrow)',
        'stroke-dasharray': e.type === 'Asynchronous' ? '5 4' : '',
      });
      g.append(path);
      if (e.properties?.label) {
        g.append(svgEl('text', {
          x: mx, y: my - 4, fill: '#AAB9CB', 'font-size': 9.5, 'text-anchor': 'middle',
          'font-family': 'ui-monospace, monospace',
        }, String(e.properties.label)));
      }
      if (e.guardId) {
        g.append(svgEl('text', {
          x: mx + 6, y: my + 10, fill: '#F0BA63', 'font-size': 8.5,
          'font-family': 'ui-monospace, monospace',
        }, `[${e.guardId}]`));
      }
      gWorld.append(g);
    }

    // ノード
    const inherited = inheritedIds();
    for (const n of visible) {
      const p = positions.get(n.id)!;
      const isSel = selected.has(n.id);
      const isInherited = inherited.has(n.id);
      const dim = focusMode && focusSet.size > 0 && !focusSet.has(n.id);
      const g = svgEl('g', {
        'data-node': n.id, opacity: dim ? 0.18 : 1,
        style: 'cursor:pointer', tabindex: '0', role: 'button',
        'aria-label': `${n.name} (${n.id})`,
      });
      const color = DOMAIN_COLOR[n.domainId] ?? '#81909F';
      // 宝石形状の簡易表現（機能ロールごとに異なる輪郭）
      const shape = nodeShape(n.kind);
      g.append(svgEl('path', { d: shape(0, 0), fill: '#121D2E', stroke: color, 'stroke-width': isSel ? 3 : 1.8, transform: `translate(${p.x + 16},${p.y + 24})` }));
      g.append(svgEl('rect', { x: p.x + 32, y: p.y + 4, width: 138, height: 40, rx: 7, fill: '#1C2A3D', stroke: isSel ? '#5AC7C3' : (isInherited ? '#F0BA63' : '#40536A'), 'stroke-width': isSel || isInherited ? 2 : 1 }));
      // 1D からの継承対象は目印で区別する
      if (isInherited) {
        g.append(svgEl('rect', { x: p.x + 26, y: p.y - 2, width: 150, height: 52, rx: 10, fill: 'none', stroke: '#F0BA63', 'stroke-width': 1.4, 'stroke-dasharray': '4 3' }));
      }
      g.append(svgEl('text', { x: p.x + 40, y: p.y + 20, fill: '#E8EFF7', 'font-size': 11.5, 'font-weight': 600 }, n.name));
      g.append(svgEl('text', { x: p.x + 40, y: p.y + 34, fill: '#AAB9CB', 'font-size': 9, 'font-family': 'ui-monospace, monospace' }, `${n.id} · ${KIND_LABEL[n.kind] ?? n.kind}`));
      // ポート
      const ports = MODEL.ports.filter((pp) => pp.nodeId === n.id);
      const showPorts = store.state.canvasOpts.showPorts || selected.has(n.id);
      if (showPorts) {
        ports.forEach((pp, i) => {
          const px = pp.direction === 'In' ? p.x + 30 : p.x + 172;
          const py = p.y + 8 + i * 9;
          const sel = selectedPort.has(pp.id);
          g.append(svgEl('rect', {
            'data-port': pp.id, x: px - 4, y: py, width: 8, height: 6, rx: 1,
            fill: sel ? '#5AC7C3' : '#0B1220', stroke: sel ? '#5AC7C3' : color, 'stroke-width': 1,
            style: 'cursor:pointer',
          }));
        });
      }
      // 検索一致の強調
      if (searchText && matchesSearch(n)) {
        g.append(svgEl('rect', {
          x: p.x + 28, y: p.y, width: 146, height: 48, rx: 9, fill: 'none',
          stroke: '#F0BA63', 'stroke-width': 2,
        }));
      }
      gWorld.append(g);
    }

    // 矢印定義
    const defs = svgEl('defs');
    const marker = svgEl('marker', {
      id: 'arrow', viewBox: '0 0 10 10', refX: 9, refY: 5,
      markerWidth: 6, markerHeight: 6, orient: 'auto-start-reverse',
    });
    marker.append(svgEl('path', { d: 'M0,0 L10,5 L0,10 z', fill: '#40536A' }));
    defs.append(marker);
    gWorld.append(defs);

    drawMinimap();
    drawFlow();
    updateStatus();
  }

  function nodeShape(kind: string): (x: number, y: number) => string {
    // 機能ロールごとの輪郭（3D の宝石形状と対応する 2D 版）
    switch (kind) {
      case 'Actor': return () => 'M0,-16 L14,0 L0,16 L-14,0 Z';
      case 'Input': return () => 'M0,-16 C9,-6 9,6 0,16 C-9,6 -9,-6 0,-16 Z';
      case 'Decision': return () => 'M0,-17 L13,0 L0,17 L-13,0 Z';
      case 'Storage': return () => 'M-13,-14 h26 v8 h-26 z M-13,-6 h26 v8 h-26 z M-13,2 h26 v8 h-26 z';
      case 'Message': return () => 'M-14,0 Q0,-16 14,0 Q0,16 -14,0 Z';
      case 'Interface': return () => 'M0,-16 L14,13 L-14,13 Z';
      case 'Security': return () => 'M0,-16 L15,-8 V3 C15,11 8,16 0,18 C-8,16 -15,11 -15,3 V-8 Z';
      case 'Agent': return () => 'M0,-16 L15,-5 L9,14 L-9,14 L-15,-5 Z';
      case 'Composition': return () => 'M0,-18 L6,-8 L17,-8 L9,-1 L13,10 L0,4 L-13,10 L-9,-1 L-17,-8 L-6,-8 Z';
      case 'Output': return () => 'M-14,-13 L14,-13 L9,14 L-9,14 Z';
      default: return () => 'M0,-15 L15,0 L0,15 L-15,0 Z';
    }
  }

  /* ---------- 流程アニメーション（認知負荷低減） ---------- */
  let flowParticle: SVGElement | null = null;
  let flowPathEl: SVGElement | null = null;

  function flowReset(): void {
    flowState.step = -1;
    flowState.playing = false;
    if (flowState.timer) { clearInterval(flowState.timer); flowState.timer = 0; }
    cancelAnimationFrame(flowState.raf);
    renderFlowPanel();
    drawFlow();
  }

  function flowToggle(): void {
    if (flowState.playing) {
      flowState.playing = false;
      if (flowState.timer) { clearInterval(flowState.timer); flowState.timer = 0; }
      cancelAnimationFrame(flowState.raf);
      renderFlowPanel();
      return;
    }
    flowState.playing = true;
    if (flowState.step < 0) flowState.step = 0;
    flowState.timer = window.setInterval(() => {
      flowState.step += 1;
      if (flowState.step >= flowSteps.length) {
        flowState.step = flowSteps.length - 1;
        flowState.playing = false;
        if (flowState.timer) { clearInterval(flowState.timer); flowState.timer = 0; }
      }
      renderFlowPanel();
      drawFlow();
    }, 1400);
    renderFlowPanel();
    drawFlow();
  }

  function renderFlowPanel(): void {
    // 現在のステップ番号を DOM に露出する（E2E が「進んでいるか」を観測できるようにする）。
    flowPanel.setAttribute('data-step', String(flowState.step));
    flowPanel.setAttribute('data-step-total', String(flowSteps.length));
    clear(flowBar);
    flowBar.append(
      h('button', { class: 'tool', text: flowState.playing ? '⏸ 一時停止' : '▶ 再生', onclick: () => flowToggle() }),
      h('button', { class: 'tool', text: '⭯', title: '先頭へ', onclick: () => { flowState.step = -1; renderFlowPanel(); drawFlow(); } }),
      h('button', { class: 'tool', text: '⏩', title: '次へ', onclick: () => { flowState.step = Math.min(flowSteps.length - 1, flowState.step + 1); renderFlowPanel(); drawFlow(); } }),
      h('span', { class: 'caption muted', text: `${Math.max(0, flowState.step + 1)} / ${flowSteps.length}` }),
    );
    clear(flowBody);
    if (flowState.step < 0) {
      flowBody.append(h('div', { class: 'muted', text: '▶ 再生で業務フローの経路を順に示します。' }));
      return;
    }
    const s = flowSteps[flowState.step];
    flowBody.append(
      h('div', { style: 'font-weight:600', text: `${s.seq}. ${s.nodeName}` }),
      h('div', { class: 'muted', text: s.action }),
      h('div', { class: 'muted', style: 'font-size:11px', text: s.desc }),
    );
    // append(null) は文字列 "null" を描画するため、null は渡さない
    if (s.edgeId) {
      flowBody.append(h('div', { class: 'caption', style: 'color:#5AC7C3', text: `↳ ${s.label} (${s.edgeId})` }));
    }
  }

  /** 現在ステップの強調 + 辺上の流動粒子 */
  function drawFlow(): void {
    while (gFlow.firstChild) gFlow.removeChild(gFlow.firstChild);
    flowParticle = null;
    flowPathEl = null;
    if (flowState.step < 0 || !flowSteps.length) return;
    const step = flowSteps[flowState.step];
    const ns = 'http://www.w3.org/2000/svg';

    // 現在ノードのパルス環
    const p = positions.get(step.nodeId);
    if (p) {
      const ring = document.createElementNS(ns, 'circle');
      ring.setAttribute('cx', String(p.x + 78));
      ring.setAttribute('cy', String(p.y + 24));
      ring.setAttribute('r', '26');
      ring.setAttribute('fill', 'none');
      ring.setAttribute('stroke', '#5AC7C3');
      ring.setAttribute('stroke-width', '2.5');
      gFlow.append(ring);
      const ring2 = document.createElementNS(ns, 'circle');
      ring2.setAttribute('cx', String(p.x + 78));
      ring2.setAttribute('cy', String(p.y + 24));
      ring2.setAttribute('r', '26');
      ring2.setAttribute('fill', 'none');
      ring2.setAttribute('stroke', '#5AC7C3');
      ring2.setAttribute('stroke-width', '1');
      gFlow.append(ring2);
      animatePulse(ring, ring2);
    }

    // 直前のノード → 現在ノードの辺を強調し、粒子を流す
    if (step.edgeId) {
      const e = MODEL.edges.find((x) => x.id === step.edgeId);
      if (!e) return;
      const sp = positions.get(e.sourceId) ?? null;
      const tp = positions.get(e.targetId) ?? null;
      if (sp && tp) {
        const x1 = sp.x + 78, y1 = sp.y + 24, x2 = tp.x + 78, y2 = tp.y + 24;
        const mx = (x1 + x2) / 2, my = (y1 + y2) / 2 - 28;
        const d = `M${x1},${y1} Q${mx},${my} ${x2},${y2}`;
        const path = document.createElementNS(ns, 'path');
        path.setAttribute('d', d);
        path.setAttribute('fill', 'none');
        path.setAttribute('stroke', '#5AC7C3');
        path.setAttribute('stroke-width', '2.5');
        path.setAttribute('stroke-dasharray', '6 5');
        gFlow.append(path);
        flowPathEl = path;

        const dot = document.createElementNS(ns, 'circle');
        dot.setAttribute('r', '4.5');
        dot.setAttribute('fill', '#5AC7C3');
        gFlow.append(dot);
        flowParticle = dot;
        animateParticle(dot, path);
      }
    }
  }

  function animatePulse(ring: SVGElement, ring2: SVGElement): void {
    const t0 = performance.now();
    const step = (now: number) => {
      if (!ring.isConnected) return;
      const k = (now - t0) / 1200;
      const r1 = 26 + 14 * (k % 1);
      const r2 = 26 + 28 * (k % 1);
      ring.setAttribute('r', String(r1));
      ring.setAttribute('opacity', String(Math.max(0, 1 - (k % 1))));
      ring2.setAttribute('r', String(r2));
      ring2.setAttribute('opacity', String(Math.max(0, 0.7 - (k % 1))));
      requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }

  function animateParticle(dot: SVGElement, path: SVGElement): void {
  const p = path as SVGPathElement;
  let len = 0;
  try { len = p.getTotalLength(); } catch { len = 0; }
    if (!len) return;
    const t0 = performance.now();
    const step = (now: number) => {
      if (!dot.isConnected) return;
      const prog = ((now - t0) / 1100) % 1;
      try {
        const pt = p.getPointAtLength(prog * len);
        dot.setAttribute('cx', String(pt.x));
        dot.setAttribute('cy', String(pt.y));
      } catch { /* detach 中は中断 */ }
      requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }

  renderFlowPanel();

  /* ---------- 継承: 1D の選択を 2D が引き継ぐ ---------- */
  // 1D で要件 / Prompt を選んだとき、2D はその対象を強調して表示する。
  function inheritedIds(): Set<string> {
    const s = store.state;
    return new Set(s.focus.nodeIds);
  }

  function drawMinimap(): void {
    clear(minimap);
    const ms = svgEl('svg', { width: 190, height: 130, viewBox: '0 0 190 130' });
    for (const n of MODEL.nodes) {
      const p = positions.get(n.id)!;
      const sc = 0.16;
      ms.append(svgEl('rect', {
        x: p.x * sc + 8, y: p.y * sc + 6, width: 160 * sc, height: 44 * sc,
        fill: DOMAIN_COLOR[n.domainId] ?? '#81909F', opacity: selected.has(n.id) ? 1 : 0.62,
      }));
    }
    // ビューポート枠
    const vw = (190 / vp.k) * 0.16, vh = (130 / vp.k) * 0.16;
    ms.append(svgEl('rect', {
      x: (-vp.x / vp.k) * 0.16 + 8, y: (-vp.y / vp.k) * 0.16 + 6,
      width: vw, height: vh, fill: 'none', stroke: '#5AC7C3', 'stroke-width': 1.4,
    }));
    minimap.append(ms);
  }

  function updateStatus(): void {
    const bar = document.getElementById('status-detail');
    if (bar) {
      // stats() は Store インスタンスのメソッドであり AppState には存在しない。
      const stats = store.stats();
      bar.textContent = `nodes ${stats.nodeCount} · edges ${stats.edgeCount} · ports ${stats.portCount} · selfLoop ${stats.selfLoopCount} · multiEdge ${stats.multiEdgeCount} · cycles ${stats.cycleCount} · 選択 ${selected.size + selectedEdge.size + selectedPort.size}`;
    }
  }

  store.subscribe((s: AppState) => {
    // 1D → 2D の継承: 上位次元で選択が変わったら、受け継いだ対象を反映して再描画する。
    void s;
    draw();
  }, 'd2-canvas');

  draw();

  const cleanup = () => {
  cancelAnimationFrame(flowState.raf);
  if (flowState.timer) clearInterval(flowState.timer);
  };
      return cleanup;
}

/* ---------- ノード形状の凡例（D2 用） ---------- */
export function canvasLegend(): { label: string; color: string }[] {
  return Object.entries(DOMAIN_COLOR).map(([k, v]) => ({ label: k, color: v }));
}
