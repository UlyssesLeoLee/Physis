# API 契約テンプレート（API Spec）

> **Universal GemArc 5D Design Atlas v9.0 / D2** で API の契約面を定義する雛形。OpenAPI v3.1 と整合する形を意図。

---

## 0. メタ

| 項目 | 値 |
| --- | --- |
| API ID | `API-<自動付番>` |
| タイトル | _未記入_ |
| バージョン | `v1.0.0` |
| 担当 | _未記入_ |
| 状態 | `draft` / `review` / `published` / `deprecated` |

---

## 1. エンドポイント

```yaml
openapi: 3.1.0
info:
  title: <name>
  version: <semver>
paths:
  /v1/<resource>:
    get:
      summary: _未記入_
      operationId: _未記入_
      responses:
        '200': { $ref: '#/components/responses/OK' }
        '4xx': { $ref: '#/components/responses/ClientError' }
        '5xx': { $ref: '#/components/responses/ServerError' }
```

## 2. 共通レスポンス三層

### 2.1 Envelope

```
{
  "request_id": "uuid",
  "trace_id":   "w3c-tracecontext",
  "server_time":"ISO8601"
}
```

### 2.2 Body

- データ本体（後述の型に従う）

### 2.3 Footer

```
{
  "deprecations": [
    {
      "path": "<jpath>",
      "since": "<semver>",
      "until": "<iso-date>",
      "reason": "<人間可読>"
    }
  ]
}
```

## 3. 型（Schema）

- _未記入_（OpenAPI 標準で十分）

## 4. 例外

| コード | 意味 | 想定対応 | 観測連携 |
| --- | --- | --- | --- |
| 4xx | 利用者修正可 | 即時修正 | _未記入_ |
| 5xx | サーバ側 | リトライ / 暫定 | D5 に通知 |

## 5. 認証 / 認可

- _未記入_

## 6. レート制限

- 既定値：`100 req/min/IP`、`1000 req/min/user`
- 超過時：`429 Too Many Requests` + `Retry-After`

## 7. バージョン管理

- URL パス：`/v1/...` を既定
- 互換性破壊：メジャーバージョン上げ、非推奨化期間 ≤ 6 か月

## 8. 観測フック

- 呼び出し時に **必ず** 共通 Envelope を出力
- 4xx / 5xx は `event_type` として D2 の Transaction に流す

## 9. 変更履歴

| # | 日付 (JST) | 担当 | 変更点 |
| --- | --- | --- | --- |
| 1 | _未記入_ | _未記入_ | 初版 |
