# シーケンス

> 出典: Universal GemArc 5D Design Atlas v10.0 — 本書は `src/model/factory.ts`（単一事実源）から自動生成している。数値・ID は実行時モデルと一致する。
> 重要: 本図集の入力（参照リポジトリ / 対象 Git / ローカル工程 / 要件）は空である。記載内容はすべて **Designed**（設計）であり、**Implemented** ではない。


```mermaid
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
```
