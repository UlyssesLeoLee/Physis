//! 报告渲染：5D 追踪矩阵（Markdown / JSON）与控制台摘要。

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use crate::model::{slash_path, Origin, Reference, Rule, Severity};
use crate::Analysis;

/// 渲染控制台摘要。
#[must_use]
pub fn render_summary(analysis: &Analysis) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "GVPE 5D 追踪门禁");
    let _ = writeln!(out, "仓库根：{}", analysis.repo_root.display());
    let _ = writeln!(
        out,
        "设计文档：现行 {} 份 / 归档 {} 份（编号去重后：{} / {}）",
        analysis.index.current_entries().len(),
        analysis.index.archive_entries().len(),
        analysis.index.current_id_count(),
        analysis.index.archive_ids().count()
    );
    let _ = writeln!(
        out,
        "引用：代码 {} 处 / 文档 {} 处",
        analysis.scan.code.len(),
        analysis.scan.doc.len()
    );
    let _ = writeln!(out);
    let _ = writeln!(out, "{:<6} {:<26} {:>5}  说明", "规则", "名称", "命中");
    for rule in Rule::all() {
        let count = analysis.findings.iter().filter(|f| f.rule == rule).count();
        let _ = writeln!(
            out,
            "{:<6} {:<26} {:>5}  {}",
            rule.code(),
            rule.name(),
            count,
            rule.describe()
        );
    }
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "合计：{} error / {} warning",
        analysis.error_count(),
        analysis.warning_count()
    );
    out
}

