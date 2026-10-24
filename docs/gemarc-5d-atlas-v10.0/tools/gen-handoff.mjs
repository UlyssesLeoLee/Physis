/**
 * AI 実装交接契約の生成（v10 `formal_design_and_handoff.ai_handoff`）。
 *
 * 実装タスクごとに:
 *   objective / requirementIds / sourceEvidence / targetModules /
 *   inputOutput / rules / failureModes / acceptanceTests / dependency / rollback-ops
 *
 * **本契約は実装済みの指示ではない**。対象工程的コードは存在しないため、
 * すべての task は未着手（NOT_STARTED）であり、外部事実は 0 件である。
 */
import { build } from 'esbuild';
import { writeFile, mkdir } from 'node:fs/promises';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const res = await build({
  entryPoints: [join(ROOT, 'src/model/factory.ts')],
  bundle: true, format: 'esm', target: ['es2020'], platform: 'neutral',
  write: false, logLevel: 'warning',
});
const { MODEL } = await import('data:text/javascript;base64,' + Buffer.from(res.outputFiles[0].text).toString('base64'));

const out = [];
out.push(`# AI Implementation Handoff（AI 実装交接契約）

> **Universal GemArc 5D Design Atlas v10.0** から生成した実装タスク契約。
>
> ## 重要（この文書の読み方）
>
> - 本契約は **実装済みの成果ではない**。対象工程のコードは存在しない。
> - 各 task の \`status\` は \`NOT_STARTED\`。\`sourceEvidence\` はすべて本図集内の
>   **自述（authoredByAtlas=true）** であり、外部の一次資料は 0 件。
> - \`sourceEvidence\` に \`path:startLine-endLine + revision\` が無い場合、
>   実装者は **Evidence 不足** を理由に task を完了扱いにしてはならない。
> - 本契約恬の完了判定は \`acceptanceTests\` の実測結果によってのみ行う。

---

## 0. 共通契約

| 項目 | 規則 |
| --- | --- |
| ID 規律 | Requirement / Prompt / Node / Edge / Port / Screen / Action / Case / Test は各-dimensional で安定 ID。**再採番禁止** |
| 実装の証拠 | \`Implemented\` と宣言するには、対象工程の \`path:startLine-endLine\` と \`revision\`（commit SHA）を提示すること。pom / 依存 / ディレクトリ / インターフェース定義 / DTO / Mock / TODO は **証拠にならない** |
| 不変条件 | FactGraph は 5D 干渉で変更されない。実装で構造を変えたい場合は本図集側の delta として扱う |
| 冪等 | 決済・メッセージ受信は冪等キーで 1 回だけ適用（REQ-002） |
| 劣化 | リスク評価の失敗は注文を止めない（DEC-0003） |
| 回退 | データ移行の逆戻りは禁止。破壊的変更は次メジャーバージョンまで保留 |
| セキュリティ | 境界跨越は TLS 1.3 既定 + スコープ RBAC。秘密情報を k8s secret に直接書かない |
| 観測 | 新たに発火する閾値 / 通知先は PR と同時投入する |

---
`);

const promptsByReq = new Map();
for (const pr of MODEL.prompts) for (const rid of pr.requirementIds) {
  if (!promptsByReq.has(rid)) promptsByReq.set(rid, []);
  promptsByReq.get(rid).push(pr);
}
const casesByReq = new Map();
for (const c of MODEL.cases) for (const rid of c.requirementIds) {
  if (!casesByReq.has(rid)) casesByReq.set(rid, []);
  casesByReq.get(rid).push(c);
}
const testsByReq = new Map();
for (const t of MODEL.tests) for (const rid of t.requirementIds) {
  if (!testsByReq.has(rid)) testsByReq.set(rid, []);
  testsByReq.get(rid).push(t);
}
const traceByReq = new Map(MODEL.traceability.map((t) => [t.requirementId, t]));

