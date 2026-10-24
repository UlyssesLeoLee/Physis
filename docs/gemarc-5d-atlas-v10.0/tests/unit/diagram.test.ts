/**
 * 専門図レンダラの単体テスト。
 * v10 adversarial: 「図窓タイプ誤用」——全図を Sequence として描かないこと、
 * 図種ごとに正しい記号（ER の基数、Sequence の生命線、State の Guard など）を使うこと。
 */
import { test } from 'node:test';
import assert from 'node:assert/strict';

import { MODEL } from '../../src/model/factory.ts';
import { renderDiagram, diagramLegend } from '../../src/diagram/renderer.ts';

const ctx = {
  nodes: MODEL.nodes,
  edges: MODEL.edges,
  ports: MODEL.ports,
  diagrams: MODEL.diagrams,
  nodeName: (id: string) => MODEL.nodes.find((n) => n.id === id)?.name ?? id,
};

test('全 14 図種が例外なくレンダリングされ、妥当な SVG を返す', () => {
  assert.equal(MODEL.diagrams.length, 14, '図種の数が 14 ではない');
  for (const d of MODEL.diagrams) {
    const svg = renderDiagram(d, ctx, 800, 500);
    assert.ok(svg.startsWith('<svg'), `${d.type}: SVG ではない`);
    assert.ok(svg.includes('</svg>'), `${d.type}: SVG が閉じていない`);
    assert.ok(svg.includes('viewBox'), `${d.type}: viewBox がない`);
    assert.ok(!svg.includes('undefined'), `${d.type}: "undefined" を含む`);
    assert.ok(!svg.includes('NaN'), `${d.type}: "NaN" を含む`);
    assert.ok(!svg.includes('null'), `${d.type}: "null" を含む`);
  }
});

test('図種ごとの識別子が描画に現れる（Sequence への誤統一がない）', () => {
  const byType = new Map(MODEL.diagrams.map((d) => [d.type, d]));

  const seq = renderDiagram(byType.get('UML_Sequence')!, ctx);
  assert.ok(seq.includes('alt') && seq.includes('loop'), 'Sequence の combined fragment がない');
  assert.ok(seq.includes('生命線') || (seq.match(/stroke-dasharray="4 4"/g) ?? []).length > 0, '生命線がない');

  const er = renderDiagram(byType.get('ER')!, ctx);
  assert.ok(er.includes('PK') && er.includes('FK'), 'ER に PK/FK 表示がない');
  assert.ok(er.includes('orders') && er.includes('shipments'), 'ER のテーブル名がない');

  const state = renderDiagram(byType.get('UML_State')!, ctx);
  assert.ok(state.includes('StockChecking'), 'State に状態が描画されていない');
  assert.ok(state.includes('guard'), 'State に Guard が描画されていない');

  const cls = renderDiagram(byType.get('UML_Class')!, ctx);
  assert.ok(cls.includes('«'), 'Class に.stereotype がない');

  const cmp = renderDiagram(byType.get('UML_Component')!, ctx);
  // 識別の実値（qualifiedName / 種別）を確認する。文字列 "qualifiedName" 自体は出ない。
  assert.ok(cmp.includes('core.order.intake'), 'Component に qualifiedName の実値がない');
  assert.ok(cmp.includes('«') || cmp.includes('Processor'), 'Component に種別の表示がない');

  const pkg = renderDiagram(byType.get('UML_Package')!, ctx);
  assert.ok(pkg.includes('«package»') || pkg.includes('«Building»') || pkg.includes('«Floor»') || pkg.includes('«System»') || pkg.includes('«Room»'), 'Package にパッケージ種別がない');

  const dep = renderDiagram(byType.get('UML_Deployment')!, ctx);
  assert.ok(dep.includes('«device»') || dep.includes('«node»'), 'Deployment に実行環境表示がない');

  const uc = renderDiagram(byType.get('UML_UseCase')!, ctx);
  assert.ok(uc.includes('<ellipse'), 'UseCase に楕円がない');

  const act = renderDiagram(byType.get('UML_Activity')!, ctx);
  assert.ok(act.includes('<polygon'), 'Activity に判断ノードがない');

  const bpmn = renderDiagram(byType.get('BPMN')!, ctx);
  assert.ok(bpmn.includes('<polygon'), 'BPMN にゲートウェイがない');

  const sec = renderDiagram(byType.get('Security')!, ctx);
  assert.ok(sec.includes('untrusted') && sec.includes('trusted'), 'Security に信頼境界がない');

  const net = renderDiagram(byType.get('Network')!, ctx);
  assert.ok(net.includes('VPC'), 'Network にネットワーク境界がない');

  const dfd = renderDiagram(byType.get('DFD')!, ctx);
  assert.ok(dfd.includes('<circle') && dfd.includes('<path'), 'DFD に処理/データストアがない');

  const dfl = renderDiagram(byType.get('DataFlow')!, ctx);
  assert.ok(dfl.includes('PK:'), 'DataFlow に PK 注記がない');
});

test('凡例に null/undefined が出ない', () => {
  for (const d of MODEL.diagrams) {
    const legend = diagramLegend(d.type);
    for (const l of legend) {
      assert.ok(l.label && l.label !== 'null' && l.label !== 'undefined', `${d.type}: 凡例に null が出る`);
      assert.ok(l.color && l.color !== 'null' && l.color !== 'undefined', `${d.type}: 凡例に undefined が出る`);
    }
  }
});

test('未知図種はthrowせず明示的にフォールバックする', () => {
  const fake = { ...MODEL.diagrams[0], type: 'NOT_A_TYPE' as never };
  const svg = renderDiagram(fake, ctx);
  assert.ok(svg.includes('未対応の図種'), '未知図種の警告が無い');
});
