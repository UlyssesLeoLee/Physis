# D1 — Domain Definition（領域定義）

> **Universal GemArc 5D Design Atlas v9.0** の **D1 次元**。プロジェクトが「何を／誰のために／どこまで」を確定する起点。
>
> **対応する入力**：`project_input.{name, summary, user_requirements, target_git_repositories, local_folders, files_and_designs}`。入力が空欄でも本テンプレートを起点に記入でき、`auto` 命名規約に従って識別子が補完される。
>
> **編集責任者**：Domain Lead（Mavis は既定で代筆、追って人間合意時に改訂履歴へ反映）。

---

## 1. プロジェクト識別子

### 1.1 一意識別子（必須）

| 項目 | 値 | 取得方法 / 既定補完規則 |
| --- | --- | --- |
| `atlas_id` | `<project_slug>`-5d-v9.0 | `project_input.name == "auto"` 時、`reference_github_repositories[0].url` → なければ `local_folders[0].path` のベース名 → それでも無ければ `atlas-unbound` を使用 |
| `display_name` | _未記入_ | `project_input.summary` 先頭 32 文字を仮題とする |
| `classification` | _未記入_ | `source_roles[0] = primary` を既定、テンプレ利用時は `baseline` |
| `lifecycle_stage` | `proposal` | 提出 → 承認 → 構築 → 運用の 4 段階。本書は既定 `proposal` |

> **不変条件**：空白セルは「未記入」を意味し、不正データではない。レポート時は欠落セル数を 0 にしない（= 進捗指標として残す）。

### 1.2 バージョン整合

本書は `output.version = v9.0` に固定。`v8.x` 以前の差分は **変更履歴セクション** に集約し、本文に残さない。

---

## 2. スコープ境界

### 2.1 In-Scope

- _未記入_
- _未記入_

### 2.2 Out-of-Scope

- _未記入_
- _未記入_

### 2.3 仮定（Assumptions）

| # | 仮定 | 根拠 | 反証条件 |
| --- | --- | --- | --- |
| A1 | プロジェクトの主言語は `languages.ui = zh-CN` である | `project_input.languages.ui` 既定値 | UI 言語が複数同時要求される場合、D3 を参照し追加 |
| A2 | 配布物はオフライン核（`execution_environment.offline_core_required: true`）を持つ | 同上 | 接続必須依存を導入する場合、`forbidden_assumptions` を更新 |

### 2.4 禁止仮定（Forbidden Assumptions）

`project_input.product_to_design.forbidden_assumptions` を逐語コピー。空欄の場合：

- ユーザーは認証基盤を持つ（持たない場合は D2 で ID プロバイダを再定義）
- データは国境を跨がない（跨ぐ場合は D4/D5 を更新）

---

## 3. ステークホルダー（利害関係者）

| 役割 | 氏名 / ハンドル | 責務 | サインオフ範囲 |
| --- | --- | --- | --- |
| **Domain Lead** | _未記入_ | スコープ・用語・優先順位の最終判断 | D1, D2 |
| **Tech Lead** | _未記入_ | アーキ・技術選定 | D2, D4 |
| **SRE Lead** | _未記入_ | 可用性・観測性 | D4, D5 |
| **Reviewer** | _未記入_ | 品質ゲート | D5 |
| **PM** | _未記入_ | リリース判定 | D1 → D5 横断 |
| **End User proxy** | _未記入_ | 要件妥当性の否定権 | D1, D3 |

> **既定運用（Mavis）**：5 役の氏名・サインオフ欄は本書時点で空欄のまま固定し、実名確定後に改訂履歴へ 1 行追記（**回溯的遡及記述は禁止**）。

---

## 4. ユーザーストーリー（収集テンプレート）

> 5 件以上の **ユーザーストーリー** を収集してから D2/D3 に進む。1 件あたりの形は次の通り：

```
US-<id>
  as a <persona>
  I want <capability>
  so that <business value>
  acceptance:
    - <observable>
    - <observable>
    - <observable>
  non_goals:
    - <does NOT do>
  open_questions:
    - <owner>:<question>
```

### 4.1 収集済みのストーリー（未記入）

- US-_未記入_

### 4.2 バックログ（保留、未整理）

`keep_unresolved_in_backlog: true` のため、未確定項目は本節に残す。`reference_look_and_feel` 由来の閲覧気分のような非機能要望もここに集約。

---

## 5. 用語集（Glossary）

| 用語 | 定義 | 初出 | 別名 / 反義 |
| --- | --- | --- | --- |
| _未記入_ | _未記入_ | _未記入_ | _未記入_ |

---

## 6. コンプライアンス / 法務 / 規制境界

`reference_github_repositories[*].do_not_borrow` に出現する「ライセンス不明」「未許諾素材」を一切参照しない。`borrow` 項目のみが流入を許される。

---

## 7. 変更管理

| 項目 | ルール |
| --- | --- |
| 提案手段 | issue タイトル先頭は `task.issue_title_prefix = "图集"` |
| 承認権 | Domain Lead + PM（無人時は Mavis が既定承認） |
| 記録先 | 本書の **変更履歴** を唯一の真実とする |
| 過去版保管 | `docs/gemarc-5d-atlas-v9.0/archive/` にスナップショットを保存 |

---

## 8. 変更履歴

| # | 日付 (JST) | 担当 | 変更点 |
| --- | --- | --- | --- |
| 1 | _未記入_ | _未記入_ | v9.0 初版テンプレート作成 |

---

## 9. D1 完了チェック（次工程への引き渡し条件）

- [ ] `atlas_id` と `display_name` が確定している
- [ ] In/Out-of-Scope が空でない
- [ ] 5 役すべてのサインオフ欄が存在する（空でも可、ただし履歴に記録）
- [ ] US が 5 件以上、`open_questions` の所有者が指定されている
- [ ] 用語集に於いて曖昧語（だいたい、おそらく、等）が残っていない
