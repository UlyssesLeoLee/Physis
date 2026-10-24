//! 自动修复失效的文档路径引用。
//!
//! # 为什么做成工具而不是一次性脚本
//!
//! 文档重组进分类子目录（`docs/00_foundation/` … `docs/06_process/`）之后，
//! 交叉引用里的路径从未跟着更新 —— 全仓有 60 余处指向已不存在的路径。
//! 一次性脚本改完就消失，改了什么、为什么改无法复现；做成工具则：
//!
//! - 默认**只预览**（dry-run），`--apply` 才落盘；
//! - 修复依据是**可验证的唯一性判据**（见 [`plan_repairs`]），不是猜测；
//! - 修完立刻能被同一条门禁规则复验。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::model::Location;
use crate::rules::is_placeholder_path;
use crate::Analysis;

/// 一条路径修复计划。
#[derive(Debug, Clone)]
pub struct PathRepair {
    /// 失效的路径（仓库根相对）。
    pub broken: String,
    /// 修复后的路径；`None` 表示无法唯一定位，必须人工处理。
    pub correct: Option<String>,
    /// 出现位置。
    pub occurrences: Vec<Location>,
}

impl PathRepair {
    /// 该修复是否可自动应用。
    #[must_use]
    pub const fn is_repairable(&self) -> bool {
        self.correct.is_some()
    }
}

/// 规划全部路径修复。
///
/// 修复依据：**文件名唯一性**。若失效路径的末段文件名在 `docs/` 下
/// **恰好**对应一个真实文件，则该文件就是正确目标；0 个或多个候选都
/// 不自动修（避免把引用改到一个「看起来像」的文件上）。
#[must_use]
pub fn plan_repairs(analysis: &Analysis) -> Vec<PathRepair> {    let mut by_basename: BTreeMap<String, Vec<String>> = BTreeMap::new();
    collect_markdown(
        &analysis.repo_root.join("docs"),
        &analysis.repo_root,
        &mut by_basename,
    );

    let mut grouped: BTreeMap<String, Vec<Location>> = BTreeMap::new();
    for path_ref in &analysis.scan.doc_paths {
        if is_placeholder_path(&path_ref.path) {
            continue;
        }
        if analysis.repo_root.join(&path_ref.path).is_file() {
            continue;
        }
        grouped
            .entry(path_ref.path.clone())
            .or_default()
            .push(Location {
                file: path_ref.file.clone(),
                line: path_ref.line,
            });
    }

    grouped
        .into_iter()
        .map(|(broken, occurrences)| {
            let basename = broken
                .rsplit('/')
                .next()
                .unwrap_or(&broken)
                .to_string();
            let correct = match by_basename.get(&basename) {
                Some(candidates) if candidates.len() == 1 => Some(candidates[0].clone()),
                _ => None,
            };
            PathRepair {
                broken,
                correct,
                occurrences,
            }
        })
        .collect()
}

/// 应用修复计划，返回实际改动的文件数。
///
/// # 错误
///
/// 文件不可写时返回 `Err`。
pub fn apply_repairs(analysis: &Analysis, repairs: &[PathRepair]) -> std::io::Result<usize> {
    let mut touched = 0usize;
    for repair in repairs {
        let Some(correct) = repair.correct.as_deref() else {
            continue;
        };
        let mut files: Vec<PathBuf> = Vec::new();
        for occurrence in &repair.occurrences {
            if !files.contains(&occurrence.file) {
                files.push(occurrence.file.clone());
            }
        }
        for file in files {
            let full = analysis.repo_root.join(&file);
            let Ok(content) = fs::read_to_string(&full) else {
                continue;
            };
            if !content.contains(&repair.broken) {
                continue;
            }
            // Rust 的 `str::replace` 是**字面**替换（不像 JS 的 `String.replace`
            // 那样解释 `$`），因此路径里的 `$` 不会被特殊处理。
            let updated = content.replace(&repair.broken, correct);
            fs::write(&full, updated)?;
            touched += 1;
        }
    }
    Ok(touched)
}

/// 收集 `docs/` 下所有 markdown 文件的「文件名 → 相对路径列表」映射。
fn collect_markdown(dir: &Path, repo_root: &Path, out: &mut BTreeMap<String, Vec<String>>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            let name = entry.file_name().to_string_lossy().to_string();
            // 工具自身产物与外部图集不参与路径解析。
            if name == "07_traceability" || name.starts_with("gemarc-5d-atlas") {
                continue;
            }
            // **归档世代不是有效目标**：现行引用指向归档件本身就是缺陷
            // （规则 T5 / T8），把它当「正确路径」会把缺陷固化下来。
            // 典型误判：`docs/README.md` 会被映射到 `docs/archive/README.md`。
            if name == "archive" {
                continue;
            }
            collect_markdown(&path, repo_root, out);
        } else if file_type.is_file() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.to_ascii_lowercase().ends_with(".md") {
                continue;
            }
            let Ok(rel) = path.strip_prefix(repo_root) else {
                continue;
            };
            let rel_text = rel.to_string_lossy().replace('\\', "/");
            out.entry(name).or_default().push(rel_text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_detection() {
        assert!(is_placeholder_path("docs/reviews/<评审类型>/DR-XXX.md"));
        assert!(is_placeholder_path("docs/retros/RETRO-XXX.md"));
        assert!(!is_placeholder_path("docs/00_foundation/00_vision.md"));
    }
}
