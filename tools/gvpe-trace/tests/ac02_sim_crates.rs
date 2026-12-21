//! AC-02 派生清单的**脚本级回归**（WBS 1.1.3）。
//!
//! # 为什么需要这个文件
//!
//! AC-02 要求「仿真空间 crate 不得依赖 Graph / Vector / Compiler / Inference / 3DGS」。
//! CI 里这条门禁的 crate 清单**已经从 `Cargo.toml` 的 workspace 成员自动派生**
//! （`.github/workflows/ci.yml` 两处：`sed -n '/^\[workspace\]/,/^]/p' Cargo.toml`
//! → `grep -oE '"crates/[a-z0-9_-]+"'` → 排除图谱空间 → `[ -f crates/$c/Cargo.toml ]` 过滤），
//! 比早先「手维护硬编码清单」强得多 —— 手维护清单真的漂移过：PR job 只查 3 个 crate、
//! full job 漏了 `gvpe-constraint` 与 `gvpe-runtime`。
//!
//! 但**派生规则本身此前没有任何测试锁住**：把 grep 模式、排除名单或 `--all-features`
//! 改坏，门禁会**静默失效**而无人发现 —— 一条永远绿的检查等于没有检查。
//! 本文件锁三件事：
//!
//! 1. **派生结果**与 `crates/` 磁盘现状一致（每个真实存在的仿真 crate 都在检查范围内），
//!    并且历史上被漏掉的 `gvpe-constraint` / `gvpe-runtime` 明确在范围内；
//! 2. **执法锚点**仍在 `ci.yml` 的**两个** job 里（派生片段 + `--all-features` + 违规即 `exit 1`）；
//! 3. **判定器本身有效**（正向对照：注入一条已知违规必须被判出）。
//!
//! # 边界
//!
//! - 只**读**仓库文件，不写任何文件、不建临时目录、不跑 cargo 子进程；
//! - **不改** `ci.yml` 的行为 —— 本文件是守卫，不是重构。若将来把派生片段抽成独立脚本，
//!   本文件的第 2 条断言需要同步更新（这是有意的：改动门禁必须同时改动它的守卫）。
//!
//! # 与 `cargo tree` 门禁的关系
//!
//! CI 的 `cargo tree --all-features` 查的是**解析后**的依赖边（能抓出被可选 feature
//! 藏起来的依赖）。本文件查的是**清单文本**里的依赖声明 —— 两者互补：前者可能因
//! feature 解析而漏掉未激活的边，后者可能因 TOML 写法（如 `package = "..."` 重命名）
//! 而需要显式处理。本文件对重命名写法做了显式检查。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// AC-02 禁止仿真空间 crate 依赖的图谱空间 crate。
const FORBIDDEN: [&str; 5] = [
    "gvpe-graph",
    "gvpe-vector",
    "gvpe-compiler",
    "gvpe-inference",
    "gvpe-3dgs",
];

/// Cargo 清单里算「依赖声明」的表名。
const DEP_TABLES: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

/// 仓库根（`tools/gvpe-trace` 的上两级）。
fn repo_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("tools/gvpe-trace 应位于仓库根下两层")
        .to_path_buf()
}

fn read_to_string(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("读 {} 失败：{e}", path.display()))
}

/// 取 `[workspace]` 表的文本切片，**与 `ci.yml` 的 `sed -n '/^\[workspace\]/,/^]/p'` 同语义**：
/// 从 `[workspace]` 那一行起，到第一行以 `]` 开头的行为止（含）。
///
/// 注意：与 sed 一样，**注释掉的成员行也会被切进来** —— 这正是 `ci.yml` 必须在派生后
/// 排除图谱空间名字的原因之一（`Cargo.toml` 里 `# "crates/gvpe-vector"` 等是注释行）。
fn workspace_section(manifest: &str) -> String {
    let lines: Vec<&str> = manifest.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.trim() == "[workspace]")
        .expect("根 Cargo.toml 里应有 [workspace] 表");
    let end = lines
        .iter()
        .enumerate()
        .skip(start + 1)
        .find(|(_, l)| l.starts_with(']'))
        .map(|(i, _)| i)
        .expect("根 Cargo.toml 里找不到完整的 [workspace] members 表");
    lines[start..=end].join("\n")
}

/// 从文本里抽出所有 `"crates/<name>"`（`ci.yml` 用 `grep -oE '"crates/[a-z0-9_-]+"'`）。
fn quoted_crate_members(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let needle = "\"crates/";
    let mut rest = text;
    while let Some(pos) = rest.find(needle) {
        let after = &rest[pos + needle.len()..];
        let end = after.find('"').expect("引号应成对");
        let name = &after[..end];
        if !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        {
            out.push(name.to_string());
        }
        rest = &after[end + 1..];
    }
    out
}

/// 按 `ci.yml` 的规则派生 AC-02 检查范围：
/// workspace 成员里位于 `crates/` 下的、排除图谱空间、且 `crates/<name>/Cargo.toml` 存在的 crate。
fn derive_sim_crates(workspace_text: &str, exists: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut set = BTreeSet::new();
    for name in quoted_crate_members(workspace_text) {
        if FORBIDDEN.contains(&name.as_str()) {
            continue;
        }
        if exists(&name) {
            set.insert(name);
        }
    }
    set.into_iter().collect()
}

