/**
 * 右側インスペクタ（360px）。
 * 選択オブジェクトに**実 ID で**連動し、ER / UML / Sequence / API / 状態機械 /
 * 設計文書 / 証拠 / Case を横断表示する（v10 `3D.inspector` と 2D の同一契約）。
 */

import { MODEL } from '../model/factory';
import { h, clear, store, DOMAIN_COLOR, KIND_LABEL, type AppState } from './state';
import type { GraphEdge, GraphNode } from '../model/types';

export function mountInspector(root: HTMLElement): void {
  clear(root);
  const render = (s: AppState) => {
    clear(root);
    const sel = s.selection;
    if (sel.kind === 'none') {
      root.append(h('p', { class: 'empty-inspector', text: 'オブジェクトを選択すると、関連図・API・証拠・Case がここに表示されます。' }));
      root.append(section('図集の事実状態', [
        kv([['真理性', 'DESIGNED_ONLY'], ['外部証拠', '0 件'], ['実装済みと主張', '0 件']]),
        h('p', { class: 'small muted', text: '本図集は入力（参考リポジトリ / 対象 Git / 要件）が空のため、図中の事実はすべて Designed です。Implemented ではありません。' }),
      ]));
      return;
    }
    switch (sel.kind) {
      case 'node': renderNode(root, s, sel.id); break;
      case 'edge': renderEdge(root, s, sel.id); break;
      case 'port': renderPort(root, s, sel.id); break;
      case 'requirement': renderRequirement(root, s, sel.id); break;
      case 'prompt': renderPrompt(root, s, sel.id); break;
      case 'case': renderCase(root, s, sel.id); break;
      case 'screen': renderScreen(root, s, sel.id); break;
      case 'diagram': renderDiagramInfo(root, s, sel.id); break;
      case 'test': renderTest(root, s, sel.id); break;
      case 'intervention': renderIntervention(root, s, sel.id); break;
    }
  };
  store.subscribe(render, 'inspector');  render(store.state);
}

function section(title: string, children: (Node | string)[]): HTMLElement {
  return h('div', { class: 'insp-section' }, [h('h3', { text: title }), ...children]);
}

function kv(pairs: [string, string][]): HTMLElement {
  const dl = h('dl', { class: 'kv' });
  for (const [k, v] of pairs) {
    dl.append(h('dt', { text: k }), h('dd', { text: v }));
  }
  return dl;
}

function chip(text: string, cls = ''): HTMLElement {
  return h('span', { class: `chip ${cls}`.trim(), text });
}

/** 辺種別 → ドメイントーンの対応（凡例色と一致させる） */
const EDGE_TONE: Record<string, string> = {
  Asynchronous: 'Infrastructure', Synchronous: 'Core', Data: 'Data',
  Control: 'Operations', Dependency: 'Infrastructure', Composition: 'Core',
  Association: 'Interaction', Inheritance: 'Intelligence', Realization: 'Interaction',
  Message: 'Infrastructure',
};

