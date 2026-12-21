//! 引用扫描：把源码/文档里的设计文档引用连同链接与章节锚点抽出来。
//!
//! # 三种 ID 形式
//!
//! 本仓的设计文档编号在代码/文档里有三种写法，工具必须都认：
//!
//! 1. **全称** `GVPE-DOC-07` —— 出现在代码注释、文档正文、`Cargo.toml` 描述里。
//! 2. **简称** `D-07` —— 只出现在**反引号内**（`` `D-26 §18.12.1` ``），
//!    是 QA 登记册与工作流文档的表内简写。反引号是判别依据：
//!    `QA-D-02`（QA 条目号）与 `D-02`（文档号）长得像但不是一回事，
//!    前者从不加反引号。
//! 3. **链接式** `[`GVPE-DOC-07`](../../../docs/02_modules/07_solver_design.md)`
//!    —— 额外携带目标路径，可唯一定位。
//!
//! # 为什么连「链接」和「章节」一起抽
//!
//! 裸引用只能证明「指向了某份文档」，证明不了「指向了**哪一份**」——
//! 编号重复时（规则 T2）它无法定位。章节锚点 `§6.1` 则把追踪从
//! 「文档级」细化到「章节级」，是规则 T4 的依据。
//!
//! # 一行多 ID 时的锚点归属
//!
//! `GVPE-DOC-03` §9.1 / `GVPE-DOC-02` §25 里两个 `§` 锚点分属不同 ID。
//! 归属规则：**每个锚点归属于同一行内、在它之前最近的那个 ID**。
//!
//! # 自引用
//!
//! 「本文件 §18.13」里的锚点指向**当前文档自己**，不是前面最近的那个 ID。
//! 扫描层按「ID 与锚点之间出现『本文件 / 本文 / 本稿』」来改判归属。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::doc_index::rel_path;
use crate::model::{is_out_of_universe, Origin, Reference};

/// 引用 ID 的字面前缀（全称，大小写不敏感匹配）。
const ID_PREFIX: &str = "gvpe-doc-";
/// 引用 ID 的字面前缀（简称，只在反引号内识别）。
const SHORT_PREFIX: &str = "D-";
/// 判定自引用的关键词。
const SELF_MARKERS: [&str; 4] = ["本文件", "本文", "本稿", "本节"];

/// ID 的书写形式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdForm {
    /// 全称 `GVPE-DOC-07`。
    Full,
    /// 简称 `D-07`（反引号内）。
    Short,
}

/// 一个 ID 出现点。
#[derive(Debug, Clone)]
struct IdHit {
    /// 字节位置。
    pos: usize,
    /// 文档编号。
    id: u32,
    /// 原始文本。
    raw: String,
    /// 书写形式。
    form: IdForm,
}

/// 一次「文档路径」引用（反引号内形如 `docs/02_modules/07_solver_design.md`）。
#[derive(Debug, Clone)]
pub struct DocPathRef {
    /// 引用所在文件（相对仓库根）。
    pub file: PathBuf,
    /// 引用所在行号（1 起）。
    pub line: usize,
    /// 路径文本（相对仓库根）。
    pub path: String,
}

/// 一次 Markdown 相对链接引用（形如 `[文字](../foo/bar.md)`）。
///
/// # 为什么单独建模
///
/// 链接目标**不带文档编号**时（T3 看不见）也**不在反引号里**时（T9 看不见），
/// 断链就完全逃出了门禁的视野。见 [`crate::model::Rule::BrokenMarkdownLink`]。
#[derive(Debug, Clone)]
pub struct LinkRef {
    /// 引用所在文件（相对仓库根）。
    pub file: PathBuf,
    /// 引用所在行号（1 起）。
    pub line: usize,
    /// 链接原文（相对**引用所在文件**）。
    pub target: String,
    /// 解析后的目标路径（相对仓库根）。
    pub resolved: PathBuf,
}

