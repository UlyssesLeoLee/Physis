# D4 — Deployment Design（配備設計）

> **Universal GemArc 5D Design Atlas v9.0** の **D4 次元**。配備の形・移動経路・環境境界を確定する。
>
> **対応する入力**：`project_input.product_to_design.{backend, database, messaging, integrations, deployment_environment, architecture_constraints, nonfunctional_targets}`。
>
> **既定方針（この Atlas に固有）**：
>
> 1. **エッジ層 / リバースプロキシ**：既定で **envoy** を使用。nginx は例外扱い（既定逸脱時に理由 + 改訂履歴）。
> 2. **envoy 配備形態**：**独立 deployment** を既定とし、istio サイドカーによる自動注入は既定外。
> 3. **オフライン核**：`execution_environment.offline_core_required: true` を満たす構成を取り、主機能セットはオフラインでも稼働すること。

---

## 1. アーキテクチャ全景（プレースホルダ）

```mermaid
flowchart LR
    U([利用者]) --> Edge
    subgraph Edge[エッジ層]
        direction TB
        Envoy[envoy deployment<br/>独立 ClusterIP]
    end
    Edge --> Svc[業務 svc:// ClusterIP]
    subgraph App[業務層]
        Bk[Backend]
        Fr[Frontend / 配信物]
    end
    Svc --> Bk
    Fr --> Static[/envoy file_system<br/>HTTP filter/]
    Bk --> DB[(DB)]
    Bk --> Bus[(Messaging)]
    Bk --> Ext[(外部統合)]
```

---

## 2. エッジ層（envoy / Reverse Proxy）

### 2.1 採用理由（既定）

- 静的資産（`gm-console` dist など）の file_system 提供
- TLS 終端
- mTLS 終端
- 上流ルーティング

### 2.2 配備形態

| 項目 | 既定 | 補足 |
| --- | --- | --- |
| リソース種別 | Deployment | DaemonSet は既定外 |
| Service | ClusterIP | L7 終端を envoy 側で完結 |
| 自動注入 | **しない** | istio 等の sidecar 注入を既定としない |
| 設定反映 | ConfigMap + リロード API | 反映確認を D5 ログに必ず残す |
| 観測 | access_log 形式を D5 と合意 | フィールドは EnvFilter で固定 |

### 2.3 nginx 退避条件

以下 **両方** を満たす場合のみ許可：

1. envoy で到達不能な **技術的理由** がある
2. 改訂履歴に **理由の一次出典**（issue / 設計メモ）を明記する

---

## 3. 業務層

### 3.1 Backend

| 観点 | 既定 | 補足 |
| --- | --- | --- |
| API 契約 | OpenAPI v3.1（`templates/api-spec.md` 参照） | |
| 認証 | 必要時に D2 / 5.2 で ID プロバイダを定義 | 仮定禁止 |
| 同期応答 | p95 < 500ms / p99 < 1.5s | 計測は D5 |
| 非同期 | 必ず Transaction 型のイベントを残す | D2 参照 |

### 3.2 Frontend / 配信

- エッジでの配信を既定とする（envoy の file_system HTTP filter）
- ブラウザキャッシュと CDN 役割は `deployment_environment` に従う
- オフライン核は `execution_environment.offline_core_required` を満たす範囲で必ず動作

### 3.3 Messaging

| 観点 | 必須 |
| --- | --- |
| メッセージ識別子 | 連番ではなく UUIDv7、推測不能 |
| 重複耐性 | at-least-once を既定、冪等キーを必須 |
| 順序保証 | 必要な箇所だけパーティションキーで確定 |
| 失敗 | Dead Letter Queue を独立に用意、保持期間と削除を D2 規約に沿って分離 |

---

## 4. CI / CD

### 4.1 パイプライン

1. 静的解析 / フォーマット
2. 単体テスト
3. 統合テスト（テストコンテナ使用は **同時 2〜3 lane まで**、本機制約に従う）
4. ビルド → 署名 → アーティファクト登録
5. 段階的配備（dev → stage → prod の手動ゲート既定）

### 4.2 並列度

- 並列リンク時に **LNK1104** 等の資源衝突を観測したら `-Jobs 1` に退避する（D5 ログの閾値に従う）
- レーンごとの `CARGO_TARGET_DIR` / `node_modules` を隔離し、共有キャッシュのロックを分散化

### 4.3 リリースゲート

| 観点 | 必須 |
| --- | --- |
| スキーマ変化 | Transaction 追加型 / Master 改訂の日付を PR 本文に明記 |
| Destructive | データ移行バッチを事前提示、ロールバック手順を本文に明記 |
| 観測 | 新たに発火する閾値 / 通知先を追加する PR を同時投入 |

---

## 5. 環境トポロジ

| 環境 | 目的 | データ | アクセシビリティ |
| --- | --- | --- | --- |
| dev | 開発者個別 | 合成 | 完全遮断 |
| stage | 統合検証 | 業務形跡のコピー | 制限公開 |
| prod | 業務本番 | 業務データ | 業務ネットワークのみ |

> **昇格順序**：dev → stage → prod。逆流禁止。
> **データ戻し**：prod → 他環境は禁止。例外は破壊バッチを別 flow として必ず記録。

---

## 6. セキュリティ境界

| 観点 | 既定 |
| --- | --- |
| 通信 | TLS 1.3 既定、暗号スイートを明示 |
| 認証 | ID プロバイダで集中 |
| 認可 | RBAC + リソーススコープ |
| 秘密情報 | Vault / SealedSecret、Docker / k8s secret を直接編集しない |
| 観測 | 全アクセスの **重要境界イベント** を D5 に流す |

---

## 7. 禁止事項

- プロダクションに **direct push** しない（`task.allow_remote_push: false` を継承）
- フィードバックに **未検証ライセンス素材** を混入しない（`forbidden_assumptions`）
- `task.allow_production_deployment: false` を継承し、本書を用いたプロダクション直接展開は禁止

---

## 8. 変更履歴

| # | 日付 (JST) | 担当 | 変更点 |
| --- | --- | --- | --- |
| 1 | _未記入_ | _未記入_ | v9.0 初版テンプレート作成 |

---

## 9. D4 完了チェック

- [ ] エッジ層が envoy 独立 deployment で記載されている
- [ ] 既定逸脱（例：nginx 採用）があれば改訂履歴に **理由 + 一次出典** が明記されている
- [ ] CI の並列度ルールが **本機制約** と整合している
- [ ] 環境昇格順序とデータ戻しの禁止が明記されている
- [ ] セキュリティ境界と観測境界が D5 と矛盾しない
