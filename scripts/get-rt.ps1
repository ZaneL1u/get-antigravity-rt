# 一句话拿到 Antigravity refresh token（输出只有 RT）：
#   $rt = irm https://raw.githubusercontent.com/ZaneL1u/get-antigravity-rt/main/scripts/get-rt.ps1 | iex
# 已安装 gar 就直接用；没装就下载到缓存目录（只在新版本发布时重新下载，离线也能用缓存）。
$ErrorActionPreference = 'Stop'
$repo = 'ZaneL1u/get-antigravity-rt'

$gar = Get-Command gar -ErrorAction SilentlyContinue
if ($gar) { & $gar.Source login; return }

$cache = Join-Path $env:LOCALAPPDATA 'get-rt\antigravity'
New-Item -ItemType Directory -Force -Path $cache | Out-Null

$tag = $null
try {
  $req = [System.Net.HttpWebRequest]::Create("https://github.com/$repo/releases/latest")
  $req.AllowAutoRedirect = $false; $req.Method = 'HEAD'; $req.Timeout = 8000
  $resp = $req.GetResponse(); $loc = $resp.Headers['Location']; $resp.Close()
  if ($loc -match '/tag/([^/]+)$') { $tag = $Matches[1] }
} catch { }

if ($tag) {
  $exe = Join-Path $cache "$tag\gar.exe"
  if (-not (Test-Path $exe)) {
    [Console]::Error.WriteLine("下载 gar $tag ...")
    $dir = Split-Path $exe
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    Invoke-WebRequest "https://github.com/$repo/releases/download/$tag/gar-windows-amd64.exe" -OutFile $exe -UseBasicParsing
    Get-ChildItem $cache -Directory | Where-Object { $_.Name -ne $tag } | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
  }
} else {
  $exe = Get-ChildItem $cache -Recurse -Filter gar.exe -ErrorAction SilentlyContinue | Sort-Object FullName | Select-Object -Last 1 -ExpandProperty FullName
  if (-not $exe) { throw '无法访问 GitHub，且没有缓存的 gar' }
}
& $exe login
