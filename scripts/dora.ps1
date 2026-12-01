#requires -Version 5.1
<#
  DORA 指标本地采集（近似）：发布频率与变更前置时间。
  失败率、恢复时间、返工率无法从 git 单独得出，需人工登记（见 docs/reference/dora-metrics.md）。

  用法：powershell -NoProfile -File scripts/dora.ps1 -Days 90
#>
param(
  [int]$Days = 90
)

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$since = (Get-Date).AddDays(-$Days).ToString('yyyy-MM-dd')
Write-Host "统计区间：$since 至 $((Get-Date).ToString('yyyy-MM-dd'))" -ForegroundColor Cyan

# 最近的版本 tag（兼容 v2.11.1 / V2.1.0Beta 两种历史命名）
$tags = git for-each-ref --sort=-creatordate --format='%(refname:short)|%(creatordate:short)' refs/tags |
  ForEach-Object {
    $parts = $_ -split '\|'
    if ($parts.Length -eq 2) { [pscustomobject]@{ Tag = $parts[0]; Date = $parts[1] } }
  } | Where-Object { $_.Tag -match '^[vV]?\d+\.\d+' }

$windowTags = $tags | Where-Object { $_.Date -ge $since }

Write-Host ""
Write-Host "发布次数（区间内 tag）：$($windowTags.Count)"

# 变更前置时间：相邻 tag 之间「首个提交 → tag 日期」的天数
$lead = @()
$sorted = $tags | Sort-Object Date
for ($i = 1; $i -lt $sorted.Count; $i++) {
  $prev = $sorted[$i - 1]
  $cur = $sorted[$i]
  if ($cur.Date -lt $since) { continue }
  $firstCommit = git log --since="$($prev.Date)" --until="$($cur.Date)" --reverse --format='%ad' --date=short 2>$null | Select-Object -First 1
  if ($firstCommit) {
    $span = (([datetime]$cur.Date) - ([datetime]$firstCommit)).TotalDays
    if ($span -ge 0) { $lead += [math]::Round($span, 1) }
  }
}

if ($lead.Count -gt 0) {
  $avg = ($lead | Measure-Object -Average).Average
  $sortedLead = $lead | Sort-Object
  $median = $sortedLead[[int][math]::Floor($sortedLead.Count / 2)]
  Write-Host ("变更前置时间：平均 {0} 天，中位 {1} 天（样本 {2}）" -f [math]::Round($avg, 1), $median, $lead.Count)
} else {
  Write-Host "变更前置时间：区间内没有可比对的 tag，无法统计"
}

$commits = (git rev-list --count --since="$since" HEAD)
Write-Host "区间内提交数：$commits"
Write-Host ""
Write-Host "人工指标（需登记）：变更失败率、服务恢复时间、返工率" -ForegroundColor Yellow