/// 扫描一份 crate 清单文本，返回它**声明**的被禁依赖名（去重）。
///
/// 覆盖：`*dependencies` 表里的键、`[dependencies.<name>]` 子表、
/// 以及 `package = "gvpe-graph"` 这种重命名写法。注释行与依赖表之外的行不算。
fn forbidden_dep_names(manifest: &str) -> BTreeSet<String> {
    let mut hits = BTreeSet::new();
    let mut in_dep_table = false;

    for raw in manifest.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            let inner = &line[1..line.len() - 1];
            let segs: Vec<&str> = inner.split('.').map(str::trim).collect();
            in_dep_table = false;
            for (i, seg) in segs.iter().enumerate() {
                if DEP_TABLES.contains(seg) {
                    in_dep_table = true;
                    if let Some(next) = segs.get(i + 1) {
                        let name = next.trim_matches('"').trim_matches('\'');
                        if FORBIDDEN.contains(&name) {
                            hits.insert(name.to_string());
                        }
                    }
                    break;
                }
            }
            continue;
        }
        if !in_dep_table || line.is_empty() || line.starts_with('#') {
            continue;
        }
        // 去掉行尾注释（TOML 行内注释以 ` #` 起；此处只做保守切分）。
        let code = line.find(" #").map_or(line, |pos| &line[..pos]);
        let key = code
            .split('=')
            .next()
            .unwrap_or("")
            .trim()
            .trim_matches('"');
        if FORBIDDEN.contains(&key) {
            hits.insert(key.to_string());
            continue;
        }
        for forbidden in FORBIDDEN {
            if code.contains(&format!("package = \"{forbidden}\""))
                || code.contains(&format!("package = '{forbidden}'"))
            {
                hits.insert(forbidden.to_string());
            }
        }
    }
    hits
}

// ============================================================================
// 1. 派生结果与磁盘现状一致
// ============================================================================

