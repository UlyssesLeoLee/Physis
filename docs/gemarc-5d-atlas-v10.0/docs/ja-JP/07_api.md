# API 設計

> 出典: Universal GemArc 5D Design Atlas v10.0 — 本書は `src/model/factory.ts`（単一事実源）から自動生成している。数値・ID は実行時モデルと一致する。
> 重要: 本図集の入力（参照リポジトリ / 対象 Git / ローカル工程 / 要件）は空である。記載内容はすべて **Designed**（設計）であり、**Implemented** ではない。


| API ID | method | path | request | response | error codes | idempotency | authN | authZ | node |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
<a id="api-0001"></a>| API-0001 | POST | `/v1/orders` | OrderCommand | OrderAccepted | 409 INSUFFICIENT_STOCK<br>422 VALIDATION_FAILED | Idempotency-Key header required | Bearer (Token Vault 参照) | customer:order:create | ND-0004 |
<a id="api-0002"></a>| API-0002 | POST | `/v1/payments/authorize` | PaymentAuthorization | PaymentResult | 402 PAYMENT_DECLINED<br>504 GATEWAY_TIMEOUT | Idempotency-Key header required | mTLS + Bearer | service:payment:authorize | ND-0009 |
<a id="api-0003"></a>| API-0003 | GET | `/v1/orders/{orderId}` | OrderId | OrderStatus | 404 ORDER_NOT_FOUND | n/a (GET) | Bearer | customer:order:read | ND-0004 |
<a id="api-0004"></a>| API-0004 | GET | `/v1/inventory/{sku}` | Sku | StockLevel | 404 SKU_NOT_FOUND | n/a (GET) | service token | service:inventory:read | ND-0008 |

<a id="api-order-create"></a>
## 共通エンベロープ

```json
{
  "request_id": "uuid",
  "trace_id": "w3c-tracecontext",
  "server_time": "ISO8601"
}
```

## 設計上の注意

- 冪等キーは `Idempotency-Key` ヘッダ必須（REQ-002）。
- 本番 API は本図集から**呼ばない**。プロト_HEPPのモックは決定的 Fixture で代替する。
