//! GVPE 5D 追踪闭环工具。
//!
//! # 为什么有这个 crate
//!
//! 本仓的设计文档用 `GVPE-DOC-xx` 编号，代码在文档注释里引用它们。
//! 但「引用」这件事**从来没有被机器检查过** —— 编号撞号、链接指错文件、
//! `§6.1` 指向一个不存在的章节，都只能在人工评审时偶然被发现。
//!
//! 本工具把这件事变成门禁：扫描设计文档与实现代码，建立「编号 ↔ 文档 ↔
//! 链接 ↔ 章节锚点」的索引，跑 8 条规则，把**可机检**的追踪债务报出来。
//!
//! # 与 5D 方法论的关系
//!
//! 5D 设计体系要求追踪矩阵是**双向、真实 ID、可机检**的。本工具提供其中
//! 最硬的一环：ID 层的连通性。矩阵的其余各层（需求 → 验收）由
//! [`crate::model::Rule`] 之外的报表承担。
//!
//! # 用法
//!
//! ```text
//! cargo run -p gvpe-trace -- check        # 门禁：有 error 级发现则退出码 1
//! cargo run -p gvpe-trace -- report       # 生成 docs/07_traceability/TRACEABILITY.md
//! cargo run -p gvpe-trace -- matrix       # 输出 JSON 追踪矩阵
//! cargo run -p gvpe-trace -- known-gaps   # 盘点各 crate 的缺口登记形态（只读报表）
//! ```

pub mod doc_index;
pub mod fix;
pub mod known_gaps;
pub mod model;
pub mod report;
pub mod req_coverage;
pub mod rules;
pub mod scan;

use std::path::{Path, PathBuf};

use doc_index::DocIndex;
use model::Finding;
use scan::ScanResult;

/// 一次完整分析的产物。
#[derive(Debug)]
pub struct Analysis {
    /// 仓库根。
    pub repo_root: PathBuf,
    /// 设计文档索引。
    pub index: DocIndex,
    /// 扫描到的引用。
    pub scan: ScanResult,
    /// 审计发现。
    pub findings: Vec<Finding>,
}

impl Analysis {
    /// error 级发现的个数。
    #[must_use]
    pub fn error_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == model::Severity::Error)
            .count()
    }

    /// warning 级发现的个数。
    #[must_use]
    pub fn warning_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == model::Severity::Warning)
            .count()
    }

    /// 按规则统计发现数（只列出有发现的规则）。
    #[must_use]
    pub fn counts_by_rule(&self) -> Vec<(model::Rule, usize)> {
        model::Rule::all()
            .into_iter()
            .map(|rule| {
                let count = self.findings.iter().filter(|f| f.rule == rule).count();
                (rule, count)
            })
            .filter(|(_, count)| *count > 0)
            .collect()
    }
}

/// 工具的默认配置。
#[derive(Debug, Clone)]
pub struct Config {
    /// 仓库根目录。
    pub repo_root: PathBuf,
    /// 实现代码根目录（相对仓库根）。
    pub code_roots: Vec<String>,
    /// 设计文档根目录（相对仓库根）。
    pub doc_root: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            repo_root: PathBuf::from("."),
            code_roots: vec!["crates".to_string()],
            doc_root: "docs".to_string(),
        }
    }
}

impl Config {
    /// 以某个仓库根构造配置。
    #[must_use]
    pub fn at(repo_root: impl Into<PathBuf>) -> Self {
        Self {
            repo_root: repo_root.into(),
            ..Self::default()
        }
    }
}

/// 执行完整分析。
///
/// # 错误
///
/// 仓库根不存在，或 `docs/` 目录不可读时返回 `Err`。
pub fn analyze(config: &Config) -> std::io::Result<Analysis> {
    let repo_root = config
        .repo_root
        .canonicalize()
        .unwrap_or_else(|_| config.repo_root.clone());
    let index = DocIndex::scan(&repo_root.join(&config.doc_root), &repo_root)?;
    let code_roots: Vec<&str> = config.code_roots.iter().map(String::as_str).collect();
    let scan = scan::scan_repo(&repo_root, &code_roots, &config.doc_root)?;
    let findings = rules::evaluate(&rules::RuleInput {
        index: &index,
        scan: &scan,
        repo_root: &repo_root,
    });
    Ok(Analysis {
        repo_root,
        index,
        scan,
        findings,
    })
}

/// 判定仓库根是否像一个 GVPE 仓库（含 `Cargo.toml` 与 `docs/`）。
#[must_use]
pub fn looks_like_repo(root: &Path) -> bool {
    root.join("Cargo.toml").is_file() && root.join("docs").is_dir()
}