/// 一个**无归属**的章节锚点。
///
/// 出现了 `§N`，但它既不紧邻任何文档 ID、也不是显式自引用 ——
/// 读者无从判断它指向哪份文档的哪一节。
#[derive(Debug, Clone)]
pub struct LooseAnchor {
    /// 出现所在文件（相对仓库根）。
    pub file: PathBuf,
    /// 出现所在行号（1 起）。
    pub line: usize,
    /// 章节号文本。
    pub section: String,
}

/// 扫描结果。
#[derive(Debug, Default)]
pub struct ScanResult {
    /// 来自实现代码的引用。
    pub code: Vec<Reference>,
    /// 来自设计文档的引用。
    pub doc: Vec<Reference>,
    /// 文档路径引用（两类来源都有）。
    pub doc_paths: Vec<DocPathRef>,
    /// Markdown 相对链接引用（规则 T10 的输入）。
    pub markdown_links: Vec<LinkRef>,
    /// 无归属的章节锚点个数（出现了 `§N`，但既不紧邻文档 ID、也不是自引用）。
    pub unanchored_anchors: usize,
    /// 无归属的章节锚点明细。
    pub loose_anchors: Vec<LooseAnchor>,
}

impl ScanResult {
    /// 全部引用。
    #[must_use]
    pub fn all(&self) -> Vec<&Reference> {
        self.code.iter().chain(self.doc.iter()).collect()
    }
}

/// 扫描整个仓库的引用。
///
/// - `code_roots`：实现代码根目录（通常是 `crates`）。
/// - `doc_root`：设计文档根目录（通常是 `docs`）。
///
/// # 错误
///
/// 目录不可读时返回 `Err`。
pub fn scan_repo(
    repo_root: &Path,
    code_roots: &[&str],
    doc_root: &str,
) -> std::io::Result<ScanResult> {
    let mut result = ScanResult::default();
    for root in code_roots {
        let dir = repo_root.join(root);
        if dir.is_dir() {
            let mut files = Vec::new();
            collect_files(&dir, &mut files)?;
            for file in files {
                let ext = file
                    .extension()
                    .and_then(std::ffi::OsStr::to_str)
                    .unwrap_or("");
                if ext != "rs" && ext != "toml" {
                    continue;
                }
                let Some(rel) = rel_path(repo_root, &file) else {
                    continue;
                };
                let (references, loose) = scan_file(&file, &rel, Origin::Code)?;
                result.code.extend(references);
                result.unanchored_anchors += loose.len();
                result.loose_anchors.extend(loose);
                result
                    .doc_paths
                    .extend(scan_doc_paths(&fs::read_to_string(&file)?, &rel));
            }
        }
    }
    let docs_dir = repo_root.join(doc_root);
    if docs_dir.is_dir() {
        let mut files = Vec::new();
        collect_files(&docs_dir, &mut files)?;
        for file in files {
            if file.extension().and_then(std::ffi::OsStr::to_str) != Some("md") {
                continue;
            }
            let Some(rel) = rel_path(repo_root, &file) else {
                continue;
            };
            // 工具自身产物的目录不自引用（见 doc_index::DocIndex::walk）。
            if rel.starts_with("docs/07_traceability") {
                continue;
            }
            // 自带目录结构的独立交付物（5D 图集）不在本门禁管辖范围：
            // 其章节号不是设计文档号、文内路径按图集自身目录相对，
            // 按本门禁的解析基准必然误报。理由与实测见 model::is_out_of_universe。
            if is_out_of_universe(&rel) {
                continue;
            }
            let (references, loose) = scan_file(&file, &rel, Origin::Doc)?;
            result.doc.extend(references);
            result.unanchored_anchors += loose.len();
            result.loose_anchors.extend(loose);
            result
                .doc_paths
                .extend(scan_doc_paths(&fs::read_to_string(&file)?, &rel));
            // Markdown 相对链接（T10）：断链类缺陷的最后一道网。
            result
                .markdown_links
                .extend(scan_markdown_links(&fs::read_to_string(&file)?, &rel));
        }
    }
    Ok(result)
}

