//! 门禁规则判定。
//!
//! 每条规则都必须是**可实证失败**的 —— `tests/gate_mutation.rs` 会对本仓
//! 真实内容注入一个已知缺陷，断言对应规则确实报错。判定不出问题的规则
//! 不允许留在本文件里。
//!
//! 规则清单见 [`crate::model::Rule`]。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::doc_index::DocIndex;
use crate::model::{slash_path, Finding, Location, Reference, Rule};
use crate::scan::ScanResult;

/// 规则判定的输入。
#[derive(Debug)]
pub struct RuleInput<'a> {
    /// 设计文档索引。
    pub index: &'a DocIndex,
    /// 扫描到的全部引用。
    pub scan: &'a ScanResult,
    /// 仓库根（用于解析相对链接）。
    pub repo_root: &'a Path,
}

/// 执行全部规则，返回发现列表（按规则码、位置排序）。
#[must_use]
pub fn evaluate(input: &RuleInput<'_>) -> Vec<Finding> {
    let mut findings = Vec::new();
    findings.extend(rule_dangling_doc_id(input));
    findings.extend(rule_duplicate_doc_id(input));
    findings.extend(rule_broken_anchor_link(input));
    findings.extend(rule_missing_section(input));
    findings.extend(rule_archive_id_leak(input));
    findings.extend(rule_orphan_doc(input));
    findings.extend(rule_id_case_inconsistency(input));
    findings.extend(rule_archive_id_collision(input));
    findings.extend(rule_broken_doc_path(input));
    findings.extend(rule_broken_markdown_link(input));
    findings.sort_by(|a, b| {
        a.rule
            .code()
            .cmp(b.rule.code())
            .then_with(|| a.message.cmp(&b.message))
            .then_with(|| {
                let left = a
                    .locations
                    .first()
                    .map_or_else(String::new, |l| l.file.to_string_lossy().to_string());
                let right = b
                    .locations
                    .first()
                    .map_or_else(String::new, |l| l.file.to_string_lossy().to_string());
                left.cmp(&right)
            })
    });
    findings
}

/// T1：代码引用的文档编号在现行世代不存在。
fn rule_dangling_doc_id(input: &RuleInput<'_>) -> Vec<Finding> {
    let mut by_id: BTreeMap<u32, Vec<&Reference>> = BTreeMap::new();
    for reference in input.scan.all() {
        if input.index.current(reference.doc_id).is_empty()
            && input.index.archive(reference.doc_id).is_empty()
        {
            by_id.entry(reference.doc_id).or_default().push(reference);
        }
    }
    by_id
        .into_iter()
        .map(|(id, refs)| Finding {
            rule: Rule::DanglingDocId,
            severity: Rule::DanglingDocId.severity(),
            message: format!(
                "GVPE-DOC-{id:02} 在现行设计文档中不存在（{} 处引用）",
                refs.len()
            ),
            locations: refs.iter().map(|r| location_of(r)).collect(),
        })
        .collect()
}

/// T5：编号只在归档世代存在 —— 现行代码指向了已归档文档。
fn rule_archive_id_leak(input: &RuleInput<'_>) -> Vec<Finding> {
    let mut by_id: BTreeMap<u32, Vec<&Reference>> = BTreeMap::new();
    for reference in input.scan.all() {
        if input.index.current(reference.doc_id).is_empty()
            && !input.index.archive(reference.doc_id).is_empty()
        {
            by_id.entry(reference.doc_id).or_default().push(reference);
        }
    }
    by_id
        .into_iter()
        .map(|(id, refs)| {
            let archived: Vec<String> = input
                .index
                .archive(id)
                .iter()
                .map(|d| slash_path(&d.path))
                .collect();
            Finding {
                rule: Rule::ArchiveIdLeak,
                severity: Rule::ArchiveIdLeak.severity(),
                message: format!(
                    "GVPE-DOC-{id:02} 只存在于归档世代（{}），现行代码却引用了它",
                    archived.join(", ")
                ),
                locations: refs.iter().map(|r| location_of(r)).collect(),
            }
        })
        .collect()
}

