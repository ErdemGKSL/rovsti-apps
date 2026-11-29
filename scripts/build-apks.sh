#!/usr/bin/env bash
# Builds the release APKs of the Kotlin apps with one Gradle call and copies them to
# $ROSTY_OUT_DIR (default ~/Downloads) as rosty-<app>-release.apk.
# Usage: scripts/build-apks.sh [app ...]    apps: contacts phone messages stops (default: all four)
# Env:   ROSTY_FLAVOR=firebase   builds the firebase flavor of phone/messages (default plain)
#        ROSTY_BUILD_NUMBER=n    versionCode = 100 + n
#        ROSTY_OUT_DIR           output folder
#        ROSTY_DEV_SIGN=1        sign with the SDK debug key when there is no release key (-Prosty.devSign=true)
# Signing: the release key from scripts/signing.sh is exported for Gradle when its env file is readable;
# otherwise the build still runs and the APKs are unsigned (agent machine, CI). Passwords are never printed.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=android-env.sh
source "$ROOT/scripts/android-env.sh"
export JAVA_HOME="${JAVA_HOME:-/usr/lib/jvm/java-21-openjdk}"
[[ -d "$JAVA_HOME" ]] || unset JAVA_HOME

# Signing env: scripts/signing.sh exits when it cannot read the key, so probe it in a subshell first.
ROSTY_SIGNING_ENV_FILE="${ROSTY_SIGNING_ENV:-${ROVSTI_SIGNING_ENV:-${ROSTY_SIGNING_DIR:-${ROVSTI_SIGNING_DIR:-$HOME/ownCloud/Personal/rovsti}}/signing.env}}"
if [[ -r "$ROSTY_SIGNING_ENV_FILE" ]] && ( source "$ROOT/scripts/signing.sh" >/dev/null 2>&1 ); then
  # shellcheck source=signing.sh
  source "$ROOT/scripts/signing.sh"
  export ROSTY_KEYSTORE ROSTY_KEY_ALIAS ANDROID_STORE_PASSWORD ANDROID_KEY_PASSWORD
else
  echo "No readable release key: building without one (unsigned unless ROSTY_DEV_SIGN=1)."
fi

FLAVOR="${ROSTY_FLAVOR:-plain}"
case "$FLAVOR" in plain | firebase) ;; *) echo "ROSTY_FLAVOR must be plain or firebase" >&2; exit 2 ;; esac
CAP_FLAVOR="$(tr '[:lower:]' '[:upper:]' <<<"${FLAVOR:0:1}")${FLAVOR:1}"

if [[ $# -gt 0 ]]; then APPS=("$@"); else APPS=(contacts phone messages stops); fi
TASKS=()
for app in "${APPS[@]}"; do
  case "$app" in
    contacts | stops) TASKS+=(":$app:assembleRelease") ;;
    phone | messages) TASKS+=(":$app:assemble${CAP_FLAVOR}Release") ;;
    *) echo "no such app: $app (contacts phone messages stops)" >&2; exit 2 ;;
  esac
done

GRADLE_ARGS=(--no-daemon -q --max-workers=2)
if [[ "${ROSTY_DEV_SIGN:-}" == "1" ]]; then GRADLE_ARGS+=(-Prosty.devSign=true); fi
echo "Gradle: ${TASKS[*]}"
( cd "$ROOT/android" && ./gradlew "${GRADLE_ARGS[@]}" "${TASKS[@]}" )

OUT_DIR="${ROSTY_OUT_DIR:-$HOME/Downloads}"
mkdir -p "$OUT_DIR"
APKSIGNER="$(ls -d "$ANDROID_HOME"/build-tools/*/apksigner | sort -V | tail -1)"
failed=()
for app in "${APPS[@]}"; do
  dir="$ROOT/android/$app/build/outputs/apk"
  case "$app" in phone | messages) dir="$dir/$FLAVOR/release" ;; *) dir="$dir/release" ;; esac
  apk="$(find "$dir" -maxdepth 1 -name '*.apk' | head -1)"
  if [[ -z "$apk" ]]; then echo "No release APK for $app in $dir" >&2; failed+=("$app"); continue; fi
  out="$OUT_DIR/rosty-$app-release.apk"
  cp "$apk" "$out"
  echo "APK: $out ($(du -h "$out" | cut -f1))"
  "$APKSIGNER" verify --print-certs "$out" 2>/dev/null | grep -E "Signer.*certificate SHA-256" || true
done
if [[ ${#failed[@]} -gt 0 ]]; then echo "Failed: ${failed[*]}" >&2; exit 1; fi
echo "All APKs built."
