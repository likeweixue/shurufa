#!/usr/bin/env bash
# 构建 macOS InputMethodKit 插件包：人民的输入法.app
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT="$ROOT/platforms/macos/build/人民的输入法.app"

echo "==> 构建 Rust 核心静态库"
cargo build --release --manifest-path "$ROOT/Cargo.toml" -p shurufa-core

echo "==> 编译 Swift InputMethodKit 宿主"
rm -rf "$OUT"
mkdir -p "$OUT/Contents/MacOS" "$OUT/Contents/Resources"
cp "$ROOT/platforms/macos/Info.plist" "$OUT/Contents/Info.plist"

swiftc -O \
  -import-objc-header "$ROOT/crates/core/include/shurufa.h" \
  "$ROOT/target/release/libshurufa_core.a" \
  "$ROOT/platforms/macos/Sources/main.swift" \
  "$ROOT/platforms/macos/Sources/ShurufaIM.swift" \
  -o "$OUT/Contents/MacOS/人民的输入法"

strip "$OUT/Contents/MacOS/人民的输入法"
echo "==> 完成：$OUT"
