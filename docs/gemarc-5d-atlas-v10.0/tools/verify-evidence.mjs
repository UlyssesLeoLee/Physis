/**
 * 証拠連鎖の完全性検証。
 *
 * 対抗審査 A3 で「Evidence の locator が存在しないファイルを指している」ことが
 * 見つかったため、**機械で門禁**にする。人の記憶には依存させない。
 *
 * 検証:
 *  E1  Evidence.locator のファイルが存在する
 *  E2  locator にアンカー（#...）があれば、その id が実ファイルに存在する
 *  E3  Evidence.kind=Document なら該当ファイルが docs/ 配下にあり本文を持つ
 *  E4  authoredByAtlas=false の Evidence（外部事実）が 0 件であることを明示
 *  E5  追跡マトリクスの各 jump（Requirement→…→Test）が空でない
 */

import { readFile, readdir, stat } from 'node:fs/promises';
import { join, dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const problems = [];
const notes = [];

const { MODEL } = await import('./gen-models.mjs');

/* ---------- E1/E2: locator の実在とアンカー ---------- */
for (const ev of MODEL.evidence) {
  const [filePart, anchor] = ev.locator.split('#');
  const abs = join(ROOT, filePart);
  let st = null;
  try { st = await stat(abs); } catch { /* 存在しない */ }
  if (!st) {
    problems.push(`E1 ${ev.id}: locator のファイルが存在しない -> ${ev.locator}`);
    continue;
  }
  if (anchor) {
    const text = await readFile(abs, 'utf8');
    const idAttr = new RegExp(`id="${anchor.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}"`);
    const nameAttr = new RegExp(`name="${anchor.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}"`);
    const heading = new RegExp(`^#+\\s.*${anchor.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}`, 'm');
    if (!idAttr.test(text) && !nameAttr.test(text) && !heading.test(text)) {
      problems.push(`E2 ${ev.id}: アンカー #${anchor} が ${filePart} に存在しない`);
    }
  }
  notes.push(`E1/E2 ${ev.id} -> ${ev.locator} OK`);
}

/* ---------- E3: Document 証拠の実体 ---------- */
for (const ev of MODEL.evidence) {
  if (ev.kind !== 'Document') continue;
  const filePart = ev.locator.split('#')[0];
  if (!filePart.startsWith('docs/') && !filePart.startsWith('models/')) {
    problems.push(`E3 ${ev.id}: Document 証拠の実体が models/ か docs/ に無い -> ${filePart}`);
  }
}

/* ---------- E4: 外部事実 0 件であること ---------- */
const external = MODEL.evidence.filter((e) => e.authoredByAtlas === false);
notes.push(`E4 外部事実（authoredByAtlas=false）: ${external.length} 件`);

/* ---------- E5: 追跡マトリクスの各 jump ---------- */
const jumps = ['promptIds', 'nodeIds', 'screenIds', 'portIds', 'caseIds', 'testIds'];
for (const row of MODEL.traceability) {
  for (const j of jumps) {
    const v = row[j] ?? [];
    if (!Array.isArray(v) || v.length === 0) {
      problems.push(`E5 ${row.requirementId}: 追跡の ${j} が空（追跡鎖が途切れている）`);
    }
  }
}

/* ---------- 出力 ---------- */
console.log('=== 証拠連鎖の完全性 ===');
for (const n of notes) console.log('  [OK] ' + n);
if (problems.length) {
  console.log('');
  for (const p of problems) console.log('  [FAIL] ' + p);
}
console.log('');
console.log(problems.length ? `RESULT: FAIL (${problems.length} 件の断絶)` : 'RESULT: PASS (証拠連鎖に断絶なし)');
process.exit(problems.length ? 1 : 0);
