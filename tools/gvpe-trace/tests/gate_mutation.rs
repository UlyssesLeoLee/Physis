//! 门禁自证（变异测试）。
//!
//! # 为什么需要这个文件
//!
//! **「测试通过」不等于「测试有效」。** 一条永远返回 PASS 的规则，
//! 也能让「所有测试通过」这句话成立。本文件是 `gvpe-trace` 门禁的
//! 变异测试：对每条规则**注入一个已知缺陷**，断言门禁确实报错。
//!
//! 门禁若失效（漏报），本文件就会失败 —— 也就是说，「门禁有效」这句话
//! 本身是被测出来的，不是被声称的。
//!
//! 两条腿：
//! 1. **合成仓库**：每条规则一个用例，判据精确、跑得快。
//! 2. **真实仓库金丝雀**：把本仓真实内容复制到临时目录，注入一个缺陷，
//!    断言门禁变红 —— 证明规则在真实内容上同样有效，而不只是玩具样例。
//!
//! # 边界
//!
//! 测试只在 `std::env::temp_dir()` 下创建**自己创建**的目录，测试结束
//! 时清理该目录；不触碰工作区任何文件。

use std::fs;
use std::path::{Path, PathBuf};

use gvpe_trace::model::Rule;
use gvpe_trace::{analyze, Config};

