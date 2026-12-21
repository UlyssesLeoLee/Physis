//! 数据模型：设计文档索引、代码侧引用、审计发现。
//!
//! 本模块只放**纯数据**（不含文件 IO、不含规则判定），便于规则层与渲染层
//! 各自独立测试。

use std::fmt;
use std::path::{Path, PathBuf};

/// 把路径渲染成**平台无关**的 POSIX 形式（统一用 `/` 分隔）。
///
/// # 为什么不能直接用 `Path::display()`
///
/// 生成物（`docs/07_traceability/TRACEABILITY.md` 与 `docs/README.md`）是
/// **入库**的，并且 CI 会**在 Linux runner 上重新生成一遍再 diff**
/// （见 `.github/workflows/ci.yml` 的「5D 追踪闭环门禁」步骤）。
///
/// `Path::display()` 用的是**构建平台的原生分隔符**：Windows 上是 `\`，
/// Linux 上是 `/`。于是「Windows 上生成并提交」的那一份，与「CI 在 Linux 上
/// 重新生成」的那一份**逐行不同** —— diff 必然失败，而失败原因与代码
/// 正确性毫无关系：只是分隔符。
///
/// 实测事故（2026-12-03 对抗审查）：入库的追踪矩阵里有 **145 行**带反斜杠，
/// 在 `ubuntu-latest` 上重新生成后这 145 行全部不一致 ⇒ 门禁**每次运行都红**。
///
/// 因此：**凡是会进入生成物的路径，一律走本函数**，不直接调用 `display()`。
#[must_use]
pub fn slash_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// 「设计文档宇宙」之外的自带交付物目录（相对仓库根，`/` 分隔，末尾带 `/`）。
///
/// `docs/gemarc-5d-atlas-v9.0/` 与 `docs/gemarc-5d-atlas-v10.0/` 是 5D 设计图集 /
/// 工程图集 —— **自带目录结构与章节编号的独立交付物**，与 `GVPE-DOC-NN` 设计文档
/// 体系不是一回事：
///
/// - 章节号（`00`–`17`、`D1`–`D5`）是**图集内部章节号**，不是设计文档号。纳入索引
///   必然与 `00_foundation` … `04_detailed_design` 的编号撞号 ⇒ T2 误报。
/// - 文内路径（`src/model/factory.ts`、`docs/00_requirements.md`）按**图集自身目录**
///   相对；门禁按仓库根解析（T9）或按所在目录解析（T10），基准不同 ⇒ 必然落空。
///
/// **实测（2026-12-20）**：atlas 分支合入后门禁由 0 error 变 **34 error**
/// （T2 18 / T9 5 / T10 11），并使 `gate_mutation` 的
/// `real_repo_content_is_clean_of_error_findings` 变红 ⇒ CI 8 个 job 里 7 个全红
/// （唯一绿的是只跑 `gvpe-it` + `gvpe-mock` 的 Integration Tests）。
///
/// 图集自身的一致性由**它自带的门禁**负责（v9.0 `tools/verify-atlas.mjs`；
/// v10.0 `tools/` 下 8 个脚本 + `QA_FINAL.md`），不在本门禁管辖范围。
pub const OUT_OF_UNIVERSE_DOC_DIRS: [&str; 2] =
    ["docs/gemarc-5d-atlas-v9.0/", "docs/gemarc-5d-atlas-v10.0/"];

/// 判定一个**相对仓库根**的路径是否落在「设计文档宇宙」之外。
///
/// 路径分隔符在此统一归一（`slash_path`）：Windows 上 `rel_path` 产出的是
/// `\` 分隔的路径，直接做前缀匹配会**静默失效** —— 这正是本函数必须自己
/// 归一而不是依赖调用方的原因。
#[must_use]
pub fn is_out_of_universe(rel: &Path) -> bool {
    let text = slash_path(rel);
    OUT_OF_UNIVERSE_DOC_DIRS
        .iter()
        .any(|prefix| text.starts_with(prefix))
}

