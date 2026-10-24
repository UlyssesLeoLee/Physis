/**
 * `$$` 整合性の門禁。
 *
 * なぜ門禁にするか:
 *   String.prototype.replace の**置換文字列**では `$$` は「字面の $」を表す。
 *   したがって `page.$$(...)` を含むコードを replace で書くと `page.$(...)` に退化し、
 *   単要素クエリになって `nav[0]` が undefined になる等の**実害**が出る。
 *   この事故は実際に 3 度発生しているため、目視ではなく機械で防ぐ。
 *
 * 判定は構文ではなく**文脈**で行う:
 *   - `const X = await page.$(...)` で 後続が `X.length` / `X[i]` → `$$` が正解
 *   - `page.$eval(sel, cb)` で cb が `.length` / `.map` / `.filter` を使う → `$$eval` が正解
 *   - `page.$eval(sel, cb)` で cb が `textContent` 等を返す → 単要素で正しい
 *
 * 終了コード: 0 = 問題なし / 1 = 退化を検出（修正を要求）
 */

import { readdir, readFile, writeFile, stat } from 'node:fs/promises';
import { join, relative } from 'node:path';

const ROOT = process.cwd();
const FIX = process.argv.includes('--fix');

async function walk(dir) {
  const out = [];
  for (const name of await readdir(dir)) {
    if (['node_modules', '.git', 'dist', '.build-tests'].includes(name)) continue;
    const p = join(dir, name);
    const s = await stat(p);
    if (s.isDirectory()) out.push(...await walk(p));
    else if (/\.(ts|mjs|js)$/.test(name)) out.push(p);
  }
  return out;
}

const files = await walk(ROOT);
const problems = [];
const notes = [];
const changed = [];

for (const f of files) {
  const t = await readFile(f, 'utf8');
  const rel = relative(ROOT, f);
  let out = t;

  // --- 規則 1: page.$('...') の束縛が配列前提か ---
  for (const m of t.matchAll(/const (\w+)\s*=\s*await page\.\$\('([^']+)'\);/g)) {
    const v = m[1];
    const arrayUse = new RegExp(`\\b${v}\\.length|\\b${v}\\[`).test(t);
    const handleUse = new RegExp(`\\b${v}\\.(click|fill|selectOption|check|uncheck|type|press)\\b`).test(t);
    if (arrayUse && !handleUse) {
      const from = m[0];
      const to = from.split('page.$(').join('page.$$(');
      out = out.split(from).join(to);
      problems.push(`${rel}: \`${v}\` は配列前提だが page.$() → page.$$() が必要`);
      changed.push(rel);
    }
  }

  // --- 規則 2: page.$eval / page.$$eval の意味 ---
  // 判定は**無歧義**な手がかりだけを使う:
  //   .textContent / .innerText / .innerHTML … NodeList には無い → 必ず単一要素
  //   .map / .filter / .forEach / .some / .every … 配列にしか無い → 必ず複数要素
  //   .length のみ … 単一要素にも複数要素にも存在しうる → **自動判定せず報告のみ**
  for (const m of t.matchAll(/page\.(\$\$?)eval\('([^']+)', \((\w+)\) => ([^)\n]*)\);/g)) {
    const body = m[4];
    const want = m[1] === '$$' ? 'multi' : 'single';
    let actual = want;
    if (/\.(textContent|innerText|innerHTML)\b/.test(body)) actual = 'single';
    else if (/\.(map|filter|forEach|some|every)\s*\(/.test(body)) actual = 'multi';
    else if (/\.length\b/.test(body)) {
      // **自動修正しない。** パラメータ名の単数/複数だけでは判定があいまいで
      // （単数パラメータは複数要素文脈でも頻出する）、誤った自動修正は
      // 正しく動くコード相亲しを壊す。ここでは報告のみとする。
      notes.push(`${rel}: page.${m[1]}eval('${m[2]}', (${m[3]}) => …).length — 単一/複数の自動判定はしない（誤検出防止のため報告のみ）`);
      continue;
    }
    if (actual !== want) {
      const from = m[0];
      const to = from.split(`page.${m[1]}eval(`).join(`page.${actual === 'multi' ? '$$' : '$'}eval(`);
      out = out.split(from).join(to);
      problems.push(`${rel}: page.${m[1]}eval は ${actual} 要素の呼び出しだが ${want} になっている → page.${actual === 'multi' ? '$$' : '$'}eval が必要`);
      changed.push(rel);
    }
  }

  // --- 規則 3: 残留した二重ドル ---
  // 門禁スクリプト自身は正規表現リテラルを含むため自己検出から除外する。
  if (!rel.endsWith('verify-dollar-integrity.mjs')) {
    const stray = out.match(/\$\$\$\$/g);
    if (stray) {
      problems.push(`${rel}: '$$$$' という不正な並びがある（退化修復のETC）`);
    }
  }

  if (out !== t) {
    await writeFile(f, out, 'utf8');
    console.log(`  ${FIX ? 'FIXED' : 'NEEDS-FIX'} ${rel}`);
  }
}

console.log('');
console.log('=== $$ 整合性 ===');
if (problems.length) {
  for (const p of problems) console.log('  [FAIL] ' + p);
} else {
  console.log('  [PASS] 退化なし');
}
console.log('');
console.log(problems.length
  ? `RESULT: FAIL (${problems.length} 件の退化)${FIX ? ' — --fix で修正済み' : ' — node tools/verify-dollar-integrity.mjs --fix で修正'}`
  : 'RESULT: PASS');
process.exit(problems.length && !FIX ? 1 : 0);
