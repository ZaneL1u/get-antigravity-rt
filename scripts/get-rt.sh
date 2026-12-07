#!/bin/sh
# 一句话拿到 Antigravity refresh token（stdout 只输出 RT）：
#   RT=$(curl -fsSL https://raw.githubusercontent.com/ZaneL1u/get-antigravity-rt/main/scripts/get-rt.sh | sh)
# 传参数给 gar login，比如输出 JSON：
#   curl -fsSL .../get-rt.sh | sh -s -- --json
# 已安装 gar 时直接用；没装就临时下载一份（账号同样会保存，桌面版 / gar 都能看到）。
set -eu

REPO="ZaneL1u/get-antigravity-rt"
if command -v gar >/dev/null 2>&1; then
  exec gar login "$@"
fi

os=$(uname -s)
arch=$(uname -m)
if [ "$os-$arch" != "Darwin-arm64" ]; then
  echo "暂只提供 macOS Apple Silicon 与 Windows x64 版本（当前 $os-$arch）。" >&2
  exit 1
fi

bin="${TMPDIR:-/tmp}/gar-$$"
curl -fsSL "https://github.com/$REPO/releases/latest/download/gar-darwin-arm64" -o "$bin"
chmod +x "$bin"
xattr -d com.apple.quarantine "$bin" 2>/dev/null || true
trap 'rm -f "$bin"' EXIT
"$bin" login "$@"
