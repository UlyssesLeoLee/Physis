/**
 * 正式設計文書（ja-JP）の生成。
 *
 * 重要: 本スクリプトは **同じモデル源**（src/model/factory.ts）から生成する。
 * 手書きの別管理与すると models/ と実装が乖離する（対抗審査 A1 の教訓）。
 * したがって文書の数値・ID・契約は実行時モデルと必ず一致する。
 */
import { build } from 'esbuild';
import { writeFile, mkdir } from 'node:fs/promises';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const OUT = join(ROOT, 'docs', 'ja-JP');
await mkdir(OUT, { recursive: true });

async function load(entry) {
  const res = await build({
    entryPoints: [join(ROOT, entry)],
    bundle: true, format: 'esm', target: ['es2020'], platform: 'neutral',
    write: false, logLevel: 'warning',
  });
  const code = res.outputFiles[0].text;
  return import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
}

const { MODEL } = await load('src/model/factory.ts');
const { PROTO_PAGES, PROTO_GUARDS, PROTO_VARIANTS } = await load('src/model/prototype.ts');

const H = (title) => `# ${title}\n\n> 出典: Universal GemArc 5D Design Atlas v10.0 — 本書は ` +
  '`src/model/factory.ts`（単一事実源）から自動生成している。数値・ID は実行時モデルと一致する。\n' +
  '> 重要: 本図集の入力（参照リポジトリ / 対象 Git / ローカル工程 / 要件）は空である。' +
  '記載内容はすべて **Designed**（設計）であり、**Implemented** ではない。\n\n';

const files = {};

/* ---------------- 00 要件定義 ---------------- */
files['00_requirements.md'] = H('要件定義 / 業務要件 / 機能要件 / 非機能要件') + `
## 1. 要件一覧

| ID | 意図 | 測可能受入基準 | Non-Goals | 影響次元 | 関連 Case | 関連 Test |
| --- | --- | --- | --- | --- | --- | --- |
${MODEL.requirements.map((r) => `<a id="${r.id}"></a>` + `| **${r.id}** | ${r.intent} | ${r.measurableAcceptance.map((a) => `<br>・${a}`).join('')} | ${r.nonGoals.map((a) => `<br>・${a}`).join('')} | ${r.affectedDimensions.join(' / ')} | ${r.cases?.join(', ') ?? ''} | ${r.linkedTestIds.join(', ')} |`).join('\n')}

## 2. 出所（provenance）

${MODEL.requirements.map((r) => `- \`${r.id}\`: ${r.provenance}`).join('\n')}

## 3. 非機能要件（NFR）

| 区分 | 目標 | 状態 |
| --- | --- | --- |
| 性能 | 同期応答 p95 < 500ms / p99 < 1.5s（設計目標） | TBD — 実測環境未確定 |
| 可用性 | 外部依存の障害でも主流程は劣化付きで継続 | DEC-0003 で設計 |
| セキュリティ | TLS 1.3 既定 / 境界跨越は mTLS + スコープ RBAC | 設計済み・未実装 |
| 観測 | 3 本柱（metrics / logs / traces） | 設計済み・未実装 |
| 移管性 | file:// でオフライン動作 | **実測済み**（E2E J00） |

> NFR の数値は **未実測**である。実測値の記載を要するものは本欄で TBD とし、根拠学时と合否計画を記録すること。

## 4. 関連

- 追跡: \`16_traceability.md\`
- 試験: \`14_test_design.md\`
`;

/* ---------------- 01 用語集 ---------------- */
files['01_glossary.md'] = H('用語集') + `
| 用語 | 定義 | 関連要素 |
| --- | --- | --- |
| FactGraph | 設計の確定事実グラフ。5D の干渉で変更されない | \`src/model/graph.ts\` |
| ScenarioGraphDelta | 干渉の記録。FactGraph と分離して版管理する | \`applyDelta()\` |
| リング状態 | Idle / Running / Waiting / Completed / Failed / Recovered / Unknown | D3 / D5 の外枠表示 |
| Designed | 設計上存在するが未実装 | 本図集の事実状態の既定 |
| Implemented | 実装され、コード path:startLine-endLine と revision で証明できるもの | 本図集では **0 件** |
| DesignedSimulation | 決定論エンジンにより再計算された設計上仿真 | 全 ${MODEL.cases.length} Case |
| Unknown | 判定不能。Absent と区別する | 0D 存在性ゲート |
`;

