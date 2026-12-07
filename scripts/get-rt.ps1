# 一句话拿到 Antigravity refresh token（输出只有 RT）：
#   $rt = irm https://raw.githubusercontent.com/ZaneL1u/get-antigravity-rt/main/scripts/get-rt.ps1 | iex
$ErrorActionPreference = 'Stop'
$repo = 'ZaneL1u/get-antigravity-rt'
$gar = Get-Command gar -ErrorAction SilentlyContinue
if ($gar) {
  & $gar.Source login
} else {
  $exe = Join-Path $env:TEMP "gar-$PID.exe"
  Invoke-WebRequest "https://github.com/$repo/releases/latest/download/gar-windows-amd64.exe" -OutFile $exe -UseBasicParsing
  try { & $exe login } finally { Remove-Item $exe -ErrorAction SilentlyContinue }
}