function renderNode(root: HTMLElement, s: AppState, id: string): void {
  const n = s.fact.nodes.get(id) as GraphNode | undefined;
  if (!n) { root.append(h('p', { class: 'empty-inspector', text: `ノード ${id} は見つかりません。` })); return; }

  root.append(section('ノード', [
    kv([
      ['ID', n.id],
      ['名称', n.name],
      ['qualifiedName', n.qualifiedName],
      ['種別', `${KIND_LABEL[n.kind] ?? n.kind} (${n.kind})`],
      ['役割', n.role],
      ['ドメイン', n.domainId],
      ['親', n.parentId ?? '—'],
      ['状態', String(n.properties?.status ?? 'Designed')],
      ['検証', n.verification],
    ]),
    h('div', { class: 'row' }, [
      chip(n.domainId, 'info'),
      chip('Designed', 'warn'),
      chip(n.verification, n.verification === 'NOT_TESTED' ? 'warn' : ''),
    ]),
  ]));

  // 関連図（実 ID で検索）
  const relatedDiagrams = MODEL.diagrams.filter((d) => d.elementIds.includes(id));
  root.append(section('関連図', [
    relatedDiagrams.length
      ? h('div', { class: 'stack' }, relatedDiagrams.map((d) =>
        h('button', {
          class: 'list-row', 'aria-selected': 'false',
          onclick: () => store.select({ kind: 'diagram', id: d.id }),
        }, [
          h('span', { class: 'grow', text: d.title }),
          h('span', { class: 'mono', text: d.type }),
        ])))
      : h('p', { class: 'small muted', text: 'このノードを含む図はありません。' }),
  ]));

  // Port
  const ports = MODEL.ports.filter((p) => p.nodeId === id);
  root.append(section('Ports', [
    ports.length ? h('table', { class: 'data' }, [
      h('thead', {}, [h('tr', {}, [h('th', { text: 'ID' }), h('th', { text: 'name' }), h('th', { text: 'dir' }), h('th', { text: 'type' })])]),
      h('tbody', {}, ports.map((p) => h('tr', {}, [
        h('td', { class: 'mono', text: p.id }), h('td', { text: p.name }),
        h('td', { text: p.direction }), h('td', { class: 'mono', text: p.type }),
      ]))),
    ]) : h('p', { class: 'small muted', text: 'ポート定義なし（Designed 前提）。' }),
  ]));

  // 隣接辺
  const outs = MODEL.edges.filter((e) => e.sourceId === id);
  const ins = MODEL.edges.filter((e) => e.targetId === id);
  root.append(section('接続', [
    h('p', { class: 'small muted', text: `out ${outs.length} / in ${ins.length}` }),
    h('div', { class: 'stack' }, [...outs, ...ins].map((e) =>
      h('button', {
        class: 'list-row', onclick: () => store.select({ kind: 'edge', id: e.id }),
      }, [
        h('span', { class: 'dot', style: `background:${DOMAIN_COLOR[EDGE_TONE[e.type] ?? 'Unknown']}` }),
        h('span', { class: 'grow', text: `${e.sourceId} → ${e.targetId}` }),
        h('span', { class: 'mono', text: e.type }),
      ]))),
  ]));

  // 状態機械
  const sm = MODEL.stateMachines.find((m) => m.nodeId === id);
  if (sm) {
    root.append(section(`状態機械 ${sm.id}`, [
      h('p', { class: 'small muted', text: `initial=${sm.initial} / states=${sm.states.length}` }),
      h('table', { class: 'data' }, [
        h('thead', {}, [h('tr', {}, [h('th', { text: 'from' }), h('th', { text: 'event' }), h('th', { text: 'to' })])]),
        h('tbody', {}, sm.transitions.map((t) => h('tr', {}, [
          h('td', { text: t.from }), h('td', { text: t.event }), h('td', { text: t.to }),
        ]))),
      ]),
    ]));
  }

  // 証拠
  const ev = MODEL.evidence.filter((e) => n.evidenceIds.includes(e.id));
  root.append(section('証拠', [
    ev.length ? h('div', { class: 'stack' }, ev.map((e) => h('div', { class: 'small' }, [
      h('div', { class: 'mono', text: `${e.id} · ${e.kind}` }),
      h('div', { class: 'muted', text: e.locator }),
      h('div', { class: 'muted', text: `revision: ${e.revision}` }),
    ]))) : h('p', { class: 'small muted', text: 'このノードに紐づく外部証拠はありません（Designed のみ）。' }),
  ]));
}

function renderEdge(root: HTMLElement, s: AppState, id: string): void {
  const e = s.fact.edges.get(id) as GraphEdge | undefined;
  if (!e) { root.append(h('p', { class: 'empty-inspector', text: `辺 ${id} は見つかりません。` })); return; }
  root.append(section('辺', [
    kv([
      ['ID', e.id], ['source', e.sourceId], ['target', e.targetId],
      ['sourcePort', e.sourcePortId ?? '—'], ['targetPort', e.targetPortId ?? '—'],
      ['type', e.type], ['directed', String(e.directed)],
      ['guard', e.guardId ?? '—'], ['label', String(e.properties?.label ?? '—')],
      ['状態', String(e.properties?.status ?? 'Designed')], ['検証', e.verification],
    ]),
  ]));
  root.append(section('関連図', [
    h('div', { class: 'stack' }, MODEL.diagrams
      .filter((d) => d.elementIds.includes(e.sourceId) && d.elementIds.includes(e.targetId))
      .map((d) => h('button', { class: 'list-row', onclick: () => store.select({ kind: 'diagram', id: d.id }) }, [
        h('span', { class: 'grow', text: d.title }), h('span', { class: 'mono', text: d.type }),
      ]))),
  ]));
}

function renderPort(root: HTMLElement, s: AppState, id: string): void {
  const p = MODEL.ports.find((x) => x.id === id);
  if (!p) { root.append(h('p', { class: 'empty-inspector', text: `ポート ${id} は見つかりません。` })); return; }
  root.append(section('ポート', [kv([
    ['ID', p.id], ['node', p.nodeId], ['name', p.name],
    ['direction', p.direction], ['type', p.type],
  ])]));
}

