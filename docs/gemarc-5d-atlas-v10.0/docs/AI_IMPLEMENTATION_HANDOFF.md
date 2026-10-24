# AI Implementation Handoff（AI 実装交接契約）

> **Universal GemArc 5D Design Atlas v10.0** から生成した実装タスク契約。
>
> ## 重要（この文書の読み方）
>
> - 本契約は **実装済みの成果ではない**。対象工程のコードは存在しない。
> - 各 task の `status` は `NOT_STARTED`。`sourceEvidence` はすべて本図集内の
>   **自述（authoredByAtlas=true）** であり、外部の一次資料は 0 件。
> - `sourceEvidence` に `path:startLine-endLine + revision` が無い場合、
>   実装者は **Evidence 不足** を理由に task を完了扱いにしてはならない。
> - 本契約恬の完了判定は `acceptanceTests` の実測結果によってのみ行う。

---

## 0. 共通契約

| 項目 | 規則 |
| --- | --- |
| ID 規律 | Requirement / Prompt / Node / Edge / Port / Screen / Action / Case / Test は各-dimensional で安定 ID。**再採番禁止** |
| 実装の証拠 | `Implemented` と宣言するには、対象工程の `path:startLine-endLine` と `revision`（commit SHA）を提示すること。pom / 依存 / ディレクトリ / インターフェース定義 / DTO / Mock / TODO は **証拠にならない** |
| 不変条件 | FactGraph は 5D 干渉で変更されない。実装で構造を変えたい場合は本図集側の delta として扱う |
| 冪等 | 決済・メッセージ受信は冪等キーで 1 回だけ適用（REQ-002） |
| 劣化 | リスク評価の失敗は注文を止めない（DEC-0003） |
| 回退 | データ移行の逆戻りは禁止。破壊的変更は次メジャーバージョンまで保留 |
| セキュリティ | 境界跨越は TLS 1.3 既定 + スコープ RBAC。秘密情報を k8s secret に直接書かない |
| 観測 | 新たに発火する閾値 / 通知先は PR と同時投入する |

---

## TASK-001 — 利用者は商品を選んで注文を確定できる。

| 項目 | 内容 |
| --- | --- |
| **objective** | 利用者は商品を選んで注文を確定できる。 |
| **requirementIds** | REQ-001 |
| **status** | `NOT_STARTED`（対象工程コード未提供） |
| **sourceEvidence** | `EV-0001` → docs/ja-JP/00_requirements.md#REQ-001（Document / authoredByAtlas=true）<br>`EV-0004` → docs/ja-JP/07_api.md#api-order-create（Document / authoredByAtlas=true） |
| **targetModules** | `ND-0004` Order Intake Service（Processor / Core）<br>`ND-0006` Stock Availability Check（Decision / Core）<br>`ND-0007` Inventory Store（Storage / Data） |
| **inputOutput** | in: OrderCommand{orderId, customerId, items[], idempotencyKey}<br>out: OrderAccepted{orderId, status} | OrderRejected{orderId, reason} |
| **rules** | ・在庫引当は同一トランザクション内<br>・OrderPlaced は在庫充足後のみ |
| **failureModes** | ・CS-0004 Concurrent: 2 件が同時に在庫を取りAddon 1 件だけ成功する。<br>・CS-0014 ResourceContention: バス遅延でフルフィルメントが遅れて開始する。 |
| **acceptanceTests** | ・TC-0001 [IT] 通常注文が成立する — 期待: 注文状態 Completed / ShipmentCreated 1 件（現状 NOT_TESTED） |
| **dependency** | API API-0001 POST /v1/orders<br>Table TB-0002 inventory_levels（owner Inventory Store） |
| **rollback / ops** | ロールバック: アプリ層は前版再配備または機能フラグ停止。データ層は**逆戻し禁止**（移行は前進のみ、破壊的変更は次メジャーバージョンへ保留）。<br>観測: REQ-001 に対するエラー率・レイテンシ・キュー滞留の閾値を設定し、通知先を PR と同時投入すること。 |
| **prompts** | `PR-0001` v1.2.0 |
| **cases** | `CS-0001` (Normal), `CS-0004` (Concurrent), `CS-0014` (ResourceContention) |


