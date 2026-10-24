/**
 * 模型工厂 — 全图谱唯一事实源。
 *
 * 诚实性声明（v10 `implementation_gate`）：
 *  本图集在生成时 **没有任何目标工程源码、需求文档或公开 URL 输入**。
 *  因此下列全部事实节点标记为 `implementation: 'Designed'`，
 *  证据标记为 `Document` + `authoredByAtlas: true`（即"图集自述"而非外部事实）。
 *  绝不把 Designed 写成 Implemented；绝不把 Unknown 判成 Absent。
 *
 * 场景来源：
 *  - `DesignedSimulation` —— 由本图集确定性事件引擎按规则重算得到
 *  - `HypotheticalExperiment` —— 5D 干预实验（对 FactGraph 的 ScenarioGraphDelta）
 *
 * 业务场景：订单履约系统（通用示例，非任何真实项目）。
 */

import type {
  Case, CausalExplanation, Container, Decision, Diagram, DiagramType, DomainId,
  EdgeType, EventRule, EventTrace, Evidence, GraphEdge, GraphNode, GraphPort,
  Requirement, Screen, StateMachine, TestContract, Prompt, RingState, Workflow,
  NodeKind, CustomElement, Intervention, ScenarioGraphDelta, Component, CaseKind,
} from './types';

/* ========================================================================
 * 1. 证据
 * ======================================================================== */
export const EVIDENCE: Evidence[] = [
  {
    id: 'EV-0001', kind: 'Document', locator: 'docs/ja-JP/00_requirements.md#REQ-001',
    revision: 'atlas-v10.0', excerpt: 'REQ-001 は本図集内で定義された Designed 要件である。',
    authoredByAtlas: true,
  },
  {
    id: 'EV-0002', kind: 'Document', locator: 'docs/ja-JP/02_architecture.md#arch-orders',
    revision: 'atlas-v10.0', excerpt: 'Architecture decision: order fulfilment split by bounded context.',
    authoredByAtlas: true,
  },
  {
    id: 'EV-0003', kind: 'Document', locator: 'docs/ja-JP/15_case_list.md#CS-0001',
    revision: 'atlas-v10.0', excerpt: 'Normal case trace is produced by the deterministic simulator.',
    authoredByAtlas: true,
  },
  {
    id: 'EV-0004', kind: 'Document', locator: 'docs/ja-JP/07_api.md#api-order-create',
    revision: 'atlas-v10.0', excerpt: 'API contract for order creation (designed).',
    authoredByAtlas: true,
  },
  {
    id: 'EV-0005', kind: 'Document', locator: 'docs/ja-JP/09_er.md#er-orders',
    revision: 'atlas-v10.0', excerpt: 'ER model for order / payment / shipment (designed).',
    authoredByAtlas: true,
  },
  {
    id: 'EV-0006', kind: 'Document', locator: 'docs/ja-JP/10_state.md#sm-order',
    revision: 'atlas-v10.0', excerpt: 'Order state machine transitions.',
    authoredByAtlas: true,
  },
  {
    id: 'EV-0007', kind: 'Document', locator: 'models/prototype.json',
    revision: 'atlas-v10.0', excerpt: 'Prototype screens and Action DSL (designed, mock data only).',
    authoredByAtlas: true,
  },
  {
    id: 'EV-0008', kind: 'Document', locator: 'docs/ja-JP/14_test_design.md',
    revision: 'atlas-v10.0', excerpt: 'Test design and case list.',
    authoredByAtlas: true,
  },
];

/* ========================================================================
 * 2. 节点（语义层级 System → Building → Floor → Room → Node）
 * ======================================================================== */
interface NodeSeed {
  id: string; kind: NodeKind; name: string; qn: string; role: string;
  domain: DomainId; parent: string | null; ports?: string[];
  props?: Record<string, unknown>;
}

const NODE_SEEDS: NodeSeed[] = [
  // Customer Facing
  { id: 'ND-0001', kind: 'Actor', name: 'Customer', qn: 'actor.customer', role: '下单主体', domain: 'Interaction', parent: 'CT-RM-01' },
  { id: 'ND-0002', kind: 'Interface', name: 'Storefront UI', qn: 'web.storefront', role: '商品浏览与下单入口', domain: 'Interaction', parent: 'CT-RM-01', ports: ['PT-0001', 'PT-0002'] },
  { id: 'ND-0003', kind: 'Interface', name: 'Account Portal', qn: 'web.account', role: '订单查询与售后', domain: 'Interaction', parent: 'CT-RM-02', ports: ['PT-0003'] },
  // Order Core
  { id: 'ND-0004', kind: 'Processor', name: 'Order Intake Service', qn: 'core.order.intake', role: '订单受理与编排', domain: 'Core', parent: 'CT-RM-03', ports: ['PT-0004', 'PT-0005', 'PT-0006'], props: { criticality: 'high' } },
  { id: 'ND-0005', kind: 'Storage', name: 'Order Store', qn: 'core.order.store', role: '订单主数据持久化', domain: 'Data', parent: 'CT-RM-03', ports: ['PT-0007'] },
  { id: 'ND-0006', kind: 'Decision', name: 'Stock Availability Check', qn: 'core.order.stockcheck', role: '库存判定', domain: 'Core', parent: 'CT-RM-03', ports: ['PT-0008', 'PT-0009'] },
  { id: 'ND-0007', kind: 'Storage', name: 'Inventory Store', qn: 'core.inventory.store', role: '库存主数据', domain: 'Data', parent: 'CT-RM-03', ports: ['PT-0010'] },
  { id: 'ND-0008', kind: 'Interface', name: 'Inventory API', qn: 'core.inventory.api', role: '跨系统库存查询', domain: 'Core', parent: 'CT-RM-03', ports: ['PT-0011'] },
  // Payment
  { id: 'ND-0009', kind: 'Processor', name: 'Payment Service', qn: 'core.payment.service', role: '支付编排与幂等', domain: 'Core', parent: 'CT-RM-04', ports: ['PT-0012', 'PT-0013', 'PT-0014'] },
  { id: 'ND-0010', kind: 'Interface', name: 'Payment Gateway', qn: 'ext.payment.gateway', role: '外部支付通道', domain: 'External', parent: 'CT-RM-04', ports: ['PT-0015', 'PT-0016'] },
  { id: 'ND-0011', kind: 'Security', name: 'Token Vault', qn: 'sec.payment.vault', role: '支付凭据保管', domain: 'Security', parent: 'CT-RM-04', ports: ['PT-0017'] },
  // Fulfilment
  { id: 'ND-0012', kind: 'Processor', name: 'Fulfilment Service', qn: 'ops.fulfilment.service', role: '履约编排与发运', domain: 'Operations', parent: 'CT-RM-05', ports: ['PT-0018', 'PT-0019', 'PT-0020'] },
  { id: 'ND-0013', kind: 'Message', name: 'Order Event Bus', qn: 'infra.order.bus', role: '订单事件异步总线', domain: 'Infrastructure', parent: 'CT-RM-05', ports: ['PT-0021', 'PT-0022'] },
  { id: 'ND-0014', kind: 'Storage', name: 'Shipment Store', qn: 'ops.shipment.store', role: '发运记录', domain: 'Data', parent: 'CT-RM-05', ports: ['PT-0023'] },
  { id: 'ND-0015', kind: 'Processor', name: 'Notification Dispatcher', qn: 'ops.notify.dispatcher', role: '通知派发', domain: 'Operations', parent: 'CT-RM-05', ports: ['PT-0024', 'PT-0025'] },
  { id: 'ND-0016', kind: 'Interface', name: 'Email SMS Provider', qn: 'ext.notify.provider', role: '外部通知通道', domain: 'External', parent: 'CT-RM-05', ports: ['PT-0026'] },
  { id: 'ND-0017', kind: 'Agent', name: 'Fraud Scorer', qn: 'intel.fraud.scorer', role: '风险评分', domain: 'Intelligence', parent: 'CT-RM-05', ports: ['PT-0027', 'PT-0028'] },
];

export const NODES: GraphNode[] = NODE_SEEDS.map((s) => ({
  id: s.id, kind: s.kind, name: s.name, qualifiedName: s.qn, role: s.role,
  domainId: s.domain, parentId: s.parent, portIds: s.ports ?? [],
  properties: { ...(s.props ?? {}), status: 'Designed', provenance: 'atlas-authored' },
  verification: 'NOT_TESTED', evidenceIds: ['EV-0002'],
  spaceRef: undefined,
}));

