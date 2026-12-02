# Kotlin UI toolchain

Headless Android toolchain for the Kotlin UI (no Android Studio, no device).

## Setup (per session, idempotent)

```
scripts/android-setup.sh        # installs SDK into /opt/android-sdk, adds Rust android targets
source scripts/android-env.sh   # ANDROID_HOME, ANDROID_SDK_ROOT, ANDROID_NDK_HOME, PATH, cargo linkers
```

Installed: cargo-ndk 4.1.2 (`cargo install cargo-ndk --locked`, done by `android-setup.sh`; drives `:core-bridge:cargoBuildAndroid`), cmdline-tools rev 16111833, platform-tools 37.0.1, `platforms;android-37.0`,
`build-tools;37.0.0`, NDK `29.0.14206865`. Licenses are accepted with `yes | sdkmanager --licenses`.
Override with env: `ANDROID_HOME`, `PLATFORM`, `BUILD_TOOLS`, `NDK_MAJOR`, `NDK_PACKAGE`.
compileSdk must be 37 because Compose BOM 2026.09 libraries require it.
`android/local.properties` (git-ignored) holds `sdk.dir`; recreate with `echo sdk.dir=$ANDROID_HOME > android/local.properties`.

## Gradle root: `android/`

- Gradle 9.9.0 via wrapper (`./gradlew`). The preinstalled /opt/gradle 8.14.3 cannot load AGP 9;
  generate wrappers from an empty directory, not from `android/`.
- Versions live in `android/gradle/libs.versions.toml`: AGP 9.5.1, Kotlin 2.4.21 (AGP 9 built-in
  Kotlin, plus the `kotlin.plugin.compose` compiler plugin), Compose BOM 2026.09.00, coroutines 1.11.0,
  Robolectric 4.17, Roborazzi 1.77.0, Spotless 8.11.0 with ktlint 1.8.0 (`android/.editorconfig`;
  `@Composable` functions may be PascalCase).
- Convention plugins live in the included build `android/build-logic` (`rosty.android.library`,
  `rosty.android.app`, `rosty.compose`, `rosty.screenshots`). SDK levels (compileSdk 37, minSdk 34, targetSdk 36)
  are the `RostySdk` object there. `-PcomposeReports` writes Compose compiler reports and metrics to
  `<module>/build/compose_reports` (run `./gradlew :design:compileReleaseKotlin --no-build-cache --rerun -PcomposeReports`; a build-cache hit writes no reports); stability overrides go in `android/compose_stability.conf` (`//` comments only).
  Roborazzi writes goldens to `<module>/screenshots/`.
- Modules so far: `:design` (library), `:testing` (test-only library with `ShotTest`, `FixedClock`),
  `:catalog` (demo app, `dev.rosty.catalog`). Compose API checks are in [api-notes.md](api-notes.md).
- Modules are added in `settings.gradle.kts` (`include(":phone")`, ...; the layout is in [architecture.md](architecture.md) section 2). The toolchain was proven with a
  throwaway `:sample` module (Compose + Robolectric native graphics + Roborazzi screenshot, lint, assemble),
  then removed. Module recipe: apply `android.application`/`android.library`, `kotlin.compose`,
  `roborazzi`; `testOptions.unitTests.isIncludeAndroidResources = true`; tests use
  `@GraphicsMode(NATIVE)`, `@Config(sdk=[35], qualifiers="w411dp-h891dp-xxhdpi")`, and
  `captureRoboImage("build/outputs/roborazzi/<name>.png")`; open the PNG with the Read tool.
- Maven Central sometimes returns HTTP 429; retry (the check script does so) and keep `--max-workers=2`.

## Release signing (E4.1, E8.1)

`rosty.android.app` (`AndroidAppConventionPlugin`) signs the `release` build type when `ROSTY_KEYSTORE` (path of the `.jks`),
`ANDROID_STORE_PASSWORD` and `ANDROID_KEY_PASSWORD` are set; the key alias is `ROSTY_KEY_ALIAS` (default `rovsti`, the alias inside
the existing key). When one is missing, `assembleRelease` still succeeds and produces an unsigned APK, which is what CI and the
agent machine build. With `-Prosty.devSign=true` and no release key the same release build type (R8, arm64-v8a only) is signed
with the SDK debug keystore (`~/.android/debug.keystore`), so agent APKs are installable on a test device; `check-apk.sh` still
reports them as `UNSIGNED-FOR-RELEASE`. Passwords are never written to the repository.
Version: `versionCode = 100 + ROSTY_BUILD_NUMBER` (env, default 0) in the four apps; `catalog` keeps `versionCode = 1` (a test
harness, never installed over anything).

