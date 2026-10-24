/**
 * ビルド: src/ → 単一インライン index.html（file:// でダブルクリック可）
 *
 * v10 `portable_html_delivery` の禁令:
 *   - 実行時 CDN なし
 *   - ローカル JSON の fetch なし
 *   - file:// ES module import なし
 *   - 動的 Worker ファイル読み込みの強制なし
 *   - 任意 eval なし
 *   - 外部サービス起動の要求なし
 *
 * 手法: esbuild で IIFE（classic script）へバンドルし、CSS/JS/データを
 *       すべてインライン化する。Three.js / Konva.js / graphology は
 *       いずれも MIT ライセンスで再配布可能。
 */

import { build } from 'esbuild';
import { readFile, writeFile, mkdir, cp } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const SRC = join(ROOT, 'src');
const OUT_INDEX = join(ROOT, 'index.html');
const DIST = join(ROOT, 'dist');

const t0 = Date.now();

/* ---------- 1. JS バンドル（IIFE） ---------- */
const jsResult = await build({
  entryPoints: [join(SRC, 'main.ts')],
  bundle: true,
  format: 'iife',
  target: ['es2020'],
  platform: 'browser',
  write: false,
  minify: true,
  legalComments: 'none',
  sourcemap: false,
  define: { 'process.env.NODE_ENV': '"production"' },
  logLevel: 'warning',
});

const js = jsResult.outputFiles.find((f) => f.path.endsWith('.js'))?.text
  ?? jsResult.outputFiles[0]?.text
  ?? '';

/* ---------- 1b. CSS バンドル（別エントリ） ---------- */
const cssResult = await build({
  entryPoints: [join(SRC, 'styles.css')],
  bundle: true,
  minify: true,
  write: false,
  loader: { '.css': 'css' },
  logLevel: 'warning',
});
const css = cssResult.outputFiles.find((f) => f.path.endsWith('.css'))?.text
  ?? cssResult.outputFiles[0]?.text
  ?? '';

/* ---------- 2. モデルデータを生成してインライン ---------- */
const { MODEL_JSON } = await import('./gen-models.mjs');

/* ---------- 3. HTML 生成 ---------- */
const html = `<!doctype html>
<html lang="ja">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Universal GemArc 5D Design Atlas v10.0</title>
<meta name="description" content="Universal GemArc 5D Design Atlas v10.0 — 1D/2D/3D/4D/5D + Konva プロトタイプを一体化したオフライン用設計図集">
<style>
${css}
</style>
</head>
<body>
<div id="app"></div>
<noscript>本アトラスは JavaScript が必要です。</noscript>
<script type="application/json" id="atlas-model">${MODEL_JSON}</script>
<script>
${js}
</script>
</body>
</html>
`;

/* ---------- 4. 出力 ---------- */
await writeFile(OUT_INDEX, html, 'utf8');
await mkdir(DIST, { recursive: true });
await writeFile(join(DIST, 'index.html'), html, 'utf8');

// 静的配信用の兄弟ファイル（存在時のみコピー）
if (existsSync(join(ROOT, 'models'))) {
  await cp(join(ROOT, 'models'), join(DIST, 'models'), { recursive: true });
}

const kb = (n) => `${(n / 1024).toFixed(1)} KB`;
console.log(`[build] index.html        ${kb(Buffer.byteLength(html))}`);
console.log(`[build]   js (inline)     ${kb(Buffer.byteLength(js))}`);
console.log(`[build]   css (inline)     ${kb(Buffer.byteLength(css))}`);
console.log(`[build]   model (inline)   ${kb(Buffer.byteLength(MODEL_JSON))}`);
console.log(`[build] dist/index.html   written`);
console.log(`[build] elapsed ${((Date.now() - t0) / 1000).toFixed(1)}s`);

export { html, js, css };