/* ---------- 端口 ---------- */
const PORT_SEEDS: [string, string, string, 'In' | 'Out' | 'InOut', string][] = [
  ['PT-0001', 'ND-0002', 'browse', 'In', 'BrowseRequest'],
  ['PT-0002', 'ND-0002', 'checkout', 'Out', 'CheckoutRequest'],
  ['PT-0003', 'ND-0003', 'orderList', 'In', 'OrderListQuery'],
  ['PT-0004', 'ND-0004', 'submitOrder', 'In', 'OrderCommand'],
  ['PT-0005', 'ND-0004', 'paymentRequest', 'Out', 'PaymentRequest'],
  ['PT-0006', 'ND-0004', 'orderEvent', 'Out', 'OrderEvent'],
  ['PT-0007', 'ND-0005', 'orderRecord', 'InOut', 'OrderRecord'],
  ['PT-0008', 'ND-0006', 'checkStock', 'In', 'StockQuery'],
  ['PT-0009', 'ND-0006', 'stockResult', 'Out', 'StockResult'],
  ['PT-0010', 'ND-0007', 'stockLevel', 'InOut', 'StockLevel'],
  ['PT-0011', 'ND-0008', 'inventoryLookup', 'InOut', 'InventoryLookup'],
  ['PT-0012', 'ND-0009', 'authorize', 'In', 'PaymentAuthorization'],
  ['PT-0013', 'ND-0009', 'tokenFetch', 'Out', 'VaultToken'],
  ['PT-0014', 'ND-0009', 'paymentResult', 'Out', 'PaymentResult'],
  ['PT-0015', 'ND-0010', 'chargeRequest', 'Out', 'ChargeRequest'],
  ['PT-0016', 'ND-0010', 'chargeResult', 'In', 'ChargeResult'],
  ['PT-0017', 'ND-0011', 'secret', 'InOut', 'SecretRef'],
  ['PT-0018', 'ND-0012', 'handleOrderPlaced', 'In', 'OrderPlacedEvent'],
  ['PT-0019', 'ND-0012', 'shipmentRecord', 'Out', 'ShipmentRecord'],
  ['PT-0020', 'ND-0012', 'notify', 'Out', 'NotificationRequest'],
  ['PT-0021', 'ND-0013', 'publish', 'In', 'DomainEvent'],
  ['PT-0022', 'ND-0013', 'subscribe', 'Out', 'DomainEvent'],
  ['PT-0023', 'ND-0014', 'shipmentRow', 'InOut', 'ShipmentRow'],
  ['PT-0024', 'ND-0015', 'dispatch', 'In', 'NotificationRequest'],
  ['PT-0025', 'ND-0015', 'providerCall', 'Out', 'ProviderMessage'],
  ['PT-0026', 'ND-0016', 'deliver', 'In', 'ProviderMessage'],
  ['PT-0027', 'ND-0017', 'scoreRequest', 'In', 'ScoringInput'],
  ['PT-0028', 'ND-0017', 'score', 'Out', 'RiskScore'],
];

export const PORTS: GraphPort[] = PORT_SEEDS.map(([id, nodeId, name, direction, type]) => ({
  id, nodeId, name, direction, type,
}));

/* ---------- 边 ---------- */
interface EdgeSeed {
  id: string; s: string; t: string; sp?: string; tp?: string;
  type: EdgeType; directed?: boolean; guard?: string;
  /** 目标节点接收的事件名。規則表（RL-xxxx）の when.event と対で機能する。 */
  event?: string;
  /** この辺を送る前提となる source 側のイベント名（未達なら保留）。 */
  requires?: string;
  props?: Record<string, unknown>;
}

const EDGE_SEEDS: EdgeSeed[] = [
  { id: 'ED-0001', s: 'ND-0001', t: 'ND-0002', type: 'Control', directed: true, props: { label: 'browse / checkout' } },
  { id: 'ED-0002', s: 'ND-0002', t: 'ND-0004', sp: 'PT-0002', tp: 'PT-0004', type: 'Synchronous', directed: true, event: 'OrderSubmitted', props: { label: 'POST /orders' } },
  { id: 'ED-0003', s: 'ND-0003', t: 'ND-0004', sp: 'PT-0003', tp: 'PT-0004', type: 'Synchronous', directed: true, event: 'OrderLookup', props: { label: 'GET /orders' } },
  { id: 'ED-0004', s: 'ND-0004', t: 'ND-0005', sp: 'PT-0004', tp: 'PT-0007', type: 'Data', directed: true, event: 'OrderPersist', props: { label: 'persist order' } },
  { id: 'ED-0005', s: 'ND-0004', t: 'ND-0006', sp: 'PT-0004', tp: 'PT-0008', type: 'Synchronous', directed: true, event: 'StockCheck', props: { label: 'checkStock' } },
  { id: 'ED-0006', s: 'ND-0006', t: 'ND-0007', sp: 'PT-0008', tp: 'PT-0010', type: 'Synchronous', directed: true, event: 'StockRead', props: { label: 'read level' } },
  { id: 'ED-0007', s: 'ND-0004', t: 'ND-0009', sp: 'PT-0005', tp: 'PT-0012', type: 'Synchronous', directed: true, guard: 'GR-0001', event: 'PaymentRequest', requires: 'StockSufficient', props: { label: 'authorize' } },
  { id: 'ED-0008', s: 'ND-0009', t: 'ND-0011', sp: 'PT-0013', tp: 'PT-0017', type: 'Synchronous', directed: true, event: 'VaultTokenFetch', props: { label: 'fetch token' } },
  { id: 'ED-0009', s: 'ND-0009', t: 'ND-0010', sp: 'PT-0012', tp: 'PT-0015', type: 'Synchronous', directed: true, guard: 'GR-0002', event: 'ChargeRequest', props: { label: 'charge' } },
  { id: 'ED-0010', s: 'ND-0010', t: 'ND-0009', sp: 'PT-0016', tp: 'PT-0014', type: 'Synchronous', directed: true, guard: 'GR-0003', event: 'PaymentCaptured', props: { label: 'result' } },  { id: 'ED-0011', s: 'ND-0004', t: 'ND-0013', sp: 'PT-0006', tp: 'PT-0021', type: 'Asynchronous', directed: true, guard: 'GR-0005', event: 'OrderPlaced', requires: 'PaymentResult', props: { label: 'OrderPlaced' } },
  { id: 'ED-0012', s: 'ND-0013', t: 'ND-0012', sp: 'PT-0022', tp: 'PT-0018', type: 'Asynchronous', directed: true, event: 'OrderPlaced', props: { label: 'OrderPlaced' } },
  { id: 'ED-0013', s: 'ND-0012', t: 'ND-0014', sp: 'PT-0019', tp: 'PT-0023', type: 'Data', directed: true, event: 'ShipmentSave', props: { label: 'save shipment' } },
  { id: 'ED-0014', s: 'ND-0012', t: 'ND-0017', sp: 'PT-0018', tp: 'PT-0027', type: 'Synchronous', directed: true, guard: 'GR-0004', event: 'RiskScoreRequest', props: { label: 'risk score' } },
  { id: 'ED-0015', s: 'ND-0012', t: 'ND-0015', sp: 'PT-0020', tp: 'PT-0024', type: 'Synchronous', directed: true, event: 'NotificationRequest', requires: 'ShipmentCreated', props: { label: 'notify' } },
  { id: 'ED-0016', s: 'ND-0015', t: 'ND-0016', sp: 'PT-0025', tp: 'PT-0026', type: 'Synchronous', directed: true, event: 'ProviderDeliver', props: { label: 'deliver' } },
  { id: 'ED-0017', s: 'ND-0009', t: 'ND-0013', sp: 'PT-0014', tp: 'PT-0021', type: 'Asynchronous', directed: true, event: 'PaymentCaptured', props: { label: 'PaymentCaptured' } },
  { id: 'ED-0018', s: 'ND-0012', t: 'ND-0004', type: 'Control', directed: true, event: 'OrderCompensationRequired', requires: 'OrderCompensationRequired', props: { label: 'compensate: cancel order' } },
  { id: 'ED-0019', s: 'ND-0012', t: 'ND-0001', type: 'Dependency', directed: false, event: 'FulfilmentAck', props: { label: 'self-loop-ish reverse' } },
  // --- 応答（同期呼び出しの戻り） ---
  { id: 'ED-0020', s: 'ND-0006', t: 'ND-0004', type: 'Synchronous', directed: true, event: 'StockResult', requires: 'StockCheck', props: { label: 'stock result' } },
  { id: 'ED-0021', s: 'ND-0009', t: 'ND-0004', type: 'Synchronous', directed: true, event: 'PaymentResult', requires: 'PaymentCaptured', props: { label: 'payment result' } },
  { id: 'ED-0022', s: 'ND-0014', t: 'ND-0012', type: 'Synchronous', directed: true, event: 'ShipmentCreated', requires: 'ShipmentCreated', props: { label: 'shipment created' } },
  { id: 'ED-0023', s: 'ND-0004', t: 'ND-0012', type: 'Control', directed: true, event: 'OrderCompensationRequired', requires: 'OrderCompensationRequired', props: { label: 'request compensation' } },
  // --- 在庫判定の API 参照（ND-0008 の孤立を解消） ---
  { id: 'ED-0024', s: 'ND-0006', t: 'ND-0008', sp: 'PT-0008', tp: 'PT-0011', type: 'Synchronous', directed: true, event: 'InventoryLookup', props: { label: 'inventory api' } },
  { id: 'ED-0025', s: 'ND-0008', t: 'ND-0006', sp: 'PT-0011', tp: 'PT-0009', type: 'Synchronous', directed: true, event: 'StockLevelResult', props: { label: 'stock level' } },
];

export const EDGES: GraphEdge[] = EDGE_SEEDS.map((e) => ({
  id: e.id, sourceId: e.s, targetId: e.t,
  sourcePortId: e.sp ?? null, targetPortId: e.tp ?? null,
  type: e.type, directed: e.directed ?? true,
  guardId: e.guard ?? null,
  properties: { ...(e.props ?? {}), status: 'Designed', ...(e.event ? { event: e.event } : {}) },
  ...(e.requires ? { requires: e.requires } : {}),
  verification: 'NOT_TESTED', evidenceIds: ['EV-0002'],
}));