#[test]
fn derived_scope_covers_every_sim_crate_on_disk() {
    let root = repo_root();
    let manifest = read_to_string(&root.join("Cargo.toml"));
    let section = workspace_section(&manifest);

    let derived = derive_sim_crates(&section, &|name| {
        root.join("crates").join(name).join("Cargo.toml").is_file()
    });
    assert!(!derived.is_empty(), "AC-02 派生范围不应为空：{derived:?}");

    // 磁盘上真实存在的每个 crates/* 成员，要么在派生范围内，要么是被禁的图谱空间 crate。
    let mut entries: Vec<String> = fs::read_dir(root.join("crates"))
        .expect("读 crates/ 失败")
        .filter_map(std::result::Result::ok)
        .filter(|e| e.path().join("Cargo.toml").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    entries.sort();

    for name in &entries {
        if FORBIDDEN.contains(&name.as_str()) {
            assert!(
                !derived.contains(name),
                "图谱空间 crate {name} 不应进入 AC-02 检查范围"
            );
        } else {
            assert!(
                derived.contains(name),
                "crates/{name} 真实存在却不在 AC-02 派生范围内 —— 门禁会漏检它（派生规则被改坏？）\
                 ；当前派生范围：{derived:?}"
            );
        }
    }
}

#[test]
fn historically_missed_crates_are_in_scope() {
    let root = repo_root();
    let manifest = read_to_string(&root.join("Cargo.toml"));
    let section = workspace_section(&manifest);
    let derived = derive_sim_crates(&section, &|name| {
        root.join("crates").join(name).join("Cargo.toml").is_file()
    });

    // 这两个 crate 曾因手维护清单漂移而**不在**检查范围内（违反 AC-02 也不会红）。
    for name in ["gvpe-constraint", "gvpe-runtime"] {
        assert!(
            derived.iter().any(|c| c == name),
            "{name} 必须留在 AC-02 检查范围内（历史漂移点）；当前派生范围：{derived:?}"
        );
    }
}

// ============================================================================
// 2. 清单层面：仿真 crate 不得声明被禁依赖
// ============================================================================

#[test]
fn no_sim_crate_declares_a_forbidden_dependency() {
    let root = repo_root();
    let manifest = read_to_string(&root.join("Cargo.toml"));
    let section = workspace_section(&manifest);
    let derived = derive_sim_crates(&section, &|name| {
        root.join("crates").join(name).join("Cargo.toml").is_file()
    });

    let mut violations = Vec::new();
    for name in &derived {
        let text = read_to_string(&root.join("crates").join(name).join("Cargo.toml"));
        for hit in forbidden_dep_names(&text) {
            violations.push(format!("crates/{name}/Cargo.toml 声明了被禁依赖 {hit}"));
        }
    }
    assert!(
        violations.is_empty(),
        "AC-02 违规（清单层）：{violations:#?}"
    );
}

// ============================================================================
// 3. 执法锚点仍在 ci.yml 的两个 job 里
// ============================================================================

#[test]
fn ci_workflow_still_derives_and_enforces_ac02_in_both_jobs() {
    let root = repo_root();
    let ci = read_to_string(&root.join(".github/workflows/ci.yml"));

    // 锚点必须是**整句/整段**，不能是别处也会出现的短前缀。
    // 变异对照（2026-12-14）实测：第一版用短锚点 `cargo tree --all-features $SIM_CRATES`，
    // 把 PR job 那行改成 `$SIM_CRATES_MUTANT` 后**守卫仍然全绿** —— 前缀匹配把变异吞掉了。
    // 现在的锚点都带上了只有这条门禁才会写出的后半句（`| tee artifacts/...`、
    // `| grep -E 'gvpe-(graph|vector|compiler|inference|3dgs)'; then` 等）。
    //
    // 实测基线：两个 job（PR Checks 与 Full CI）各一份，故多数锚点期望 2；
    // 只有 PR job 有 `| tee artifacts/cargo-tree-sim.txt` 那一行，期望 1。
    let anchors: [(&str, usize); 7] = [
        (
            "SIM_CRATES=$(sed -n '/^\\[workspace\\]/,/^]/p' Cargo.toml \\",
            2,
        ),
        (
            "| grep -oE '\"crates/[a-z0-9_-]+\"' | tr -d '\"' | sed 's|^crates/||' \\",
            2,
        ),
        (
            "| grep -Ev '^gvpe-(graph|vector|compiler|inference|3dgs)$' \\",
            2,
        ),
        (
            "| while read -r c; do [ -f \"crates/$c/Cargo.toml\" ] && printf -- '-p %s ' \"$c\"; done)",
            2,
        ),
        (
            "if cargo tree --all-features $SIM_CRATES --locked | grep -E 'gvpe-(graph|vector|compiler|inference|3dgs)'; then",
            2,
        ),
        (
            "echo \"::error::AC-02 violation: 仿真空间 crate 依赖了 Graph/Vector/Compiler/Inference/3DGS\"",
            2,
        ),
        (
            "cargo tree --all-features $SIM_CRATES --locked | tee artifacts/cargo-tree-sim.txt",
            1,
        ),
    ];

    for (needle, expected) in anchors {
        let found = ci.matches(needle).count();
        assert_eq!(
            found, expected,
            "ci.yml 里 AC-02 锚点 `{needle}` 出现 {found} 次，期望 {expected} 次 \
             （PR Checks 与 Full CI 各一份）。门禁被改动时必须同步更新本守卫。"
        );
    }
}

// ============================================================================
// 4. 正向对照：判定器本身有效（不是恒真）
// ============================================================================

#[test]
fn detector_fires_on_injected_violations() {
    // 直接依赖
    let direct =
        "[package]\nname = \"x\"\n\n[dependencies]\ngvpe-graph = { path = \"../gvpe-graph\" }\n";
    assert!(forbidden_dep_names(direct).contains("gvpe-graph"));

    // 可选 feature 藏起来的依赖
    let optional = "[dependencies]\ngvpe-vector = { path = \"../gvpe-vector\", optional = true }\n";
    assert!(forbidden_dep_names(optional).contains("gvpe-vector"));

    // 重命名写法
    let renamed =
        "[dependencies]\nrenamed = { package = \"gvpe-compiler\", path = \"../gvpe-compiler\" }\n";
    assert!(forbidden_dep_names(renamed).contains("gvpe-compiler"));

    // 子表写法
    let subtable = "[dependencies.gvpe-inference]\npath = \"../gvpe-inference\"\n";
    assert!(forbidden_dep_names(subtable).contains("gvpe-inference"));

    // target 限定表
    let target = "[target.'cfg(unix)'.dev-dependencies]\ngvpe-3dgs = { path = \"../gvpe-3dgs\" }\n";
    assert!(forbidden_dep_names(target).contains("gvpe-3dgs"));

    // 干净清单必须**零命中**（否则本文件第 2 条会恒红，等于没有守卫）
    let clean = "[package]\nname = \"x\"\n\n[dependencies]\ngvpe-core = { workspace = true }\n\n\
                [lib]\n# 注释里提到 gvpe-graph 不算依赖\ncrate-type = [\"rlib\"]\n";
    assert!(
        forbidden_dep_names(clean).is_empty(),
        "干净清单不应报违规：{:?}",
        forbidden_dep_names(clean)
    );
}

#[test]
fn derivation_excludes_forbidden_and_missing_members() {
    // 复刻 `ci.yml` 的两个过滤：排除图谱空间 + 要求 crates/<c>/Cargo.toml 存在。
    let fake = "[workspace]\nmembers = [\n    \"crates/gvpe-core\",\n    \"crates/gvpe-graph\",\n    \
                # \"crates/gvpe-vector\",\n    \"crates/gvpe-ghost\",\n    \"tools/gvpe-trace\",\n]\n";
    let section = workspace_section(fake);
    let derived = derive_sim_crates(&section, &|name| name != "gvpe-ghost");

    assert_eq!(derived, vec!["gvpe-core".to_string()]);
}
