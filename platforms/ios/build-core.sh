#!/usr/bin/env bash
# 构建 iOS 版 Rust 核心静态库。完整键盘 App 打包与签名需在 Xcode 中进行。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
rustup target add aarch64-apple-ios
cargo build --release --manifest-path "$ROOT/Cargo.toml" \
  -p shurufa-core --target aarch64-apple-ios
echo "静态库：$ROOT/target/aarch64-apple-ios/release/libshurufa_core.a"