/// 文档世代。
///
/// 现行世代（`docs/00_foundation` … `docs/06_process`）与归档世代
/// （`docs/archive`）**共用同一套编号空间** —— 归档文档是 `NN_PRE_*.md`
/// 形式，编号与现行世代撞号（`archive/01_PRE_Requirements.md` 与
/// `00_foundation/01_requirements.md` 都是编号 1）。因此查找必须带世代，
/// 绝不能把两个世代混在一个表里。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Generation {
    /// 现行世代。
    Current,
    /// 归档世代（`docs/archive/`）。
    Archive,
}

impl fmt::Display for Generation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Current => f.write_str("current"),
            Self::Archive => f.write_str("archive"),
        }
    }
}

/// 设计文档的索引条目。
#[derive(Debug, Clone)]
pub struct DocEntry {
    /// 文档编号（取自文件名前缀 `NN_`，如 `07_solver_design.md` → `7`）。
    pub id: u32,
    /// 相对仓库根的路径（始终用 `/` 分隔，便于跨平台稳定比较）。
    pub path: PathBuf,
    /// 所属世代。
    pub generation: Generation,
    /// 一级标题（`# ` 行）文本；缺失时为空串。
    pub title: String,
    /// 文档中出现的章节号集合，形如 `6` / `6.1` / `6.1.A`。
    ///
    /// 来源是 markdown 标题的**前导编号**（`### 6.1 第一世代…` → `6.1`）。
    /// 这是 `§6.1` 形式锚点可机检的基础。
    pub sections: Vec<String>,
}

/// 一次「代码/文档 → 设计文档」的引用。
#[derive(Debug, Clone)]
pub struct Reference {
    /// 引用到的文档编号。
    pub doc_id: u32,
    /// 引用处的原始 ID 文本（保留大小写，用于发现 `gvpe-doc-03` 这类拼写不一致）。
    pub raw_id: String,
    /// 引用所在文件（相对仓库根）。
    pub file: PathBuf,
    /// 引用所在行号（1 起）。
    pub line: usize,
    /// 引用来源的类别。
    pub origin: Origin,
    /// 链接目标路径（相对**引用文件所在目录**），仅当该引用带有链接时存在。
    ///
    /// 两种来源都被识别：
    /// - 内联链接 `[`GVPE-DOC-07`](../../../docs/02_modules/07_solver_design.md)`
    /// - 引用式定义 `[`GVPE-DOC-07`]: ../../../docs/02_modules/07_solver_design.md`
    pub link: Option<String>,
    /// 该引用声明的章节锚点（如 `6.1`）。一行里有多个 ID 时，
    /// 每个锚点归属于**同一行内最靠前的那个 ID**。
    pub sections: Vec<String>,
}

/// 引用的来源类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    /// 来自实现代码（`crates/**` 下的 `.rs` / `Cargo.toml`）。
    Code,
    /// 来自设计文档（`docs/**` 下的 `.md`）。
    Doc,
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Code => f.write_str("code"),
            Self::Doc => f.write_str("doc"),
        }
    }
}

/// 一条审计发现。
#[derive(Debug, Clone)]
pub struct Finding {
    /// 触发该发现的规则。
    pub rule: Rule,
    /// 严重级别。
    pub severity: Severity,
    /// 人类可读的一句话说明。
    pub message: String,
    /// 相关位置（可为空 —— 例如「某文档无任何引用」只有文档位置）。
    pub locations: Vec<Location>,
}

/// 审计发现的严重级别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// 错误：门禁失败（CLI 以非 0 退出码结束）。
    Error,
    /// 警告：记录但不阻断。
    Warning,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Error => f.write_str("error"),
            Self::Warning => f.write_str("warning"),
        }
    }
}

/// 一个文件位置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    /// 相对仓库根的路径。
    pub file: PathBuf,
    /// 行号（1 起）。指向文件整体时为 `0`。
    pub line: usize,
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // 生成物里的路径必须平台无关（见 [`slash_path`] 的说明）。
        let file = slash_path(&self.file);
        if self.line == 0 {
            write!(f, "{file}")
        } else {
            write!(f, "{file}:{}", self.line)
        }
    }
}

