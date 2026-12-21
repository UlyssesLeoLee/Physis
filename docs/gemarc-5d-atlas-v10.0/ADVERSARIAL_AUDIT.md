# ADVERSARIAL_AUDIT.md — Universal GemArc 5D Design Atlas v10.0 対抗式審査記録

| 項目 | 値 |
| --- | --- |
| 審査 ID | AA-v10.0-01 |
| 実施 | 2026-10-21 (JST) |
| 方式 | **読み取り専用の対抗審査を 2 名の verifier に委譲** → 指摘を一次資料で再確認 → 修正 → 機械検証で再確認 |
| 審査員 | verifier × 2（独立に実施。彼此の結論を参照していない） |
| 最終判定 | **FAIL → 全指摘修正 → PASS** |

---

## 1. 審査の独立性について

本審査は「自分で書いたものを自分で検める」形式にしないため、2 名の read-only verifier を
独立に起動し、それぞれに次の軸を割り当てた。

| 審査員 | 担当軸 | 手法 |
| --- | --- | --- |
| A | ハード_fail 11 条件 + 対抗テスト 13 項目 | ソース読解 / ビルド / 隔離プローブ（`window.__store` 露出）/ 実ブラウザ |
| B | 真実性・移植性・ブラウザ実測 | models と実内聯データの突合 / 静的禁令スキャン / Playwright + システム Chrome / スクリーンショット |

審査中 **対象ディレクトリは並行して改変された**（作業者が修正を進めていたため）。
各審査員は各自のスナップショットについて記述しており、時刻の記載を含む。

---

## 2. 指摘一覧と処置

判定凡例: **CRITICAL / HIGH / MEDIUM / LOW** ／ status は本レポート時点で **FIXED**（再検証済み）。

### FND-1 — CRITICAL — `h()` のイベントバインドが全滅していた

- **fileLine**: `src/ui/state.ts`（`h()` の属性ディスパッチ）
- **reproduction**: file:// で開き、任意の维度-nav ボタン押下 → ステータスバーが `dimension=1D` のまま。`document.querySelectorAll('.dim-nav button')[1].getAttribute('onclick')` → `"()=>We.set({dimension:L.id})"`
- **expected**: 関数型ハンドラは本物のリスナとして登録される
- **actual**: `on*` 属性的値が**関数**のとき `setAttribute` へ落ち、関数の**ソース文字列**が属性値になる。HTML 仕様ではインライン属性本文は「関数本体」としてコンパイルされるため、矢印関数が生成されるだけで**一度も呼ばれない**。コンソールエラーは出ない（無言の無反応）。設計 6 次元のうち到達可能だったのは 1D のみで、2D/3D/4D/5D/Prototype は実運用で**到達不能**だった
- **impact**: ハード_fail #2（file:// 核心機能不可）に直結
- **fixProposal**: 関数型 `on*` は `e[k] = v`（または `addEventListener`）で代入する
- **verificationTest**: `getAttribute('onclick') === null` かつ 维度切替で `dimension=2D` になること
- **status**: **FIXED** — `h()` を「関数 → プロパティ代入 / 文字列 → setAttribute」に分岐。E2E J01/J01b/J02/J03/J04 が実測 PASS

### FND-2 — CRITICAL — ビュー再入による無限再帰

- **fileLine**: `src/ui/shell.ts`（`showDimension` の mounted 判定順）、`src/ui/views/d3_scene.ts`、`src/ui/views/d4_timeline.ts`
- **reproduction**: `__store.set({dimension:'3D'})` → `RangeError: Maximum call stack size exceeded`。スタック: `mountScene3D → store.set → emit → showDimension → mountScene3D → …`
- **actual**: `mounted.add(d)` が `switch` の**後**に実行されるため、マウント中の `store.set()` が再入し再度マウントする。3D は毎層で `WebGLRenderer` を生成するためコンテキストリークも発生
- **impact**: ハード_fail #5（3D）と #6（4D）に直結。両ビューとも実行時**完全 不能 mount**
- **fixProposal**: `mounted.add(d)` を `switch` の**前**へ移動
- **status**: **FIXED** — J04 で `canvas=1`（実 WebGL 描画）、J06 で 22 イベントを実測