/// 递归收集目录下的文件路径。
fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            collect_files(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

/// 扫描单个文件，抽取其中全部引用。
pub fn scan_file(
    path: &Path,
    rel: &Path,
    origin: Origin,
) -> std::io::Result<(Vec<Reference>, Vec<LooseAnchor>)> {
    let content = fs::read_to_string(path)?;
    let file_name = path
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or_default();
    // 自引用锚点（「本文件 §x」）需要知道本文件自身的文档编号。
    let self_doc_id = crate::doc_index::parse_doc_id(file_name).ok();
    Ok(scan_text_with_self(&content, rel, origin, self_doc_id))
}

/// 判定锚点是否**归属于**某个 ID。
///
/// 归属要求：ID 与锚点之间**没有句读**（句号 / 分号 / 表格竖线等）。
/// 理由：表格的一格里往往先引 ID、再讲一整句、最后才说「见 §14」——
/// 那个 §14 讲的是**本文件**的章节，不是前面那个 ID 的。
///
/// 句读字符：。．！ ？ ； | 以及换行。
fn contains_terminator(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c,
            '。' | '．' | '！' | '？' | '；' | '|' | '\n' | '.' | '!' | '?' | ';'
        )
    })
}

/// 判定文本中是否出现自引用标记。
fn contains_self_marker(text: &str) -> bool {
    SELF_MARKERS.iter().any(|m| text.contains(m))
}

