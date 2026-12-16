//! AC-04 判定逻辑的**脚本级回归**（WBS 1.3.4 的 AC-04 子项）。
//!
//! # AC-04 是什么
//!
//! `docs/00_foundation/01_requirements.md` §9：本体评审（`02_physics_ontology.md` §Review）中
//! **不能**残留任何 **High 严重度**的**未解决** `ONT-ISS-*` 缺陷。
//!
//! # 为什么需要这个文件
//!
//! 此前 AC-04 只有「人读过、结论是当前不触发」这一条口头结论，没有可执行判定。
//! 本文件把判定落成三件事：
//!
//! 1. **真实文档当前通过 AC-04**（不是靠记忆，是每次测试都重新解析 `02_physics_ontology.md`）；
//! 2. **登记表与详情块必须一一对应** —— §Review 表里登记的 `ONT-ISS-*` 与后面
//!    `**ONT-ISS-XXX**` 详情块必须同集合，否则「按编号判定」会取到错误目标；
//! 3. **判定器本身有效**（正向对照：注入一条 High + 未关闭必须被判出；Medium + 未关闭、
//!    High + 已关闭都**不得**被判出）。
//!
//! # 一条被纠正的旧结论（2026-12-16）
//!
//! 本仓记录里曾写「`ONT-ISS-001` 编号跨两份文档撞号，脚本化前须先解决」。
//! 2026-12-16 逐处复核：**全仓 `ONT-ISS-001` 指向同一个 issue**
//! （Graph Node vs Runtime State 写入守卫的落实差距），语义唯一；
//! 真正撞号的是**文档号** `GVPE-DOC-21`（`21_shape_basic_design.md` 与
//! `21_graph_compiler_detailed_design.md`），且已在报告 §4.2 改号修复
//! （`21_shape_basic_design.md` → `64_shape_basic_design.md`）。
//! 因此 AC-04 的脚本化**没有前置阻塞**。
//!
//! # 边界
//!
//! - 只**读**仓库文件，不写任何文件、不建临时目录、不跑 cargo 子进程；
//! - 不判定「严重度写错」「issue 该不该关闭」—— 那是评审的职责，本文件只做**机械判定**。

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// 仓库根（`tools/gvpe-trace` 的上两级）。
fn repo_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("tools/gvpe-trace 应位于仓库根下两层")
        .to_path_buf()
}

fn read_to_string(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("读 {} 失败：{e}", path.display()))
}

/// 从一段文本里抽出第一个 `ONT-ISS-<数字>` 编号。
fn find_id(text: &str) -> Option<String> {
    let needle = "ONT-ISS-";
    let start = text.find(needle)? + needle.len();
    let digits: String = text[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    if digits.is_empty() {
        None
    } else {
        Some(format!("{needle}{digits}"))
    }
}

/// 一条本体评审 issue 的机械判定要素。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Issue {
    /// `ONT-ISS-XXX`。
    id: String,
    /// 详情块里的「严重度」；详情块缺失或没写严重度时为 `None`。
    severity: Option<String>,
    /// §Review 表的「登记为」列是否写明**未关闭**。
    unresolved: bool,
    /// 是否在 §Review 表里被登记。
    in_table: bool,
    /// 是否有对应的 `**ONT-ISS-XXX**` 详情块。
    has_detail: bool,
}