/* ---------- 容器（语义空间） ---------- */
export const CONTAINERS: Container[] = [
  { id: 'CT-SYS-01', kind: 'System', name: 'Online Order Fulfilment Platform', parentId: null, nodeIds: [], semanticNote: '論理システム境界。物理配置ではない。' },
  { id: 'CT-BLD-01', kind: 'Building', name: 'Customer Facing', parentId: 'CT-SYS-01', nodeIds: [], semanticNote: '利用者向我領域。' },
  { id: 'CT-BLD-02', kind: 'Building', name: 'Order Core', parentId: 'CT-SYS-01', nodeIds: [], semanticNote: '注文中核領域。' },
  { id: 'CT-BLD-03', kind: 'Building', name: 'Fulfilment & Ops', parentId: 'CT-SYS-01', nodeIds: [], semanticNote: '実行・運用領域。' },
  { id: 'CT-FLR-01', kind: 'Floor', name: 'Web Storefront', parentId: 'CT-BLD-01', nodeIds: [], semanticNote: 'ストアフロント機能面。' },
  { id: 'CT-FLR-02', kind: 'Floor', name: 'Customer Account', parentId: 'CT-BLD-01', nodeIds: [], semanticNote: 'アカウント機能面。' },
  { id: 'CT-FLR-03', kind: 'Floor', name: 'Order Intake', parentId: 'CT-BLD-02', nodeIds: [], semanticNote: '注文受付機能面。' },
  { id: 'CT-FLR-04', kind: 'Floor', name: 'Payment', parentId: 'CT-BLD-02', nodeIds: [], semanticNote: '決済機能面。' },
  { id: 'CT-FLR-05', kind: 'Floor', name: 'Fulfilment', parentId: 'CT-BLD-03', nodeIds: [], semanticNote: 'フルフィルメント機能面。' },
  { id: 'CT-RM-01', kind: 'Room', name: 'Storefront Room', parentId: 'CT-FLR-01', nodeIds: ['ND-0001', 'ND-0002'], semanticNote: '利用者接点。' },
  { id: 'CT-RM-02', kind: 'Room', name: 'Account Room', parentId: 'CT-FLR-02', nodeIds: ['ND-0003'], semanticNote: '注文照会。' },
  { id: 'CT-RM-03', kind: 'Room', name: 'Intake Room', parentId: 'CT-FLR-03', nodeIds: ['ND-0004', 'ND-0005', 'ND-0006', 'ND-0007', 'ND-0008'], semanticNote: '注文受付処理。' },
  { id: 'CT-RM-04', kind: 'Room', name: 'Payment Room', parentId: 'CT-FLR-04', nodeIds: ['ND-0009', 'ND-0010', 'ND-0011'], semanticNote: '決済処理。' },
  { id: 'CT-RM-05', kind: 'Room', name: 'Fulfilment Room', parentId: 'CT-FLR-05', nodeIds: ['ND-0012', 'ND-0013', 'ND-0014', 'ND-0015', 'ND-0016', 'ND-0017'], semanticNote: '履約処理。' },
];

/* ========================================================================
 * 3. 需求 / 决策 / 提示词
 * ======================================================================== */
export const REQUIREMENTS: Requirement[] = [
  {
    id: 'REQ-001', intent: '利用者は商品を選んで注文を確定できる。',
    measurableAcceptance: ['POST /orders が 202 を返し OrderPlaced イベントが 1 件記録される', '在庫不足時は 409 が返る'],
    nonGoals: ['予約販売の在庫引当は対象外'], provenance: 'atlas-authored (no upstream requirement doc)',
    evidenceIds: ['EV-0001'], affectedDimensions: ['1D', '2D', '3D', '4D', '5D', 'Prototype'],
    linkedTestIds: ['TC-0001', 'TC-0002'],
  },
  {
    id: 'REQ-002', intent: '決済は冪等に処理され、重複請求が発生しない。',
    measurableAcceptance: ['同一 idempotency key の再送は 1 回のみ課金される', '2 回目の応答は PaymentResult(duplicate=true)'],
    nonGoals: ['部分.capture の分割請求は対象外'], provenance: 'atlas-authored (no upstream requirement doc)',
    evidenceIds: ['EV-0001'], affectedDimensions: ['2D', '3D', '4D', '5D'],
    linkedTestIds: ['TC-0003', 'TC-0004'],
  },
  {
    id: 'REQ-003', intent: '決済ゲートウェイがタイムアウトした場合、有界のリトライで回復する。',
    measurableAcceptance: ['タイムアウト後 max=2 回リトライする', '全滅時は補償イベントが 1 件発生する'],
    nonGoals: ['手動再実行 UI は対象外'], provenance: 'atlas-authored (no upstream requirement doc)',
    evidenceIds: ['EV-0003'], affectedDimensions: ['4D', '5D'],
    linkedTestIds: ['TC-0005', 'TC-0006'],
  },
  {
    id: 'REQ-004', intent: '在庫不足時は在庫を引当せず、注文を明示的に拒否する。',
    measurableAcceptance: ['stockSufficient=false で 409 が返る', 'OrderPlaced は発行されない'],
    nonGoals: ['欠品時の代替提案は対象外'], provenance: 'atlas-authored (no upstream requirement doc)',
    evidenceIds: ['EV-0001'], affectedDimensions: ['2D', '4D', 'Prototype'],
    linkedTestIds: ['TC-0002'],
  },
  {
    id: 'REQ-005', intent: 'リスク評価が利用できない場合も注文処理は継続する（劣化）。',
    measurableAcceptance: ['Fraud Scorer timeout で注文は Failed にならない', 'FraudDegraded イベントが記録される'],
    nonGoals: ['リスクスコアによる自動拒否は対象外'], provenance: 'atlas-authored (no upstream requirement doc)',
    evidenceIds: ['EV-0003'], affectedDimensions: ['4D', '5D'],
    linkedTestIds: ['TC-0007'],
  },
  {
    id: 'REQ-006', intent: '利用者は自分の注文履歴を参照できる。',
    measurableAcceptance: ['GET /orders/{id} が ScreenState を返す', '注文状態遷移が画面に反映される'],
    nonGoals: ['PDF 発行は対象外'], provenance: 'atlas-authored (no upstream requirement doc)',
    evidenceIds: ['EV-0007'], affectedDimensions: ['1D', '3D', 'Prototype'],
    linkedTestIds: ['TC-0008'],
  },
];

/* ---------- 决策 ---------- */
export const DECISIONS: Decision[] = [
  {
    id: 'DEC-0001', title: '注文受理と決済を別コンテキストに分割する',
    context: '在庫判定と決済の失敗モードが異なるため、同一トランザクション境界に置かない。',
    choice: 'Order Intake Service と Payment Service を分離し、Payment 失敗時は補償イベントで戻す。',
    alternatives: ['単一サービスに統合（ SCA 失敗時の影響範囲拡大 )'],
    consequences: '補償ワークフローが必須になる。4D/5D の Case 設計が支配的になる。',
    status: 'Accepted', evidenceIds: ['EV-0002'],
  },
  {
    id: 'DEC-0002', title: 'イベントバスは At-Least-Once とし、受信側で冪等化する',
    context: 'メッセージ重複Delivery と Out-of-Order が必ず発生する前提で設計する。',
    choice: 'Bus は At-Least-Once、受信者は idempotency key で状態転移を 1 回だけ適用する。',
    alternatives: ['Exactly-Once を要求（実装・運用コスト高）'],
    consequences: '重複ケース（DuplicateDelivery）が必須テストになる。',
    status: 'Accepted', evidenceIds: ['EV-0003'],
  },
  {
    id: 'DEC-0003', title: 'リスク評価の失敗は注文を止めない（劣化動作）',
    context: 'リスク評価は補助判定であり、停止要因ではない。',
    choice: 'Fraud Scorer timeout は Degraded 扱いとし、FraudDegraded イベントのみ発行する。',
    alternatives: ['Fail-Closed（安全だが可用性を失う）'],
    consequences: '4D で Degraded 状態を明示的に表現する必要がある。',
    status: 'Accepted', evidenceIds: ['EV-0003'],
  },
];

