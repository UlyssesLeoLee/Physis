import { chromium } from 'playwright';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { createHash } from 'node:crypto';

const TARGET = pathToFileURL(join(process.cwd(), 'index.html')).href;
const browser = await chromium.launch({ channel: 'chrome', headless: true });
const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
page.on('pageerror', (e) => console.log('PAGEERROR:', String(e)));
page.on('console', (m) => { if (m.type() === 'error') console.log('CONSOLE-ERR:', m.text()); });
await page.goto(TARGET, { waitUntil: 'load' });

const nav = await page.$$('.dim-nav button');

// 干渉が効く Case（CS-0006 Timeout）へ 4D で切り替え
await nav[3].click();
await page.waitForTimeout(900);
await page.evaluate(() => {
  const sel = document.querySelector('.timeline-bar select');
  sel.value = 'CS-0006';
  sel.dispatchEvent(new Event('change', { bubbles: true }));
});
await page.waitForTimeout(900);
console.log('4D の Case:', await page.$eval('.timeline-bar select', (e) => e.value));

await nav[4].click();
await page.waitForTimeout(1500);

// 干渉 IV-0002（ChangeTimeout ND-0009 → 1000ms）を適用
await page.evaluate(() => {
  const input = document.querySelectorAll('.view[data-dim="5D"] input[type="checkbox"]')[1];
  input.checked = true;
  input.dispatchEvent(new Event('change', { bubbles: true }));
});
await page.waitForTimeout(1500);

/** A / B の canvas をラベルで特定して比較する */
const hashes = await page.evaluate(() => {
  const v = document.querySelector('.view[data-dim="5D"]');
  const hosts = Array.from(v.querySelectorAll('.view3d-canvas'));
  return hosts.map((h) => {
    const label = h.previousElementSibling?.textContent ?? '?';
    const c = h.querySelector('canvas');
    return { label, hasCanvas: !!c, w: c ? c.width : 0, h: c ? c.height : 0 };
  });
});
console.log('\n=== 5D シーン ===');
console.log(JSON.stringify(hashes, null, 2));

const shotHashOf = async (index) => {
  const els = await page.$$('.view[data-dim="5D"] .view3d-canvas canvas');
  if (!els[index]) return 'none';
  const buf = await els[index].screenshot();
  return createHash('sha256').update(buf).digest('hex').slice(0, 12);
};

const aHash = await shotHashOf(0);
const bHash = await shotHashOf(1);
console.log('\n=== 干渉適用（CS-0006 + IV-0002）===');
console.log('  A hash:', aHash);
console.log('  B hash:', bHash);
console.log('  →', aHash !== bHash && aHash !== 'none' ? 'A/B の描画が異なる OK' : '要調査');

console.log('\n=== 判定と因果 ===');
console.log(JSON.stringify(await page.evaluate(() => {
  const v = document.querySelector('.view[data-dim="5D"]');
  const chips = Array.from(v.querySelectorAll('.chip')).map((c) => c.textContent);
  return {
    status: document.getElementById('status-detail')?.textContent ?? '',
    chips: chips.slice(0, 10),
    hasFirstDivergence: v.innerText.includes('First Divergence'),
    divergenceText: (v.innerText.match(/First Divergence\n([^\n]*)/) || [])[1] ?? '(なし)',
  };
}), null, 2));

await browser.close();
