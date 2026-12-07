# Install gar — Get Antigravity RT CLI (Windows x64)
#   irm https://raw.githubusercontent.com/ZaneL1u/get-antigravity-rt/main/scripts/install.ps1 | iex
$ErrorActionPreference = 'Stop'
$repo = 'ZaneL1u/get-antigravity-rt'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\gar'
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$exe = Join-Path $dir 'gar.exe'
Write-Host "下载 gar-windows-amd64.exe ..."
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/gar-windows-amd64.exe" -OutFile $exe -UseBasicParsing
$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
if (-not (($userPath -split ';') -contains $dir)) {
  [Environment]::SetEnvironmentVariable('Path', ($userPath.TrimEnd(';') + ';' + $dir), 'User')
  $env:Path += ";$dir"
}
Write-Host "✓ 已安装 gar 到 $exe（新开终端即可使用 gar）"