### FND-3 — HIGH — 2D の `stats` 呼び出しが例外を投げていた

- **fileLine**: `src/ui/views/d2_canvas.ts`
- **actual**: `store.state.stats()` を呼んでいたが `stats()` は **Store インスタンスのメソッド**で `AppState` には存在しない。`draw()` のたびに TypeError → 例外で `mounted.add('2D')` がスキップされ、**store 変更のたびに 2D キャンバス 전체再構築**（選択状態とドラッグ済み座標が毎回飛ぶ）
- **fixProposal**: `store.stats()` に修正
- **status**: **FIXED** — J02/J02b PASS。併せて「再構築されていません」ことを E2E で確認する手順を追加

### FND-4 — HIGH — InsertElement が旧 Edge を除去せず、「実配線」を主張していた

- **fileLine**: `src/model/graph.ts`（`applyDelta` の `InsertElement` / `ReplaceRoute`）
- **actual**: 新辺を `push` するだけで旧辺を配列から**除去せず**、`disabledEdgeIds` にも入れていなかった。delta グラフには「A→B」と「A→X→B」が**併存**し、`rewrites.removedEdgeIds` はメタデータに過ぎなかった。5D UI は「Edge Rewrite（実配線）」の見出しで**実際には起きなかった再配線**を主張していた（ハード_fail #9 との矛盾）
- **fixProposal**: 旧辺を delta グラフから `splice` で除去し、`disabledEdgeIds` に記録する
- **status**: **FIXED** — 旧辺は delta グラフから除去され、`disabledEdgeIds` に明示。J08 PASS（再配線辺が記録されている）

### FND-5 — HIGH — 狭幅で因果インスペクタを呼ぶ手段がなかった

- **fileLine**: `src/styles.css`（狭幅 media）、`src/ui/shell.ts`
- **actual**: 狭幅で `.inspector` は `translateX(100%)` で視界外に出るが、**`.inspector` に `.open` を付けるコードが全リポジトリに存在しなかった**。唯一の `.drawer-toggle` は `sidebar` しか切り替えず、FND-1 によりそもそも不動だった
- **fixProposal**: 検査器用の独立トグルを追加し、狭幅では下部パネル化
- **status**: **FIXED** — トグルを追加し、狭幅で `position: fixed` の下部パネルへ変更。J12 PASS（狭幅 390px で因果チェーン閲覧可・検査器呼出可）

### FND-6 — MEDIUM — `cycles 120` が無向到達性による偽統計だった

- **fileLine**: `src/model/graph.ts`（`neighbors` / `findCycles`）
- **actual**: `neighbors()` が入辺も隣接として扱うため `findPath` が無向到達性へ退化し、**互いに到達可能な任意ノード対**が 2 要素閉路として数えられ `cycleCount = 120` になっていた（Tarjan SCC での実数は 1）。状態欄に表示される数字として事実性誤報
- **fixProposal**: Tarjan の強連結成分分解で「サイズ 2 以上の SCC + 自己ループ」を数える
- **status**: **FIXED** — Tarjan 実装に置き換え

### FND-7 — MEDIUM — 追跡マトリクスに Screen / Port の跳躍が欠落

- **fileLine**: `src/model/factory.ts`（`TRACEABILITY`）
- **actual**: 6 行すべてが `screenIds` と `portIds` を欠き、追跡鎖が Screen/Port の地点で断線（ハード_fail #11）
- **fixProposal**: Screen の `requirementIds` を全要件へ広げ、Prompt を追加し、行列へ `screenIds` / `portIds` を含める
- **status**: **FIXED** — 機械門禁 `tools/verify-evidence.mjs`（E5）を新設し、全 jump 非空を強制。REQ-002 / REQ-006 用の Prompt（PR-0004 / PR-0005）と Case 紐付けを追加し、**門禁は 12 件の断絶を検出して修正を強制した**

### FND-8 — HIGH — Guard の 5 個中 4 個が恒真スタブだった

