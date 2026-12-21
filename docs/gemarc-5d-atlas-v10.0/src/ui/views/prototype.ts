/**
 * Prototype ワークスペース（Konva.js 開ソースコア + 実 DOM プレビュー）。
 *
 * v10 `prototype_workbench`:
 *  - 6 つのサブタブ: ページと画面 / 可視編集 / インタラクションプレビュー / 状態と Case /
 *                    コンポーネントライブラリ / 設計とテスト
 *  - 複数 Screen タブ: 切替 / 閉じ / 並べ替え / 復元（Tablist・aria-selected・キーボード）
 *  - Konva 編集: Stage / Layer / Transformer / Drag / Resize / Selection /
 *    MultiSelection / Snap / Grid / Alignment / Group / ZOrder / Undo / Redo / Hotspot
 *  - プレビューは**実 DOM**（Konva shape を入力欄の偽装に使わない）
 *  - 19 種の Widget / 19 種の Action
 *  - エクスポート: PrototypeJSON / ActionGraphJSON / StateTransitionTable / Import&Replay
 *
 * 注: ポインタ操作は v10 prototype のDraw/Resize/Selection 相当を実装する。
 */

import Konva from 'konva';
import { MODEL } from '../../model/factory';
import { h, clear, store } from '../state';
import {
  PROTO_PAGES, PROTO_VARIANTS, PROTO_GUARDS, newRuntime, runAction, actionById, pageById,
  serializePrototype, type ProtoPage, type RuntimeState,
} from '../../model/prototype';

type SubTab = 'pages' | 'editor' | 'preview' | 'state' | 'widgets' | 'design';