/* ---------- 提示词（1D） ---------- */
export const PROMPTS: Prompt[] = [
  {
    id: 'PR-0001', version: '1.2.0', objective:
      'REQ-001 と REQ-004 を満たす注文受付フローを実装する。入力は OrderCommand、' +
      '在庫判定は StockAvailabilityCheck で行い、充足時のみ Payment を呼び、' +
      '注文確定後に OrderPlaced を発行する。出力は OrderAccepted と OrderRejected。',
    requirementIds: ['REQ-001', 'REQ-004'], nodeEdgeIds: ['ND-0004', 'ND-0006', 'ND-0007', 'ED-0004', 'ED-0005', 'ED-0006', 'ED-0011'],
    caseIds: ['CS-0001', 'CS-0002'], inputs: 'OrderCommand{orderId, customerId, items[], idempotencyKey}',
    constraints: ['在庫引当は同一トランザクション内', 'OrderPlaced は在庫充足後のみ'],
    outputs: 'OrderAccepted{orderId, status} | OrderRejected{orderId, reason}',
    acceptance: ['在庫充足で 202', '在庫不足で 409', 'OrderPlaced は 1 回だけ'],
    evidenceIds: ['EV-0001', 'EV-0004'],
    revisions: [
      { version: '1.0.0', at: '2026-10-22T00:00:00+09:00', objective: '初期版：注文受付の最低限の流れ。', note: '在庫判定と決済の境界が未定義。' },
      { version: '1.1.0', at: '2026-10-22T00:30:00+09:00', objective: '在庫判定を Payment より前に分離。', note: 'REQ-004 を反映。' },
      { version: '1.2.0', at: '2026-10-22T01:00:00+09:00', objective: '現在版：冪等キーと発行条件を明記。', note: 'REQ-002 を反映。' },
    ],
  },
  {
    id: 'PR-0002', version: '1.1.0', objective:
      'REQ-003 を満たす決済タイムアウト処理。有界リトライ (max=2, backoff 500/1500ms) を行い、' +
      '全滅時は FulfilmentService への cancel 補償を起動する。リトライは冪等キーで保護する。',
    requirementIds: ['REQ-003'], nodeEdgeIds: ['ND-0009', 'ND-0010', 'ND-0012', 'ED-0009', 'ED-0018'],
    caseIds: ['CS-0006', 'CS-0010', 'CS-0012'], inputs: 'PaymentAuthorization{orderId, amount, idempotencyKey}',
    constraints: ['リトライ上限 2', '補償は元 Edge を残したまま別 Edge として発行'],
    outputs: 'PaymentResult{status: Captured|Failed|Compensated}', acceptance: ['タイムアウトで Failed', '補償イベントが 1 件'],
    evidenceIds: ['EV-0003'],
    revisions: [
      { version: '1.0.0', at: '2026-10-22T00:00:00+09:00', objective: '単発タイムアウト処理。', note: '補償なし。' },
      { version: '1.1.0', at: '2026-10-22T01:10:00+09:00', objective: '有界リトライと補償を追加。', note: 'REQ-003 を反映。' },
    ],
  },
  {
    id: 'PR-0003', version: '1.0.0', objective:
      'REQ-005 に従い、FraudScorer の timeout を Degraded として扱い、' +
      '注文処理を停止せず FraudDegraded イベントのみを発行する。',
    requirementIds: ['REQ-005'], nodeEdgeIds: ['ND-0017', 'ND-0012', 'ED-0014'],
    caseIds: ['CS-0007'], inputs: 'ScoringInput{orderId, amount}', constraints: ['Fail-Open（劣化許容）'],
    outputs: 'RiskScore{score, degraded}', acceptance: ['timeout でも注文は Failed にならない'],
    evidenceIds: ['EV-0003'],
    revisions: [{ version: '1.0.0', at: '2026-10-22T01:20:00+09:00', objective: '初版。', note: 'DEC-0003 を反映。' }],
  },
  {
    id: 'PR-0004', version: '1.0.0', objective:
      'REQ-002 を満たす冪等な決済処理。同一 Idempotency-Key の再送は 1 度だけ課金し、' +
      '2 回目の応答は PaymentResult(duplicate=true) とする。重複 Delivery と順序不同は' +
      '受信側で保留し、正しい順序で状態遷移を 1 回だけ適用する。',
    requirementIds: ['REQ-002'], nodeEdgeIds: ['ND-0009', 'ND-0013', 'ND-0012', 'ED-0009', 'ED-0010', 'ED-0017', 'ED-0012'],
    caseIds: ['CS-0008', 'CS-0009'], inputs: 'PaymentAuthorization{orderId, amount, idempotencyKey}',
    constraints: ['冪等キーは必須', 'バスは At-Least-Once、受信側で状態転移を冪等化'],
    outputs: 'PaymentResult{status: Captured|Failed, duplicate: boolean}',
    acceptance: ['同一キーの再送で課金は 1 回', '重複 Delivery は 1 回だけ適用', '順序不同は保留後に順序適用'],
    evidenceIds: ['EV-0001', 'EV-0003'],
    revisions: [
      { version: '1.0.0', at: '2026-10-22T07:00:00+09:00', objective: '初版。', note: 'REQ-002 を反映。' },
    ],
  },
  {
    id: 'PR-0005', version: '1.0.0', objective:
      'REQ-006 を満たす注文履歴照会。GET /v1/orders/{orderId} が ScreenState を返し、' +
      '利用者は自分の注文状態と履歴を時刻付きで参照できる。',
    requirementIds: ['REQ-006'], nodeEdgeIds: ['ND-0003', 'ND-0004', 'ND-0005', 'ED-0003', 'ED-0004'],
    caseIds: ['CS-0001'], inputs: 'OrderId{orderId}',
    constraints: ['他利用者の注文は参照不可（authZ: customer:order:read）'],
    outputs: 'OrderStatus{orderId, status, history[]}',
    acceptance: ['注文状態と履歴が取得できる', '状態は設計上の ScreenState と一致'],
    evidenceIds: ['EV-0001', 'EV-0004'],
    revisions: [
      { version: '1.0.0', at: '2026-10-22T07:10:00+09:00', objective: '初版。', note: 'REQ-006 を反映。' },
    ],
  },
];

/* ========================================================================
 * 4. 状态机 / 工作流
 * ======================================================================== */
export const STATE_MACHINES: StateMachine[] = [
  {
    id: 'SM-0001', name: 'Order Lifecycle', nodeId: 'ND-0004', initial: 'Idle',
    states: ['Idle', 'Validating', 'StockChecking', 'Paying', 'Accepted', 'Rejected', 'Compensating', 'Completed'],
    transitions: [
      { id: 'TR-0001', from: 'Idle', to: 'Validating', event: 'OrderSubmitted' },
      { id: 'TR-0002', from: 'Validating', to: 'StockChecking', event: 'ValidationPassed' },
      { id: 'TR-0003', from: 'StockChecking', to: 'Paying', event: 'StockSufficient', guardId: 'GR-0002' },
      { id: 'TR-0004', from: 'StockChecking', to: 'Rejected', event: 'StockInsufficient' },
      { id: 'TR-0005', from: 'Paying', to: 'Accepted', event: 'PaymentCaptured', guardId: 'GR-0003' },
      { id: 'TR-0006', from: 'Paying', to: 'Compensating', event: 'PaymentFailed' },
      { id: 'TR-0007', from: 'Compensating', to: 'Rejected', event: 'OrderCancelled' },
      { id: 'TR-0008', from: 'Accepted', to: 'Completed', event: 'ShipmentCreated' },
    ],
  },
];

export const WORKFLOWS: Workflow[] = [
  {
    id: 'WF-0001', name: 'Order Fulfilment',
    steps: [
      { seq: 1, nodeId: 'ND-0004', action: 'OrderSubmitted' },
      { seq: 2, nodeId: 'ND-0006', action: 'StockCheck' },
      { seq: 3, nodeId: 'ND-0009', action: 'PaymentRequest' },
      { seq: 4, nodeId: 'ND-0013', action: 'OrderPlaced' },
      { seq: 5, nodeId: 'ND-0012', action: 'Fulfilment' },
      { seq: 6, nodeId: 'ND-0014', action: 'ShipmentCreated' },
    ],
  },
];

/* ========================================================================
 * 5. 事件规则（因果规则）
 * ======================================================================== */
