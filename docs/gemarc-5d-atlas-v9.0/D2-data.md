# D2 — Data Design（データ設計）

> **Universal GemArc 5D Design Atlas v9.0** の **D2 次元**。データの形・流れ・寿命を確定する。
>
> **対応する入力**：`project_input.product_to_design.{database, integrations}` および `nonfunctional_targets`。
>
> **基本方針**：基本設計の表は必ず **Work（作業中） / Transaction（履歴） / Master（参照）** の三類に横展開する（横展開原則: 2026-09-01 確立）。

---

## 1. ドメインモデル全景

> テンプレート段階では ER 図を **プレースホルダ** とし、初回実装の前に mermaid / drawio で確定する。

```mermaid
erDiagram
    WORK ||--o{ TRANSACTION : produces
    WORK {
        string id PK
        string session_id
        string status
        datetime created_at
        datetime cleared_at "完了後クリーンアップ"
    }
    TRANSACTION {
        string id PK
        string event_type
        json payload
        datetime occurred_at "append-only"
    }
    MASTER {
        string id PK
        string name
        json attributes
        datetime valid_from
        datetime valid_to "SCD Type 2 用"
    }
```

> 三類のみを示すパターンであり、**派生する追加類は同類に従う**（例：スナップショット系、外部参照系、索引系）。

---

## 2. Work（作業中）

| 項目 | 説明 |
| --- | --- |
| 寿命 | セッション / 単発フローに束縛 |
| 永続化 | 任意。完了後クリーンアップが原則 |
| 例 | 編集下書き、入力フォーム途中状態、UI スクロール位置 |

### 2.1 設計ルール

1. 主キーは `<session_id>-<local_seq>` か `UUIDv7`、推測困難な乱数を含める
2. タイムスタンプは **作成** と **完了** のみで、ライフサイクル全体を表現
3. 肥大化検知：レコード数 / 合計バイト数に閾値を D5 で観測する
4. 失敗時の扱い：明示的に **失敗状態** を残し、無音削除しない

### 2.2 クリーンアップ戦略

- 成功 → 即時削除
- 失敗 → アーカイブせず `Work.failed=true` として孤立検知対象にする
- アイドル → N 分経過でバッチ掃除（D5 の cron で運用）

---

## 3. Transaction（履歴）

| 項目 | 説明 |
| --- | --- |
| 寿命 | 永久（append-only） |
| 書き込み | 1 イベント = 1 レコード、更新禁止 |
| 削除 | 法務 / 規制要件に明記されたときのみ、**対応バッチを別途発行** |

### 3.1 イベント契約

```
T-<id> {
  occurred_at: ISO8601 with TZ,
  actor_id:    string,
  source:      string,         // 例: "ui.click", "api.post"
  event_type:  string,         // 過去形動詞、句読点なし
  payload:     json,           // スキーマは event_type 毎に固定
  correlation_id: uuid,        // 連結解析用
  causation_id?: uuid,        // 親イベント参照
  retention_policy: "permanent" | "days:<N>" | "until:<iso>"
}
```

### 3.2 不変条件

- スキーマ変更は **新 event_type** を発行する。既存を書き換えない
- 削除バッチは独自 `event_type=retention.purge` として **Transaction 自身が記録**する
- **CAP**（整合性 / 可用性 / 分断耐性）のどれを優先するか D5 と整合させる

---

## 4. Master（参照）

| 項目 | 説明 |
| --- | --- |
| 寿命 | 長期 |
| 変化 | 緩徐（SCD: Slowly Changing Dimensions） |
| 履歴 | Type 2（有効期間二行保持）を既定 |

### 4.1 共通列

- `id` 主キー、外部公開は **別名** で参照（ID 直公開を避ける）
- `name_zh`, `name_ja`, `name_en` 多言語必須（`languages.supported` に整合）
- `attributes` JSON 拡張は最終手段
- `valid_from`, `valid_to` SCD Type 2 に必須
- `etag` 楽観ロック D5 と整合

### 4.2 例

- 国 / 通貨 / 言語 / ロール定義 / 組織区分 / 業務カテゴリ …

---

## 5. API データ契約（OpenAPI 抜粋）

> 全体版は `templates/api-spec.md` を参照。本書は API の **データ側面** に絞る。

### 5.1 レスポンスの三層

1. **Envelope**：メタ（`request_id`, `trace_id`, `server_time`）
2. **Body**：データ本体
3. **Footer**：警告・規約違反の予告（次バージョンで廃止予定等）

### 5.2 例外

- 4xx：修正可能、利用者が対処すべき
- 5xx：サーバ側、観測連携（D5）に通知
- 4xx / 5xx の境界は曖昧にせず一覧化（後述 `templates/api-spec.md` 参照）

---

## 6. データ配置と境界

| 観点 | 既定 | 根拠 |
| --- | --- | --- |
| 機微区分 | 規制該当列を **専用カラム群** にまとめ DLP フック対象にする | `nonfunctional_targets` |
| 暗号化 | at rest / in transit とも必須、平文は禁止 | 既定 |
| 越境 | 越境移動は禁止、例外は事前合意 | 既定 |
| 派生データ | 計算で求まるものは保存しない、再計算できる形でのみ保存 | 既定 |

---

## 7. 派生整理（横展開）

多分類が生まれた場合は本書に節を追加する（例: 監査専用 `AUDIT`、`SETTING` の分離等）。**既存類に押し込めない新規格が出てきたら必ず新節を追加** する。

---

## 8. 変更履歴

| # | 日付 (JST) | 担当 | 変更点 |
| --- | --- | --- | --- |
| 1 | _未記入_ | _未記入_ | v9.0 初版テンプレート作成 |

---

## 9. D2 完了チェック

- [ ] ER 図に Work / Transaction / Master の三類が網羅されている
- [ ] Work のクリーンアップ戦略が D5 と整合している
- [ ] Transaction のイベント型 `event_type` の命名が一意である
- [ ] Master の多言語列（3 言語）が埋まる予定である
- [ ] 機微区分と暗号化方針が D4 / D5 と矛盾していない