/// 解析一份本体文档，抽出所有 `ONT-ISS-*` 的登记与详情。
///
/// - 登记表：形如 `| 11 | 检查项 | 结果 | **ONT-ISS-001**（未关闭，见下） |` 的行
///   （首列必须是数字；`未关闭` 出现在最后一列即视为未解决）。
/// - 详情块：独占一行的 `**ONT-ISS-XXX**`，向后扫描到下一个标题或下一个详情块为止，
///   取其中的 `- **严重度**：X`。
fn parse_review(text: &str) -> Vec<Issue> {
    let mut table: BTreeMap<String, bool> = BTreeMap::new();
    let mut details: BTreeMap<String, Option<String>> = BTreeMap::new();

    let lines: Vec<&str> = text.lines().collect();

    for line in &lines {
        let trimmed = line.trim();
        if !trimmed.starts_with('|') {
            continue;
        }
        let cells: Vec<&str> = trimmed.split('|').collect();
        // `| 11 | a | b | c |` 切出来是 ["", " 11 ", " a ", " b ", " c ", ""]。
        if cells.len() < 6 || cells[1].trim().parse::<u32>().is_err() {
            continue;
        }
        let registered = cells[4];
        if let Some(id) = find_id(registered) {
            table.insert(id, registered.contains("未关闭"));
        }
    }

    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('|') || !trimmed.starts_with("**ONT-ISS-") {
            continue;
        }
        let Some(id) = find_id(trimmed) else {
            continue;
        };
        let mut severity = None;
        for next in &lines[index + 1..] {
            let candidate = next.trim();
            if candidate.starts_with("**ONT-ISS-") || candidate.starts_with('#') {
                break;
            }
            if let Some(rest) = candidate.strip_prefix("- **严重度**：") {
                severity = Some(rest.trim().to_string());
            }
        }
        details.insert(id, severity);
    }

    let mut ids: BTreeSet<String> = table.keys().cloned().collect();
    ids.extend(details.keys().cloned());

    ids.into_iter()
        .map(|id| Issue {
            severity: details.get(&id).cloned().flatten(),
            unresolved: table.get(&id).copied().unwrap_or(false),
            in_table: table.contains_key(&id),
            has_detail: details.contains_key(&id),
            id,
        })
        .collect()
}

/// AC-04 违规：**High 严重度**且**未解决**。
fn ac04_violations(issues: &[Issue]) -> Vec<String> {
    issues
        .iter()
        .filter(|issue| {
            issue.unresolved
                && issue
                    .severity
                    .as_deref()
                    .is_some_and(|severity| severity.eq_ignore_ascii_case("High"))
        })
        .map(|issue| {
            format!(
                "{} 严重度 {:?} 且登记为未关闭 —— 违反 AC-04",
                issue.id,
                issue.severity.as_deref().unwrap_or("?")
            )
        })
        .collect()
}

/// 登记表与详情块的编号集合必须一致（否则「按编号判定」会取到错误目标）。
fn id_mismatch(issues: &[Issue]) -> Vec<String> {
    let mut out = Vec::new();
    for issue in issues {
        if issue.in_table && !issue.has_detail {
            out.push(format!("{} 在 §Review 表里登记，却没有详情块", issue.id));
        }
        if issue.has_detail && !issue.in_table {
            out.push(format!("{} 有详情块，却未在 §Review 表里登记", issue.id));
        }
        if issue.has_detail && issue.severity.is_none() {
            out.push(format!("{} 的详情块没有写「严重度」", issue.id));
        }
    }
    out
}

const ONTOLOGY: &str = "docs/00_foundation/02_physics_ontology.md";

// ============================================================================
// 1. 真实文档当前通过 AC-04
// ============================================================================

#[test]
fn real_ontology_review_passes_ac04() {
    let text = read_to_string(&repo_root().join(ONTOLOGY));
    let issues = parse_review(&text);

    assert!(
        !issues.is_empty(),
        "{ONTOLOGY} 里应至少有一条 ONT-ISS-* 登记（解析器失灵会让本文件恒绿）"
    );

    let violations = ac04_violations(&issues);
    assert!(
        violations.is_empty(),
        "AC-04 违规：{violations:#?}（当前登记：{issues:#?}）"
    );
}

#[test]
fn real_review_table_and_detail_blocks_agree() {
    let text = read_to_string(&repo_root().join(ONTOLOGY));
    let issues = parse_review(&text);
    let mismatch = id_mismatch(&issues);
    assert!(
        mismatch.is_empty(),
        "§Review 登记表与详情块不一致：{mismatch:#?}（当前解析：{issues:#?}）"
    );
}

// ============================================================================
// 2. 正向对照：判定器本身有效（不是恒真）
// ============================================================================