function renderRequirement(root: HTMLElement, s: AppState, id: string): void {
  const r = MODEL.requirements.find((x) => x.id === id);
  if (!r) { root.append(h('p', { class: 'empty-inspector', text: `要件 ${id} は見つかりません。` })); return; }
  root.append(section('要件', [
    kv([['ID', r.id], ['provenance', r.provenance], ['影響次元', r.affectedDimensions.join(', ')]]),
    h('p', { class: 'small', text: r.intent }),
  ]));
  root.append(section('受け入れ基準（測定可能）', [
    h('ul', { class: 'small' }, r.measurableAcceptance.map((a) => h('li', { text: a }))),
  ]));
  root.append(section('Non-Goals', [
    h('ul', { class: 'small muted' }, r.nonGoals.map((a) => h('li', { text: a }))),
  ]));
  const prompts = MODEL.prompts.filter((p) => p.requirementIds.includes(id));
  root.append(section('関連 Prompt', prompts.map((p) =>
    h('button', { class: 'list-row', onclick: () => store.select({ kind: 'prompt', id: p.id }) }, [
      h('span', { class: 'grow', text: p.objective.slice(0, 40) + '…' }),
      h('span', { class: 'mono', text: p.version }),
    ]))));
  const cases = MODEL.cases.filter((c) => c.requirementIds.includes(id));
  root.append(section('関連 Case', cases.map((c) =>
    h('button', { class: 'list-row', onclick: () => store.select({ kind: 'case', id: c.id }) }, [
      h('span', { class: 'grow', text: c.name }), h('span', { class: 'mono', text: c.kind }),
    ]))));
  const tests = MODEL.tests.filter((t) => t.requirementIds.includes(id));
  root.append(section('関連 Test', tests.map((t) =>
    h('button', { class: 'list-row', onclick: () => store.select({ kind: 'test', id: t.id }) }, [
      h('span', { class: 'grow', text: t.title }), h('span', { class: 'mono', text: t.kind }),
    ]))));
}

function renderPrompt(root: HTMLElement, s: AppState, id: string): void {
  const p = MODEL.prompts.find((x) => x.id === id);
  if (!p) { root.append(h('p', { class: 'empty-inspector', text: `Prompt ${id} は見つかりません。` })); return; }
  root.append(section('Prompt', [
    kv([['ID', p.id], ['version', p.version], ['objective 文字数', String(p.objective.length)]]),
    h('p', { class: 'small', text: p.objective }),
  ]));
  root.append(section('入力 / 出力', [
    kv([['inputs', p.inputs], ['outputs', p.outputs]]),
  ]));
  root.append(section('制約', [h('ul', { class: 'small' }, p.constraints.map((c) => h('li', { text: c })))]));
  root.append(section('受入', [h('ul', { class: 'small' }, p.acceptance.map((c) => h('li', { text: c })))]));
  root.append(section('版履歴', [
    h('table', { class: 'data' }, [
      h('thead', {}, [h('tr', {}, [h('th', { text: 'version' }), h('th', { text: 'note' })])]),
      h('tbody', {}, p.revisions.map((r) => h('tr', {}, [
        h('td', { class: 'mono', text: r.version }), h('td', { class: 'small', text: r.note }),
      ]))),
    ]),
  ]));
}

function renderCase(root: HTMLElement, s: AppState, id: string): void {
  const c = MODEL.cases.find((x) => x.id === id);
  if (!c) { root.append(h('p', { class: 'empty-inspector', text: `Case ${id} は見つかりません。` })); return; }
  root.append(section('Case', [
    kv([['ID', c.id], ['kind', c.kind], ['origin', c.origin], ['期待結果', c.expectedOutcome]]),
    h('div', { class: 'row' }, [chip(c.origin, c.origin === 'ObservedReplay' ? 'ok' : 'warn')]),
  ]));
  root.append(section('説明', [h('p', { class: 'small', text: c.description })]));
  root.append(section('注入故障', [
    c.faults.length
      ? h('div', { class: 'stack' }, c.faults.map((f) => h('div', { class: 'small mono' }, [
        h('div', { text: `${f.type} @ ${f.targetNodeId ?? f.targetEdgeId ?? '—'}` }),
        f.delayMs ? h('div', { class: 'muted', text: `delay=${f.delayMs}ms` }) : null,
        f.count ? h('div', { class: 'muted', text: `count=${f.count}` }) : null,
      ])))
      : h('p', { class: 'small muted', text: '故障注入なし。' }),
  ]));
  const trace = s.traces.get(c.id);
  if (trace) {
    root.append(section(`実行トレース（${trace.length} イベント）`, [
      h('div', { class: 'stack' }, trace.slice(0, 20).map((t) => h('div', { class: 'small mono' }, [
        h('div', { text: `#${t.sequence} t=${t.logicalTime} ${t.sourceNodeId ?? '—'}→${t.targetNodeId ?? '—'}` }),
        h('div', { class: 'muted', text: `${t.previousState ?? '—'} → ${t.nextState ?? '—'} · ${t.ruleId ?? 'no-rule'}` }),
      ]))),
    ]));
  }
}