export const RULES: EventRule[] = [
  /* ---- 注文受付 ---- */
  {
    id: 'RL-0001', scope: { nodeIds: ['ND-0004'] }, when: { event: 'OrderSubmitted' },
    then: { setState: 'Running' }, description: '注文受付サービスが注文を受ける。', evidenceIds: ['EV-0003'],
  },
  /* ---- 在庫判定（肯定/否定の分岐） ---- */
  {
    id: 'RL-0002', scope: { nodeIds: ['ND-0006'] }, when: { event: 'StockCheck' },
    then: { setState: 'Running', emit: 'StockSufficient', emitTo: 'ND-0004', altEmit: 'StockInsufficient' },
    timeoutMs: 2000,
    description: '在庫判定を実行し、充足なら StockSufficient / 不足なら StockInsufficient を返す。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0007', scope: { nodeIds: ['ND-0004'] }, when: { event: 'StockInsufficient' },
    then: { setState: 'Failed', emit: 'OrderRejected', emitTo: 'ND-0004' },
    description: '在庫不足で明示的に拒否。OrderPlaced は発行しない。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0020', scope: { nodeIds: ['ND-0004'] }, when: { event: 'StockSufficient' },
    then: { setState: 'Running' }, description: '在庫充足で決済へ進む。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0021', scope: { nodeIds: ['ND-0006'] }, when: { event: 'StockRead' },
    then: { setState: 'Running' }, description: '在庫ストア読み取り。', evidenceIds: ['EV-0003'],
  },
  /* ---- 決済（呼び出し側リトライ） ---- */
  {
    id: 'RL-0003', scope: { nodeIds: ['ND-0009'] }, when: { event: 'PaymentRequest' },
    then: { setState: 'Running' }, timeoutMs: 3000,
    retry: { max: 2, backoffMs: [500, 1500], origin: 'PaymentRequest' },
    description: '決済サービスが入力を受け付け、ゲートウェイへ呼び出す。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0004', scope: { nodeIds: ['ND-0009'] }, when: { event: 'Timeout' },
    then: { setState: 'Waiting' },
    retry: { max: 2, backoffMs: [500, 1500], origin: 'PaymentRequest' },
    description: 'ゲートウェイが応答しない。待機状態でバックオフし、リトライ回数を消化する。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0005', scope: { nodeIds: ['ND-0009'] }, when: { event: 'PaymentFailed' },
    then: { setState: 'Waiting' },
    retry: { max: 2, backoffMs: [500, 1500], origin: 'PaymentRequest' },
    description: '決済失敗。有界リトライへ入る。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0029', scope: { nodeIds: ['ND-0010'] }, when: { event: 'ChargeRequest' },
    then: { setState: 'Running', emit: 'PaymentCaptured', emitTo: 'ND-0009' },
    description: 'ゲートウェイが課金を成功させ、結果を返す。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0030', scope: { nodeIds: ['ND-0010'] }, when: { event: 'PaymentFailed' },
    then: { setState: 'Failed', emit: 'PaymentFailed', emitTo: 'ND-0009' },
    description: 'ゲートウェイが課金を失敗させ、呼び出し側へ失敗を返す。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0017', scope: { nodeIds: ['ND-0009'] }, when: { event: 'PaymentCaptured' },
    then: { setState: 'Completed', emit: 'PaymentResult', emitTo: 'ND-0004' },
    description: '決済成功。注文側へ結果を返す。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0018', scope: { nodeIds: ['ND-0004'] }, when: { event: 'PaymentResult' },
    then: { setState: 'Running' }, description: '決済結果を受領。', evidenceIds: ['EV-0003'],
  },
  /* ---- 補償 ---- */
  {
    id: 'RL-0025', scope: { nodeIds: ['ND-0009'] }, when: { event: 'PaymentRetryExhausted' },
    then: { setState: 'Failed', emit: 'OrderCompensationRequired', emitTo: 'ND-0004' },
    description: 'リトライ全滅。補償を要求する。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0026', scope: { nodeIds: ['ND-0004'] }, when: { event: 'OrderCompensationRequired' },
    then: { setState: 'Failed', emit: 'OrderCompensationRequired', emitTo: 'ND-0012' },
    description: '注文側がフルフィルメントへ補償を依頼する。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0006', scope: { nodeIds: ['ND-0012'] }, when: { event: 'OrderCompensationRequired' },
    then: { setState: 'Recovered', emit: 'OrderCancelled', emitTo: 'ND-0004' },
    description: 'フルフィルメントが注文を取り消し、回復状態へ。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0027', scope: { nodeIds: ['ND-0004'] }, when: { event: 'OrderCancelled' },
    then: { setState: 'Rejected' }, description: '補償完了で注文は不成立。', evidenceIds: ['EV-0003'],
  },
  /* ---- イベントバス → フルフィルメント ---- */
  {
    id: 'RL-0008', scope: { nodeIds: ['ND-0013'] }, when: { event: 'OrderPlaced' },
    then: { setState: 'Running', emit: 'OrderPlaced', emitTo: 'ND-0012' },
    description: 'イベントバスが OrderPlaced を配送する。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0019', scope: { nodeIds: ['ND-0013'] }, when: { event: 'PaymentCaptured' },
    then: { setState: 'Running' }, description: 'バスが決済成立イベントを受信。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0009', scope: { nodeIds: ['ND-0012'] }, when: { event: 'OrderPlaced' },
    then: { setState: 'Running', emit: 'ShipmentCreated', emitTo: 'ND-0014' },
    description: 'フルフィルメントが注文を処理し、発送記録を保存する。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0014', scope: { nodeIds: ['ND-0014'] }, when: { event: 'ShipmentCreated' },
    then: { setState: 'Completed', emit: 'ShipmentCreated', emitTo: 'ND-0012' },
    description: '発送記録が確定し、完了を返す。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0024', scope: { nodeIds: ['ND-0012'] }, when: { event: 'ShipmentCreated' },
    then: { setState: 'Completed' }, description: '発送確定でフルフィルメント完了。', evidenceIds: ['EV-0003'],
  },
  /* ---- リスク評価（劣化：注文は止めない） ---- */
  {
    id: 'RL-0010', scope: { nodeIds: ['ND-0017'] }, when: { event: 'RiskScoreRequest' },
    then: { setState: 'Running' }, timeoutMs: 2000,
    description: 'リスク評価を実行。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0011', scope: { nodeIds: ['ND-0017'] }, when: { event: 'RiskScoreTimeout' },
    then: { setState: 'Failed', emit: 'FraudDegraded', emitTo: 'ND-0012' },
    description: '評価がタイムアウト。劣化イベントのみ発行し、流程は継続する。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0023', scope: { nodeIds: ['ND-0012'] }, when: { event: 'FraudDegraded' },
    then: { setState: 'Running' }, description: '劣化通知を受領してもフルフィルメントは継続。', evidenceIds: ['EV-0003'],
  },
  /* ---- 通知 ---- */
  {
    id: 'RL-0012', scope: { nodeIds: ['ND-0015'] }, when: { event: 'NotificationRequest' },
    then: { setState: 'Running' }, timeoutMs: 5000, description: '通知派発。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0022', scope: { nodeIds: ['ND-0016'] }, when: { event: 'ProviderDeliver' },
    then: { setState: 'Completed', emit: 'NotificationSent', emitTo: 'ND-0015' },
    description: '外部プロバイダが配信完了。', evidenceIds: ['EV-0003'],
  },
  {
    id: 'RL-0013', scope: { nodeIds: ['ND-0015'] }, when: { event: 'NotificationSent' },
    then: { setState: 'Completed' }, description: '通知完了。', evidenceIds: ['EV-0003'],
  },
];

export const CASES: Case[] = [
  {
    id: 'CS-0001', kind: 'Normal', name: '通常注文が成立する', origin: 'DesignedSimulation',
    description: '在庫充足・決済成功・フルフィルメント完了まで 至る正常系。',
    trigger: { nodeId: 'ND-0004', event: 'OrderSubmitted' },
    expectedOutcome: '注文状態 Completed、ShipmentCreated が 1 件。注文履歴から状態を確認できる。',
    requirementIds: ['REQ-001', 'REQ-006'], faults: [],
  },
  {
    id: 'CS-0002', kind: 'Abnormal', name: '在庫不足で拒否される', origin: 'DesignedSimulation',
    description: '在庫判定が false を返し OrderRejected。OrderPlaced は発行されない。',
    trigger: { nodeId: 'ND-0004', event: 'OrderSubmitted' },
    expectedOutcome: '注文状態 Rejected、OrderPlaced 0 件。',
    requirementIds: ['REQ-004'], faults: [{ targetNodeId: 'ND-0006', type: 'Fail', count: 1, mode: 'BusinessReject', degradeEvent: 'StockInsufficient' }],
  },
  {
    id: 'CS-0003', kind: 'Boundary', name: '在庫がちょうど 1 件の境界', origin: 'DesignedSimulation',
    description: '在庫数が要求数と等しい場合は充足とみなす。',
    trigger: { nodeId: 'ND-0004', event: 'OrderSubmitted' },
    expectedOutcome: '在庫充足と判定され決済へ進む。',
    requirementIds: ['REQ-004'], faults: [],
  },
  {
    id: 'CS-0004', kind: 'Concurrent', name: '同時注文が在庫を競合する', origin: 'DesignedSimulation',
    description: '2 件が同時に在庫を取りAddon 1 件だけ成功する。',
    trigger: { nodeId: 'ND-0004', event: 'OrderSubmitted' },
    expectedOutcome: '片方のみ成立、もう片方は拒否。',
    requirementIds: ['REQ-001'], faults: [{ targetNodeId: 'ND-0004', type: 'ResourceExhaust', count: 2, mode: 'CalleeDegrade', degradeEvent: 'OrderBusy' }],
  },
  {
    id: 'CS-0005', kind: 'Delay', name: '決済ゲートウェイが遅延する', origin: 'DesignedSimulation',
    description: '決済応答が遅延するがタイムアウト未満。',
    trigger: { nodeId: 'ND-0004', event: 'OrderSubmitted' },
    expectedOutcome: '遅延時間内に完了し、Completed へ到達する。',
    requirementIds: ['REQ-003'], faults: [{ targetNodeId: 'ND-0010', type: 'Delay', delayMs: 1200, count: 1, mode: 'CallerRetry' }],
  },
  {
    id: 'CS-0006', kind: 'Timeout', name: '決済ゲートウェイがタイムアウトする', origin: 'DesignedSimulation',
    description: '決済が 3 秒でタイムアウトしリトライへ入る。',
    trigger: { nodeId: 'ND-0004', event: 'OrderSubmitted' },
    expectedOutcome: 'Waiting 状態になりリトライイベントが発生する。',
    requirementIds: ['REQ-003'], faults: [{ targetNodeId: 'ND-0010', type: 'Timeout', count: 1, mode: 'CallerRetry' }],
  },
  {
    id: 'CS-0007', kind: 'Timeout', name: 'リスク評価がタイムアウトする（劣化）', origin: 'DesignedSimulation',
    description: 'Fraud Scorer が 2 秒でタイムアウト。',
    trigger: { nodeId: 'ND-0004', event: 'OrderSubmitted' },
    expectedOutcome: '注文は Failed にならず、FraudDegraded が 1 件記録される。',
    requirementIds: ['REQ-005'], faults: [{ targetNodeId: 'ND-0017', type: 'Timeout', count: 1, mode: 'CalleeDegrade', degradeEvent: 'RiskScoreTimeout' }],
  },
  {
    id: 'CS-0008', kind: 'DuplicateDelivery', name: 'イベントが重複配送される', origin: 'DesignedSimulation',
    description: 'OrderPlaced が 2 回届く。',
    trigger: { nodeId: 'ND-0004', event: 'OrderSubmitted' },
    expectedOutcome: '冪等性により状態転移と副作用は 1 回だけ適用される。',
    requirementIds: ['REQ-002'], faults: [{ targetEdgeId: 'ED-0012', type: 'Duplicate', count: 2 }],
  },
  {
    id: 'CS-0009', kind: 'OutOfOrder', name: 'イベントが順序不同で届く', origin: 'DesignedSimulation',
    description: 'PaymentCaptured が OrderPlaced より先に届く。',
    trigger: { nodeId: 'ND-0004', event: 'OrderSubmitted' },
    expectedOutcome: '早期イベントは保留され、正しい順序で適用される。',
    requirementIds: ['REQ-002'], faults: [{ targetEdgeId: 'ED-0011', type: 'OutOfOrder', count: 1 }],
    ordering: { nodeId: 'ND-0013', waitsFor: 'OrderPlaced' },
  },
  {
    id: 'CS-0010', kind: 'FailurePropagation', name: '決済失敗が上流へ伝播する', origin: 'DesignedSimulation',
    description: '決済失敗で Order Intake が Failed へ。',
    trigger: { nodeId: 'ND-0004', event: 'OrderSubmitted' },
    expectedOutcome: 'Order Intake が Failed、補償要求が発行される。',
    requirementIds: ['REQ-003'], faults: [{ targetNodeId: 'ND-0010', type: 'Fail', count: 3, mode: 'CallerRetry' }],
  },
  {
    id: 'CS-0011', kind: 'Retry', name: 'リトライで回復する', origin: 'DesignedSimulation',
    description: '1 回失敗後 2 回目に成功。',
    trigger: { nodeId: 'ND-0004', event: 'OrderSubmitted' },
    expectedOutcome: 'Recovered または Completed へ到達し、リトライ回数が記録される。',
    requirementIds: ['REQ-003'], faults: [{ targetNodeId: 'ND-0010', type: 'Fail', count: 1, mode: 'CallerRetry' }],
  },
  {
    id: 'CS-0012', kind: 'Recovery', name: '補償により回復する', origin: 'DesignedSimulation',
    description: '決済全滅後、フルフィルメントが注文を取り消す。',
    trigger: { nodeId: 'ND-0004', event: 'OrderSubmitted' },
    expectedOutcome: 'OrderCompensationRequired と OrderCancelled が発生し、Recovered へ。',
    requirementIds: ['REQ-003'], faults: [{ targetNodeId: 'ND-0010', type: 'Fail', count: 5, mode: 'CallerRetry' }],
  },
  {
    id: 'CS-0013', kind: 'Compensation', name: '補償 Edge が元の Edge を残す', origin: 'DesignedSimulation',
    description: '補償は別 Edge として発行され、元の ED-0009 は削除されない。',
    trigger: { nodeId: 'ND-0004', event: 'OrderSubmitted' },
    expectedOutcome: '元 Edge は存在し、補償 Edge が追加されている。',
    requirementIds: ['REQ-003'], faults: [{ targetNodeId: 'ND-0010', type: 'Fail', count: 5, mode: 'CallerRetry' }],
  },
  {
    id: 'CS-0014', kind: 'ResourceContention', name: 'イベントバスが飽和する', origin: 'DesignedSimulation',
    description: 'バス遅延でフルフィルメントが遅れて開始する。',
    trigger: { nodeId: 'ND-0004', event: 'OrderSubmitted' },
    expectedOutcome: 'Waiting 状態で待ち，随即失敗には至らない。',
    requirementIds: ['REQ-001'], faults: [{ targetNodeId: 'ND-0013', type: 'ResourceExhaust', count: 1, mode: 'CalleeDegrade', degradeEvent: 'BusCongested' }],
  },
  {
    id: 'CS-0015', kind: 'Combined', name: '複合障害（決済 timeout + 通知失敗）', origin: 'DesignedSimulation',
    description: '決済はリトライで回復するが通知は失敗する。',
    trigger: { nodeId: 'ND-0004', event: 'OrderSubmitted' },
    expectedOutcome: '注文は Completed、通知のみ Failed。',
    requirementIds: ['REQ-003'], faults: [{ targetNodeId: 'ND-0010', type: 'Timeout', count: 1, mode: 'CallerRetry' }, { targetNodeId: 'ND-0016', type: 'Fail', count: 1, mode: 'CalleeDegrade', degradeEvent: 'ProviderFailed' }],
  },
];

