# Universal GemArc 5D Design Atlas v9.0 — README

> **本書は 5 次元（D1〜D5）に分割された設計資料のナビゲーター**。設計者・実装者・レビュー担当が同じ場所から参照し、変更管理を単一の真実（single source of truth）で運用するための目次と運用規範を提供する。

---

## 0. 位置づけ

| 項目 | 値 |
| --- | --- |
| Atlas 名 | **Universal GemArc 5D Design Atlas** |
| バージョン | **v9.0** |
| 配置場所 | `docs/gemarc-5d-atlas-v9.0/` |
| 入口 | `index.html`（5D 可視化マップ） |
| 既定 UI 言語 | `zh-CN` |
| 既定フォーマルドキュメント言語 | `ja-JP` |
| 既定レポート言語 | `zh-CN` |
| 既定出力ディレクトリ | `./`（本ディレクトリ） |
| 既定成果物パッケージ | `dist/`（このテンプレでは未生成） |
| 品質レポート | `QA_FINAL.md` |

---

## 1. 5D 構成

| 次元 | ファイル | 役割 |
| --- | --- | --- |
| **D1 — Domain Definition** | `D1-domain.md` | 何のため・誰のため・どこまで（領域定義・利害関係者・US・用語集） |
| **D2 — Data Design** | `D2-data.md` | データの形・流れ・寿命（Work / Transaction / Master） |
| **D3 — Dialog Design** | `D3-dialog.md` | 利用者との対話（IA / フロ / UI / A11y / i18n） |
| **D4 — Deployment Design** | `D4-deployment.md` | 配備の形・環境・CI/CD（既定：envoy 独立 deployment） |
| **D5 — Debug / Operate** | `D5-debug.md` | 観測・テスト・障害対応・ロールバック |

> **5D は段階ではなく、5 つの視座**である。実装フェーズで横断的に参照される（ある変更が D1〜D5 のうち複数をまたぐかを毎回確認する）。

---

## 2. 推奨ワークフロー

```
1. 入力整理   project_input.* を埋める
2. D1 → D2   まず D1 でスコープ / US を確定、D2 でデータ構造を確定
3. D3 → D4   入口・配備の形を D3/D4 で確定
4. D5 縦断   観測 / テスト戦略を **全 D の設計と同時に** 定義
5. checklist.md に沿って自己レビュー
6. QA_FINAL.md を発行
```

---

## 3. ファイル一覧

| 種別 | パス | 役割 |
| --- | --- | --- |
| 入口 | `index.html` | 5D をブラウザで俯瞰 |
| ガイド | `README.md` | 本書 |
| 自己点検 | `checklist.md` | 5D 全次元の完了チェック |
| D1 | `D1-domain.md` | 領域定義 |
| D2 | `D2-data.md` | データ設計 |
| D3 | `D3-dialog.md` | インタラクション設計 |
| D4 | `D4-deployment.md` | 配備設計 |
| D5 | `D5-debug.md` | 観測 / 運用設計 |
| レポート | `QA_FINAL.md` | 最終品質レポート（既定 zh-CN） |
| テンプレ | `templates/requirement-spec.md` | 個別仕様の雛形 |
| テンプレ | `templates/api-spec.md` | API 契約の雛形 |
| テンプレ | `templates/incident-postmortem.md` | 障害ポストモーテムの雛形 |
| 自検 | `tools/verify-atlas.mjs` | 交付物自己検証（リンク / 条数対帳 / バイト数 / 守門語 / オフライン核） |
| 図 | `assets/` | アーキ / フロ / スタイル参照 |

### 3.1 自検スクリプト

```bash
node tools/verify-atlas.mjs
```

検証内容：

| ID | 検証 |
| --- | --- |
| C1 | `index.html` 内の全 `.md` リンクの到達性 |
| C2 | `checklist.md` の各区「必須/推奨」件数 == `QA_FINAL.md` §4 の声称値（**総数が一致しても区別を突く**） |
| C3 | `QA_FINAL.md` §1.1 のバイト数 == ディスク実測値 |
| C4 | 守門キーワードの実在落点（envoy / nginx / Work / Transaction / Master / LNK1104 / SilentlyContinue / NO DATA / notmatch / 5 役 / US-） |
| C5 | `index.html` に外部リソース参照が無い（オフライン核） |

終了コード：`0` = 全通過、`1` = 失配あり（逐條印字）。

---

## 4. 安全規範（強い既定）

| # | 規範 | 出典 / 補強 |
| --- | --- | --- |
| S1 | **5 役責任者欄の空欄は許容**。無人時は Mavis が既定で代筆し、改訂履歴に 1 行だけ残す | D1 規定 |
| S2 | **実装コードがない事項の加筆を禁止**。回顧的記述は禁止、変更履歴に一次資料を明記 | D1 / D5 |
| S3 | **未検証ライセンス素材の借用を禁止** | D3 / D4 |
| S4 | **エッジ層は envoy 独立 deployment を既定** | D4 |
| S5 | **nginx 採用は例外**。理由と一次出典を改訂履歴に残す | D4 |
| S6 | **データ移行の逆戻りは禁止** | D4 / D5 |
| S7 | **`SilentlyContinue` を量具で使わない** | D5 |
| S8 | **集計器の入力が空のとき、`NO DATA` 以外の体裁の判定を返さない** | D5 |
| S9 | **`notmatch` を真偽値判定に転用しない**。先にスカラー文字列へ変換する | D5 |
| S10 | **並列リンクの `LNK1104` を見たら `-Jobs 1` に退避** | D5 |

---

## 5. 入力が未記入の場合の動的動作

| 入力 | 既定動作 |
| --- | --- |
| `project_input.user_requirements: []` | `US-_未記入_` 形式で記録、後は `keep_unresolved_in_backlog` に従って保留 |
| `reference_github_repositories[*].enabled = true` で `url == ""` | 該当行を **無効化** し、出典欄から除外 |
| `target_git_repositories` / `local_folders` が両方空 | `source_resolution = auto` に従い、参照は「未参照」と記録 |
| `reference_look_and_feel.path/url` が両方空 | D3 のスタイル欄は **既定トークンのまま** とし、borrow しない |
| `output.report` が `QA_FINAL.md` と一致 | 上書き（破損リスクなし、生成ごとに初期化） |

---

## 6. 変更管理

| 項目 | 規約 |
| --- | --- |
| タイトル | `task.issue_title_prefix = "图集"` を必ず前置 |
| 承認 | `governance.reviewer_approval_for_exemption = false` のため、エグゼンプションも Domain Lead / PM の合意で成立 |
| 記録 | 各 D 末尾の **変更履歴** を唯一の真実とする |
| 過去版保管 | `docs/gemarc-5d-atlas-v9.0/archive/<yyyy-mm-dd>/` にスナップショットを保存し、`README.md` からリンク |

---

## 7. ライセンス / 第三者素材

- 本テンプレート自体はプロジェクト内部に閉じる
- `reference_look_and_feel` から持ち込むのは **レイアウト / 配色 / 情報階層 / インタラクション方式** に限定
- 業務固有事実、エンティティ ID、原文コピーは絶対に流入させない

---

## 8. 参考リンク（必要時に追記）

- _未記入_

---

## 9. 変更履歴

| # | 日付 (JST) | 担当 | 変更点 |
| --- | --- | --- | --- |
| 1 | _未記入_ | _未記入_ | v9.0 初版テンプレート作成 |
