# BACKLOG.md — 未解決事項（Universal GemArc 5D Design Atlas v10.0）

> 区分は v10 `source_and_truth.gap_handling` に従う。
> **GAP_SOURCE_DOCUMENT / GAP_BUSINESS_DECISION / ATLAS_FAIL / NOT_APPLICABLE** を混同しない。
> すべての項目に **负责人** と **合否計画** を付す。根拠なく完了扱いしない。

---

## A. GAP_SOURCE_DOCUMENT — 上流の入力が欠落（図集の失敗ではない）

| ID | 項目 | 影響 | 负责人 | 合否計画 |
| --- | --- | --- | --- | --- |
| SRC-001 | 参照 GitHub リポジトリ（URL 空） | 意匠・工学的パターンの対照対象なし。D1/D3 は Designed の状態で確定 | Domain Lead | URL 記入後に `borrow` / `do_not_borrow` をReviewed し、差分を `docs/ja-JP/02_architecture.md` に追記 |
| SRC-002 | 対象 Git リポジトリ（URL 空） | 実装状態の一次証拠が無い。**実装済みと宣言できない** | Tech Lead | 追加後 `path:startLine-endLine` + revision を採録し `DESIGNED_ONLY` を解除 |
| SRC-003 | ローカル工程フォルダ（パス 空） | 実コードとの突合未実施 | Tech Lead | 追加後 `models/architecture.json` を再生成して差分提示 |
| SRC-004 | 要件資料（`files_and_designs` 空） | REQ-001〜006 は図集自述。優先度と業務影響度が未確定 | PM | 資料受領後に traceability を再生成し、外部証拠へ置換 |
| SRC-005 | `product_to_design.*` 全部空 | 対象技術スタック（client / backend / DB / MQ / 統合 / 配置環境）が未確定 | Tech Lead | 記入後に技術判定を反映。**CRM / Flutter / Rust / LINE 等を既定で持ち込まない** |
| SRC-006 | `reference_look_and_feel`（path/url 空） | 意匠の借用なし。D3 は既定トークンのまま | Design Lead | 記入後に `borrow` のみ取り込み、`do_not_borrow` を機械チェック |

---

## B. GAP_BUSINESS_DECISION — 業務判断待ち（デフォルトの事実を作らない）

| ID | 項目 | 現在の扱い | 负责人 | 合否計画 |
| --- | --- | --- | --- | --- |
| BL-001 | NFR の数値目標（性能・可用性） | **TBD**。`docs/ja-JP/00_requirements.md` に TBD として明示 | Tech Lead | stage 環境で計測し p95/p99 を記録して確定。**実測値を先に書かない** |
| BL-002 | 観測バックエンド（metrics / logs / traces） | TBD。メトリクス名と閾値のみ設計済み | SRE Lead | 実装時に選定し、閾値と通知先を PR と同時投入 |
| BL-003 | 実装先工程技术スタック | TBD。設計はスタック非依存 | PM + Tech Lead | スタック確定後に API / DB 契約を実体へ寄せる |
| BL-004 | **Coverage 計測**（行 / 分岐） | **未計測**。目標（分岐 >=90%、Guard/Transition 100%）は仕様にあるが実測なし | QA Lead | `c8` / `vitest --coverage` を導入し、**実測分母と結果**を `QA_FINAL.md` §5 に追記 |
| BL-005 | 幂等キーの保存期間・失効 | 契約 `Idempotency-Key` は定義済み、保存期間は未定義 | Tech Lead | 保持戦略を `docs/ja-JP/06_data_model.md` に追記 |
| BL-006 | 通知の到達保証（再送戦略） | Fixture のみ、送信保証は未設計 | SRE Lead | 保証レベル（at-most / at-least）を決定し Case を追加 |

---

## C. ATLAS_FAIL — 図集側の失敗

| ID | 項目 | 状態 |
| --- | --- | --- |
| — | **該当なし** | 単体 47/47、E2E 18/18、移植性ゲート PASS、証拠連鎖ゲート PASS |

---

## D. NOT_APPLICABLE — 適用外（理由を明記）

