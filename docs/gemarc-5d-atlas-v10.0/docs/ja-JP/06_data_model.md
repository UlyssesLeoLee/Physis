# データモデル

> 出典: Universal GemArc 5D Design Atlas v10.0 — 本書は `src/model/factory.ts`（単一事実源）から自動生成している。数値・ID は実行時モデルと一致する。
> 重要: 本図集の入力（参照リポジトリ / 対象 Git / ローカル工程 / 要件）は空である。記載内容はすべて **Designed**（設計）であり、**Implemented** ではない。


## 1. 三分類

| 類 | 寿命 | 書き込み | 例 |
| --- | --- | --- | --- |
| Work | セッション束縛 | 任意（完了後清掃） | 編集下書き |
| Transaction | 永久 | 追記専用 | イベント履歴 |
| Master | 長期 | SCD Type 2 | 参照データ |

## 2. テーブル

### TB-0001 orders（owner: Order Intake Service）

| column | type | 制約 |
| --- | --- | --- |
| order_id | uuid | PK |
| customer_id | uuid |  NOT NULL |
| status | text |  NOT NULL |
| amount | numeric |  |
| idempotency_key | text |  NOT NULL |
| created_at | timestamptz |  NOT NULL |


### TB-0002 inventory_levels（owner: Inventory Store）

| column | type | 制約 |
| --- | --- | --- |
| sku | text | PK |
| available | int |  NOT NULL |
| reserved | int |  NOT NULL |
| updated_at | timestamptz |  NOT NULL |


### TB-0003 shipments（owner: Fulfilment Service）

| column | type | 制約 |
| --- | --- | --- |
| shipment_id | uuid | PK |
| order_id | uuid |  NOT NULL |
| carrier | text |  |
| shipped_at | timestamptz |  |


