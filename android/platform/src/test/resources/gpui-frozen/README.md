# Frozen GPUI evidence

These files are frozen copies taken from commit d46d90a9 (E8.6, round 23), before the GPUI apps and
`crates/rosty_android` were deleted. They are never regenerated: the Kotlin tests compare the Kotlin build against
what the GPUI build declared, and the GPUI build no longer exists.

- `<app>/AndroidManifest.xml`: `apps/<app>/platforms/android/app/src/main/AndroidManifest.xml` (phone, messages,
  contacts, stops).
- `<app>/gpuiforge.json`: `apps/<app>/gpuiforge.json`. The keystore path is blanked; permissions and ids are kept.
- `bridge-intent-constants.txt`: one line `File.kt NAME="value"` for every `const val ACTION*` / `EXTRA*` literal in the
  seven bridge files that `PendingIntentContractTest` names.
- `bridge-files.txt`: the sorted `*.kt` names in `crates/rosty_android/kotlin/dev/rosty/bridge`.