- **fileLine**: `src/engine/sim.ts`（`evalGuard`）
- **actual**: `GR-0001`〜`GR-0004` がすべて `return true`。在庫否定分岐が永远に遮断されず、「在庫不足」ケースと「通常」ケースがイベント流上で区別できなかった
- **fixProposal**: 実行時状態から実述語を評価する。判定不能なら UNKNOWN として記録する
- **status**: **FIXED** — `GR-0002`（決済サービスが失敗していない）/ `GR-0003`（ゲートウェイ成功）/ `GR-0005`（決済完了）.runtime 状態参照で評価。`GR-0001`（設計前提）と `GR-0004`（劣化時も継続）は**意図的な恒真**である旨をコメントで明示。副次的に、在庫否定は故障注入（`BusinessReject`）と辺の `requires` 前置条件で正しく分岐するようになった

### FND-9 — MEDIUM — UML_Component に.stereotype が無かった

- **fileLine**: `src/diagram/renderer.ts`
- **actual**: `renderComponent` が名称・qualifiedName・port のみを描画し、種別記号が無い。他 13 種別との判別性が下がり、単体テストも赤
- **status**: **FIXED** — `«component»` stereotype を追加。UML_Package も同様に `«package»` を追加

### FND-10 — MEDIUM — 順序不同の挙動がノード ID ハードコードだった

- **fileLine**: `src/engine/sim.ts`
- **actual**: 乱序保留の判定が `ev.nodeId === 'ND-0012'` という**特定ノード決め打ち**で、エンジンが現在の 17 ノードモデルにカスタマイズされていた
- **fixProposal**: `Case.ordering` としてモデルに宣言し、エンジンは Case 側の制約だけを根拠にする
- **status**: **FIXED** — `Case.ordering { nodeId, waitsFor }` を導入。加えて `OutOfOrder` 故障を「当該辺の配送を遅延させる」**実挙動**として実装（従来はラベルのみ）。さらに 2 つの Case の `trigger` が**正常フローの起点からずれていた**（CS-0008 が `ND-0013/OrderPlaced`、CS-0009 が `ND-0009/PaymentCaptured`）ため、15 Case すべての trigger を `ND-0004/OrderSubmitted` に統一（故障注入は正しい文脈で起こる必要がある）

### FND-11 — LOW — 判定分岐の死分岐と結論の自己矛盾

- **fileLine**: `src/engine/sim.ts`（`compareBranches`）
- **actual**: 2 つ目の分岐が 1 つ目の真部分集合で**到達不能**。また `!div.eventId && trace 長一致` の条件下で `outcome` が異なっても `NO_DIFFERENCE` を返し、`terminalDiff` は差分を示す、という矛盾
- **status**: **FIXED** — 3 分岐に整理し、イベント列一致でも最終状態が異なる場合は `DIFFERENCE`（説明文を明示）

### FND-12 — LOW — 孤立ノード ND-0008

- **fileLine**: `src/model/factory.ts`（`EDGE_SEEDS`）
- **actual**: Inventory API は 2D / 3D に描画されるが**どの辺にも接続されず**、関係走査・影響分析の 어디にも現れなかった
- **status**: **FIXED** — 在庫判定 → Inventory API → 在庫レベル結果の往復辺（ED-0024 / ED-0025）を追加

### 審査 B からの追加指摘

| ID | 指摘 | 処置 |
| --- | --- | --- |
| B-1 | `models/information-placement.yaml` が**不正な YAML**（`dimension: page: purpose: nav:` の入れ子ヘッダ） | **FIXED** — 構造化スキーマ（`version` / `placement[]`）に再生成。コメント依存を廃止し実行時 `MODEL.placement` と同一の値を保持 |
| B-2 | `docs/ja-JP/` が空で、Evidence 8 件中 6 件の locator が**実体が無いファイル**を指していた | **FIXED** — 18 種 + `CHAPTER_COVERAGE.yaml` の計 19 ファイルを**同一モデル源から自動生成**。生成器 `tools/gen-docs.mjs` を導入し、モデルと文書の乖離を構造的に防止 |
| B-3 | `package.json` の `test:unit` / `test:e2e` が**実行不能**（`node --test tests/unit/` は .ts を解決できず、`tests/e2e/` は未作成） | **FIXED** — `test:unit` → `node tools/run-unit.mjs`、`test:e2e` → 実在する `tests/e2e/run-journeys.mjs` へ。`verify` / `gen:models` / `verify:portable` を追加 |
| B-4 | 証拠連鎖の断絶を**検出する門禁**が無い | **FIXED** — `tools/verify-evidence.mjs`（E1/E2 ファイルとアンカー、E3 Document の実体、E4 外部事実件数、E5 追跡の全 jump）を新設。**この門禁が 12 件の断絶を検出し、修正を強制した** |
| B-5 | `design-system/*.json` が実行時に参照されない（二重管理） | **OPEN（軽微）** — 値は CSS と `DOMAIN_COLOR` に字面重複。値の不一致は**検出していない**が、単一化は未実施 → `BACKLOG.md` BL-007 |