export function mountPrototype(root: HTMLElement): void {
  clear(root);

  const pages = new Map<string, ProtoPage>(PROTO_PAGES.map((p) => [p.id, structuredClone(p)]));
  let tabOrder: string[] = [PROTO_PAGES[0].id];
  let activeTab = PROTO_PAGES[0].id;
  let runtime: RuntimeState = newRuntime(pages.get(activeTab)!);
  let sub: SubTab = 'pages';
  let variantId = 'VAR-DESKTOP';

  /* ---------------- タブバー ---------------- */
  const tabBar = h('div', { class: 'proto-tabs', role: 'tablist', 'aria-label': 'プロトタイプ画面タブ' });
  const subBar = h('div', { class: 'proto-subtabs', role: 'tablist', 'aria-label': 'プロトタイプ機能' });
  const body = h('div', { class: 'proto-body' });
  const widgetBar = h('div', { class: 'proto-widgets' });
  root.append(tabBar, subBar, body, widgetBar);

  const SUBTABS: [SubTab, string][] = [
    ['pages', 'ページと画面'],
    ['editor', '可視編集'],
    ['preview', 'インタラクションプレビュー'],
    ['state', '状態と Case'],
    ['widgets', 'コンポーネントライブラリ'],
    ['design', '設計とテスト'],
  ];

  function renderTabBar(): void {
    clear(tabBar);
    for (const id of tabOrder) {
      const p = pages.get(id)!;
      const btn = h('div', {
        class: 'proto-tab', role: 'tab', 'aria-selected': String(id === activeTab),
        tabindex: '0',
        onclick: () => { activeTab = id; runtime = newRuntime(pages.get(id)!); renderAll(); },
        onkeydown: (e: KeyboardEvent) => {
          if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); activeTab = id; runtime = newRuntime(pages.get(id)!); renderAll(); }
          if (e.key === 'ArrowRight') { const i = tabOrder.indexOf(id); activeTab = tabOrder[(i + 1) % tabOrder.length]; renderAll(); }
          if (e.key === 'ArrowLeft') { const i = tabOrder.indexOf(id); activeTab = tabOrder[(i - 1 + tabOrder.length) % tabOrder.length]; renderAll(); }
        },
      }, [
        h('span', { text: p.name }),
        h('button', {
          class: 'close', 'aria-label': `${p.name} を閉じる`,
          onclick: (e: Event) => { e.stopPropagation(); closeTab(id); },
        }, '×'),
      ]);
      tabBar.append(btn);
    }
    tabBar.append(h('button', {
      class: 'tool', text: '+ 画面',
      onclick: () => {
        const id = `PG-${String(pages.size + 1).padStart(4, '0')}`;
        const p = structuredClone(PROTO_PAGES[0]);
        p.id = id; p.name = `画面 ${pages.size + 1}`; p.route = `/${id}`;
        p.widgets = []; p.actions = []; p.fixtures = [];
        pages.set(id, p);
        tabOrder.push(id);
        activeTab = id; runtime = newRuntime(p);
        renderAll();
      },
    }));
  }

  function closeTab(id: string): void {
    if (tabOrder.length <= 1) return;
    const i = tabOrder.indexOf(id);
    tabOrder = tabOrder.filter((x) => x !== id);
    if (activeTab === id) {
      activeTab = tabOrder[Math.max(0, i - 1)];
      runtime = newRuntime(pages.get(activeTab)!);
    }
    renderAll();
  }

  function renderSubBar(): void {
    clear(subBar);
    for (const [key, label] of SUBTABS) {
      subBar.append(h('button', {
        role: 'tab', 'aria-selected': String(sub === key),
        onclick: () => { sub = key; renderAll(); },
      }, label));
    }
    const variantSel = h('select', { 'aria-label': 'プレビュー表示幅' }) as HTMLSelectElement;
    for (const v of PROTO_VARIANTS) variantSel.append(h('option', { value: v.id, text: v.name }));
    variantSel.value = variantId;
    variantSel.addEventListener('change', () => { variantId = variantSel.value; renderAll(); });
    subBar.append(h('div', { class: 'grow' }), variantSel);
  }

  /* ---------------- 各サブタブ描画 ---------------- */
  function renderAll(): void {
    renderTabBar();
    renderSubBar();
    clear(body);
    switch (sub) {
      case 'pages': renderPages(); break;
      case 'editor': renderEditor(); break;
      case 'preview': renderPreview(); break;
      case 'state': renderState(); break;
      case 'widgets': renderWidgets(); break;
      case 'design': renderDesign(); break;
    }
    renderWidgetBar();
  }

  function renderPages(): void {
    const panel = h('div', { class: 'panel', style: 'flex:1 1 auto;overflow:auto' });
    panel.append(h('h3', { text: '画面一覧' }));
    for (const p of Array.from(pages.values())) {
      panel.append(h('div', { class: 'list-row', 'aria-selected': String(p.id === activeTab), onclick: () => { activeTab = p.id; runtime = newRuntime(p); renderAll(); } }, [
        h('span', { class: 'grow', text: `${p.name}  (${p.route})` }),
        h('span', { class: 'mono', text: `${p.widgets.length} widgets / ${p.actions.length} actions` }),
      ]));
    }
    panel.append(h('h4', { class: 'small muted', text: '画面と次元の紐付け' }));
    const active = pages.get(activeTab)!;
    panel.append(h('div', { class: 'stack' }, [
      ...active.requirementIds.map((r) => h('button', { class: 'list-row', onclick: () => store.select({ kind: 'requirement', id: r }) }, [
        h('span', { class: 'grow', text: r }), h('span', { class: 'mono', text: 'Requirement' }),
      ])),
      ...active.caseIds.map((c) => h('button', { class: 'list-row', onclick: () => store.select({ kind: 'case', id: c }) }, [
        h('span', { class: 'grow', text: c }), h('span', { class: 'mono', text: 'Case' }),
      ])),
    ]));
    body.append(panel);
  }

  /* ---------------- Konva 可視編集 ---------------- */
  function renderEditor(): void {
    const page = pages.get(activeTab)!;
    const host = h('div', { class: 'proto-editor' });
    body.append(host);

    const stage = new Konva.Stage({
      container: host,
      width: host.clientWidth || 600,
      height: host.clientHeight || 420,
    });
    const bg = new Konva.Layer({ listening: false });
    const grid = new Konva.Layer({ listening: false });
    const layer = new Konva.Layer();
    const overlay = new Konva.Layer();
    stage.add(bg, grid, layer, overlay);

    // 背景 + グリッド
    bg.add(new Konva.Rect({ x: 0, y: 0, width: stage.width(), height: stage.height(), fill: '#0a1220' }));
    const gridStep = 20;
    for (let x = 0; x < stage.width(); x += gridStep) {
      grid.add(new Konva.Line({ points: [x, 0, x, stage.height()], stroke: '#131e2e', strokeWidth: 1 }));
    }
    for (let y = 0; y < stage.height(); y += gridStep) {
      grid.add(new Konva.Line({ points: [0, y, stage.width(), y], stroke: '#131e2e', strokeWidth: 1 }));
    }

    const shapes = new Map<string, Konva.Group>();
    const undoStack: string[] = [];
    const redoStack: string[] = [];

    const snapshot = (): string => JSON.stringify(page.widgets.map((w) => ({ ...w })));
    const pushUndo = () => { undoStack.push(snapshot()); redoStack.length = 0; };
    const restore = (snap: string) => {
      const arr = JSON.parse(snap) as typeof page.widgets;
      page.widgets.length = 0;
      for (const w of arr) page.widgets.push(w);
      rebuild();
    };

    function drawWidget(w: typeof page.widgets[number]): Konva.Group {
      const g = new Konva.Group({ x: w.x, y: w.y, draggable: true, name: w.id });
      const selected = selectedIds.has(w.id);
      g.add(new Konva.Rect({
        width: w.w, height: w.h,
        fill: w.type === 'Button' ? '#1c2a3d' : '#16223a',
        stroke: selected ? '#5AC7C3' : '#40536A',
        strokeWidth: selected ? 2 : 1,
        cornerRadius: 6,
      }));
      g.add(new Konva.Text({
        x: 8, y: 8, width: w.w - 16, height: w.h - 16,
        text: `${w.type}: ${w.name}`,
        fontSize: 12, fill: '#E8EFF7', fontFamily: 'system-ui, sans-serif',
      }));
      // ホットスポット（クリック可能領域を明示）
      g.add(new Konva.Circle({ x: w.w - 8, y: 8, radius: 4, fill: '#5AC7C3', opacity: 0.8, name: 'hotspot' }));
      g.on('dragend', () => {
        pushUndo();
        w.x = Math.round(g.x()); w.y = Math.round(g.y());
        g.position({ x: w.x, y: w.y });
          rebuild();
      });
      g.on('click', (evt) => {
      const ev = (evt?.evt ?? evt) as MouseEvent | undefined;
      if (ev && (ev.ctrlKey || ev.metaKey)) {
          if (selectedIds.has(w.id)) selectedIds.delete(w.id); else selectedIds.add(w.id);
        } else {
          selectedIds.clear(); selectedIds.add(w.id);
        }
        rebuild();
      });
      return g;
    }

    function rebuild(): void {
      layer.destroyChildren();
      shapes.clear();
      for (const w of page.widgets) {
        const g = drawWidget(w);
        shapes.set(w.id, g);
        layer.add(g);
      }
      const tr = new Konva.Transformer({ nodes: Array.from(shapes.values()).filter((s) => selectedIds.has(s.name() as string)), rotateEnabled: false, keepRatio: false });
      overlay.destroyChildren();
      overlay.add(tr);
      tr.nodes(selectedIds.size === 1 ? Array.from(shapes.values()).filter((s) => s.name() === Array.from(selectedIds)[0]) : []);
      tr.on('transformend', () => {
        pushUndo();
        const node = tr.nodes()[0];
        if (!node) return;
        const id = node.name() as string;
        const w = page.widgets.find((x) => x.id === id);
        if (!w) return;
        w.x = Math.round(node.x()); w.y = Math.round(node.y());
        w.w = Math.round(node.width()); w.h = Math.round(node.height());
        rebuild();
          rebuild();
      });
    }

    const selectedIds = new Set<string>();
    rebuild();

    const tools = h('div', { class: 'row', style: 'padding:8px 12px;border-bottom:1px solid #40536A;background:#121D2E;flex-wrap:wrap' }, [
      h('button', { class: 'tool', text: '⟲ Undo', onclick: () => { const s = undoStack.pop(); if (!s) return; redoStack.push(snapshot()); restore(s); } }),
      h('button', { class: 'tool', text: '⟳ Redo', onclick: () => { const s = redoStack.pop(); if (!s) return; undoStack.push(snapshot()); restore(s); } }),
      h('div', { class: 'tool-sep' }),
      h('button', { class: 'tool', text: 'Grid 切替', onclick: () => { grid.visible(!grid.visible()); } }),
      h('button', { class: 'tool', text: '整列（左上）', onclick: () => { pushUndo(); const minX = Math.min(...page.widgets.map((w) => w.x)); const minY = Math.min(...page.widgets.map((w) => w.y)); for (const w of page.widgets) { w.x = minX; w.y = minY; } rebuild(); } }),
      h('button', { class: 'tool', text: 'Z-Order 前へ', onclick: () => { pushUndo(); const first = page.widgets.shift(); if (first) page.widgets.unshift(first); rebuild(); } }),
      h('button', { class: 'tool', text: 'Group', onclick: () => { pushUndo(); groupSelected(); rebuild(); } }),
      h('div', { class: 'tool-sep' }),
      h('button', { class: 'tool', text: 'Export PrototypeJSON', onclick: () => exportJson() }),
      h('button', { class: 'tool', text: 'Export ActionGraphJSON', onclick: () => exportActionGraph() }),
      h('button', { class: 'tool', text: 'StateTransitionTable', onclick: () => exportStateTable() }),
      h('button', { class: 'tool', text: 'Import & Replay', onclick: () => importAndReplay() }),
    ]);
    host.parentElement?.insertBefore(tools, host);

    function groupSelected(): void {
      const sel = page.widgets.filter((w) => selectedIds.has(w.id));
      if (sel.length < 2) return;
      const x = Math.min(...sel.map((w) => w.x));
      const y = Math.min(...sel.map((w) => w.y));
      const maxX = Math.max(...sel.map((w) => w.x + w.w));
      const maxY = Math.max(...sel.map((w) => w.y + w.h));
      for (const w of sel) { w.x -= x; w.y -= y; }
      page.widgets.push({ id: `CW-G${Date.now() % 10000}`, type: 'Card', name: 'Group', x, y, w: maxX - x, h: maxY - y, props: { grouped: sel.map((w) => w.id) }, actions: [] });
    }

    function exportJson(): void {
      download(`${page.id}-prototype.json`, serializePrototype(Array.from(pages.values())));
      setStatus('PrototypeJSON を書き出しました（Page/Component/Action/Guard/Fixture を含む）');
    }
    function exportActionGraph(): void {
      const g = {
        version: 'action-graph-v1',
        nodes: page.widgets.map((w) => ({ id: w.id, type: 'widget', widgetType: w.type })),
        edges: page.actions.map((a) => ({ id: a.id, source: a.from, target: a.params.page ?? a.params.widget ?? a.params.state ?? 'STATE', op: a.op, guard: a.guard ?? null })),
      };
      download(`${page.id}-action-graph.json`, JSON.stringify(g, null, 2));
      setStatus('ActionGraphJSON を書き出しました');
    }
    function exportStateTable(): void {
      const rows = ['page,state,fromEvent,guard,nextState,actionId'];
      for (const a of page.actions) {
        rows.push(`${page.id},${a.setState ?? ''},${a.on},${a.guard ?? ''},${a.params.state ?? a.params.page ?? ''},${a.id}`);
      }
      download(`${page.id}-state-transitions.csv`, rows.join('\n'));
      setStatus('StateTransitionTable を書き出しました');
    }
    function importAndReplay(): void {
      const input = h('input', { type: 'file', accept: '.json', style: 'display:none' }) as HTMLInputElement;
      input.addEventListener('change', () => {
        const f = input.files?.[0];
        if (!f) return;
        const rd = new FileReader();
        rd.onload = () => {
          try {
            const parsed = JSON.parse(String(rd.result)) as { pages: ProtoPage[] };
            for (const p of parsed.pages) pages.set(p.id, p);
            if (!pages.has(activeTab)) { activeTab = parsed.pages[0].id; tabOrder.push(activeTab); }
            runtime = newRuntime(pages.get(activeTab)!);
            renderAll();
            setStatus('インポート完了。Action は Prototype JSON に保持されているため、クリックで再実行できます。');
          } catch {
            setStatus('インポート失敗: JSON を解析できませんでした');
          }
        };
        rd.readAsText(f);
      });
      document.body.append(input);
      input.click();
      input.remove();
    }
  }

  /* ---------------- 実 DOM プレビュー ---------------- */
  function renderPreview(): void {
    const page = pages.get(activeTab)!;
    const variant = PROTO_VARIANTS.find((v) => v.id === variantId)!;
    const host = h('div', { class: 'proto-preview' });
    body.append(host);
    host.append(h('h3', { text: 'プレビュー（実 DOM）' }));
    host.append(h('p', { class: 'small muted', text: '入力欄は本物の input/textarea です。Konva の図形を入力の偽装には使いません。' }));

    const viewport = h('div', { class: 'viewport' });
    viewport.style.width = `${Math.min(variant.width, 460)}px`;
    const vpBody = h('div', { class: 'viewport-body' });
    viewport.append(vpBody);
    host.append(viewport);

    const statusBanner = h('div', { class: 'state-banner', 'data-tone': 'ok', text: `状態: ${runtime.state}` });
    host.append(statusBanner);

    const traceBox = h('div', { class: 'panel', style: 'margin-top:12px' });
    host.append(traceBox);

    const render = () => {
      clear(vpBody);
      const state = runtime.state;
      if (state === 'Loading') {
        vpBody.append(h('div', { class: 'state-banner', 'data-tone': 'wait', text: '読み込み中…' }));
      }
      if (state === 'Rejected') {
        const w = page.widgets.find((x) => x.type === 'Error');
        if (w) vpBody.append(h('div', { class: 'state-banner', 'data-tone': 'error', text: String(w.props.message ?? 'エラー') }));
      }
      if (state === 'Waiting') {
        vpBody.append(h('div', { class: 'state-banner', 'data-tone': 'wait', text: '処理中です（タイムアウト演出）' }));
      }
      if (state === 'Empty') {
        vpBody.append(h('div', { class: 'state-banner', 'data-tone': 'wait', text: '該当する商品がありません' }));
      }

      for (const w of page.widgets) {
        if (w.type === 'Error' || w.type === 'Loading' || w.type === 'Empty') continue;
        const bound = w.bind ? (runtime.variables[w.bind] ?? '') : '';
        if (w.type === 'Navigation') {
          const nav = h('div', { style: 'display:flex;gap:8px;border-bottom:1px solid #dde4ec;padding-bottom:8px;margin-bottom:12px' });
          for (const item of (w.props.items as string[]) ?? []) {
            nav.append(h('button', {
              class: 'secondary',
              onclick: () => {
                const target = (w.props.routes as Record<string, string> | undefined)?.[item];
                if (target && pages.has(target)) {
                  activeTab = target;
                  if (!tabOrder.includes(target)) tabOrder.push(target);
                  runtime = newRuntime(pages.get(target)!);
                  renderAll();
                }
              },
            }, item));
          }
          vpBody.append(nav);
        } else if (w.type === 'Button') {
          vpBody.append(h('button', {
            onclick: () => fireAction(w.id, 'click'),
          }, String(w.props.label ?? w.name)));
        } else if (w.type === 'Input') {
          const lbl = h('label', { style: 'display:block;font-size:12px;color:#5a6b80;margin-bottom:2px', text: String(w.props.label ?? w.name) });
          const inp = h('input', { type: 'text', placeholder: String(w.props.placeholder ?? '') }) as HTMLInputElement;
          inp.value = bound;
          inp.addEventListener('input', () => { runtime.variables[w.bind!] = inp.value; });
          inp.addEventListener('change', () => fireAction(w.id, 'change'));
          vpBody.append(lbl, inp);
        } else if (w.type === 'Textarea') {
          const lbl = h('label', { style: 'display:block;font-size:12px;color:#5a6b80;margin-bottom:2px', text: String(w.props.label ?? w.name) });
          const ta = h('textarea', { placeholder: String(w.props.placeholder ?? '') }) as HTMLTextAreaElement;
          ta.value = bound;
          ta.addEventListener('input', () => { runtime.variables[w.bind!] = ta.value; });
          ta.addEventListener('change', () => fireAction(w.id, 'change'));
          vpBody.append(lbl, ta);
        } else if (w.type === 'Radio') {
          const lbl = h('label', { style: 'display:block;font-size:12px;color:#5a6b80;margin-bottom:4px', text: String(w.props.label ?? w.name) });
          const grp = h('div');
          for (const opt of (w.props.options as string[]) ?? []) {
            const r = h('input', { type: 'radio', name: w.id, value: opt }) as HTMLInputElement;
            if ((runtime.variables[w.bind!] ?? '') === opt) r.checked = true;
            r.addEventListener('change', () => { runtime.variables[w.bind!] = opt; fireAction(w.id, 'change'); });
            grp.append(h('label', { style: 'margin-right:12px;font-size:13px' }, [r, ' ' + opt]));
          }
          vpBody.append(lbl, grp);
        } else if (w.type === 'Checkbox') {
          const cb = h('input', { type: 'checkbox' }) as HTMLInputElement;
          cb.checked = bound === 'true';
          cb.addEventListener('change', () => { runtime.variables[w.bind!] = String(cb.checked); fireAction(w.id, 'change'); });
          vpBody.append(h('label', { style: 'display:flex;gap:6px;font-size:13px' }, [cb, ' ' + String(w.props.label ?? w.name)]));
        } else if (w.type === 'Select') {
          const sel = h('select') as HTMLSelectElement;
          for (const opt of (w.props.options as string[]) ?? []) {
            sel.append(h('option', { value: opt, text: opt }));
          }
          sel.value = bound;
          sel.addEventListener('change', () => { runtime.variables[w.bind!] = sel.value; fireAction(w.id, 'change'); });
          vpBody.append(sel);
        } else if (w.type === 'Card') {
          const card = h('div', { style: 'border:1px solid #dde4ec;border-radius:8px;padding:10px;margin-bottom:10px;background:#fbfcfe' });
          card.append(h('h4', { text: String(w.props.title ?? w.name) }));
          const fx = page.fixtures.find((f) => f.id === w.props.fixture);
          const items = (fx?.data as { items?: { sku: string; name: string; price: number }[] })?.items ?? [];
          if (items.length) {
            for (const it of items) card.append(h('div', { style: 'font-size:13px;padding:3px 0', text: `${it.name} — ¥${it.price}` }));
          } else {
            card.append(h('div', { style: 'font-size:13px;color:#7a8798', text: '(モックデータ)' }));
          }
          vpBody.append(card);
        } else if (w.type === 'Table') {
          const t = h('table', { style: 'width:100%;border-collapse:collapse;font-size:13px' });
          const head = h('tr');
          for (const c of (w.props.columns as string[]) ?? []) head.append(h('th', { style: 'text-align:left;border-bottom:1px solid #dde4ec;padding:3px 0', text: c }));
          t.append(head);
          for (const r of (w.props.rows as string[][]) ?? []) {
            const tr = h('tr');
            for (const c of r) tr.append(h('td', { style: 'border-bottom:1px solid #eef2f7;padding:3px 0', text: c }));
            t.append(tr);
          }
          vpBody.append(t);
        } else if (w.type === 'Dialog') {
          const visible = runtime.visibleDialogs.includes(w.id);
          if (visible) {
            vpBody.append(h('div', { style: 'border:1px solid #b9c4d2;border-radius:8px;padding:10px;margin-bottom:10px;background:#fff' }, [
              h('h4', { text: String(w.props.title ?? 'Dialog') }),
              h('div', { style: 'font-size:13px;margin-bottom:8px', text: String(w.props.body ?? '') }),
              h('button', { class: 'secondary', onclick: () => fireAction(w.id, 'click') }, '閉じる'),
            ]));
          }
        } else if (w.type === 'Toast') {
          if (runtime.toasts.includes(w.id)) {
            vpBody.append(h('div', { style: 'background:#e8f6ee;color:#1f6b41;padding:6px 10px;border-radius:4px;margin-bottom:8px;font-size:12px', text: String(w.props.message ?? '') }));
          }
        } else if (w.type === 'Tabs') {
          const tabs = h('div', { style: 'display:flex;gap:4px;border-bottom:1px solid #dde4ec;margin-bottom:8px' });
          for (const t of (w.props.items as string[]) ?? []) tabs.append(h('button', { class: 'secondary', text: t }));
          vpBody.append(tabs);
        }
      }

      // プレビュー上の Trace
      clear(traceBox);
      traceBox.append(h('h4', { class: 'small', text: 'Action Trace（記録）' }));
      if (!runtime.trace.length) traceBox.append(h('p', { class: 'small muted', text: 'まだ実行していません。ボタンや入力字段を操作してください。' }));
      for (const t of runtime.trace.slice(-12)) {
        traceBox.append(h('div', { class: 'small mono muted', text: `t=${t.at} ${t.actionId} ${t.op} — ${t.detail}` }));
      }
      const sb = host.querySelector('.state-banner') as HTMLElement | null;
      if (sb) { sb.textContent = `状態: ${runtime.state}`; sb.setAttribute('data-tone', runtime.state === 'Rejected' ? 'error' : runtime.state === 'Waiting' ? 'wait' : 'ok'); }
    };

    const fireAction = (widgetId: string, ev: string) => {
      const page = pages.get(activeTab)!;
      const w = page.widgets.find((x) => x.id === widgetId);
      if (!w) return;
      for (const aid of w.actions) {
        const act = actionById(page, aid);
        if (!act || act.on !== ev) continue;
        const res = runAction(page, act, runtime, runtime.trace.length * 100 + 100);
        runtime = res.state;
        for (const e of res.events) {
          if (e.type === 'navigate' && e.pageId && pages.has(e.pageId)) {
            if (!tabOrder.includes(e.pageId)) tabOrder.push(e.pageId);
            activeTab = e.pageId;
            runtime = newRuntime(pages.get(e.pageId)!);
            renderAll();
            return;
          }
          if (e.type === 'toast') runtime.toasts.push(widgetId);
        }
      }
      render();
    };

    render();
  }

  /* ---------------- 状態と Case ---------------- */
  function renderState(): void {
    const page = pages.get(activeTab)!;
    const panel = h('div', { class: 'panel', style: 'flex:1 1 auto;overflow:auto' });
    body.append(panel);
    panel.append(h('h3', { text: `状態と Case — ${page.name}` }));
    panel.append(h('h4', { class: 'small muted', text: 'ScreenState' }));
    panel.append(h('div', { class: 'row' }, page.states.map((s) => h('span', { class: 'chip' + (s === runtime.state ? ' focus' : ''), text: s }))));
    panel.append(h('h4', { class: 'small muted', text: 'Guard' }));
    panel.append(h('table', { class: 'data' }, [
      h('thead', {}, [h('tr', {}, [h('th', { text: 'ID' }), h('th', { text: '式' }), h('th', { text: '意味' })])]),
      h('tbody', {}, PROTO_GUARDS.map((g) => h('tr', {}, [
        h('td', { class: 'mono', text: g.id }), h('td', { class: 'mono small', text: g.expr }), h('td', { class: 'small', text: g.desc }),
      ]))),
    ]));
    panel.append(h('h4', { class: 'small muted', text: 'Fixture（決定的モック）' }));
    panel.append(h('table', { class: 'data' }, [
      h('thead', {}, [h('tr', {}, [h('th', { text: 'ID' }), h('th', { text: 'name' }), h('th', { text: 'outcome' }), h('th', { text: 'delay' })])]),
      h('tbody', {}, page.fixtures.map((f) => h('tr', {}, [
        h('td', { class: 'mono', text: f.id }), h('td', { text: f.name }),
        h('td', { text: f.outcome ?? 'success' }), h('td', { class: 'mono', text: `${f.delayMs ?? 0}ms` }),
      ]))),
    ]));
    panel.append(h('h4', { class: 'small muted', text: '関連 Case（4D/5D と共有）' }));
    panel.append(h('div', { class: 'stack' }, page.caseIds.map((cid) => {
      const c = MODEL.cases.find((x) => x.id === cid);
      return h('button', { class: 'list-row', onclick: () => store.select({ kind: 'case', id: cid }) }, [
        h('span', { class: 'grow', text: c?.name ?? cid }),
        h('span', { class: 'mono', text: c?.kind ?? '' }),
      ]);
    })));
    panel.append(h('div', { class: 'row', style: 'margin-top:12px' }, [
      h('button', {
        class: 'btn primary', text: 'この Case を 4D で再生',
        onclick: () => { store.set({ activeCaseId: cidOf(page), dimension: '4D' }); },
      }),
    ]));
  }

  const cidOf = (p: ProtoPage): string => p.caseIds[0] ?? MODEL.cases[0].id;

  /* ---------------- コンポーネントライブラリ ---------------- */
  function renderWidgets(): void {
    const panel = h('div', { class: 'panel', style: 'flex:1 1 auto;overflow:auto' });
    body.append(panel);
    panel.append(h('h3', { text: 'コンポーネントライブラリ' }));
    const types: [string, string][] = [
      ['Button', 'ボタン'], ['Input', '入力'], ['Textarea', '複数行入力'], ['Select', '選択'],
      ['Radio', 'ラジオ'], ['Checkbox', 'チェック'], ['Tabs', 'タブ'], ['List', 'リスト'],
      ['Table', 'テーブル'], ['Card', 'カード'], ['Dialog', 'ダイアログ'], ['Drawer', 'ドローア'],
      ['Toast', 'トースト'], ['Navigation', 'ナビゲーション'], ['Loading', 'ローディング'],
      ['Empty', '空状態'], ['Error', 'エラー'],
    ];
    const grid = h('div', { style: 'display:grid;grid-template-columns:repeat(auto-fill,minmax(150px,1fr));gap:8px' });
    for (const [t, label] of types) {
      grid.append(h('button', {
        class: 'tool', style: 'text-align:left;height:auto;padding:8px',
        onclick: () => {
          const page = pages.get(activeTab)!;
          page.widgets.push({
            id: `CW-N${page.widgets.length + 1}`, type: t as never, name: label,
            x: 20, y: 20 + page.widgets.length * 44, w: 220, h: 36,
            props: { label: label }, actions: [],
          });
          renderAll();
        },
      }, label));
    }
    panel.append(grid);
  }

  /* ---------------- 設計とテスト ---------------- */
  function renderDesign(): void {
    const panel = h('div', { class: 'panel', style: 'flex:1 1 auto;overflow:auto' });
    body.append(panel);
    panel.append(h('h3', { text: '設計とテスト契約' }));
    panel.append(h('h4', { class: 'small muted', text: 'アクション一覧' }));
    const page = pages.get(activeTab)!;
    panel.append(h('table', { class: 'data' }, [
      h('thead', {}, [h('tr', {}, [h('th', { text: 'ID' }), h('th', { text: 'from' }), h('th', { text: 'on' }), h('th', { text: 'op' }), h('th', { text: 'guard' })])]),
      h('tbody', {}, page.actions.map((a) => h('tr', {}, [
        h('td', { class: 'mono', text: a.id }), h('td', { class: 'mono', text: a.from }),
        h('td', { text: a.on }), h('td', { text: a.op }), h('td', { class: 'mono small', text: a.guard ?? '—' }),
      ]))),
    ]));
    panel.append(h('h4', { class: 'small muted', text: '関連テスト' }));
    const rel = MODEL.tests.filter((t) => t.requirementIds.some((r) => page.requirementIds.includes(r)));
    panel.append(h('div', { class: 'stack' }, rel.map((t) => h('button', {
      class: 'list-row', onclick: () => store.select({ kind: 'test', id: t.id }),
    }, [
      h('span', { class: 'grow', text: t.title }),
      h('span', { class: 'mono', text: `${t.kind} ${t.status}` }),
    ]))));
  }

  function renderWidgetBar(): void {
    clear(widgetBar);
    widgetBar.append(h('span', { class: 'caption muted', text: 'Widget:' }));
    for (const t of ['Button', 'Input', 'Textarea', 'Select', 'Radio', 'Checkbox', 'Card', 'Table', 'Dialog', 'Toast', 'Navigation', 'Loading', 'Empty', 'Error']) {
      widgetBar.append(h('span', { class: 'proto-widget', text: t }));
    }
    widgetBar.append(h('div', { class: 'grow' }));
    widgetBar.append(h('span', { class: 'caption muted', text: `Tabs: ${tabOrder.length} · Active: ${pages.get(activeTab)?.name ?? '—'}` }));
  }

  function setStatus(msg: string): void {
    const el = document.getElementById('status-detail');
    if (el) el.textContent = msg;
  }

  function download(filename: string, content: string): void {
    const blob = new Blob([content], { type: 'application/json;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = h('a', { href: url, download: filename });
    document.body.append(a); a.click(); a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 2000);
  }

  renderAll();
}