/* ========================================================================
 * 7. 屏幕 / 组件 / 原型
 * ======================================================================== */
export const SCREENS: Screen[] = [
  { id: 'SC-0001', name: 'Storefront', route: '/', requirementIds: ['REQ-001', 'REQ-002'], componentIds: ['CP-0001', 'CP-0002', 'CP-0003'], states: ['Loading', 'Ready', 'Empty'] },
  { id: 'SC-0002', name: 'Checkout', route: '/checkout', requirementIds: ['REQ-001', 'REQ-002', 'REQ-003', 'REQ-004', 'REQ-005'], componentIds: ['CP-0004', 'CP-0005', 'CP-0006'], states: ['Editing', 'Validating', 'Submitting', 'Accepted', 'Rejected', 'Waiting'] },
  { id: 'SC-0003', name: 'Order Status', route: '/orders/:id', requirementIds: ['REQ-006'], componentIds: ['CP-0007', 'CP-0008'], states: ['Loading', 'Paid', 'Shipped', 'Cancelled'] },
];

export const COMPONENTS: Component[] = [
  { id: 'CP-0001', name: 'ProductList', category: 'widget', widgetType: 'List', props: { items: 'mock' }, screenIds: ['SC-0001'] },
  { id: 'CP-0002', name: 'SearchBox', category: 'widget', widgetType: 'Input', props: { placeholder: '商品を検索' }, screenIds: ['SC-0001'] },
  { id: 'CP-0003', name: 'AddToCartButton', category: 'widget', widgetType: 'Button', props: { label: 'カートに入れる' }, screenIds: ['SC-0001'] },
  { id: 'CP-0004', name: 'OrderForm', category: 'widget', widgetType: 'Textarea', props: { label: 'ご注文内容' }, screenIds: ['SC-0002'] },
  { id: 'CP-0005', name: 'PaymentSelector', category: 'widget', widgetType: 'Radio', props: { options: ['カード', 'コード決済'] }, screenIds: ['SC-0002'] },
  { id: 'CP-0006', name: 'SubmitOrderButton', category: 'widget', widgetType: 'Button', props: { label: '注文を確定する' }, screenIds: ['SC-0002'] },
  { id: 'CP-0007', name: 'OrderStatusCard', category: 'widget', widgetType: 'Card', props: {}, screenIds: ['SC-0003'] },
  { id: 'CP-0008', name: 'CancelOrderButton', category: 'widget', widgetType: 'Button', props: { label: '注文をキャンセル' }, screenIds: ['SC-0003'] },
];

/* ========================================================================
 * 8. 5D 干预与自定义元素
 * ======================================================================== */
export const CUSTOM_ELEMENTS: CustomElement[] = [
  {
    elementId: 'XE-0001', kind: 'CircuitBreaker',
    typedInputPorts: [{ name: 'in', type: 'PaymentAuthorization' }],
    typedOutputPorts: [{ name: 'out', type: 'PaymentResult' }, { name: 'trip', type: 'CircuitOpen' }],
    stateMachine: {
      initial: 'Closed',
      states: ['Closed', 'Open', 'HalfOpen'],
      transitions: [
        { from: 'Closed', to: 'Open', event: 'FailureThresholdReached' },
        { from: 'Open', to: 'HalfOpen', event: 'CooldownElapsed' },
        { from: 'HalfOpen', to: 'Closed', event: 'SuccessProbe' },
        { from: 'HalfOpen', to: 'Open', event: 'FailureProbe' },
      ],
    },
    guardAst: 'failures >= threshold && cooldownElapsed(now)',
    eventHandlers: [
      { event: 'FailureThresholdReached', setState: 'Open', emit: 'CircuitOpen' },
      { event: 'CooldownElapsed', setState: 'HalfOpen' },
      { event: 'SuccessProbe', setState: 'Closed' },
    ],
    errorRules: [{ on: 'FailureProbe', setState: 'Open' }],
    resourceLimits: { maxConcurrent: 1, timeoutMs: 3000 },
    terminationCondition: 'Open 状態で無限に再試行しない（cooldown 後に 1 回だけ half-open 遷移）',
  },
  {
    elementId: 'XE-0002', kind: 'Validator',
    typedInputPorts: [{ name: 'in', type: 'OrderCommand' }],
    typedOutputPorts: [{ name: 'ok', type: 'OrderCommand' }, { name: 'ng', type: 'ValidationError' }],
    stateMachine: { initial: 'Idle', states: ['Idle', 'Validating', 'Pass', 'Fail'], transitions: [{ from: 'Idle', to: 'Validating', event: 'Validate' }, { from: 'Validating', to: 'Pass', event: 'Valid' }, { from: 'Validating', to: 'Fail', event: 'Invalid' }] },
    guardAst: 'items.length > 0 && amount > 0',
    eventHandlers: [{ event: 'Valid', setState: 'Pass' }, { event: 'Invalid', setState: 'Fail' }],
    errorRules: [{ on: 'Invalid', setState: 'Fail' }],
    resourceLimits: { timeoutMs: 500 },
    terminationCondition: '1 回の検証で Pass か Fail に必ず到達する',
  },
];

export const INTERVENTIONS: Intervention[] = [
  { id: 'IV-0001', op: 'DisableNode', targetId: 'ND-0017', note: 'リスク評価を無効化し、劣化パスと正常パスの差を観測する。' },
  { id: 'IV-0002', op: 'ChangeTimeout', targetId: 'ND-0009', params: { timeoutMs: 1000 }, note: '決済タイムアウトを 3000ms → 1000ms に短縮。' },
  { id: 'IV-0003', op: 'InsertElement', targetId: 'ED-0009', element: CUSTOM_ELEMENTS[0], note: '決済経路にサーキットブレーカを挿入し A→X→B に再配線する。' },
  { id: 'IV-0004', op: 'DisableEdge', targetId: 'ED-0014', note: 'リスク評価呼び出しを遮断（ND-0012 → ND-0017）。' },
  { id: 'IV-0005', op: 'ChangeDelay', targetId: 'ND-0010', params: { delayMs: 2500 }, note: '決済応答を 2500ms 遅延させタイムアウト境界を跨ぐ。' },
];

export const SCENARIO_DELTAS: ScenarioGraphDelta[] = [
  {
    id: 'SG-0001', caseId: 'CS-0007', ops: [INTERVENTIONS[0]], rewrites: [],
  },
  {
    id: 'SG-0002', caseId: 'CS-0006', ops: [INTERVENTIONS[1]], rewrites: [],
  },
  {
    id: 'SG-0003', caseId: 'CS-0010', ops: [INTERVENTIONS[2]], rewrites: [
      {
        removedEdgeIds: ['ED-0009'],
        addedEdges: [{ id: 'ED-9001', sourceId: 'ND-0009', targetId: 'XE-0001', type: 'Synchronous', directed: true }],
        reason: 'InsertElement: 決済経路を ND-0009 → XE-0001 に差し替え。旧 Edge は delta 内では無効化される（FactGraph では不変）。',
      },
    ],
  },
  {
    id: 'SG-0004', caseId: 'CS-0005', ops: [INTERVENTIONS[4]], rewrites: [],
  },
];

