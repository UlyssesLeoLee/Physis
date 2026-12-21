/**
 * エントリポイント。file:// で直接開いても動く（モジュール import なし・CDN なし）。
 */

import { bootstrap } from './ui/shell';

function start(): void {
  const root = document.getElementById('app');
  if (!root) throw new Error('#app not found');
  bootstrap(root);
}

if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', start);
} else {
  start();
}
