# ============================================================================
# gvpe-it 跑测脚本
# ----------------------------------------------------------------------------
# 用途: 跑 `cargo test -p gvpe-it`,聚焦"跨 crate 数据流"集成测试。
# 设计: 复用 gvpe-mock 脚本的 cmd.exe 包装(绕开 PS 5.1 splat 在 native exe 上
#       的不稳定行为)。
# 用法: pwsh ./crates/gvpe-it/scripts/run_it_tests.ps1
#       pwsh ./crates/gvpe-it/scripts/run_it_tests.ps1 -NoBuild
#       pwsh ./crates/gvpe-it/scripts/run_it_tests.ps1 -AllFeatures
# ============================================================================

[CmdletBinding()]
param(
    [switch]$NoBuild,
    [switch]$AllFeatures
)

$ErrorActionPreference = 'Stop'

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot = Resolve-Path (Join-Path $ScriptDir '..\..\..') | Select-Object -ExpandProperty Path
$ReportPath = Join-Path $RepoRoot 'build_gvpe_it.log'
$Stamp = Get-Date -Format 'yyyy-MM-dd HH:mm:ss'

Write-Host "=== gvpe-it 跑测脚本 ===" -ForegroundColor Cyan
Write-Host "启动时间: $Stamp"
Write-Host "仓库根:   $RepoRoot"
Write-Host "日志文件: $ReportPath"

Push-Location $RepoRoot
try {
    if (-not $NoBuild) {
        Write-Host "`n[1/2] cargo build -p gvpe-it --tests ..." -ForegroundColor Yellow
        $buildArgs = @('-p', 'gvpe-it', '--tests')
        if ($AllFeatures) { $buildArgs += '--all-features' }
        cargo build @buildArgs 2>&1 | Tee-Object -FilePath $ReportPath
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build 失败,退出码 $LASTEXITCODE"
        }
    } else {
        Write-Host "[1/2] 跳过 cargo build (-NoBuild)" -ForegroundColor DarkYellow
    }

    Write-Host "`n[2/2] cargo test -p gvpe-it ..." -ForegroundColor Yellow
    $argLine = 'test -p gvpe-it'
    if ($AllFeatures) { $argLine += ' --all-features' }
    # `--no-fail-fast` 必须在 `--` 之前(cargo test 自身 flag)
    $argLine += ' --no-fail-fast --test cross_crate -- --test-threads=1'

    $outFile = "$ReportPath.test.out"
    $errFile = "$ReportPath.test.err"

    # cmd.exe /c 包装,绕开 PowerShell 5.1 splat 在 native exe 上的 bug。
    $proc = Start-Process -FilePath 'cmd.exe' `
        -ArgumentList @('/c', "cargo $argLine") `
        -NoNewWindow -PassThru -Wait `
        -RedirectStandardOutput $outFile `
        -RedirectStandardError $errFile
    $testExit = $proc.ExitCode

    if ((Test-Path $outFile) -and (Test-Path $errFile)) {
        Get-Content $outFile, $errFile | Out-File -FilePath $ReportPath -Append -Encoding UTF8
    }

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