/// T2：现行世代同一编号对应多个文档文件。
fn rule_duplicate_doc_id(input: &RuleInput<'_>) -> Vec<Finding> {
    input
        .index
        .current_ids()
        .filter(|id| input.index.current(*id).len() > 1)
        .map(|id| {
            let paths: Vec<String> = input
                .index
                .current(id)
                .iter()
                .map(|d| slash_path(&d.path))
                .collect();
            Finding {
                rule: Rule::DuplicateDocId,
                severity: Rule::DuplicateDocId.severity(),
                message: format!(
                    "GVPE-DOC-{id:02} 对应 {} 个现行文档（{}），引用无法唯一定位",
                    paths.len(),
                    paths.join(", ")
                ),
                locations: input
                    .index
                    .current(id)
                    .iter()
                    .map(|d| Location {
                        file: d.path.clone(),
                        line: 0,
                    })
                    .collect(),
            }
        })
        .collect()
}

/// T3：链接目标不存在，或目标文档编号与引用编号不符。
fn rule_broken_anchor_link(input: &RuleInput<'_>) -> Vec<Finding> {
    let mut findings = Vec::new();
    for reference in input.scan.all() {
        let Some(link) = reference.link.as_deref() else {
            continue;
        };
        let resolved = resolve_link(&reference.file, link);
        let on_disk = input.repo_root.join(&resolved).is_file();
        if !on_disk {
            findings.push(Finding {
                rule: Rule::BrokenAnchorLink,
                severity: Rule::BrokenAnchorLink.severity(),
                message: format!(
                    "链接目标文件不存在：{} → {}（解析为 {}）",
                    slash_path(&reference.file),
                    link,
                    slash_path(&resolved)
                ),
                locations: vec![location_of(reference)],
            });
            continue;
        }
        let Some(entry) = input.index.by_path(&resolved) else {
            findings.push(Finding {
                rule: Rule::BrokenAnchorLink,
                severity: Rule::BrokenAnchorLink.severity(),
                message: format!(
                    "链接目标不是编号设计文档：{} → {}（解析为 {}）",
                    slash_path(&reference.file),
                    link,
                    slash_path(&resolved)
                ),
                locations: vec![location_of(reference)],
            });
            continue;
        };
        if entry.id != reference.doc_id {
            findings.push(Finding {
                rule: Rule::BrokenAnchorLink,
                severity: Rule::BrokenAnchorLink.severity(),
                message: format!(
                    "链接编号不符：{} 写作 {}，但指向的是 {}（编号 {}）",
                    slash_path(&reference.file),
                    reference.raw_id,
                    slash_path(&entry.path),
                    entry.id
                ),
                locations: vec![location_of(reference)],
            });
        }
    }
    findings
}

/// T4：引用的章节锚点在目标文档中没有对应标题。
fn rule_missing_section(input: &RuleInput<'_>) -> Vec<Finding> {
    let mut findings = Vec::new();
    for reference in input.scan.all() {
        if reference.sections.is_empty() {
            continue;
        }
        let Some(entry) = resolve_target(input, reference) else {
            continue;
        };
        let missing: Vec<&String> = reference
            .sections
            .iter()
            .filter(|s| !section_exists(&entry.sections, s))
            .collect();
        if missing.is_empty() {
            continue;
        }
        let missing_list: Vec<String> = missing.iter().map(|s| format!("§{s}")).collect();
        findings.push(Finding {
            rule: Rule::MissingSection,
            severity: Rule::MissingSection.severity(),
            message: format!(
                "{} 引用 {} 的 {} 在该文档中没有对应标题（文档现有章节：{}）",
                slash_path(&reference.file),
                slash_path(&entry.path),
                missing_list.join("、"),
                summarize_sections(&entry.sections)
            ),
            locations: vec![location_of(reference)],
        });
    }
    findings
}

/// T6：设计类文档从未被任何实现代码引用。
fn rule_orphan_doc(input: &RuleInput<'_>) -> Vec<Finding> {
    let mut referenced: BTreeSet<u32> = BTreeSet::new();
    for reference in &input.scan.code {
        referenced.insert(reference.doc_id);
    }
    input
        .index
        .current_entries()
        .into_iter()
        .filter(|entry| is_design_corpus(&entry.path))
        .filter(|entry| !referenced.contains(&entry.id))
        .map(|entry| Finding {
            rule: Rule::OrphanDoc,
            severity: Rule::OrphanDoc.severity(),
            message: format!(
                "设计文档 {}（GVPE-DOC-{:02}）从未被任何实现代码引用",
                slash_path(&entry.path),
                entry.id
            ),
            locations: vec![Location {
                file: entry.path.clone(),
                line: 0,
            }],
        })
        .collect()
}