/// 渲染完整的 Markdown 追踪矩阵报告。
///
/// 函数较长是因为报告本身就是长文档；拆开反而让渲染顺序更难读。
#[allow(clippy::too_many_lines)]
#[must_use]
pub fn render_markdown(analysis: &Analysis) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# GVPE 5D 追踪矩阵");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "> 本文件由 `gvpe-trace` 工具生成（`cargo run -p gvpe-trace -- report`）。"
    );
    let _ = writeln!(
        out,
        "> **不要手工编辑** —— 手改会在下一次生成时被覆盖，且覆盖后无痕迹。"
    );
    let _ = writeln!(out);

    // ---- 概览 ----
    let _ = writeln!(out, "## 1. 概览");
    let _ = writeln!(out);
    let _ = writeln!(out, "| 指标 | 数值 |");
    let _ = writeln!(out, "|---|---|");
    let _ = writeln!(
        out,
        "| 现行设计文档（份） | {} |",
        analysis.index.current_entries().len()
    );
    let _ = writeln!(
        out,
        "| 现行文档编号（去重） | {} |",
        analysis.index.current_id_count()
    );
    let _ = writeln!(
        out,
        "| 归档设计文档（份） | {} |",
        analysis.index.archive_entries().len()
    );
    let _ = writeln!(out, "| 代码侧引用（处） | {} |", analysis.scan.code.len());
    let _ = writeln!(out, "| 文档侧引用（处） | {} |", analysis.scan.doc.len());
    let _ = writeln!(
        out,
        "| error / warning | {} / {} |",
        analysis.error_count(),
        analysis.warning_count()
    );
    let _ = writeln!(out);

    // ---- 规则命中 ----
    let _ = writeln!(out, "## 2. 规则命中统计");
    let _ = writeln!(out);
    let _ = writeln!(out, "| 规则 | 名称 | 级别 | 命中 | 说明 |");
    let _ = writeln!(out, "|---|---|---|---|---|");
    for rule in Rule::all() {
        let count = analysis.findings.iter().filter(|f| f.rule == rule).count();
        let _ = writeln!(
            out,
            "| {} | `{}` | {} | {} | {} |",
            rule.code(),
            rule.name(),
            rule.severity(),
            count,
            rule.describe()
        );
    }
    let _ = writeln!(out);

    // ---- 发现明细 ----
    let _ = writeln!(out, "## 3. 发现明细");
    let _ = writeln!(out);
    if analysis.findings.is_empty() {
        let _ = writeln!(out, "无发现。");
    } else {
        for rule in Rule::all() {
            let findings: Vec<_> = analysis
                .findings
                .iter()
                .filter(|f| f.rule == rule)
                .collect();
            if findings.is_empty() {
                continue;
            }
            let _ = writeln!(out, "### {} `{}`", rule.code(), rule.name());
            let _ = writeln!(out);
            for finding in findings {
                let _ = writeln!(out, "- **{}**", finding.message);
                for location in &finding.locations {
                    let _ = writeln!(out, "  - `{location}`");
                }
            }
            let _ = writeln!(out);
        }
    }

    // ---- 正向矩阵：文档 → 谁引用了它 ----
    let _ = writeln!(out, "## 4. 正向矩阵：设计文档 → 引用方");
    let _ = writeln!(out);
    let _ = writeln!(out, "| 编号 | 文档 | 标题 | 代码引用 | 文档引用 | 状态 |");
    let _ = writeln!(out, "|---|---|---|---|---|---|");
    let mut code_refs: BTreeMap<u32, Vec<&Reference>> = BTreeMap::new();
    let mut doc_refs: BTreeMap<u32, Vec<&Reference>> = BTreeMap::new();
    for reference in &analysis.scan.code {
        code_refs
            .entry(reference.doc_id)
            .or_default()
            .push(reference);
    }
    for reference in &analysis.scan.doc {
        doc_refs
            .entry(reference.doc_id)
            .or_default()
            .push(reference);
    }
    for entry in analysis.index.current_entries() {
        let code = code_refs.get(&entry.id).map_or(0, Vec::len);
        let doc = doc_refs.get(&entry.id).map_or(0, Vec::len);
        let state = if code > 0 {
            "已连通"
        } else if doc > 0 {
            "仅文档互引"
        } else {
            "孤立"
        };
        let _ = writeln!(
            out,
            "| GVPE-DOC-{:02} | `{}` | {} | {} | {} | {} |",
            entry.id,
            // 生成物里的路径必须平台无关（见 `model::slash_path`）。
            slash_path(&entry.path),
            escape_pipes(&entry.title),
            code,
            doc,
            state
        );
    }
    let _ = writeln!(out);

    // ---- 反向矩阵：代码文件 → 引用了哪些文档 ----
    let _ = writeln!(out, "## 5. 反向矩阵：实现文件 → 引用的设计文档");
    let _ = writeln!(out);
    let mut by_file: BTreeMap<String, Vec<&Reference>> = BTreeMap::new();
    for reference in &analysis.scan.code {
        by_file
            .entry(reference.file.to_string_lossy().replace('\\', "/"))
            .or_default()
            .push(reference);
    }
    let _ = writeln!(out, "| 实现文件 | 引用的文档编号 | 引用次数 |");
    let _ = writeln!(out, "|---|---|---|");
    for (file, refs) in &by_file {
        let mut ids: Vec<String> = refs
            .iter()
            .map(|r| format!("GVPE-DOC-{:02}", r.doc_id))
            .collect();
        ids.sort();
        ids.dedup();
        let _ = writeln!(out, "| `{}` | {} | {} |", file, ids.join(", "), refs.len());
    }
    let _ = writeln!(out);

    // ---- 章节锚点覆盖 ----
    let _ = writeln!(out, "## 6. 章节锚点覆盖");
    let _ = writeln!(out);
    let anchored = analysis
        .scan
        .all()
        .iter()
        .filter(|r| !r.sections.is_empty())
        .count();
    let total = analysis.scan.all().len();
    let _ = writeln!(
        out,
        "带 `§` 章节锚点的引用：{anchored} / {total}（{:.1}%）",
        if total == 0 {
            0.0
        } else {
            anchored as f64 * 100.0 / total as f64
        }
    );
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "带链接目标的引用：{} / {total}",
        analysis
            .scan
            .all()
            .iter()
            .filter(|r| r.link.is_some())
            .count()
    );
    let _ = writeln!(out);

    out
}