`scripts/build-apks.sh [contacts phone messages stops]` builds the apps in one Gradle call
(`:contacts:assembleRelease :phone:assemblePlainRelease :messages:assemblePlainRelease :stops:assembleRelease`;
`ROSTY_FLAVOR=firebase` builds the firebase flavor of Phone and Messages) and copies the results to `$ROSTY_OUT_DIR`
(default `~/Downloads`) as `rosty-<app>-release.apk`. When `scripts/signing.sh` can read the owner's signing env it exports the
four variables above for Gradle; otherwise it builds anyway (`ROSTY_DEV_SIGN=1` adds `-Prosty.devSign=true`).
`scripts/build-release.sh` is a wrapper of `build-apks.sh phone`. The old gpuiforge scripts were deleted in E8.6.

### Release key

All four apps are signed with one key: `~/ownCloud/Personal/rovsti/rovsti-release.jks`, alias `rovsti`, certificate
`CN=Rovsti throwaway, O=Rovsti, C=TR`, SHA-256 `df5123f5d10c3608ad257e43e927c7abb39a8198233a90a7bb818985e68d8fc5`. It
was made on the Windows PC on 2026-11-03 and the apps on the phone carry it, so APKs from any machine must use it or
Android refuses the update as a package conflict. `scripts/signing.sh` (sourced by the build scripts) loads
`ANDROID_STORE_PASSWORD` / `ANDROID_KEY_PASSWORD` from `signing.env` beside it, never printing them. Override the key
with `ROSTY_SIGNING_DIR` (folder with `rovsti-release.jks` + `signing.env`), or `ROSTY_SIGNING_ENV` / `ROSTY_KEYSTORE` /
`ROSTY_KEY_ALIAS`. The older Linux key (2026-10-27, SHA-256 `01bd06dd...89c1bb4`, in `~/.config/rovsti`) cannot update
the installed apps. Check the key of an installed app: `adb pull "$(adb shell pm path dev.rosty.phone | head -1 | cut -d: -f2)" installed.apk`,
then `apksigner verify --print-certs installed.apk` (the same works on any APK).

In-place update over the GPUI apps (same signer, `versionCode` 1 to >= 100), the after-update checks and the rollback:
[upgrade.md](upgrade.md); `UpgradeIdentityTest` in each app pins the identity.

## Check script

```
scripts/kotlin-ui-check.sh            # full gate
SKIP_GRADLE=1 scripts/kotlin-ui-check.sh   # Rust only
SKIP_RUST=1 scripts/kotlin-ui-check.sh     # Gradle only
RECORD=1 scripts/kotlin-ui-check.sh        # re-record screenshots instead of verifying
```

`scripts/check-apk.sh [--require-release] [apk ...]` (default: the catalog and the four release outputs; `check-catalog-apk.sh`
delegates to it) checks per APK: application id (`dev.rosty.catalog|contacts|phone|messages|stops`), `versionCode >= 100`
(catalog: 1), the signer (`SIGNED-RELEASE <sha256>`, or `UNSIGNED-FOR-RELEASE` for no signature or the debug certificate;
`--require-release` fails on the latter), only `lib/arm64-v8a/` native libraries, and the eight JNI exports of
`librosty_ffi.so`. The gate builds with `-Prosty.devSign=true` and runs it without `--require-release`.

Order (fail fast, prints `FAILED: <step>` and the command): `cargo fmt --all --check`,
`cargo test --profile checks -p rosty_core -p rosty_app_core -p rosty_geo -p rosty_tiles -p rosty_wa_proto -p rosty_wa_client -p rosty_ffi`,
`cargo check --release --target aarch64-linux-android -p rosty_ffi`, then in `android/`:
`spotlessCheck lintRelease testReleaseUnitTest :phone:testPlainReleaseUnitTest :phone:testFirebaseReleaseUnitTest :core-bridge:testRustBridge assembleRelease verifyRoborazziRelease :phone:verifyRoborazziPlainRelease`,
then `scripts/check-apk.sh` on the five release APKs (see below) and the orphan-golden check
(only `spotlessCheck` while no Android module exists).

### R8 keep proof (E8.2)

R8 renames what nothing references, and Rust (JNI), the system (manifest) and WorkManager (stored class names) reference
classes only by name. Two checks prove the names survive:

- `check<Variant>R8Keeps` (`build-logic/.../CheckR8KeepsTask.kt`, cacheable, registered for every minified release
  variant by `rosty.android.app`; `assemble<Variant>` depends on it). It parses `mapping.txt` (`R8Mapping`) and fails,
  naming the class, when `dev.rosty.core.RustNative` or `RustEvents` (or `RustEvents.onEvent`), a class in the merged
  manifest (application, activity, service, receiver, provider, activity-alias target, class-naming meta-data), a class a
  module names in `-keep class` (the WorkManager workers) is renamed, removed or absent, or when a `@Serializable` model in
  `dev.rosty.core.model` lost its `$serializer`, its `Companion` field or `Companion.serializer()`. The parser and the
  checks have JVM tests: `gradle :build-logic:convention:test` (the gate runs it).
- `scripts/check-apk.sh` runs `dexdump` on the packaged dex: `Ldev/rosty/core/RustNative;`, `RustEvents` and every manifest
  component descriptor must be there, with the eight `RustNative` external funs and `onEvent` by name. This also covers
  the `native` members, which `mapping.txt` does not list (a kept member without line numbers has no entry).