/// 从文本内容中抽取引用（纯函数，便于单测）。
///
/// `self_doc_id` 是当前文件自身的文档编号（仅当当前文件本身是编号设计
/// 文档时传入），用于把「本文件 §x」这类自引用锚点归回自己。
///
/// 返回 `(引用列表, 无归属锚点明细)`。无归属锚点 = 出现了 `§N` 但既不紧邻
/// 任何文档 ID、又不是自引用 —— 读者无从判断它指向哪份文档。
#[allow(clippy::too_many_lines)]
#[must_use]
pub fn scan_text_with_self(
    content: &str,
    rel: &Path,
    origin: Origin,
    self_doc_id: Option<u32>,
) -> (Vec<Reference>, Vec<LooseAnchor>) {
    // Pass 1：收集引用式链接定义（`[`GVPE-DOC-07`]: path`）。
    let mut definitions: BTreeMap<u32, String> = BTreeMap::new();
    for line in content.lines() {
        if let Some((id, target)) = parse_link_definition(line) {
            definitions.insert(id, target);
        }
    }

    let mut out: Vec<Reference> = Vec::new();
    let mut loose_anchors: Vec<LooseAnchor> = Vec::new();
    // 自引用锚点按 (文档编号, 行号) 归集，最后合并进对应引用。
    let mut self_sections: BTreeMap<(u32, usize), Vec<String>> = BTreeMap::new();

    for (idx, line) in content.lines().enumerate() {
        let line_no = idx + 1;
        let mut hits = find_full_id_occurrences(line);
        hits.extend(find_short_id_occurrences(line));
        let anchors = find_section_anchors(line);
        if hits.is_empty() && anchors.is_empty() {
            continue;
        }
        hits.sort_by_key(|h| h.pos);

        // 先建引用条目，再把锚点挂上去 —— 顺序反了锚点会挂空。
        let base = out.len();
        for hit in &hits {
            let link = parse_inline_link(line, hit.pos + hit.raw.len())
                .or_else(|| definitions.get(&hit.id).cloned());
            out.push(Reference {
                doc_id: hit.id,
                raw_id: hit.raw.clone(),
                file: rel.to_path_buf(),
                line: line_no,
                origin,
                link: if hit.form == IdForm::Short {
                    // 简写形式不带链接目标。
                    None
                } else {
                    link
                },
                sections: Vec::new(),
            });
        }

        // 本行已消费的锚点片段（用于剔除间隔文本里的点号）。
        let mut consumed: Vec<(usize, usize)> = Vec::new();
        for (anchor_pos, anchor_end, section) in &anchors {
            // 归属判定：先看是否自引用，再看是否紧邻某个 ID。
            let mut chosen: Option<(usize, u32)> = None;
            let mut is_self = false;
            for (index, hit) in hits.iter().enumerate().rev() {
                if hit.pos >= *anchor_pos {
                    continue;
                }
                let gap = clean_gap(line, hit.pos, *anchor_pos, &consumed);
                // 自引用判定：ID 与锚点之间出现「本文件 / 本文 / 本稿」。
                //
                // **但**间隔里若出现了具体文档路径（`docs/...md`），则目标
                // 已被路径钉死，不能再判成自引用 —— 否则
                // 「`GVPE-DOC-03` `docs/…/03_graph_schema.md`（图谱模式：
                // §1.A 即本文档）」会被误判为指向当前文档。
                if contains_self_marker(&gap) && !gap.contains("docs/") {
                    is_self = true;
                    chosen = Some(self_doc_id.map_or((index, hit.id), |self_id| (index, self_id)));
                    break;
                }
                if !contains_terminator(&gap) {
                    chosen = Some((index, hit.id));
                    break;
                }
            }
            match (chosen, is_self) {
                (Some((index, id)), true) => {
                    if id == hits[index].id {
                        out[base + index].sections.push(section.clone());
                    } else {
                        self_sections
                            .entry((id, line_no))
                            .or_default()
                            .push(section.clone());
                    }
                }
                (Some((index, id)), false) => {
                    debug_assert_eq!(id, hits[index].id);
                    out[base + index].sections.push(section.clone());
                }
                (None, _) => {
                    loose_anchors.push(LooseAnchor {
                        file: rel.to_path_buf(),
                        line: line_no,
                        section: section.clone(),
                    });
                }
            }
            consumed.push((*anchor_pos, *anchor_end));
        }
    }

    // 合并自引用锚点：并入同文件同行同编号的引用；没有就新建一条。
    for ((id, line_no), sections) in self_sections {
        let existing = out
            .iter_mut()
            .find(|r| r.doc_id == id && r.file == rel && r.line == line_no);
        match existing {
            Some(reference) => reference.sections.extend(sections),
            None => out.push(Reference {
                doc_id: id,
                raw_id: format!("GVPE-DOC-{id:02}"),
                file: rel.to_path_buf(),
                line: line_no,
                origin,
                link: None,
                sections,
            }),
        }
    }
    (out, loose_anchors)
}

/// 从文本内容中抽取引用（纯函数，便于单测）。
#[must_use]
pub fn scan_text(content: &str, rel: &Path, origin: Origin) -> Vec<Reference> {
    scan_text_with_self(content, rel, origin, None).0
}

/// 扫描 Markdown 相对链接（`[文字](目标.md)`）。
///
/// # 判定口径
///
/// - 只看**相对**链接：绝对 URL（`http(s):` / `mailto:`）与纯锚点
///   （`#章节`）一律跳过 —— 它们不指向仓库内文件。
/// - 只看指向 **`.md`** 的目标：文档链接是本工具的管辖范围；图片等
///   其它资源类型不在其列（避免噪声）。
/// - `#片段` 后缀先剥掉再判存在性（`foo.md#§3` 的目标是 `foo.md`）。
/// - **目标按「引用所在文件的目录」解析** —— 这正是 Markdown 渲染器的行为，
///   也是链接失效最常见的原因（把仓库根相对路径写进了子目录里的文件）。
#[must_use]
pub fn scan_markdown_links(content: &str, rel: &Path) -> Vec<LinkRef> {
    let mut out = Vec::new();
    let base = rel.parent().unwrap_or_else(|| Path::new(""));
    for (idx, line) in content.lines().enumerate() {
        let code_spans = backtick_spans(line);
        for (target, at) in link_targets(line) {
            // **代码块里的方括号不是链接**：文档里大量用 `` `[文字](目标.md)` ``
            // 这种写法来**举例说明**链接语法 —— 那不是链接，是文字。
            if code_spans
                .iter()
                .any(|(start, end)| at > *start && at < *end)
            {
                continue;
            }
            let Some(clean) = target.split('#').next() else {
                continue;
            };
            if clean.is_empty() || !clean.to_ascii_lowercase().ends_with(".md") {
                continue;
            }
            let resolved = base.join(clean);
            out.push(LinkRef {
                file: rel.to_path_buf(),
                line: idx + 1,
                target: clean.to_string(),
                resolved,
            });
        }
    }
    out
}

