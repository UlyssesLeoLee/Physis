# QA_FINAL.md — Universal GemArc 5D Design Atlas v10.0 最終品質レポート

| 項目 | 値 |
| --- | --- |
| レポート ID | QA-v10.0-01 |
| 生成 | 2026-10-21 (JST) |
| 対象 | `docs/gemarc-5d-atlas-v10.0/` |
| 状態 | **PASS（実測による）** |
| レポート言語 | zh-CN（正式設計文書は ja-JP） |

---

## 1. 真実の出典と Revision

| 項目 | 実測値 |
| --- | --- |
| 上流入力（参照 GitHub / 対象 Git / ローカル工程 / 要件） | **すべて空** |
| 外部事実（`authoredByAtlas: false` の Evidence） | **0 件** |
| Evidence 総数 | 8 件（すべて `authoredByAtlas: true`＝図集自述） |
| 事実ノードの状態 | 17 / 17 が `Designed`（`Implemented` 0 件） |
| 辺 / テストの状態 | 25 / 25 `NOT_TESTED` ／ 12 / 12 `NOT_TESTED` |
| ケースの origin | 15 / 15 `DesignedSimulation`（`ObservedReplay` 0 件） |
| `meta.truthStatus` | `DESIGNED_ONLY` |
| 本図集の Git revision | 対象工程は未提供のため **N/A**。本図集自身が Physis 作業ツリー内で untracked（`?? docs/gemarc-5d-atlas-v10.0/`） |
| ソースのビルド | esbuild 0.24.0 / TypeScript 5.6.3 / Node 22.19.0 |

> **誠実性の取り決め**：入力が空である以上、図中の事実はすべて「設計」であり「実装」ではない。
> UI ヘッダに `DESIGNED_ONLY — 外部事実 0 件`、インスペクタに「実装済みと主張 0 件」を常時表示する。

---

## 2. ダブルクリックで開く方法

1. `docs/gemarc-5d-atlas-v10.0/index.html` を **ダブルクリック**（`file://` で開akal）
2. Chromium / Edge / Chrome で即座に動作する。**サーバ不要・npm 不要・CDN 不要**
3. 静的 HTTP 配信用の同一ビルドが `dist/index.html`（`index.html` とバイト同一）

実測（E2E J00）: `file://` でロード **103 ms**、コンソールエラー 0、未捕捉例外 0。

### 2.1 移植性の機械検証

`node tools/verify-portable.mjs` → **PASS**（`index.html` と `dist/index.html` の両方）

| 禁止事項 | 結果 |
| --- | --- |
| 遠隔 URL の `src`/`href` | PASS（0 件。残存 http 字面量は XML 名前空間と Konva のコメントのみ） |
| 遠隔 ES import | PASS |
| 動的 `import()` | PASS |
| `<script type="module">` | PASS（file:// で不可） |
| ローカル JSON の `fetch` | PASS |
| `eval` / `new Function` | PASS |
| 外部 Worker ファイル | PASS |
| 遠隔フォント | PASS |
| IndexedDB / ServiceWorker / localStorage | PASS（0 件） |
| Clipboard API | **降级経路あり**（Clipboard API → `execCommand` → テキスト選択 + `SELECTED` 表示） |

---

## 3. 実際に実装した次元とプロトタイプ

