#!/usr/bin/env bash
# opencore 门禁脚本（本地执行，ADR-9）：
#   1. :opencore Kotlin 壳纯净度（零 UI / 零重型 JVM 依赖 / 仅 arm64-v8a / minSdk 29 / < 1500 行）
#   2. Apache-2.0 净室合规（LICENSE、workspace license、cargo metadata 全依赖零 GPL/AGPL/LGPL）
#   3. Rust workspace 的 fmt / clippy / test
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CORE="$ROOT/opencore"
SRC="$CORE/src/main"
BUILD="$ROOT/opencore/build.gradle.kts"
SETTINGS="$ROOT/settings.gradle.kts"
RUST_MANIFEST="$ROOT/rust/Cargo.toml"

fail=0

fail_gate() {
  echo "::error title=opencore purity gate::$1"
  fail=1
}

# ---------------------------------------------------------------------------
# 1. Kotlin 壳源码纯净度
# ---------------------------------------------------------------------------
if [ ! -d "$SRC" ]; then
  fail_gate "opencore/src/main is missing"
else
  # 旧搬运代码 / 旧包名必须不存在
  if [ -d "$SRC/java/com/movtery" ] || [ -d "$SRC/java/org/jackhuang" ]; then
    fail_gate "legacy moved code still present under :opencore/src/main/java"
  fi

  # Android UI（含 compose.runtime 一并禁止）与重型 JVM 依赖
  forbidden_imports=$(grep -rnE \
    "import (androidx\.compose|androidx\.activity|android\.widget\.Toast|android\.app\.Activity|okhttp3|io\.ktor|androidx\.room|com\.google\.gson|org\.apache\.commons|com\.tencent\.mmkv|kotlinx\.serialization|org\.jetbrains\.kotlinx\.serialization|org\.toml4j|com\.moandjiezana|com\.movtery\.|io\.github\.rosemoe)" \
    "$SRC" 2>/dev/null || true)
  if [ -n "$forbidden_imports" ]; then
    fail_gate "forbidden UI/heavy-dependency imports found in :opencore"
    echo "$forbidden_imports"
  fi
fi

# ---------------------------------------------------------------------------
# 2. Gradle 构建文件依赖 / 插件 / Android 基线
# ---------------------------------------------------------------------------
if [ ! -f "$BUILD" ]; then
  fail_gate "opencore/build.gradle.kts is missing"
else
  build_code=$(grep -vE '^[[:space:]]*(//|/\*|\*)' "$BUILD" || true)

  forbidden_deps=$(printf '%s\n' "$build_code" | grep -nE \
    "^[[:space:]]*(implementation|api|compileOnly|runtimeOnly|kapt|ksp|annotationProcessor|testImplementation)[[:space:]]*\(" \
    | grep -E "compose|ksp|room|okhttp|ktor|gson|commons|mmkv|toml4j|proxy[.-]client|maven[.-]artifact|serialization|parcelize|hilt|buildkeys" || true)
  if [ -n "$forbidden_deps" ]; then
    fail_gate "forbidden dependencies found in :opencore/build.gradle.kts"
    echo "$forbidden_deps"
  fi

  forbidden_plugins=$(printf '%s\n' "$build_code" | grep -nE \
    "alias\(libs\.plugins\.(ksp|compose|hilt)|id\(\"(com\.google\.devtools\.ksp|org\.jetbrains\.kotlin\.plugin\.(compose|kotlinx-serialization)|kotlin-parcelize|kotlinx-serialization|dagger\.hilt|com\.movtery\.buildkeys)" || true)
  if [ -n "$forbidden_plugins" ]; then
    fail_gate "forbidden Gradle plugins found in :opencore/build.gradle.kts"
    echo "$forbidden_plugins"
  fi

  if ! grep -qE "minSdk[[:space:]]*=[[:space:]]*29" "$BUILD"; then
    fail_gate ":opencore minSdk must be 29 (ADR-8)"
  fi

  if ! grep -q "arm64-v8a" "$BUILD"; then
    fail_gate ":opencore must restrict ABIs to arm64-v8a (ADR-8)"
  fi
fi

if [ ! -f "$SETTINGS" ]; then
  fail_gate "settings.gradle.kts is missing"
else
  if ! grep -qE 'include\(":opencore"\)' "$SETTINGS"; then
    fail_gate "settings.gradle.kts must include :opencore"
  fi
  legacy_modules=$(grep -nE 'include\(":(ZalithLauncher|LWJGL|LayerController|Terracotta|CardGrid|ColorPicker|Guide)"' "$SETTINGS" || true)
  if [ -n "$legacy_modules" ]; then
    fail_gate "legacy Zalith2 modules still registered in settings.gradle.kts"
    echo "$legacy_modules"
  fi
  for legacy_dir in ZalithLauncher LWJGL LayerController Terracotta CardGrid ColorPicker Guide; do
    if [ -d "$ROOT/$legacy_dir" ]; then
      fail_gate "legacy module directory still present: $legacy_dir/"
    fi
  done
