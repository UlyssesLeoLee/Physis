//! `KNOWN_GAPS` 缺口登记盘点（**只读**，不参与门禁判定）。
//!
//! # 为什么单独一个模块
//!
//! 各 crate 的「已知缺口」登记长期是**四种格式并存**（表格 4 栏带状态 / 表格列名异构 /
//! 表格无状态列 / 编号或项目符号列表），状态词也不统一。结果是**没有任何工具能回答
//! 「还剩多少开放缺口」**。
//!
//! 本模块只做一件事：把「每个 crate 的登记长什么样」**如实盘出来**，让这个结论可以被
//! 一条命令复现，而不是只存在于某次会话的终端输出里。
//!
//! # 规范（2026-12-14 定稿，Mavis 代拍板）
//!
//! - **单一真源 = 各 crate 自己的 `src/lib.rs` 小节**（就近原则，不抽到 `docs/` 单文件）。
//! - **形态 = 规范 4 栏表格** [`CANONICAL_HEADER`]：`| # | 缺口 | 状态 | 说明 |`。
//! - **状态词表 = [`CANONICAL_STATUSES`]** 四个词。只有这四个词回答「这条缺口现在算什么」；
//!   `已修` / `占位` / `能力已落地` / `接线被上游阻塞` 这类写法**不是状态**，必须移出状态列、写进「说明」。
//! - 没有登记小节的 crate **不补空表**：本工具无法区分「没有缺口」与「没登记」，
//!   替它写「（无）」等于凭空断言。缺登记一律报为不合规，由该 crate 的负责人补。
//!
//! # 刻意不做的事
//!
//! - **不产出 `Finding`** —— 因此不进入 `check` 的 error / warning 计数，也不改变
//!   `TRACEABILITY.md` / `docs/README.md` 两份生成物。`rules.rs` 要求每条门禁规则可实证失败并配
//!   变异金丝雀；本审计尚未补金丝雀，所以先做成报表。
//! - **不替任何 crate 改写登记内容** —— 归一化是逐 crate 的内容工作，不是工具的职责。

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

/// 规范表头（4 栏）。比对时会去掉单元格内空白。
pub const CANONICAL_HEADER: &str = "| # | 缺口 | 状态 | 说明 |";

/// 规范状态词表（2026-12-14 定稿）。
pub const CANONICAL_STATUSES: [&str; 4] = ["开放", "部分关闭", "已关闭", "明确不做"];

/// 不合规项的种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ViolationKind {
    /// 没有缺口登记小节（无法区分「没有缺口」与「没登记」）。
    NoSection,
    /// 登记不是表格（编号列表 / 项目符号列表）。
    NotATable,
    /// 表头不是规范 4 栏。
    HeaderNotCanonical,
    /// 表格没有「状态」列。
    NoStatusColumn,
    /// 状态列里出现词表之外的词。
    NonCanonicalStatus,
}

impl ViolationKind {
    /// 报表里用的中文标签。
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::NoSection => "无登记小节",
            Self::NotATable => "非表格形态",
            Self::HeaderNotCanonical => "表头非规范 4 栏",
            Self::NoStatusColumn => "无状态列",
            Self::NonCanonicalStatus => "状态词不在词表内",
        }
    }
}

/// 一条不合规项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// crate 目录名。
    pub crate_name: String,
    /// 不合规种类。
    pub kind: ViolationKind,
    /// 细节（实际表头 / 实际词与次数 / 条数）。
    pub detail: String,
}

/// 一个 crate 的缺口登记形态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shape {
    /// 没有缺口登记小节（**无法区分「没有缺口」与「没登记」**）。
    Absent,
    /// 表格登记。`header` 是表头原文，`has_status` 表示表头里是否有「状态」列。
    Table {
        /// 表头原文（已剥掉 `//!` 前缀）。
        header: String,
        /// 表头是否含「状态」列。
        has_status: bool,
    },
    /// 非表格登记：编号列表与项目符号的条数。
    List {
        /// `1. ` 形式的条数。
        numbered: usize,
        /// `- ` 形式的条数。
        bullets: usize,
    },
}

/// 单个 crate 的盘点结果。
#[derive(Debug, Clone)]
pub struct CrateGaps {
    /// crate 目录名（例如 `gvpe-collision`）。
    pub crate_name: String,
    /// 该 crate 的 `src/lib.rs`（相对仓库根）。
    pub path: PathBuf,
    /// 缺口登记小节的标题原文；没有则为 `None`。
    pub heading: Option<String>,
    /// 标题所在行号（1 起）；没有则为 `None`。
    pub heading_line: Option<usize>,
    /// 登记形态。
    pub shape: Shape,
    /// 条目数（表格按数据行计，列表按编号 + 项目符号计）。
    pub items: usize,
    /// 状态列里出现的加粗状态词及其次数；无状态列时为空。
    pub status_words: BTreeMap<String, usize>,
}

