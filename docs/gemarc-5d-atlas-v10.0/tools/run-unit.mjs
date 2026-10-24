/**
 * 単体テストランナー。
 * Node の strip-types は ESM の拡張子解決が厳しいため、
 * esbuild でテストをバンドルしてから node --test に渡す。
 * これにより「ブラウザで動くソース」と「テストが実行するソース」が同一になる。
 */

import { build } from 'esbuild';
import { readdir, mkdir, rm } from 'node:fs/promises';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawn } from 'node:child_process';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const TEST_DIR = join(ROOT, 'tests', 'unit');
const OUT = join(ROOT, '.build-tests');

await rm(OUT, { recursive: true, force: true });
await mkdir(OUT, { recursive: true });

const files = (await readdir(TEST_DIR)).filter((f) => f.endsWith('.test.ts'));
if (!files.length) {
  console.log('no test files');
  process.exit(0);
}

await build({
  entryPoints: files.map((f) => join(TEST_DIR, f)),
  outdir: OUT,
  outExtension: { '.js': '.mjs' },
  bundle: true,
  platform: 'node',
  format: 'esm',
  target: ['node20'],
  external: ['node:test', 'node:assert/strict'],
  // graphology には "exports" が無く Node ESM は CJS ビルドに解決する。
  // CJS ビルドは require('events') を使うため ESM バンドルで dynamic require エラーになる。
  // よって明示的に ESM ビルドへエイリアスする（ブラウザ bundle は module 欄を自動使用）。
  alias: {
    graphology: join(ROOT, 'node_modules', 'graphology', 'dist', 'graphology.esm.js'),
  },
  logLevel: 'warning',
});

const outFiles = (await readdir(OUT)).filter((f) => f.endsWith('.mjs'));
console.log(`[test] compiled ${outFiles.length} test file(s) -> .build-tests/`);

const child = spawn(process.execPath, ['--test', ...outFiles.map((f) => join(OUT, f))], {
  stdio: 'inherit',
  cwd: ROOT,
});
child.on('exit', (code) => process.exit(code ?? 1));
