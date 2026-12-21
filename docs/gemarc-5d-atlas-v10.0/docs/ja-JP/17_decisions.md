# 決定記録（ADR）

> 出典: Universal GemArc 5D Design Atlas v10.0 — 本書は `src/model/factory.ts`（単一事実源）から自動生成している。数値・ID は実行時モデルと一致する。
> 重要: 本図集の入力（参照リポジトリ / 対象 Git / ローカル工程 / 要件）は空である。記載内容はすべて **Designed**（設計）であり、**Implemented** ではない。


## DEC-0001 注文受理と決済を別コンテキストに分割する

- **文脈**: 在庫判定と決済の失敗モードが異なるため、同一トランザクション境界に置かない。
- **決定**: Order Intake Service と Payment Service を分離し、Payment 失敗時は補償イベントで戻す。
- **却下した案**: 単一サービスに統合（ SCA 失敗時の影響範囲拡大 )
- **結果**: 補償ワークフローが必須になる。4D/5D の Case 設計が支配的になる。
- **状態**: Accepted
- **根拠証拠**: EV-0002


## DEC-0002 イベントバスは At-Least-Once とし、受信側で冪等化する

- **文脈**: メッセージ重複Delivery と Out-of-Order が必ず発生する前提で設計する。
- **決定**: Bus は At-Least-Once、受信者は idempotency key で状態転移を 1 回だけ適用する。
- **却下した案**: Exactly-Once を要求（実装・運用コスト高）
- **結果**: 重複ケース（DuplicateDelivery）が必須テストになる。
- **状態**: Accepted
- **根拠証拠**: EV-0003


## DEC-0003 リスク評価の失敗は注文を止めない（劣化動作）

- **文脈**: リスク評価は補助判定であり、停止要因ではない。
- **決定**: Fraud Scorer timeout は Degraded 扱いとし、FraudDegraded イベントのみ発行する。
- **却下した案**: Fail-Closed（安全だが可用性を失う）
- **結果**: 4D で Degraded 状態を明示的に表現する必要がある。
- **状態**: Accepted
- **根拠証拠**: EV-0003