/// 解析结果（不含路径，便于对纯字符串做单元测试）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSection {
    /// 缺口登记小节的标题原文。
    pub heading: Option<String>,
    /// 标题所在行号（1 起）。
    pub heading_line: Option<usize>,
    /// 登记形态。
    pub shape: Shape,
    /// 条目数。
    pub items: usize,
    /// 状态列里的加粗状态词及其次数。
    pub status_words: BTreeMap<String, usize>,
}

fn is_section_heading(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("//!") else {
        return false;
    };
    let rest = rest.trim_start();
    let Some(rest) = rest.strip_prefix("##") else {
        return false;
    };
    if rest.starts_with('#') {
        return false;
    }
    rest.contains("KNOWN_GAPS") || rest.contains("已知缺口")
}

fn is_any_heading(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("//!") else {
        return false;
    };
    let rest = rest.trim_start();
    rest.starts_with("## ") || rest.starts_with("##\t")
}

fn strip_doc_prefix(line: &str) -> &str {
    line.strip_prefix("//!").unwrap_or(line).trim()
}

fn cells(line: &str) -> Vec<&str> {
    line.split('|').collect()
}

fn bold_words(cell: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = cell;
    while let Some(start) = rest.find("**") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("**") else {
            break;
        };
        let word = after[..end].trim();
        if !word.is_empty() {
            out.push(word.to_string());
        }
        rest = &after[end + 2..];
    }
    out
}

/// 解析一份 `src/lib.rs` 的内容，盘点其中的缺口登记小节。
///
/// 小节从 `//! ## …KNOWN_GAPS…` / `//! ## …已知缺口…` 标题开始，到下一个 `//! ## `
/// 标题为止；文件里没有该标题时返回 [`Shape::Absent`]。
#[must_use]
pub fn parse_section(content: &str) -> ParsedSection {
    let lines: Vec<&str> = content.lines().collect();
    let Some(start) = lines.iter().position(|line| is_section_heading(line)) else {
        return ParsedSection {
            heading: None,
            heading_line: None,
            shape: Shape::Absent,
            items: 0,
            status_words: BTreeMap::new(),
        };
    };

    let end = lines
        .iter()
        .enumerate()
        .skip(start + 1)
        .find(|(_, line)| is_any_heading(line))
        .map_or(lines.len(), |(index, _)| index);
    let section = &lines[start..end];

    let header_line = section
        .iter()
        .find(|line| strip_doc_prefix(line).starts_with("| # |"))
        .copied();

    if let Some(header_line) = header_line {
        let header_cells = cells(header_line);
        let status_index = header_cells
            .iter()
            .position(|cell| cell.contains("状态"))
            .filter(|index| *index > 0);
        let mut status_words: BTreeMap<String, usize> = BTreeMap::new();
        let mut items = 0usize;
        for line in section {
            let text = strip_doc_prefix(line);
            if !text.starts_with('|') {
                continue;
            }
            let row_cells = cells(line);
            let Some(first) = row_cells.get(1) else {
                continue;
            };
            if first.trim().parse::<u32>().is_err() {
                continue;
            }
            items += 1;
            if let Some(index) = status_index {
                if let Some(cell) = row_cells.get(index) {
                    for word in bold_words(cell) {
                        *status_words.entry(word).or_insert(0) += 1;
                    }
                }
            }
        }
        return ParsedSection {
            heading: Some(strip_doc_prefix(lines[start]).to_string()),
            heading_line: Some(start + 1),
            shape: Shape::Table {
                header: strip_doc_prefix(header_line).to_string(),
                has_status: status_index.is_some(),
            },
            items,
            status_words,
        };
    }

    let numbered = section
        .iter()
        .filter(|line| {
            let text = strip_doc_prefix(line);
            let digits = text.chars().take_while(char::is_ascii_digit).count();
            digits > 0 && text[digits..].starts_with(". ")
        })
        .count();
    let bullets = section
        .iter()
        .filter(|line| strip_doc_prefix(line).starts_with("- "))
        .count();

    ParsedSection {
        heading: Some(strip_doc_prefix(lines[start]).to_string()),
        heading_line: Some(start + 1),
        shape: Shape::List { numbered, bullets },
        items: numbered + bullets,
        status_words: BTreeMap::new(),
    }
}

