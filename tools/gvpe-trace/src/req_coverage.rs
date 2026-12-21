//! 需求 ID 三层覆盖率盘点（**只读**，不参与门禁判定）。
//!
//! # 为什么单独一个模块
//!
//! WBS 1.3.1 的基线（需求 → 设计 20/20、需求 → 实现 2/20、需求 → 测试 0/20）此前是**手工实测**
//! 的结论，只存在于某次会话的终端输出里。`5D_TUNING_REPORT.md` §12.32 明确写了「把三层基线
//! 做成 `gvpe-trace` 只读子命令不在本节范围，属 1.3.5 的工具扩展」—— 本模块就是那个扩展。
//!
//! # 口径（2026-12-19 定，Mavis 代拍板；来自问卷的**超时自动选中**推荐项，非用户确认）
//!
//! 1. 覆盖率**分三层计**，不合并成单一数字 —— 三层工程含义不同，合并会掩盖最差的一层。
//! 2. **「引用」≠「实现」**：只出现在注释 / 包元数据里的需求 ID 只能算「已标注」。
//!    因此本模块把每一层的命中拆成**代码**与**注释**两桶，**只有代码桶计入分子**。
//! 3. 包元数据（`Cargo.toml` / `cbindgen.toml` 等 `.toml`）单独成桶，**永不计入任何一层的分子**。
//!
//! # 刻意不做的事
//!
//! - **不产出 `Finding`** —— 不进入 `check` 的 error / warning 计数，也不改变
//!   `TRACEABILITY.md` / `docs/README.md` 两份生成物。
//! - **不断言「代码里出现 = 已被验证」** —— 一条需求 ID 出现在非注释的代码行上，可能是断言消息，
//!   也可能只是一个从未被断言引用的常量。本模块只如实报出**位置**，是否构成可执行断言由人判读。
//!   报表末尾会显式重复这一条。
//!
//! # 已知限制（如实声明，不假装没有）
//!
//! - 注释判定是**逐行**的：`//` 之后到行尾算注释，跨行 `/* … */` 用一个跨行状态位跟踪。
//!   **字符串字面量里的 `//`（例如 URL）会被误判为注释起点** —— 这会让本该算「代码」的命中
//!   掉进注释桶。本模块宁可少报分子也不错报分子，故不为此加启发式。
//! - 只扫描 `.rs` 与 `.toml`；`build.rs` 计入实现层（它不是测试文件）。
//! - **测试层的判定有两条来源**：路径（`tests/` 目录或 `tests.rs` 文件名）与**顶格 `#[cfg(test)]`
//!   区域**。后者只认整行恰好等于该属性、且一旦进入就持续到文件末尾（见 [`cfg_test_flags`]）。
//!   若某文件在顶格 `#[cfg(test)]` 之后又出现顶格的非测试项，那些行会被误判为测试层 ——
//!   方向是**少报实现分子**，不会造假实现覆盖。
//! - **本工具自身的实现目录被排除**（见 [`EXCLUDED_PREFIXES`]）：它的单测夹具与文档示例里必然出现
//!   形如 `GVPE-FR-001` 的字符串，否则无法测试抽取逻辑；不排除就会把自己造成的命中算进分子。
//!   这是本模块**第一次实测时真的发生过的假覆盖**（实现层一度报 3/20，全部来自本文件）。

#![allow(clippy::doc_markdown)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

/// 需求 ID 允许的类别前缀。
pub const REQUIREMENT_PREFIXES: [&str; 6] = ["FR", "NFR", "GPH", "VEC", "PERF", "LIC"];

/// 需求 ID 全集所在文档（相对仓库根，用 `/` 分隔）。
pub const REQUIREMENTS_DOC: &str = "docs/00_foundation/01_requirements.md";

/// 本模块默认扫描的代码根。
///
/// 与 [`crate::Config::code_roots`] **刻意不同**：后者只含 `crates`（门禁扫描用），而需求覆盖率
/// 必须把 `tools/` 下的测试（例如 `tools/gvpe-trace/tests/ac02_sim_crates.rs`）算进测试层，
/// 否则会漏报已有的可执行锚点。
pub const DEFAULT_CODE_ROOTS: [&str; 2] = ["crates", "tools"];

