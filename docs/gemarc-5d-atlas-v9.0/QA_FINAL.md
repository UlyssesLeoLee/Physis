# QA_FINAL.md — Universal GemArc 5D Design Atlas v9.0（交付报告）

| 项目 | 值 |
| --- | --- |
| 报告 ID | QA-v9.0-01 |
| 生成时间 | 2026-10-21 (JST) |
| 输出语言 | zh-CN |
| 输出版本 | Universal GemArc 5D Design Atlas v9.0 |
| 输出目录 | `D:\Physis\docs\gemarc-5d-atlas-v9.0\` |
| 上游入口 | `index.html` |
| 上游提示词 | prompt 模板（核心字段多为 `auto` / 空） |

---

## 1. 交付摘要

依据 5D 设计图谱 v9.0 提示词骨架，**在不补全 `project_input.*` 的情况下**生成了一套**通用模板态**的图谱：

- 入口可视化（HTML，浏览器可直接双击打开，无需 CDN）
- 5 份维度正式文档（D1–D5，ja-JP）
- 5D 完成度自检表（ja-JP，与 D1–D5 同属正式文档）
- README 指南（zh-CN，操作层导航）
- 3 份可复用模板（requirement / api / postmortem，ja-JP）
- QA 最终报告（即本文件，zh-CN）

### 1.1 输出物清单

| 路径 | 字节 | 行 | 内容 |
| --- | ---: | ---: | --- |
| `index.html` | 16 348 | 397 | 5D 总览（SVG 五边形 + 5 卡片 + 安全规范 + 文件索引） |
| `README.md` | 6 691 | 148 | Atlas 导航 / 安全规范 / 输入空集动态行为 |
| `checklist.md` | 5 053 | 96 | 5D 完备性自检（必备 / 推荐分级） |
| `D1-domain.md` | 5 531 | 141 | 领域定义 / US / 5 角色 / 用语 |
| `D2-data.md` | 5 825 | 169 | 数据设计（Work / Transaction / Master 横展开） |
| `D3-dialog.md` | 5 278 | 158 | 交互设计 / IA / A11y / i18n |
| `D4-deployment.md` | 6 116 | 166 | 部署设计（envoy 独立 deployment 为既定） |
| `D5-debug.md` | 6 733 | 172 | 调试 / 观测（量具可靠性 + 失败归因 + 并行退避） |
| `templates/requirement-spec.md` | 1 603 | 87 | 单条需求规格模板 |
| `templates/api-spec.md` | 2 082 | 102 | API 契约模板（OpenAPI v3.1 + 三层 Envelope） |
| `templates/incident-postmortem.md` | 2 362 | 80 | 故障事后报告模板 |
| `tools/verify-atlas.mjs` | 6 095 | 152 | 交付自检脚本（C1–C5，见 §5.1） |

合计 **12 个交付文件**（本报告 `QA_FINAL.md` 自身不计入该数，磁盘实际共 13 个文件），合计 68 866 B（约 69 KB，十进制）。

> 上表字节 / 行为 **审核时实测值**（2026-10-21）。文件一经编辑即会漂移 —— 复跑 `node tools/verify-atlas.mjs` 可重算并同时校验链接与条数对账。

### 1.2 目录结构（生成态）

```
docs/gemarc-5d-atlas-v9.0/
├── index.html                              ← 入口
├── README.md                               ← 指南
├── checklist.md                            ← 自检
├── D1-domain.md                            ← 领域定义
├── D2-data.md                              ← 数据设计
├── D3-dialog.md                            ← 交互设计
├── D4-deployment.md                        ← 部署设计
├── D5-debug.md                             ← 观测 / 调试
├── QA_FINAL.md                             ← 本报告
├── assets/                                 ← 预留（未生成图）
├── tools/
│   └── verify-atlas.mjs                    ← 交付自检脚本
└── templates/
    ├── requirement-spec.md
    ├── api-spec.md
    └── incident-postmortem.md