/// 门禁规则。
///
/// 每条规则都**必须**有可实证的失败方式（见 `tests/gate_mutation.rs`：
/// 注入一个已知缺陷后该规则必须报错）。没有可实证失败方式的规则不允许入列。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    /// T1 悬空编号：代码引用了现行世代不存在的文档编号。
    DanglingDocId,
    /// T2 重复编号：现行世代同一编号对应多个文档文件。
    DuplicateDocId,
    /// T3 断链：链接目标不存在，或目标文档编号与引用编号不符。
    BrokenAnchorLink,
    /// T4 失锚：引用的 `§N` / `§N.M` 在目标文档里没有对应标题。
    MissingSection,
    /// T5 归档漏引：编号只在归档世代存在 —— 现行代码指向了一份已归档文档。
    ArchiveIdLeak,
    /// T6 孤立文档：设计类文档从未被任何实现代码引用。
    OrphanDoc,
    /// T7 编号拼写不一致：同一编号出现 `GVPE-DOC-03` / `gvpe-doc-03` 两种写法。
    IdCaseInconsistency,
    /// T8 跨世代撞号：同一编号在现行世代与归档世代同时存在。
    ///
    /// 归档世代与现行世代共用编号空间（`archive/01_PRE_Requirements.md`
    /// 与 `00_foundation/01_requirements.md` 都是编号 1）。任何「按编号查
    /// 文档」的实现都可能命中错误目标 —— 本仓的 `docs/archive/` 13 份
    /// 编号文档**全部**与现行文档重号。
    ArchiveIdCollision,
    /// T9 文档路径失效：反引号里写的 `docs/...md` 路径在仓库中不存在。
    ///
    /// 这类引用比编号引用更隐蔽：编号还能靠「同号即同文档」蒙混，
    /// 路径写错则读者点过去就是 404。典型形态是漏掉中间目录
    /// （`docs/15_testing_strategy.md` 而实际在 `docs/03_cross_cutting/`）。
    BrokenDocPath,
    /// T10 相对链接失效：Markdown 链接 `[文字](目标.md)` 的目标**不存在**。
    ///
    /// # 为什么需要它（T3 / T9 都抓不到这一类）
    ///
    /// - **T3** 只认「带文档编号的链接」：``[`GVPE-DOC-07`](path)``。
    ///   绝大多数文档链接的**文字是文件名**（文字是 `00_vision.md` 这种，
    ///   目标写在圆括号里），
    ///   不带编号 ⇒ 不构成 `Reference` ⇒ T3 根本看不到它。
    /// - **T9** 只认**反引号**里的 `docs/...md` 路径。Markdown 链接语法
    ///   `[文字](目标)` 里的目标**不在反引号里** ⇒ T9 也看不到它。
    ///
    /// 于是「链接目标不存在」这一类缺陷**两道规则都漏**，而它恰恰是读者
    /// 最容易撞上的那种（点过去是 404）。
    ///
    /// 实测事故（2026-12-03 对抗审查）：本工具**自己生成的**文档索引
    /// `docs/README.md` 里 66 条链接**全部是死链**（仓库根相对路径写进了
    /// 位于 `docs/` 的文件里），而门禁当时报的是「0 error」。
    BrokenMarkdownLink,
}

