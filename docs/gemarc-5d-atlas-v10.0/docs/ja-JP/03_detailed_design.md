# 詳細設計

> 出典: Universal GemArc 5D Design Atlas v10.0 — 本書は `src/model/factory.ts`（単一事実源）から自動生成している。数値・ID は実行時モデルと一致する。
> 重要: 本図集の入力（参照リポジトリ / 対象 Git / ローカル工程 / 要件）は空である。記載内容はすべて **Designed**（設計）であり、**Implemented** ではない。


## 1. ノード仕様

| ID | 名称 | 種別 | 役割 | ドメイン | 状態 | 検証 |
| --- | --- | --- | --- | --- | --- | --- |
| ND-0001 | Customer | Actor | 下单主体 | Interaction | Designed | NOT_TESTED |
| ND-0002 | Storefront UI | Interface | 商品浏览与下单入口 | Interaction | Designed | NOT_TESTED |
| ND-0003 | Account Portal | Interface | 订单查询与售后 | Interaction | Designed | NOT_TESTED |
| ND-0004 | Order Intake Service | Processor | 订单受理与编排 | Core | Designed | NOT_TESTED |
| ND-0005 | Order Store | Storage | 订单主数据持久化 | Data | Designed | NOT_TESTED |
| ND-0006 | Stock Availability Check | Decision | 库存判定 | Core | Designed | NOT_TESTED |
| ND-0007 | Inventory Store | Storage | 库存主数据 | Data | Designed | NOT_TESTED |
| ND-0008 | Inventory API | Interface | 跨系统库存查询 | Core | Designed | NOT_TESTED |
| ND-0009 | Payment Service | Processor | 支付编排与幂等 | Core | Designed | NOT_TESTED |
| ND-0010 | Payment Gateway | Interface | 外部支付通道 | External | Designed | NOT_TESTED |
| ND-0011 | Token Vault | Security | 支付凭据保管 | Security | Designed | NOT_TESTED |
| ND-0012 | Fulfilment Service | Processor | 履约编排与发运 | Operations | Designed | NOT_TESTED |
| ND-0013 | Order Event Bus | Message | 订单事件异步总线 | Infrastructure | Designed | NOT_TESTED |
| ND-0014 | Shipment Store | Storage | 发运记录 | Data | Designed | NOT_TESTED |
| ND-0015 | Notification Dispatcher | Processor | 通知派发 | Operations | Designed | NOT_TESTED |
| ND-0016 | Email SMS Provider | Interface | 外部通知通道 | External | Designed | NOT_TESTED |
| ND-0017 | Fraud Scorer | Agent | 风险评分 | Intelligence | Designed | NOT_TESTED |

## 2. ポート仕様

| ID | Node | name | dir | type |
| --- | --- | --- | --- | --- |
| PT-0001 | ND-0002 | browse | In | BrowseRequest |
| PT-0002 | ND-0002 | checkout | Out | CheckoutRequest |
| PT-0003 | ND-0003 | orderList | In | OrderListQuery |
| PT-0004 | ND-0004 | submitOrder | In | OrderCommand |
| PT-0005 | ND-0004 | paymentRequest | Out | PaymentRequest |
| PT-0006 | ND-0004 | orderEvent | Out | OrderEvent |
| PT-0007 | ND-0005 | orderRecord | InOut | OrderRecord |
| PT-0008 | ND-0006 | checkStock | In | StockQuery |
| PT-0009 | ND-0006 | stockResult | Out | StockResult |
| PT-0010 | ND-0007 | stockLevel | InOut | StockLevel |
| PT-0011 | ND-0008 | inventoryLookup | InOut | InventoryLookup |
| PT-0012 | ND-0009 | authorize | In | PaymentAuthorization |
| PT-0013 | ND-0009 | tokenFetch | Out | VaultToken |
| PT-0014 | ND-0009 | paymentResult | Out | PaymentResult |
| PT-0015 | ND-0010 | chargeRequest | Out | ChargeRequest |
| PT-0016 | ND-0010 | chargeResult | In | ChargeResult |
| PT-0017 | ND-0011 | secret | InOut | SecretRef |
| PT-0018 | ND-0012 | handleOrderPlaced | In | OrderPlacedEvent |
| PT-0019 | ND-0012 | shipmentRecord | Out | ShipmentRecord |
| PT-0020 | ND-0012 | notify | Out | NotificationRequest |
| PT-0021 | ND-0013 | publish | In | DomainEvent |
| PT-0022 | ND-0013 | subscribe | Out | DomainEvent |
| PT-0023 | ND-0014 | shipmentRow | InOut | ShipmentRow |
| PT-0024 | ND-0015 | dispatch | In | NotificationRequest |
| PT-0025 | ND-0015 | providerCall | Out | ProviderMessage |
| PT-0026 | ND-0016 | deliver | In | ProviderMessage |
| PT-0027 | ND-0017 | scoreRequest | In | ScoringInput |
| PT-0028 | ND-0017 | score | Out | RiskScore |

