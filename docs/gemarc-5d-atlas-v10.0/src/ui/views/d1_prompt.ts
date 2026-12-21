/**
 * 1D — Prompt ワークスペース。
 *
 * v10 `1D.actions` 全 7 項目:
 *   生成 / 編集 / 検証 / コピー / エクスポート / 版差分 / 証拠リンク
 *
 * 注意: 1D は「図」ではなく「プロンプト」であり、生成物であり、
 * 図（キャンバス/3D）とは別物として扱う。
 */

import { MODEL } from '../../model/factory';
import { h, clear, store } from '../state';

export function mountPrompt1D(root: HTMLElement): void {
  clear(root);

  const listPane = h('div', { class: 'panel', style: 'width:300px;flex:0 0 300px;overflow-y:auto' });
  const editorPane = h('div', { class: 'panel', style: 'flex:1 1 auto;display:flex;flex-direction:column;min-width:0' });
  root.append(listPane, editorPane);

  const state = { promptId: MODEL.prompts[0].id, draft: '' as string, dirty: false };

  const renderList = () => {
    clear(listPane);
    listPane.append(h('h3', { text: 'Prompt 一覧' }));
    const reqPane = h('div', { style: 'margin-bottom:12px' });
    reqPane.append(h('h4', { class: 'small muted', text: '要件から生成' }));
    for (const r of MODEL.requirements) {
      const existing = MODEL.prompts.find((p) => p.requirementIds.includes(r.id));
      reqPane.append(h('button', {
        class: 'list-row', 'aria-selected': String(existing?.id === state.promptId),
        onclick: () => {
          // 1D で要件を選んだ事実は継承チェーンに記録し、2D 以降へ引き継ぐ。
          store.select({ kind: 'requirement', id: r.id });
          if (existing) { state.promptId = existing.id; state.draft = ''; state.dirty = false; renderList(); renderEditor(); }
          else { generateFromRequirement(r.id); }
        },
      }, [
        h('span', { class: 'grow', text: `${r.id} ${r.intent.slice(0, 26)}…` }),
        h('span', { class: 'mono', text: existing ? existing.version : '新規' }),
      ]));
    }
    listPane.append(reqPane);
    listPane.append(h('h4', { class: 'small muted', text: '既存 Prompt' }));
    for (const p of MODEL.prompts) {
      listPane.append(h('button', {
        class: 'list-row', 'aria-selected': String(p.id === state.promptId),
        onclick: () => {
          // Prompt 選択も継承チェーンに記録する（2D の focus 派生に nodeEdgeIds を使う）。
          store.select({ kind: 'prompt', id: p.id });
          state.promptId = p.id; state.draft = ''; state.dirty = false; renderList(); renderEditor();
        },
      }, [
        h('span', { class: 'grow', text: `${p.id} ${p.objective.slice(0, 30)}…` }),
        h('span', { class: 'mono', text: p.version }),
      ]));
    }
  };

  const generateFromRequirement = (reqId: string) => {
    const r = MODEL.requirements.find((x) => x.id === reqId)!;
    const template = [
      `objective: ${r.intent}`,
      `requirementIds: [${r.id}]`,
      `inputs: (要決定 — 上流要件資料が無いため TBD)`,
      `constraints:`,
      ...r.nonGoals.map((ng) => `  - ${ng}`),
      `outputs: (要決定 — TBD)`,
      `acceptance:`,
      ...r.measurableAcceptance.map((a) => `  - ${a}`),
      `evidenceIds: [${r.evidenceIds.join(', ')}]`,
    ].join('\n');
    state.promptId = `PR-DRAFT-${reqId}`;
    state.draft = template;
    state.dirty = true;
    renderList();
    renderEditor();
  };

  const renderEditor = () => {
    clear(editorPane);
    const p = MODEL.prompts.find((x) => x.id === state.promptId);
    const isDraft = state.promptId.startsWith('PR-DRAFT-');

    editorPane.append(h('div', { class: 'row', style: 'margin-bottom:8px' }, [
      h('h3', { class: 'grow', text: isDraft ? `${state.promptId}（未保存ドラフト）` : `${p!.id} v${p!.version}` }),
      isDraft ? h('span', { class: 'chip warn', text: 'DRAFT' }) : h('span', { class: 'chip', text: 'Designed' }),
      state.dirty ? h('span', { class: 'chip warn', text: '未保存' }) : null,
    ]));

    const ta = h('textarea', {
      style: 'flex:1 1 auto;min-height:280px;font-family:var(--mono);font-size:12px',
      spellcheck: 'false',
    });
    ta.value = state.dirty ? state.draft : (p ? [
      `objective: ${p.objective}`,
      `requirementIds: [${p.requirementIds.join(', ')}]`,
      `nodeEdgeIds: [${p.nodeEdgeIds.join(', ')}]`,
      `caseIds: [${p.caseIds.join(', ')}]`,
      `inputs: ${p.inputs}`,
      `constraints:`, ...p.constraints.map((c) => `  - ${c}`),
      `outputs: ${p.outputs}`,
      `acceptance:`, ...p.acceptance.map((a) => `  - ${a}`),
      `evidenceIds: [${p.evidenceIds.join(', ')}]`,
    ].join('\n') : '');
    ta.addEventListener('input', () => { state.draft = ta.value; state.dirty = true; });
    editorPane.append(ta);

    // アクション行
    const actions = h('div', { class: 'row', style: 'margin-top:8px' }, [
      h('button', { class: 'btn', text: '検証', onclick: () => validate(ta.value) }),
      h('button', { class: 'btn', text: 'コピー', onclick: () => copy(ta.value) }),
      h('button', { class: 'btn', text: 'エクスポート(.md)', onclick: () => exportMd(p, ta.value) }),
      h('button', { class: 'btn', text: '版差分', onclick: () => showDiff(p, editorPane) }),
      h('button', { class: 'btn', text: '証拠リンク', onclick: () => showEvidence(p, editorPane) }),
    ]);
    editorPane.append(actions);

    const out = h('div', { class: 'panel', style: 'margin-top:8px;max-height:220px;overflow:auto' });
    editorPane.append(out);

    const validate = (text: string) => {
      clear(out);
      out.append(h('h4', { class: 'small', text: '検証結果' }));
      const checks: [string, boolean, string][] = [];
      checks.push(['objective が非空', /objective:\s*\S/.test(text), 'objective: に続けて内容が必要']);
      checks.push(['requirementIds が実在', (text.match(/REQ-\d+/g) ?? []).every((r) => MODEL.requirements.some((x) => x.id === r)), 'REQ-xxxx が要件一覧に存在するか']);
      const nd = text.match(/(ND|ED|PT)-\d+/g) ?? [];
      checks.push(['nodeEdgeIds が実在', nd.every((n) => MODEL.nodes.some((x) => x.id === n) || MODEL.edges.some((x) => x.id === n) || MODEL.ports.some((x) => x.id === n)), 'ND/ED/PT-xxxx がモデルに存在するか']);
      checks.push(['acceptance が 1 件以上', /acceptance:[\s\S]*?\n\s+-\s+\S/.test(text), '受入基準（測定可能）が 1 件以上必要']);
      const evIds = text.match(/EV-\d+/g) ?? [];
      checks.push(['evidenceIds が実在', evIds.every((e) => MODEL.evidence.some((x) => x.id === e)), 'EV-xxxx が証拠一覧に存在するか']);
      const undecided = /\bTBD\b/.test(text);
      checks.push(['未確定事項の明示', true, undecided ? 'TBD を含む — 欠落ではなく「未確定の明示」として扱います' : 'TBD なし']);
      for (const [label, pass, note] of checks) {
        out.append(h('div', { class: 'small' }, [
          h('span', { class: `chip ${pass ? 'ok' : 'fail'}`, text: pass ? 'PASS' : 'FAIL' }),
          h('span', { text: ' ' + label }),
          h('div', { class: 'muted caption', text: note }),
        ]));
      }
    };

    const copy = async (text: string) => {
      let ok = false;
      try {
        await navigator.clipboard.writeText(text);
        ok = true;
      } catch {
        // file:// では clipboard API が security error になることがある → 代替経路
        ta.focus(); ta.select();
        try { ok = document.execCommand('copy'); } catch { ok = false; }
      }
      clear(out);
      out.append(h('p', { class: 'small' }, [
        h('span', { class: `chip ${ok ? 'ok' : 'warn'}`, text: ok ? 'COPIED' : 'SELECTED' }),
        h('span', { text: ok ? ' クリップボードにコピーしました。' : ' 自動コピーが拒否されたため、テキストを選択状態にしてあります。Ctrl+C でコピーしてください。' }),
      ]));
    };

    const exportMd = (pr: typeof p, text: string) => {
      const body = `# ${pr?.id ?? state.promptId} — Prompt\n\n${text}\n`;
      const blob = new Blob([body], { type: 'text/markdown;charset=utf-8' });
      const url = URL.createObjectURL(blob);
      const a = h('a', { href: url, download: `${pr?.id ?? state.promptId}.md` });
      document.body.append(a);
      a.click();
      a.remove();
      setTimeout(() => URL.revokeObjectURL(url), 2000);
      clear(out);
      out.append(h('p', { class: 'small' }, [h('span', { class: 'chip ok', text: 'EXPORTED' }), h('span', { text: ` ${pr?.id ?? state.promptId}.md を書き出しました。` })]));
    };

    const showDiff = (pr: typeof p, host: HTMLElement) => {
      clear(out);
      out.append(h('h4', { class: 'small', text: '版差分' }));
      if (!pr) { out.append(h('p', { class: 'small muted', text: '保存済み Prompt がないため差分はありません。' })); return; }
      const revs = pr.revisions;
      for (let i = 1; i < revs.length; i++) {
        const a = revs[i - 1], b = revs[i];
        out.append(h('div', { class: 'small', style: 'margin-bottom:8px' }, [
          h('div', { class: 'mono caption', text: `${a.version} → ${b.version}  (${b.at})` }),
          h('div', { text: `objective: ${b.objective}` }),
          h('div', { class: 'muted', text: `note: ${b.note}` }),
        ]));
      }
    };

    const showEvidence = (pr: typeof p, host: HTMLElement) => {
      clear(out);
      out.append(h('h4', { class: 'small', text: '証拠リンク' }));
      const ids = pr?.evidenceIds ?? [];
      if (!ids.length) { out.append(h('p', { class: 'small muted', text: '紐づく証拠はありません。' })); return; }
      for (const id of ids) {
        const e = MODEL.evidence.find((x) => x.id === id);
        if (!e) continue;
        out.append(h('div', { class: 'small', style: 'margin-bottom:6px' }, [
          h('span', { class: 'mono', text: `${e.id} · ${e.kind}` }),
          h('div', { class: 'muted', text: e.locator }),
          h('div', { class: 'muted', text: `revision ${e.revision}` }),
          h('div', { class: 'muted', text: e.excerpt ?? '' }),
        ]));
      }
    };
  };

  renderList();
  renderEditor();
}
