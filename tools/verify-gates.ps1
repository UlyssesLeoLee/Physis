<#
.SYNOPSIS
    一条命令复现本地全部门禁（fmt / clippy / test × 2 / 5D 追踪门禁 / 生成物逐字节 diff）。

.DESCRIPTION
    本脚本存在的理由：**门禁结论必须可被第三方一条命令复现**，而不是只存在于某次会话的
    终端输出里。CI（`.github/workflows/ci.yml`）是权威执行者；本脚本复现的是**本地可跑的那部分**
    （cross-platform 5 target 矩阵只能由 CI 覆盖，本脚本不覆盖，也不会声称覆盖）。

    门禁清单（顺序执行，**不并发** —— 并发 cargo 会抢 package cache 锁并触发
    `Parent-death guardian target registration timed out`）：

      1. fmt        cargo fmt --all -- --check
      2. clippy     cargo clippy --workspace --all-features --all-targets -- -D warnings
      3. test-all   cargo test --workspace --all-features（RUSTFLAGS="-D warnings"）
      4. test-nodef cargo test --workspace --no-default-features
      5. trace      cargo run -p gvpe-trace -- check --repo <repo>
      6. artifacts  重生成 TRACEABILITY.md / docs/README.md 并与入库版本逐字节比对

.PARAMETER Repo
    仓库根目录。默认取本脚本所在目录的上一级。

.PARAMETER Toolchain
    rustup 工具链版本，**必须显式指定**：rustup 按 cwd 解析 `rust-toolchain.toml`，
    在陈旧的主检出里跑会落到旧版工具链。默认 `1.98.1`（= workspace 的 `rust-version`）。

.PARAMETER TargetDir
    独立 `CARGO_TARGET_DIR`。**强烈建议指定**，否则与其它车道共享 target 目录会等锁。

.PARAMETER Skip
    跳过的门禁名（fmt / clippy / test-all / test-nodef / trace / artifacts）。

.EXAMPLE
    pwsh tools/verify-gates.ps1 -Repo D:\Physis\.worktrees\tune-5d -TargetDir D:\Physis\.worktrees\.target-verify

.NOTES
    退出码：0 = 全部门禁通过；1 = 至少一个门禁失败。
    本脚本**不做任何写库操作**：artifacts 门禁把生成物写到临时目录再比对，不覆盖入库文件。
#>
[CmdletBinding()]
param(
    [string]$Repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path,
    [string]$Toolchain = '1.98.1',
    [string]$TargetDir = '',
    [string[]]$Skip = @()
)

$ErrorActionPreference = 'Continue'
Set-StrictMode -Version Latest

# `pwsh -File` 传参会把 `-Skip a,b,c` 绑成**单个**元素 "a,b,c"，这里统一拆开。
$Skip = @($Skip | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ -ne '' })

$manifest = Join-Path $Repo 'Cargo.toml'
if (-not (Test-Path $manifest)) {
    Write-Error "找不到 Cargo.toml：$manifest"
    exit 2
}
if ($TargetDir -ne '') {
    $env:CARGO_TARGET_DIR = $TargetDir
}

# 工具链前缀：`+1.98.1`；Toolchain 传空串则不指定（退回 rustup 的 cwd 解析）。
# 注意：必须用 `@( if ... )` 包一层 —— 直接 `$tc = if (...) { @("+x") }` 会被
# PowerShell 的管道解包成**标量字符串**，随后 `@tc` splat 会把 "+1.98.1" 拆坏，
# cargo 报 `invalid toolchain name ''`。
$tc = @(if ([string]::IsNullOrWhiteSpace($Toolchain)) { } else { "+$Toolchain" })
Write-Host "repo=$Repo"
Write-Host "toolchain=$Toolchain (cargo 参数前缀: $($tc -join ' '))"
Write-Host "target_dir=$env:CARGO_TARGET_DIR"
Write-Host "skip=$($Skip -join ',')"

$logDir = Join-Path ([System.IO.Path]::GetTempPath()) 'gvpe-verify-logs'
New-Item -ItemType Directory -Path $logDir -Force | Out-Null
Write-Host "log_dir=$logDir"

$results = [System.Collections.Generic.List[object]]::new()

function Invoke-Gate {
    param(
        [Parameter(Mandatory)][string]$Name,
        [Parameter(Mandatory)][string[]]$CargoArgs,
        [hashtable]$Env = @{}
    )

    if ($Skip -contains $Name) {
        $results.Add([pscustomobject]@{ Gate = $Name; Exit = 'SKIPPED'; Seconds = 0 })
        Write-Host "[skip] $Name"
        return
    }

    $saved = @{}
    foreach ($k in $Env.Keys) {
        $saved[$k] = [Environment]::GetEnvironmentVariable($k)
        [Environment]::SetEnvironmentVariable($k, $Env[$k])
    }

    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    Write-Host "`n=== [$Name] cargo $($CargoArgs -join ' ') ==="
    # 输出重定向到日志文件（**用原生重定向 `>`，不要接管道**）：
    #   1. rustfmt 在 stable 上会为每个 crate 刷一串 "unstable features are only
    #      available in nightly" 警告，直接打到终端会把真正的结论淹掉；
    #   2. 给长 cargo 命令接 `| Select-Object -Last N` 之类的管道，会因管道缓冲让
    #      cargo 看起来「空闲挂起」—— 本项目曾两次因此误判卡死并取消任务。
    $log = Join-Path $logDir "$Name.log"
    & cargo @tc @CargoArgs > $log 2>&1
    $code = $LASTEXITCODE
    $sw.Stop()

    foreach ($k in $saved.Keys) {
        [Environment]::SetEnvironmentVariable($k, $saved[$k])
    }

    # 成功只回放尾部几行结论；失败回放更多，便于定位。
    $tail = if ($code -eq 0) { 12 } else { 60 }
    Write-Host "--- [$Name] exit=$code ($([int]$sw.Elapsed.TotalSeconds)s)  log=$log"
    Get-Content -LiteralPath $log -Tail $tail -ErrorAction SilentlyContinue |
        ForEach-Object { Write-Host "    $_" }

    $results.Add([pscustomobject]@{
        Gate    = $Name
        Exit    = $code
        Seconds = [int]$sw.Elapsed.TotalSeconds
        Log     = $log
    })
}