## 3. 辺仕様

| ID | source | target | type | guard | event | label |
| --- | --- | --- | --- | --- | --- | --- |
| ED-0001 | ND-0001 | ND-0002 | Control | — | — | browse / checkout |
| ED-0002 | ND-0002 | ND-0004 | Synchronous | — | OrderSubmitted | POST /orders |
| ED-0003 | ND-0003 | ND-0004 | Synchronous | — | OrderLookup | GET /orders |
| ED-0004 | ND-0004 | ND-0005 | Data | — | OrderPersist | persist order |
| ED-0005 | ND-0004 | ND-0006 | Synchronous | — | StockCheck | checkStock |
| ED-0006 | ND-0006 | ND-0007 | Synchronous | — | StockRead | read level |
| ED-0007 | ND-0004 | ND-0009 | Synchronous | GR-0001 | PaymentRequest | authorize |
| ED-0008 | ND-0009 | ND-0011 | Synchronous | — | VaultTokenFetch | fetch token |
| ED-0009 | ND-0009 | ND-0010 | Synchronous | GR-0002 | ChargeRequest | charge |
| ED-0010 | ND-0010 | ND-0009 | Synchronous | GR-0003 | PaymentCaptured | result |
| ED-0011 | ND-0004 | ND-0013 | Asynchronous | GR-0005 | OrderPlaced | OrderPlaced |
| ED-0012 | ND-0013 | ND-0012 | Asynchronous | — | OrderPlaced | OrderPlaced |
| ED-0013 | ND-0012 | ND-0014 | Data | — | ShipmentSave | save shipment |
| ED-0014 | ND-0012 | ND-0017 | Synchronous | GR-0004 | RiskScoreRequest | risk score |
| ED-0015 | ND-0012 | ND-0015 | Synchronous | — | NotificationRequest | notify |
| ED-0016 | ND-0015 | ND-0016 | Synchronous | — | ProviderDeliver | deliver |
| ED-0017 | ND-0009 | ND-0013 | Asynchronous | — | PaymentCaptured | PaymentCaptured |
| ED-0018 | ND-0012 | ND-0004 | Control | — | OrderCompensationRequired | compensate: cancel order |
| ED-0019 | ND-0012 | ND-0001 | Dependency | — | FulfilmentAck | self-loop-ish reverse |
| ED-0020 | ND-0006 | ND-0004 | Synchronous | — | StockResult | stock result |
| ED-0021 | ND-0009 | ND-0004 | Synchronous | — | PaymentResult | payment result |
| ED-0022 | ND-0014 | ND-0012 | Synchronous | — | ShipmentCreated | shipment created |
| ED-0023 | ND-0004 | ND-0012 | Control | — | OrderCompensationRequired | request compensation |
| ED-0024 | ND-0006 | ND-0008 | Synchronous | — | InventoryLookup | inventory api |
| ED-0025 | ND-0008 | ND-0006 | Synchronous | — | StockLevelResult | stock level |

## 4. ワークフロー

### WF-0001 Order Fulfilment

1. `ND-0004` — OrderSubmitted
2. `ND-0006` — StockCheck
3. `ND-0009` — PaymentRequest
4. `ND-0013` — OrderPlaced
5. `ND-0012` — Fulfilment
6. `ND-0014` — ShipmentCreated