function renderScreen(root: HTMLElement, s: AppState, id: string): void {
  const sc = MODEL.screens.find((x) => x.id === id);
  if (!sc) { root.append(h('p', { class: 'empty-inspector', text: `画面 ${id} は見つかりません。` })); return; }
  root.append(section('画面', [
    kv([['ID', sc.id], ['名称', sc.name], ['route', sc.route], ['状態', sc.states.join(', ')]]),
  ]));
  root.append(section('関連要件', sc.requirementIds.map((rid) =>
    h('button', { class: 'list-row', onclick: () => store.select({ kind: 'requirement', id: rid }) }, [
      h('span', { class: 'grow', text: rid }), h('span', { class: 'mono', text: '要件' }),
    ]))));
  root.append(section('コンポーネント', sc.componentIds.map((cid) =>
    h('div', { class: 'list-row' }, [
      h('span', { class: 'grow', text: MODEL.components.find((c) => c.id === cid)?.name ?? cid }),
      h('span', { class: 'mono', text: MODEL.components.find((c) => c.id === cid)?.widgetType ?? '' }),
    ]))));
}

function renderDiagramInfo(root: HTMLElement, s: AppState, id: string): void {
  const d = MODEL.diagrams.find((x) => x.id === id);
  if (!d) { root.append(h('p', { class: 'empty-inspector', text: `図 ${id} は見つかりません。` })); return; }
  root.append(section('図', [
    kv([['ID', d.id], ['type', d.type], ['revision', d.revision], ['要素数', String(d.elementIds.length)]]),
    h('div', { class: 'row' }, [chip('Designed', 'warn')]),
  ]));
  root.append(section('要素', [
    h('div', { class: 'stack' }, d.elementIds.map((eid) => {
      const n = MODEL.nodes.find((x) => x.id === eid);
      return h('button', {
        class: 'list-row', onclick: () => store.select({ kind: 'node', id: eid }),
      }, [h('span', { class: 'grow', text: n?.name ?? eid }), h('span', { class: 'mono', text: eid })]);
    })),
  ]));
}

function renderTest(root: HTMLElement, s: AppState, id: string): void {
  const t = MODEL.tests.find((x) => x.id === id);
  if (!t) { root.append(h('p', { class: 'empty-inspector', text: `テスト ${id} は見つかりません。` })); return; }
  root.append(section('テスト契約', [
    kv([['ID', t.id], ['kind', t.kind], ['status', t.status]]),
    h('p', { class: 'small', text: t.title }),
  ]));
  root.append(section('前提条件', [h('ul', { class: 'small' }, t.preconditions.map((p) => h('li', { text: p })))]));
  root.append(section('手順', [h('ol', { class: 'small' }, t.steps.map((p) => h('li', { text: p })))]));
  root.append(section('期待', [h('p', { class: 'small', text: t.expected })]));
  root.append(section('関連', [
    h('div', { class: 'row' }, [
      ...t.requirementIds.map((rid) => h('button', { class: 'btn', text: rid, onclick: () => store.select({ kind: 'requirement', id: rid }) })),
      ...t.caseIds.map((cid) => h('button', { class: 'btn', text: cid, onclick: () => store.select({ kind: 'case', id: cid }) })),
    ]),
  ]));
}

function renderIntervention(root: HTMLElement, s: AppState, id: string): void {
  const iv = MODEL.interventions.find((x) => x.id === id);
  if (!iv) { root.append(h('p', { class: 'empty-inspector', text: `干渉 ${id} は見つかりません。` })); return; }
  root.append(section('干渉', [
    kv([['ID', iv.id], ['op', iv.op], ['target', iv.targetId]]),
    h('p', { class: 'small', text: iv.note }),
  ]));
  if (iv.element) {
    root.append(section('追加要素の契約', [
      kv([['elementId', iv.element.elementId], ['kind', iv.element.kind], ['終了条件', iv.element.terminationCondition]]),
      h('p', { class: 'small mono muted', text: `guardAst: ${iv.element.guardAst}` }),
    ]));
  }
  root.append(section('隔離', [
    h('p', { class: 'small muted', text: 'すべての干渉は ScenarioGraphDelta として扱われます。FactGraph は不変で、差分は 5D の分岐実験でのみ適用されます。' }),
  ]));
}