/// 扫描时**排除**的相对路径前缀。
///
/// 目前只有本工具自身的实现目录 `tools/gvpe-trace/src/`。理由（必须如实声明，不能默默排除）：
/// 本模块的单测夹具与文档示例里**必然**出现形如 `GVPE-FR-001` 的字符串，否则无法测试抽取逻辑；
/// 这些字符串**不是产品需求的证据**。若不排除，本工具会把自己造成的命中算进「实现」与「测试」
/// 的分子 —— 也就是 §12.35 第 3 条要防的假覆盖。
///
/// `tools/gvpe-trace/tests/` **不排除**：那里的集成测试（`ac02_sim_crates.rs` /
/// `ac04_ontology_review.rs`）是对产品需求的真实可执行锚点。
pub const EXCLUDED_PREFIXES: [&str; 1] = ["tools/gvpe-trace/src/"];

/// 一条命中落在哪一层、哪一桶。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Bucket {
    /// 设计文档（`docs/` 现行文档，排除 `archive/` 与需求文档自身）。
    Design,
    /// 非测试 `.rs` 的**非注释**行。
    ImplementationCode,
    /// 非测试 `.rs` 的**注释**行。
    ImplementationComment,
    /// 测试 `.rs` 的**非注释**行。
    TestCode,
    /// 测试 `.rs` 的**注释**行。
    TestComment,
    /// `.toml` 包元数据 —— 永不计入分子。
    Metadata,
}

impl Bucket {
    /// 报表里用的中文标签。
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Design => "设计",
            Self::ImplementationCode => "实现·代码",
            Self::ImplementationComment => "实现·注释",
            Self::TestCode => "测试·代码",
            Self::TestComment => "测试·注释",
            Self::Metadata => "元数据",
        }
    }

    /// 该桶是否计入对应层的分子（§12.35 第 3 条：只有代码桶算）。
    #[must_use]
    pub const fn counts_as_coverage(self) -> bool {
        matches!(
            self,
            Self::Design | Self::ImplementationCode | Self::TestCode
        )
    }
}

/// 一条需求 ID 的一次出现。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// 落在哪一桶。
    pub bucket: Bucket,
    /// 相对仓库根的路径（`/` 分隔）。
    pub path: String,
    /// 行号（1 起）。
    pub line: usize,
}

/// 单条需求的盘点结果。
#[derive(Debug, Clone, Default)]
pub struct RequirementRow {
    /// 需求 ID。
    pub id: String,
    /// 该 ID 的全部命中，按（桶, 路径, 行号）排序。
    pub hits: Vec<Hit>,
}

impl RequirementRow {
    /// 某一桶的命中数。
    #[must_use]
    pub fn count(&self, bucket: Bucket) -> usize {
        self.hits.iter().filter(|hit| hit.bucket == bucket).count()
    }
}

/// 一次完整盘点的产物。
#[derive(Debug, Clone, Default)]
pub struct Coverage {
    /// 需求全集的逐条结果，按 ID 排序；**零命中的需求也在内**。
    pub rows: Vec<RequirementRow>,
    /// 出现在仓库里、但**不在需求全集**中的 ID（多半是笔误或已删除的需求）。
    pub unknown_ids: Vec<String>,
    /// 实际扫描的文件数。
    pub scanned_files: usize,
}

/// 从一段文本里抽取需求 ID（不去重，保持出现顺序）。
///
/// 只认 `GVPE-<前缀>-<三位数字>`，且第四位不得仍是数字（避免把 `GVPE-FR-0001` 误当 `GVPE-FR-000`）。
#[must_use]
pub fn extract_ids(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = 0usize;
    while let Some(offset) = text[cursor..].find("GVPE-") {
        let start = cursor + offset;
        let rest = &text[start + 5..];
        for prefix in REQUIREMENT_PREFIXES {
            let Some(after_prefix) = rest.strip_prefix(prefix) else {
                continue;
            };
            let Some(digits) = after_prefix.strip_prefix('-') else {
                continue;
            };
            let bytes = digits.as_bytes();
            if bytes.len() < 3 || !bytes[..3].iter().all(u8::is_ascii_digit) {
                continue;
            }
            if bytes.get(3).is_some_and(u8::is_ascii_digit) {
                continue;
            }
            out.push(format!("GVPE-{prefix}-{}", &digits[..3]));
        }
        cursor = start + 5;
    }
    out
}

