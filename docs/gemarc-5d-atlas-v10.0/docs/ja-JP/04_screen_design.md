# 画面設計

> 出典: Universal GemArc 5D Design Atlas v10.0 — 本書は `src/model/factory.ts`（単一事実源）から自動生成している。数値・ID は実行時モデルと一致する。
> 重要: 本図集の入力（参照リポジトリ / 対象 Git / ローカル工程 / 要件）は空である。記載内容はすべて **Designed**（設計）であり、**Implemented** ではない。


| Screen ID | 名称 | route | 状態 | コンポーネント | 要件 |
| --- | --- | --- | --- | --- | --- |
| SC-0001 | Storefront | / | Loading / Ready / Empty | CP-0001, CP-0002, CP-0003 | REQ-001, REQ-002 |
| SC-0002 | Checkout | /checkout | Editing / Validating / Submitting / Accepted / Rejected / Waiting | CP-0004, CP-0005, CP-0006 | REQ-001, REQ-002, REQ-003, REQ-004, REQ-005 |
| SC-0003 | Order Status | /orders/:id | Loading / Paid / Shipped / Cancelled | CP-0007, CP-0008 | REQ-006 |

## プロトタイプ画面（Konva 作業区）

| Page ID | 名称 | route | widget | action | fixture | 状態 |
| --- | --- | --- | ---: | ---: | ---: | --- |
| PG-0001 | Storefront | / | 7 | 2 | 3 | Loading / Ready / Empty / Error |
| PG-0002 | Checkout | /checkout | 8 | 4 | 3 | Editing / Validating / Submitting / Accepted / Rejected / Waiting |
| PG-0003 | Order Status | /orders/:id | 4 | 2 | 1 | Loading / Paid / Shipped / Cancelled |

## レスポンシブ

- Desktop: 1280×800
- Tablet: 768×1024
- Mobile: 390×844
