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
//! # 规范（2026-12-14 定稿，2026-12-16 修订，Mavis 代拍板）
//!
//! - **单一真源 = 各 crate 自己的 `src/lib.rs` 小节**（就近原则，不抽到 `docs/` 单文件）。
//! - **形态 = 表格，且表头必须含 [`REQUIRED_COLUMNS`] 三列**（`#` / `缺口` / `状态`）；
//!   **允许附加列**（`实测证据` / `现状 / 证据` / `计划` 等）。
//!   - *2026-12-16 修订理由*：2026-12-14 的定稿要求「规范 4 栏 `| # | 缺口 | 状态 | 说明 |`」。
//!     实测 `gvpe-ffi`（多出「现状 / 证据」+「计划」）与 `gvpe-solver`（多出「实测证据」）的附加列
//!     承载了**不可丢失**的证据与计划，强行并成 4 栏会**丢信息**；而「还剩多少开放缺口」这一目标
//!     只需要「有状态列 + 状态词在词表内」。故把表头规则从「精确等于 4 栏」放宽为「含三列必需列」。
//!   - *表形态识别*（同批修订）：按「以 `|` 开头且下一行是分隔行」判定，**不再**要求表头以
//!     `| # |` 开头 —— 否则缺 `#` 列的表会被误判成「非表格形态」，把修法指向错的一侧。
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

/// 表头必须包含的三列（2026-12-16 修订：允许附加列）。比对时去掉单元格内空白。
pub const REQUIRED_COLUMNS: [&str; 3] = ["#", "缺口", "状态"];

/// 规范状态词表（2026-12-14 定稿）。
pub const CANONICAL_STATUSES: [&str; 4] = ["开放", "部分关闭", "已关闭", "明确不做"];

/// 不合规项的种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ViolationKind {
    /// 没有缺口登记小节（无法区分「没有缺口」与「没登记」）。
    NoSection,
    /// 登记不是表格（编号列表 / 项目符号列表）。
    NotATable,
    /// 表头缺 [`REQUIRED_COLUMNS`] 里的列（含「没有状态列」这一情形）。
    MissingRequiredColumn,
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
            Self::MissingRequiredColumn => "表头缺必需列",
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