/* ---------------- 02 基本設計（アーキテクチャ） ---------------- */
files['02_architecture.md'] = H('基本設計 / アーキテクチャ') + `
## 1. 意味階層

System → Building → Floor → Room → Node / Edge

| 種別 | 名称 | 親 | 意味 |
| --- | --- | --- | --- |
${MODEL.containers.map((c) => `| ${c.kind} | ${c.name} | ${c.parentId ?? '—'} | ${c.semanticNote} |`).join('\n')}

> 仮想空間は **意味投影** であり、物理配備の事実ではない（v10 3D.semantic_hierarchy）。

<a id="arch-orders"></a>
## 2. 実行時アーキテクチャ

\`\`\`mermaid
flowchart LR
  U([利用者]) --> E[envoy 独立 deployment]
  E --> Svc[業務 svc:// ClusterIP]
  Svc --> Bk[Backend]
  Bk --> DB[(DB)]
  Bk --> Bus[(Messaging)]
  Bk --> Ext[(外部統合)]
\`\`\`

- エッジ層は **envoy 独立 deployment** を既定とする（istio サイドカーの自動注入は既定外）。
- データ層は D2 の Work / Transaction / Master 三類で分離する。

## 3. ドメ上映射

| ドメイン | 色 | 該当ノード数 |
| --- | --- | ---: |
${Object.entries(MODEL.nodes.reduce((a, n) => { a[n.domainId] = (a[n.domainId] ?? 0) + 1; return a; }, {})).map(([k, v]) => `| ${k} | #${({ Core: '4C83FF', Interaction: '19AFA3', Data: '32B67A', Security: 'E8B34F', Intelligence: 'A276E8', Infrastructure: '8397B7', External: '38A6D6', Operations: 'D87792', Unknown: '81909F' })[k]} | ${v} |`).join('\n')}

## 4. 決定記録

${MODEL.decisions.map((d) => `### ${d.id} ${d.title}

- 文脈: ${d.context}
- 選択: ${d.choice}
- 代替: ${d.alternatives.join(' / ')}
- 結果: ${d.consequences}
- 状態: ${d.status}

`).join('\n')}
`;

/* ---------------- 03 詳細設計 ---------------- */
files['03_detailed_design.md'] = H('詳細設計') + `
## 1. ノード仕様

| ID | 名称 | 種別 | 役割 | ドメイン | 状態 | 検証 |
| --- | --- | --- | --- | --- | --- | --- |
${MODEL.nodes.map((n) => `| ${n.id} | ${n.name} | ${n.kind} | ${n.role} | ${n.domainId} | ${n.properties?.status ?? 'Designed'} | ${n.verification} |`).join('\n')}

## 2. ポート仕様

| ID | Node | name | dir | type |
| --- | --- | --- | --- | --- |
${MODEL.ports.map((p) => `| ${p.id} | ${p.nodeId} | ${p.name} | ${p.direction} | ${p.type} |`).join('\n')}

## 3. 辺仕様

| ID | source | target | type | guard | event | label |
| --- | --- | --- | --- | --- | --- | --- |
${MODEL.edges.map((e) => `| ${e.id} | ${e.sourceId} | ${e.targetId} | ${e.type} | ${e.guardId ?? '—'} | ${e.properties?.event ?? '—'} | ${e.properties?.label ?? '—'} |`).join('\n')}

## 4. ワークフロー

${MODEL.workflows.map((w) => `### ${w.id} ${w.name}

${w.steps.map((s) => `${s.seq}. \`${s.nodeId}\` — ${s.action}${s.guardId ? ` [${s.guardId}]` : ''}`).join('\n')}

`).join('\n')}
`;

/* ---------------- 04 画面設計 ---------------- */
files['04_screen_design.md'] = H('画面設計') + `
| Screen ID | 名称 | route | 状態 | コンポーネント | 要件 |
| --- | --- | --- | --- | --- | --- |
${MODEL.screens.map((s) => `| ${s.id} | ${s.name} | ${s.route} | ${s.states.join(' / ')} | ${s.componentIds.join(', ')} | ${s.requirementIds.join(', ')} |`).join('\n')}

## プロトタイプ画面（Konva 作業区）

| Page ID | 名称 | route | widget | action | fixture | 状態 |
| --- | --- | --- | ---: | ---: | ---: | --- |
${PROTO_PAGES.map((p) => `| ${p.id} | ${p.name} | ${p.route} | ${p.widgets.length} | ${p.actions.length} | ${p.fixtures.length} | ${p.states.join(' / ')} |`).join('\n')}

## レスポンシブ

${PROTO_VARIANTS.map((v) => `- ${v.name}: ${v.width}×${v.height}`).join('\n')}
`;

