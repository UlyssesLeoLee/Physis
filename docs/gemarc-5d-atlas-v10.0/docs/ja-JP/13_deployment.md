# 配置設計

> 出典: Universal GemArc 5D Design Atlas v10.0 — 本書は `src/model/factory.ts`（単一事実源）から自動生成している。数値・ID は実行時モデルと一致する。
> 重要: 本図集の入力（参照リポジトリ / 対象 Git / ローカル工程 / 要件）は空である。記載内容はすべて **Designed**（設計）であり、**Implemented** ではない。


| 環境 | 目的 | データ | 昇格 |
| --- | --- | --- | --- |
| dev | 開発 | 合成 | dev → stage → prod |
| stage | 統合検証 | 業務形のコピー | 同上 |
| prod | 本番 | 業務データ | — |

- prod → 他環境へデータを戻すことは **禁止**。
- エッジ層は envoy 独立 deployment（既定）。