/// 逐行判定「该行是否含非注释代码」，同时跨行跟踪 `/* … */`。
///
/// 返回值与 `content.lines()` 一一对应。
#[must_use]
pub fn code_line_flags(content: &str) -> Vec<bool> {
    let mut in_block = false;
    content
        .lines()
        .map(|line| line_has_code(line, &mut in_block))
        .collect()
}

fn line_has_code(line: &str, in_block: &mut bool) -> bool {
    let mut has_code = false;
    let mut index = 0usize;
    while index < line.len() {
        let rest = &line[index..];
        if *in_block {
            match rest.find("*/") {
                Some(end) => {
                    *in_block = false;
                    index += end + 2;
                }
                None => return has_code,
            }
            continue;
        }
        if rest.starts_with("//") {
            return has_code;
        }
        if rest.starts_with("/*") {
            *in_block = true;
            index += 2;
            continue;
        }
        let Some(character) = rest.chars().next() else {
            break;
        };
        if !character.is_whitespace() {
            has_code = true;
        }
        index += character.len_utf8();
    }
    has_code
}

/// 递归收集目录下的文件（跳过 `target/` 与以 `.` 开头的目录），结果排序以便逐字节复现。
fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    entries.sort();
    for path in entries {
        let name = path
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_default();
        if path.is_dir() {
            if name == "target" || name.starts_with('.') {
                continue;
            }
            walk(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

fn relative_slash(repo_root: &Path, path: &Path) -> String {
    path.strip_prefix(repo_root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// 判定一个 `.rs` 相对路径是否属于测试层。
#[must_use]
pub fn is_test_path(relative: &str) -> bool {
    relative.split('/').any(|part| part == "tests")
        || relative.rsplit('/').next() == Some("tests.rs")
}

/// 逐行判定该行是否位于顶层 `#[cfg(test)]` 区域。
///
/// 只认**顶格**的 `#[cfg(test)]`（整行恰好等于该属性），且一旦进入就持续到文件末尾。
/// 本仓的写法是 `#[cfg(test)] mod tests { … }` 放在文件末尾，故这个近似成立。
///
/// **已知限制**：若某文件在顶格 `#[cfg(test)]` 之后又出现顶格的非测试项，那些行会被误判为测试层。
/// 本模块宁可把实现误报成测试（少报实现分子），也不反过来造假实现覆盖。
#[must_use]
pub fn cfg_test_flags(content: &str) -> Vec<bool> {
    let mut in_test = false;
    content
        .lines()
        .map(|line| {
            if !in_test && line == "#[cfg(test)]" {
                in_test = true;
            }
            in_test
        })
        .collect()
}

/// 判定一个相对路径是否被 [`EXCLUDED_PREFIXES`] 排除。
#[must_use]
pub fn is_excluded(relative: &str) -> bool {
    EXCLUDED_PREFIXES
        .iter()
        .any(|prefix| relative.starts_with(prefix))
}

/// 把一条需求 ID 的出现记进对应桶；不在需求全集里的 ID 另存到 `unknown`。
struct Recorder<'a> {
    universe: &'a BTreeSet<String>,
    rows: &'a mut BTreeMap<String, Vec<Hit>>,
    unknown: &'a mut BTreeSet<String>,
}

impl Recorder<'_> {
    fn record(&mut self, bucket: Bucket, relative: &str, line: usize, ids: &[String]) {
        for id in ids {
            if self.universe.contains(id) {
                self.rows.entry(id.clone()).or_default().push(Hit {
                    bucket,
                    path: relative.to_string(),
                    line,
                });
            } else {
                self.unknown.insert(id.clone());
            }
        }
    }
}

/// 扫描设计层：`docs/` 现行文档，排除 `archive/` 与需求文档自身。返回扫描的文件数。
fn scan_design(repo_root: &Path, recorder: &mut Recorder<'_>) -> std::io::Result<usize> {
    let docs_dir = repo_root.join("docs");
    if !docs_dir.is_dir() {
        return Ok(0);
    }
    let mut files = Vec::new();
    walk(&docs_dir, &mut files)?;
    let mut scanned = 0usize;
    for path in files {
        if path.extension().is_none_or(|value| value != "md") {
            continue;
        }
        let relative = relative_slash(repo_root, &path);
        if relative.split('/').any(|part| part == "archive") || relative == REQUIREMENTS_DOC {
            continue;
        }
        scanned += 1;
        let content = fs::read_to_string(&path)?;
        for (index, line) in content.lines().enumerate() {
            let ids = extract_ids(line);
            if !ids.is_empty() {
                recorder.record(Bucket::Design, &relative, index + 1, &ids);
            }
        }
    }
    Ok(scanned)
}

/// 扫描一个代码根下的实现 / 测试 / 元数据三层。返回扫描的文件数。
fn scan_code_root(
    repo_root: &Path,
    root: &str,
    recorder: &mut Recorder<'_>,
) -> std::io::Result<usize> {
    let root_dir = repo_root.join(root);
    if !root_dir.is_dir() {
        return Ok(0);
    }
    let mut files = Vec::new();
    walk(&root_dir, &mut files)?;
    let mut scanned = 0usize;
    for path in files {
        let extension = path
            .extension()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_default();
        let relative = relative_slash(repo_root, &path);
        if is_excluded(&relative) {
            continue;
        }
        if extension == "toml" {
            scanned += 1;
            let content = fs::read_to_string(&path)?;
            for (index, line) in content.lines().enumerate() {
                let ids = extract_ids(line);
                if !ids.is_empty() {
                    recorder.record(Bucket::Metadata, &relative, index + 1, &ids);
                }
            }
            continue;
        }
        if extension != "rs" {
            continue;
        }
        scanned += 1;
        let content = fs::read_to_string(&path)?;
        let flags = code_line_flags(&content);
        let cfg_test = cfg_test_flags(&content);
        let path_is_test = is_test_path(&relative);
        for (index, line) in content.lines().enumerate() {
            let ids = extract_ids(line);
            if ids.is_empty() {
                continue;
            }
            let has_code = flags.get(index).copied().unwrap_or(false);
            let is_test = path_is_test || cfg_test.get(index).copied().unwrap_or(false);
            let bucket = match (is_test, has_code) {
                (true, true) => Bucket::TestCode,
                (true, false) => Bucket::TestComment,
                (false, true) => Bucket::ImplementationCode,
                (false, false) => Bucket::ImplementationComment,
            };
            recorder.record(bucket, &relative, index + 1, &ids);
        }
    }
    Ok(scanned)
}

/// 盘点整个仓库的需求 ID 三层覆盖。
///
/// # Errors
///
/// 读取目录或文件失败时返回 `io::Error`。
pub fn collect(repo_root: &Path, code_roots: &[&str]) -> std::io::Result<Coverage> {
    let requirements_path = repo_root.join(REQUIREMENTS_DOC);
    let universe: BTreeSet<String> = if requirements_path.is_file() {
        extract_ids(&fs::read_to_string(&requirements_path)?)
            .into_iter()
            .collect()
    } else {
        BTreeSet::new()
    };

    let mut rows: BTreeMap<String, Vec<Hit>> = BTreeMap::new();
    let mut unknown: BTreeSet<String> = BTreeSet::new();
    let mut scanned_files = 0usize;
    {
        let mut recorder = Recorder {
            universe: &universe,
            rows: &mut rows,
            unknown: &mut unknown,
        };
        scanned_files += scan_design(repo_root, &mut recorder)?;
        for root in code_roots {
            scanned_files += scan_code_root(repo_root, root, &mut recorder)?;
        }
    }

    let mut out_rows: Vec<RequirementRow> = universe
        .iter()
        .map(|id| {
            let mut hits = rows.remove(id).unwrap_or_default();
            hits.sort_by(|left, right| {
                (left.bucket, &left.path, left.line).cmp(&(right.bucket, &right.path, right.line))
            });
            RequirementRow {
                id: id.clone(),
                hits,
            }
        })
        .collect();
    out_rows.sort_by(|left, right| left.id.cmp(&right.id));

    Ok(Coverage {
        rows: out_rows,
        unknown_ids: unknown.into_iter().collect(),
        scanned_files,
    })
}

/// 把盘点结果渲染成 Markdown（**只读报表**，不写任何文件）。
#[must_use]
pub fn render_markdown(coverage: &Coverage) -> String {
    let mut out = String::new();
    out.push_str("| 需求 ID | 设计 | 实现·代码 | 实现·注释 | 测试·代码 | 测试·注释 | 元数据 |\n");
    out.push_str("|---|---|---|---|---|---|---|\n");

    let mut design_covered = 0usize;
    let mut implementation_covered = 0usize;
    let mut test_covered = 0usize;
    for row in &coverage.rows {
        let design = row.count(Bucket::Design);
        let implementation_code = row.count(Bucket::ImplementationCode);
        let test_code = row.count(Bucket::TestCode);
        if design > 0 {
            design_covered += 1;
        }
        if implementation_code > 0 {
            implementation_covered += 1;
        }
        if test_code > 0 {
            test_covered += 1;
        }
        let _ = writeln!(
            out,
            "| `{}` | {} | {} | {} | {} | {} | {} |",
            row.id,
            design,
            implementation_code,
            row.count(Bucket::ImplementationComment),
            test_code,
            row.count(Bucket::TestComment),
            row.count(Bucket::Metadata),
        );
    }

    let total = coverage.rows.len();
    let _ = writeln!(out);
    let _ = writeln!(out, "三层覆盖率（**分子只认代码桶**）：");
    let _ = writeln!(
        out,
        "- 需求 → 设计：{design_covered} / {total}（{}%）",
        percentage(design_covered, total)
    );
    let _ = writeln!(
        out,
        "- 需求 → 实现：{implementation_covered} / {total}（{}%）",
        percentage(implementation_covered, total)
    );
    let _ = writeln!(
        out,
        "- 需求 → 测试：{test_covered} / {total}（{}%）",
        percentage(test_covered, total)
    );

    let code_hits: Vec<(&str, &Hit)> = coverage
        .rows
        .iter()
        .flat_map(|row| row.hits.iter().map(move |hit| (row.id.as_str(), hit)))
        .filter(|(_, hit)| matches!(hit.bucket, Bucket::ImplementationCode | Bucket::TestCode))
        .collect();
    let _ = writeln!(out);
    let _ = writeln!(out, "代码桶命中明细（{} 条）：", code_hits.len());
    for (id, hit) in code_hits {
        let _ = writeln!(
            out,
            "- `{id}` — {} — `{}:{}`",
            hit.bucket.label(),
            hit.path,
            hit.line
        );
    }

    if !coverage.unknown_ids.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "**不在需求全集里的 ID**（{} 个，多半是笔误或已删除的需求）：",
            coverage.unknown_ids.len()
        );
        for id in &coverage.unknown_ids {
            let _ = writeln!(out, "- `{id}`");
        }
    }

    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "扫描文件 {} 个。注意：**代码里出现需求 ID ≠ 该需求已被验证** —— 是否构成可执行断言需人工判读。",
        coverage.scanned_files
    );
    out
}