/* ---------------- 05 画面遷移 ---------------- */
files['05_screen_transition.md'] = H('画面遷移') + `
| from | event | action | to / 結果 |
| --- | --- | --- | --- |
${PROTO_PAGES.flatMap((p) => p.actions.map((a) => `| ${p.id} | ${a.on} (${a.from}) | ${a.op}${a.guard ? ` [guard ${a.guard}]` : ''} | ${a.params?.page ?? a.params?.state ?? a.params?.fixture ?? '—'} |`)).join('\n')}
`;

/* ---------------- 06 データモデル ---------------- */
files['06_data_model.md'] = H('データモデル') + `
## 1. 三分類

| 類 | 寿命 | 書き込み | 例 |
| --- | --- | --- | --- |
| Work | セッション束縛 | 任意（完了後清掃） | 編集下書き |
| Transaction | 永久 | 追記専用 | イベント履歴 |
| Master | 長期 | SCD Type 2 | 参照データ |

## 2. テーブル

${MODEL.dbTables.map((t) => `### ${t.id} ${t.name}（owner: ${t.owner}）

| column | type | 制約 |
| --- | --- | --- |
${t.columns.map((c) => `| ${c.name} | ${c.type} | ${c.pk ? 'PK' : ''}${c.notNull ? ' NOT NULL' : ''} |`).join('\n')}

`).join('\n')}
`;

/* ---------------- 07 API 設計 ---------------- */
files['07_api.md'] = H('API 設計') + `
| API ID | method | path | request | response | error codes | idempotency | authN | authZ | node |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
${MODEL.apis.map((a) => `<a id="${a.id.toLowerCase()}"></a>` + `| ${a.id} | ${a.method} | \`${a.path}\` | ${a.request} | ${a.response} | ${a.errorCodes.join('<br>') } | ${a.idempotency} | ${a.authN} | ${a.authZ} | ${a.nodeId} |`).join('\n')}

<a id="api-order-create"></a>
## 共通エンベロープ

\`\`\`json
{
  "request_id": "uuid",
  "trace_id": "w3c-tracecontext",
  "server_time": "ISO8601"
}
\`\`\`

## 設計上の注意

- 冪等キーは \`Idempotency-Key\` ヘッダ必須（REQ-002）。
- 本番 API は本図集から**呼ばない**。プロト_HEPPのモックは決定的 Fixture で代替する。
`;

/* ---------------- 08 シーケンス ---------------- */
files['08_sequence.md'] = H('シーケンス') + `
\`\`\`mermaid
sequenceDiagram
  participant C as Customer
  participant S as Storefront UI
  participant I as Order Intake
  participant K as Stock Check
  participant P as Payment
  participant G as Payment Gateway
  participant B as Event Bus
  participant F as Fulfilment
  C->>S: 注文する
  S->>I: POST /v1/orders
  I->>K: StockCheck
  K-->>I: StockSufficient / StockInsufficient
  I->>P: PaymentRequest
  P->>G: ChargeRequest
  G-->>P: PaymentCaptured
  P-->>I: PaymentResult
  I->>B: OrderPlaced
  B->>F: OrderPlaced
  F-->>I: ShipmentCreated
\`\`\`
`;

/* ---------------- 09 ER ---------------- */
files['09_er.md'] = H('ER（データモデル図）') + `
<a id="er-orders"></a>
${MODEL.dbTables.map((t) => `### ${t.name}（PK: ${t.pk}）

| column | type | 制約 |
| --- | --- | --- |
${t.columns.map((c) => `| ${c.name} | ${c.type} | ${c.pk ? 'PK' : ''}${c.notNull ? ' NOT NULL' : ''} |`).join('\n')}

`).join('\n')}
## 関係

- \`orders.order_id\` ← \`shipments.order_id\`（1 : 0..N）
- \`inventory_levels.sku\` は \`orders\` の商品明細と論理的に対応（設計上、外部キー未定義）

> ER 図の正本は 2D の独立図「Order Data Model」（DG-0009）で、基数 crow's foot 付き。
`;