#[test]
fn detector_fires_on_injected_high_unresolved_issue() {
    let text = "\
## Review

| # | 检查项 | 结果 | 登记为 |
|---|---|---|---|
| 1 | 某类混淆 | 在 §2 区分 | **ONT-ISS-900**（未关闭，见下） |

**ONT-ISS-900**

- **严重度**：High
- **发现**：合成用例。
";
    let issues = parse_review(text);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].severity.as_deref(), Some("High"));
    assert!(issues[0].unresolved);
    let violations = ac04_violations(&issues);
    assert_eq!(violations.len(), 1, "High + 未关闭必须被判出：{issues:#?}");
    assert!(violations[0].contains("ONT-ISS-900"));
}

#[test]
fn medium_unresolved_is_not_an_ac04_violation() {
    let text = "\
| # | 检查项 | 结果 | 登记为 |
|---|---|---|---|
| 11 | 某类混淆 | 在 §6 区分 | **ONT-ISS-901**（未关闭，见下） |

**ONT-ISS-901**

- **严重度**：Medium
";
    let issues = parse_review(text);
    assert!(
        ac04_violations(&issues).is_empty(),
        "Medium + 未关闭不违反 AC-04：{issues:#?}"
    );
}

#[test]
fn high_but_closed_is_not_an_ac04_violation() {
    let text = "\
| # | 检查项 | 结果 | 登记为 |
|---|---|---|---|
| 11 | 某类混淆 | 已由守卫强制 | **ONT-ISS-902**（已关闭） |

**ONT-ISS-902**

- **严重度**：High
";
    let issues = parse_review(text);
    assert!(!issues[0].unresolved, "「已关闭」不应被读成未解决");
    assert!(
        ac04_violations(&issues).is_empty(),
        "High + 已关闭不违反 AC-04：{issues:#?}"
    );
}

#[test]
fn severity_is_case_insensitive() {
    let text = "\
| # | 检查项 | 结果 | 登记为 |
|---|---|---|---|
| 1 | x | y | **ONT-ISS-903**（未关闭） |

**ONT-ISS-903**

- **严重度**：high
";
    assert_eq!(ac04_violations(&parse_review(text)).len(), 1);
}

// ============================================================================
// 3. 编号集合不一致必须被报出
// ============================================================================

#[test]
fn detail_block_without_table_row_is_reported() {
    let text = "\
**ONT-ISS-904**

- **严重度**：Medium
";
    let issues = parse_review(text);
    assert_eq!(issues.len(), 1);
    assert!(!issues[0].in_table);
    let mismatch = id_mismatch(&issues);
    assert_eq!(mismatch.len(), 1, "{mismatch:#?}");
    assert!(mismatch[0].contains("未在 §Review 表里登记"));
}

#[test]
fn table_row_without_detail_block_is_reported() {
    let text = "\
| # | 检查项 | 结果 | 登记为 |
|---|---|---|---|
| 1 | x | y | **ONT-ISS-905**（未关闭） |
";
    let issues = parse_review(text);
    assert_eq!(issues.len(), 1);
    assert!(!issues[0].has_detail, "该用例不应解析出详情块");
    let mismatch = id_mismatch(&issues);
    assert_eq!(mismatch.len(), 1, "{mismatch:#?}");
    assert!(mismatch[0].contains("没有详情块"));
}

#[test]
fn detail_block_without_severity_is_reported() {
    let text = "\
| # | 检查项 | 结果 | 登记为 |
|---|---|---|---|
| 1 | x | y | **ONT-ISS-906**（未关闭） |

**ONT-ISS-906**

- **发现**：没写严重度。
";
    let mismatch = id_mismatch(&parse_review(text));
    assert_eq!(mismatch.len(), 1, "{mismatch:#?}");
    assert!(mismatch[0].contains("没有写「严重度」"));
}

// ============================================================================
// 4. 解析器不会把术语表 / 正文里的举例当成登记
// ============================================================================

#[test]
fn glossary_mention_is_not_treated_as_a_registration() {
    let text = "\
| 术语 | 说明 |
|---|---|
| `ONT-ISS` | Ontology Issue 编号，本体评审中登记的缺陷前缀（如 `ONT-ISS-001`）。 |

正文里提到 ONT-ISS-001 不算登记。
";
    assert!(
        parse_review(text).is_empty(),
        "术语表与正文提及不应被解析成登记：{:#?}",
        parse_review(text)
    );
}
