//! 设计文档索引：扫描 `docs/**` 建立「编号 → 文档」映射。
//!
//! # 编号空间
//!
//! 现行世代文档的文件名形如 `NN_name.md`，编号 `NN` 即文档号
//! （`07_solver_design.md` → `GVPE-DOC-07`）。归档世代形如
//! `NN_PRE_name.md`，**编号与现行世代撞号** —— 因此索引必须按世代分开存放，
//! 查找时也必须指定世代（见 [`DocIndex::lookup`]）。
//!
//! # 章节锚点
//!
//! 文档用 markdown 标题表达章节：`## 6. 系统架构` → 章节 `6`，
//! `### 6.1 第一世代（MVP）` → 章节 `6.1`。本模块把这些前导编号抽出来，
//! 使 `§6.1` 形式的引用**可被机检**（规则 T4）。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::model::{is_out_of_universe, DocEntry, Generation};

/// 文档编号的解析失败原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdParseError {
    /// 文件名没有 `NN_` 前缀。
    NoNumericPrefix,
    /// `NN_` 前缀里的数字超出 `u32`。
    Overflow,
}

/// 从文件名解析文档编号。
///
/// 只接受**纯数字**前缀：`07_solver_design.md` → `Ok(7)`；
/// `README.md` → `Err(NoNumericPrefix)`。
pub fn parse_doc_id(file_name: &str) -> Result<u32, IdParseError> {
    let Some((prefix, _)) = file_name.split_once('_') else {
        return Err(IdParseError::NoNumericPrefix);
    };
    if prefix.is_empty() || !prefix.bytes().all(|b| b.is_ascii_digit()) {
        return Err(IdParseError::NoNumericPrefix);
    }
    prefix.parse::<u32>().map_err(|_| IdParseError::Overflow)
}

/// 抽取标题行里的章节号。
///
/// 规则：取标题文字的**前导编号**（数字 + `.`），若其后紧跟大写字母
/// （形如 `6.1.A`）也一并纳入；末尾的 `.` 去掉。
///
/// - `6. 系统架构 / 模块设计` → `Some("6")`
/// - `6.1 第一世代（MVP）` → `Some("6.1")`
/// - `6.1.A 子项` → `Some("6.1.A")`
/// - `正文` → `None`
#[must_use]
pub fn heading_section(heading_text: &str) -> Option<String> {
    let text = heading_text.trim();
    let bytes = text.as_bytes();
    let mut end = 0;
    while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == b'.') {
        end += 1;
    }
    if end == 0 {
        return None;
    }
    // 前导段可能以 `.` 结尾（如 "6."），先剥掉尾部多余的 `.`。
    let mut section = &text[..end];
    while section.ends_with('.') {
        section = &section[..section.len() - 1];
    }
    if section.is_empty() {
        return None;
    }
    // 形如 "6.1.A"：编号后紧跟单个大写字母段。
    let rest = &text[end..];
    if let Some(first) = rest.chars().next() {
        if first.is_ascii_uppercase() {
            let tail_len = rest
                .find(|c: char| !(c.is_ascii_uppercase() || c == '.'))
                .unwrap_or(rest.len());
            section = &text[..end + tail_len];
            let section = section.trim_end_matches('.');
            if !section.is_empty() {
                return Some(section.to_string());
            }
        }
    }
    Some(section.to_string())
}

/// 抽取标题行里的**字母**章节号（形如 `A. 物理知识图谱` → `A`）。
///
/// 用于层级章节号：文档里 `### 6.1 三类图总览` 下的 `#### A. 物理知识图谱`
/// 实际是第 `6.1.A` 节 —— 代码里引用的正是 `§6.1.A`。
#[must_use]
pub fn heading_letter(heading_text: &str) -> Option<String> {
    let text = heading_text.trim();
    let mut chars = text.chars();
    let first = chars.next()?;
    if !first.is_ascii_uppercase() {
        return None;
    }
    let rest = &text[first.len_utf8()..];
    if !rest.starts_with('.') {
        return None;
    }
    Some(first.to_string())
}

/// 文档索引：编号 → 文档条目（按世代分表）。
#[derive(Debug, Default)]
pub struct DocIndex {
    /// 现行世代：编号 → 条目列表（长度 > 1 即重复编号）。
    current: BTreeMap<u32, Vec<DocEntry>>,
    /// 归档世代。
    archive: BTreeMap<u32, Vec<DocEntry>>,
    /// 扫描到但没有数字前缀的文档（不参与编号查找，但会出现在报告里）。
    unnumbered: Vec<PathBuf>,
}