Rules: no package wildcards, one-line reason above each rule, add a rule only when one of the two checks fails without
it. `:core-bridge` keeps the JNI surface (`RustNative { *; }` and `RustEvents.onEvent`); the AGP default rules
(`proguard-android-optimize.txt`) already keep every class with `native` methods under its name, so removing the
`RustNative` line alone does not fail the check, while removing the `RustEvents` rule fails with
`RustEvents.onEvent was renamed`. `:wa`, `:people`, `:shell`, `:map` and `:design` have no rules. The catalog is not minified.

**Release builds only.** The checks never build debug Rust or debug APKs: a debug `librosty_ffi` is 90 MB per ABI and debug builds filled the disk,
which made agents delete `target/` and rebuild everything (40 to 70 minutes). Host Rust (tests, `cargoBuildHost`, which copies `target/checks/librosty_ffi.so`)
uses `[profile.checks]` in the root `Cargo.toml` (inherits release, `lto = false`, `codegen-units = 16`, `incremental = false` because incremental caches cost gigabytes of the small disk; unchanged crates are still not rebuilt, and fat LTO is not paid per test binary).
Android Rust is only type-checked with `cargo check --release`; Gradle builds the real arm64-v8a release library (`cargoBuildAndroidRelease`).
Unit tests and Roborazzi run on the release unit-test variant (`testReleaseUnitTest`, `verifyRoborazziRelease`; R8 does not run for unit tests, so results and goldens equal the debug ones).

**Never `cargo clean`, never delete `target/` or run `rm -rf android/**/build`.** Incremental release builds are fast; a clean one is not. If disk is low,
delete only `target/checks` or the `build/` of one Android module, never all of them.

## Performance (E8.3: baseline profiles and `:benchmark`)

**Profiles.** Every app depends on `androidx.profileinstaller` 1.4.1 (added by `rosty.android.app`), so a sideloaded APK,
which has no Play cloud profile, still installs its profile on first launch. AGP merges `src/main/baseline-prof.txt` of
each app with the ones of `:design` and `:map` (and the Compose libraries' own) into `assets/dexopt/baseline.prof` and
`baseline.profm`; check with `unzip -l <release apk> | grep dexopt`. The files are hand-written: per class an
`HSPL<class>;->**(**)**` rule (hot and startup methods) and a plain `L<class>;` line, for the first screen, the view
model and rows, `OverlayHost` and the context menu, the backdrop and `liquidGlass` draw path, the map node and tile
pipeline (Stops), and `RustNative`/`Rust`/the typed call codecs. No package wildcards. `BaselineProfileRulesTest` in each
module (helper `dev.rosty.testing.BaselineProfileRules`) fails and names every rule whose class no longer exists, so a
rename cannot leave a dead rule behind.

**Benchmarks.** `android/benchmark` is a `com.android.test` module (Macrobenchmark 1.5.0, UiAutomator 2.4.1) with one
build type, `benchmark` (not debuggable, falls back to the target's release variant, signed with the SDK debug key). The
target is Phone's `plain` flavour; `-Pbenchmark.target=:stops` (or `:contacts`, `:messages`) points it at another app.
The gate only compiles it (`:benchmark:compilePlainBenchmarkKotlin`); there is no device on the agent machine.

On a device or emulator (USB debugging on), install the target's release APK signed (`-Prosty.devSign=true` or the
release key), then:

```
cd android
./gradlew -Prosty.devSign=true :phone:installPlainRelease
./gradlew :benchmark:connectedPlainBenchmarkAndroidTest                      # all journeys
./gradlew :benchmark:connectedPlainBenchmarkAndroidTest \
  -Pandroid.testInstrumentationRunnerArguments.class=dev.rosty.benchmark.StartupBenchmark
./gradlew -Pbenchmark.target=:stops :benchmark:connectedPlainBenchmarkAndroidTest   # MapPanBenchmark on Stops
```

Journeys: `StartupBenchmark` (cold without compilation, cold and warm with the profile; the gap is what the profile
buys), `ListScrollBenchmark` (fling the first list), `MenuOpenBenchmark` (long press a row, open and close the menu),
`MapPanBenchmark` (pan the Stops map). Frame journeys report `frameDurationCpuMs` and `frameOverrunMs` p50/p90/p99;
budget 8.33 ms at 120 Hz (SKILL `references/performance.md`).

**Regenerating the profile on a device.** Run `BaselineProfileGenerator` for the app
(`-Pandroid.testInstrumentationRunnerArguments.class=dev.rosty.benchmark.BaselineProfileGenerator`); the result is
`*-baseline-prof.txt` under the module's `build/outputs/connected_android_test_additional_output/`. Merge its app and
`dev/rosty/design` lines into the module's `src/main/baseline-prof.txt` (keep the hand-written rules; run
`BaselineProfileRulesTest`), rebuild the release APK and re-run `StartupBenchmark`. E8.7 records the owner's cold-start
numbers (no profile, profile) per app.
