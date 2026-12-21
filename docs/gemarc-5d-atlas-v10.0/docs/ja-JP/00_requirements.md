# 要件定義 / 業務要件 / 機能要件 / 非機能要件

> 出典: Universal GemArc 5D Design Atlas v10.0 — 本書は `src/model/factory.ts`（単一事実源）から自動生成している。数値・ID は実行時モデルと一致する。
> 重要: 本図集の入力（参照リポジトリ / 対象 Git / ローカル工程 / 要件）は空である。記載内容はすべて **Designed**（設計）であり、**Implemented** ではない。


## 1. 要件一覧

| ID | 意図 | 測可能受入基準 | Non-Goals | 影響次元 | 関連 Case | 関連 Test |
| --- | --- | --- | --- | --- | --- | --- |
<a id="REQ-001"></a>| **REQ-001** | 利用者は商品を選んで注文を確定できる。 | <br>・POST /orders が 202 を返し OrderPlaced イベントが 1 件記録される<br>・在庫不足時は 409 が返る | <br>・予約販売の在庫引当は対象外 | 1D / 2D / 3D / 4D / 5D / Prototype |  | TC-0001, TC-0002 |
<a id="REQ-002"></a>| **REQ-002** | 決済は冪等に処理され、重複請求が発生しない。 | <br>・同一 idempotency key の再送は 1 回のみ課金される<br>・2 回目の応答は PaymentResult(duplicate=true) | <br>・部分.capture の分割請求は対象外 | 2D / 3D / 4D / 5D |  | TC-0003, TC-0004 |
<a id="REQ-003"></a>| **REQ-003** | 決済ゲートウェイがタイムアウトした場合、有界のリトライで回復する。 | <br>・タイムアウト後 max=2 回リトライする<br>・全滅時は補償イベントが 1 件発生する | <br>・手動再実行 UI は対象外 | 4D / 5D |  | TC-0005, TC-0006 |
<a id="REQ-004"></a>| **REQ-004** | 在庫不足時は在庫を引当せず、注文を明示的に拒否する。 | <br>・stockSufficient=false で 409 が返る<br>・OrderPlaced は発行されない | <br>・欠品時の代替提案は対象外 | 2D / 4D / Prototype |  | TC-0002 |
<a id="REQ-005"></a>| **REQ-005** | リスク評価が利用できない場合も注文処理は継続する（劣化）。 | <br>・Fraud Scorer timeout で注文は Failed にならない<br>・FraudDegraded イベントが記録される | <br>・リスクスコアによる自動拒否は対象外 | 4D / 5D |  | TC-0007 |
<a id="REQ-006"></a>| **REQ-006** | 利用者は自分の注文履歴を参照できる。 | <br>・GET /orders/{id} が ScreenState を返す<br>・注文状態遷移が画面に反映される | <br>・PDF 発行は対象外 | 1D / 3D / Prototype |  | TC-0008 |

## 2. 出所（provenance）

- `REQ-001`: atlas-authored (no upstream requirement doc)
- `REQ-002`: atlas-authored (no upstream requirement doc)
- `REQ-003`: atlas-authored (no upstream requirement doc)
- `REQ-004`: atlas-authored (no upstream requirement doc)
- `REQ-005`: atlas-authored (no upstream requirement doc)
- `REQ-006`: atlas-authored (no upstream requirement doc)

## 3. 非機能要件（NFR）

| 区分 | 目標 | 状態 |
| --- | --- | --- |
| 性能 | 同期応答 p95 < 500ms / p99 < 1.5s（設計目標） | TBD — 実測環境未確定 |
| 可用性 | 外部依存の障害でも主流程は劣化付きで継続 | DEC-0003 で設計 |
| セキュリティ | TLS 1.3 既定 / 境界跨越は mTLS + スコープ RBAC | 設計済み・未実装 |
| 観測 | 3 本柱（metrics / logs / traces） | 設計済み・未実装 |
| 移管性 | file:// でオフライン動作 | **実測済み**（E2E J00） |

> NFR の数値は **未実測**である。実測値の記載を要するものは本欄で TBD とし、根拠学时と合否計画を記録すること。

## 4. 関連

- 追跡: `16_traceability.md`
- 試験: `14_test_design.md`