## TASK-002 — 決済は冪等に処理され、重複請求が発生しない。

| 項目 | 内容 |
| --- | --- |
| **objective** | 決済は冪等に処理され、重複請求が発生しない。 |
| **requirementIds** | REQ-002 |
| **status** | `NOT_STARTED`（対象工程コード未提供） |
| **sourceEvidence** | `EV-0001` → docs/ja-JP/00_requirements.md#REQ-001（Document / authoredByAtlas=true）<br>`EV-0003` → docs/ja-JP/15_case_list.md#CS-0001（Document / authoredByAtlas=true） |
| **targetModules** | `ND-0009` Payment Service（Processor / Core）<br>`ND-0013` Order Event Bus（Message / Infrastructure）<br>`ND-0012` Fulfilment Service（Processor / Operations） |
| **inputOutput** | in: PaymentAuthorization{orderId, amount, idempotencyKey}<br>out: PaymentResult{status: Captured|Failed, duplicate: boolean} |
| **rules** | ・冪等キーは必須<br>・バスは At-Least-Once、受信側で状態転移を冪等化 |
| **failureModes** | ・CS-0008 DuplicateDelivery: OrderPlaced が 2 回届く。<br>・CS-0009 OutOfOrder: PaymentCaptured が OrderPlaced より先に届く。 |
| **acceptanceTests** | ・TC-0003 [IT] 冪等キーで重複請求されない — 期待: 課金は 1 回のみ（現状 NOT_TESTED）<br>・TC-0004 [IT] 順序不同イベントが保留される — 期待: 正しい順序で適用される（現状 NOT_TESTED）<br>・TC-0009 [UT] エッジ重複判定 — 期待: MultiEdge として保持（現状 NOT_TESTED） |
| **dependency** | API API-0002 POST /v1/payments/authorize<br>— |
| **rollback / ops** | ロールバック: アプリ層は前版再配備または機能フラグ停止。データ層は**逆戻し禁止**（移行は前進のみ、破壊的変更は次メジャーバージョンへ保留）。<br>観測: REQ-002 に対するエラー率・レイテンシ・キュー滞留の閾値を設定し、通知先を PR と同時投入すること。 |
| **prompts** | `PR-0004` v1.0.0 |
| **cases** | `CS-0008` (DuplicateDelivery), `CS-0009` (OutOfOrder) |


## TASK-003 — 決済ゲートウェイがタイムアウトした場合、有界のリトライで回復する。

| 項目 | 内容 |
| --- | --- |
| **objective** | 決済ゲートウェイがタイムアウトした場合、有界のリトライで回復する。 |
| **requirementIds** | REQ-003 |
| **status** | `NOT_STARTED`（対象工程コード未提供） |
| **sourceEvidence** | `EV-0003` → docs/ja-JP/15_case_list.md#CS-0001（Document / authoredByAtlas=true） |
| **targetModules** | `ND-0009` Payment Service（Processor / Core）<br>`ND-0010` Payment Gateway（Interface / External）<br>`ND-0012` Fulfilment Service（Processor / Operations） |
| **inputOutput** | in: PaymentAuthorization{orderId, amount, idempotencyKey}<br>out: PaymentResult{status: Captured|Failed|Compensated} |
| **rules** | ・リトライ上限 2<br>・補償は元 Edge を残したまま別 Edge として発行 |
| **failureModes** | ・CS-0005 Delay: 決済応答が遅延するがタイムアウト未満。<br>・CS-0006 Timeout: 決済が 3 秒でタイムアウトしリトライへ入る。<br>・CS-0010 FailurePropagation: 決済失敗で Order Intake が Failed へ。<br>・CS-0011 Retry: 1 回失敗後 2 回目に成功。<br>・CS-0012 Recovery: 決済全滅後、フルフィルメントが注文を取り消す。<br>・CS-0013 Compensation: 補償は別 Edge として発行され、元の ED-0009 は削除されない。<br>・CS-0015 Combined: 決済はリトライで回復するが通知は失敗する。 |
| **acceptanceTests** | ・TC-0005 [ST] 決済タイムアウトでリトライする — 期待: Waiting + リトライイベント（現状 NOT_TESTED）<br>・TC-0006 [ST] リトライ全滅で補償が走る — 期待: OrderCompensationRequired → OrderCancelled（現状 NOT_TESTED） |
| **dependency** | API API-0002 POST /v1/payments/authorize<br>— |
| **rollback / ops** | ロールバック: アプリ層は前版再配備または機能フラグ停止。データ層は**逆戻し禁止**（移行は前進のみ、破壊的変更は次メジャーバージョンへ保留）。<br>観測: REQ-003 に対するエラー率・レイテンシ・キュー滞留の閾値を設定し、通知先を PR と同時投入すること。 |
| **prompts** | `PR-0002` v1.1.0 |
| **cases** | `CS-0005` (Delay), `CS-0006` (Timeout), `CS-0010` (FailurePropagation), `CS-0011` (Retry), `CS-0012` (Recovery), `CS-0013` (Compensation), `CS-0015` (Combined) |