/* ========================================================================
 * 9. 图定义（14 种图类型各一）
 * ======================================================================== */
function mkDiagram(id: string, type: DiagramType, title: string, elementIds: string[], evidenceIds: string[]): Diagram {
  return { id, type, title, elementIds, layout: { kind: 'auto', positions: {} }, revision: 'atlas-v10.0', evidenceIds };
}

export const DIAGRAMS: Diagram[] = [
  mkDiagram('DG-0001', 'UML_Class', 'Order Domain Classes', ['ND-0004', 'ND-0005', 'ND-0006', 'ND-0009', 'ND-0012', 'ND-0014'], ['EV-0005']),
  mkDiagram('DG-0002', 'UML_Component', 'Component Architecture', ['ND-0004', 'ND-0009', 'ND-0012', 'ND-0013', 'ND-0015'], ['EV-0002']),
  mkDiagram('DG-0003', 'UML_Package', 'Bounded Contexts', ['ND-0004', 'ND-0009', 'ND-0012'], ['EV-0002']),
  mkDiagram('DG-0004', 'UML_Sequence', 'Place Order Sequence', ['ND-0002', 'ND-0004', 'ND-0006', 'ND-0009', 'ND-0010', 'ND-0013', 'ND-0012'], ['EV-0004']),
  mkDiagram('DG-0005', 'UML_State', 'Order Lifecycle', ['ND-0004'], ['EV-0006']),
  mkDiagram('DG-0006', 'UML_Activity', 'Order Fulfilment Activity', ['ND-0004', 'ND-0006', 'ND-0009', 'ND-0012'], ['EV-0002']),
  mkDiagram('DG-0007', 'UML_Deployment', 'Runtime Deployment', ['ND-0004', 'ND-0009', 'ND-0012', 'ND-0013'], ['EV-0002']),
  mkDiagram('DG-0008', 'UML_UseCase', 'Customer Use Cases', ['ND-0001', 'ND-0002', 'ND-0003'], ['EV-0001']),
  mkDiagram('DG-0009', 'ER', 'Order Data Model', ['ND-0005', 'ND-0007', 'ND-0014'], ['EV-0005']),
  mkDiagram('DG-0010', 'DFD', 'Order Data Flow (L0)', ['ND-0002', 'ND-0004', 'ND-0009', 'ND-0012', 'ND-0016'], ['EV-0002']),
  mkDiagram('DG-0011', 'BPMN', 'Order Fulfilment Process', ['ND-0004', 'ND-0009', 'ND-0012'], ['EV-0002']),
  mkDiagram('DG-0012', 'Security', 'Trust Boundaries', ['ND-0002', 'ND-0004', 'ND-0009', 'ND-0011', 'ND-0010'], ['EV-0002']),
  mkDiagram('DG-0013', 'Network', 'Service Network', ['ND-0002', 'ND-0004', 'ND-0009', 'ND-0010', 'ND-0013', 'ND-0016'], ['EV-0002']),
  mkDiagram('DG-0014', 'DataFlow', 'Order Event Data Flow', ['ND-0004', 'ND-0013', 'ND-0012', 'ND-0014'], ['EV-0002']),
];

/* ========================================================================
 * 10. 测试契约
 * ======================================================================== */
export const TESTS: TestContract[] = [
  { id: 'TC-0001', kind: 'IT', title: '通常注文が成立する', requirementIds: ['REQ-001'], caseIds: ['CS-0001'], preconditions: ['在庫 3 個', '決済ゲートウェイ正常'], steps: ['注文を送信する'], expected: '注文状態 Completed / ShipmentCreated 1 件', status: 'NOT_TESTED' },
  { id: 'TC-0002', kind: 'IT', title: '在庫不足で拒否される', requirementIds: ['REQ-004'], caseIds: ['CS-0002'], preconditions: ['在庫 0 個'], steps: ['注文を送信する'], expected: '409 / OrderPlaced 0 件', status: 'NOT_TESTED' },
  { id: 'TC-0003', kind: 'IT', title: '冪等キーで重複請求されない', requirementIds: ['REQ-002'], caseIds: ['CS-0008'], preconditions: ['同一 idempotencyKey'], steps: ['2 回送信する'], expected: '課金は 1 回のみ', status: 'NOT_TESTED' },
  { id: 'TC-0004', kind: 'IT', title: '順序不同イベントが保留される', requirementIds: ['REQ-002'], caseIds: ['CS-0009'], preconditions: ['总线遅延'], steps: ['PaymentCaptured を先行させる'], expected: '正しい順序で適用される', status: 'NOT_TESTED' },
  { id: 'TC-0005', kind: 'ST', title: '決済タイムアウトでリトライする', requirementIds: ['REQ-003'], caseIds: ['CS-0006'], preconditions: ['ゲートウェイ無応答'], steps: ['注文を送信する'], expected: 'Waiting + リトライイベント', status: 'NOT_TESTED' },
  { id: 'TC-0006', kind: 'ST', title: 'リトライ全滅で補償が走る', requirementIds: ['REQ-003'], caseIds: ['CS-0012'], preconditions: ['ゲートウェイ恒久失敗'], steps: ['注文を送信する'], expected: 'OrderCompensationRequired → OrderCancelled', status: 'NOT_TESTED' },
  { id: 'TC-0007', kind: 'ST', title: 'リスク評価 timeout でも注文は継続する', requirementIds: ['REQ-005'], caseIds: ['CS-0007'], preconditions: ['Fraud Scorer 無応答'], steps: ['注文を送信する'], expected: 'Failed にならず FraudDegraded 1 件', status: 'NOT_TESTED' },
  { id: 'TC-0008', kind: 'UAT', title: '注文履歴から状態を確認できる', requirementIds: ['REQ-006'], caseIds: ['CS-0001'], preconditions: ['注文済み'], steps: ['注文履歴を開く'], expected: 'ScreenState が取得できる', status: 'NOT_TESTED' },
  { id: 'TC-0009', kind: 'UT', title: 'エッジ重複判定', requirementIds: ['REQ-002'], caseIds: [], preconditions: [], steps: ['同一 (source,target,type) の Edge を追加'], expected: 'MultiEdge として保持', status: 'NOT_TESTED' },
  { id: 'TC-0010', kind: 'UT', title: '自己ループ検出', requirementIds: [], caseIds: [], preconditions: [], steps: ['source==target の Edge を追加'], expected: 'SelfLoop として保持', status: 'NOT_TESTED' },
  { id: 'TC-0011', kind: 'UT', title: '干渉は FactGraph を変更しない', requirementIds: [], caseIds: [], preconditions: [], steps: ['InsertElement 干渉を適用'], expected: 'FactGraph の Edge 集合は不変', status: 'NOT_TESTED' },
  { id: 'TC-0012', kind: 'IT', title: 'イベント再生が 3 回一致する', requirementIds: [], caseIds: ['CS-0001'], preconditions: ['同一シード'], steps: ['3 回再生'], expected: '3 回とも同一 Trace', status: 'NOT_TESTED' },
];

/* ========================================================================
 * 11. 空间投影（3D）
 * ======================================================================== */
export interface SpatialRoom {
  roomId: string; floorId: string; buildingId: string;
  origin: [number, number, number]; size: [number, number, number];
  nodeIds: string[];
  /** 语义说明：この部屋が何を表すか */
  label: string;
}

export const SPATIAL: { buildings: { id: string; name: string; origin: [number, number, number]; size: [number, number, number] }[]; floors: { id: string; buildingId: string; name: string; level: number; origin: [number, number, number]; size: [number, number, number] }[]; rooms: SpatialRoom[]; nodePositions: Record<string, [number, number, number]> } = {
  buildings: [
    { id: 'CT-BLD-01', name: 'Customer Facing', origin: [-26, 0, 0], size: [20, 16, 16] },
    { id: 'CT-BLD-02', name: 'Order Core', origin: [0, 0, 0], size: [20, 16, 16] },
    { id: 'CT-BLD-03', name: 'Fulfilment & Ops', origin: [26, 0, 0], size: [20, 16, 16] },
  ],
  floors: [
    { id: 'CT-FLR-01', buildingId: 'CT-BLD-01', name: 'Web Storefront', level: 0, origin: [-26, 0, 0], size: [20, 4, 16] },
    { id: 'CT-FLR-02', buildingId: 'CT-BLD-01', name: 'Customer Account', level: 1, origin: [-26, 4, 0], size: [20, 4, 16] },
    { id: 'CT-FLR-03', buildingId: 'CT-BLD-02', name: 'Order Intake', level: 0, origin: [0, 0, 0], size: [20, 4, 16] },
    { id: 'CT-FLR-04', buildingId: 'CT-BLD-02', name: 'Payment', level: 1, origin: [0, 4, 0], size: [20, 4, 16] },
    { id: 'CT-FLR-05', buildingId: 'CT-BLD-03', name: 'Fulfilment', level: 0, origin: [26, 0, 0], size: [20, 4, 16] },
  ],
  rooms: [
    { roomId: 'CT-RM-01', floorId: 'CT-FLR-01', buildingId: 'CT-BLD-01', origin: [-24, 0, 0], size: [8, 3, 8], nodeIds: ['ND-0001', 'ND-0002'], label: 'ストアフロント' },
    { roomId: 'CT-RM-02', floorId: 'CT-FLR-02', buildingId: 'CT-BLD-01', origin: [-14, 0, 0], size: [6, 3, 8], nodeIds: ['ND-0003'], label: 'アカウント' },
    { roomId: 'CT-RM-03', floorId: 'CT-FLR-03', buildingId: 'CT-BLD-02', origin: [-8, 0, 0], size: [12, 3, 10], nodeIds: ['ND-0004', 'ND-0005', 'ND-0006', 'ND-0007', 'ND-0008'], label: '注文受付' },
    { roomId: 'CT-RM-04', floorId: 'CT-FLR-04', buildingId: 'CT-BLD-02', origin: [2, 0, 0], size: [10, 3, 10], nodeIds: ['ND-0009', 'ND-0010', 'ND-0011'], label: '決済' },
    { roomId: 'CT-RM-05', floorId: 'CT-FLR-05', buildingId: 'CT-BLD-03', origin: [22, 0, 0], size: [16, 3, 12], nodeIds: ['ND-0012', 'ND-0013', 'ND-0014', 'ND-0015', 'ND-0016', 'ND-0017'], label: 'フルフィルメント' },
  ],
  nodePositions: {
    'ND-0001': [-22, 1.5, -2], 'ND-0002': [-18, 1.5, 2],
    'ND-0003': [-13, 1.5, 0],
    'ND-0004': [-6, 1.5, -3], 'ND-0005': [-2, 1.5, 3], 'ND-0006': [-6, 1.5, 2],
    'ND-0007': [0, 1.5, 4], 'ND-0008': [-2, 1.5, -3],
    'ND-0009': [4, 1.5, -3], 'ND-0010': [10, 1.5, -3], 'ND-0011': [4, 1.5, 3],
    'ND-0012': [26, 1.5, -3], 'ND-0013': [30, 1.5, 3], 'ND-0014': [26, 1.5, 4],
    'ND-0015': [34, 1.5, -2], 'ND-0016': [38, 1.5, 0], 'ND-0017': [30, 1.5, -4],
  },
};