/// T7：同一编号出现多种拼写。
///
/// 只比较**同一种书写形式**内部：`GVPE-DOC-03` 与 `gvpe-doc-03` 是拼写
/// 不一致；`GVPE-DOC-03` 与 `D-03` 是**两种形式**（全称 / 简称），
/// 不算拼写问题。
fn rule_id_case_inconsistency(input: &RuleInput<'_>) -> Vec<Finding> {
    let mut spellings: BTreeMap<u32, BTreeMap<String, Vec<&Reference>>> = BTreeMap::new();
    for reference in input.scan.all() {
        // 简称形式不参与本规则。
        if !reference
            .raw_id
            .to_ascii_lowercase()
            .starts_with("gvpe-doc-")
        {
            continue;
        }
        spellings
            .entry(reference.doc_id)
            .or_default()
            .entry(normalize_spelling(&reference.raw_id))
            .or_default()
            .push(reference);
    }
    let mut findings = Vec::new();
    for (id, variants) in spellings {
        if variants.len() < 2 {
            continue;
        }
        let mut locations = Vec::new();
        let mut forms = Vec::new();
        for (variant, refs) in &variants {
            forms.push(format!("{variant}（{} 处）", refs.len()));
            locations.extend(refs.iter().map(|r| location_of(r)));
        }
        findings.push(Finding {
            rule: Rule::IdCaseInconsistency,
            severity: Rule::IdCaseInconsistency.severity(),
            message: format!("GVPE-DOC-{id:02} 存在多种拼写：{}", forms.join("、")),
            locations,
        });
    }
    findings
}

/// T8：同一编号在现行世代与归档世代同时存在。
fn rule_archive_id_collision(input: &RuleInput<'_>) -> Vec<Finding> {
    let mut findings = Vec::new();
    for id in input.index.current_ids() {
        let archived = input.index.archive(id);
        if archived.is_empty() {
            continue;
        }
        let current_paths: Vec<String> = input
            .index
            .current(id)
            .iter()
            .map(|d| slash_path(&d.path))
            .collect();
        let archive_paths: Vec<String> = archived.iter().map(|d| slash_path(&d.path)).collect();
        findings.push(Finding {
            rule: Rule::ArchiveIdCollision,
            severity: Rule::ArchiveIdCollision.severity(),
            message: format!(
                "GVPE-DOC-{id:02} 跨世代撞号：现行 {} ↔ 归档 {}",
                current_paths.join(", "),
                archive_paths.join(", ")
            ),
            locations: input
                .index
                .current(id)
                .iter()
                .chain(archived.iter())
                .map(|d| Location {
                    file: d.path.clone(),
                    line: 0,
                })
                .collect(),
        });
    }
    findings
}

/// T9：反引号里写的文档路径在仓库中不存在。
fn rule_broken_doc_path(input: &RuleInput<'_>) -> Vec<Finding> {
    let mut findings = Vec::new();
    for path_ref in &input.scan.doc_paths {
        if is_placeholder_path(&path_ref.path) {
            continue;
        }
        if input.repo_root.join(&path_ref.path).is_file() {
            continue;
        }
        findings.push(Finding {
            rule: Rule::BrokenDocPath,
            severity: Rule::BrokenDocPath.severity(),
            message: format!(
                "文档路径不存在：{} → `{}`",
                slash_path(&path_ref.file),
                path_ref.path
            ),
            locations: vec![Location {
                file: path_ref.file.clone(),
                line: path_ref.line,
            }],
        });
    }
    findings
}

/// 判定路径是否为**占位符**（模板里写的待建路径，不是真实引用）。
///
/// 判据：路径里含尖括号（`<评审类型>`）或 `XXX` 占位段。
/// 这类路径指向的是「将来要建的目录/文件」，不是「写错了的路径」。
#[must_use]
pub fn is_placeholder_path(path: &str) -> bool {
    path.contains('<') || path.contains('>') || path.contains("XXX")
}