## TASK-004 — 在庫不足時は在庫を引当せず、注文を明示的に拒否する。

| 項目 | 内容 |
| --- | --- |
| **objective** | 在庫不足時は在庫を引当せず、注文を明示的に拒否する。 |
| **requirementIds** | REQ-004 |
| **status** | `NOT_STARTED`（対象工程コード未提供） |
| **sourceEvidence** | `EV-0001` → docs/ja-JP/00_requirements.md#REQ-001（Document / authoredByAtlas=true）<br>`EV-0004` → docs/ja-JP/07_api.md#api-order-create（Document / authoredByAtlas=true） |
| **targetModules** | `ND-0004` Order Intake Service（Processor / Core）<br>`ND-0006` Stock Availability Check（Decision / Core）<br>`ND-0007` Inventory Store（Storage / Data） |
| **inputOutput** | in: OrderCommand{orderId, customerId, items[], idempotencyKey}<br>out: OrderAccepted{orderId, status} | OrderRejected{orderId, reason} |
| **rules** | ・在庫引当は同一トランザクション内<br>・OrderPlaced は在庫充足後のみ |
| **failureModes** | ・CS-0002 Abnormal: 在庫判定が false を返し OrderRejected。OrderPlaced は発行されない。<br>・CS-0003 Boundary: 在庫数が要求数と等しい場合は充足とみなす。 |
| **acceptanceTests** | ・TC-0002 [IT] 在庫不足で拒否される — 期待: 409 / OrderPlaced 0 件（現状 NOT_TESTED） |
| **dependency** | API API-0001 POST /v1/orders<br>Table TB-0002 inventory_levels（owner Inventory Store） |
| **rollback / ops** | ロールバック: アプリ層は前版再配備または機能フラグ停止。データ層は**逆戻し禁止**（移行は前進のみ、破壊的変更は次メジャーバージョンへ保留）。<br>観測: REQ-004 に対するエラー率・レイテンシ・キュー滞留の閾値を設定し、通知先を PR と同時投入すること。 |
| **prompts** | `PR-0001` v1.2.0 |
| **cases** | `CS-0002` (Abnormal), `CS-0003` (Boundary) |


## TASK-005 — リスク評価が利用できない場合も注文処理は継続する（劣化）。