Invoke-Gate -Name 'fmt' -CargoArgs @(
    'fmt', '--manifest-path', $manifest, '--all', '--', '--check'
)

Invoke-Gate -Name 'clippy' -CargoArgs @(
    'clippy', '--manifest-path', $manifest, '--workspace',
    '--all-features', '--all-targets', '--locked', '-j', '2', '--', '-D', 'warnings'
)

Invoke-Gate -Name 'test-all' -CargoArgs @(
    'test', '--manifest-path', $manifest, '--workspace',
    '--all-features', '--no-fail-fast', '--locked', '-j', '2'
) -Env @{ RUSTFLAGS = '-D warnings' }

Invoke-Gate -Name 'test-nodef' -CargoArgs @(
    'test', '--manifest-path', $manifest, '--workspace',
    '--no-default-features', '--no-fail-fast', '--locked', '-j', '2'
)

Invoke-Gate -Name 'trace' -CargoArgs @(
    'run', '--quiet', '--manifest-path', $manifest, '-p', 'gvpe-trace', '--locked',
    '--', 'check', '--repo', $Repo
)

# ---- artifacts：重生成到临时目录并逐字节比对（不覆盖入库文件）----
if ($Skip -contains 'artifacts') {
    $results.Add([pscustomobject]@{ Gate = 'artifacts'; Exit = 'SKIPPED'; Seconds = 0 })
    Write-Host "[skip] artifacts"
}
else {
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("gvpe-verify-" + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $tmp -Force | Out-Null
    $genTrace = Join-Path $tmp 'TRACEABILITY.md'
    $genIndex = Join-Path $tmp 'README.md'

    Write-Host "`n=== [artifacts] 重生成并逐字节比对 ==="
    $artLog = Join-Path $logDir 'artifacts.log'
    & cargo @tc 'run' '--quiet' '--manifest-path' $manifest '-p' 'gvpe-trace' '--locked' '--' `
        'report' '--repo' $Repo '--out' $genTrace > $artLog 2>&1
    $repExit = $LASTEXITCODE
    & cargo @tc 'run' '--quiet' '--manifest-path' $manifest '-p' 'gvpe-trace' '--locked' '--' `
        'index' '--repo' $Repo '--out' $genIndex >> $artLog 2>&1
    $idxExit = $LASTEXITCODE

    $committedTrace = Join-Path $Repo 'docs/07_traceability/TRACEABILITY.md'
    $committedIndex = Join-Path $Repo 'docs/README.md'

    $code = 0
    if ($repExit -ne 0 -or $idxExit -ne 0) {
        Write-Host "生成失败：report=$repExit index=$idxExit"
        $code = 1
    }
    else {
        foreach ($pair in @(
                @{ Gen = $genTrace; Committed = $committedTrace; Label = 'TRACEABILITY.md' },
                @{ Gen = $genIndex; Committed = $committedIndex; Label = 'docs/README.md' }
            )) {
            $h1 = (Get-FileHash -LiteralPath $pair.Gen -Algorithm SHA256).Hash
            $h2 = (Get-FileHash -LiteralPath $pair.Committed -Algorithm SHA256).Hash
            if ($h1 -eq $h2) {
                Write-Host "OK  $($pair.Label)：逐字节一致 ($($h1.Substring(0, 12)))"
            }
            else {
                Write-Host "DIFF $($pair.Label)：生成物与入库版本不一致"
                Write-Host "     generated  = $h1"
                Write-Host "     committed  = $h2"
                $code = 1
            }
        }
    }
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
    $sw.Stop()
    $results.Add([pscustomobject]@{
        Gate    = 'artifacts'
        Exit    = $code
        Seconds = [int]$sw.Elapsed.TotalSeconds
        Log     = $artLog
    })
    Write-Host "--- [artifacts] exit=$code ($([int]$sw.Elapsed.TotalSeconds)s)  log=$artLog"
    if ($code -ne 0) {
        Get-Content -LiteralPath $artLog -Tail 40 -ErrorAction SilentlyContinue |
            ForEach-Object { Write-Host "    $_" }
    }
}

Write-Host "`n================ 门禁汇总 ================"
$results | Format-Table -AutoSize | Out-String | Write-Host

$failed = @($results | Where-Object { $_.Exit -ne 0 -and $_.Exit -ne 'SKIPPED' })
if ($failed.Count -gt 0) {
    Write-Host "失败门禁：$(($failed | ForEach-Object { $_.Gate }) -join ', ')"
    exit 1
}
Write-Host '全部门禁通过。'
Write-Host '注意：cross-platform 5 target 矩阵（含 macOS）本地无法复现，只能由 CI 覆盖。'
exit 0