/* ---------------- 10 状態遷移 ---------------- */
files['10_state.md'] = H('状態遷移') + `
${MODEL.stateMachines.map((sm) => `<a id="sm-order"></a>
## ${sm.id} ${sm.name}（node: ${sm.nodeId}）

- 初期状態: \`${sm.initial}\`
- 状態: ${sm.states.map((s) => `\`${s}\``).join(', ')}

| ID | from | event | to | guard | timeout |
| --- | --- | --- | --- | --- | --- |
${sm.transitions.map((t) => `| ${t.id} | ${t.from} | ${t.event} | ${t.to} | ${t.guardId ?? '—'} | ${t.timeoutMs ? t.timeoutMs + 'ms' : '—'} |`).join('\n')}

`).join('\n')}
## リング状態（3D 外枠）

Idle / Running / Waiting / Completed / Failed / Recovered / Unknown
`;

/* ---------------- 11 セキュリティ ---------------- */
files['11_security.md'] = H('セキュリティ設計') + `
| 境界 | 内側 | 越境制御 |
| --- | --- | --- |
| Internet (untrusted) | Storefront UI | HTTPS + Bearer |
| DMZ (semi-trusted) | Order Intake | 内部境界 |
| Private VPC (trusted) | Payment / Vault / Fulfilment | mTLS + スコープ RBAC |

## 秘密情報

- 支付凭据は Token Vault（ND-0011）外に置かない
- 秘密情報は k8s secret を直接編集しない（Vault / SealedSecret）
- 本図集に **秘密情報・本番資格情報は含まれない**

## 認可

| API | authZ |
| --- | --- |
${MODEL.apis.map((a) => `| ${a.path} | ${a.authZ} |`).join('\n')}
`;

/* ---------------- 12 運用設計 ---------------- */
files['12_operations.md'] = H('運用設計') + `
## 観測 3 本柱

| 柱 | 役割 | バックエンド |
| --- | --- | --- |
| metrics | 数値時系列 | TBD |
| logs | 構造化イベント | TBD |
| traces | 分散トレーシング | TBD |

## 必須メトリクス（設計）

- \`<request>.latency\`（p95 / p99 の 2 段）
- \`<request>.error_rate\`（段階通知）
- \`<queue>.lag\`（上限超過で Pager）
- \`<dependency>.reachability\`（連続失敗 3 回で Warning）

## 障害時

- 重大度 SEV-1〜4、初動チェックリストは D5 の設計に対応
- ポストモーテム: \`templates/incident-postmortem.md\` 相当の書式（回顧的記述禁止）
`;

/* ---------------- 13 配置設計 ---------------- */
files['13_deployment.md'] = H('配置設計') + `
| 環境 | 目的 | データ | 昇格 |
| --- | --- | --- | --- |
| dev | 開発 | 合成 | dev → stage → prod |
| stage | 統合検証 | 業務形のコピー | 同上 |
| prod | 本番 | 業務データ | — |

- prod → 他環境へデータを戻すことは **禁止**。
- エッジ層は envoy 独立 deployment（既定）。
`;

/* ---------------- 14 テスト設計 ---------------- */
files['14_test_design.md'] = H('テスト設計') + `
| Test ID | kind | タイトル | 要件 | Case | 期待 | 状態 |
| --- | --- | --- | --- | --- | --- | --- |
${MODEL.tests.map((t) => `| ${t.id} | ${t.kind} | ${t.title} | ${t.requirementIds.join(', ') || '—'} | ${t.caseIds.join(', ') || '—'} | ${t.expected} | ${t.status} |`).join('\n')}

## 実行

\`\`\`bash
npm run test:unit     # 47 件
npm run test:e2e      # 12 旅程
npm run verify:portable
\`\`\`

> 本表の \`status\` は **実装前** の状態であり、実行結果の写しではない。
> 実行結果は \`QA_FINAL.md\` を参照。
`;