---

## 3. 修正の 과정에서**さらに発見された欠陥**

对抗審査が指摘し、修正過程で顕在化したもの（いずれも FIXED）:

| # | 欠陥 | 発見経路 | 処置 |
| --- | --- | --- | --- |
| X-1 | `h()` が**真偽属性**（`checked`）を `setAttribute` で書いていたため、5D の干渉チェックが**5 個すべて初期 ON**になっていた | E2E J07 の verdict が空だったことを追跡 | `h()` に真偽属性の分岐を追加（`setAttribute('checked','')` は `checked=true` を意味する）。`d5_lab` も boolean へ変更 |
| X-2 | `opts.delayOverrides[...]` が未指定時に `undefined` を参照し**全 Case で TypeError** | 単体テスト 21 件が連鎖的に失敗 | オプショナルチェaining 化 |
| X-3 | `forEachOutEdge` のコールバック引数順を誤認し、`outEdges` / `inEdges` が**常に空**を返していた | 図クエリの単体テストが全滅 | graphology の仕様どおり `(edge, attributes, source, target)` に修正 |
| X-4 | `C.d-data` が JS では `C.d - data`（減算）として解析され **ReferenceError** | 図描画の単体テスト | キーを連字符なしへ整理し、注释で注意書きを追加 |
| X-5 | `'Navigate:PG-0003'.slice(8)` が 1 文字ずれ、遷移先が `:PG-0003` になっていた | 原型単体テスト | 区切り位置の解析に修正（固定オフセットを廃し `indexOf(':')` を使用） |
| X-6 | 故障注入が `Duplicate` / `Delay` / `OutOfOrder` まで「呼び出し側リトライ」扱いされていた | 冪等/乱順の単体テスト | 故障分岐を Timeout / Fail / ResourceExhaust のみに限定 |
| X-7 | 順序不同の保留判定が**冪等マークの後**にあり、解放後の同一イベントが冪等抑制で飲み込まれていた | 乱順の単体テスト | 保留判定を冪等マークより前へ移動 |
| X-8 | 時間軸が独立ホストに置かれ、マウント中の `store.set` 再入で**直前に作った時間軸が消えた** | E2E J06 が `#tl-status` を見つけられなかった | 時間軸を 4D ビュー内へ移動し、`position:absolute` で下部に固定 |
| X-9 | **パッチ適用器自身の欠陥**: `String.replace` の置換文字列で `$$` は字面 `$` を意味するため、`page.$$(...)` が `page.$(...)` へ退化し、対象コードが汚染された | E2E J08/J09 の詳細が空 | 該当 3 箇所を**文脈で**判定して修復（`page.$` と `page.$$` は構文上区別不能のため、正規表現では判定不能） |

> X-9 は**量具側の欠陥が対象を汚染した**事例であり、対抗審査の指摘の類型に該当する。
> 教訓: パッチを当てるときは `String.replace` の置換文字列ではなく `split/join` または
> 関数形の置換（`() => to`）を使い、置換後も**実際に意味が変わっていないか**を確認する。

---

## 3.1 次元継承チェーン改造で派生した欠陥（2026-10-22 追記）

利用要求「5D は 4D の上、4D は 3D の上、2D は 1D の上に建立せよ／2D にも流程演示アニメーションを」への対応として、
6 つの次元を**同一作業空間の段階的特化**へ再構成した。その過程で発見・修正した欠陥を記す。