/// T10：Markdown 相对链接的目标不存在。
///
/// # 为什么要单独一条
///
/// T3 只认**带文档编号**的链接，T9 只认**反引号**里的路径。
/// 形如「文字是文件名、目标写在圆括号里」的链接
/// （例：文字 `00_vision.md`，目标 `docs/00_foundation/00_vision.md`）
/// （文字是文件名、目标在圆括号里）**两道规则都看不见** —— 它既没有编号，
/// 也不在反引号里。
///
/// 而这恰恰是读者最容易撞上的断链形态：点过去就是 404。
///
/// 实测事故（2026-12-03 对抗审查）：本工具**自己生成的** `docs/README.md`
/// 里 66 条链接全部是死链（把仓库根相对路径写进了位于 `docs/` 的文件），
/// 而门禁当时报「0 error」。
fn rule_broken_markdown_link(input: &RuleInput<'_>) -> Vec<Finding> {
    let mut findings = Vec::new();
    for link in &input.scan.markdown_links {
        if is_placeholder_path(&link.target) {
            continue;
        }
        if input.repo_root.join(&link.resolved).is_file() {
            continue;
        }
        findings.push(Finding {
            rule: Rule::BrokenMarkdownLink,
            severity: Rule::BrokenMarkdownLink.severity(),
            message: format!(
                "Markdown 链接目标不存在：{} → `{}`（解析为 {}）",
                slash_path(&link.file),
                link.target,
                slash_path(&link.resolved)
            ),
            locations: vec![Location {
                file: link.file.clone(),
                line: link.line,
            }],
        });
    }
    findings
}

/// 解析一次引用的目标文档。
///
/// 优先级：显式链接目标 → 编号查找。返回 `None` 表示无法解析
/// （此时已由 T1/T3/T5 报错，不重复报 T4）。
fn resolve_target<'a>(
    input: &RuleInput<'a>,
    reference: &Reference,
) -> Option<&'a crate::model::DocEntry> {
    if let Some(link) = reference.link.as_deref() {
        let resolved = resolve_link(&reference.file, link);
        return input.index.by_path(&resolved);
    }
    let candidates = input.index.current(reference.doc_id);
    if candidates.len() == 1 {
        return Some(&candidates[0]);
    }
    None
}

/// 章节号是否存在于文档的章节集合中。
///
/// 命中方式：
/// 1. 完全相等；
/// 2. 文档有该章节的**子节**（`19` 命中 `19.1`）—— 本仓的「`§N` 指
///    第 N 号文档的正文」写法（`GVPE-DOC-19` §19）依赖这条。
///
/// **不**接受「引用的章节比文档现有的更深」（`6.2` 命中 `6`）——
/// 那是把不存在的章节当成存在。
#[must_use]
pub fn section_exists(doc_sections: &[String], wanted: &str) -> bool {
    doc_sections
        .iter()
        .any(|s| s == wanted || s.starts_with(&format!("{wanted}.")))
}

/// 判定路径是否属于「设计语料」（参与 T6 孤立文档检查）。
///
/// `docs/05_future`（未来设计）与 `docs/06_process`（流程模板）不在此列：
/// 未来设计尚未实现、流程模板天然不被代码引用，纳入检查会产生噪声。
#[must_use]
pub fn is_design_corpus(path: &Path) -> bool {
    const CORPUS: [&str; 5] = [
        "docs/00_foundation/",
        "docs/01_architecture/",
        "docs/02_modules/",
        "docs/03_cross_cutting/",
        "docs/04_detailed_design/",
    ];
    let text = path.to_string_lossy().replace('\\', "/");
    CORPUS.iter().any(|prefix| text.starts_with(prefix))
}

/// 把引用的相对链接解析成**相对仓库根**的路径。
///
/// 纯词法处理 `.` / `..`，不触碰文件系统（文件是否存在由
/// [`RuleInput::repo_root`] 判定）。返回相对路径而不是绝对路径，
/// 是为了与 [`DocIndex`] 里以仓库根为基准的路径能直接比较。
#[must_use]
pub fn resolve_link(source_file: &Path, link: &str) -> PathBuf {
    if link.starts_with('/') {
        return PathBuf::from(link.trim_start_matches('/'));
    }
    let base = source_file.parent().unwrap_or_else(|| Path::new(""));
    let mut stack: Vec<String> = base
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .collect();
    for part in link.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            other => stack.push(other.to_string()),
        }
    }
    let mut out = PathBuf::new();
    for comp in stack {
        out.push(comp);
    }
    out
}

