//! `gvpe-trace` 命令行入口。
//!
//! ```text
//! gvpe-trace check   [--repo <path>]   # 门禁：有 error 级发现则退出码 1
//! gvpe-trace report  [--repo <path>]   # 写 docs/07_traceability/TRACEABILITY.md
//! gvpe-trace matrix  [--repo <path>]   # 输出 JSON 追踪矩阵
//! ```

use std::path::PathBuf;
use std::process::ExitCode;

use gvpe_trace::{analyze, report, Config};

/// CLI 入口。
///
/// 函数较长是因为子命令的参数解析与分派都摊在这里，便于一眼看全。
#[allow(clippy::too_many_lines)]
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first().map(String::as_str) else {
        print_usage();
        return ExitCode::from(2);
    };

    let mut repo = PathBuf::from(".");
    let mut output: Option<PathBuf> = None;
    let mut apply = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--repo" => {
                i += 1;
                if let Some(value) = args.get(i) {
                    repo = PathBuf::from(value);
                } else {
                    eprintln!("--repo 需要一个路径参数");
                    return ExitCode::from(2);
                }
            }
            "--out" => {
                i += 1;
                if let Some(value) = args.get(i) {
                    output = Some(PathBuf::from(value));
                } else {
                    eprintln!("--out 需要一个路径参数");
                    return ExitCode::from(2);
                }
            }
            "--apply" => apply = true,
            "--help" | "-h" => {
                print_usage();
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("未知参数：{other}");
                print_usage();
                return ExitCode::from(2);
            }
        }
        i += 1;
    }

    let config = Config::at(repo);
    if !gvpe_trace::looks_like_repo(&config.repo_root) {
        eprintln!(
            "错误：{} 不像一个 GVPE 仓库根（需要 Cargo.toml 与 docs/）",
            config.repo_root.display()
        );
        return ExitCode::from(2);
    }

    let analysis = match analyze(&config) {
        Ok(analysis) => analysis,
        Err(error) => {
            eprintln!("错误：分析失败：{error}");
            return ExitCode::from(2);
        }
    };

    match command {
        "check" => {
            print!("{}", report::render_summary(&analysis));
            if analysis.error_count() > 0 {
                eprintln!("门禁失败：{} 个 error 级发现。", analysis.error_count());
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        "report" => {
            let target = output.unwrap_or_else(|| report::default_report_path(&analysis.repo_root));
            let markdown = report::render_markdown(&analysis);
            if let Some(parent) = target.parent() {
                if let Err(error) = std::fs::create_dir_all(parent) {
                    eprintln!("错误：无法创建目录 {}：{error}", parent.display());
                    return ExitCode::from(2);
                }
            }
            if let Err(error) = std::fs::write(&target, markdown) {
                eprintln!("错误：无法写入 {}：{error}", target.display());
                return ExitCode::from(2);
            }
            println!(
                "已生成 {}（{} error / {} warning）",
                target.display(),
                analysis.error_count(),
                analysis.warning_count()
            );
            ExitCode::SUCCESS
        }
        "index" => {
            let target = output.unwrap_or_else(|| analysis.repo_root.join("docs/README.md"));
            let markdown = report::render_index(&analysis);
            if let Some(parent) = target.parent() {
                if let Err(error) = std::fs::create_dir_all(parent) {
                    eprintln!("错误：无法创建目录 {}：{error}", parent.display());
                    return ExitCode::from(2);
                }
            }
            if let Err(error) = std::fs::write(&target, markdown) {
                eprintln!("错误：无法写入 {}：{error}", target.display());
                return ExitCode::from(2);
            }
            println!("已生成 {}", target.display());
            ExitCode::SUCCESS
        }
        "matrix" => {
            print!("{}", report::render_json(&analysis));
            ExitCode::SUCCESS
        }
        "fix-paths" => {
            let repairs = gvpe_trace::fix::plan_repairs(&analysis);
            let repairable = repairs.iter().filter(|r| r.is_repairable()).count();
            let manual = repairs.len() - repairable;
            if !apply {
                println!("GVPE 文档路径修复计划（预览，未落盘）");
                println!("  可自动修复：{repairable} 条");
                println!("  需人工处理：{manual} 条");
                println!();
                for repair in &repairs {
                    match repair.correct.as_deref() {
                        Some(correct) => println!(
                            "  [可修] {} → {}  （{} 处引用）",
                            repair.broken,
                            correct,
                            repair.occurrences.len()
                        ),
                        None => println!(
                            "  [人工] {}  （{} 处引用）",
                            repair.broken,
                            repair.occurrences.len()
                        ),
                    }
                }
                return ExitCode::SUCCESS;
            }
            match gvpe_trace::fix::apply_repairs(&analysis, &repairs) {
                Ok(touched) => {
                    println!("已修复 {repairable} 条路径，改动 {touched} 个文件；{manual} 条需人工处理。");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("错误：写回失败：{error}");
                    ExitCode::from(2)
                }
            }
        }
        "known-gaps" => {
            let code_roots: Vec<&str> = config.code_roots.iter().map(String::as_str).collect();
            match gvpe_trace::known_gaps::inventory(&config.repo_root, &code_roots) {
                Ok(rows) => {
                    let violations = gvpe_trace::known_gaps::audit(&rows);
                    print!("{}", gvpe_trace::known_gaps::render_markdown(&rows));
                    print!("{}", gvpe_trace::known_gaps::render_audit(&violations));
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("错误：缺口登记盘点失败：{error}");
                    ExitCode::from(2)
                }
            }
        }
        "req-coverage" => {
            let code_roots: Vec<&str> = gvpe_trace::req_coverage::DEFAULT_CODE_ROOTS.to_vec();
            match gvpe_trace::req_coverage::collect(&config.repo_root, &code_roots) {
                Ok(coverage) => {
                    print!("{}", gvpe_trace::req_coverage::render_markdown(&coverage));
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("错误：需求覆盖率盘点失败：{error}");
                    ExitCode::from(2)
                }
            }
        }
        other => {
            eprintln!("未知子命令：{other}");
            print_usage();
            ExitCode::from(2)
        }
    }
}

fn print_usage() {
    eprintln!(
        "gvpe-trace — GVPE 5D 追踪闭环门禁

用法：
  gvpe-trace check  [--repo <path>]   门禁检查（有 error 级发现则退出码 1）
  gvpe-trace report [--repo <path>]   生成 docs/07_traceability/TRACEABILITY.md
                      [--out <path>]
  gvpe-trace matrix [--repo <path>]   输出 JSON 追踪矩阵
  gvpe-trace index  [--repo <path>]   生成 docs/README.md 文档索引
  gvpe-trace fix-paths [--repo <path>] [--apply]
                      规划（默认预览）/ 应用失效文档路径的自动修复
  gvpe-trace known-gaps [--repo <path>]
                      盘点各 crate 的 KNOWN_GAPS 缺口登记形态 + 按规范审计不合规项
                      （只读报表，不改门禁、不改生成物）
  gvpe-trace req-coverage [--repo <path>]
                      盘点需求 ID 的三层覆盖率（设计 / 实现 / 测试），注释与元数据单独成桶
                      且不计入分子（只读报表，不改门禁、不改生成物）
"
    );
}
