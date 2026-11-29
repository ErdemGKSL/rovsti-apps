#!/usr/bin/env bash
# Release APK of Rosty Phone (wrapper of scripts/build-apks.sh); output: $ROSTY_OUT_DIR/rosty-phone-release.apk.
exec "$(dirname "${BASH_SOURCE[0]}")/build-apks.sh" phone