| 次元 | 実装 | 実測 |
| --- | --- | --- |
| **0D** | 内部存在性ゲート（独立ページなし） | Unknown を Absent と判定しない |
| **1D Prompt** | 生成 / 編集 / 検証 / コピー / エクスポート / 版差分 / 証拠リンク の **7 動作すべて** | J01 / J01b PASS（検証ボタンが実際に PASS/FAIL を出力） |
| **2D 無限画布** | Pan/Zoom, Minimap, Search, Layer, Filter, Focus, Group, Collapse, MultiSelect, Undo/Redo, Node/Edge/Port 個別選択, 要件追跡 | J02 / J02b PASS（ノード 17・辺 25描画、個別選択がインスペクタに連動） |
| **2D 独立工程図** | **14 種の図種**（UML×8, ER, DFD, BPMN, Security, Network, DataFlow）。浮窓（移動/拡縮/閉じ） | J03 PASS（浮窓 1・SVG 1・stereotype 確認） |
| **3D 空間グラフ論** | Three.js 実描画。意味階層 System→Building→Floor→Room→Node/Edge、左手系 +X右/+Y上/+Z前（Adapter 一箇所）、宝石 11 種、**独立 Edge**（宝石化しない）、12 View、9 種ナビゲーション、focus retreat、HTML ラベル層（文字が倒置しない） | J04 PASS（`canvas=1`, `degraded=0`） |
| **4D 動的 Case** | 決定論の離散イベントエンジン（論理時間 + シーケンス）。15 Case、Play/Pause/Step/Seek/Speed/Reset/Snapshot/Replay/CaseSwitch | J06 / J06b PASS（22 イベント・fingerprint 一致・再生位置が進行） |
| **5D 因果ラボ** | 9 種の干渉、**A/B 独立再計算**、FirstDivergence、12 要素の因果説明、FactGraph 不変の**実測**表示、Edge Rewrite（実配線） | J07 / J08 PASS（`verdict=DIFFERENCE` / `UNCHANGED edges 25→25` / 実配線記録あり） |
| **Prototype** | Konva.js 実编辑器（Stage/Layer/Transformer/Drag/Resize/Snap/Grid/整列/Z-Order/Undo/Redo/Hotspot）+ **実 DOM プレビュー**（19 Widget / 19 Action / 宣言的 Action DSL / 決定的 Fixture）+ 6 サブタブ + レスポンシブ 3 種 + PrototypeJSON / ActionGraphJSON / StateTransitionTable / Import&Replay | J09 / J09b / J10 / J11 PASS（Konva canvas 4・実 input 1・Trace 記録・Action 一覧） |

**Provenance**: Prototype は第 6 次元ではなく「独立の Prototype ワークスペース」であり、2D 無限キャンバスとは別物（`information-placement.yaml` に明記）。

---

## 4. 12 旅程の実測結果

`node tests/e2e/run-journeys.mjs` → **18 / 18 PASS**（Chromium / システム Chrome 156、file://）
詳細: `tests/e2e/journeys-report.json` / スクリーンショット 8 枚（`tests/e2e/screenshots/`）

| ID | 旅程 | 結果 | 実測証跡 |
| --- | --- | --- | --- |
| J00 | file:// で開く | PASS | load 103ms |
| J01 | 1D が開き要件から Prompt を生成 | PASS | `dimension=1D` / textLen 391 |
| J01b | 1D 検証ボタンが動作 | PASS | 出力に PASS/FAIL |
| J02 | 2D キャンバスにノード/辺 | PASS | nodes=17 edges=25 |
| J02b | ノード選択→インスペクタ連動 | PASS | `selection=node:ND-0001` |
| J03 | 独立工程図が浮窓で開く | PASS | windows=1 svg=1 stereotype=true |
| J04 | 3D が mount（WebGL 実描画 or DEGRADED） | PASS | canvas=1 degraded=0 |
| J05 | 選択に ER/UML/Seq/API/証拠/Case が実ID連動 | PASS | 4 セクション表示 |
| J06 | 4D が Case 選択でトレース生成 | PASS | events=22 cases=15 fingerprint 併記 |
| J06b | 再生位置の進行 | PASS | before ≠ after |
| J07 | 5D 干渉で A/B 再計算＋判定＋FactGraph 不変 | PASS | `DIFFERENCE` / `UNCHANGED 25→25` / shared=19 A=22 B=21 |
| J08 | InsertElement が A→B を A→X→B に実配線 | PASS | Edge Rewrite に再配線辺あり |
| J09 | Prototype の Konva canvas が mount | PASS | subTabs=6 canvas=4 |
| J09b | プレビューが実 DOM 入力/ボタンを持つ | PASS | textInputs=1 buttons=4 |
| J10 | ボタン押下で遷移と Action Trace | PASS | Trace 記録 |
| J11 | 設計とテストが Action 契約を一覧 | PASS | actionRows=true |
| J12 | 狭幅 390px で 5D 因果チェーン閲覧可＋検査器呼出 | PASS | causal=true / drawer 開 |
| J13 | 実行中コンソールエラー/未捕捉例外なし | PASS | 0 / 0 |
| **J14** | **1D で選んだ要件が 2D に引き継がれ（継承ハイライト表示）** | **PASS** | breadcrumb=`1D Prompt REQ-001 › 2D キャンバス` / inheritedHighlights=**6** |
| **J15** | **2D の選択がパンくずに積まれ、1D›2D の継承鎖が可視化される** | **PASS** | chain=`1D›2D›3D` |
| **J16** | **4D は 3D シーンの上に構築され、同一シーンで Trace を再生する** | **PASS** | canvas=**1** / events=22 / tlStatus=true / overlay=true |
| **J17** | **5D は A/B 2 つの 3D シーンを并列表示する** | **PASS** | canvases=**2** / A=true / B=true |
| **J18** | **2D に業務フローの演示アニメーションがあり、経路が手順どおりに提示される** | **PASS** | flowLayerElements=4 / ステップ本文あり |
| **J19** | **パンくずのクリックで上位次元へ戻り、選択も復元される** | **PASS** | `1D›2D` → `1D` / selection=`requirement:REQ-001` |