/// 取出本行里所有 Markdown 链接的目标（`[文字](目标)` 的「目标」部分）
/// 及其**位置**（圆括号那一段的字节偏移），位置用于判断它是否落在代码块里。
///
/// 手写扫描而不是用正则：仓库里有大量中文，且链接文字里可能带 `]`，
/// 正则的贪婪/惰性匹配在这里容易踩坑。实现口径与 `CommonMark` 的
/// 「行内链接」一致：取「方括号 + 圆括号」之间的**最短配对**。
fn link_targets(line: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i + 1 < bytes.len() {
        if bytes[i] == b']' && bytes[i + 1] == b'(' {
            let at = i;
            // 跳过可选的标题部分：`](target "title")`
            let mut j = i + 2;
            let start = j;
            let mut depth = 1usize;
            while j < bytes.len() {
                match bytes[j] {
                    b'(' => depth += 1,
                    b')' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            if j < bytes.len() && j > start {
                let raw = line[start..j].trim();
                // 去掉可能存在的标题：`path "title"`
                let target = raw.split_whitespace().next().unwrap_or("");
                if !target.is_empty() {
                    out.push((target.to_string(), at));
                }
            }
            i = j + 1;
            continue;
        }
        i += 1;
    }
    out
}

/// 扫描反引号内的文档路径引用。
#[must_use]
pub fn scan_doc_paths(content: &str, rel: &Path) -> Vec<DocPathRef> {
    let mut out = Vec::new();
    for (idx, line) in content.lines().enumerate() {
        for (start, end) in backtick_spans(line) {
            let content_span = &line[start..end];
            for token in content_span.split_whitespace() {
                let token = token.trim_matches(|c: char| {
                    c == ','
                        || c == ';'
                        || c == '，'
                        || c == '；'
                        || c == '。'
                        || c == '（'
                        || c == '）'
                });
                if token.starts_with("docs/") && token.to_ascii_lowercase().ends_with(".md") {
                    out.push(DocPathRef {
                        file: rel.to_path_buf(),
                        line: idx + 1,
                        path: token.to_string(),
                    });
                }
            }
        }
    }
    out
}

/// 全称 ID 出现点。
///
/// 按**字符边界**推进：源码注释里大量中文，按字节逐个试切片会落在
/// 多字节字符中间（`slice` 直接 panic）。因此这里用 `str::find` 定位，
/// 它保证返回的偏移量一定落在字符边界上。
fn find_full_id_occurrences(line: &str) -> Vec<IdHit> {
    let lower = line.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut out = Vec::new();
    let mut search_from = 0usize;
    while let Some(rel) = lower[search_from..].find(ID_PREFIX) {
        let start = search_from + rel;
        let digits_start = start + ID_PREFIX.len();
        let mut end = digits_start;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        if end > digits_start {
            if let Ok(id) = line[digits_start..end].parse::<u32>() {
                out.push(IdHit {
                    pos: start,
                    id,
                    raw: line[start..end].to_string(),
                    form: IdForm::Full,
                });
            }
        }
        search_from = end.max(start + 1);
    }
    out
}

/// 简称 ID 出现点（只在反引号内）。
///
/// 反引号是本仓区分「文档号 `D-02`」与「QA 条目号 `QA-D-02`」的判别依据：
/// 前者总是被反引号包住，后者从不是。
fn find_short_id_occurrences(line: &str) -> Vec<IdHit> {
    let mut out = Vec::new();
    for (start, end) in backtick_spans(line) {
        let span = &line[start..end];
        let trimmed = span.trim_start();
        let offset = span.len() - trimmed.len();
        let Some(rest) = trimmed.strip_prefix(SHORT_PREFIX) else {
            continue;
        };
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() {
            continue;
        }
        let Ok(id) = digits.parse::<u32>() else {
            continue;
        };
        out.push(IdHit {
            pos: start + offset,
            id,
            raw: format!("{SHORT_PREFIX}{digits}"),
            form: IdForm::Short,
        });
    }
    out
}

/// 反引号区间的 `(内容起点, 内容终点)`。
fn backtick_spans(line: &str) -> Vec<(usize, usize)> {
    let bytes = line.as_bytes();
    let mut spans = Vec::new();
    let mut open: Option<usize> = None;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            match open {
                None => open = Some(i + 1),
                Some(start) => {
                    spans.push((start, i));
                    open = None;
                }
            }
        }
        i += 1;
    }
    spans
}

