# 運用設計

> 出典: Universal GemArc 5D Design Atlas v10.0 — 本書は `src/model/factory.ts`（単一事実源）から自動生成している。数値・ID は実行時モデルと一致する。
> 重要: 本図集の入力（参照リポジトリ / 対象 Git / ローカル工程 / 要件）は空である。記載内容はすべて **Designed**（設計）であり、**Implemented** ではない。


## 観測 3 本柱

| 柱 | 役割 | バックエンド |
| --- | --- | --- |
| metrics | 数値時系列 | TBD |
| logs | 構造化イベント | TBD |
| traces | 分散トレーシング | TBD |

## 必須メトリクス（設計）

- `<request>.latency`（p95 / p99 の 2 段）
- `<request>.error_rate`（段階通知）
- `<queue>.lag`（上限超過で Pager）
- `<dependency>.reachability`（連続失敗 3 回で Warning）

## 障害時

- 重大度 SEV-1〜4、初動チェックリストは D5 の設計に対応
- ポストモーテム: `templates/incident-postmortem.md` 相当の書式（回顧的記述禁止）
