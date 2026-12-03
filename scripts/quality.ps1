#requires -Version 5.1
<#
  质量巡检：一条命令跑完全部本地门，并汇总关键指标。

  用法：powershell -NoProfile -File scripts/quality.ps1
  说明：任一项失败不影响其余项执行，最后统一汇总并返回退出码（有失败则 1）。
        覆盖率与 Rust 测试较慢；只想过前端门时用 --fast 跳过 Rust 与覆盖率。
#>
param(
  [switch]$Fast
)

$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$results = New-Object System.Collections.ArrayList

function Invoke-Check {
  param(
    [string]$Name,
    [string]$File,
    [string[]]$Arguments,
    [string]$WorkDir = $root
  )
  Write-Host ""
  Write-Host "=== $Name ===" -ForegroundColor Cyan
  Push-Location $WorkDir
  $code = 1
  try {
    & $File @Arguments
    $code = $LASTEXITCODE
    if ($null -eq $code) { $code = 0 }
  } catch {
    Write-Host $_.Exception.Message -ForegroundColor Red
  } finally {
    Pop-Location
  }
  [void]$results.Add([pscustomobject]@{ 检查 = $Name; 结果 = $(if ($code -eq 0) { '通过' } else { '失败' }) })
}

$node = 'node'
$cargo = 'cargo'

Invoke-Check '类型检查' $node @('node_modules/typescript/bin/tsc', '-b', '--pretty', 'false')
Invoke-Check '前端静态检查' $node @('node_modules/eslint/bin/eslint.js', 'src')
Invoke-Check '单元测试' $node @('node_modules/vitest/vitest.mjs', 'run')
Invoke-Check '文件体积守卫' $node @('node_modules/vitest/vitest.mjs', 'run', 'src/lib/fileSize.test.ts')
Invoke-Check '版本一致性' $node @('scripts/check-version.mjs')
Invoke-Check '文档坏链' $node @('scripts/check-links.mjs')
Invoke-Check '文档格式' $node @('node_modules/markdownlint-cli2/markdownlint-cli2-bin.mjs', 'README.md', 'CHANGELOG.md', 'CONTRIBUTING.md', 'SECURITY.md', 'docs/**/*.md')

if (-not $Fast) {
  Invoke-Check '覆盖率门槛' $node @('node_modules/vitest/vitest.mjs', 'run', '--coverage')
  Invoke-Check 'Rust 格式' $cargo @('fmt', '--all', '--', '--check') (Join-Path $root 'src-tauri')
  Invoke-Check 'Rust 静态检查' $cargo @('clippy', '--lib', '--all-targets', '--', '-D', 'warnings') (Join-Path $root 'src-tauri')
  Invoke-Check 'Rust 测试' $cargo @('test', '--lib') (Join-Path $root 'src-tauri')
}

if (Test-Path (Join-Path $root 'dist')) {
  Invoke-Check '前端体积预算' $node @('scripts/check-bundle-size.mjs')
}

Write-Host ""
Write-Host "==== 质量巡检汇总 ====" -ForegroundColor Cyan
$failed = 0
foreach ($r in $results) {
  $color = if ($r.结果 -eq '通过') { 'Green' } else { 'Red'; }
  Write-Host ("{0,-14} {1}" -f $r.检查, $r.结果) -ForegroundColor $color
  if ($r.结果 -ne '通过') { $failed++ }
}

Write-Host ""
if ($failed -gt 0) {
  Write-Host "共 $($results.Count) 项,$failed 项失败。" -ForegroundColor Red
  exit 1
}
Write-Host "共 $($results.Count) 项,全部通过。" -ForegroundColor Green
