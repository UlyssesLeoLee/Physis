# 画面遷移

> 出典: Universal GemArc 5D Design Atlas v10.0 — 本書は `src/model/factory.ts`（単一事実源）から自動生成している。数値・ID は実行時モデルと一致する。
> 重要: 本図集の入力（参照リポジトリ / 対象 Git / ローカル工程 / 要件）は空である。記載内容はすべて **Designed**（設計）であり、**Implemented** ではない。


| from | event | action | to / 結果 |
| --- | --- | --- | --- |
| PG-0001 | click (CW-0004) | Navigate | PG-0002 |
| PG-0001 | change (CW-0002) | Filter | FX-0001 |
| PG-0002 | click (CW-0013) | SubmitMock [guard variables.submitAttempted != 'true'] | FX-0004 |
| PG-0002 | input (CW-0010) | SetVariable | — |
| PG-0002 | change (CW-0011) | SetVariable | — |
| PG-0002 | change (CW-0012) | Validate | — |
| PG-0003 | click (CW-0022) | SetState | Cancelled |
| PG-0003 | load (CW-0020) | Load | FX-0007 |