/* ========================================================================
 * 12. 追踪矩阵
 * ======================================================================== */
export interface TraceRow {
  requirementId: string; promptIds: string[]; nodeIds: string[]; edgeIds: string[];
  screenIds: string[]; portIds: string[];
  diagramIds: string[]; apiIds: string[]; dbTableIds: string[]; caseIds: string[]; testIds: string[];
}

export const TRACEABILITY: TraceRow[] = REQUIREMENTS.map((r) => {
  const promptIds = PROMPTS.filter((p) => p.requirementIds.includes(r.id)).map((p) => p.id);
  const nodeIds = Array.from(new Set(PROMPTS.filter((p) => p.requirementIds.includes(r.id)).flatMap((p) => p.nodeEdgeIds.filter((x) => x.startsWith('ND-')))));
  const edgeIds = Array.from(new Set(PROMPTS.filter((p) => p.requirementIds.includes(r.id)).flatMap((p) => p.nodeEdgeIds.filter((x) => x.startsWith('ED-')))));
  const caseIds = CASES.filter((c) => c.requirementIds.includes(r.id)).map((c) => c.id);
  // Screen / Port も追跡鎖に含める（v10 trace_chain: ... ↔ Screen/Node/Edge/Port）。
  const screenIds = SCREENS.filter((s) => s.requirementIds.includes(r.id)).map((s) => s.id);
  const portIds = Array.from(new Set(
    nodeIds.flatMap((nid) => PORTS.filter((p) => p.nodeId === nid).map((p) => p.id)),
  ));
  return {
    requirementId: r.id, promptIds, nodeIds, edgeIds, screenIds, portIds,
    diagramIds: DIAGRAMS.filter((d) => d.elementIds.some((e) => nodeIds.includes(e))).map((d) => d.id),
    apiIds: nodeIds.includes('ND-0004') ? ['API-0001'] : nodeIds.includes('ND-0009') ? ['API-0002'] : nodeIds.includes('ND-0008') ? ['API-0004'] : [],
    dbTableIds: nodeIds.includes('ND-0005') ? ['TB-0001'] : nodeIds.includes('ND-0007') ? ['TB-0002'] : nodeIds.includes('ND-0014') ? ['TB-0003'] : [],
    caseIds, testIds: r.linkedTestIds,
  };
});

/* ---------- API / DB 表（Designed 契约） ---------- */
export const APIS = [
  { id: 'API-0001', method: 'POST', path: '/v1/orders', request: 'OrderCommand', response: 'OrderAccepted', errorCodes: ['409 INSUFFICIENT_STOCK', '422 VALIDATION_FAILED'], idempotency: 'Idempotency-Key header required', authN: 'Bearer (Token Vault 参照)', authZ: 'customer:order:create', nodeId: 'ND-0004', evidenceIds: ['EV-0004'] },
  { id: 'API-0002', method: 'POST', path: '/v1/payments/authorize', request: 'PaymentAuthorization', response: 'PaymentResult', errorCodes: ['402 PAYMENT_DECLINED', '504 GATEWAY_TIMEOUT'], idempotency: 'Idempotency-Key header required', authN: 'mTLS + Bearer', authZ: 'service:payment:authorize', nodeId: 'ND-0009', evidenceIds: ['EV-0004'] },
  { id: 'API-0003', method: 'GET', path: '/v1/orders/{orderId}', request: 'OrderId', response: 'OrderStatus', errorCodes: ['404 ORDER_NOT_FOUND'], idempotency: 'n/a (GET)', authN: 'Bearer', authZ: 'customer:order:read', nodeId: 'ND-0004', evidenceIds: ['EV-0004'] },
  { id: 'API-0004', method: 'GET', path: '/v1/inventory/{sku}', request: 'Sku', response: 'StockLevel', errorCodes: ['404 SKU_NOT_FOUND'], idempotency: 'n/a (GET)', authN: 'service token', authZ: 'service:inventory:read', nodeId: 'ND-0008', evidenceIds: ['EV-0004'] },
];

export const DB_TABLES = [
  { id: 'TB-0001', name: 'orders', pk: 'order_id', owner: 'Order Intake Service', nodeId: 'ND-0005', columns: [{ name: 'order_id', type: 'uuid', pk: true }, { name: 'customer_id', type: 'uuid', notNull: true }, { name: 'status', type: 'text', notNull: true }, { name: 'amount', type: 'numeric' }, { name: 'idempotency_key', type: 'text', notNull: true }, { name: 'created_at', type: 'timestamptz', notNull: true }], evidenceIds: ['EV-0005'] },
  { id: 'TB-0002', name: 'inventory_levels', pk: 'sku', owner: 'Inventory Store', nodeId: 'ND-0007', columns: [{ name: 'sku', type: 'text', pk: true }, { name: 'available', type: 'int', notNull: true }, { name: 'reserved', type: 'int', notNull: true }, { name: 'updated_at', type: 'timestamptz', notNull: true }], evidenceIds: ['EV-0005'] },
  { id: 'TB-0003', name: 'shipments', pk: 'shipment_id', owner: 'Fulfilment Service', nodeId: 'ND-0014', columns: [{ name: 'shipment_id', type: 'uuid', pk: true }, { name: 'order_id', type: 'uuid', notNull: true }, { name: 'carrier', type: 'text' }, { name: 'shipped_at', type: 'timestamptz' }], evidenceIds: ['EV-0005'] },
];

/* ========================================================================
 * 13. 信息放置矩阵（0D 无页面；1D–5D + Prototype）
 * ======================================================================== */
export interface PlacementRow { dimension: string; page: string; purpose: string; nav: boolean; }
export const PLACEMENT: PlacementRow[] = [
  { dimension: '0D', page: '(none)', purpose: '内部存在性门禁，不制作独立页面', nav: false },
  { dimension: '1D', page: '#/d1', purpose: 'Prompt 生成・編集・検証・コピー・差分・エクスポート', nav: true },
  { dimension: '2D', page: '#/d2', purpose: '全要素無限キャンバス + 独立專業図レビュー', nav: true },
  { dimension: '3D', page: '#/d3', purpose: '空間グラフ理論シーン', nav: true },
  { dimension: '4D', page: '#/d4', purpose: '同一シーン上のイベントトレース再生', nav: true },
  { dimension: '5D', page: '#/d5', purpose: '干渉・分岐・因果説明ラボ', nav: true },
  { dimension: 'Prototype', page: '#/prototype', purpose: 'Konva 多タブプロトタイプ作業区（独立第六次元の次元ではない）', nav: true },
];

/* ========================================================================
 * 汇总导出
 * ======================================================================== */
export const MODEL = {
  meta: {
    atlasVersion: 'v10.0',
    generatedAt: '2026-10-22T06:30:00+09:00',
    truthStatus: 'DESIGNED_ONLY',
    truthNote: '入力（参考リポジトリ / 対象 Git / ローカル工程 / 要件）はすべて空。存在するもの_DESIGNED_ であり、_Implemented_ ではない。',
    evidencePolicy: '全 Evidence は authoredByAtlas=true（図集自述）。外部事実は 0 件。',
  },
  evidence: EVIDENCE,
  nodes: NODES,
  ports: PORTS,
  edges: EDGES,
  containers: CONTAINERS,
  requirements: REQUIREMENTS,
  decisions: DECISIONS,
  prompts: PROMPTS,
  stateMachines: STATE_MACHINES,
  workflows: WORKFLOWS,
  rules: RULES,
  cases: CASES,
  screens: SCREENS,
  components: COMPONENTS,
  customElements: CUSTOM_ELEMENTS,
  interventions: INTERVENTIONS,
  scenarioDeltas: SCENARIO_DELTAS,
  diagrams: DIAGRAMS,
  tests: TESTS,
  spatial: SPATIAL,
  traceability: TRACEABILITY,
  apis: APIS,
  dbTables: DB_TABLES,
  placement: PLACEMENT,
};

export type AtlasModel = typeof MODEL;
