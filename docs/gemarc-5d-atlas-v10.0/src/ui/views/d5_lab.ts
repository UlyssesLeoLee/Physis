/**
 * 5D — 可干渉・因果実験ラボ。
 *
 * **継承関係**: 5D は 4D の上に構築される。
 *   - 4D と同じ決定論エンジンで **A（baseline）/ B（干渉適用）** の 2 本のトレースを算出
 *   - それぞれのトレースが **A/B それぞれの 3D シーン**を駆動する
 *     （4D と同じ Scene3D コントローラを A/B で 2 個使う）
 *   - 差分（FirstDivergence）以降は **B 側で変化した node/edge を赤く強調**する
 *
 * v10 `5D`:
 *  - 干渉 9 種 / モード 3 種 / 因果要素 12 種
 *  - prohibited: 予約された光跡による因果偽装 / 色だけ変えて再計算しない /
 *                装飾 Node を追加して干渉成功としない / 実験で正式事実図を変更しない
 */

import { MODEL } from '../../model/factory';
import { h, clear, store } from '../state';
import { runBranch, type BranchOutcome } from '../../engine/runner';
import { Scene3D } from './scene3d';

type LabMode = 'Overlay3D' | 'SplitSynchronized3D' | 'BranchTimeline';

export function mountLab5D(root: HTMLElement): () => void {
  clear(root);
  root.classList.add('flex-active');

  const left = h('div', { class: 'lab-col' });
  const center = h('div', { class: 'lab-col' });
  const right = h('div', { class: 'lab-col' });
  const grid = h('div', { class: 'lab-grid' }, [left, center, right]);
  root.append(grid);

  let mode: LabMode = 'SplitSynchronized3D';
  const selectedInterventions = new Set<string>();
  let outcome: BranchOutcome | null = null;

  /* ---------- A / B の 3D シーン ---------- */
  const sceneAHost = h('div', { class: 'view3d-canvas', style: 'position:relative;flex:1 1 auto;min-height:0' });
  const sceneBHost = h('div', { class: 'view3d-canvas', style: 'position:relative;flex:1 1 auto;min-height:0' });
  const overlayA = h('div', { class: 'view3d-overlay' });
  const overlayB = h('div', { class: 'view3d-overlay' });
  sceneAHost.append(overlayA);
  sceneBHost.append(overlayB);


  // 先に宣言する。applyMode() が mount 済みのシーンを参照するため、
  // 宣言より前に参照すると TDZ（ temporal dead zone ）エラーになる。
  let sceneA: Scene3D | null = null;
  let sceneB: Scene3D | null = null;

  const pick = (kind: string, id: string) => {
    if (kind === 'node') store.select({ kind: 'node', id });
    else if (kind === 'edge') store.select({ kind: 'edge', id });
    else if (kind === 'port') store.select({ kind: 'port', id });
  };
  const captionA = h('div', { class: 'caption muted', text: 'A — baseline（干渉なし）' });
  const captionB = h('div', { class: 'caption muted', text: 'B — 干渉適用' });
  const sceneStack = h('div', { style: 'display:flex;flex-direction:column;gap:6px;flex:1 1 auto;min-height:0' }, [
    captionA, sceneAHost, captionB, sceneBHost,
  ]);
  // 3D シーン置き場は**再描画で消されない独立領域**に置く。
  // （判定パネルを再描画するたびに clear() すると 3D シーンまで巻き添えで消えるため）
  const scenePanel = h('div', { class: 'panel', style: 'flex:1 1 auto;display:flex;flex-direction:column;min-height:0;padding:8px' }, [sceneStack]);
  const centerBody = h('div', { class: 'lab-col' });
  // **先に DOM へ入れてから mount する。** mount 時点で容器が未接続だと
  // clientWidth/Height が 0 になり、canvas の描画バッファが 1px になる。
  center.append(scenePanel, centerBody);

  sceneA = new Scene3D(sceneAHost, { traceDriven: true, label: 'A' });
  sceneB = new Scene3D(sceneBHost, { traceDriven: true, label: 'B' });
  // onPick の束縛は**インスタンス生成の後**に行う（先にすると null になる）。
  sceneA.onPick = pick;
  sceneB.onPick = pick;
  const mountedA = sceneA.mount();
  const mountedB = sceneB.mount();
  /* ---------------- 左: 干渉パレット ---------------- */
  const renderLeft = () => {
    clear(left);
    left.append(h('div', { class: 'panel' }, [
      h('h3', { text: '干渉' }),
      h('p', { class: 'small muted', text: '干渉は ScenarioGraphDelta として扱われます。FactGraph は不変です。' }),
      h('div', { class: 'stack' }, MODEL.interventions.map((iv) => h('label', { class: 'list-row', style: 'cursor:pointer' }, [
        h('input', {
          type: 'checkbox',
          checked: selectedInterventions.has(iv.id),
          onchange: (e: Event) => {
            const t = e.target as HTMLInputElement;
            if (t.checked) selectedInterventions.add(iv.id); else selectedInterventions.delete(iv.id);
            // 直前にチェックした干渉を継承チェーンに記録する（パンくずから戻れる）。
            store.select({ kind: 'intervention', id: iv.id });
            run();
          },
        }),
        h('span', { class: 'grow', text: `${iv.op}` }),
        h('span', { class: 'mono', text: iv.id }),
      ]))),
    ]));

    left.append(h('div', { class: 'panel' }, [
      h('h3', { text: 'モード' }),
      ...(['Overlay3D', 'SplitSynchronized3D', 'BranchTimeline'] as LabMode[]).map((m) =>
        h('button', {
          class: 'tool', style: 'width:100%;text-align:left;margin-bottom:6px',
          'aria-pressed': String(m === mode),
          onclick: () => { mode = m; applyMode(); renderLeft(); },
        }, m)),
      h('p', { class: 'small muted', text: 'Overlay3D: 単一シーンに差分を重ねる / SplitSynchronized3D: A/B を左右に並べる / BranchTimeline: A/B の時系列を分岐表示' }),
    ]));

    left.append(h('div', { class: 'panel' }, [
      h('h3', { text: '事実グラフの不変（実測）' }),
      h('div', { id: 'fact-invariant', class: 'small' }),
    ]));
  };

  const applyMode = () => {
    // **DOM 順序は変えない。** canvas を DOM から外して戻すと
    // WebGL context が解放され、3D シーンが白紙になる。
    // 並び替えは CSS（flex-direction / order / display）で表現する。
    // キャプションは初期化時の要素を再利用し、要素を重複追加しない。
    const isRow = mode === 'BranchTimeline';
    const isOverlay = mode === 'Overlay3D';
    sceneStack.style.flexDirection = isRow ? 'row' : 'column';
    sceneStack.style.flexWrap = isRow ? 'wrap' : 'nowrap';
    captionA.style.display = '';
    captionB.style.display = isOverlay ? 'none' : '';
    sceneAHost.style.display = '';
    sceneBHost.style.display = isOverlay ? 'none' : '';
    sceneAHost.style.width = isRow ? '50%' : '100%';
    sceneBHost.style.width = isRow ? '50%' : '100%';
    // order で A 側（キャプション＋シーン）を先に、B 側を後に置く
    captionA.style.order = '1'; sceneAHost.style.order = '2';
    captionB.style.order = '3'; sceneBHost.style.order = '4';
    // モード変更でサイズが変わるため Scenes を正寸へ校正する
    // シーンは mount 済みなので、次フレームで正寸へ校正させる
    requestAnimationFrame(() => {
      sceneAHost.dispatchEvent(new Event('resize'));
      sceneBHost.dispatchEvent(new Event('resize'));
    });
  };

  /* ---------------- 中央: 判定 / 分岐結果 ---------------- */
  const renderCenter = () => {
    // 3D シーン領域（scenePanel）は再描画対象外。判定パネルだけ差し替える。
    clear(centerBody);
    if (!outcome) {
      centerBody.append(h('div', { class: 'panel', text: '干渉を選択すると A/B が再計算されます。' }));
      return;
    }
    const cmp = outcome.comparison;

    centerBody.append(h('div', { class: 'panel' }, [
      h('h3', { text: '判定' }),
      h('div', { class: 'row' }, [
        h('span', {
          class: `chip ${cmp.verdict === 'DIFFERENCE' ? 'fail' : cmp.verdict === 'NO_DIFFERENCE' ? 'ok' : 'warn'}`,
          text: cmp.verdict,
        }),
        h('span', { class: 'small muted', text: `共通イベント ${cmp.sharedEventCount} / A=${outcome.baseline.result.trace.length} B=${outcome.variant.result.trace.length}` }),
      ]),
      h('p', { class: 'small', text: cmp.firstDivergence.description || '差分なし（NO_DIFFERENCE）' }),
      h('p', { class: 'small muted', text: cmp.terminalDiff }),
    ]));

    centerBody.append(h('div', { class: 'panel' }, [
      h('h3', { text: '影響部分グラフ' }),
      h('p', { class: 'small muted', text: `影響ノード ${cmp.affectedNodeIds.length} / 影響エッジ ${cmp.affectedEdgeIds.length}` }),
      h('div', { class: 'row' }, [
        ...cmp.affectedNodeIds.map((n) => h('span', { class: 'chip', text: n })),
        ...cmp.affectedEdgeIds.map((e) => h('span', { class: 'chip info', text: e })),
      ]),
    ]));

    if (cmp.propagationPath.length) {
      centerBody.append(h('div', { class: 'panel' }, [
        h('h3', { text: '伝播経路' }),
        h('div', { class: 'stack' }, cmp.propagationPath.map((p) => h('div', { class: 'small mono', text: p }))),
      ]));
    }
  };

  /* ---------------- 右: 因果説明 ---------------- */
  const renderRight = () => {
    clear(right);
    if (!outcome) { right.append(h('div', { class: 'panel', text: '因果説明は干渉適用後に表示されます。' })); return; }
    const cmp = outcome.comparison;
    const sections: [string, string[]][] = [
      ['Baseline 条件', ['同一ケースを出発点に A/B を独立実行', '同一シード / 同一規則表 / 同一モデル版']],
      ['介入', outcome.delta.rewrites.map((r) => r.reason)],
      ['Rule IDs', cmp.verdict === 'UNKNOWN' ? ['（未実行）'] : outcome.variant.result.firedRuleIds],
      ['First Divergence', [cmp.firstDivergence.description || '差分なし']],
      ['Propagation', cmp.propagationPath.slice(0, 6)],
      ['Blocking', cmp.blocking],
      ['Feedback', cmp.feedback],
      ['Retry', cmp.retry],
      ['Recovery', cmp.recovery],
      ['Compensation', cmp.compensation],
      ['Terminal Diff', [cmp.terminalDiff]],
      ['Assumptions', cmp.assumptions],
    ];
    for (const [title, items] of sections) {
      right.append(h('div', { class: 'panel' }, [
        h('h4', { class: 'small', style: 'margin:0 0 6px', text: title }),
        items.length
          ? h('div', { class: 'stack' }, items.map((i) => h('div', { class: 'causal-item', text: i })))
          : h('div', { class: 'small muted', text: '該当なし' }),
      ]));
    }
    if (outcome.delta.rewrites.length) {
      right.append(h('div', { class: 'panel' }, [
        h('h4', { class: 'small', style: 'margin:0 0 6px', text: 'Edge Rewrite（実配線）' }),
        h('div', { class: 'stack' }, outcome.delta.rewrites.flatMap((r) => [
          h('div', { class: 'small', text: `旧: ${r.removedEdgeIds.join(', ') || '—'}` }),
          ...r.addedEdges.map((e) => h('div', { class: 'small mono', text: `新: ${e.sourceId} → ${e.targetId} (${e.type})` })),
          h('div', { class: 'small muted', text: r.reason }),
        ])),
      ]));
    }
  };

  /* ---------------- FactGraph 不変の実測表示 ---------------- */
  const renderInvariant = () => {
    const host = document.getElementById('fact-invariant');
    if (!host || !outcome) return;
    clear(host);
    const same = outcome.factEdgeCountBefore === outcome.factEdgeCountAfter &&
      outcome.factEdgeIdsBefore.join(',') === outcome.factEdgeIdsAfter.join(',');
    host.append(
      h('div', { class: 'row' }, [
        h('span', { class: `chip ${same ? 'ok' : 'fail'}`, text: same ? 'UNCHANGED' : 'MUTATED' }),
        h('span', { class: 'small', text: `edges ${outcome.factEdgeCountBefore} → ${outcome.factEdgeCountAfter}` }),
      ]),
      h('div', { class: 'small muted', text: same ? '干渉は delta 内のみ。FactGraph の Edge ID 集合は実行前後で一致しています。' : 'FactGraph が変更されました（異常）。' }),
      h('div', { class: 'caption muted mono', text: `delta added nodes: ${outcome.delta.addedNodeIds.join(', ') || '—'}` }),
      h('div', { class: 'caption muted mono', text: `delta disabled nodes: ${outcome.delta.disabledNodeIds.join(', ') || '—'}` }),
      h('div', { class: 'caption muted mono', text: `delta disabled edges: ${outcome.delta.disabledEdgeIds.join(', ') || '—'}` }),
    );
  };

  /* ---------------- 実行 ---------------- */
  const run = () => {
    const caseId = store.state.activeCaseId;
    const ids = Array.from(selectedInterventions);
    outcome = ids.length ? runBranch(caseId, ids) : null;
    if (outcome) {
      const cmp = outcome.comparison;
      // A/B それぞれの Trace をそれぞれの 3D シーンへ駆動する
      sceneA.setTrace(outcome.baseline.result.trace, outcome.baseline.result.trace.length - 1);
      sceneB.setTrace(outcome.variant.result.trace, outcome.variant.result.trace.length - 1);
      // 差分以降の node/edge を B 側で強調（**再計算の結果**として表示）
      const divNodes = cmp.affectedNodeIds;
      const divEdges = cmp.affectedEdgeIds;
      sceneB.setDivergence(divNodes, divEdges);
      const st = document.getElementById('status-detail');
      if (st) st.textContent = `5D: verdict=${cmp.verdict} shared=${cmp.sharedEventCount} A=${outcome.baseline.result.trace.length} B=${outcome.variant.result.trace.length}`;
      clear(overlayA);
      overlayA.append(
        h('div', { class: 'row' }, [h('span', { text: 'A baseline' })]),
        h('div', { class: 'row' }, [h('span', { text: 'WebGL' }), h('span', { text: mountedA ? 'OK' : 'DEGRADED' })]),
        h('div', { class: 'row' }, [h('span', { text: 'events' }), h('span', { text: String(outcome.baseline.result.trace.length) })]),
      );
      clear(overlayB);
      overlayB.append(
        h('div', { class: 'row' }, [h('span', { text: 'B 干渉適用' })]),
        h('div', { class: 'row' }, [h('span', { text: 'WebGL' }), h('span', { text: mountedB ? 'OK' : 'DEGRADED' })]),
        h('div', { class: 'row' }, [h('span', { text: 'events' }), h('span', { text: String(outcome.variant.result.trace.length) })]),
        h('div', { class: 'row' }, [h('span', { text: '差分ノード' }), h('span', { text: String(divNodes.length) })]),
      );
    }
    renderCenter();
    renderRight();
    renderInvariant();
  };

  renderLeft();
  applyMode();
  renderCenter();
  renderRight();

  const unsub = store.subscribe((s) => {
    // 4D → 5D の受け渡し: 選択中の Case を基線にする
    if (s.activeCaseId && outcome && outcome.caseId !== s.activeCaseId) run();
  }, 'd5-lab');

  return () => { unsub(); sceneA.destroy(); sceneB.destroy(); };
}
