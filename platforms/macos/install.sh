#!/usr/bin/env bash
# 安装 macOS 输入法到用户目录（无需管理员权限）
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
APP="$ROOT/platforms/macos/build/人民的输入法.app"
DEST="$HOME/Library/Input Methods/人民的输入法.app"

if [ ! -d "$APP" ]; then
  echo "未找到 $APP，请先执行 platforms/macos/build.sh" >&2
  exit 1
fi

mkdir -p "$HOME/Library/Input Methods"
rm -rf "$DEST"
cp -R "$APP" "$DEST"
echo "已安装到 $DEST"
echo "请在「系统设置 → 键盘 → 输入法」中添加「输入法」，然后按 Ctrl+Space 切换。"