/* ---------------- 15 ケース一覧 ---------------- */
files['15_case_list.md'] = H('ケース一覧') + `
| Case ID | kind | 名称 | origin | 期待結果 | 要件 | 注入故障 |
| --- | --- | --- | --- | --- | --- | --- |
${MODEL.cases.map((c) => `<a id="${c.id}"></a>` + `| ${c.id} | ${c.kind} | ${c.name} | ${c.origin} | ${c.expectedOutcome} | ${c.requirementIds.join(', ')} | ${c.faults.map((f) => `${f.type}@${f.targetNodeId ?? f.targetEdgeId}${f.mode ? `(${f.mode})` : ''}`).join(', ') || '—'} |`).join('\n')}

## 事件規則

| Rule ID | scope | when | then | retry | timeout |
| --- | --- | --- | --- | --- | --- |
${MODEL.rules.map((r) => `| ${r.id} | ${(r.scope.nodeIds ?? []).join(', ')} | ${r.when.event} | ${r.then.setState ?? ''}${r.then.emit ? ` emit ${r.then.emit}→${r.then.emitTo ?? '?'}` : ''}${r.then.altEmit ? ` alt ${r.then.altEmit}` : ''} | ${r.retry ? `max=${r.retry.max} backoff=${r.retry.backoffMs.join('/')}` : '—'} | ${r.timeoutMs ? r.timeoutMs + 'ms' : '—'} |`).join('\n')}
`;

/* ---------------- 16 追跡マトリクス ---------------- */
files['16_traceability.md'] = H('追跡マトリクス') + `
Requirement ↔ Prompt ↔ Node/Edge/Port ↔ Screen ↔ Diagram ↔ API/DB ↔ Case ↔ Test

| Requirement | Prompt | Node | Edge | Port | Screen | Diagram | API | DB | Case | Test |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
${MODEL.traceability.map((t) => `| ${t.requirementId} | ${t.promptIds.join(', ') || '—'} | ${t.nodeIds.join(', ') || '—'} | ${t.edgeIds.join(', ') || '—'} | ${t.portIds.join(', ') || '—'} | ${t.screenIds.join(', ') || '—'} | ${t.diagramIds.join(', ') || '—'} | ${t.apiIds.join(', ') || '—'} | ${t.dbTableIds.join(', ') || '—'} | ${t.caseIds.join(', ') || '—'} | ${t.testIds.join(', ') || '—'} |`).join('\n')}
`;

/* ---------------- 17 決定記録 ---------------- */
files['17_decisions.md'] = H('決定記録（ADR）') + `
${MODEL.decisions.map((d) => `## ${d.id} ${d.title}

- **文脈**: ${d.context}
- **決定**: ${d.choice}
- **却下した案**: ${d.alternatives.join(' / ')}
- **結果**: ${d.consequences}
- **状態**: ${d.status}
- **根拠証拠**: ${d.evidenceIds.join(', ')}

`).join('\n')}
`;

/* ---------------- CHAPTER_COVERAGE.yaml ---------------- */
const coverage = [
  '# 日本 IPA 共通フレーム / 非機能要求グレード 等の参照適用範囲',
  '# 公式の固定テンプレートまたは公式認証を主張するものではない。',
  'reference:',
  '  name: "IPA 共通フレーム（参照）"',
  '  stance: "審査の観点として参照する。公式の固定テンプレートではない。"',
  '  nonfunctional_grade:',
  '    source: "非機能要求グレード（参照）"',
  '    applied_to: ["12_operations.md", "14_test_design.md"]',
  '    note: "数値目標が未確定のものは TBD とし、確定手順を記録する。"',
  'chapters:',
  ...Object.entries(files).map(([name]) => `  - file: "${name}"`),
  'tbd_conditions:',
  '  - id: "TBD-001"',
  '    topic: "NFR の数値目標"',
  '    reason: "入力要件と実測環境が無いため"',
  '    owner: "Tech Lead"',
  '    acceptance_plan: "stage 環境で計測し p95/p99 を記録して確定"',
  '  - id: "TBD-002"',
  '    topic: "観測バックエンドの選定"',
  '    reason: "product_to_design.integrations が空"',
  '    owner: "SRE Lead"',
  '    acceptance_plan: "3 本柱の実装時に確定"',
  'evidence:',
  '  source: "本図集内のモデル（models/*.json）と E2E 実測結果（tests/e2e/journeys-report.json）"',
  '  authored_by_atlas: true',
  '  external_facts: 0',
  '',
].join('\n');
files['CHAPTER_COVERAGE.yaml'] = coverage;

for (const [name, content] of Object.entries(files)) {
  await writeFile(join(OUT, name), content, 'utf8');
}
console.log(`[gen-docs] wrote ${Object.keys(files).length} files -> docs/ja-JP/`);
for (const k of Object.keys(files)) console.log('  ' + k);