let idx = 0;
for (const r of MODEL.requirements) {
  idx += 1;
  const prompts = promptsByReq.get(r.id) ?? [];
  const cases = casesByReq.get(r.id) ?? [];
  const tests = testsByReq.get(r.id) ?? [];
  const tr = traceByReq.get(r.id);
  const nodeIds = tr?.nodeIds ?? [];
  const nodes = nodeIds.map((n) => MODEL.nodes.find((x) => x.id === n)).filter(Boolean);
  const apis = (tr?.apiIds ?? []).map((a) => MODEL.apis.find((x) => x.id === a)).filter(Boolean);
  const tables = (tr?.dbTableIds ?? []).map((a) => MODEL.dbTables.find((x) => x.id === a)).filter(Boolean);
  const evIds = Array.from(new Set([...r.evidenceIds, ...prompts.flatMap((p) => p.evidenceIds)]));
  const evs = evIds.map((e) => MODEL.evidence.find((x) => x.id === e)).filter(Boolean);

  out.push(`## TASK-${String(idx).padStart(3, '0')} — ${r.intent}

| 項目 | 内容 |
| --- | --- |
| **objective** | ${r.intent} |
| **requirementIds** | ${r.id} |
| **status** | \`NOT_STARTED\`（対象工程コード未提供） |
| **sourceEvidence** | ${evs.map((e) => `\`${e.id}\` → ${e.locator}（${e.kind} / authoredByAtlas=${e.authoredByAtlas}）`).join('<br>') || '—'} |
| **targetModules** | ${nodes.length ? nodes.map((n) => `\`${n.id}\` ${n.name}（${n.kind} / ${n.domainId}）`).join('<br>') : '—（未確定）'} |
| **inputOutput** | ${prompts.map((p) => `in: ${p.inputs}<br>out: ${p.outputs}`).join('<br>') || '—'} |
| **rules** | ${prompts.flatMap((p) => p.constraints).map((c) => `・${c}`).join('<br>') || '—'} |
| **failureModes** | ${cases.filter((c) => c.kind !== 'Normal').map((c) => `・${c.id} ${c.kind}: ${c.description}`).join('<br>') || '・（未特定）'} |
| **acceptanceTests** | ${tests.map((t) => `・${t.id} [${t.kind}] ${t.title} — 期待: ${t.expected}（現状 ${t.status}）`).join('<br>') || '・（未定義）'} |
| **dependency** | ${apis.map((a) => `API ${a.id} ${a.method} ${a.path}`).join('<br>') || '—'}<br>${tables.map((t) => `Table ${t.id} ${t.name}（owner ${t.owner}）`).join('<br>') || '—'} |
| **rollback / ops** | ロールバック: アプリ層は前版再配備または機能フラグ停止。データ層は**逆戻し禁止**（移行は前進のみ、破壊的変更は次メジャーバージョンへ保留）。<br>観測: ${r.id} に対するエラー率・レイテンシ・キュー滞留の閾値を設定し、通知先を PR と同時投入すること。 |
| **prompts** | ${prompts.map((p) => `\`${p.id}\` v${p.version}`).join(', ') || '—'} |
| **cases** | ${cases.map((c) => `\`${c.id}\` (${c.kind})`).join(', ') || '—'} |

`);
}

out.push(`---

## 1. 実装着手前に必ず確認すること

1. \`sourceEvidence\` が **本図集の自述のみ**であることを確認し、上流の一次資料
   （要件書 / 設計書 / リポジトリ）が別途存在する場合は把它を第一次証拠として登録すること。
2. 対象工程の **branch / revision** を記録すること。
3. \`acceptanceTests\` の \`status: NOT_TESTED\` は「未実行」である。
   テストを実行せずに PASS へ書き換えてはならない。
4. 実装により graph の構造が変わる場合は、\`src/model/factory.ts\` を更新して
   \`npm run gen:models && npm run build\` を実行し、変更を **models/ 差分** として示すこと。

## 2. 完了判定

| 条件 | 判定 |
| --- | --- |
| すべての acceptanceTests が実測 PASS（Trace / seed / 実行環境を添付） | 必須 |
| 実装箇所に \`path:startLine-endLine\` と revision が付与されている | 必須（\`Implemented\` 宣言の前提） |
| 図集側の TruthState が \`DESIGNED_ONLY\` から外れる状態 | 任意（本図集は更新してよい） |
| 观测閾値 / 通知先の追加 | 必須（運用不能を回避） |
`);

await mkdir(join(ROOT, 'docs'), { recursive: true });
await writeFile(join(ROOT, 'docs', 'AI_IMPLEMENTATION_HANDOFF.md'), out.join('\n'), 'utf8');
console.log(`[gen-handoff] wrote docs/AI_IMPLEMENTATION_HANDOFF.md (${MODEL.requirements.length} tasks)`);
