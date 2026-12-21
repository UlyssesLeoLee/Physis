# 状態遷移

> 出典: Universal GemArc 5D Design Atlas v10.0 — 本書は `src/model/factory.ts`（単一事実源）から自動生成している。数値・ID は実行時モデルと一致する。
> 重要: 本図集の入力（参照リポジトリ / 対象 Git / ローカル工程 / 要件）は空である。記載内容はすべて **Designed**（設計）であり、**Implemented** ではない。


<a id="sm-order"></a>
## SM-0001 Order Lifecycle（node: ND-0004）

- 初期状態: `Idle`
- 状態: `Idle`, `Validating`, `StockChecking`, `Paying`, `Accepted`, `Rejected`, `Compensating`, `Completed`

| ID | from | event | to | guard | timeout |
| --- | --- | --- | --- | --- | --- |
| TR-0001 | Idle | OrderSubmitted | Validating | — | — |
| TR-0002 | Validating | ValidationPassed | StockChecking | — | — |
| TR-0003 | StockChecking | StockSufficient | Paying | GR-0002 | — |
| TR-0004 | StockChecking | StockInsufficient | Rejected | — | — |
| TR-0005 | Paying | PaymentCaptured | Accepted | GR-0003 | — |
| TR-0006 | Paying | PaymentFailed | Compensating | — | — |
| TR-0007 | Compensating | OrderCancelled | Rejected | — | — |
| TR-0008 | Accepted | ShipmentCreated | Completed | — | — |


## リング状態（3D 外枠）

Idle / Running / Waiting / Completed / Failed / Recovered / Unknown
