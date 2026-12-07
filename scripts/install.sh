#!/bin/sh
# Install gar — Get Antigravity RT CLI (macOS Apple Silicon)
#   curl -fsSL getkey.sh/install/antigravity | sh
set -eu

REPO="ZaneL1u/get-antigravity-rt"
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) asset="gar-darwin-arm64" ;;
  *)
    echo "暂只提供 macOS Apple Silicon 与 Windows x64 版本（当前 $(uname -s)-$(uname -m)）。" >&2
    echo "Windows: irm getkey.sh/install/antigravity.ps1 | iex" >&2
    exit 1 ;;
esac

if [ -n "${GAR_INSTALL_DIR:-}" ]; then
  dir="$GAR_INSTALL_DIR"
elif [ -w /usr/local/bin ]; then
  dir="/usr/local/bin"
else
  dir="$HOME/.local/bin"
fi
mkdir -p "$dir"

if [ -L "$dir/gar" ]; then
  echo "桌面版已经装好了 gar（$dir/gar -> $(readlink "$dir/gar")），无需重复安装。" >&2
  exit 0
fi

tmp=$(mktemp)
echo "下载 gar（约 750 KB）..." >&2
base="https://github.com/$REPO/releases/latest/download/$asset"
if ! curl -fsSL "$base.gz" 2>/dev/null | gunzip > "$tmp" 2>/dev/null; then
  curl -fsSL "$base" -o "$tmp"   # 旧版本没有 .gz
fi
chmod +x "$tmp"
mv "$tmp" "$dir/gar"
xattr -d com.apple.quarantine "$dir/gar" 2>/dev/null || true
echo "✓ 已安装 $("$dir/gar" --version) 到 $dir/gar" >&2

case ":$PATH:" in
  *":$dir:"*) ;;
  *)
    echo "" >&2
    echo "$dir 还不在 PATH 里，执行一次：" >&2
    echo "  echo 'export PATH=\"$dir:\$PATH\"' >> ~/.zshrc && source ~/.zshrc" >&2 ;;
esac