/// `section[index]` 是不是表头行：以 `|` 开头，且下一行是分隔行（只含 `|` `-` `:` 空白）。
///
/// 2026-12-16 修订：原先用「表头以 `| # |` 开头」判定表形态，导致**缺 `#` 列的表被误判成列表**
/// （报「非表格形态」而不是「表头缺必需列」），修法指向错的一侧。故改为按分隔行判定。
fn is_table_header_at(section: &[&str], index: usize) -> bool {
    let text = strip_doc_prefix(section[index]);
    if !text.starts_with('|') {
        return false;
    }
    let Some(next) = section.get(index + 1) else {
        return false;
    };
    let next = strip_doc_prefix(next);
    next.starts_with('|')
        && next.contains('-')
        && next
            .chars()
            .all(|character| matches!(character, '|' | '-' | ':' | ' '))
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

    let header_index = (0..section.len()).find(|index| is_table_header_at(section, *index));

    if let Some(header_index) = header_index {
        let header_line = section[header_index];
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

/// 按 [`REQUIRED_COLUMNS`] / [`CANONICAL_STATUSES`] 审计盘点结果。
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
            Shape::Table { header, .. } => {
                let cells: Vec<&str> = header.split('|').map(str::trim).collect();
                let missing: Vec<&str> = REQUIRED_COLUMNS
                    .iter()
                    .copied()
                    .filter(|column| !cells.iter().any(|cell| cell == column))
                    .collect();
                if !missing.is_empty() {
                    out.push(Violation {
                        crate_name: row.crate_name.clone(),
                        kind: ViolationKind::MissingRequiredColumn,
                        detail: format!("缺列：{}；实际表头：{header}", missing.join(" / ")),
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
///
/// 细节里会内嵌**原始表头**（含 `|`），渲染前必须转义，否则会把本表的单元格撑破。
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
            crate::report::escape_pipes(&violation.detail)
        );
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "合计：{} 条不合规项。", violations.len());
    out.push_str("注意：审计只覆盖**加粗**状态词；规范本身不参与门禁判定（不产出 `Finding`）。\n");
    out
}

#[cfg(test)]
mod tests {
    use super::{audit, parse_section, CrateGaps, Shape, ViolationKind, REQUIRED_COLUMNS};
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
    fn extra_columns_are_allowed_and_not_reported() {
        // 2026-12-16 修订：附加列（实测证据 / 现状 / 计划）承载不可丢信息，不算不合规。
        let content = "\
//! ## 已知缺口（KNOWN_GAPS）
//!
//! | # | 缺口 | 状态 | 实测证据 |
//! |---|---|---|---|
//! | 1 | 甲 | **开放** | 证据 |
";
        assert!(audit(&[row("gvpe-w", content)]).is_empty());
    }

    #[test]
    fn missing_required_column_is_reported_with_actual_header() {
        // 缺「状态」列（v0.10 → v0.11 路线图表）必须判出，且只报一条。
        let content = "\
//! ## 已知缺口（KNOWN_GAPS）
//!
//! | # | 维度 | v0.10 现状 | v0.11 候选 |
//! |---|---|---|---|
//! | 1 | 帧间重建 | 全量重建 | 差分 |
";
        let violations = audit(&[row("gvpe-v", content)]);
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].kind, ViolationKind::MissingRequiredColumn);
        // 细节必须点明「缺哪一列」——否则读者无法据表修复。
        assert!(violations[0].detail.contains("状态"));
        assert!(violations[0].detail.contains("实际表头"));
    }

    #[test]
    fn every_required_column_is_guarded() {
        // 逐列正向对照：少任何一列都必须被判出（否则等于只守住了「状态」列）。
        for column in REQUIRED_COLUMNS {
            let header_cells: Vec<&str> = REQUIRED_COLUMNS
                .iter()
                .copied()
                .filter(|candidate| *candidate != column)
                .collect();
            let content = format!(
                "//! ## 已知缺口（KNOWN_GAPS）\n//!\n//! | {} |\n//! |{}|\n//! | 1 | 甲 | **开放** |\n",
                header_cells.join(" | "),
                "---|".repeat(header_cells.len())
            );
            let violations = audit(&[row("gvpe-missing", &content)]);
            assert_eq!(
                violations.len(),
                1,
                "少「{column}」列应恰好报一条，实际 {violations:?}"
            );
            assert_eq!(violations[0].kind, ViolationKind::MissingRequiredColumn);
            assert!(
                violations[0].detail.contains(column),
                "细节应点名缺的列「{column}」，实际 {}",
                violations[0].detail
            );
        }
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
        // 表头比对只认单元格内容（trim 后逐格相等）：单元格内空白差异不算不合规。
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
    fn audit_detail_pipes_are_escaped_in_the_rendered_table() {
        // 细节内嵌原始表头（含 `|`）；不转义就会把审计表自己的单元格撑破。
        let content = "\
//! ## 已知缺口（KNOWN_GAPS）
//!
//! | # | 维度 | v0.10 现状 |
//! |---|---|---|
//! | 1 | 帧间重建 | 全量重建 |
";
        let violations = audit(&[row("gvpe-island", content)]);
        let rendered = super::render_audit(&violations);
        let detail_line = rendered
            .lines()
            .find(|line| line.contains("gvpe-island"))
            .expect("审计表应有一行 gvpe-island");
        let escaped = detail_line.matches("\\|").count();
        let raw_pipes = violations[0].detail.matches('|').count();
        assert!(raw_pipes > 0, "前置：细节里确实应有裸竖线");
        assert_eq!(
            escaped, raw_pipes,
            "细节里的竖线必须全部转义：{detail_line}"
        );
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
