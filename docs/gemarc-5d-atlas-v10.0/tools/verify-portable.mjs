/**
 * ポータブル配信の機械検証（v10 forbidden_at_runtime / bundle_audit）。
 * 「ヒューリスティックで見回事」にしない。実測で判定する。
 */

import { readFile, stat } from 'node:fs/promises';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const files = ['index.html', 'dist/index.html'];

const RULES = [
  { id: 'no-remote-src', re: /(?:src|href)\s*=\s*["']https?:\/\/[^"']+/gi, msg: 'リモート URL の src/href がある' },
  { id: 'no-cdn-import', re: /import\s+[^;]*?from\s*["']https?:\/\//gi, msg: 'リモート ES import がある' },
  // 注意: graphology の `graph.import(other)` は図 API メソッドで ES 動的 import ではない。
  // 直前の `.` / 識別子文字が続くものは除外する（量具の偽陽性を防ぐ）。
  { id: 'no-dynamic-import', re: /(?<![.\w$])import\s*\(/g, msg: 'ES 動的 import() がある（file:// では不可）' },
  { id: 'no-es-module-script', re: /<script[^>]*\btype\s*=\s*["']module["']/gi, msg: 'type="module" の script がある（file:// では不可）' },
  { id: 'no-fetch-local-json', re: /\bfetch\s*\(\s*["'`](\.\/|\.\.\/|[A-Za-z0-9_\-]+\.json)/gi, msg: 'ローカル JSON の fetch がある' },
  { id: 'no-eval', re: /\beval\s*\(/g, msg: 'eval() がある' },
  { id: 'no-new-function', re: /\bnew\s+Function\s*\(/g, msg: 'new Function() がある' },
  { id: 'no-web-worker-file', re: /new\s+Worker\s*\(\s*["'`](?!blob:|data:)/g, msg: '外部 Worker ファイルを読み込んでいる' },
  { id: 'no-remote-font', re: /@import\s+url\(\s*["']?https?:/gi, msg: 'リモートフォント/スタイル import がある' },
];

let failed = 0;
let checked = 0;

for (const rel of files) {
  const abs = join(ROOT, rel);
  const st = await stat(abs).catch(() => null);
  if (!st) { console.log(`  [SKIP] ${rel} — 存在しない`); failed += 1; continue; }
  const text = await readFile(abs, 'utf8');
  checked += 1;
  console.log(`\n=== ${rel} (${(st.size / 1024).toFixed(1)} KB) ===`);

  for (const rule of RULES) {
    const hits = text.match(rule.re);
    if (hits) {
      failed += 1;
      const uniq = [...new Set(hits)].slice(0, 5);
      console.log(`  [FAIL] ${rule.id}: ${rule.msg}  → ${uniq.length} 件`);
      for (const u of uniq) console.log(`         ${u.slice(0, 110)}`);
    } else {
      console.log(`  [PASS] ${rule.id}`);
    }
  }

  // 必須構造
  const musts = [
    ['inline-script', /<script>/],
    ['inline-style', /<style>/],
    ['atlas-model-json', /id="atlas-model"/],
    ['app-root', /id="app"/],
  ];
  for (const [id, re] of musts) {
    if (re.test(text)) console.log(`  [PASS] ${id}`);
    else { failed += 1; console.log(`  [FAIL] ${id} — 必須要素がない`); }
  }
}

console.log('');
console.log(failed ? `RESULT: FAIL (${failed} 项)` : 'RESULT: PASS (ポータブル配信の禁令に違反なし)');
process.exit(failed ? 1 : 0);
