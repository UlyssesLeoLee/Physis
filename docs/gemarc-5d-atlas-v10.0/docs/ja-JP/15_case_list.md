# ケース一覧

> 出典: Universal GemArc 5D Design Atlas v10.0 — 本書は `src/model/factory.ts`（単一事実源）から自動生成している。数値・ID は実行時モデルと一致する。
> 重要: 本図集の入力（参照リポジトリ / 対象 Git / ローカル工程 / 要件）は空である。記載内容はすべて **Designed**（設計）であり、**Implemented** ではない。


| Case ID | kind | 名称 | origin | 期待結果 | 要件 | 注入故障 |
| --- | --- | --- | --- | --- | --- | --- |
<a id="CS-0001"></a>| CS-0001 | Normal | 通常注文が成立する | DesignedSimulation | 注文状態 Completed、ShipmentCreated が 1 件。注文履歴から状態を確認できる。 | REQ-001, REQ-006 | — |
<a id="CS-0002"></a>| CS-0002 | Abnormal | 在庫不足で拒否される | DesignedSimulation | 注文状態 Rejected、OrderPlaced 0 件。 | REQ-004 | Fail@ND-0006(BusinessReject) |
<a id="CS-0003"></a>| CS-0003 | Boundary | 在庫がちょうど 1 件の境界 | DesignedSimulation | 在庫充足と判定され決済へ進む。 | REQ-004 | — |
<a id="CS-0004"></a>| CS-0004 | Concurrent | 同時注文が在庫を競合する | DesignedSimulation | 片方のみ成立、もう片方は拒否。 | REQ-001 | ResourceExhaust@ND-0004(CalleeDegrade) |
<a id="CS-0005"></a>| CS-0005 | Delay | 決済ゲートウェイが遅延する | DesignedSimulation | 遅延時間内に完了し、Completed へ到達する。 | REQ-003 | Delay@ND-0010(CallerRetry) |
<a id="CS-0006"></a>| CS-0006 | Timeout | 決済ゲートウェイがタイムアウトする | DesignedSimulation | Waiting 状態になりリトライイベントが発生する。 | REQ-003 | Timeout@ND-0010(CallerRetry) |
<a id="CS-0007"></a>| CS-0007 | Timeout | リスク評価がタイムアウトする（劣化） | DesignedSimulation | 注文は Failed にならず、FraudDegraded が 1 件記録される。 | REQ-005 | Timeout@ND-0017(CalleeDegrade) |
<a id="CS-0008"></a>| CS-0008 | DuplicateDelivery | イベントが重複配送される | DesignedSimulation | 冪等性により状態転移と副作用は 1 回だけ適用される。 | REQ-002 | Duplicate@ED-0012 |
<a id="CS-0009"></a>| CS-0009 | OutOfOrder | イベントが順序不同で届く | DesignedSimulation | 早期イベントは保留され、正しい順序で適用される。 | REQ-002 | OutOfOrder@ED-0011 |
<a id="CS-0010"></a>| CS-0010 | FailurePropagation | 決済失敗が上流へ伝播する | DesignedSimulation | Order Intake が Failed、補償要求が発行される。 | REQ-003 | Fail@ND-0010(CallerRetry) |
<a id="CS-0011"></a>| CS-0011 | Retry | リトライで回復する | DesignedSimulation | Recovered または Completed へ到達し、リトライ回数が記録される。 | REQ-003 | Fail@ND-0010(CallerRetry) |
<a id="CS-0012"></a>| CS-0012 | Recovery | 補償により回復する | DesignedSimulation | OrderCompensationRequired と OrderCancelled が発生し、Recovered へ。 | REQ-003 | Fail@ND-0010(CallerRetry) |
<a id="CS-0013"></a>| CS-0013 | Compensation | 補償 Edge が元の Edge を残す | DesignedSimulation | 元 Edge は存在し、補償 Edge が追加されている。 | REQ-003 | Fail@ND-0010(CallerRetry) |
<a id="CS-0014"></a>| CS-0014 | ResourceContention | イベントバスが飽和する | DesignedSimulation | Waiting 状態で待ち，随即失敗には至らない。 | REQ-001 | ResourceExhaust@ND-0013(CalleeDegrade) |
<a id="CS-0015"></a>| CS-0015 | Combined | 複合障害（決済 timeout + 通知失敗） | DesignedSimulation | 注文は Completed、通知のみ Failed。 | REQ-003 | Timeout@ND-0010(CallerRetry), Fail@ND-0016(CalleeDegrade) |

## 事件規則

| Rule ID | scope | when | then | retry | timeout |
| --- | --- | --- | --- | --- | --- |
| RL-0001 | ND-0004 | OrderSubmitted | Running | — | — |
| RL-0002 | ND-0006 | StockCheck | Running emit StockSufficient→ND-0004 alt StockInsufficient | — | 2000ms |
| RL-0007 | ND-0004 | StockInsufficient | Failed emit OrderRejected→ND-0004 | — | — |
| RL-0020 | ND-0004 | StockSufficient | Running | — | — |
| RL-0021 | ND-0006 | StockRead | Running | — | — |
| RL-0003 | ND-0009 | PaymentRequest | Running | max=2 backoff=500/1500 | 3000ms |
| RL-0004 | ND-0009 | Timeout | Waiting | max=2 backoff=500/1500 | — |
| RL-0005 | ND-0009 | PaymentFailed | Waiting | max=2 backoff=500/1500 | — |
| RL-0029 | ND-0010 | ChargeRequest | Running emit PaymentCaptured→ND-0009 | — | — |
| RL-0030 | ND-0010 | PaymentFailed | Failed emit PaymentFailed→ND-0009 | — | — |
| RL-0017 | ND-0009 | PaymentCaptured | Completed emit PaymentResult→ND-0004 | — | — |
| RL-0018 | ND-0004 | PaymentResult | Running | — | — |
| RL-0025 | ND-0009 | PaymentRetryExhausted | Failed emit OrderCompensationRequired→ND-0004 | — | — |
| RL-0026 | ND-0004 | OrderCompensationRequired | Failed emit OrderCompensationRequired→ND-0012 | — | — |
| RL-0006 | ND-0012 | OrderCompensationRequired | Recovered emit OrderCancelled→ND-0004 | — | — |
| RL-0027 | ND-0004 | OrderCancelled | Rejected | — | — |
| RL-0008 | ND-0013 | OrderPlaced | Running emit OrderPlaced→ND-0012 | — | — |
| RL-0019 | ND-0013 | PaymentCaptured | Running | — | — |
| RL-0009 | ND-0012 | OrderPlaced | Running emit ShipmentCreated→ND-0014 | — | — |
| RL-0014 | ND-0014 | ShipmentCreated | Completed emit ShipmentCreated→ND-0012 | — | — |
| RL-0024 | ND-0012 | ShipmentCreated | Completed | — | — |
| RL-0010 | ND-0017 | RiskScoreRequest | Running | — | 2000ms |
| RL-0011 | ND-0017 | RiskScoreTimeout | Failed emit FraudDegraded→ND-0012 | — | — |
| RL-0023 | ND-0012 | FraudDegraded | Running | — | — |
| RL-0012 | ND-0015 | NotificationRequest | Running | — | 5000ms |
| RL-0022 | ND-0016 | ProviderDeliver | Completed emit NotificationSent→ND-0015 | — | — |
| RL-0013 | ND-0015 | NotificationSent | Completed | — | — |
