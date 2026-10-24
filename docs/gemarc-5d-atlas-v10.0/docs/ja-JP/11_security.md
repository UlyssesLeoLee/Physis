# セキュリティ設計

> 出典: Universal GemArc 5D Design Atlas v10.0 — 本書は `src/model/factory.ts`（単一事実源）から自動生成している。数値・ID は実行時モデルと一致する。
> 重要: 本図集の入力（参照リポジトリ / 対象 Git / ローカル工程 / 要件）は空である。記載内容はすべて **Designed**（設計）であり、**Implemented** ではない。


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
| /v1/orders | customer:order:create |
| /v1/payments/authorize | service:payment:authorize |
| /v1/orders/{orderId} | customer:order:read |
| /v1/inventory/{sku} | service:inventory:read |