fi

# Kotlin shell line-count target < 1,500 (see docs/ARCHITECTURE.md)
if [ -d "$SRC/java" ]; then
  kotlin_lines=$(find "$SRC/java" -name '*.kt' -type f -print0 2>/dev/null | xargs -0 -r cat | wc -l | tr -d '[:space:]')
  if [ "${kotlin_lines:-0}" -ge 1500 ]; then
    fail_gate "Kotlin shell is ${kotlin_lines} lines (must stay < 1500)"
  fi
fi

# ---------------------------------------------------------------------------
# 3. Apache-2.0 净室许可校验（零 GPL / AGPL / LGPL）
# ---------------------------------------------------------------------------
LICENSE_FILE="$ROOT/LICENSE"
if [ ! -f "$LICENSE_FILE" ] || ! grep -q "Apache License" "$LICENSE_FILE" || ! grep -q "Version 2.0" "$LICENSE_FILE"; then
  fail_gate "LICENSE must be Apache License 2.0"
fi
if [ -f "$LICENSE_FILE" ] && grep -qiE "GNU GENERAL PUBLIC LICENSE|GNU AFFERO GENERAL PUBLIC LICENSE" "$LICENSE_FILE"; then
  fail_gate "LICENSE must not contain GPL/AGPL text"
fi

# ---------------------------------------------------------------------------
# 4. Rust workspace：许可审计 + fmt + clippy + test
# ---------------------------------------------------------------------------
if [ ! -f "$RUST_MANIFEST" ]; then
  fail_gate "rust/Cargo.toml is missing"
else
  if ! grep -qE '^license[[:space:]]*=[[:space:]]*"Apache-2\.0"' "$RUST_MANIFEST"; then
    fail_gate 'rust/Cargo.toml must declare license = "Apache-2.0"'
  fi
  if ! command -v cargo >/dev/null 2>&1; then
    fail_gate "cargo not found in PATH"
  else
    PYTHON_BIN=""
    for cand in python python3; do
      if command -v "$cand" >/dev/null 2>&1 && "$cand" -c "import sys" >/dev/null 2>&1; then
        PYTHON_BIN="$cand"
        break
      fi
    done
    if [ -z "$PYTHON_BIN" ]; then
      fail_gate "python not found in PATH for Rust license audit"
    else
      if ! cargo metadata --manifest-path "$RUST_MANIFEST" --format-version 1 --locked | "$PYTHON_BIN" -c '
import json, re, sys
meta = json.load(sys.stdin)
copyleft = re.compile(r"\b(A?L?GPL|SSPL|EUPL|CC-BY-SA|MPL)\b", re.I)
bad = []
for p in meta.get("packages", []):
    lic = (p.get("license") or "").strip()
    if not lic:
        # Allow license-file only if explicitly reviewed; reject unknown by default.
        if not p.get("license_file"):
            bad.append((p["name"], p["version"], "<missing>"))
        continue
    # SPDX OR expressions: pass if at least one OR branch has no copyleft token.
    branches = [b.strip() for b in re.split(r"\bOR\b", lic)]
    if not any(not copyleft.search(b) for b in branches):
        bad.append((p["name"], p["version"], lic))
if bad:
    for item in bad:
        print(f"Forbidden copyleft/unknown crate license: {item[0]} {item[1]} -> {item[2]}", file=sys.stderr)
    sys.exit(1)
'; then
        fail_gate "Rust dependency graph contains forbidden copyleft/unknown license (Apache-2.0 clean-room policy)"
      fi
    fi
    if ! cargo fmt --manifest-path "$RUST_MANIFEST" --all --check; then
      fail_gate "cargo fmt --check failed"
    fi
    if ! cargo clippy --manifest-path "$RUST_MANIFEST" --all-targets -- -D warnings; then
      fail_gate "cargo clippy --all-targets -- -D warnings failed"
    fi
    if ! cargo test --manifest-path "$RUST_MANIFEST"; then
      fail_gate "cargo test failed"
    fi
  fi
fi

if [ "$fail" -ne 0 ]; then
  echo "opencore purity gate: FAILED (see docs/ARCHITECTURE.md)"
  exit 1
fi

echo "opencore purity gate: OK (kotlinLines=${kotlin_lines:-0})"
