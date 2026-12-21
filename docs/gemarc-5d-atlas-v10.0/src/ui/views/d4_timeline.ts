/**
 * 4D — 同一 3D シーン上の論理時間イベント再生。
 *
 * **継承関係**: 4D は 3D の上に構築される。
 *   - 上半分は **3D シーンそのもの**（3D 次元と同一のコントローラ実装）
 *   - 下半分は論理時間タイムライン
 *   - 再生位置は 3D シーンのリング状態・辺の-accent に**即時反映**される
 *
 * v10 `4D.controls`: Play / Pause / StepForward / StepBack / Seek / Speed /
 *                     Reset / Snapshot / Replay / CaseSwitch
 * 9 種 Case（+ Combined）: Normal / Abnormal / Boundary / Concurrent / Delay /
 *                         Timeout / DuplicateDelivery / OutOfOrder /
 *                         FailurePropagation / Retry / Recovery / Compensation /
 *                         ResourceContention / Combined
 *
 * 重要: アニメーションは **Trace の表示**にすぎない。
 * 業務結果は (論理時間, シーケンス) で決まり、FPS には依存しない。
 */

import { MODEL } from '../../model/factory';
import { h, clear, store } from '../state';
import { allCases, ringStatesOf, runActiveCase, type RunOutcome } from '../../engine/runner';
import { Scene3D } from './scene3d';

