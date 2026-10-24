//! 数据模型：设计文档索引、代码侧引用、审计发现。
//!
//! 本模块只放**纯数据**（不含文件 IO、不含规则判定），便于规则层与渲染层
//! 各自独立测试。

use std::fmt;
use std::path::PathBuf;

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
        if self.line == 0 {
            write!(f, "{}", self.file.display())
        } else {
            write!(f, "{}:{}", self.file.display(), self.line)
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
            Self::ArchiveIdCollision => "同一编号在现行世代与归档世代同时存在，按编号查找会命中错误目标",
            Self::BrokenDocPath => "反引号里写的文档路径在仓库中不存在",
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
            | Self::BrokenDocPath => Severity::Error,
            Self::OrphanDoc | Self::IdCaseInconsistency | Self::ArchiveIdCollision => {
                Severity::Warning
            }
        }
    }

    /// 全部规则（用于报告里的规则总表）。
    #[must_use]
    pub const fn all() -> [Self; 9] {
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
        ]
    }
}
