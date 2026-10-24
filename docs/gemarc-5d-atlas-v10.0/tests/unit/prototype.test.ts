/**
 * プロトタイプ Action DSL と状態モデルの単体テスト。
 * v10 adversarial: 「Konva 只存图没有 Action」／「导入后 Action 丢失」
 * ／「拖拽保存后 DOM 不同步」／「表单不可输入」。
 */
import { test } from 'node:test';
import assert from 'node:assert/strict';

import {
  PROTO_PAGES, PROTO_GUARDS, PROTO_VARIANTS, newRuntime, runAction,
  actionById, pageById, serializePrototype, evalGuard,
} from '../../src/model/prototype.ts';

const checkout = PROTO_PAGES.find((p) => p.id === 'PG-0002')!;
const storefront = PROTO_PAGES.find((p) => p.id === 'PG-0001')!;

test('3 画面 이상이定義され、各画面に Action と Fixture がある', () => {
  assert.ok(PROTO_PAGES.length >= 3, '多タブ原型の画面数が 3 未満');
  for (const p of PROTO_PAGES) {
    assert.ok(p.actions.length > 0, `${p.id}: Action が無い`);
    assert.ok(p.fixtures.length > 0, `${p.id}: Fixture が無い`);
    assert.ok(p.states.length > 0, `${p.id}: ScreenState が無い`);
  }
});

test('全 Action の from が実在 Widget を指す', () => {
  for (const p of PROTO_PAGES) {
    for (const a of p.actions) {
      assert.ok(p.widgets.some((w) => w.id === a.from), `${p.id}/${a.id}: from が不明 ${a.from}`);
    }
  }
});

test('全 Widget の action 参照が実在 Action を指す', () => {
  for (const p of PROTO_PAGES) {
    for (const w of p.widgets) {
      for (const aid of w.actions) {
        assert.ok(actionById(p, aid), `${p.id}/${w.id}: Action ${aid} が不明`);
      }
    }
  }
});

test('Guard 評価: 変数比較が正しく判定される', () => {
  const rt = newRuntime(checkout);
  rt.variables.submitAttempted = 'true';
  assert.equal(evalGuard("variables.submitAttempted == 'true'", rt), true);
  assert.equal(evalGuard("variables.submitAttempted != 'true'", rt), false);
  assert.equal(evalGuard(undefined, rt), true);
});

test('Guard: 未充足のとき Action は実行されない', () => {
  const rt = newRuntime(checkout);
  // ACT-0003 の guard は "submitAttempted != 'true'"（未送信時のみ実行）
  rt.variables.submitAttempted = 'true';
  const act = actionById(checkout, 'ACT-0003')!;
  const res = runAction(checkout, act, rt, 100);
  assert.equal(res.state.trace[0].detail.includes('guard'), true, 'guard でスキップされた記録が無い');
  assert.equal(res.state.state, 'Editing', 'guard 通過で状態が変わった');
});

test('SubmitMock 成功: Accepted 遷移し Navigate イベントを出す', () => {
  const rt = newRuntime(checkout);
  const act = actionById(checkout, 'ACT-0003')!;
  rt.variables.submitAttempted = 'false';
  const res = runAction(checkout, act, rt, 100);
  assert.equal(res.state.state, 'Accepted');
  assert.ok(res.events.some((e) => e.type === 'navigate' && e.pageId === 'PG-0003'), '遷移イベントが無い');
});

test('SubmitMock エラー: Rejected 遷移しエラーを出す', () => {
  const rt = newRuntime(checkout);
  rt.variables.submitAttempted = 'false';
  const act = { ...actionById(checkout, 'ACT-0003')!, params: { fixture: 'FX-0005' } };
  const res = runAction(checkout, act, rt, 100);
  assert.equal(res.state.state, 'Rejected');
  assert.ok(res.events.some((e) => e.type === 'error'));
});

test('SubmitMock タイムアウト: Waiting 遷移する（4D/5D の状態と写像）', () => {
  const rt = newRuntime(checkout);
  rt.variables.submitAttempted = 'false';
  const act = { ...actionById(checkout, 'ACT-0003')!, params: { fixture: 'FX-0006' } };
  const res = runAction(checkout, act, rt, 100);
  assert.equal(res.state.state, 'Waiting');
  assert.ok(res.events.some((e) => e.type === 'timeout'));
});

test('Filter: 検索語で件数が変わり Empty 状態になる', () => {
  const rt = newRuntime(storefront);
  rt.variables.searchKeyword = 'meridian';
  const act = actionById(storefront, 'ACT-0002')!;
  const res = runAction(storefront, act, rt, 100);
  assert.equal(res.state.variables.__filteredCount, '1');
  const rt2 = newRuntime(storefront);
  rt2.variables.searchKeyword = '存在しない品';
  const res2 = runAction(storefront, act, rt2, 100);
  assert.equal(res2.state.variables.__filteredCount, '0');
  assert.equal(res2.state.state, 'Empty');
});

test('Validate: min ルールが機能する', () => {
  const rt = newRuntime(checkout);
  rt.variables.itemCount = '0';
  const act = actionById(checkout, 'ACT-0006')!;
  const res = runAction(checkout, act, rt, 100);
  assert.equal(res.state.variables.__valid_itemCount, '0');
  assert.equal(res.state.state, 'Editing');
});

test('Prototype JSON: Page/Action/Guard/Fixture を含む（Stage.toJSON のみではない）', () => {
  const json = JSON.parse(serializePrototype());
  assert.ok(Array.isArray(json.pages));
  assert.ok(json.pages[0].actions.length > 0, 'Action が保存されていない');
  assert.ok(json.guards.length > 0, 'Guard が保存されていない');
  assert.ok(json.variants.length === 3, 'レスポンシブ 3 種が無い');
});

test('インポート→再実行: Action が失われず Trace に残る', () => {
  const json = JSON.parse(serializePrototype());
  const page = json.pages.find((p: { id: string }) => p.id === 'PG-0002');
  assert.ok(page, 'PG-0002 が無い');
  const rt = newRuntime(page);
  const act = page.actions.find((a: { id: string }) => a.id === 'ACT-0003');
  assert.ok(act, 'ACT-0003 が保存されていない');
  rt.variables.submitAttempted = 'false';
  const res = runAction(page, act, rt, 100);
  assert.ok(res.state.trace.length > 0, 'Trace が残らない');
  assert.equal(res.state.state, 'Accepted');
});

test('レスポンシブ 3 種（Desktop/Tablet/Mobile）の寸法が定義されている', () => {
  const names = PROTO_VARIANTS.map((v) => v.name);
  assert.deepEqual(names, ['Desktop', 'Tablet', 'Mobile']);
  assert.equal(PROTO_VARIANTS.find((v) => v.name === 'Mobile')!.width, 390);
});

test('Guard 定義が実 Action から参照されている', () => {
  const used = new Set<string>();
  for (const p of PROTO_PAGES) for (const a of p.actions) if (a.guard) used.add(a.guard);
  assert.ok(used.size > 0, 'どの Action も Guard を使っていない');
});