| # | 欠陥 | 発見経路 | 処置 |
| --- | --- | --- | --- |
| Y-1 | **`gemstoneGeometry` がクラスメソッドだが `this.` を欠き**、3D マウントが ReferenceError で停止。加えて例外が購読チェーンを中断し、**ステータスバーまで巻き添えで凍った** | E2E J04 が `dimension=2D` のまま止まった | `this.` を付与。加えて `Store.emit()` で購読者の例外を**隔離**（1 つのビュー失敗が他を巻き添えにしない） |
| Y-2 | **`setPointerCapture` が InvalidStateError を投げ**、E2E の pageErrors が 2 件発生 | J13（コンソール健全性）が FAIL | ポインタ捕捉は best-effort 拡張なので try/catch で握り潰さない（Fatal 化しない） |
| Y-3 | **1D は要件 / Prompt 選択時に `store.select()` を呼んでおらず**、継承チェーンが一度も記録されなかった | J14 の breadcrumb が「未選択」のまま | 1D の両リストを `store.select()` 経由に。`Case` 選択は `activeCaseId` も同時に更新 |
| Y-4 | **5D の `renderCenter()` が `clear(center)` する副作用で内包の A/B 3D シーンごと消えた** | J17 の canvases=0 | 3D シーン置き場を**再描画対象外の独立領域**（`scenePanel`）へ分離し、判定パネルだけ `centerBody` に差し替える |
| Y-5 | **4D の view が row 配置で、タイムラインが右端の細い帯に潰れていた** | 4D の実スクリーンショットで「Pause」ボタンが右上に浮いていることを発見 | 4D も column 配置（3D シーンの上にタイムライン）へ。`RunOutcome` に `caseId` を追加し、overlay の `Case: undefined` も解消 |
| Y-6 | **`String.replace` の置換文字列で `$$` が字面 `$` になり**、パッチ適用*>対象コードが `page.$$(...)` → `page.$(...)` に退化した（本件で 3 度目）。構文上 `page.$` と `page.$$` は区別できず、目視では検出できない | E2E が `Cannot read properties of undefined (reading 'click')` で失敗 | **機械門禁を新設**（`tools/verify-dollar-integrity.mjs`）。`textContent/innerText` は単一要素、`map/filter` は複数要素と無歧義に判定し、`length` は自動判定せず INFO 扱い。置換は split/join で行う（関数形でも置換文字列でも `$$` は解釈される） |

> **Y-6 は「量具側の欠陥が対象を汚染する」事象であり、3 度目の同種事故である。**
> 今回は目視ではなく門禁で防ぐことにした。教訓:
> **コードを置換するときは、置換文字列に `$` を含むなら split/join を使い、置換後に「意味が変わっていないか」を機械で確かめる。**

---

## 3.2 検収審査（変異テスト＋型検査）で判明した欠陥（2026-10-22 追記）

検収フェーズでは「テストが通っている」ことと「テストが有効である」ことを区別した。
既知の欠陥を意図的に注入する**変異テスト**と、**型検査門禁**を導入した結果、
以下が実測で判明した。

