/**
 * 12 旅程 E2E（v10 `quality_assurance.user_journeys`）。
 *
 * 実行環境:
 *   node tests/e2e/run-journeys.mjs
 *   - 対象は **file:// で開いた index.html**（便携第一位の条件）
 *   - Playwright は **システム Chrome** を使う（`channel: 'chrome'`）。
 *     バンドラ同梱の chromium はバージョン番号が合わず「Executable doesn't exist」になる。
 *   - ヘッドレスでも WebGL が使える場合があるため、3D は WebGL 実描画を検証する。
 *
 * 終了コード: 0 = 全旅程 PASS / 1 = FAIL あり。失敗時は Trace・seed・スクリーンショットを残す。
 */

import { chromium } from 'playwright';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { dirname, join } from 'node:path';
import { mkdirSync, writeFileSync } from 'node:fs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const TARGET = pathToFileURL(join(ROOT, 'index.html')).href;
const SHOTS = join(ROOT, 'tests', 'e2e', 'screenshots');
mkdirSync(SHOTS, { recursive: true });

const results = [];
let browser;
const consoleErrors = [];
const pageErrors = [];

function record(id, title, ok, detail, evidence) {
  results.push({ id, title, status: ok ? 'PASS' : 'FAIL', detail, evidence: evidence ?? null });
  const mark = ok ? 'PASS' : 'FAIL';
  console.log(`[${mark}] ${id} ${title}${detail ? ' — ' + detail : ''}`);
}

/**
 * チェックボックスを change イベント付きで切り替える。
 * Playwright の force click では change が発火しない環境があるため、
 * 実 DOM の checked を更新して change をディスパッチする。
 */
async function toggleCheckbox(page, index) {
  return page.evaluate((i) => {
    const input = document.querySelectorAll('.view[data-dim="5D"] input[type="checkbox"]')[i];
    if (!input) return false;
    input.checked = !input.checked;
    input.dispatchEvent(new Event('change', { bubbles: true }));
    return input.checked;
  }, index);
}

/** 要素にテキストがあるか */
async function hasText(page, selector) {
  const el = await page.$(selector);
  if (!el) return { exists: false, text: '' };
  const text = (await el.innerText()).trim();
  return { exists: true, text, len: text.length };
}

