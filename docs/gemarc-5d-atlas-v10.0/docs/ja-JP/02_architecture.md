# 基本設計 / アーキテクチャ

> 出典: Universal GemArc 5D Design Atlas v10.0 — 本書は `src/model/factory.ts`（単一事実源）から自動生成している。数値・ID は実行時モデルと一致する。
> 重要: 本図集の入力（参照リポジトリ / 対象 Git / ローカル工程 / 要件）は空である。記載内容はすべて **Designed**（設計）であり、**Implemented** ではない。


## 1. 意味階層

System → Building → Floor → Room → Node / Edge

| 種別 | 名称 | 親 | 意味 |
| --- | --- | --- | --- |
| System | Online Order Fulfilment Platform | — | 論理システム境界。物理配置ではない。 |
| Building | Customer Facing | CT-SYS-01 | 利用者向我領域。 |
| Building | Order Core | CT-SYS-01 | 注文中核領域。 |
| Building | Fulfilment & Ops | CT-SYS-01 | 実行・運用領域。 |
| Floor | Web Storefront | CT-BLD-01 | ストアフロント機能面。 |
| Floor | Customer Account | CT-BLD-01 | アカウント機能面。 |
| Floor | Order Intake | CT-BLD-02 | 注文受付機能面。 |
| Floor | Payment | CT-BLD-02 | 決済機能面。 |
| Floor | Fulfilment | CT-BLD-03 | フルフィルメント機能面。 |
| Room | Storefront Room | CT-FLR-01 | 利用者接点。 |
| Room | Account Room | CT-FLR-02 | 注文照会。 |
| Room | Intake Room | CT-FLR-03 | 注文受付処理。 |
| Room | Payment Room | CT-FLR-04 | 決済処理。 |
| Room | Fulfilment Room | CT-FLR-05 | 履約処理。 |

> 仮想空間は **意味投影** であり、物理配備の事実ではない（v10 3D.semantic_hierarchy）。

<a id="arch-orders"></a>
## 2. 実行時アーキテクチャ

```mermaid
flowchart LR
  U([利用者]) --> E[envoy 独立 deployment]
  E --> Svc[業務 svc:// ClusterIP]
  Svc --> Bk[Backend]
  Bk --> DB[(DB)]
  Bk --> Bus[(Messaging)]
  Bk --> Ext[(外部統合)]
```

- エッジ層は **envoy 独立 deployment** を既定とする（istio サイドカーの自動注入は既定外）。
- データ層は D2 の Work / Transaction / Master 三類で分離する。

## 3. ドメ上映射

| ドメイン | 色 | 該当ノード数 |
| --- | --- | ---: |
| Interaction | #19AFA3 | 3 |
| Core | #4C83FF | 4 |
| Data | #32B67A | 3 |
| External | #38A6D6 | 2 |
| Security | #E8B34F | 1 |
| Operations | #D87792 | 2 |
| Infrastructure | #8397B7 | 1 |
| Intelligence | #A276E8 | 1 |

## 4. 決定記録

### DEC-0001 注文受理と決済を別コンテキストに分割する

- 文脈: 在庫判定と決済の失敗モードが異なるため、同一トランザクション境界に置かない。
- 選択: Order Intake Service と Payment Service を分離し、Payment 失敗時は補償イベントで戻す。
- 代替: 単一サービスに統合（ SCA 失敗時の影響範囲拡大 )
- 結果: 補償ワークフローが必須になる。4D/5D の Case 設計が支配的になる。
- 状態: Accepted


### DEC-0002 イベントバスは At-Least-Once とし、受信側で冪等化する

- 文脈: メッセージ重複Delivery と Out-of-Order が必ず発生する前提で設計する。
- 選択: Bus は At-Least-Once、受信者は idempotency key で状態転移を 1 回だけ適用する。
- 代替: Exactly-Once を要求（実装・運用コスト高）
- 結果: 重複ケース（DuplicateDelivery）が必須テストになる。
- 状態: Accepted


### DEC-0003 リスク評価の失敗は注文を止めない（劣化動作）

- 文脈: リスク評価は補助判定であり、停止要因ではない。
- 選択: Fraud Scorer timeout は Degraded 扱いとし、FraudDegraded イベントのみ発行する。
- 代替: Fail-Closed（安全だが可用性を失う）
- 結果: 4D で Degraded 状態を明示的に表現する必要がある。
- 状態: Accepted