impl DocIndex {
    /// 扫描 `docs/` 目录建立索引。
    ///
    /// `docs_root` 是仓库内的相对路径（`docs`），`repo_root` 用于计算相对路径。
    /// # 错误
    ///
    /// 目录不存在或不可读时返回 `Err`。
    pub fn scan(docs_root: &Path, repo_root: &Path) -> std::io::Result<Self> {
        let mut index = Self::default();
        index.walk(docs_root, repo_root)?;
        Ok(index)
    }

    fn walk(&mut self, dir: &Path, repo_root: &Path) -> std::io::Result<()> {
        let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
        // 排序保证索引构建顺序稳定 ⇒ 报告输出可复现。
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            let file_type = entry.file_type()?;
            if file_type.is_dir() {
                self.walk(&path, repo_root)?;
            } else if file_type.is_file() {
                if path.extension().and_then(std::ffi::OsStr::to_str) != Some("md") {
                    continue;
                }
                let Some(rel) = rel_path(repo_root, &path) else {
                    continue;
                };
                // 工具自身的产物目录不自引用：否则本工具生成的报告会
                // 变成「文档被引用」的证据，把 T6 孤立文档规则架空。
                if rel.starts_with("docs/07_traceability") {
                    continue;
                }
                // 自带目录结构的独立交付物（5D 图集）不进入编号索引：
                // 其章节号（00-17 / D1-D5）不是设计文档号，纳入索引会与
                // 现行设计文档逐个撞号 ⇒ T2 误报。理由与实测见 model::is_out_of_universe。
                if is_out_of_universe(&rel) {
                    continue;
                }
                let file_name = path
                    .file_name()
                    .and_then(std::ffi::OsStr::to_str)
                    .unwrap_or_default()
                    .to_string();
                let generation = if rel.starts_with("docs/archive/") {
                    Generation::Archive
                } else {
                    Generation::Current
                };
                let content = fs::read_to_string(&path).unwrap_or_default();
                match parse_doc_id(&file_name) {
                    Ok(id) => {
                        let entry = DocEntry {
                            id,
                            path: rel,
                            generation,
                            title: extract_title(&content),
                            sections: extract_sections(&content),
                        };
                        match generation {
                            Generation::Current => {
                                self.current.entry(id).or_default().push(entry);
                            }
                            Generation::Archive => {
                                self.archive.entry(id).or_default().push(entry);
                            }
                        }
                    }
                    Err(_) => self.unnumbered.push(rel),
                }
            }
        }
        Ok(())
    }

    /// 现行世代中某编号的全部条目。
    #[must_use]
    pub fn current(&self, id: u32) -> &[DocEntry] {
        self.current.get(&id).map_or(&[], Vec::as_slice)
    }

    /// 归档世代中某编号的全部条目。
    #[must_use]
    pub fn archive(&self, id: u32) -> &[DocEntry] {
        self.archive.get(&id).map_or(&[], Vec::as_slice)
    }

    /// 现行世代的全部编号（升序）。
    pub fn current_ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.current.keys().copied()
    }

    /// 归档世代的全部编号（升序）。
    pub fn archive_ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.archive.keys().copied()
    }

    /// 现行世代的全部条目（按编号、再按路径排序）。
    pub fn current_entries(&self) -> Vec<&DocEntry> {
        self.current.values().flatten().collect::<Vec<_>>()
    }

    /// 归档世代的全部条目。
    pub fn archive_entries(&self) -> Vec<&DocEntry> {
        self.archive.values().flatten().collect::<Vec<_>>()
    }

    /// 没有数字前缀的文档路径。
    #[must_use]
    pub fn unnumbered(&self) -> &[PathBuf] {
        &self.unnumbered
    }

    /// 现行世代的编号总数（去重后）。
    #[must_use]
    pub fn current_id_count(&self) -> usize {
        self.current.len()
    }

    /// 按路径查找文档条目（现行世代优先，其次归档世代）。
    ///
    /// 路径比较统一用 `/` 分隔，因此跨平台稳定。
    #[must_use]
    pub fn by_path(&self, path: &Path) -> Option<&DocEntry> {
        let wanted = path.to_string_lossy().replace('\\', "/");
        self.current_entries()
            .into_iter()
            .chain(self.archive_entries())
            .find(|e| e.path.to_string_lossy().replace('\\', "/") == wanted)
    }
}