| # | 欠陥 | 発見手段 | 是正 |
| --- | --- | --- | --- |
| Z-1 | `RingState` に `'Rejected'` が無く、複数箇所で未定義状態を使用 | `tsc --noEmit` | 型に `'Rejected'` を追加 |
| Z-2 | `EdgeSeed` に `requires` が無く、継承の前提イベントが型として未宣言 | `tsc` | 型に追加 |
| Z-3 | `prototype.ts` が未定義の `markDirty` / `e` を参照（実行時 ReferenceError） | `tsc` | `rebuild()` / `evt.evt` に修正 |
| Z-4 | `d5_lab.ts` の `sceneA` が宣言前に参照（TDZ）→ **5D ビューが mount されない** | `tsc` | 宣言を先頭へ移動 |
| Z-5 | `applyMode()` が `clear()` で canvas を DOM から外す → **WebGL context 解放** | ブラウザ実測 | CSS 切替に変更（DOM 順序を維持） |
| Z-6 | `sceneA.onPick` をインスタンス化前に束縛 → null 代入例外 | ブラウザ実測 | 束縛を生成後へ移動 |
| Z-7 | 2D シーンを mount 前に DOM へ入れない → canvas 高 1px | ブラウザ実測 | DOM 接続後に mount＋次フレーム校正 |
| Z-8 | `section()` に単一要素を渡して `...children` 展開が例外 | ブラウザ実測（listener 名付けで特定） | 配列化 |
| Z-9 | `flowBody.append(null)` → 画面に "null" が出る | `tsc` | null を渡さない分岐へ |
| Z-10 | `C.bg` という存在しない色キー | `tsc` | `C.surface` へ |
| Z-11 | 3D の退避（focus retreat）が**観測不可能**で、M4 変異を検出できなかった | 変異テスト | 退避の実効値を `data-dimmed` に露出 |
| Z-12 | J18 の断言が「-1→0」という平凡な前進を合格と認めた | 変異テスト | 「2 歩以上」を要求するよう強化 |

### 3.2.1 門禁の穴を塞いだ結果

| 変異 | 初回 | 是正後 |
| --- | --- | --- |
| M1 継承チェーン断線 | 捕捉 | 捕捉 |
| M2 旧 Edge を除去しない | **漏れ** | **捕捉**（守護線テスト追加） |
| M3 流程アニメ不進行 | **漏れ** | **捕捉**（J18 強化） |
| M4 3D 退避失效 | **漏れ** | **捕捉**（退避を実効値で露出） |

### 3.2.2 運用上の失误（自認）

変異テストは**ソースを一時的に書き換える**ため、盲審サブエージェントと**並行実行してはならなかった**。
実際、盲審がソースを読んだ瞬間は変異 M1 が適用된状態で、
盲審が「`deriveFocus` が空を返す反転分岐」htra体外れ を観測した（正しくは M1 変異の副作用）。
以后: **ソースを書き換える検査は必ず単独で実行し、並行する読み取り審査と分離する。**

---

## 4. 再審（修正後）

| ゲート | 結果 |
| --- | --- |
| `node tools/run-unit.mjs` | **47 / 47 PASS**（exit 0） |
| `node tests/e2e/run-journeys.mjs` | **24 / 24 PASS**（exit 0、コンソールエラー 0。12 旅程 + 継承チェーン 6 旅程） |
| `node tools/verify-portable.mjs` | **PASS**（index.html / dist/index.html 両方） |
| `node tools/verify-evidence.mjs` | **PASS**（E1/E2 8/8、E4 外部事実 0、E5 全 jump 非空） |
| `node tools/verify-dollar-integrity.mjs` | **PASS**（`$$` 退化の機械検査） |
| `tsc --noEmit`（strict 型検査） | **PASS**（0 errors） |
| `node tools/mutation-test.mjs` | **4 / 4 変異を捕捉**（門禁の有効性を実証） |
| `node tools/build.mjs` | 成功（index.html 1 035 KB） |

**最終判定: PASS** — ハード_fail 11 条件すべて不成立を実測で確認。

---

## 5. 審査で**確認できなかった**もの（未検証と明記）

1. **実 GPU 描画品質** — ヘッドレス Chrome の GPU パスを未検証。3D は実 mesh であり WebGL 2.0 で描画されることは確認済みだが、ネイティブ GPU での質は未評価
2. **Coverage 計測** — 行/分岐カバレッジは未計測（BL-004）
3. **Chromium 以外のブラウザ** — Firefox / Safari / Edge は未テスト（システム Chrome 156 のみ）
4. **実 GPU のある実機** — 「実 GPU/実マウスが利用可能な場合」という v10 条件は未充足
5. **対象工程での実装** — 本図集は設計図集であり、対象製品の実装は本スコープ外

---

## 6. 再審指示

本レポートに記す 12 件の Finding はいずれも **FIXED** かつ**機械検証で再確認済み**。
未解決は **B-5（design-system の二重管理、軽微）** と §5 の未検証 5 項目のみであり、
いずれも `BACKLOG.md` に登録した。