/// 盘点 `code_roots` 下每个 crate 的缺口登记。
///
/// 只读 `<code_root>/<crate>/src/lib.rs`；文件不存在时该 crate 记为
/// [`Shape::Absent`]。结果按 crate 名排序，便于逐字节复现。
///
/// # Errors
///
/// 读取目录或文件失败时返回 `io::Error`。
pub fn inventory(repo_root: &Path, code_roots: &[&str]) -> std::io::Result<Vec<CrateGaps>> {
    let mut out = Vec::new();
    for root in code_roots {
        let root_dir = repo_root.join(root);
        if !root_dir.is_dir() {
            continue;
        }
        let mut entries: Vec<PathBuf> = fs::read_dir(&root_dir)?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        entries.sort();
        for crate_dir in entries {
            let lib = crate_dir.join("src").join("lib.rs");
            let crate_name = crate_dir
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().to_string());
            let relative = lib
                .strip_prefix(repo_root)
                .map_or_else(|_| lib.clone(), Path::to_path_buf);
            let parsed = if lib.is_file() {
                parse_section(&fs::read_to_string(&lib)?)
            } else {
                parse_section("")
            };
            out.push(CrateGaps {
                crate_name,
                path: relative,
                heading: parsed.heading,
                heading_line: parsed.heading_line,
                shape: parsed.shape,
                items: parsed.items,
                status_words: parsed.status_words,
            });
        }
    }
    out.sort_by(|a, b| a.crate_name.cmp(&b.crate_name));
    Ok(out)
}