/// 计算 `path` 相对 `root` 的路径，失败返回 `None`。
///
/// # 分隔符
///
/// 返回的是**原生 `PathBuf`**（Windows 上是 `\`、Linux 上是 `/`）——
/// 注释里原先写「输出统一用 `/` 分隔」是**不成立的**：`PathBuf::push`
/// 走的是平台分隔符。
///
/// 因此**凡是把它渲染成文本的地方，一律走 [`crate::model::slash_path`]**；
/// 需要做**比较**时（例如 [`DocIndex::by_path`]），两侧都归一化成 `/` 再比。
#[must_use]
pub fn rel_path(root: &Path, path: &Path) -> Option<PathBuf> {
    let rel = path.strip_prefix(root).ok()?;
    let mut out = PathBuf::new();
    for comp in rel.components() {
        out.push(comp.as_os_str());
    }
    Some(out)
}

/// 抽取文档的一级标题文本。
fn extract_title(content: &str) -> String {
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("# ") {
            return rest.trim().to_string();
        }
    }
    String::new()
}

/// 抽取文档的全部章节号（保持首次出现顺序，去重）。
///
/// 章节号按**标题层级**推导：
/// - 数字标题 `### 6.1 三类图总览` → `6.1`
/// - 字母标题 `#### A. 物理知识图谱` → 拼上父级章节号 → `6.1.A`
///
/// 字母标题必须挂在某个数字标题之下，否则无从推导（跳过）。
fn extract_sections(content: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // stack[level] = 该标题层级上最近一次出现的章节号。
    let mut stack: Vec<Option<String>> = vec![None; 7];
    for line in content.lines() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with('#') {
            continue;
        }
        let level = trimmed.chars().take_while(|c| *c == '#').count();
        if level == 0 || level > 6 {
            continue;
        }
        let text = trimmed[level..].trim();
        let section = heading_section(text).map_or_else(
            || {
                heading_letter(text).and_then(|letter| {
                    stack[..level]
                        .iter()
                        .rev()
                        .find_map(Clone::clone)
                        .map(|parent| format!("{parent}.{letter}"))
                })
            },
            Some,
        );
        if let Some(section) = section {
            if !out.contains(&section) {
                out.push(section.clone());
            }
            stack[level] = Some(section);
        } else {
            // 非编号标题（如 `## 正文`）会终止层级链。
            stack[level] = None;
        }
        for deeper in stack.iter_mut().skip(level + 1) {
            *deeper = None;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_numeric_prefix() {
        assert_eq!(parse_doc_id("07_solver_design.md"), Ok(7));
        assert_eq!(parse_doc_id("00_vision.md"), Ok(0));
        assert_eq!(parse_doc_id("21_shape_basic_design.md"), Ok(21));
        assert_eq!(
            parse_doc_id("README.md"),
            Err(IdParseError::NoNumericPrefix)
        );
        assert_eq!(
            parse_doc_id("TRACEABILITY.md"),
            Err(IdParseError::NoNumericPrefix)
        );
    }

    #[test]
    fn heading_section_extracts_leading_number() {
        assert_eq!(
            heading_section("6. 系统架构 / 模块设计").as_deref(),
            Some("6")
        );
        assert_eq!(
            heading_section("6.1 第一世代（MVP）").as_deref(),
            Some("6.1")
        );
        assert_eq!(heading_section("0. 文档元数据").as_deref(), Some("0"));
        assert_eq!(
            heading_section("7.1 Generation 1 (MVP)").as_deref(),
            Some("7.1")
        );
        assert_eq!(heading_section("正文"), None);
        assert_eq!(heading_section(""), None);
    }

    #[test]
    fn heading_section_keeps_uppercase_subsegment() {
        assert_eq!(heading_section("6.1.A 子项").as_deref(), Some("6.1.A"));
    }

    #[test]
    fn extract_sections_dedups_and_preserves_order() {
        let content = "\
# T

## 6. 架构

### 6.1 A

### 6.1 B

## 13. 正文
";
        let sections = extract_sections(content);
        assert_eq!(sections, vec!["6", "6.1", "13"]);
    }

    #[test]
    fn rel_path_uses_forward_slash() {
        let root = Path::new("D:/repo");
        let path = Path::new("D:/repo/crates/gvpe-core/src/lib.rs");
        let rel = rel_path(root, path).expect("should strip");
        assert_eq!(rel, PathBuf::from("crates/gvpe-core/src/lib.rs"));
    }
}
