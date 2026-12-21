/**
 * アプリ Shell — ヘッダ / 左ディレクトリ / 中央ステージ / 右インスペクタ / 下部タイムライン。
 * レイアウトは v10 `html_design_system.layout_contract` に厳密に従う。
 */

import { MODEL } from '../model/factory';
import { h, clear, store, DOMAIN_COLOR, type AppState } from './state';
import { mountInspector } from './inspector';
import { mountPrompt1D } from './views/d1_prompt';
import { mountCanvas2D } from './views/d2_canvas';
import { mountScene3D } from './views/scene3d';
import { mountTimeline4D } from './views/d4_timeline';
import { mountLab5D } from './views/d5_lab';
import { mountPrototype } from './views/prototype';
import { renderDiagram, diagramLegend } from '../diagram/renderer';

const DIMS: { id: AppState['dimension']; label: string; code: string }[] = [
  { id: '1D', label: 'Prompt', code: '1D' },
  { id: '2D', label: '設計キャンバス', code: '2D' },
  { id: '3D', label: '空間シーン', code: '3D' },
  { id: '4D', label: '動的ケース', code: '4D' },
  { id: '5D', label: '因果ラボ', code: '5D' },
  { id: 'Prototype', label: 'プロトタイプ', code: 'P' },
];

export function bootstrap(root: HTMLElement): void {
  clear(root);

  /* ---------- ヘッダ ---------- */
  const navButtons = new Map<AppState['dimension'], HTMLElement>();
  const nav = h('div', { class: 'dim-nav', role: 'tablist', 'aria-label': '表現ディメンション' });
  for (const d of DIMS) {
    const b = h('button', {
      role: 'tab', 'aria-selected': 'false',
      onclick: () => store.goto(d.id),
    }, [h('span', { class: 'dim-code', text: d.code }), h('span', { text: d.label })]);
    navButtons.set(d.id, b);
    nav.append(b);
  }

  const search = h('input', {
    class: 'global-search', type: 'search', placeholder: '全体検索（ID / 名称）',
    'aria-label': '全体検索',
  }) as HTMLInputElement;

  const header = h('header', { class: 'app-header' }, [
    h('div', { class: 'brand' }, [
      h('strong', { text: 'Universal GemArc 5D Design Atlas' }),
      h('span', { class: 'ver', text: 'v10.0' }),
      h('span', { class: 'truth', text: 'DESIGNED_ONLY — 外部事実 0 件' }),
    ]),
    h('div', { class: 'header-spacer' }),
    search,
    nav,
    h('button', {
      class: 'tool drawer-toggle', text: '☰',
      'aria-label': 'サイドバー切替', onclick: () => sidebar.classList.toggle('open'),
    }),
    h('button', {
      class: 'tool drawer-toggle', text: '◧',
      'aria-label': 'インスペクタ切替',
      onclick: () => inspector.classList.toggle('open'),
    }),
  ]);

  /* ---------- バンドル（入力が空であることの明示） ---------- */
  const banner = h('div', { class: 'banner' }, [
    h('strong', { text: '入力が未提供: ' }),
    h('span', { text: '参考リポジトリ / 対象 Git / ローカル工程 / 要件はすべて空です。本図集の事実はすべて Designed（設計）であり、Implemented ではありません。Hypothetical 案例は明示ラベル付きです。' }),
  ]);

  /* ---------- 左サイドバー ---------- */
  const sidebar = h('aside', { class: 'sidebar', 'aria-label': '設計要素ツリー' });
  const inspector = h('aside', { class: 'inspector', 'aria-label': 'インスペクタ' });

  /* ---------- 中央ステージ ---------- */
  const stageToolbar = h('div', { class: 'stage-toolbar' });
  const stageCanvas = h('div', { class: 'stage-canvas' });
  const stage = h('main', { class: 'stage' }, [stageToolbar, stageCanvas]);

  /* ---------- ステータスバー ---------- */
  const statusDetail = h('span', { id: 'status-detail', text: '' });
  const statusRight = h('span', { class: 'sp' });
  const statusbar = h('div', { class: 'statusbar' }, [
    h('span', { text: 'atlas v10.0' }),
    h('span', { class: 'chip warn', text: 'truth=DESIGNED' }),
    statusDetail,
    statusRight,
  ]);

  root.append(header, banner);

  /* ---------- 面包屑（继承チェーンの可視化 / 認知負荷低減） ---------- */
  // 「いまどの次元で何を選んでいるか」を常に 1 箇所で示す。各段クリックで上位へ戻る。
  const breadcrumb = h('nav', { class: 'breadcrumb', 'aria-label': '次元継承チェーン（パンくず）' });
  root.append(breadcrumb);

  const body = h('div', { class: 'app-body' }, [sidebar, stage, inspector]);
  root.append(body, statusbar);

  const DIM_LABEL: Record<string, string> = {
    '1D': 'Prompt', '2D': 'キャンバス', '3D': '空間', '4D': '動的', '5D': '因果',
  };

  function renderBreadcrumb(s: AppState): void {
    clear(breadcrumb);
    if (!s.chain.length) {
      breadcrumb.append(h('span', { class: 'bc-lead muted', text: '継承チェーン: 未選択（1D で要件 / Prompt を選ぶと下位次元へ引き継がれます）' }));
      return;
    }
    breadcrumb.append(h('span', { class: 'bc-lead', text: '継承: ' }));
    s.chain.forEach((link, i) => {
      breadcrumb.append(h('button', {
        class: 'bc-item', 'aria-current': String(link.dim === s.dimension),
        title: link.detail,
        onclick: () => store.restoreChain(i),
      }, [
        h('span', { class: 'bc-dim', text: link.dim }),
        h('span', { class: 'bc-label', text: DIM_LABEL[link.dim] ?? link.dim }),
        h('span', { class: 'bc-sel', text: link.label }),
      ]));
      if (i < s.chain.length - 1) breadcrumb.append(h('span', { class: 'bc-sep', text: '›' }));
    });
    if (!s.chain.some((c) => c.dim === s.dimension)) {
      breadcrumb.append(h('span', { class: 'bc-sep', text: '›' }));
      breadcrumb.append(h('span', { class: 'bc-item current' }, [
        h('span', { class: 'bc-dim', text: s.dimension }),
        h('span', { class: 'bc-label', text: DIM_LABEL[s.dimension] ?? s.dimension }),
        h('span', { class: 'bc-sel muted', text: '未選択' }),
      ]));
    }
  }

  /* ---------- ビュー領域 ---------- */
  const views = new Map<AppState['dimension'], HTMLElement>();
  for (const d of DIMS) {
    // 3D と Prototype は縦積み、それ以外は横並び。
    // 3D / 4D / Prototype は縦積み（4D は「3D シーンの上にタイムライン」の構成）。
    const layout = d.id === '3D' || d.id === '4D' || d.id === 'Prototype' ? 'column' : 'row';
    const v = h('div', { class: 'view', 'data-dim': d.id, 'data-layout': layout });
    views.set(d.id, v);
    stageCanvas.append(v);
  }

  /* ---------- 2D 用の独立図浮窗（ movable / closable / resizable） ---------- */
  const floatWindows = new Map<string, HTMLElement>();

  function openDiagramWindow(diagramId: string): void {
    const existing = floatWindows.get(diagramId);
    if (existing) { existing.style.zIndex = String(40 + floatWindows.size); return; }
    const d = MODEL.diagrams.find((x) => x.id === diagramId);
    if (!d) return;

    const win = h('div', {
      class: 'floating',
      style: 'left:80px;top:70px;width:640px;height:440px',
    });
    const headerEl = h('header', {}, [
      h('span', { class: 'title', text: d.title }),
      h('span', { class: 'type', text: d.type }),
      h('button', { class: 'close', 'aria-label': '閉じる', onclick: () => { win.remove(); floatWindows.delete(diagramId); } }, '×'),
    ]);
    const bodyEl = h('div', { class: 'body' });
    win.append(headerEl, bodyEl);
    stageCanvas.append(win);
    floatWindows.set(diagramId, win);

    const render = () => {
      clear(bodyEl);
      const svgHtml = renderDiagram(d, {
        nodes: MODEL.nodes, edges: MODEL.edges, ports: MODEL.ports, diagrams: MODEL.diagrams,
        nodeName: (id) => MODEL.nodes.find((n) => n.id === id)?.name ?? id,
      }, 600, 380);
      bodyEl.insertAdjacentHTML('beforeend', svgHtml);
      const legend = diagramLegend(d.type);
      if (legend.length) {
        const lg = h('div', { class: 'legend', style: 'margin-top:6px' });
        for (const l of legend) {
          lg.append(h('span', { class: 'item' }, [
            h('span', { class: 'swatch', style: `background:${l.color}` }),
            h('span', { text: l.label }),
          ]));
        }
        bodyEl.append(lg);
      }
    };
    render();

    // ドラッグ（ヘッダ）
    let drag: { dx: number; dy: number } | null = null;
    headerEl.addEventListener('pointerdown', (e) => {
      const r = win.getBoundingClientRect();
      drag = { dx: e.clientX - r.left, dy: e.clientY - r.top };
      (e.target as Element).setPointerCapture?.(e.pointerId);
    });
    headerEl.addEventListener('pointermove', (e) => {
      if (!drag) return;
      const host = stageCanvas.getBoundingClientRect();
      win.style.left = `${Math.max(0, Math.min(host.width - 120, e.clientX - host.left - drag.dx))}px`;
      win.style.top = `${Math.max(0, Math.min(host.height - 60, e.clientY - host.top - drag.dy))}px`;
    });
    headerEl.addEventListener('pointerup', () => { drag = null; });

    // リサイズ（右下ハンドル）
    const grip = h('div', {
      style: 'position:absolute;right:0;bottom:0;width:16px;height:16px;cursor:nwse-resize;background:linear-gradient(135deg,transparent 50%,#5AC7C3 50%)',
    });
    win.append(grip);
    grip.addEventListener('pointerdown', (e) => {
      const r = win.getBoundingClientRect();
      const sx = e.clientX, sy = e.clientY;
      const move = (ev: PointerEvent) => {
        win.style.width = `${Math.max(320, r.width + (ev.clientX - sx))}px`;
        win.style.height = `${Math.max(240, r.height + (ev.clientY - sy))}px`;
      };
      const up = () => { window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', up); render(); };
      window.addEventListener('pointermove', move);
      window.addEventListener('pointerup', up);
    });
  }

  /* ---------- サイドバー描画 ---------- */
  function renderSidebar(s: AppState): void {
    clear(sidebar);
    sidebar.append(h('h2', { text: '要件' }));
    for (const r of MODEL.requirements) {
      sidebar.append(h('button', {
        class: 'tree-item', 'aria-current': String(s.selection.kind === 'requirement' && s.selection.id === r.id),
        onclick: () => store.select({ kind: 'requirement', id: r.id }),
      }, [
        h('span', { class: 'mono', text: r.id }),
        h('span', { class: 'grow', text: r.intent.slice(0, 22) + (r.intent.length > 22 ? '…' : '') }),
      ]));
    }
    sidebar.append(h('h2', { text: 'ノード' }));
    const byDomain = new Map<string, typeof MODEL.nodes>();
    for (const n of MODEL.nodes) {
      if (!byDomain.has(n.domainId)) byDomain.set(n.domainId, []);
      byDomain.get(n.domainId)!.push(n);
    }
    for (const [d, list] of byDomain) {
      sidebar.append(h('div', { class: 'caption muted', style: 'padding:4px 8px', text: d }));
      for (const n of list) {
        sidebar.append(h('button', {
          class: 'tree-item', 'aria-current': String(s.selection.kind === 'node' && s.selection.id === n.id),
          onclick: () => store.select({ kind: 'node', id: n.id }),
        }, [
          h('span', { class: 'dot', style: `background:${DOMAIN_COLOR[d]}` }),
          h('span', { class: 'grow', text: n.name }),
          h('span', { class: 'mono', text: n.id }),
        ]));
      }
    }
    sidebar.append(h('h2', { text: '図（独立レビュー）' }));
    for (const d of MODEL.diagrams) {
      sidebar.append(h('button', {
        class: 'tree-item', 'aria-current': String(s.selection.kind === 'diagram' && s.selection.id === d.id),
        onclick: () => { store.select({ kind: 'diagram', id: d.id }); openDiagramWindow(d.id); },
      }, [
        h('span', { class: 'grow', text: d.title }),
        h('span', { class: 'mono', text: d.type }),
      ]));
    }
    sidebar.append(h('h2', { text: 'Case' }));
    for (const c of MODEL.cases) {
      sidebar.append(h('button', {
        class: 'tree-item', 'aria-current': String(s.selection.kind === 'case' && s.selection.id === c.id),
        onclick: () => store.select({ kind: 'case', id: c.id }),
      }, [
        h('span', { class: 'grow', text: `${c.id} ${c.name}` }),
        h('span', { class: 'mono', text: c.kind }),
      ]));
    }
    sidebar.append(h('h2', { text: 'テスト契約' }));
    for (const t of MODEL.tests) {
      sidebar.append(h('button', {
        class: 'tree-item', 'aria-current': String(s.selection.kind === 'test' && s.selection.id === t.id),
        onclick: () => store.select({ kind: 'test', id: t.id }),
      }, [
        h('span', { class: 'grow', text: t.title }),
        h('span', { class: 'mono', text: `${t.kind}/${t.status}` }),
      ]));
    }
  }

  /* ---------- ビュー切替 ---------- */
  let mounted = new Set<AppState['dimension']>();
  let cleanup: (() => void) | null = null;

  function showDimension(d: AppState['dimension']): void {
    for (const [id, v] of views) v.classList.toggle('active', id === d);

    // タイムラインは 4D ビューの内側に置く。
    // 旧実装は独立ホストに置いていたが、マウント中の store.set() で showDimension が
    // 再入するとホストを clear() dimensions し、直前に作ったタイムラインが消えていた。
    if (!mounted.has(d)) {
      // mount 済みフラグを **先に** 立てる。
      // マウント中に store.set() すると emit → showDimension が再入し、
      // 未マークのまま再度マウントして無限再帰する（3D が WebGL 判定で store.set するため発生）。
      mounted.add(d);
      const v = views.get(d)!;
      clear(v);
      switch (d) {
        case '1D': mountPrompt1D(v); break;
        case '2D': mountCanvas2D(v, { onOpenDiagram: openDiagramWindow }); break;
        case '3D': cleanup = mountScene3D(v); break;
        case '4D': mountTimeline4D(v); break;
        case '5D': mountLab5D(v); break;
        case 'Prototype': mountPrototype(v); break;
      }
    }
  }

  /* ---------- 検索 ---------- */
  search.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter') return;
    const q = search.value.trim().toLowerCase();
    if (!q) return;
    const hit = MODEL.nodes.find((n) => (n.id + ' ' + n.name).toLowerCase().includes(q));
    if (hit) {
      store.set({ dimension: '2D' });
      store.select({ kind: 'node', id: hit.id });
    }
  });

  /* ---------- 購読 ---------- */
  store.subscribe((s) => {
    for (const [id, b] of navButtons) b.setAttribute('aria-selected', String(s.dimension === id));
    renderBreadcrumb(s);
    renderSidebar(s);
    showDimension(s.dimension);
    const right = statusRight;
    if (right) {
      right.textContent = `dimension=${s.dimension} selection=${s.selection.kind}:${s.selection.id || '—'} webgl=${s.webglOk === null ? '?' : s.webglOk ? 'ok' : 'degraded'}`;
    }
  }, 'shell');

  mountInspector(inspector);
  store.set({ dimension: '1D' });
}