/// 在临时目录里造一个最小仓库骨架，返回其根路径。
///
/// 骨架内容：
/// ```text
/// <root>/Cargo.toml
/// <root>/docs/00_foundation/01_requirements.md   （GVPE-DOC-01，章节 0/1/2）
/// <root>/docs/01_architecture/02_architecture.md  （GVPE-DOC-02，章节 0/1/2/3）
/// <root>/crates/gvpe-demo/src/lib.rs
/// ```
fn mini_repo(tag: &str) -> PathBuf {
    let mut root = std::env::temp_dir();
    root.push(format!("gvpe-trace-mutation-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("docs/00_foundation")).expect("建目录失败");
    fs::create_dir_all(root.join("docs/01_architecture")).expect("建目录失败");
    fs::create_dir_all(root.join("crates/gvpe-demo/src")).expect("建目录失败");
    fs::write(root.join("Cargo.toml"), "[workspace]\n").expect("写 Cargo.toml 失败");
    fs::write(
        root.join("docs/00_foundation/01_requirements.md"),
        "# 需求\n\n## 0. 元数据\n\n## 1. 范围\n\n## 2. 术语\n",
    )
    .expect("写需求文档失败");
    fs::write(
        root.join("docs/01_architecture/02_architecture.md"),
        "# 架构\n\n## 0. 元数据\n\n## 1. 范围\n\n## 2. 原则\n\n## 3. 章节\n",
    )
    .expect("写架构文档失败");
    fs::write(
        root.join("crates/gvpe-demo/src/lib.rs"),
        "//! 干净的示例 crate：不引用任何设计文档。\n",
    )
    .expect("写示例 crate 失败");
    root
}

/// 跑一次分析，返回 (规则, 文件) 集合。
fn findings(root: &Path) -> Vec<Rule> {
    let config = Config::at(root);
    let analysis = analyze(&config).expect("分析失败");
    analysis.findings.iter().map(|f| f.rule).collect()
}

/// 断言某条规则**被触发**。
fn assert_rule_fires(root: &Path, rule: Rule) {
    let found = findings(root);
    assert!(
        found.contains(&rule),
        "规则 {rule:?} 应当报错，但门禁没报；实际报出：{found:?}"
    );
}

// ============================================================================
// 合成仓库：每条规则一个变异用例
// ============================================================================

#[test]
fn baseline_clean_repo_has_no_error_findings() {
    // 阴性对照：干净的仓库不该有任何 error 级发现。
    // 没有这一条，上面的「能报错」就可能只是「什么都报」。
    let root = mini_repo("baseline");
    let config = Config::at(&root);
    let analysis = analyze(&config).expect("分析失败");
    assert_eq!(
        analysis.error_count(),
        0,
        "干净仓库不应有 error 级发现，实际：{:?}",
        analysis.findings
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn t1_detects_dangling_doc_id() {
    let root = mini_repo("t1");
    fs::write(
        root.join("crates/gvpe-demo/src/lib.rs"),
        "//! 依据 `GVPE-DOC-99`（该编号不存在）。\n",
    )
    .expect("写文件失败");
    assert_rule_fires(&root, Rule::DanglingDocId);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn t2_detects_duplicate_doc_id() {
    let root = mini_repo("t2");
    fs::write(
        root.join("docs/01_architecture/02_architecture_dup.md"),
        "# 架构（重号）\n\n## 0. 元数据\n",
    )
    .expect("写文件失败");
    assert_rule_fires(&root, Rule::DuplicateDocId);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn t3_detects_broken_anchor_link() {
    let root = mini_repo("t3");
    fs::write(
        root.join("crates/gvpe-demo/src/lib.rs"),
        "//! 依据 [`GVPE-DOC-01`](../../../docs/00_foundation/01_不存在.md)。\n",
    )
    .expect("写文件失败");
    assert_rule_fires(&root, Rule::BrokenAnchorLink);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn t4_detects_missing_section() {
    let root = mini_repo("t4");
    fs::write(
        root.join("crates/gvpe-demo/src/lib.rs"),
        "//! 依据 `GVPE-DOC-01` §9.9（该章节不存在）。\n",
    )
    .expect("写文件失败");
    assert_rule_fires(&root, Rule::MissingSection);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn t5_detects_archive_id_leak() {
    let root = mini_repo("t5");
    fs::create_dir_all(root.join("docs/archive")).expect("建目录失败");
    fs::write(
        root.join("docs/archive/07_PRE_legacy.md"),
        "# 归档文档\n\n## 0. 元数据\n",
    )
    .expect("写文件失败");
    fs::write(
        root.join("crates/gvpe-demo/src/lib.rs"),
        "//! 依据 `GVPE-DOC-07`（只在归档世代存在）。\n",
    )
    .expect("写文件失败");
    assert_rule_fires(&root, Rule::ArchiveIdLeak);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn t6_detects_orphan_doc() {
    let root = mini_repo("t6");
    // 02_architecture.md 不被任何代码引用 → 孤立。
    assert_rule_fires(&root, Rule::OrphanDoc);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn t7_detects_id_case_inconsistency() {
    let root = mini_repo("t7");
    fs::write(
        root.join("crates/gvpe-demo/src/lib.rs"),
        "//! 依据 `GVPE-DOC-01`（大写）。\n//!\n//! 另见 `gvpe-doc-01`（小写）。\n",
    )
    .expect("写文件失败");
    assert_rule_fires(&root, Rule::IdCaseInconsistency);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn t8_detects_archive_id_collision() {
    let root = mini_repo("t8");
    fs::create_dir_all(root.join("docs/archive")).expect("建目录失败");
    fs::write(
        root.join("docs/archive/01_PRE_legacy.md"),
        "# 归档文档\n\n## 0. 元数据\n",
    )
    .expect("写文件失败");
    assert_rule_fires(&root, Rule::ArchiveIdCollision);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn t9_detects_broken_doc_path() {
    let root = mini_repo("t9");
    fs::write(
        root.join("crates/gvpe-demo/src/lib.rs"),
        "//! 详见 `docs/99_不存在.md`。\n",
    )
    .expect("写文件失败");
    assert_rule_fires(&root, Rule::BrokenDocPath);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn t10_detects_broken_markdown_link() {
    // T10：Markdown 相对链接的目标不存在。
    //
    // 这一类缺陷 T3 / T9 都看不见（链接文字是文件名 ⇒ 没有编号；
    // 目标在圆括号里 ⇒ 不在反引号里），所以必须有自己的变异用例。
    let root = mini_repo("t10");
    fs::write(
        root.join("docs/00_foundation/01_requirements.md"),
        "# 需求\n\n## 0. 元数据\n\n见 [不存在的文档](99_不存在.md)。\n",
    )
    .expect("写文件失败");
    assert_rule_fires(&root, Rule::BrokenMarkdownLink);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn t10_ignores_placeholder_markdown_link() {
    // 反向用例：占位符链接（`docs/reviews/<评审类型>/DR-XXX.md`）指向的是
    // 「将来要建的文件」，不是断链 —— 门禁若把它当缺陷就会噪声化。
    let root = mini_repo("t10-placeholder");
    fs::write(
        root.join("docs/00_foundation/01_requirements.md"),
        "# 需求\n\n## 0. 元数据\n\n见 [评审记录](docs/reviews/<评审类型>/DR-XXX.md)。\n",
    )
    .expect("写文件失败");
    let found = findings(&root);
    assert!(
        !found.contains(&Rule::BrokenMarkdownLink),
        "占位符链接不应被判为断链，实际报出：{found:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn t10_detects_link_written_with_repo_root_relative_path_in_a_subdirectory() {
    // 这一条是 2026-12-03 对抗审查实测到的真实事故形态：
    // 位于 `docs/` 的文件里写了**仓库根相对**路径 ⇒ 渲染时被解析成
    // `docs/docs/...` ⇒ 每一条都是死链。
    let root = mini_repo("t10-root-relative");
    fs::write(
        root.join("docs/README.md"),
        "# 索引\n\n- [`01_requirements.md`](docs/00_foundation/01_requirements.md)\n",
    )
    .expect("写文件失败");
    assert_rule_fires(&root, Rule::BrokenMarkdownLink);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn placeholder_paths_are_not_reported_as_broken() {
    // 反向用例：占位符路径（`docs/reviews/<类型>/DR-XXX.md`）不是断链，
    // 门禁若把它当缺陷就会噪声化。
    let root = mini_repo("placeholder");
    fs::write(
        root.join("crates/gvpe-demo/src/lib.rs"),
        "//! 待建：`docs/reviews/<评审类型>/DR-XXX.md`。\n",
    )
    .expect("写文件失败");
    let found = findings(&root);
    assert!(
        !found.contains(&Rule::BrokenDocPath),
        "占位符路径不应被判为断链，实际报出：{found:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

// ============================================================================
// 真实仓库金丝雀
// ============================================================================

/// 真实仓库的根（workspace 根 = 本 crate 的上上级）。
fn real_repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("应能定位到 workspace 根")
        .to_path_buf()
}

/// 把真实仓库里门禁需要的内容复制到临时目录。
///
/// 只复制 `docs/**.md` 与 `crates/**` 的 `.rs` / `Cargo.toml` —— 门禁只读这些。
///
/// # 仓库根的 `.md` 也要复制
///
/// 文档里存在**指向仓库根**的相对链接（例：`docs/06_process/` 下的
/// `39_release_checklist.md` 里，文字是 `BUILD_VERIFICATION.md`、
/// 目标是 `../../BUILD_VERIFICATION.md`）。
/// 只复制 `docs/` 的话，链接目标在临时副本里就不存在 ⇒ 规则 T10 会报出
/// **假阳性** ⇒ 「真实仓库是干净的」这条断言会因为**量具的缺陷**而红，
/// 而不是因为被测物有缺陷。
///
/// （实测事故 2026-12-03：正是这个遗漏让 T10 的「真实仓库现状」断言
///  先红了一次 —— 报的却是真实仓库里**并不存在**的断链。）
fn copy_repo_content(source: &Path, target: &Path) {
    // 仓库根的 `.md`（README / BUILD_VERIFICATION / CHANGELOG ...）
    for entry in fs::read_dir(source).expect("读仓库根失败") {
        let entry = entry.expect("读目录项失败");
        let path = entry.path();
        if path.is_file() && path.extension().and_then(std::ffi::OsStr::to_str) == Some("md") {
            fs::copy(&path, target.join(entry.file_name())).expect("复制文件失败");
        }
    }
    for entry in fs::read_dir(source.join("docs")).expect("读 docs 失败") {
        let entry = entry.expect("读目录项失败");
        let path = entry.path();
        if path.is_dir() {
            copy_dir_filtered(&path, &target.join("docs").join(entry.file_name()), &["md"]);
        } else if path.extension().and_then(std::ffi::OsStr::to_str) == Some("md") {
            // `docs/` 根级也有 .md（README.md / v0.10_development_plan.md 等）。
            fs::copy(&path, target.join("docs").join(entry.file_name())).expect("复制文件失败");
        }
    }
    for entry in fs::read_dir(source.join("crates")).expect("读 crates 失败") {
        let entry = entry.expect("读目录项失败");
        let path = entry.path();
        if path.is_dir() {
            copy_dir_filtered(
                &path,
                &target.join("crates").join(entry.file_name()),
                &["rs", "toml"],
            );
        }
    }
    fs::create_dir_all(target.join("docs/07_traceability")).expect("建目录失败");
    fs::write(target.join("Cargo.toml"), "[workspace]\n").expect("写 Cargo.toml 失败");
}

/// 递归复制目录下指定扩展名的文件。
fn copy_dir_filtered(source: &Path, target: &Path, extensions: &[&str]) {
    fs::create_dir_all(target).expect("建目录失败");
    let Ok(entries) = fs::read_dir(source) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            copy_dir_filtered(&path, &target.join(entry.file_name()), extensions);
        } else if path
            .extension()
            .and_then(std::ffi::OsStr::to_str)
            .is_some_and(|ext| extensions.contains(&ext))
        {
            fs::copy(&path, target.join(entry.file_name())).expect("复制文件失败");
        }
    }
}

#[test]
fn real_repo_canary_detects_injected_dangling_id() {
    // 金丝雀：把**真实内容**复制一份，注入一个悬空编号，门禁必须变红。
    // 合成用例只证明规则逻辑对；这一条证明它在真实文档密度下同样有效。
    let source = real_repo_root();
    let mut target = std::env::temp_dir();
    target.push(format!("gvpe-trace-canary-{}", std::process::id()));
    let _ = fs::remove_dir_all(&target);
    fs::create_dir_all(&target).expect("建目录失败");
    copy_repo_content(&source, &target);

    // 注入：在一个真实 crate 的源文件里写一个不存在的编号。
    let injection = target.join("crates/gvpe-core/src/lib.rs");
    let original = fs::read_to_string(&injection).expect("读文件失败");
    fs::write(
        &injection,
        format!("{original}\n//! 注入的悬空引用：`GVPE-DOC-4242`。\n"),
    )
    .expect("写文件失败");

    let found = findings(&target);
    assert!(
        found.contains(&Rule::DanglingDocId),
        "真实内容上注入悬空编号后，门禁必须报错；实际报出：{found:?}"
    );
    let _ = fs::remove_dir_all(&target);
}

#[test]
fn real_repo_canary_detects_injected_broken_markdown_link() {
    // 金丝雀（第二类）：在**真实文档**里注入一条断链，门禁必须变红。
    //
    // 第一条金丝雀证明的是「悬空编号」这一类；这一条证明「相对链接断链」
    // 这一类在真实文档密度下同样有效 —— 而后者正是 2026-12-03 对抗审查
    // 发现的漏网形态（工具自己生成的 `docs/README.md` 里 66 条链接全断，
    // 门禁却报 0 error）。
    let source = real_repo_root();
    let mut target = std::env::temp_dir();
    target.push(format!("gvpe-trace-canary-link-{}", std::process::id()));
    let _ = fs::remove_dir_all(&target);
    fs::create_dir_all(&target).expect("建目录失败");
    copy_repo_content(&source, &target);

    let injection = target.join("docs/00_foundation/01_requirements.md");
    let original = fs::read_to_string(&injection).expect("读文件失败");
    fs::write(
        &injection,
        format!("{original}\n\n[注入的断链](99_注入的不存在.md)\n"),
    )
    .expect("写文件失败");

    let found = findings(&target);
    assert!(
        found.contains(&Rule::BrokenMarkdownLink),
        "真实内容上注入断链后，门禁必须报错；实际报出：{found:?}"
    );
    let _ = fs::remove_dir_all(&target);
}

#[test]
fn real_repo_content_is_clean_of_error_findings() {
    // 真实仓库当前应当是 error 干净的 —— 这条断言让「门禁全绿」有意义：
    // 若将来有人引入新的断链，这里会红，CI 的门禁也会红。
    let source = real_repo_root();
    let mut target = std::env::temp_dir();
    target.push(format!("gvpe-trace-real-{}", std::process::id()));
    let _ = fs::remove_dir_all(&target);
    fs::create_dir_all(&target).expect("建目录失败");
    copy_repo_content(&source, &target);

    let config = Config::at(&target);
    let analysis = analyze(&config).expect("分析失败");
    assert_eq!(
        analysis.error_count(),
        0,
        "真实仓库不应有 error 级发现，实际：{:?}",
        analysis.findings
    );
    let _ = fs::remove_dir_all(&target);
}
