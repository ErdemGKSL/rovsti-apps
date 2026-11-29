#!/usr/bin/env bash
# Checks release APKs of the Kotlin apps (catalog and the four apps):
#   1. application id is one of dev.rosty.{catalog,contacts,phone,messages,stops};
#   2. versionCode >= 100 for the four apps (the catalog keeps 1);
#   3. signer: prints SIGNED-RELEASE <sha256> or UNSIGNED-FOR-RELEASE (no signature or the debug cert);
#      --require-release makes the latter an error;
#   4. only lib/arm64-v8a/ native libraries;
#   5. librosty_ffi.so exports the eight RustNative JNI symbols.
# Usage: scripts/check-apk.sh [--require-release] [apk ...]   (default: the five release outputs)
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
# shellcheck source=android-env.sh
source scripts/android-env.sh

REQUIRE_RELEASE=0
APKS=()
for arg in "$@"; do
  if [[ "$arg" == "--require-release" ]]; then REQUIRE_RELEASE=1; else APKS+=("$arg"); fi
done

BT="$(ls -d "$ANDROID_HOME"/build-tools/* 2>/dev/null | sort -V | tail -1)"
[[ -n "$BT" ]] || { echo "build-tools not found under $ANDROID_HOME" >&2; exit 1; }

if [[ ${#APKS[@]} -eq 0 ]]; then
  # Unsigned without a keystore (<m>-release-unsigned.apk), <m>-release.apk when signed. phone/messages have a plain flavor.
  find_apk() { # module, flavor dir ("" or plain), file stem
    local base="android/$1/build/outputs/apk/${2:+$2/}release" f
    for f in "$base/$3-release.apk" "$base/$3-release-unsigned.apk"; do
      [[ -f "$f" ]] && { echo "$f"; return; }
    done
    echo "$base/$3-release-unsigned.apk"
  }
  APKS=("$(find_apk catalog "" catalog)" "$(find_apk contacts "" contacts)" "$(find_apk stops "" stops)"
    "$(find_apk phone plain phone-plain)" "$(find_apk messages plain messages-plain)")
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
for APK in "${APKS[@]}"; do
  [[ -f "$APK" ]] || { echo "APK not found: $APK (run gradle assembleRelease)" >&2; exit 1; }
  name="$(basename "$APK")"
  badging="$("$BT/aapt2" dump badging "$APK")"
  id="$(sed -n "s/^package: name='\([^']*\)'.*/\1/p" <<<"$badging")"
  code="$(sed -n "s/^package: .*versionCode='\([0-9]*\)'.*/\1/p" <<<"$badging")"
  case "$id" in
    dev.rosty.catalog) min=1 ;;
    dev.rosty.contacts | dev.rosty.phone | dev.rosty.messages | dev.rosty.stops) min=100 ;;
    *) echo "$name: unexpected application id '$id'" >&2; exit 1 ;;
  esac
  [[ "${code:-0}" -ge "$min" ]] || { echo "$name: versionCode $code < $min" >&2; exit 1; }

  # Signer: a debug certificate or no signature at all is not a release signature.
  if certs="$("$BT/apksigner" verify --print-certs "$APK" 2>/dev/null)"; then
    sha="$(sed -n -E 's/^(Signer #1|V[0-9] Signer:?) certificate SHA-256 digest: //p' <<<"$certs" | head -1)"
    dn="$(sed -n -E 's/^(Signer #1|V[0-9] Signer:?) certificate DN: //p' <<<"$certs" | head -1)"
    if [[ "$dn" == *"Android Debug"* ]]; then signer="UNSIGNED-FOR-RELEASE (debug certificate)"; else signer="SIGNED-RELEASE $sha"; fi
  else
    signer="UNSIGNED-FOR-RELEASE"
  fi
  if [[ "$signer" == UNSIGNED* && $REQUIRE_RELEASE -eq 1 ]]; then
    echo "$name: $signer, but --require-release was given" >&2; exit 1
  fi

  listing="$(unzip -l "$APK")"
  grep -q "lib/arm64-v8a/librosty_ffi.so" <<<"$listing" || { echo "$name: missing lib/arm64-v8a/librosty_ffi.so" >&2; exit 1; }
  other="$(grep -oE 'lib/[^/]+/' <<<"$listing" | sort -u | grep -v '^lib/arm64-v8a/$' || true)"
  [[ -z "$other" ]] || { echo "$name: native libraries for other ABIs: $(tr '\n' ' ' <<<"$other")" >&2; exit 1; }
  dir="$tmp/$(basename "$APK" .apk)"
  mkdir -p "$dir"
  unzip -q -o "$APK" "lib/arm64-v8a/librosty_ffi.so" -d "$dir"
  bash scripts/check-ffi-exports.sh "$dir/lib/arm64-v8a/librosty_ffi.so"
  echo "$name: $id versionCode $code, $signer, arm64-v8a only, librosty_ffi.so exports ok"
done