| 項目 | 内容 |
| --- | --- |
| **objective** | リスク評価が利用できない場合も注文処理は継続する（劣化）。 |
| **requirementIds** | REQ-005 |
| **status** | `NOT_STARTED`（対象工程コード未提供） |
| **sourceEvidence** | `EV-0003` → docs/ja-JP/15_case_list.md#CS-0001（Document / authoredByAtlas=true） |
| **targetModules** | `ND-0017` Fraud Scorer（Agent / Intelligence）<br>`ND-0012` Fulfilment Service（Processor / Operations） |
| **inputOutput** | in: ScoringInput{orderId, amount}<br>out: RiskScore{score, degraded} |
| **rules** | ・Fail-Open（劣化許容） |
| **failureModes** | ・CS-0007 Timeout: Fraud Scorer が 2 秒でタイムアウト。 |
| **acceptanceTests** | ・TC-0007 [ST] リスク評価 timeout でも注文は継続する — 期待: Failed にならず FraudDegraded 1 件（現状 NOT_TESTED） |
| **dependency** | —<br>— |
| **rollback / ops** | ロールバック: アプリ層は前版再配備または機能フラグ停止。データ層は**逆戻し禁止**（移行は前進のみ、破壊的変更は次メジャーバージョンへ保留）。<br>観測: REQ-005 に対するエラー率・レイテンシ・キュー滞留の閾値を設定し、通知先を PR と同時投入すること。 |
| **prompts** | `PR-0003` v1.0.0 |
| **cases** | `CS-0007` (Timeout) |


## TASK-006 — 利用者は自分の注文履歴を参照できる。

| 項目 | 内容 |
| --- | --- |
| **objective** | 利用者は自分の注文履歴を参照できる。 |
| **requirementIds** | REQ-006 |
| **status** | `NOT_STARTED`（対象工程コード未提供） |
| **sourceEvidence** | `EV-0007` → models/prototype.json（Document / authoredByAtlas=true）<br>`EV-0001` → docs/ja-JP/00_requirements.md#REQ-001（Document / authoredByAtlas=true）<br>`EV-0004` → docs/ja-JP/07_api.md#api-order-create（Document / authoredByAtlas=true） |
| **targetModules** | `ND-0003` Account Portal（Interface / Interaction）<br>`ND-0004` Order Intake Service（Processor / Core）<br>`ND-0005` Order Store（Storage / Data） |
| **inputOutput** | in: OrderId{orderId}<br>out: OrderStatus{orderId, status, history[]} |
| **rules** | ・他利用者の注文は参照不可（authZ: customer:order:read） |
| **failureModes** | ・（未特定） |
| **acceptanceTests** | ・TC-0008 [UAT] 注文履歴から状態を確認できる — 期待: ScreenState が取得できる（現状 NOT_TESTED） |
| **dependency** | API API-0001 POST /v1/orders<br>Table TB-0001 orders（owner Order Intake Service） |
| **rollback / ops** | ロールバック: アプリ層は前版再配備または機能フラグ停止。データ層は**逆戻し禁止**（移行は前進のみ、破壊的変更は次メジャーバージョンへ保留）。<br>観測: REQ-006 に対するエラー率・レイテンシ・キュー滞留の閾値を設定し、通知先を PR と同時投入すること。 |
| **prompts** | `PR-0005` v1.0.0 |
| **cases** | `CS-0001` (Normal) |


---

## 1. 実装着手前に必ず確認すること

1. `sourceEvidence` が **本図集の自述のみ**であることを確認し、上流の一次資料
   （要件書 / 設計書 / リポジトリ）が別途存在する場合は把它を第一次証拠として登録すること。
2. 対象工程の **branch / revision** を記録すること。
3. `acceptanceTests` の `status: NOT_TESTED` は「未実行」である。
   テストを実行せずに PASS へ書き換えてはならない。
4. 実装により graph の構造が変わる場合は、`src/model/factory.ts` を更新して
   `npm run gen:models && npm run build` を実行し、変更を **models/ 差分** として示すこと。

## 2. 完了判定

| 条件 | 判定 |
| --- | --- |
| すべての acceptanceTests が実測 PASS（Trace / seed / 実行環境を添付） | 必須 |
| 実装箇所に `path:startLine-endLine` と revision が付与されている | 必須（`Implemented` 宣言の前提） |
| 図集側の TruthState が `DESIGNED_ONLY` から外れる状態 | 任意（本図集は更新してよい） |
| 观测閾値 / 通知先の追加 | 必須（運用不能を回避） |