/// 把仓库根相对的文档路径转成**相对于 `docs/`** 的链接目标。
///
/// 文档索引 `docs/README.md` 里的链接按**本文件所在目录**解析，因此
/// `docs/00_foundation/00_vision.md` 必须写成 `00_foundation/00_vision.md`。
///
/// 不在 `docs/` 下的路径（如根级文档）原样返回 —— 它们在 `docs/` 下的相对
/// 路径就是文件名本身，而 `docs/xxx.md` 形式的路径会被原样保留（指向
/// `docs/docs/...`，这类路径本身就该由 T9 / 断链规则报出来）。
fn index_relative_link(path: &Path) -> String {
    let full = slash_path(path);
    full.strip_prefix("docs/")
        .map_or_else(|| full.clone(), ToString::to_string)
}

/// 渲染 `docs/README.md` 文档索引（按分类目录分组）。
///
/// 这是设计文档的**入口**：读者从这里找到该读哪份文档，以及该文档
/// 与实现代码的连接情况。
#[must_use]
pub fn render_index(analysis: &Analysis) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# GVPE 设计文档索引");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "> 本文件由 `gvpe-trace` 生成（`cargo run -p gvpe-trace -- index`）。"
    );
    let _ = writeln!(
        out,
        "> **不要手工编辑** —— 手改会在下一次生成时被覆盖，且覆盖后无痕迹。"
    );
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "设计文档按 `GVPE-DOC-<编号>` 标识，编号即文件名的数字前缀。\
         代码在文档注释里用该编号回指设计依据 —— 这条链由 `gvpe-trace` \
         门禁机检（见 `docs/07_traceability/TRACEABILITY.md`）。"
    );
    let _ = writeln!(out);

    let mut code_counts: BTreeMap<u32, usize> = BTreeMap::new();
    for reference in &analysis.scan.code {
        *code_counts.entry(reference.doc_id).or_default() += 1;
    }

    // 按分类目录分组。
    let mut groups: BTreeMap<String, Vec<&crate::model::DocEntry>> = BTreeMap::new();
    for entry in analysis.index.current_entries() {
        let text = entry.path.to_string_lossy().replace('\\', "/");
        let group = text.split('/').nth(1).unwrap_or("(根)").to_string();
        groups.entry(group).or_default().push(entry);
    }

    for (group, mut entries) in groups {
        let _ = writeln!(out, "## `docs/{group}/`");
        let _ = writeln!(out);
        let _ = writeln!(out, "| 编号 | 文档 | 标题 | 代码引用 |");
        let _ = writeln!(out, "|---|---|---|---|");
        entries.sort_by_key(|e| e.id);
        for entry in entries {
            let count = code_counts.get(&entry.id).copied().unwrap_or(0);
            // 「未被代码引用」的标记只对**设计语料**有意义（与规则 T6 同口径）：
            // 流程 / 模板类文档本就不该被代码引用，标出来只是噪声。
            let marker = if count == 0 && crate::rules::is_design_corpus(&entry.path) {
                " ⚠ 未被代码引用"
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "| GVPE-DOC-{:02} | [`{}`]({}) | {}{} | {} |",
                entry.id,
                entry
                    .path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(""),
                // 链接目标必须**相对于本文件所在目录**解析。
                //
                // 本索引的入库位置是 `docs/README.md`，所以链接基准是 `docs/`：
                // `docs/00_foundation/00_vision.md` 要写成
                // `00_foundation/00_vision.md`。写成仓库根相对的形式会被解析成
                // `docs/docs/00_foundation/00_vision.md` —— **每个链接都是死链**
                // （实测 66 / 66 全断，见 2026-12-03 对抗审查 F-2）。
                //
                // 基准固定为 `docs/` 而不随 `--out` 变化：CI 把生成物写到
                // `/tmp/README.md` 再与入库版 diff，内容必须与输出路径无关。
                index_relative_link(&entry.path),
                escape_pipes(&entry.title),
                marker,
                count
            );
        }
        let _ = writeln!(out);
    }

    let _ = writeln!(out, "## 相关产物");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "- 追踪矩阵（机器生成）：[`docs/07_traceability/TRACEABILITY.md`](07_traceability/TRACEABILITY.md)"
    );
    let _ = writeln!(out);
    out
}

