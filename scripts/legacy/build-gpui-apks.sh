#!/usr/bin/env bash
# LEGACY (GPUI apps, retired; kept until E8.6). The Kotlin apps use scripts/build-apks.sh and scripts/check-apk.sh.
# Builds signed release APKs for the Rosty apps, one after the other (Gradle
# builds cannot share a workspace), and copies them to ~/Downloads as
# rosty-<app>-release.apk. Signing uses the release key the installed apps
# carry (scripts/signing.sh: ~/ownCloud/Personal/rovsti by default, override with
# ROSTY_SIGNING_DIR); passwords are loaded from its signing.env and never printed. Usage: scripts/legacy/build-gpui-apks.sh [app ...]   (default: all apps)
# ROSTY_ABI=arm64-v8a limits the build to one ABI (real phones; halves the build).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
# shellcheck source=scripts/signing.sh
source "$ROOT/scripts/signing.sh"
trap 'rm -f "$ROOT"/apps/*/.gpuiforge-signing.json' EXIT

export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}"
export JAVA_HOME="${JAVA_HOME:-/usr/lib/jvm/java-21-openjdk}"
export PATH="$JAVA_HOME/bin:$PATH"
APKSIGNER="$(ls -d "$ANDROID_HOME"/build-tools/*/apksigner | sort -V | tail -1)"
OUT_DIR="${ROSTY_OUT_DIR:-$HOME/Downloads}"
LOG_DIR="${ROSTY_LOG_DIR:-$ROOT/target/apk-logs}"; mkdir -p "$LOG_DIR"
ABI_ARGS=(); [[ -n "${ROSTY_ABI:-}" ]] && ABI_ARGS=(--abi "$ROSTY_ABI")

if [[ $# -gt 0 ]]; then APPS=("$@"); else
  APPS=(); for dir in "$ROOT"/apps/*/; do APPS+=("$(basename "$dir")"); done
fi

failed=()
for app in "${APPS[@]}"; do
  echo "=== $app ==="
  dir="$ROOT/apps/$app"
  [[ -f "$dir/gpuiforge.json" ]] || { echo "no such app: $app" >&2; failed+=("$app"); continue; }
  config="$(signing_config "$dir")"
  if ! ( cd "$dir" \
      && rm -rf platforms/android/app/build/outputs/apk/release \
      && gpuiforge --config "$config" build android --release --signing configured "${ABI_ARGS[@]}" >"$LOG_DIR/$app.log" 2>&1 ); then
    echo "BUILD FAILED: $app (log: $LOG_DIR/$app.log)" >&2; tail -25 "$LOG_DIR/$app.log" >&2; failed+=("$app"); continue
  fi
  apk="$(find "$dir/platforms/android/app/build/outputs/apk/release" -name '*.apk' | head -1)"
  if [[ -z "$apk" ]]; then echo "No release APK for $app" >&2; failed+=("$app"); continue; fi
  out="$OUT_DIR/rosty-$app-release.apk"
  cp "$apk" "$out"
  echo "APK: $out ($(du -h "$out" | cut -f1))"
  "$APKSIGNER" verify --print-certs "$out" 2>/dev/null | grep -E "Signer.*certificate (DN|SHA-256)" || true
done

if [[ ${#failed[@]} -gt 0 ]]; then echo "Failed: ${failed[*]}" >&2; exit 1; fi
echo "All APKs built."