---

## 4.1 次元継承チェーン（1D → 2D → 3D → 4D → 5D）

各次元は独立したタブではなく、**同一の作業空間の段階的特化**として構成した。
上位で選んだ対象がそのまま下位に引き継がれ、パンくずで常に「今どこで何を選んだか」が 1 箇所で可視化される。

| 継承 | 実装 | 実測 |
| --- | --- | --- |
| **1D → 2D** | 1D で要件 / Prompt を選ぶと `deriveFocus()` が追跡マトリクスの実 ID で関連 Node / Edge / Case を導出し、2D が**橙の破線枠**で強調表示する | J14 PASS（REQ-001 → 6 ノード強調） |
| **2D → 3D** | 2D で選んだ Node / Edge を 3D のカメラがフォーカスし、関連ノード集合が退避（focus retreat）する | J15 PASS（chain=`1D›2D›3D`） |
| **3D → 4D** | 3D で選んだ Node に関連する Case を ★ で提示し、4D は**同一 3D シーン**の上で Trace を再生する（リング状態と辺の accent が同期） | J16 PASS（canvas=1 / events=22） |
| **4D → 5D** | 4D で選んだ Case が 5D の基線となり、5D は **A / B の 2 つの 3D シーン**で並走再生する（差分ノードは B 側で赤く強調） | J17 PASS（canvases=2） |
| **パンくず** | 各段をクリックして上位次元へ戻る（選択も復元）。下流へ進んでから戻っても、chain 上の下位段は破棄される | J19 PASS（`1D›2D` → `1D`） |

### 4.2 2D の流程演示アニメーション（認知負荷低減）

利用者がグラフ上の経路を自力で探す必要をなくすため、2D は業務フロー（WF-0001）を
**手順どおりに再生**する。現在ステップのノードは脈動リングで強調し、
直前ノード → 現在ノードの辺には**流動粒子**が進む。脇に手順説明（作用・役割・辺ラベル）を常時表示する。

- 再生 / 一時停止 / 先頭へ / 次へ、1400 ms / ステップ
- アニメーションは**表示にすぎない**。業務結果は決定論イベントエンジンの Trace が決める
- J18 PASS（flowLayerElements=4、ステップ本文あり）

---

## 5. カバレッジの**実測**結果

> 仕様は「分支カバレッジ >= 90%」を目標とするが、**Coverage の計測自体をまだ実施していない**。
> したがって本欄は「目標」と「実測済みの粒度」を混同しないよう分けて記載する。

