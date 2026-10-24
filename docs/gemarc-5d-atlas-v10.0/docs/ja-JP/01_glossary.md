# 用語集

> 出典: Universal GemArc 5D Design Atlas v10.0 — 本書は `src/model/factory.ts`（単一事実源）から自動生成している。数値・ID は実行時モデルと一致する。
> 重要: 本図集の入力（参照リポジトリ / 対象 Git / ローカル工程 / 要件）は空である。記載内容はすべて **Designed**（設計）であり、**Implemented** ではない。


| 用語 | 定義 | 関連要素 |
| --- | --- | --- |
| FactGraph | 設計の確定事実グラフ。5D の干渉で変更されない | `src/model/graph.ts` |
| ScenarioGraphDelta | 干渉の記録。FactGraph と分離して版管理する | `applyDelta()` |
| リング状態 | Idle / Running / Waiting / Completed / Failed / Recovered / Unknown | D3 / D5 の外枠表示 |
| Designed | 設計上存在するが未実装 | 本図集の事実状態の既定 |
| Implemented | 実装され、コード path:startLine-endLine と revision で証明できるもの | 本図集では **0 件** |
| DesignedSimulation | 決定論エンジンにより再計算された設計上仿真 | 全 15 Case |
| Unknown | 判定不能。Absent と区別する | 0D 存在性ゲート |