| ID | 項目 | 理由 |
| --- | --- | --- |
| NA-001 | 実 GPU 描画品質の評価 | 本機検証はヘッドレス Chrome。ジオメトリは実 mesh であり WebGL 2.0 描画は確認済みだが、ネイティブ GPU の描画品質は評価対象外 |
| NA-002 | 本番デプロイ | `task_scope.deploy_target_product: false` |
| NA-003 | 対象製品の実装 | `task_scope.build_target_product: false`。本図集は設計図集であり、実装は `docs/AI_IMPLEMENTATION_HANDOFF.md` の契約に委ねる |
| NA-004 | Chromium 以外のブラウザ | 検証環境はシステム Chrome 156 のみ。Firefox / Safari / Edge は未検証として残す |

---

## E. 技術的負債（軽微・品質改善）

| ID | 項目 | 内容 | 负责人 |
| --- | --- | --- | --- |
| BL-007 | `design-system/*.json` の二重管理 | トークン値が CSS と `src/ui/state.ts` の `DOMAIN_COLOR` に字面重複。実行時に JSON からは読まない。**値の不一致は未検出**だが単一化していない | Design Lead |
| BL-008 | 2D の store 購読の退避 | `d2_canvas.ts` の `store.subscribe` が mount ごとに増え、購読数が無制限に増える（機能影響は小。マウントは 1 回だが再入時の退避経路が無い） | Dev Lead |
| BL-009 | 状態機械の規則との二重定義 | `STATE_MACHINES`（SM-0001）と `RULES` が同じ遷移を別々に表現。片方だけの更新で乖離しうる | Tech Lead |
| BL-010 | 図形 CONFIG の静的保持 | `models/diagram-definitions.json` の `layout` は空。実レイアウトは描画時に算出 | Dev Lead |
| BL-011 | 一時パッチスクリプトの残置 | **解消済み**。作業用 `tools/_patch-*.mjs` / `tools/_diag*.mjs` は回収（mavis-trash 経由）し、配布物に残していない | Dev Lead（完了） |
| BL-012 | **`$` 退化ゲートは `length` 场景を自動判定しない**（単一要素にも複数要素にも `length` があるため）。現状は INFO 扱いで人手確認 | QA Lead | 真の誤りは E2E の失敗として現れる。`length` を使う箇所はセレクタ直观で人が読む運用とする |
| BL-014 | **`tsc --noEmit`（strict 型検査）を常設門禁化済みだが、CI 未接続**。ローカル実行のみで守られている | Dev Lead | CI に `npm run verify`（tsc + 単体 + E2E + 門禁 4 種 + 変異テスト）を接続する |
| BL-015 | 変異テストは M1〜M4 の 4 変異のみ。命令的な分岐の網羅は未達 | QA Lead | 影響度の高い関数から変異を追加し、段階的に増やす |
| BL-013 | 次元継承チェーンの**ケース/干渉の復元は state 内の 1 世代分**。多次元来回しても chain は下の段から破棄される設計だが、「どの干渉 조합で 5D を開いたか」の履歴は保持しない | PM + Tech Lead | 必要なら ScenarioGraphDelta の履歴を別モデルとして追加 |

---

## F. 優先順位

| 順位 | 項目 | 理由 |
| --- | --- | --- |
| 1 | SRC-002 / SRC-003 / SRC-004 | 一次証拠が入れば `DESIGNED_ONLY` を解除でき、图的価値が根本的に変わる |
| 2 | BL-004 | 唯一「計測していないのに目標値を語れる」places。Coverage は数字で語ろうとするため、実測前に確定させない |
| 3 | BL-001 / BL-002 | NFR と観測バックエンドは実装着手前に必要 |
| 4 | BL-007 / BL-008 / BL-009 | 二重定義と購読リーク。機能欠陥ではないが、継続すると実装の信頼性を下げる |
| 5 | BL-011 | 配布物の整理 |

---

## G. 変更履歴

| # | 日付 (JST) | 担当 | 変更点 |
| --- | --- | --- | --- |
| 1 | 2026-10-21 | Mavis (代签) | v10.0 初版作成。対抗審査（AA-v10.0-01）で確定した未解決事項を登録 |
