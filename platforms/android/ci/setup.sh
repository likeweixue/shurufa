#!/usr/bin/env bash
# GitHub Actions Ubuntu runner 上准备 Android SDK / NDK 与 Gradle 8.9
set -euo pipefail

SDK="${ANDROID_HOME:-/usr/local/lib/android/sdk}"
export ANDROID_HOME="$SDK"
export ANDROID_SDK_ROOT="$SDK"
echo "Android SDK: $SDK"

SDKMANAGER="$(find "$SDK/cmdline-tools" -name sdkmanager -type f 2>/dev/null | head -1 || true)"
if [ -z "$SDKMANAGER" ]; then
  echo "未找到 sdkmanager，请检查 runner 的 Android SDK 环境" >&2
  exit 1
fi

if [ ! -d "$SDK/platforms/android-34" ]; then
  yes | "$SDKMANAGER" --sdk_root="$SDK" "platforms;android-34" > /dev/null
fi

NDK_DIR="$(find "$SDK/ndk" -maxdepth 1 -mindepth 1 -type d 2>/dev/null | sort -V | tail -1 || true)"
if [ -z "$NDK_DIR" ]; then
  yes | "$SDKMANAGER" --sdk_root="$SDK" "ndk;26.3.11579264" > /dev/null
  NDK_DIR="$SDK/ndk/26.3.11579264"
fi
echo "Android NDK: $NDK_DIR"
echo "ANDROID_NDK_HOME=$NDK_DIR" >> "$GITHUB_ENV"

if [ ! -d /tmp/gradle-8.9 ]; then
  curl -fsSL https://services.gradle.org/distributions/gradle-8.9-bin.zip -o /tmp/gradle.zip
  unzip -q /tmp/gradle.zip -d /tmp
fi
echo "/tmp/gradle-8.9/bin" >> "$GITHUB_PATH"