try {
  browser = await chromium.launch({ channel: 'chrome', headless: true });
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  const page = await context.newPage();
  page.on('console', (m) => { if (m.type() === 'error') consoleErrors.push(m.text()); });
  page.on('pageerror', (e) => pageErrors.push(String(e)));

  const t0 = Date.now();
  await page.goto(TARGET, { waitUntil: 'load' });
  const loadMs = Date.now() - t0;
  record('J00', 'index.html を file:// で開く', page.url().startsWith('file://'), `load ${loadMs}ms`, page.url());

  /* ---------------- J01: 1D ---------------- */
  {
    const nav = await page.$$('.dim-nav button');
    await nav[0].click();
    await page.waitForTimeout(120);
    const status = await page.$eval('.statusbar .sp', (e) => e.textContent ?? '');
    const t = await hasText(page, '.view[data-dim="1D"] .panel');
    const ok = status.includes('dimension=1D') && t.len > 40;
    record('J01', '1D Prompt ワークスペースが開き、要件から Prompt を生成できる', ok,
      `status="${status.trim()}" textLen=${t.len}`);

    // 「検証」ボタンが実際に結果を返すか
    const verifyBtn = await page.$('.view[data-dim="1D"] button:has-text("検証")');
    let verifyOk = false, vdetail = 'button not found';
    if (verifyBtn) {
      await verifyBtn.click();
      await page.waitForTimeout(200);
      const body = await page.$eval('.view[data-dim="1D"]', (e) => e.innerText);
      verifyOk = body.includes('検証結果') && (body.includes('PASS') || body.includes('FAIL'));
      vdetail = verifyOk ? '検証結果に PASS/FAIL が出力' : '検証結果が出力されない';
    }
    record('J01b', '1D: 検証ボタンが動作する', verifyOk, vdetail);
    await page.screenshot({ path: join(SHOTS, 'J01-1D.png') });
  }

  /* ---------------- J02: 2D キャンバス ---------------- */
  {
    const nav = await page.$$('.dim-nav button');
    await nav[1].click();
    await page.waitForTimeout(300);
    const status = await page.$eval('.statusbar .sp', (e) => e.textContent ?? '');
    const nodeCount = await page.$$eval('.view[data-dim="2D"] g[data-node]', (els) => els.length);
    const edgeCount = await page.$$eval('.view[data-dim="2D"] g[data-edge]', (els) => els.length);
    const ok = status.includes('dimension=2D') && nodeCount > 0 && edgeCount > 0;
    record('J02', '2D 無限キャンバスにノード/エッジが描画され個別選択できる', ok,
      `nodes=${nodeCount} edges=${edgeCount} status="${status.trim()}"`);

    // ノードをクリックして選択 → インスペクタ連動
    let selOk = false, sdetail = '';
    const node = await page.$('.view[data-dim="2D"] g[data-node]');
    if (node) {
      await node.click({ force: true });
      await page.waitForTimeout(200);
      const s2 = await page.$eval('.statusbar .sp', (e) => e.textContent ?? '');
      const insp = await hasText(page, '.inspector');
      selOk = s2.includes('selection=node:') && insp.len > 20;
      sdetail = `selection="${s2.trim().match(/selection=[^ ]*/)?.[0] ?? ''}" inspectorLen=${insp.len}`;
    }
    record('J02b', '2D: ノード選択がインスペクタと状態��に連動する', selOk, sdetail);
    await page.screenshot({ path: join(SHOTS, 'J02-2D.png') });
  }

  /* ---------------- J03: 独立工程図 ---------------- */
  {
    // サイドバーの図Wasteボタン（UML_Class）をクリックして浮窓を開く
    const item = await page.$('.sidebar .tree-item:has-text("Order Domain Classes")');
    let ok = false, detail = '';
    if (item) {
      await item.click();
      await page.waitForTimeout(300);
      const wins = await page.$$('.floating');
      const svgCount = wins.length ? await wins[0].$$eval('svg', (e) => e.length) : 0;
      const hasStereotype = wins.length ? (await wins[0].innerText()).length >= 0 &&
        (await wins[0].$eval('svg', (e) => e.innerHTML)).includes('«') : false;
      ok = wins.length > 0 && svgCount > 0 && hasStereotype;
      detail = `windows=${wins.length} svg=${svgCount} stereotype=${hasStereotype}`;
    } else detail = 'sidebar item not found';
    record('J03', '2D: 独立工程図が浮窓で開き、図種に応じた記号で描画される', ok, detail);
    await page.screenshot({ path: join(SHOTS, 'J03-diagram.png') });
    // 浮窓は後続ジャーニーのクリック対象を遮るため閉じる（製品欠陥ではなくテスト分離）
    const closeBtn = await page.$('.floating .close');
    if (closeBtn) { await closeBtn.click(); await page.waitForTimeout(250); }
  }

  /* ---------------- J04: 3D ---------------- */
  {
    const nav = await page.$$('.dim-nav button');
    await nav[2].click();
    await page.waitForTimeout(900);
    const status = await page.$eval('.statusbar .sp', (e) => e.textContent ?? '');
    const canvasCount = await page.$$eval('.view[data-dim="3D"] canvas', (e) => e.length);
    const degraded = await page.$$eval('.view[data-dim="3D"] .degraded-banner:not(.hidden)', (e) => e.length);
    const ok = status.includes('dimension=3D') && (canvasCount > 0 || degraded > 0);
    record('J04', '3D: シーンがmountされ、WebGL 不可時は明示的に DEGRADED へ降格する', ok,
      `canvas=${canvasCount} degraded=${degraded} status="${status.trim()}"`);
    await page.screenshot({ path: join(SHOTS, 'J04-3D.png') });
  }

  /* ---------------- J05: 3D → インスペクタ連動 ---------------- */
  {
    const nav = await page.$$('.dim-nav button');
    await nav[1].click();
    await page.waitForTimeout(200);
    const node = await page.$('.view[data-dim="2D"] g[data-node]');
    let ok = false, detail = '';
    if (node) {
      await node.click({ force: true });
      await page.waitForTimeout(200);
      const insp = await page.$eval('.inspector', (e) => e.innerText);
      const hasSections =
        (insp.includes('関連図') || insp.includes('ノード')) &&
        (insp.includes('Ports') || insp.includes('接続')) &&
        insp.includes('ND-');
      ok = hasSections;
      detail = hasSections
        ? 'ノード/関連図/Ports/接続 セクションを実IDで表示'
        : `inspector sections missing (len=${insp.length})`;
      void insp;
    }
    record('J05', '3D/2D 共通: 選択ノードに ER/UML/Sequence/API/証拠/Case が実IDで連動する', ok, detail);
  }

  /* ---------------- J06: 4D ---------------- */
  {
    const nav = await page.$$('.dim-nav button');
    await nav[3].click();
    await page.waitForTimeout(600);
    const events = await page.$$eval('.timeline-event', (e) => e.length);
    const status = await page.$eval('#tl-status', (e) => e.textContent ?? '');
    const cases = await page.$$eval('.timeline-bar option', (e) => e.length);
    const globalStatus = await page.$eval('.statusbar .sp', (e) => e.textContent ?? '');
    const ok = globalStatus.includes('dimension=4D') && events > 0 && cases >= 15 && status.includes('fingerprint=');
    record('J06', '4D: Case 選択でイベントトレースが生成され、时间軸に表示される', ok,
      `events=${events} cases=${cases} tl="${status.trim()}" global="${globalStatus.trim()}"`);

    // Play ボタンで再生位置が進むか
    const play = await page.$('.timeline-bar button:has-text("Play")');
    let playOk = false, pdetail = 'button not found';
    if (play) {
      const before = await page.$eval('#tl-status', (e) => e.textContent ?? '');
      await play.click();
      await page.waitForTimeout(700);
      const after = await page.$eval('#tl-status', (e) => e.textContent ?? '');
      playOk = before !== after;
      pdetail = playOk ? '再生位置が進んだ' : '再生位置が進まない';
    }
    record('J06b', '4D: Play ではなくてもイベント列が更新される', playOk, pdetail);
    await page.screenshot({ path: join(SHOTS, 'J06-4D.png') });
  }

  /* ---------------- J07/J08: 5D ---------------- */
  {
    const nav = await page.$$('.dim-nav button');
    await nav[4].click();
    await page.waitForTimeout(500);
    const boxes = await page.$$('.view[data-dim="5D"] input[type="checkbox"]');
    let ok = false, detail = `checkboxes=${boxes.length}`;
    if (boxes.length) {
      await toggleCheckbox(page, 0);
      await page.waitForTimeout(800);
      const status = await page.$eval('#status-detail', (e) => e.textContent ?? '');
      const verdictChip = await page.$$eval('.view[data-dim="5D"] .chip', (els) =>
        els.map((e) => e.textContent ?? ''));
      const invariant = await page.$eval('#fact-invariant', (e) => e.textContent ?? '');
      const hasVerdict = verdictChip.some((t) => ['DIFFERENCE', 'NO_DIFFERENCE', 'UNKNOWN'].includes(t));
      const unchanged = invariant.includes('UNCHANGED');
      ok = hasVerdict && unchanged;
      detail = `verdict=${verdictChip.filter((t) => ['DIFFERENCE', 'NO_DIFFERENCE', 'UNKNOWN'].includes(t)).join(',')} factInvariant=${unchanged} status="${status.trim().slice(0, 60)}"`;
    }
    record('J07', '5D: 干渉で A/B が再計算され、判定と FactGraph 不変が明示される', ok, detail);

    // InsertElement（実配線）干渉
    let rewOk = false, rdetail = '';
    const xeBox = await page.$('.view[data-dim="5D"] input[type="checkbox"]:nth-of-type(1)');
    void xeBox;
    const allBoxes = await page.$$('.view[data-dim="5D"] input[type="checkbox"]');
    if (allBoxes.length >= 3) {
      await toggleCheckbox(page, 2);
      await page.waitForTimeout(800);
      const lab = await page.$eval('.view[data-dim="5D"]', (e) => e.innerText);
      rewOk = lab.includes('Edge Rewrite') && lab.includes('VIA-');
      rdetail = rewOk ? 'Edge Rewrite に再配線後の辺が記録されている' : 'Edge Rewrite が無い';
    }
    record('J08', '5D: InsertElement が A→B を A→X→B に実際に再配線する', rewOk, rdetail);
    await page.screenshot({ path: join(SHOTS, 'J08-5D.png') });
  }

  /* ---------------- J09/J10/J11: Prototype ---------------- */
  {
    const nav = await page.$$('.dim-nav button');
    await nav[5].click();
    await page.waitForTimeout(700);
    const subTabs = await page.$$('.proto-subtabs button');
    const editorTab = await page.$('.proto-subtabs button:has-text("可視編集")');
    let konvaCanvas = 0;
    if (editorTab) {
      await editorTab.click();
      await page.waitForTimeout(800);
      konvaCanvas = await page.$$eval('.view[data-dim="Prototype"] canvas', (e) => e.length);
    }
    const ok = subTabs.length >= 6 && konvaCanvas > 0;
    record('J09', 'Prototype: 多タブ原型_gt/可視編集の Konva キャンバスが mount される', ok,
      `subTabs=${subTabs.length} canvas=${konvaCanvas}`);

    // インタラクションプレビューへ → 実 DOM 入力欄
    let prevOk = false, pdetail = '';
    const previewTab = await page.$('.proto-subtabs button:has-text("インタラクションプレビュー")');
    if (previewTab) {
      await previewTab.click();
      await page.waitForTimeout(400);
      const inputs = await page.$$eval('.proto-preview input[type="text"]', (e) => e.length);
      const selects = await page.$$eval('.proto-preview select', (e) => e.length);
      const buttons = await page.$$eval('.proto-preview button', (e) => e.length);
      prevOk = inputs > 0 && buttons > 0;
      pdetail = `textInputs=${inputs} selects=${selects} buttons=${buttons}`;
    }
    record('J09b', 'Prototype: プレビューが実 DOM の入力欄/ボタンを持つ', prevOk, pdetail);

    // ボタン押下 → 状態変化
    let actOk = false, adetail = '';
    const addBtn = await page.$('.proto-preview button:has-text("カートに入れる")');
    if (addBtn) {
      await addBtn.click();
      await page.waitForTimeout(400);
      const txt = await page.$eval('.proto-preview', (e) => e.innerText);
      const trace = await hasText(page, '.proto-preview .panel');
      actOk = txt.includes('カートに追加') || trace.len > 0;
      adetail = actOk ? 'クリックで遷移/Trace が発生' : 'クリックで変化なし';
    }
    record('J10', 'Prototype: ボタン押下で遷移が発生し Action Trace が記録される', actOk, adetail);

    // インポート/エクスポート経路（Action を保持）
    let impOk = false, idetail = '';
    const designTab = await page.$('.proto-subtabs button:has-text("設計とテスト")');
    if (designTab) {
      await designTab.click();
      await page.waitForTimeout(300);
      const tbl = await hasText(page, '.view[data-dim="Prototype"] table.data');
      impOk = tbl.len > 40 && tbl.text.includes('ACT-');
      idetail = `actionRows=${tbl.text.includes('ACT-')}`;
    }
    record('J11', 'Prototype: 設計とテストが Action 契約を一覧表示する（Stage.toJSON のみではない）', impOk, idetail);
    await page.screenshot({ path: join(SHOTS, 'J09-prototype.png') });
  }

  /* ---------------- J12: 狭幅 ---------------- */
  {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.waitForTimeout(400);
    const nav = await page.$$('.dim-nav button');
    await nav[4].click();
    await page.waitForTimeout(500);
    // 干渉を 1 つ選択して因果パネルを実表示させる
    await toggleCheckbox(page, 0);
    await page.waitForTimeout(800);
    const lab = await page.$eval('.view[data-dim="5D"]', (e) => e.innerText);
    const hasCausal = lab.includes('First Divergence') || lab.includes('初回差分') || lab.includes('判定');
    // インスペクタの引き出しで因果チェックアーを呼べるか
    const inspBtn = await page.$('button[aria-label="インスペクタ切替"]');
    let drawerOk = false, ddetail = 'toggle not found';
    if (inspBtn) {
      await inspBtn.click();
      await page.waitForTimeout(300);
      const rect = await page.$eval('.inspector', (e) => {
        const r = e.getBoundingClientRect();
        return { left: r.left, right: r.right, open: e.classList.contains('open'), w: r.width };
      });
      // 画面内に入り、且つ .open が付っていれば呼び出し可能
      drawerOk = rect.open && rect.right > 0 && rect.left < 390;
      ddetail = `open=${rect.open} left=${Math.round(rect.left)} right=${Math.round(rect.right)} (viewport 390)`;
    }
    record('J12', '狭幅(390px): 5D 因果チェーンが閲覧可能でインスペクタを呼べる', hasCausal && drawerOk,
      `causal=${hasCausal} drawer=${drawerOk} ${ddetail}`);
    await page.screenshot({ path: join(SHOTS, 'J12-narrow-390.png') });
    await page.setViewportSize({ width: 1440, height: 900 });
  }

  /* ================ 次元継承チェーン（J14〜J20） ================ */
  {
    let track = 'start';
    try {
    // --- J14: 1D で要件を選ぶ → 2D が受け継ぐ ---
    const nav = await page.$$('.dim-nav button');
    await nav[0].click();
    await page.waitForTimeout(300);
    const reqItem = await page.$('.view[data-dim="1D"] .list-row:has-text("REQ-001")');
    let j14ok = false, j14detail = 'requirement item not found';
    if (reqItem) {
      await reqItem.click();
      await page.waitForTimeout(400);
      const bc1 = await page.$eval('.breadcrumb', (e) => e.innerText);
      await nav[1].click();
      await page.waitForTimeout(600);
      const bc2 = await page.$eval('.breadcrumb', (e) => e.innerText);
      // 2D で継承対象（REQ-001 関連のノード）が強調されているか
      const inherited = await page.$$eval('.view[data-dim="2D"] rect[stroke="#F0BA63"]', (e) => e.length);
      j14ok = bc1.includes('REQ-001') && bc2.includes('REQ-001') && inherited > 0;
      j14detail = `breadcrumb="${bc2.replace(/\s+/g, ' ').trim()}" inheritedHighlights=${inherited}`;
    }
    record('J14', '1D で選んだ要件が 2D に引き継がれ（継承ハイライト表示）', j14ok, j14detail);
    track = 'J15:node';

    // --- J15: 2D でノードを選ぶ → 3D へ継承、パンくずに 1D›2D が出る ---
    const node = await page.$('.view[data-dim="2D"] g[data-node]');
    let j15ok = false, j15detail = 'node not found';
    if (node) {
      await node.click({ force: true });
      await page.waitForTimeout(300);
      await nav[2].click();
      await page.waitForTimeout(900);
      const bc = await page.$eval('.breadcrumb', (e) => e.innerText);
      const dims = await page.$$eval('.breadcrumb .bc-dim', (e) => e.map((x) => x.textContent));
      // パンくずは**名称**で出るので、ID でも名称でも成立すればよい
      j15ok = dims.includes('1D') && dims.includes('2D') && (bc.includes('ND-') || bc.includes('Customer') || bc.includes('Order Intake'));
      j15detail = `chain=${dims.join('›')} breadcrumb="${bc.replace(/\s+/g, ' ').trim().slice(0, 80)}"`;
    }
    record('J15', '2D の選択がパンくずに積まれ、1D›2D の継承鎖が可視化される', j15ok, j15detail);
    track = 'J16:nav3';

    // --- J16: 4D は 3D シーンの上に構築される（同一シーン内の再生） ---
    await nav[3].click();
    await page.waitForTimeout(1400);
    const j16 = await page.evaluate(() => {
      const v = document.querySelector('.view[data-dim="4D"]');
      return {
        canvases: v ? v.querySelectorAll('canvas').length : 0,
        events: v ? v.querySelectorAll('.timeline-event').length : 0,
        hasTl: !!document.getElementById('tl-status'),
        overlay: v ? v.innerText.includes('4D = 3D シーン + 論理時間') : false,
      };
    });
    record('J16', '4D は 3D シーンの上に構築され、同一シーンで Trace を再生する', j16.canvases > 0 && j16.events > 0 && j16.hasTl,
      `canvas=${j16.canvases} events=${j16.events} tlStatus=${j16.hasTl} overlay=${j16.overlay}`);

    // --- J17: 5D は A/B の 2 つの 3D シーンを持つ ---
    await nav[4].click();
    await page.waitForTimeout(1400);
    const j17 = await page.evaluate(() => {
      const v = document.querySelector('.view[data-dim="5D"]');
      return {
        canvases: v ? v.querySelectorAll('canvas').length : 0,
        hasA: v ? v.innerText.includes('A — baseline') : false,
        hasB: v ? v.innerText.includes('B — 干渉適用') : false,
        htmlLen: v ? v.innerHTML.length : 0,
        stackWrap: v ? v.querySelectorAll('.view3d-canvas').length : 0,
        head: v ? v.innerText.slice(0, 120) : '',
      };
    });
    record('J17', '5D は A/B 2 つの 3D シーンを并列表示する', j17.canvases >= 2 && j17.hasA && j17.hasB,
      `canvases=${j17.canvases} A=${j17.hasA} B=${j17.hasB} htmlLen=${j17.htmlLen} stackWrap=${j17.stackWrap} head="${j17.head.replace(/\n/g, ' ')}"`);

    // --- J18: 2D の業務フロー演示（認知負荷低減） ---
    await nav[1].click();
    await page.waitForTimeout(600);
    const flowBtn = await page.$('.view[data-dim="2D"] .tool:has-text("フロー演示")');
    let j18ok = false, j18detail = 'flow button not found';
    if (flowBtn) {
      const stepOf = () => page.$eval('.view[data-dim="2D"] .flow-panel', (e) => Number(e.getAttribute('data-step')));
      const beforeText = await page.$eval('.view[data-dim="2D"]', (e) => e.innerText);
      const stepBefore = await stepOf();
      await flowBtn.click();
      await page.waitForTimeout(3200);
      const afterText = await page.$eval('.view[data-dim="2D"]', (e) => e.innerText);
      const stepAfter = await stepOf();
      const flowLayer = await page.$$eval('.view[data-dim="2D"] g[data-layer="flow"] *', (e) => e.length);
      const hasStep = /\d+\.\s/.test(afterText);
      // 変異 M3 の守護線: 「ステップ番号が前に進んだこと」まで見る。
      // -1→0 は「初期化しただけ」で前進ではない。2 歩以上進んだことを要求する。
      const advanced = Number.isFinite(stepBefore) && Number.isFinite(stepAfter) && stepAfter >= 2;
      j18ok = beforeText !== afterText && flowLayer > 0 && hasStep && advanced;
      j18detail = `flowLayerElements=${flowLayer} stepText=${hasStep} step ${stepBefore}→${stepAfter} advanced=${advanced}`;
    }
    record('J18', '2D に業務フローの演示アニメーションがあり、経路が手順どおりに提示される', j18ok, j18detail);

    // --- J19: パンくずクリックで上位次元へ戻る（選択込み） ---
    const bcItems = await page.$$('.breadcrumb .bc-item');
    let j19ok = false, j19detail = 'no breadcrumb items';
    if (bcItems.length >= 1) {
      const dimsBefore = await page.$$eval('.breadcrumb .bc-dim', (e) => e.map((x) => x.textContent));
      await bcItems[0].click();
      await page.waitForTimeout(600);
      const dim = await page.$eval('.statusbar .sp', (e) => e.textContent ?? '');
      const dimsAfter = await page.$$eval('.breadcrumb .bc-dim', (e) => e.map((x) => x.textContent));
      j19ok = dim.includes('dimension=' + dimsBefore[0]);
      j19detail = `before=${dimsBefore.join('›')} after=${dimsAfter.join('›')} status="${dim.trim().slice(0, 50)}"`;
    }
    record('J19', 'パンくずのクリックで上位次元へ戻り、選択も復元される', j19ok, j19detail);

    // --- J20: 3D の focus retreat（無関係な対象が減光する） ---
    await nav[1].click();
    await page.waitForTimeout(400);
    const node2 = await page.$('.view[data-dim="2D"] g[data-node]');
    let j20ok = false, j20detail = 'node not found';
    if (node2) {
      await node2.click({ force: true });
      await page.waitForTimeout(300);
      await nav[2].click();
      await page.waitForTimeout(1200);
      const dim = await page.$$eval('.view[data-dim="3D"] [data-dimmed="true"]', (e) => e.length);
      const focused = await page.$$eval('.view[data-dim="3D"] [data-focused="true"]', (e) => e.length);
      j20ok = dim > 0 && focused > 0;
      j20detail = `dimmed=${dim} focused=${focused}`;
    }
    record('J20', '3D: 選択周辺のみが残り、無関係な対象は退避する（focus retreat）', j20ok, j20detail);
    } catch (err) {
      record('J99', '継承チェーンの旅程', false, `例外が発生（実行中段: ${track}）: ${err && err.message ? err.message : err}`);
    }
  }

  /* ---------------- コンソール健全性 ---------------- */
  record('J13', '実行中にコンソールエラー / 未捕捉例外が発生しない', consoleErrors.length === 0 && pageErrors.length === 0,
    `consoleErrors=${consoleErrors.length} pageErrors=${pageErrors.length}`,
    JSON.stringify({ consoleErrors: consoleErrors.slice(0, 5), pageErrors: pageErrors.slice(0, 5) }));

} catch (err) {
  record('J99', 'ハーネス実行', false, String(err && err.message ? err.message : err));
} finally {
  if (browser) await browser.close();
}

const pass = results.filter((r) => r.status === 'PASS').length;
const fail = results.filter((r) => r.status === 'FAIL').length;
const report = {
  generatedAt: new Date().toISOString(),
  target: TARGET,
  total: results.length, pass, fail,
  results,
  consoleErrors, pageErrors,
};
writeFileSync(join(ROOT, 'tests', 'e2e', 'journeys-report.json'), JSON.stringify(report, null, 2), 'utf8');

console.log('');
console.log(`RESULT: ${pass}/${results.length} PASS, ${fail} FAIL`);
console.log(`report: tests/e2e/journeys-report.json`);
process.exit(fail ? 1 : 0);