| 指標 | 実測値 | 出典 |
| --- | --- | --- |
| 単体テスト | **47 / 47 PASS** | `node tools/run-unit.mjs`（exit 0） |
| E2E 旅程 | **24 / 24 PASS**（12 旅程 + 継承チェーン 6 旅程） | `node tests/e2e/run-journeys.mjs`（exit 0） |
| 移植性ゲート | PASS（9 禁令 + 4 必須構造 × 2 成果物） | `node tools/verify-portable.mjs` |
| 証拠連鎖ゲート | PASS（E1/E2 8/8・E4 外部事実 0・E5 全 jump 非空） | `node tools/verify-evidence.mjs` |
| **`$$` 整合性ゲート** | **PASS**（JS の `page.$` / `page.$eval` の退化検査。`String.replace` が `$$` を字面 `$` にする事故を機械で防ぐ） | `node tools/verify-dollar-integrity.mjs` |
| **型検査ゲート（strict）** | **PASS（0 errors）**。esbuild は型検査をしないため**別門禁として必須** | `node_modules/.bin/tsc --noEmit` |
| **変異テスト** | **4 / 4 変異を門禁が捕捉**（門禁の有効性を実証） | `node tools/mutation-test.mjs` |
| 図種カバレッジ | **14 / 14 図種**が専用レンダラで描画され、種別固有記号を検証 | `tests/unit/diagram.test.ts` |
| Guard/Transition のケース被覆 | **30 規則 / 15 ケース**が規則表と結線 | `tests/unit/sim.test.ts` |
| **行カバレッジ / 分岐カバレッジ** | **NOT_TESTED** | Coverage 計測未実施 → `BACKLOG.md` BL-004 |

**未実行のテストを PASS と記載してはいない。** モデル上の 12 テスト契約は `status: NOT_TESTED` のままであり、
実装対象工程的での実測が必要であることを `docs/AI_IMPLEMENTATION_HANDOFF.md` に明記している。

---

## 6. オフライン / WebGL / GPU の区別状態

| 観点 | 状態 | 証跡 |
| --- | --- | --- |
| オフライン（file://、CDN なし） | **PASS** | E2E J00〜J13 がすべて file:// で完走 |
| WebGL 2.0 | **利用可能**（本機 Chrome 156） | E2E J04 `canvas=1 degraded=0` |
| WebGL 不可時の降格 | **実装済・本機では未到達** | `DEGRADED` バナー + インタラクティブな 2D リストへ切替。CSS 透视や画像による偽 3D は**使用しない** |
| 実 GPU / ネイティブ描画品質 | **NOT_TESTED** | ヘッドレス Chrome の GPU パスは未検証。ジオメトリは実 mesh（輪郭・切面・法線・深度） |

---

## 7. 欠落ソース文書と図集 FAIL の**分離統計**

| 分類 | 件数 | 内容 |
| --- | ---: | --- |
| **GAP_SOURCE_DOCUMENT**（上流の入力欠落） | 1 件（入力一式） | 参照リポジトリ / 対象 Git / ローカル工程 / 要件がすべて空。**図集の失敗には数えない** |
| **GAP_BUSINESS_DECISION**（業務判断待ち） | 3 件 | NFR の数値目標、観測バックエンド選定、実装先の工程技术栈 → `BACKLOG.md` BL-001〜003 |
| **ATLAS_FAIL**（図集側の漏れ・誤り・挙動失敗） | **0 件**（本レビュー時点） | 単体・E2E・移植性・証拠連鎖の全ゲートが PASS |
| **NOT_APPLICABLE** | 2 件 | 実 GPU 描画品質、Coverage 計測（BL-004） |

---

## 8. 未解決の阻害

**なし（BLOCKED = 0 件）。** ただし以下は「未着手」であり「完了」ではない:

- 対象工程の実装そのもの（本図集は設計図集であり、対象製品TSA 開発ではない）
- Coverage 計測（BL-004）
- 本番デプロイ（`task_scope.deploy_target_product: false`）

---

## 9. Git 状態と遠隔変更の無声明

| 項目 | 値 |
| --- | --- |
| リポジトリ | `D:\Physis` |
| 現在のブランチ | **detached HEAD**（`72ac7a8`） |
| 本図集の状態 | `?? docs/gemarc-5d-atlas-v10.0/`（未追跡） |
| 同時に未追跡 | `?? docs/gemarc-5d-atlas-v9.0/`（前版。**削除していない**） |
| commit | **行っていない**（`git_governance.allow_local_commit: false`） |
| push / merge | **行っていない**（`allow_push: false` / `allow_merge: false`） |
| 遠隔への変更 | **なし** |
| 他人の未コミット変更の改変 | **なし**（preflight で作業ツリーを確認し、触れたのは新規ディレクトリのみ） |

