#!/bin/sh
# 一句话拿到 Antigravity refresh token（stdout 只输出 RT）：
#   RT=$(curl -fsSL getkey.sh/antigravity | sh)
# 传参数给 gar login，比如输出 JSON：  ... | sh -s -- --json
#
# 用的是 gar 命令行：已安装就直接用；没装就下载到缓存目录（只在新版本发布时重新下载，离线也能用缓存）。
# 账号同样会保存，桌面版 / gar 都能看到。
set -eu

REPO="ZaneL1u/get-antigravity-rt"
log() { printf '%s\n' "$*" >&2; }

if command -v gar >/dev/null 2>&1; then
  exec gar login "$@"
fi

case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) asset="gar-darwin-arm64" ;;
  *)
    log "暂只提供 macOS Apple Silicon 与 Windows x64 版本（当前 $(uname -s)-$(uname -m)）。"
    exit 1 ;;
esac

cache="${XDG_CACHE_HOME:-$HOME/.cache}/get-rt/antigravity"
mkdir -p "$cache"

# 最新版本号：读 releases/latest 的跳转地址，不走 API 限流
tag=$(curl -fsSI --max-time 8 "https://github.com/$REPO/releases/latest" 2>/dev/null \
  | tr -d '\r' | sed -n 's#^[Ll]ocation: .*/tag/##p' | tail -1) || tag=""

if [ -n "$tag" ] && [ -x "$cache/$tag/gar" ]; then
  bin="$cache/$tag/gar"
elif [ -n "$tag" ]; then
  log "下载 gar $tag（约 750 KB）..."
  tmp="$cache/.dl-$$"
  rm -rf "$tmp" && mkdir -p "$tmp"
  base="https://github.com/$REPO/releases/download/$tag/$asset"
  if ! curl -fsSL "$base.gz" 2>/dev/null | gunzip > "$tmp/gar" 2>/dev/null; then
    curl -fsSL "$base" -o "$tmp/gar"   # 旧版本没有 .gz
  fi
  chmod +x "$tmp/gar"
  xattr -d com.apple.quarantine "$tmp/gar" 2>/dev/null || true
  rm -rf "$cache/$tag" && mv "$tmp" "$cache/$tag"
  # 清掉旧版本
  for d in "$cache"/*/; do [ "${d%/}" = "$cache/$tag" ] || rm -rf "$d"; done
  bin="$cache/$tag/gar"
else
  # 拿不到版本号（离线 / GitHub 不通）就用缓存里最新的
  bin=$(ls -d "$cache"/*/gar 2>/dev/null | sort | tail -1)
  [ -n "$bin" ] || { log "无法访问 GitHub，且没有缓存的 gar"; exit 1; }
  log "离线模式：使用缓存的 $bin"
fi

exec "$bin" login "$@"
