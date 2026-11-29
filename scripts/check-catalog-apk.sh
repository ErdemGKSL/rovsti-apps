#!/usr/bin/env bash
# Kept for older callers: delegates to scripts/check-apk.sh (catalog + the four apps, or the given APKs).
exec "$(dirname "${BASH_SOURCE[0]}")/check-apk.sh" "$@"