/// 渲染 JSON 追踪矩阵。
#[must_use]
pub fn render_json(analysis: &Analysis) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{{");
    let _ = writeln!(out, "  \"schema\": \"gvpe-trace/1\",");
    let _ = writeln!(out, "  \"summary\": {{");
    let _ = writeln!(
        out,
        "    \"current_docs\": {},",
        analysis.index.current_entries().len()
    );
    let _ = writeln!(
        out,
        "    \"current_ids\": {},",
        analysis.index.current_id_count()
    );
    let _ = writeln!(
        out,
        "    \"archive_docs\": {},",
        analysis.index.archive_entries().len()
    );
    let _ = writeln!(out, "    \"code_refs\": {},", analysis.scan.code.len());
    let _ = writeln!(out, "    \"doc_refs\": {},", analysis.scan.doc.len());
    let _ = writeln!(out, "    \"errors\": {},", analysis.error_count());
    let _ = writeln!(out, "    \"warnings\": {}", analysis.warning_count());
    let _ = writeln!(out, "  }},");

    let _ = writeln!(out, "  \"findings\": [");
    for (i, finding) in analysis.findings.iter().enumerate() {
        let _ = writeln!(out, "    {{");
        let _ = writeln!(out, "      \"rule\": \"{}\",", finding.rule.code());
        let _ = writeln!(out, "      \"name\": \"{}\",", finding.rule.name());
        let _ = writeln!(out, "      \"severity\": \"{}\",", finding.severity);
        let _ = writeln!(out, "      \"message\": {},", json_string(&finding.message));
        let _ = writeln!(out, "      \"locations\": [");
        for (j, location) in finding.locations.iter().enumerate() {
            let comma = if j + 1 == finding.locations.len() {
                ""
            } else {
                ","
            };
            let _ = writeln!(
                out,
                "        {{ \"file\": {}, \"line\": {} }}{comma}",
                json_string(&location.file.to_string_lossy().replace('\\', "/")),
                location.line
            );
        }
        let _ = writeln!(out, "      ]");
        let comma = if i + 1 == analysis.findings.len() {
            ""
        } else {
            ","
        };
        let _ = writeln!(out, "    }}{comma}");
    }
    let _ = writeln!(out, "  ],");

    let _ = writeln!(out, "  \"documents\": [");
    for (i, entry) in analysis.index.current_entries().iter().enumerate() {
        let comma = if i + 1 == analysis.index.current_entries().len() {
            ""
        } else {
            ","
        };
        let _ = writeln!(out, "    {{");
        let _ = writeln!(out, "      \"id\": {},", entry.id);
        let _ = writeln!(
            out,
            "      \"path\": {},",
            json_string(&entry.path.to_string_lossy().replace('\\', "/"))
        );
        let _ = writeln!(out, "      \"title\": {},", json_string(&entry.title));
        let _ = writeln!(
            out,
            "      \"sections\": [{}]",
            entry
                .sections
                .iter()
                .map(|s| json_string(s))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let _ = writeln!(out, "    }}{comma}");
    }
    let _ = writeln!(out, "  ]");
    let _ = writeln!(out, "}}");
    out
}

/// 引用来源类别的可读名。
#[must_use]
pub const fn origin_name(origin: Origin) -> &'static str {
    match origin {
        Origin::Code => "code",
        Origin::Doc => "doc",
    }
}

/// 严重级别的可读名。
#[must_use]
pub const fn severity_name(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    }
}

/// 转义 Markdown 表格里的竖线（`known_gaps` 的审计表同样需要）。
pub(crate) fn escape_pipes(text: &str) -> String {
    text.replace('|', "\\|")
}

/// 生成 JSON 字符串字面量。
fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// 报告的默认输出路径（相对仓库根）。
#[must_use]
pub fn default_report_path(repo_root: &Path) -> std::path::PathBuf {
    repo_root.join("docs/07_traceability/TRACEABILITY.md")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_string_escapes_control_chars() {
        assert_eq!(json_string("a\"b\\c"), "\"a\\\"b\\\\c\"");
        assert_eq!(json_string("a\nb"), "\"a\\nb\"");
    }

    #[test]
    fn escape_pipes_protects_table_cells() {
        assert_eq!(escape_pipes("a|b"), "a\\|b");
    }
}