---

## 9.5 検収審査（変異テスト）で判明した欠陥と是正

検収は「テストが通っている」ことではなく「**テストが有効である**」ことを問う。
そこで既知の欠陥を意図的に注入し、対応する門禁が**失敗するか**を実測した
（`tools/mutation-test.mjs`）。初回は **3 件の門禁缺口**が判明し、是正した。

| 変異 | 内容 | 初回 | 是正後 |
| --- | --- | --- | --- |
| M1 | 継承チェーン断線（`deriveFocus` が空を返す） | 捕捉 ✅ | 捕捉 ✅ |
| M2 | InsertElement が旧 Edge を除去しない（FND-4 の再発） | **漏れ ❌** | 捕捉 ✅（守護線テストを追加） |
| M3 | 流程アニメーションが進まない | **漏れ ❌** | 捕捉 ✅（J18 を「2 歩以上」に強化） |
| M4 | 3D の focus retreat が効かない | **漏れ ❌** | 捕捉 ✅（退避の実効値を DOM に露出） |

### 9.5.1 型検査門禁の追加

esbuild は**型検査をしない**ため、TS の型不整合が実行時エラーとして残っていた。
`tsc --noEmit`（strict）を門禁に追加した結果、**40 件超の型不整合**を検出した。
うち実行時障害に直結していたもの:

| 欠陥 | 影響 |
| --- | --- |
| `RingState` に `'Rejected'` が無い | 複数箇所で未定義状態を使用（型 system 上の契約破れ） |
| `EdgeSeed` に `requires` が無い | 継承の前提イベントを型として宣言できていなかった |
| `prototype.ts` が未定義の `markDirty` / `e` を参照 | **実行時 ReferenceError**（Konva 編集操作で操作不能） |
| `d5_lab.ts` の `sceneA` が宣言前に使用（TDZ） | **5D ビューが完全に mount されない** |
| `applyMode()` が `clear()` で canvas を DOM から外す | **canvas を DOM 移動すると WebGL context が解放され 3D が白紙化** |
| `flowBody.append(null)` | 画面上に字面 "null" が出る |
| `sceneA.onPick` をインスタンス化前に束縛 | null への代入で例外、5D が無反応 |
| `section()` に単一要素（配列でない）を渡す | `...children` 展開で "t is not iterable" |
| 2D シーンを mount 前に DOM へ入れない | canvas の描画バッファが 1px になる |

型検査門禁は**この種の欠陥を今後恒等に検出**する。

---

## 10. 最終判定

| ハード_fail（v10） | 判定 |
| --- | --- |
| 1. index.html 欠落 | 成立（`index.html` と `dist/index.html` がバイト同一） |
| 2. file:// で核心機能不可 | **不成立**（18/18 旅程 PASS、コンソールエラー 0） |
| 3. 1D が Prompt でない | 不成立（7 動作すべて実装・実測） |
| 4. 2D に無限画布または独立工程図が無い | 不成立（無限画布 + 14 種の独立図） |
| 5. 3D が実グラフ論でない / 独立 Edge が無い | 不成立（実 Three.js・独立 `THREE.Line`） |
| 6. 4D が 3D モデルと乖離 | 不成立（同一 MODEL を共有、リング状態は 3D オーバーレイへ反映） |
| 7. 5D に実再計算が無い | 不成立（A/B 独立実行、13/15 組で実差分、`FactGraph` 不変を実測） |
| 8. Konva 原型に実操作が無い | 不成立（実 Konva canvas + 実 DOM プレビュー + Action 実行） |
| 9. 出所 사실을誤る | 不成立（外部事実 0 件、全 `Designed`、UI に常時明示） |
| 10. テストの偽装 | 不成立（未実行 12 件は `NOT_TESTED` のまま、Coverage は未実施と明記） |
| 11. キー設計を追跡できない | 不成立（追跡行列の全 jump 非空を機械検証、証拠連鎖 8/8 解決） |

**総合判定: PASS（对抗式審査の 12 件の指摘を全て修正し、修正後に再検証したうえでの判定）**

修正前後の比較と各指摘の処置は `ADVERSARIAL_AUDIT.md` に記録する。