/// 归一化 ID 拼写：只去掉数字部分的**前导零**，**保留大小写**。
///
/// 保留大小写是必要的 —— 规则 T7 要检出的正是 `GVPE-DOC-03` 与
/// `gvpe-doc-03` 的大小写不一致；一旦在这里折叠大小写，规则就永远
/// 检不出它。
///
/// 于是 `GVPE-DOC-03` 与 `GVPE-DOC-3` 视为同一种拼写，
/// 而 `gvpe-doc-03` 是另一种。
#[must_use]
pub fn normalize_spelling(raw: &str) -> String {
    let Some((prefix, digits)) = raw.rsplit_once('-') else {
        return raw.to_string();
    };
    let trimmed = digits.trim_start_matches('0');
    let number = if trimmed.is_empty() { "0" } else { trimmed };
    format!("{prefix}-{number}")
}

/// 把引用转成位置。
fn location_of(reference: &Reference) -> Location {
    Location {
        file: reference.file.clone(),
        line: reference.line,
    }
}

/// 章节集合的可读摘要（过长时截断）。
fn summarize_sections(sections: &[String]) -> String {
    const LIMIT: usize = 24;
    if sections.len() <= LIMIT {
        return sections.join(", ");
    }
    format!(
        "共 {} 个章节（{} …）",
        sections.len(),
        sections[..LIMIT].join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_match_handles_both_directions() {
        let doc = vec!["6".to_string(), "6.1".to_string(), "6.1.A".to_string()];
        assert!(section_exists(&doc, "6"));
        assert!(section_exists(&doc, "6.1"));
        assert!(section_exists(&doc, "6.1.A"));
        assert!(!section_exists(&doc, "7"));
        assert!(!section_exists(&doc, "6.2"), "6.2 不存在，不能被 6 顶替");
    }

    #[test]
    fn section_match_accepts_parent_of_subsections() {
        // 本仓写法：`GVPE-DOC-19` §19 指第 19 号文档的正文（19.1 / 19.2 …）。
        let doc = vec!["19.1".to_string(), "19.2".to_string()];
        assert!(section_exists(&doc, "19"));
        assert!(!section_exists(&doc, "20"));
    }

    #[test]
    fn spelling_normalization_ignores_leading_zeros_only() {
        assert_eq!(normalize_spelling("GVPE-DOC-03"), "GVPE-DOC-3");
        assert_eq!(normalize_spelling("GVPE-DOC-3"), "GVPE-DOC-3");
        assert_eq!(normalize_spelling("gvpe-doc-03"), "gvpe-doc-3");
        assert_ne!(
            normalize_spelling("GVPE-DOC-03"),
            normalize_spelling("gvpe-doc-03"),
            "大小写差异必须保留，否则 T7 永远检不出"
        );
    }

    #[test]
    fn resolve_link_handles_parent_segments() {
        let source = Path::new("crates/gvpe-solver/src/lib.rs");
        let resolved = resolve_link(source, "../../../docs/02_modules/07_solver_design.md");
        assert_eq!(
            resolved,
            PathBuf::from("docs/02_modules/07_solver_design.md")
        );
    }

    #[test]
    fn resolve_link_is_relative_to_repo_root_not_cwd() {
        // 引用文件本身已是仓库根相对路径，解析结果必须保持同一基准，
        // 否则与文档索引里的路径比较时会全部落空（假阳性）。
        let source = Path::new("crates/gvpe-constraint/src/config.rs");
        let resolved = resolve_link(source, "../../../docs/02_modules/07_solver_design.md");
        assert_eq!(
            resolved,
            PathBuf::from("docs/02_modules/07_solver_design.md")
        );
        assert!(!resolved.is_absolute());
    }

    #[test]
    fn design_corpus_excludes_process_and_future() {
        assert!(is_design_corpus(Path::new(
            "docs/02_modules/07_solver_design.md"
        )));
        assert!(!is_design_corpus(Path::new(
            "docs/06_process/51_wbs_template.md"
        )));
        assert!(!is_design_corpus(Path::new(
            "docs/05_future/13_3dgs_future_design.md"
        )));
    }
}