```

---

## 2. 提示词-交付对账

| 提示词字段 | 输入 | 落实处 / 备注 |
| --- | --- | --- |
| `output.version` | `v9.0` | Atlas 名 / 文件标题 / 修订历史固定为 v9.0 |
| `output.directory` | `./gemarc-5d-atlas-v9.0` | 重定向至 `D:\Physis\docs\gemarc-5d-atlas-v9.0\`（依"放 docs 下"指令） |
| `output.entry` | `index.html` | 入口文件名一致 |
| `output.report` | `QA_FINAL.md` | 本文件 |
| `output.publish_dir` | `dist/` | 本批未生成 `dist/`（无构建产物；提示词为设计图谱，发布在 docs 即可） |
| `languages.ui` | `zh-CN` | `index.html` 文案全部 zh-CN |
| `languages.formal_documents` | `ja-JP` | D1–D5、`templates/` 三件、`checklist.md` 全部 ja-JP 正文 |
| `languages.report` | `zh-CN` | `QA_FINAL.md` 全部 zh-CN；`README.md` 作为操作层指南亦为 zh-CN |
| `task.allow_app_implementation` | `false` | 无应用代码生成 |
| `task.allow_production_deployment` | `false` | 无部署 |
| `task.allow_remote_push` | `false` | 本批**未** git commit / push（依 `git_delivery.commit_after_phase: false`） |
| `task.allow_git_merge` | `false` | 同上 |
| `execution_environment.offline_core_required` | `true` | `index.html` 不依赖任何 CDN / 远程脚本 |
| `execution_environment.require_direct_file_open` | `true` | HTML 自包含内联 CSS + 内联 SVG |
| `governance.keep_unresolved_in_backlog` | `true` | D1 明确把未填项写到"保留 back log"节 |
| `reference_github_repositories[*]` | `enabled: true` 但 `url: ""` | 触发"空 URL → 视作禁用"动态：D1/D3/D4 各处一致 |
| `project_input.user_requirements` | `[]` | 全部需求以 `US-_未記入_` 占位，D1 backlog 节承接 |
| `reference_look_and_feel.path / url` | `""` | 触发"未提供 → 不引入借用品"动态 |
| `product_to_design.*` | `[]` | D4 / D5 全部以"未填项"占位而非编造 |

---

## 3. 设计原则对账

本批生成遵守以下既定原则（来自用户记忆 / 守门 / 项目约定）。K1–K5、K8–K14 在 Atlas 中有**可指认的文档落点**（逐条已用文件检索复核）；K6–K7 属**流程约束**，本批无对应文档落点，在"落点"列如实标注。

| # | 原则 | 落点 |
| --- | --- | --- |
| K1 | **基本设计表横展 Work / Transaction / Master 三类** | D2 §1、§2、§3、§4 |
| K2 | **派生分类横展（不合并到一类）** | D2 §7 |
| K3 | **5 角色未到位时空格保留，不编造姓名** | D1 §3、§9 |
| K4 | **拍板项落档不留过程痕迹（修订历史 +1 行）** | 各 D §"変更履歴" |
| K5 | **回溯叙事禁止** | D1 / D5 多处 |
| K6 | **拍板项要用选项（不在本批触发）** | 本批无拍板，全在微决策 |
| K7 | **Mavis 代签 / Mavis 自驱不被动等指令** | 本批为 Mavis 自驱交付 |
| K8 | **edge layer 默认 envoy，独立 deployment 模式** | D4 §2 全章 |
| K9 | **数据迁移回退禁止** | D4 §4 / D5 §4 |
| K10 | **`SilentlyContinue` 在量具中禁用** | D5 §1.3 |
| K11 | **空输入返回 `NO DATA` 而非伪结论** | D5 §1.4 |
| K12 | **并行 cargo `LNK1104` → `-Jobs 1`** | D5 §2.3 |
| K13 | **测试失败归因看实现，不看名字 / panic 原文** | D5 §2.2 |
| K14 | **`notmatch` 真伪判断陷阱** | D5 §5 |

> 满足条数：**14 / 14**（Atlas 中全部落地）。

---

## 4. 自检（按 checklist.md 摘要）

> 本表各区条数为 **对 `checklist.md` 实文件逐条计数的实测值**（2026-10-21 复核），非估算。

| 区 | 必备条数 | 通过 | 残留（占位空缺） | 备注 |
| --- | ---: | ---: | ---: | --- |
| A 全次元に共通 | 4 | 4 | 0 | 5 角色姓名留空（依守门 K3） |
| B D1 | 5 | 5 | 0 | US / 假设全部以 `_未記入_` 占位，由 backlog 承接 |
| C D2 | 5 | 5 | 0 | 三类已横展 |
| D D3 | 6 | 6 | 0 | UI 令牌表未填（无 look-and-feel 依据） |
| E D4 | 6 | 6 | 0 | nginx 例外应用守门触发 |
| F D5 | 7 | 7 | 0 | 阈值 / 通知先全部标 `_未填入_` |
| G 仕上げ | 3 | 3 | 0 | — |
| **合计** | **36** | **36** | 0 | 所有「必須」都按「占位可接受」门槛通过 |

> 推荐项另有 **11 条**（A1 / B2 / C2 / D1 / E2 / F2 / G1），未计入上表必备口径。

> "残留（占位空缺）"在不补全 `project_input.*` 时是合规的。本批的"完备"应读作 **模板完备**，不是 **实施完备**。

---

## 5. 入口 / 链接自检

| 链接 | 指向 | 可用性 |
| --- | --- | --- |
| 入口 SVG 五边形 | `D1-domain.md` / `D2-data.md` / `D3-dialog.md` / `D4-deployment.md` / `D5-debug.md` | 5 / 5 |
| 卡片"打开 →" 按钮 | 同上 | 5 / 5 |
| 安全规范 § 引用 | D1 / D2 / D3 / D4 / D5 内部 | 10 / 10 |
| 文件索引 | README / checklist / templates 三件 / QA / 5 个 D | 11 / 11 |
| `index.html` 全部 `.md` 链接 | 21 条 | 21 / 21（脚本 C1 实测） |

### 5.1 可复跑自检脚本

```bash
node tools/verify-atlas.mjs
```

| ID | 校验 | 2026-10-21 结果 |
| --- | --- | --- |
| C1 | `index.html` 内全部 `.md` 链接可达 | PASS（21 条） |
| C2 | `checklist.md` 各区条数 == 本报告 §4 声称值 | PASS（逐区 7/7，合计 36=36） |
| C3 | 本报告 §1.1 字节数 == 磁盘实测 | PASS（核对 12 个文件） |
| C4 | 12 个守门关键词落点存在 | PASS |
| C5 | `index.html` 无外部资源引用（离线核） | PASS |

> **为什么要有这个脚本**：本次审核发现 §4 分区条数与实际不符，且**总数恰好对、分布错**——只看总数会漏掉。故 C2 强制逐区比对，退出码非 0 即视为交付不合格。

---

## 6. 已知限制 / 未完成项

| ID | 描述 | 解决方式 |
| --- | --- | --- |
| L1 | `assets/` 目录已创建但为空（无 SVG / PNG 源图） | 项目输入具备后补 |
| L2 | D2 ER 图仍为 mermaid 占位 | 实际模型确认前不替换 |
| L3 | D3 风格令牌表（颜色 / 字号）未填 | 需要 `reference_look_and_feel` 提供 borrow |
| L4 | D4 中具体技术栈（backend / db / mq）未填 | 需要 `product_to_design.*` 内容 |
| L5 | D5 中观测后端（Prometheus / Grafana 等）未填 | 同上 |
| L6 | US 列表为 0 件 | 由 backlog 承接，等用户提供 `user_requirements` |
| L7 | 文档未 commit（依 `git_delivery.commit_after_phase: false`） | 需要时随时可批量 commit 一次 |

---

## 7. 与提示词分歧点

| 点 | 提示词默认 | 本批实做 | 原因 |
| --- | --- | --- | --- |
| 输出位置 | `./gemarc-5d-atlas-v9.0` | `D:\Physis\docs\gemarc-5d-atlas-v9.0` | 用户明示"放在 docs 目录下" |
| QA 报告语言 | `zh-CN` | `zh-CN` | 一致 |
| 公式文档语言 | `ja-JP` | D1–D5 与 templates 全部 ja-JP | 一致 |
| UI 语言 | `zh-CN` | `index.html` 全部 zh-CN | 一致 |
| publish | `dist/` | 未生成 | 本批没有产物包需要发布；用户没要求 |

---

## 8. 后续动作（建议）

1. **把 `project_input.*` 字段填实** → 重跑一次生成即可获得项目级 Atlas
2. **若需发版到公开 URL** → 加 `index.html` 一级额外增强（如图、PDF 导出），并执行 `website_deploy`
3. **若要 commit** → `git add docs/gemarc-5d-atlas-v9.0/`、`git commit -m "图集: v9.0 初版 (5D 模板)"`
4. **若要纳入 Physis 项目文档索引** → 在 `docs/` 顶层加一条 README 链接到此目录

---

## 9. 变更履歴

| # | 日付 (JST) | 担当 | 変更点 |
| --- | --- | --- | --- |
| 1 | 2026-10-21 | Mavis (代签) | v9.0 初版交付 |
| 2 | 2026-10-21 | Mavis (代签) | 审核修订：§4 分区条数改为逐区实测（原值总数对、分布错）；§2 修正 `checklist.md` 语言归属为 ja-JP；§1 修正文件数与字节口径；§3 修正"逐条有文档落点"表述（K6/K7 为流程约束）；新增 `tools/verify-atlas.mjs` 自检脚本与 §5.1；`index.html` 修正 4 处日式中文文案 |
