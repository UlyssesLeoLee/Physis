#!/usr/bin/env node
/**
 * verify-atlas.mjs — Universal GemArc 5D Design Atlas v9.0 交付自检
 *
 * 存在理由：本次审核发现 QA_FINAL.md 的分区条数与实际文件不符（总数恰好对、分布错）。
 * 这类"报告与事实脱钩"靠人工复算必然复发，故固化为可复跑脚本。
 *
 * 校验项：
 *   C1  index.html 内所有 .md 链接的目标文件可达
 *   C2  checklist.md 各区「必須/推奨」条数 == QA_FINAL.md §4 表声称值
 *   C3  QA_FINAL.md §1.1 表中的字节数 == 磁盘实测字节数
 *   C4  关键守门关键词在 D 文档中的实际落点存在
 *   C5  index.html 无外部资源引用（离线核要求）
 *
 * 用法：node tools/verify-atlas.mjs
 * 退出码：0 = 全通过；1 = 存在失配（逐条打印）
 */

import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join, relative, dirname, extname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const MUST = '必須'; // checklist.md 使用的日文汉字标签
const REC = '推奨';  // 同上

const failures = [];
const notes = [];
const fail = (id, msg) => failures.push(`[${id}] ${msg}`);
const ok = (id, msg) => notes.push(`[${id}] ${msg}`);

function walk(dir) {
  const out = [];
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) {
      if (name === 'archive' || name === 'node_modules') continue;
      out.push(...walk(p));
    } else out.push(p);
  }
  return out;
}

const files = walk(ROOT);
const read = (rel) => readFileSync(join(ROOT, rel), 'utf8');

/* ---------- C1: index.html 链接可达 ---------- */
{
  const html = read('index.html');
  const links = [...html.matchAll(/href="([^"]+\.md)"/g)].map((m) => m[1]);
  const missing = links.filter((l) => !files.some((f) => relative(ROOT, f).replace(/\\/g, '/') === l));
  if (missing.length) fail('C1', `链接目标缺失: ${[...new Set(missing)].join(', ')}`);
  else ok('C1', `index.html ${links.length} 条 .md 链接全部可达`);
}

/* ---------- C2: checklist 条数 == QA §4 声称 ---------- */
{
  const lines = read('checklist.md').split(/\r?\n/);
  const tally = {};
  let section = null;
  for (const l of lines) {
    const h = l.match(/^##\s+([A-G])\./);
    if (h) { section = h[1]; tally[section] ??= { must: 0, rec: 0 }; continue; }
    const b = l.match(/^\s*-\s\[ \]\s+\*\*(.+?)\*\*/);
    if (b && section) {
      if (b[1] === MUST) tally[section].must += 1;
      else if (b[1] === REC) tally[section].rec += 1;
    }
  }
  const qa = read('QA_FINAL.md');
  const claims = {};
  for (const m of qa.matchAll(/\|\s*(A|B|C|D|E|F|G)[^|]*\|\s*(\d+)\s*\|\s*(\d+)\s*\|/g)) {
    claims[m[1]] = { must: Number(m[2]), pass: Number(m[3]) };
  }
  let total = 0;
  for (const [sec, v] of Object.entries(tally)) {
    total += v.must;
    const c = claims[sec];
    if (!c) { fail('C2', `QA §4 缺少区 ${sec} 的声称行`); continue; }
    if (c.must !== v.must) fail('C2', `区 ${sec}: 实测必备 ${v.must} != QA 声称 ${c.must}`);
    if (c.pass !== v.must) fail('C2', `区 ${sec}: QA 声称通过 ${c.pass} != 实测 ${v.must}`);
  }
  const claimedTotal = Number((qa.match(/\*\*合计\*\*\s*\|\s*\*\*(\d+)\*\*/) || [])[1] ?? NaN);
  if (claimedTotal !== total) fail('C2', `合计: 实测 ${total} != QA 声称 ${claimedTotal}`);
  else ok('C2', `checklist 必备条数 ${total} 与 QA §4 逐区一致`);
}

/* ---------- C3: QA §1.1 字节 == 实测 ---------- */
{
  const qa = read('QA_FINAL.md');
  let checked = 0;
  for (const m of qa.matchAll(/\|\s*`([^`]+)`\s*\|\s*([\d\s\u00A0]+)\s*\|\s*(\d+)\s*\|/g)) {
    const rel = m[1];
    const claimed = Number(m[2].replace(/[\s\u00A0]/g, ''));
    const abs = join(ROOT, rel);
    let actual = null;
    try { actual = statSync(abs).size; } catch { /* 目录或不存在 */ }
    if (actual === null) continue;
    checked += 1;
    if (actual !== claimed) fail('C3', `${rel}: QA 声称 ${claimed} B != 实测 ${actual} B`);
  }
  if (checked === 0) fail('C3', '未能在 QA §1.1 表中匹配到任何文件行（表结构已变？）');
  else ok('C3', `QA §1.1 字节数与磁盘一致（核对 ${checked} 个文件）`);
}

/* ---------- C4: 守门关键词落点 ---------- */
{
  const expect = [
    ['D2-data.md', 'Work'],
    ['D2-data.md', 'Transaction'],
    ['D2-data.md', 'Master'],
    ['D1-domain.md', 'Domain Lead'],
    ['D1-domain.md', 'SRE Lead'],
    ['D1-domain.md', 'US-'],
    ['D4-deployment.md', 'envoy'],
    ['D4-deployment.md', 'nginx'],
    ['D5-debug.md', 'LNK1104'],
    ['D5-debug.md', 'SilentlyContinue'],
    ['D5-debug.md', 'NO DATA'],
    ['D5-debug.md', 'notmatch'],
  ];
  const absent = expect.filter(([f, k]) => !read(f).includes(k)).map(([f, k]) => `${f}:${k}`);
  if (absent.length) fail('C4', `守门关键词缺失 -> ${absent.join(', ')}`);
  else ok('C4', `${expect.length} 个守门关键词落点全部存在`);
}

/* ---------- C5: index.html 离线核 ---------- */
{
  const html = read('index.html');
  const remote = [...html.matchAll(/(?:src|href)="(https?:)?\/\/[^"]+"/g)].map((m) => m[0]);
  if (remote.length) fail('C5', `index.html 含外部资源引用: ${remote.join(', ')}`);
  else ok('C5', 'index.html 无外部资源引用（离线核成立）');
}

/* ---------- 输出 ---------- */
const filesOut = files
  .map((f) => relative(ROOT, f).replace(/\\/g, '/'))
  .sort()
  .map((rel) => {
    const b = statSync(join(ROOT, rel)).size;
    const l = readFileSync(join(ROOT, rel), 'utf8').split(/\r?\n/).length;
    return `  ${rel.padEnd(40)} ${String(b).padStart(7)} B  ${String(l).padStart(4)} L`;
  });

console.log('=== 5D Atlas v9.0 交付自检 ===');
console.log(filesOut.join('\n'));
console.log('');
for (const n of notes) console.log('  PASS  ' + n);
for (const f of failures) console.log('  FAIL  ' + f);
console.log('');
console.log(failures.length ? `RESULT: FAIL (${failures.length} 项失配)` : 'RESULT: PASS (全部校验通过)');
process.exit(failures.length ? 1 : 0);