export function mountTimeline4D(root: HTMLElement): () => void {
  clear(root);
  root.classList.add('flex-active');

  /* ---------- レイアウト: 3D シーン（上）+ タイムライン（下） ---------- */
  const sceneHost = h('div', { class: 'view3d-canvas', style: 'position:relative;flex:1 1 auto;min-height:0' });
  const sceneWrap = h('div', { style: 'display:flex;flex-direction:column;flex:1 1 auto;min-height:0' }, [sceneHost]);
  const timeline = h('div', { class: 'timeline', style: 'position:relative;left:auto;right:auto;bottom:auto' });
  const bar = h('div', { class: 'timeline-bar' });
  const traceHost = h('div', { class: 'timeline-track' });
  const body = h('div', { class: 'timeline-body' }, [traceHost]);
  timeline.append(bar, body);
  root.append(sceneWrap, timeline);

  const overlay = h('div', { class: 'view3d-overlay' });
  sceneHost.append(overlay);

  const scene = new Scene3D(sceneHost, { traceDriven: true });
  const mounted = scene.mount();
  scene.onPick = (kind, id) => {
    if (kind === 'node') store.select({ kind: 'node', id });
    else if (kind === 'edge') store.select({ kind: 'edge', id });
    else if (kind === 'port') store.select({ kind: 'port', id });
  };

  let outcome: RunOutcome | null = null;
  let playhead = 0;
  let playing = false;
  let speed = 1;
  let timer: number | null = null;
  const snapshots: { label: string; index: number; fingerprint: string }[] = [];

  /* ---------- コントロール ---------- */
  const caseSelect = h('select', { 'aria-label': 'Case 選択' }) as HTMLSelectElement;
  const caseOptions = new Map<string, HTMLOptionElement>();
  for (const c of allCases()) {
    const o = h('option', { value: c.id, text: `${c.id} ${c.kind} — ${c.name}` }) as HTMLOptionElement;
    caseOptions.set(c.id, o);
    caseSelect.append(o);
  }

  const renderControls = () => {
    clear(bar);
    bar.append(
      h('span', { class: 'tool-label', text: 'Case' }), caseSelect,
      h('div', { class: 'tool-sep' }),
      h('button', { class: 'tool', text: '◀◀', title: '先頭へ', onclick: () => seek(0) }),
      h('button', { class: 'tool', text: '◀', title: 'Step Back', onclick: () => step(-1) }),
      h('button', { class: 'tool', text: playing ? '⏸ Pause' : '▶ Play', title: '再生/停止', onclick: () => togglePlay() }),
      h('button', { class: 'tool', text: '▶', title: 'Step Forward', onclick: () => step(1) }),
      h('button', { class: 'tool', text: '▶▶', title: '末尾へ', onclick: () => seek(outcome?.result.trace.length ?? 0) }),
      h('div', { class: 'tool-sep' }),
      h('span', { class: 'tool-label', text: 'Speed' }),
      h('button', { class: 'tool', text: '0.5×', onclick: () => { speed = 0.5; renderControls(); } }),
      h('button', { class: 'tool', text: '1×', onclick: () => { speed = 1; renderControls(); } }),
      h('button', { class: 'tool', text: '2×', onclick: () => { speed = 2; renderControls(); } }),
      h('button', { class: 'tool', text: '4×', onclick: () => { speed = 4; renderControls(); } }),
      h('div', { class: 'tool-sep' }),
      h('button', { class: 'tool', text: '⭯ Reset', onclick: () => { playhead = 0; playing = false; stopTimer(); sync(); } }),
      h('button', { class: 'tool', text: '⭱ Snapshot', onclick: () => takeSnapshot() }),
      h('button', { class: 'tool', text: '⟳ Replay', onclick: () => { playhead = 0; playing = true; startTimer(); sync(); } }),
      h('div', { class: 'grow' }),
      h('span', { class: 'tool-label', id: 'tl-status', text: '' }),
    );
  };

  const renderTrace = () => {
    clear(traceHost);
    if (!outcome) return;
    const trace = outcome.result.trace;
    if (!trace.length) {
      traceHost.append(h('div', { class: 'small muted', text: 'この Case ではイベントが発生しませんでした。' }));
      return;
    }
    const maxT = Math.max(...trace.map((t) => t.logicalTime), 1);
    const totalW = Math.max(900, trace.length * 74);
    trace.forEach((t, i) => {
      const left = (t.logicalTime / maxT) * (totalW - 90);
      const ev = h('div', {
        class: 'timeline-event' + (i === playhead ? ' is-current' : ''),
        'data-state': t.nextState ?? 'Unknown',
        style: `left:${left}px;width:70px`,
        title: `#${t.sequence} t=${t.logicalTime}ms ${t.sourceNodeId ?? '—'}→${t.targetNodeId ?? '—'} (${t.previousState ?? '—'}→${t.nextState ?? '—'}) rule=${t.ruleId ?? 'none'}`,
        onclick: () => { playhead = i; sync(); },
      }, `${t.targetNodeId ?? '—'} ${t.nextState ?? ''}`);
      traceHost.append(ev);
    });
    const cur = trace[Math.min(playhead, trace.length - 1)];
    traceHost.append(h('div', { class: 'timeline-cursor', style: `left:${(cur?.logicalTime ?? 0) / maxT * (totalW - 90)}px` }));
    traceHost.style.width = `${totalW}px`;
  };

  const sync = () => {
    renderControls();
    renderTrace();
    if (outcome) {
      const states = ringStatesOf(outcome.result, playhead - 1);
      store.set({ ringStates: states, playhead, playing });
      // 3D シーンを Trace で駆動（リング状態 + 辺 accent）
      scene.setTrace(outcome.result.trace, playhead - 1);
      scene.setRingStates(states);
      const st = document.getElementById('tl-status');
      if (st) {
        st.textContent = `t=${outcome.result.logicalTime}ms  event ${playhead}/${outcome.result.trace.length}  fingerprint=${outcome.fingerprint}  ${outcome.result.completed ? 'PASS' : 'FAIL'}`;
      }
      const cur = outcome.result.trace[Math.min(playhead, outcome.result.trace.length - 1)];
      clear(overlay);
      overlay.append(
        h('div', { class: 'row' }, [h('span', { text: '4D = 3D シーン + 論理時間' })]),
        h('div', { class: 'row' }, [h('span', { text: 'Case' }), h('span', { text: outcome.caseId })]),
        h('div', { class: 'row' }, [h('span', { text: 'WebGL' }), h('span', { text: mounted ? 'OK' : 'DEGRADED' })]),
        h('div', { class: 'row' }, [h('span', { text: '現在イベント' }), h('span', { text: cur ? `${cur.sourceNodeId ?? '—'}→${cur.targetNodeId ?? '—'}` : '—' })]),
        h('div', { class: 'row' }, [h('span', { text: '状態遷移' }), h('span', { text: cur ? `${cur.previousState ?? '—'}→${cur.nextState ?? '—'}` : '—' })]),
        h('div', { class: 'row' }, [h('span', { text: '規則' }), h('span', { text: cur?.ruleId ?? '—' })]),
      );
    }
  };

  const execute = () => {
    const caseId = store.state.activeCaseId;
    outcome = runActiveCase(caseId);
    playhead = 0;
    store.set({ traces: new Map(store.state.traces).set(caseId, outcome.result.trace) });
    sync();
  };

  const step = (d: number) => {
    if (!outcome) return;
    playhead = Math.max(0, Math.min(outcome.result.trace.length - 1, playhead + d));
    sync();
  };
  const seek = (i: number) => {
    if (!outcome) return;
    playhead = Math.max(0, Math.min(outcome.result.trace.length, i));
    sync();
  };
  const togglePlay = () => {
    playing = !playing;
    if (playing) startTimer(); else stopTimer();
    sync();
  };
  const startTimer = () => {
    stopTimer();
    timer = window.setInterval(() => {
      if (!outcome) return;
      if (playhead >= outcome.result.trace.length - 1) { playing = false; stopTimer(); sync(); return; }
      playhead += 1;
      sync();
    }, Math.max(60, 420 / speed));
  };
  const stopTimer = () => { if (timer !== null) { clearInterval(timer); timer = null; } };
  const takeSnapshot = () => {
    if (!outcome) return;
    snapshots.push({ label: `snap-${snapshots.length + 1}`, index: playhead, fingerprint: outcome.fingerprint });
    const st = document.getElementById('tl-status');
    if (st) st.textContent = `Snapshot ${snapshots.length} 記録 (index=${playhead}, fp=${outcome.fingerprint})`;
  };

  caseSelect.addEventListener('change', () => {
    // Case 選択は継承チェーンに記録され、5D の基線ケースへ引き継がれる。
    store.select({ kind: 'case', id: caseSelect.value });
    execute();
  });

  renderControls();
  caseSelect.value = store.state.activeCaseId;
  execute();

  /* ---------- 継承: 3D で選んだノードから Case を絞る ---------- */
  const unsub = store.subscribe((s) => {
    if (s.activeCaseId !== caseSelect.value) {
      caseSelect.value = s.activeCaseId;
      execute();
    }
    // 3D → 4D の受け渡し: フォーカス先ノードと関係する Case を「関連」として提示
    const related = s.focus.caseIds;
    if (related.length) {
      for (const [id, opt] of caseOptions) {
        opt.textContent = (related.includes(id) ? '★ ' : '') + opt.textContent?.replace(/^★\s*/, '');
      }
    }
  }, 'd4-timeline');

  return () => { unsub(); stopTimer(); scene.destroy(); };
}