fn percentage(part: usize, total: usize) -> String {
    if total == 0 {
        return "—".to_string();
    }
    let value = part as f64 * 100.0 / total as f64;
    format!("{value:.0}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_ids_accepts_every_prefix_and_rejects_lookalikes() {
        let text = "GVPE-FR-001 GVPE-NFR-004 GVPE-GPH-003 GVPE-VEC-002 GVPE-PERF-001 GVPE-LIC-001";
        let ids = extract_ids(text);
        assert_eq!(ids.len(), 6, "六个前缀都必须被识别：{ids:?}");
        assert_eq!(ids[0], "GVPE-FR-001");
        assert_eq!(ids[5], "GVPE-LIC-001");
    }

    #[test]
    fn extract_ids_rejects_non_requirement_identifiers() {
        for text in [
            "GVPE-DOC-26",
            "GVPE-ONT-001",
            "GVPE-FR-12",
            "GVPE-FR-0001",
            "GVPE-FR-abc",
            "GVPE-FRX-001",
        ] {
            assert!(extract_ids(text).is_empty(), "`{text}` 不应被当成需求 ID");
        }
    }

    #[test]
    fn code_line_flags_separate_comments_from_code() {
        let content = "let a = 1; // GVPE-FR-001\n// GVPE-FR-002\n/// GVPE-FR-003\n//! GVPE-FR-004\nassert!(true, \"GVPE-FR-005\");";
        let flags = code_line_flags(content);
        assert_eq!(flags, vec![true, false, false, false, true]);
    }

    #[test]
    fn code_line_flags_track_block_comments_across_lines() {
        let content = "/* GVPE-FR-001\n   GVPE-FR-002 */ let a = 1; // GVPE-FR-003\nlet b = 2;";
        let flags = code_line_flags(content);
        assert_eq!(
            flags,
            vec![false, true, true],
            "块注释内的行不算代码；块注释结束后同一行的代码算代码"
        );
    }

    #[test]
    fn is_test_path_recognises_both_test_layouts() {
        assert!(is_test_path(
            "crates/gvpe-collision/tests/narrow_phase_regression.rs"
        ));
        assert!(is_test_path("crates/gvpe-collision/src/tests.rs"));
        assert!(!is_test_path("crates/gvpe-collision/src/narrow_phase.rs"));
    }

    #[test]
    fn cfg_test_flags_switch_only_on_a_top_level_attribute() {
        let content = "pub fn a() {}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn b() {}\n}";
        let flags = cfg_test_flags(content);
        assert_eq!(
            flags,
            vec![false, true, true, true, true, true],
            "顶格 `#[cfg(test)]` 之后整段（含收尾的 `}}`）属测试层"
        );

        let indented = "fn a() {\n    #[cfg(test)]\n    let x = 1;\n}";
        assert_eq!(
            cfg_test_flags(indented),
            vec![false, false, false, false],
            "缩进的 `#[cfg(test)]` 不是顶层区域起点，不应切换"
        );
    }

    #[test]
    fn is_excluded_only_drops_the_tools_own_source() {
        assert!(is_excluded("tools/gvpe-trace/src/req_coverage.rs"));
        assert!(!is_excluded("tools/gvpe-trace/tests/ac02_sim_crates.rs"));
        assert!(!is_excluded("crates/gvpe-ffi/src/lib.rs"));
    }

    #[test]
    fn percentage_handles_empty_universe() {
        assert_eq!(percentage(0, 0), "—");
        assert_eq!(percentage(1, 4), "25");
    }

    #[test]
    fn bucket_coverage_rule_excludes_comments_and_metadata() {
        assert!(Bucket::Design.counts_as_coverage());
        assert!(Bucket::ImplementationCode.counts_as_coverage());
        assert!(Bucket::TestCode.counts_as_coverage());
        assert!(!Bucket::ImplementationComment.counts_as_coverage());
        assert!(!Bucket::TestComment.counts_as_coverage());
        assert!(!Bucket::Metadata.counts_as_coverage());
    }

    #[test]
    fn render_reports_all_three_layers_and_the_disclaimer() {
        let coverage = Coverage {
            rows: vec![
                RequirementRow {
                    id: "GVPE-FR-001".to_string(),
                    hits: vec![Hit {
                        bucket: Bucket::TestCode,
                        path: "crates/x/tests/y.rs".to_string(),
                        line: 7,
                    }],
                },
                RequirementRow {
                    id: "GVPE-FR-002".to_string(),
                    hits: vec![Hit {
                        bucket: Bucket::ImplementationComment,
                        path: "crates/x/src/lib.rs".to_string(),
                        line: 3,
                    }],
                },
            ],
            unknown_ids: vec!["GVPE-FR-999".to_string()],
            scanned_files: 2,
        };
        let rendered = render_markdown(&coverage);
        assert!(rendered.contains("需求 → 设计：0 / 2"));
        assert!(rendered.contains("需求 → 实现：0 / 2"));
        assert!(
            rendered.contains("需求 → 测试：1 / 2"),
            "只有代码桶计入分子：{rendered}"
        );
        assert!(rendered.contains("GVPE-FR-999"));
        assert!(rendered.contains("代码里出现需求 ID ≠ 该需求已被验证"));
    }
}