impl Rule {
    /// 规则代号（T1…T7）。
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::DanglingDocId => "T1",
            Self::DuplicateDocId => "T2",
            Self::BrokenAnchorLink => "T3",
            Self::MissingSection => "T4",
            Self::ArchiveIdLeak => "T5",
            Self::OrphanDoc => "T6",
            Self::IdCaseInconsistency => "T7",
            Self::ArchiveIdCollision => "T8",
            Self::BrokenDocPath => "T9",
            Self::BrokenMarkdownLink => "T10",
        }
    }

    /// 规则名（短标识，用于 JSON 输出与测试断言）。
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::DanglingDocId => "dangling-doc-id",
            Self::DuplicateDocId => "duplicate-doc-id",
            Self::BrokenAnchorLink => "broken-anchor-link",
            Self::MissingSection => "missing-section",
            Self::ArchiveIdLeak => "archive-id-leak",
            Self::OrphanDoc => "orphan-doc",
            Self::IdCaseInconsistency => "id-case-inconsistency",
            Self::ArchiveIdCollision => "archive-id-collision",
            Self::BrokenDocPath => "broken-doc-path",
            Self::BrokenMarkdownLink => "broken-markdown-link",
        }
    }

    /// 规则的一句话描述。
    #[must_use]
    pub const fn describe(self) -> &'static str {
        match self {
            Self::DanglingDocId => "代码引用了现行世代不存在的设计文档编号",
            Self::DuplicateDocId => "现行世代同一文档编号对应多个文件，引用无法唯一定位",
            Self::BrokenAnchorLink => "链接目标不存在，或目标文档编号与引用编号不符",
            Self::MissingSection => "引用的章节锚点在目标文档中没有对应标题",
            Self::ArchiveIdLeak => "编号只在归档世代存在，现行代码指向了已归档文档",
            Self::OrphanDoc => "设计类文档从未被任何实现代码引用",
            Self::IdCaseInconsistency => "同一文档编号出现了大小写不一致的写法",
            Self::ArchiveIdCollision => {
                "同一编号在现行世代与归档世代同时存在，按编号查找会命中错误目标"
            }
            Self::BrokenDocPath => "反引号里写的文档路径在仓库中不存在",
            Self::BrokenMarkdownLink => "Markdown 相对链接的目标文件不存在（点过去是 404）",
        }
    }

    /// 该规则的默认严重级别。
    #[must_use]
    pub const fn severity(self) -> Severity {
        match self {
            Self::DanglingDocId
            | Self::DuplicateDocId
            | Self::BrokenAnchorLink
            | Self::MissingSection
            | Self::ArchiveIdLeak
            | Self::BrokenDocPath
            | Self::BrokenMarkdownLink => Severity::Error,
            Self::OrphanDoc | Self::IdCaseInconsistency | Self::ArchiveIdCollision => {
                Severity::Warning
            }
        }
    }

    /// 全部规则（用于报告里的规则总表）。
    #[must_use]
    pub const fn all() -> [Self; 10] {
        [
            Self::DanglingDocId,
            Self::DuplicateDocId,
            Self::BrokenAnchorLink,
            Self::MissingSection,
            Self::ArchiveIdLeak,
            Self::OrphanDoc,
            Self::IdCaseInconsistency,
            Self::ArchiveIdCollision,
            Self::BrokenDocPath,
            Self::BrokenMarkdownLink,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::{is_out_of_universe, OUT_OF_UNIVERSE_DOC_DIRS};
    use crate::doc_index::parse_doc_id;
    use std::path::Path;

    #[test]
    fn out_of_universe_matches_only_the_atlas_artifact_dirs() {
        assert!(is_out_of_universe(Path::new(
            "docs/gemarc-5d-atlas-v9.0/D1-domain.md"
        )));
        assert!(is_out_of_universe(Path::new(
            "docs/gemarc-5d-atlas-v10.0/docs/ja-JP/00_requirements.md"
        )));
        // 设计文档宇宙内的路径不得被排除
        assert!(!is_out_of_universe(Path::new(
            "docs/02_modules/07_solver_design.md"
        )));
        assert!(!is_out_of_universe(Path::new(
            "docs/00_foundation/00_vision.md"
        )));
        // 工具自身产物目录是另一条排除规则（doc_index::walk 内联处理），不在此列
        assert!(!is_out_of_universe(Path::new(
            "docs/07_traceability/TRACEABILITY.md"
        )));
        assert_eq!(OUT_OF_UNIVERSE_DOC_DIRS.len(), 2);
    }

    #[test]
    fn out_of_universe_normalises_windows_separators() {
        // Windows 上 `rel_path` 产出 `\` 分隔路径；不归一就会**静默漏判**，
        // 于是 atlas 又会被纳入编号索引 ⇒ T2 误报复发。
        assert!(is_out_of_universe(Path::new(
            r"docs\gemarc-5d-atlas-v10.0\docs\ja-JP\00_requirements.md"
        )));
        assert!(!is_out_of_universe(Path::new(
            r"docs\00_foundation\00_vision.md"
        )));
    }

    #[test]
    fn atlas_chapter_numbers_would_collide_with_design_doc_ids() {
        // 排除是必要的：图集章节号 00-17 与现行设计文档号 00-17 逐个撞号，
        // 纳入索引必然触发 T2（duplicate-doc-id）。
        assert_eq!(parse_doc_id("00_requirements.md"), Ok(0));
        assert_eq!(parse_doc_id("17_decisions.md"), Ok(17));
        assert_eq!(parse_doc_id("00_vision.md"), Ok(0));
    }
}
