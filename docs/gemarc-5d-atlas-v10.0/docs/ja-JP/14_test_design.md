# テスト設計

> 出典: Universal GemArc 5D Design Atlas v10.0 — 本書は `src/model/factory.ts`（単一事実源）から自動生成している。数値・ID は実行時モデルと一致する。
> 重要: 本図集の入力（参照リポジトリ / 対象 Git / ローカル工程 / 要件）は空である。記載内容はすべて **Designed**（設計）であり、**Implemented** ではない。


| Test ID | kind | タイトル | 要件 | Case | 期待 | 状態 |
| --- | --- | --- | --- | --- | --- | --- |
| TC-0001 | IT | 通常注文が成立する | REQ-001 | CS-0001 | 注文状態 Completed / ShipmentCreated 1 件 | NOT_TESTED |
| TC-0002 | IT | 在庫不足で拒否される | REQ-004 | CS-0002 | 409 / OrderPlaced 0 件 | NOT_TESTED |
| TC-0003 | IT | 冪等キーで重複請求されない | REQ-002 | CS-0008 | 課金は 1 回のみ | NOT_TESTED |
| TC-0004 | IT | 順序不同イベントが保留される | REQ-002 | CS-0009 | 正しい順序で適用される | NOT_TESTED |
| TC-0005 | ST | 決済タイムアウトでリトライする | REQ-003 | CS-0006 | Waiting + リトライイベント | NOT_TESTED |
| TC-0006 | ST | リトライ全滅で補償が走る | REQ-003 | CS-0012 | OrderCompensationRequired → OrderCancelled | NOT_TESTED |
| TC-0007 | ST | リスク評価 timeout でも注文は継続する | REQ-005 | CS-0007 | Failed にならず FraudDegraded 1 件 | NOT_TESTED |
| TC-0008 | UAT | 注文履歴から状態を確認できる | REQ-006 | CS-0001 | ScreenState が取得できる | NOT_TESTED |
| TC-0009 | UT | エッジ重複判定 | REQ-002 | — | MultiEdge として保持 | NOT_TESTED |
| TC-0010 | UT | 自己ループ検出 | — | — | SelfLoop として保持 | NOT_TESTED |
| TC-0011 | UT | 干渉は FactGraph を変更しない | — | — | FactGraph の Edge 集合は不変 | NOT_TESTED |
| TC-0012 | IT | イベント再生が 3 回一致する | — | CS-0001 | 3 回とも同一 Trace | NOT_TESTED |

## 実行

```bash
npm run test:unit     # 47 件
npm run test:e2e      # 12 旅程
npm run verify:portable
```

> 本表の `status` は **実装前** の状態であり、実行結果の写しではない。
> 実行結果は `QA_FINAL.md` を参照。