/// 把盘点结果渲染成 Markdown 表格（**只读报表**，不写任何文件）。
#[must_use]
pub fn render_markdown(rows: &[CrateGaps]) -> String {
    let mut out = String::new();
    out.push_str("| crate | 形态 | 条目 | 状态词 |\n");
    out.push_str("|---|---|---|---|\n");
    let mut with_section = 0usize;
    let mut total_items = 0usize;
    for row in rows {
        let shape = match &row.shape {
            Shape::Absent => "无登记".to_string(),
            Shape::Table { has_status, .. } => {
                if *has_status {
                    "表格（带状态列）".to_string()
                } else {
                    "表格（**无状态列**）".to_string()
                }
            }
            Shape::List { numbered, bullets } => {
                format!("列表（编号 {numbered} / 符号 {bullets}）")
            }
        };
        let words = if row.status_words.is_empty() {
            "—".to_string()
        } else {
            row.status_words
                .iter()
                .map(|(word, count)| format!("{word}×{count}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        if row.shape != Shape::Absent {
            with_section += 1;
        }
        total_items += row.items;
        let _ = writeln!(
            out,
            "| `{}` | {} | {} | {} |",
            row.crate_name, shape, row.items, words
        );
    }
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "合计：{} 个 crate，其中 {} 个有缺口登记、{} 个没有；登记条目合计 {} 条。",
        rows.len(),
        with_section,
        rows.len() - with_section,
        total_items
    );
    out.push_str("注意：本表**只描述现状**；是否合规范见下方审计表。\n");
    out
}

/// 去掉表头单元格内的空白，便于与 [`CANONICAL_HEADER`] 比对。
fn normalize_header(header: &str) -> String {
    let mut out = String::new();
    for cell in header.split('|') {
        out.push('|');
        out.push_str(cell.trim());
    }
    out
}

/// 按 [`CANONICAL_HEADER`] / [`CANONICAL_STATUSES`] 审计盘点结果。
///
/// 只读：返回不合规项清单，不修改任何文件，也不产出 `Finding`。
/// 采集范围限于**加粗**状态词（见 [`parse_section`]），未加粗的写法不在审计范围内。
#[must_use]
pub fn audit(rows: &[CrateGaps]) -> Vec<Violation> {
    let mut out = Vec::new();
    for row in rows {
        match &row.shape {
            Shape::Absent => out.push(Violation {
                crate_name: row.crate_name.clone(),
                kind: ViolationKind::NoSection,
                detail: "无法区分「没有缺口」与「没登记」；不替它补空表".to_string(),
            }),
            Shape::List { numbered, bullets } => out.push(Violation {
                crate_name: row.crate_name.clone(),
                kind: ViolationKind::NotATable,
                detail: format!("编号 {numbered} 条 / 项目符号 {bullets} 条，须改成规范表格"),
            }),
            Shape::Table { header, has_status } => {
                if normalize_header(header) != normalize_header(CANONICAL_HEADER) {
                    out.push(Violation {
                        crate_name: row.crate_name.clone(),
                        kind: ViolationKind::HeaderNotCanonical,
                        detail: format!("实际表头：{header}"),
                    });
                }
                if !has_status {
                    out.push(Violation {
                        crate_name: row.crate_name.clone(),
                        kind: ViolationKind::NoStatusColumn,
                        detail: "表格没有「状态」列".to_string(),
                    });
                }
                for (word, count) in &row.status_words {
                    if !CANONICAL_STATUSES.contains(&word.as_str()) {
                        out.push(Violation {
                            crate_name: row.crate_name.clone(),
                            kind: ViolationKind::NonCanonicalStatus,
                            detail: format!("{word}×{count}（须移出状态列、写进「说明」）"),
                        });
                    }
                }
            }
        }
    }
    out
}

/// 把不合规项渲染成 Markdown 表格（**只读报表**，不写任何文件）。
#[must_use]
pub fn render_audit(violations: &[Violation]) -> String {
    let mut out = String::new();
    out.push_str("| crate | 不合规项 | 细节 |\n");
    out.push_str("|---|---|---|\n");
    for violation in violations {
        let _ = writeln!(
            out,
            "| `{}` | {} | {} |",
            violation.crate_name,
            violation.kind.label(),
            violation.detail
        );
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "合计：{} 条不合规项。", violations.len());
    out.push_str("注意：审计只覆盖**加粗**状态词；规范本身不参与门禁判定（不产出 `Finding`）。\n");
    out
}

#[cfg(test)]
mod tests {
    use super::{audit, parse_section, CrateGaps, Shape, ViolationKind, CANONICAL_HEADER};
    use std::path::PathBuf;

    fn row(crate_name: &str, content: &str) -> CrateGaps {
        let parsed = parse_section(content);
        CrateGaps {
            crate_name: crate_name.to_string(),
            path: PathBuf::from(format!("crates/{crate_name}/src/lib.rs")),
            heading: parsed.heading,
            heading_line: parsed.heading_line,
            shape: parsed.shape,
            items: parsed.items,
            status_words: parsed.status_words,
        }
    }

    fn kinds(crate_name: &str, content: &str) -> Vec<ViolationKind> {
        audit(&[row(crate_name, content)])
            .into_iter()
            .map(|violation| violation.kind)
            .collect()
    }

    #[test]
    fn canonical_table_has_no_violations() {
        let content = "\
//! ## 已知缺口（KNOWN_GAPS）
//!
//! | # | 缺口 | 状态 | 说明 |
//! |---|---|---|---|
//! | 1 | 甲 | **开放** | 说明甲 |
//! | 2 | 乙 | **部分关闭** | 说明乙 |
//! | 3 | 丙 | **已关闭** | 说明丙 |
//! | 4 | 丁 | **明确不做** | 说明丁 |
";
        assert!(audit(&[row("gvpe-x", content)]).is_empty());
    }

    #[test]
    fn absent_section_is_reported_without_inventing_an_empty_table() {
        let violations = audit(&[row("gvpe-y", "//! # crate\n//!\n//! ## 用法\n")]);
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].kind, ViolationKind::NoSection);
        assert!(violations[0].detail.contains("无法区分"));
    }

    #[test]
    fn list_shape_is_reported_as_not_a_table() {
        let content = "\
//! ## 已知缺口（KNOWN_GAPS）
//!
//! 1. 第一条
//! - 项目符号一条
";
        assert_eq!(kinds("gvpe-z", content), vec![ViolationKind::NotATable]);
    }

    #[test]
    fn heterogenous_header_is_reported_with_actual_header() {
        let content = "\
//! ## 已知缺口（KNOWN_GAPS）
//!
//! | # | 缺口 | 状态 | 实测证据 |
//! |---|---|---|---|
//! | 1 | 甲 | **开放** | 证据 |
";
        let violations = audit(&[row("gvpe-w", content)]);
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].kind, ViolationKind::HeaderNotCanonical);
        assert!(violations[0].detail.contains("实测证据"));
    }

    #[test]
    fn missing_status_column_is_reported() {
        let content = "\
//! ## 已知缺口（KNOWN_GAPS）
//!
//! | # | 维度 | v0.10 现状 | v0.11 候选 |
//! |---|---|---|---|
//! | 1 | 帧间重建 | 全量重建 | 差分 |
";
        let violations = audit(&[row("gvpe-v", content)]);
        assert_eq!(
            violations
                .iter()
                .map(|violation| violation.kind)
                .collect::<Vec<_>>(),
            vec![
                ViolationKind::HeaderNotCanonical,
                ViolationKind::NoStatusColumn
            ]
        );
    }

    #[test]
    fn non_status_words_in_status_column_are_reported_with_counts() {
        let content = "\
//! ## 已知缺口（KNOWN_GAPS）
//!
//! | # | 缺口 | 状态 | 说明 |
//! |---|---|---|---|
//! | 1 | 甲 | **已修** | 说明甲 |
//! | 2 | 乙 | **占位** | 说明乙 |
//! | 3 | 丙 | **开放** | 说明丙 |
";
        let violations = audit(&[row("gvpe-u", content)]);
        assert_eq!(violations.len(), 2);
        assert!(violations
            .iter()
            .all(|violation| violation.kind == ViolationKind::NonCanonicalStatus));
        let details = violations
            .iter()
            .map(|violation| violation.detail.clone())
            .collect::<Vec<_>>();
        assert!(details.iter().any(|detail| detail.starts_with("已修×1")));
        assert!(details.iter().any(|detail| detail.starts_with("占位×1")));
    }

    #[test]
    fn header_comparison_ignores_cell_whitespace() {
        // 表头比对只认单元格内容：单元格内空白差异不算不合规。
        assert_eq!(
            super::normalize_header("|#|缺口|状态|说明|"),
            super::normalize_header(CANONICAL_HEADER)
        );
        let content = "\
//! ## 已知缺口（KNOWN_GAPS）
//!
//! | # |  缺口  | 状态 | 说明 |
//! |---|---|---|---|
//! | 1 | 甲 | **开放** | 说明甲 |
";
        assert!(audit(&[row("gvpe-t", content)]).is_empty());
    }

    #[test]
    fn absent_when_no_section() {
        let parsed = parse_section("//! # crate\n//!\n//! ## 用法\n");
        assert_eq!(parsed.shape, Shape::Absent);
        assert_eq!(parsed.items, 0);
        assert!(parsed.heading.is_none());
    }

    #[test]
    fn table_with_status_column_counts_rows_and_words() {
        let content = "\
//! ## 已知缺口（KNOWN_GAPS）
//!
//! | # | 缺口 | 状态 | 说明 |
//! |---|---|---|---|
//! | 1 | 甲 | **开放** | 说明甲 |
//! | 2 | 乙 | **已关闭** | 说明乙 |
//! | 3 | 丙 | **开放** | 说明丙 |
//!
//! ## 其它小节
//! | # | 不该被数 | 状态 | |
//! | 9 | x | **开放** | |
";
        let parsed = parse_section(content);
        assert_eq!(parsed.items, 3);
        assert_eq!(parsed.heading_line, Some(1));
        match &parsed.shape {
            Shape::Table { has_status, header } => {
                assert!(*has_status);
                assert!(header.contains("状态"));
            }
            other => panic!("期望表格，实际 {other:?}"),
        }
        assert_eq!(parsed.status_words.get("开放"), Some(&2));
        assert_eq!(parsed.status_words.get("已关闭"), Some(&1));
    }

    #[test]
    fn table_without_status_column_yields_no_words() {
        let content = "\
//! ## 已知缺口（`KNOWN_GAPS`）— v0.10 → v0.11 待补
//!
//! | # | 维度 | v0.10 现状 | v0.11 候选 |
//! |---|---|---|---|
//! | 1 | 帧间重建 | 全量重建 | 差分 |
";
        let parsed = parse_section(content);
        assert_eq!(parsed.items, 1);
        match &parsed.shape {
            Shape::Table { has_status, .. } => assert!(!*has_status),
            other => panic!("期望表格，实际 {other:?}"),
        }
        assert!(parsed.status_words.is_empty());
    }

    #[test]
    fn list_shape_counts_numbered_and_bullets() {
        let content = "\
//! ## 已知缺口（KNOWN_GAPS）— DDD Review 必查
//!
//! 1. 第一条
//! 2. 第二条
//! - 项目符号一条
//! - 项目符号两条
";
        let parsed = parse_section(content);
        assert_eq!(parsed.items, 4);
        assert_eq!(
            parsed.shape,
            Shape::List {
                numbered: 2,
                bullets: 2
            }
        );
    }

    #[test]
    fn section_stops_at_next_heading() {
        let content = "\
//! ## 已知缺口
//!
//! 1. 只有一条
//!
//! ## 之后的章节
//! 1. 不该被数
";
        let parsed = parse_section(content);
        assert_eq!(parsed.items, 1);
    }
}