/// 章节锚点：`(起点, 终点, 章节号)`。
///
/// 同上，按字符边界推进。`§` 是 U+00A7（UTF-8 2 字节）。
/// 只抽取**数字**章节号 —— `§Review` 这类具名小节不做机检。
fn find_section_anchors(line: &str) -> Vec<(usize, usize, String)> {
    const SECTION_SIGN: char = '\u{00A7}';
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut search_from = 0usize;
    while let Some(rel) = line[search_from..].find(SECTION_SIGN) {
        let start = search_from + rel;
        let mut end = start + SECTION_SIGN.len_utf8();
        while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == b'.') {
            end += 1;
        }
        if end > start + SECTION_SIGN.len_utf8() {
            // 形如 `6.1.A`：编号后紧跟大写字母段。
            if end < bytes.len() && bytes[end].is_ascii_uppercase() {
                let mut tail = end;
                while tail < bytes.len()
                    && (bytes[tail].is_ascii_uppercase() || bytes[tail] == b'.')
                {
                    tail += 1;
                }
                end = tail;
            }
            let mut token = &line[start + SECTION_SIGN.len_utf8()..end];
            let mut token_end = end;
            while token.ends_with('.') {
                token = &token[..token.len() - 1];
                token_end -= 1;
            }
            if !token.is_empty() {
                out.push((start, token_end, token.to_string()));
            }
        }
        search_from = end.max(start + 1);
    }
    out
}

