# ============================================================================
# gvpe-mock 跑测脚本
# ----------------------------------------------------------------------------
# 用途: 跑 `cargo test -p gvpe-mock`,输出人类可读报告 + 退出码语义。
# 设计: 不解析 cargo 文本输出(太脆弱),改走 cargo test 内置的 PASS/FAIL
#       摘要 + 退出码,再用 PowerShell 格式化尾部报告。
# 用法: pwsh ./crates/gvpe-mock/scripts/run_mock_tests.ps1
#       pwsh ./crates/gvpe-mock/scripts/run_mock_tests.ps1 -Verbose
# ============================================================================

[CmdletBinding()]
param(
    [switch]$NoBuild,    # 跳过 cargo build,直接 cargo test
    [switch]$AllFeatures
)

$ErrorActionPreference = 'Stop'

# 路径解析 —— 脚本位于 crates/gvpe-mock/scripts/,向上两级到 Physis 根
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot = Resolve-Path (Join-Path $ScriptDir '..\..\..') | Select-Object -ExpandProperty Path
$ReportPath = Join-Path $RepoRoot 'build_gvpe_mock.log'
$Stamp = Get-Date -Format 'yyyy-MM-dd HH:mm:ss'

Write-Host "=== gvpe-mock 跑测脚本 ===" -ForegroundColor Cyan
Write-Host "启动时间: $Stamp"
Write-Host "仓库根:   $RepoRoot"
Write-Host "日志文件: $ReportPath"

Push-Location $RepoRoot
try {
    if (-not $NoBuild) {
        Write-Host "`n[1/2] cargo build -p gvpe-mock --tests ..." -ForegroundColor Yellow
        $buildArgs = @('-p', 'gvpe-mock', '--tests')
        if ($AllFeatures) { $buildArgs += '--all-features' }
        cargo build @buildArgs 2>&1 | Tee-Object -FilePath $ReportPath
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build 失败,退出码 $LASTEXITCODE"
        }
    } else {
        Write-Host "[1/2] 跳过 cargo build (-NoBuild)" -ForegroundColor DarkYellow
    }

    Write-Host "`n[2/2] cargo test -p gvpe-mock ..." -ForegroundColor Yellow
    $argLine = 'test -p gvpe-mock'
    if ($AllFeatures) { $argLine += ' --all-features' }
    # `--no-fail-fast` 是 `cargo test` 自身的 flag,必须放在 `--` 之前
    # (放在 `--` 后会被传给 test binary,导致 Unrecognized option)。
    # 跑两个集成测试文件:
    #   - `ffi_surface` —— 5 入口 happy/boundary/error code
    #   - `error_code_matrix` —— 4 个 mock 钩子注入 + 7 错误码矩阵回归
    $argLine += ' --no-fail-fast --test ffi_surface --test error_code_matrix -- --test-threads=1'

    $outFile = "$ReportPath.test.out"
    $errFile = "$ReportPath.test.err"

    # 用 Start-Process 调 cmd.exe,让 cmd 把整条命令字符串按传统 shell 解析。
    # PowerShell 5.1 `& cargo @arr` 的 splat 行为在 native exe 上不稳定
    # (会把整串当单参数,触发 `unexpected argument '-p'`);`& cargo "$argLine"`
    # 在 PS 5.1 + native exe 上有引号传递 bug。`cmd.exe /c "..."` + Start-Process
    # 走 cmd.exe 自己的 argv 解析,行为稳定。
    $proc = Start-Process -FilePath 'cmd.exe' `
        -ArgumentList @('/c', "cargo $argLine") `
        -NoNewWindow -PassThru -Wait `
        -RedirectStandardOutput $outFile `
        -RedirectStandardError $errFile
    # `cmd.exe /c` 自身退出码 = cargo 退出码(per cmd.exe 语义)
    $testExit = $proc.ExitCode

    # 合并两个流到主报告(便于 tail -f / git diff)
    if ((Test-Path $outFile) -and (Test-Path $errFile)) {
        Get-Content $outFile, $errFile | Out-File -FilePath $ReportPath -Append -Encoding UTF8
    }

    # 摘要解析 —— cargo test 默认输出 "test result: ok. N passed; 0 failed; ..."
    if ((Test-Path $outFile) -and (Test-Path $errFile)) {
        $combined = (Get-Content $outFile -Raw) + "`n" + (Get-Content $errFile -Raw)
        $summaryLine = ($combined -split "`r?`n") |
            Where-Object { $_ -match '^test result:' } |
            Select-Object -Last 1
        if ($summaryLine) {
            Write-Host "`n=== 测试结果摘要 ===" -ForegroundColor Cyan
            Write-Host $summaryLine.Trim()
        } else {
            Write-Host "`n=== 警告: 未找到 'test result:' 摘要行 ===" -ForegroundColor Red
            Write-Host "--- stdout (last 20 lines) ---" -ForegroundColor DarkYellow
            Get-Content $outFile -Tail 20 | ForEach-Object { Write-Host $_ -ForegroundColor DarkYellow }
            Write-Host "--- stderr (last 20 lines) ---" -ForegroundColor DarkYellow
            if ((Get-Item $errFile).Length -gt 0) {
                Get-Content $errFile -Tail 20 | ForEach-Object { Write-Host $_ -ForegroundColor DarkYellow }
            }
        }
    } else {
        Write-Host "`n=== 警告: stdout/stderr 重定向文件未生成 ===" -ForegroundColor Red
    }

    if ($testExit -eq 0) {
        Write-Host "`nALL PASS" -ForegroundColor Green
    } else {
        Write-Host "`nFAIL —— cargo test 退出码 $testExit" -ForegroundColor Red
    }
    exit $testExit
}
finally {
    Pop-Location
}
