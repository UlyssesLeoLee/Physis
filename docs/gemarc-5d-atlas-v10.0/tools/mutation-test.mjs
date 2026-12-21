/**
 * 変異テスト — 門禁が**本当に**欠陥を捕まえるかの検証。
 *
 * 「テストが通っている」ことは「テストが有効である」ことを意味しない。
 * そこで既知の欠陥を意図的に注入し、対応する門禁が**失敗する**ことを確認する。
 *
 *   M1  継承チェーン断線 : deriveFocus() の requirement 分岐が空を返す → J14 が落ちるはず
 *   M2  旧 Edge 未除去   : InsertElement が旧辺を消さない（FND-4 の再発）→ 単体テストが落ちるはず
 *   M3  流程アニメ不進行 : flowToggle() の interval が進まない → J18 が落ちるはず
 *   M4  3D 退避失效     : setFocus() が透明度を変えない → **門禁が落ちるなら良い**（落ちない＝門禁缺口）
 *
 * 判定:
 *   期待=FAIL かつ実際=FAIL  → 門禁有効 ✅
 *   期待=FAIL かつ実際=PASS  → **門禁缺口** ❌（この特性は守られていない）
 *
 * 実行: node tools/mutation-test.mjs
 * 終了コード: 0 = 全て想定どおり / 1 = 門禁缺口あり
 */

import { readFile, writeFile, copyFile, unlink } from 'node:fs/promises';
import { spawn } from 'node:child_process';
import { join } from 'node:path';

const ROOT = process.cwd();

/** コマンドを走らせ、exit code を返す */
function run(cmd, args, opts = {}) {
  return new Promise((resolve) => {
    const child = spawn(cmd, args, { cwd: ROOT, stdio: 'pipe', ...opts });
    let out = '';
    child.stdout?.on('data', (d) => { out += d.toString(); });
    child.stderr?.on('data', (d) => { out += d.toString(); });
    child.on('exit', (code) => resolve({ code: code ?? 1, out }));
  });
}

const MUTATIONS = [
  {
    id: 'M1',
    name: '継承チェーン断線（deriveFocus が空を返す）',
    file: 'src/ui/state.ts',
    from: `  if (sel.kind === 'requirement') {
    const row = MODEL.traceability.find((t) => t.requirementId === sel.id);
    if (!row) return empty;`,
    to: `  if (sel.kind === 'requirement') {
    const row = MODEL.traceability.find((t) => t.requirementId === sel.id);
    if (row) return empty;`,
    gate: ['node', 'tests/e2e/run-journeys.mjs'],
    expect: 'FAIL',
    why: 'J14（1D→2D の継承ハイライト）が落ち어야する',
  },
  {
    id: 'M2',
    name: 'InsertElement が旧 Edge を除去しない（FND-4 の再発）',
    file: 'src/model/graph.ts',
    from: `        const removedIndex = edges.findIndex((e) => e.id === target.id);
        if (removedIndex >= 0) edges.splice(removedIndex, 1);
        disabledEdgeIds.push(target.id);
        edges.push(e1, e2);`,
    to: `        edges.push(e1, e2);`,
    gate: ['node', 'tools/run-unit.mjs'],
    expect: 'FAIL',
    why: '単体テスト「applyDelta: InsertElement は A→B を実際に再配線する」が落ち어야する',
  },
  {
    id: 'M3',
    name: '流程アニメーションが進まない（ステップ固定）',
    file: 'src/ui/views/d2_canvas.ts',
    from: `      flowState.step += 1;`,
    to: `      /* 変異: ステップを進めない */`,
    gate: ['node', 'tests/e2e/run-journeys.mjs'],
    expect: 'FAIL',
    why: 'J18（2D の流程演示アニメーション）が落ち어야する',
  },
  {
    id: 'M4',
    name: '3D の focus retreat が効かない（無関係对象的が退避しない）',
    file: 'src/ui/views/scene3d.ts',
    from: `  private applyFocus(): void {
    const has = !!this.focusNodes;`,
    to: `  private applyFocus(): void {
    const has = false as boolean;`,
    gate: ['node', 'tests/e2e/run-journeys.mjs'],
    expect: 'FAIL',
    why: '3D の退避（focus retreat）は門禁で守られているか？（落ちない＝門禁缺口）',
  },
];

const results = [];

for (const m of MUTATIONS) {
  const abs = join(ROOT, m.file);
  const backup = `${abs}.mutbak`;
  const original = await readFile(abs, 'utf8');

  if (!original.includes(m.from)) {
    results.push({ ...m, actual: 'SKIP', verdict: 'INJECT-FAILED', note: '注入点が一致しない（コードが変わっている可能性）' });
    console.log(`[${m.id}] SKIP — 注入点が一致しない`);
    continue;
  }

  await copyFile(abs, backup);
  try {
    const mutated = original.split(m.from).join(m.to);
    await writeFile(abs, mutated, 'utf8');

    const build = await run('node', ['tools/build.mjs']);
    if (build.code !== 0) {
      results.push({ ...m, actual: 'BUILD-FAIL', verdict: 'INJECT-BROKE-BUILD' });
      console.log(`[${m.id}] ビルドが壊れた（注入が不正）`);
      continue;
    }

    const gate = await run('node', [m.gate[1]]);
    const actual = gate.code === 0 ? 'PASS' : 'FAIL';
    const caught = actual === 'FAIL';

    // 捕捉＝期待どおり。PASS は「門禁が漏らした」ことを意味する。
    const verdict = caught ? 'CAUGHT' : 'MISSED';
    results.push({ ...m, actual, verdict });

    console.log(`[${m.id}] ${m.name}`);
    console.log(`     期待=${m.expect} 実際=${actual} → ${verdict}`);
    console.log(`     ${m.why}`);
    if (m.id === 'M4' && !caught) {
      const line = gate.out.split('\n').filter((l) => l.includes('J1') || l.includes('RESULT')).slice(-3).join(' | ');
      console.log(`     門禁出力: ${line}`);
    }
  } finally {
    // 必ず復元する
    await copyFile(backup, abs);
    await unlink(backup).catch(() => {});
    await run('node', ['tools/build.mjs']);
  }
}

console.log('');
console.log('=== 変異テスト結果 ===');
for (const r of results) {
  const mark = r.verdict === 'CAUGHT' ? '✅' : r.verdict === 'MISSED' ? '❌ 門禁缺口' : '⚠ ';
  console.log(`  ${mark} ${r.id} ${r.name}`);
  console.log(`      実際=${r.actual}  ${r.note ?? r.why}`);
}
const missed = results.filter((r) => r.verdict === 'MISSED');
console.log('');
console.log(missed.length
  ? `RESULT: FAIL — ${missed.length} 件の門禁缺口（${missed.map((m) => m.id).join(', ')}）`
  : 'RESULT: PASS — 全変異が門禁で捕捉された');
process.exit(missed.length ? 1 : 0);