/// 构造「间隔文本」：两个位置之间的内容，但剔除
/// - 已消费的锚点片段（`§6.1` 里的点号不应被当成句读），
/// - 内联链接目标（`](../docs/02_modules/x.md)` 里的点号同理）。
fn clean_gap(line: &str, from: usize, to: usize, consumed: &[(usize, usize)]) -> String {
    let mut out = String::new();
    let mut i = from;
    while i < to {
        if let Some((start, end)) = consumed.iter().find(|(s, _)| *s >= i && *s < to) {
            out.push_str(&line[i..*start]);
            i = *end;
            continue;
        }
        if line[i..].starts_with("](") {
            if let Some(rel_end) = line[i..].find(')') {
                i += rel_end + 1;
                continue;
            }
        }
        let Some(ch) = line[i..].chars().next() else {
            break;
        };
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// 解析内联链接：紧跟在 ID 之后的 `](path)`。
fn parse_inline_link(line: &str, after_id: usize) -> Option<String> {
    let bytes = line.as_bytes();
    let mut i = after_id;
    // ID 与 `]` 之间可能夹着反引号。
    while i < bytes.len() && bytes[i] == b'`' {
        i += 1;
    }
    if i + 1 >= bytes.len() || bytes[i] != b']' || bytes[i + 1] != b'(' {
        return None;
    }
    let start = i + 2;
    let mut end = start;
    while end < bytes.len() && bytes[end] != b')' {
        end += 1;
    }
    if end >= bytes.len() {
        return None;
    }
    let target = line[start..end].trim();
    if target.is_empty() {
        None
    } else {
        Some(target.to_string())
    }
}

/// 解析引用式链接定义：``[`GVPE-DOC-07`]: path``。
fn parse_link_definition(line: &str) -> Option<(u32, String)> {
    let marker = line.find("]:")?;
    let head = &line[..marker];
    let tail = &line[marker + 2..];
    let occurrences = find_full_id_occurrences(head);
    let id = occurrences.last()?;
    let target = tail.split_whitespace().next()?;
    if target.is_empty() {
        None
    } else {
        Some((id.id, target.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn finds_bare_reference() {
        let refs = scan_text(
            "//! 依据 `GVPE-DOC-07` §6.1、§7.2、§9（`07_solver_design.md`）：",
            Path::new("crates/x/src/lib.rs"),
            Origin::Code,
        );
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].doc_id, 7);
        assert_eq!(refs[0].sections, vec!["6.1", "7.2", "9"]);
        assert!(refs[0].link.is_none());
    }

    #[test]
    fn finds_inline_link() {
        let refs = scan_text(
            "//! 依据 [`GVPE-DOC-07`](../../../docs/02_modules/07_solver_design.md) §7.1、",
            Path::new("crates/x/src/lib.rs"),
            Origin::Code,
        );
        assert_eq!(refs.len(), 1);
        assert_eq!(
            refs[0].link.as_deref(),
            Some("../../../docs/02_modules/07_solver_design.md")
        );
        assert_eq!(refs[0].sections, vec!["7.1"]);
    }

    #[test]
    fn finds_reference_style_definition() {
        let content = "\
//! 依据 [`GVPE-DOC-07`] §6.1：
//!
//! [`GVPE-DOC-07`]: ../../../docs/02_modules/07_solver_design.md
";
        let refs = scan_text(content, Path::new("crates/x/src/lib.rs"), Origin::Code);
        let with_link: Vec<_> = refs.iter().filter(|r| r.link.is_some()).collect();
        assert_eq!(with_link.len(), 2, "定义行本身也是一次引用");
        assert_eq!(
            with_link[0].link.as_deref(),
            Some("../../../docs/02_modules/07_solver_design.md")
        );
    }

    #[test]
    fn attributes_anchor_to_nearest_preceding_id() {
        let refs = scan_text(
            "//! - **有界遍历**（`GVPE-DOC-03` §9.1 / `GVPE-DOC-02` §25）",
            Path::new("crates/x/src/lib.rs"),
            Origin::Code,
        );
        assert_eq!(refs.len(), 2);
        let by_id: BTreeMap<u32, Vec<String>> = refs
            .iter()
            .map(|r| (r.doc_id, r.sections.clone()))
            .collect();
        assert_eq!(
            by_id.get(&3).map(Vec::as_slice),
            Some(&["9.1".to_string()][..])
        );
        assert_eq!(
            by_id.get(&2).map(Vec::as_slice),
            Some(&["25".to_string()][..])
        );
    }

    #[test]
    fn is_case_insensitive_but_keeps_raw_text() {
        let refs = scan_text(
            "//! 仅实现 `gvpe-doc-03 §6.1.A` 显式列出的本体间关系；",
            Path::new("crates/x/src/edge.rs"),
            Origin::Code,
        );
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].doc_id, 3);
        assert_eq!(refs[0].raw_id, "gvpe-doc-03");
        assert_eq!(refs[0].sections, vec!["6.1.A"]);
    }

    #[test]
    fn ignores_id_without_digits() {
        let refs = scan_text("//! 参见 GVPE-DOC-xx。", Path::new("a.rs"), Origin::Code);
        assert!(refs.is_empty());
    }

    #[test]
    fn parses_uppercase_subsegment_anchor() {
        let refs = scan_text(
            "//! 依据 `GVPE-DOC-03` §6.1.A 显式列出的关系结构",
            Path::new("a.rs"),
            Origin::Code,
        );
        assert_eq!(refs[0].sections, vec!["6.1.A"]);
    }

    #[test]
    fn short_form_is_recognised_inside_backticks() {
        let refs = scan_text(
            "| DEC-005 | 核心 crate panic 政策 | … | `D-26 §18.7.1`, `D-26 §18.8` | … |",
            Path::new("docs/06_process/28_workflow.md"),
            Origin::Doc,
        );
        let mut collected: Vec<String> = Vec::new();
        for reference in refs.iter().filter(|r| r.doc_id == 26) {
            collected.extend(reference.sections.clone());
        }
        assert_eq!(collected, vec!["18.7.1".to_string(), "18.8".to_string()]);
    }

    #[test]
    fn qa_item_id_is_not_mistaken_for_doc_shorthand() {
        let refs = scan_text(
            "//! （DEC-002 / QA-D-02）",
            Path::new("crates/gvpe-graph/src/lib.rs"),
            Origin::Code,
        );
        assert!(refs.is_empty(), "QA-D-02 不是文档引用");
    }

    #[test]
    fn self_reference_anchor_belongs_to_the_file_itself() {
        // 「本文件 §18.13」指当前文档，不是前一个 ID。
        let (refs, _) = scan_text_with_self(
            "若 `GVPE-DOC-16` 通过的候选浮现，本文件 §18.13 拒绝清单可逐项解除；",
            Path::new("docs/03_cross_cutting/26_tech_selection.md"),
            Origin::Doc,
            Some(26),
        );
        let by_id: BTreeMap<u32, Vec<String>> = refs
            .iter()
            .map(|r| (r.doc_id, r.sections.clone()))
            .collect();
        assert_eq!(
            by_id.get(&26).map(Vec::as_slice),
            Some(&["18.13".to_string()][..])
        );
        assert!(by_id.get(&16).is_none_or(Vec::is_empty));
    }

    #[test]
    fn distant_anchor_is_not_attributed_to_a_nearby_id() {
        // 表格里先引 ID、讲一整句、最后才说「见 §14」——中间有句读，
        // 那个 §14 讲的是**本文件**的章节，不能挂到前面的 ID 上。
        let (refs, loose) = scan_text_with_self(
            "| QA-T-06 | High | T | **MSRV 升级路径**（`D-26 §18.2.3`）：游戏引擎集成方通常滞后。\
             | 集成方可达性 | 决策 | Open → 已缓解（2026-10-06 修订，见 §14） | 架构师 |",
            Path::new("docs/03_cross_cutting/27_qa_register.md"),
            Origin::Doc,
            Some(27),
        );
        let d26 = refs
            .iter()
            .find(|r| r.doc_id == 26)
            .expect("应存在 D-26 引用");
        assert_eq!(d26.sections, vec!["18.2.3".to_string()]);
        // §14 无归属：它不紧邻任何 ID，只能作为「无归属锚点」记录。
        assert_eq!(loose.len(), 1);
        assert_eq!(loose[0].section, "14");
        assert!(
            !refs
                .iter()
                .any(|r| r.doc_id == 26 && r.sections.iter().any(|s| s == "14")),
            "§14 不得挂到 D-26 上"
        );
    }

    #[test]
    fn scans_backticked_doc_paths() {
        let paths = scan_doc_paths(
            "- `docs/15_testing_strategy.md`（GVPE-DOC-15）§15.4：基准套件落点",
            Path::new("docs/03_cross_cutting/14_performance_budget.md"),
        );
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].path, "docs/15_testing_strategy.md");
        assert_eq!(paths[0].line, 1);
    }
}
