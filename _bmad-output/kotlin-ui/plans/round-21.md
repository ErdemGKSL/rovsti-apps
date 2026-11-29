# Round 21 plan: E8 R1, release, profiles, docs (and one Turkish-locale fix from the X.4 shots)

Planned 2026-11-29 at base `53832390` (branch `ui-overhaul`). Epic: **E8. Release, profiles, docs, retiring GPUI from
the default build** (E1-E7 and X are done; E8's dependency row "all of E4-E7" holds). This round takes E8.1, E8.2,
E8.3, E8.4, E8.5, E8.8 and E8.7 (the checklist itself). **E8.6 (remove GPUI) stays `todo`**: AC0 of E8.7 says it may
only start after the owner has installed the release-signed Kotlin apps and signed the checklist off; the next planner
checks `docs/kotlin-ui/acceptance.md` for the sign-off line before planning it.

Owner rules stay in force:
- (a) every pushed page has the top-left glass back button and the full tab bar;
- (b) no `RustNative` call before `Rust.init`;
- (c) only `imeOverlapPadding`, never `imePadding` / `windowInsetsPadding(WindowInsets.ime)`;
- (d) R8 keep rules for anything reached by name (JNI, reflection, manifest), checked with `dexdump` on the release APK;
- GPL-3.0-or-later; Convx ports keep their header plus the "Ported from Convx" line; glisse ports carry the glisse MIT header;
- Turkish: every user-visible string in `res/values/strings.xml` with a natural `values-tr` entry (lint `MissingTranslation`);
- release builds only: every cargo command takes `--profile checks` or `--release`, Gradle uses `*Release*` tasks;
  never `cargo clean`, never delete `target/` itself; keep 6 GB free (`df -h .`).
- E6 / E6-WA (Messages) run on `messages-kotlin`; this round does not edit `android/messages/src/main` except where a
  step names it (the R8 and profile wiring is build-logic, so Messages gets it for free).

## State found (verified in code and PNGs, not trusted)

- `git status` clean; `stash@{0}` is the deprecated GPUI WIP, untouched. HEAD `53832390` closes X.4.
- **X.4 is done in code:** `contacts/.../card/CallPlan.kt`, `platform/.../telephony/CallStarter.kt`,
  `design/src/test/.../overlay/MenuOverSheetScrimTest.kt`, `catalog/src/test/.../GlassDestructiveContrastTest.kt`,
  `platform/src/test/.../identity/CallerIdsShortCodeTest.kt`, `rosty_core::caller_id::number_kind` (`caller_id.rs:53`,
  test `number_kind_table`).
- **E6-WA WA-R4 to WA-R7 are done** (the epics row still said "not planned yet"): merges `666d4e63`/`b925613c` (R4),
  `3f236015` (R5), `862eb988` (R6), `ed38828b` (R7) are in `ui-overhaul`; plans `e6wa-r4..r7.md` carry their evidence.
  Status updated in `epics.md` this round.
- **Disk:** 8.7 GB free (78 %). Biggest: `target/checks` 1.6G, `target/aarch64-linux-android` 1.0G, `android/stops/build`
  306M. Fine for this round; Step 4 (benchmark module) and Step 8 (four release APKs) must re-check and delete app
  `build/` dirs afterwards.
- **E8.1 is half there:** `build-logic/.../AndroidAppConventionPlugin.kt` already has R8 + `isShrinkResources`, arm64-v8a
  only in release, signing from `ROSTY_KEYSTORE`/`ANDROID_STORE_PASSWORD`/`ANDROID_KEY_PASSWORD`/`ROSTY_KEY_ALIAS`
  (unsigned when absent); the four apps use `versionCode = 100 + buildNumber` (`contacts/build.gradle.kts:20` etc.),
  `catalog` is `versionCode = 1`. **But** `scripts/build-apks.sh`, `scripts/build-release.sh` and `scripts/check-apk.sh`
  still build and check the **GPUI** apps through `gpuiforge` (`apps/*/gpuiforge.json`, `librosty_phone.so`,
  `RostyBridge` JNI symbols). The application ids match the GPUI apps (`apps/phone/gpuiforge.json` `application-id`
  `dev.rosty.phone`, same for the others), so in-place upgrade is possible if the signer is the same key.
- **E8.2 is half there:** per-module `proguard-rules.pro` keep only the WorkManager workers and the people provider by
  name; `:core-bridge` consumer rules keep `RustNative` and `RustEvents.onEvent`; `:platform` keeps two Firebase
  reflection targets. No package wildcards. **Missing:** the mapping check (no Gradle task reads `mapping.txt`;
  `grep mapping build-logic scripts` is empty) and a scripted `dexdump` check (rule d is manual today).
- **E8.3 missing:** no `androidx.profileinstaller`, no `baseline-prof.txt`, no `:benchmark` (ARCH section 2 line 66 and
  ARCH 631-632 plan it; SKILL `references/performance.md:177` says add profileinstaller explicitly and start with
  hand-written rules).
- **E8.4 half there:** `ContactsMigrationTest`, `PhoneMigrationTest`, `MessagesMigrationTest`, `StopsMigrationTest` load
  GPUI fixture data dirs; the `*ManifestTest`s pin components. Missing: one test that pins application id, prefs names,
  channel ids and component FQCNs against the GPUI hosts in one place, and `docs/kotlin-ui/upgrade.md`.
- **E8.5 missing:** `docs/architecture.md` still describes the GPUI/`rosty_android` JNI seam as current (lines 69-82);
  no glisse-header grep test.
- **E8.7:** `docs/kotlin-ui/acceptance.md` (129 lines) has only Contacts X.2/X.2b and Stops E7.13 sections.
- **E8.8:** `RostySdk.TARGET = 36`, `COMPILE = 37`, `MIN = 34`; no written review of API 37.

### Screenshots of the previous round (opened)

- `contacts/x2-share-still-menu-light.png`: the sheet keeps its own light surface under the "..." menu, the toggle thumb
  is white; X.4.1 fix holds. OK.
- `phone/x4-emergency-recents-fs2-light.png`: "112 / Emergency", "155 / Outgoing", no contact names; subtitles fit one
  line at fs2; the chip row scrolls (Incoming cut at the edge is the scroll affordance). OK.
- `phone/x4-emergency-incall-dark.png`: "112", "Emergency", timer, controls readable. OK.
- `contacts/x4-call-capsule-chevron-fs2-light.png`: the call capsule with chevron fits beside Message and WhatsApp.
  **Defect F21-1:** the "Open in Android Contacts" row truncates to "Open in Android Conta..." at fs2: a navigation row
  label must wrap to two lines, not ellipsize (layout rule: no clipping of a row's only label).
- `contacts/x4-call-source-sheet-tr-light.png` (Turkish): "Ara", "Mesaj", "WhatsApp sesli arama", "Vazgeç" are Turkish,
  but **defect F21-2:** English text from Rust shows on a Turkish phone: the WhatsApp line "On WhatsApp"
  (`rosty_app_core/src/contacts/whatsapp.rs:183`, `status_line`, also "Checking…", "Add the country code to check
  WhatsApp", the presence words from `presence_label`), the country names "Turkey" (`rosty_core::calling_code::
  country_line`, `calling_code.rs:230`, an English table), and the number type "Work"/"Mobile" in the card rows and in
  the call-source sheet rows (`ContactCardViewModel.kt:940-941`, `CallSourceSheet.kt:33` use `n.label` as given). This
  breaks the owner's Turkish rule and is fixed first (Step 1).

## Steps

### Step 1: Turkish words on the contact card (F21-2) and the wrapped Android Contacts row (F21-1)

1. Rust stops returning English sentences to the card; it returns kinds, Kotlin words them:
   - `rosty_app_core::contacts::whatsapp::status_line` -> a `WaStatus` enum (`OnWhatsApp`, `Online`, `LastSeen
     {at_ms}`, `Checking`, `NotOnWhatsApp`, `NeedsCountryCode`, the rest of today's branches one-to-one) serialised
     `#[serde(tag = "kind")]`; the old string stays as `line` (serde default) for one release so fixtures load, then is
     dropped in E8.6. Update `ops/contacts/wa.rs`, fixtures `contacts.wa_card.*.answer.json`, `OPS.md`, the Kotlin model
     in `:core-bridge` and `ContractFixturesTest`.
   - `country_line` answers also carry `iso` (`"TR"`); Kotlin names the country with
     `Locale("", iso).getDisplayCountry(appLocale)` (Turkish phone: "Türkiye"), English stays "Turkey" (pure helper
     `CountryNames.display(iso, locale)` in `:platform`, JVM test).
   - Number type labels: when a number has a provider type and no custom label, the label comes from Kotlin strings
     (`ContactsContract.CommonDataKinds.Phone.getTypeLabel` is English-only on some ROMs, so use our own
     `phone_type_mobile/work/home/...` in `values` and `values-tr`: "Cep", "İş", "Ev"...); a custom label is shown as
     typed. Check first where `n.label` is filled (`:platform` contacts repository) and fix it there so Phone and
     Messages get the same words. The call-source sheet rows use the same label.
   - Strings: "On WhatsApp" / "WhatsApp'ta", "Checking…" / "Denetleniyor…", "Add the country code to check WhatsApp" /
     "WhatsApp'ı denetlemek için ülke kodunu ekleyin", presence words ("online" / "çevrimiçi", "last seen %1$s" /
     "son görülme %1$s").
2. F21-1: the "Open in Android Contacts" row (`R.string.contacts_open_android_contacts`) wraps to at most two lines
   (`maxLines = 2`, no ellipsis on one line); grep the other single-label navigation rows of the card and Settings for
   `maxLines = 1` on a label that is the row's only text and give them the same rule.
3. Tests: `WaStatusTest` (Rust, every branch), `CountryNamesTest`, `PhoneTypeLabelTest` (tr and en),
   `ContactCardTurkishTest` (Robolectric, `values-tr`: card shows "WhatsApp'ta", "İş · Türkiye", sheet row "İş · +90 ...").
4. Goldens: re-record `contacts` `x4-call-source-sheet-*`, `x4-call-capsule-chevron-*`, the `e4.3-*` card shots that
   change (verify first, re-record only failures), Phone shots that show a number label. Open
   `x4-call-source-sheet-tr-light` (no English word left except proper names), `x4-call-capsule-chevron-fs2-light`
   ("Open in Android Contacts" on two lines, not cut), `e4.3-card-light` (English unchanged).

Acceptance: full `bash scripts/kotlin-ui-check.sh` green (Rust changed), lint `MissingTranslation` green, PNGs opened.

### Step 2: E8.1 release builds of the Kotlin apps (scripts)

1. `scripts/build-apks.sh` builds the **Kotlin** apps (default `contacts phone messages stops`, optional args), one
   Gradle call: `:contacts:assembleRelease :phone:assemblePlainRelease :messages:assemblePlainRelease :stops:assembleRelease`
   (also the `firebase` flavor of Phone/Messages when `ROSTY_FLAVOR=firebase`), with `ROSTY_BUILD_NUMBER` passed as the
   build number property the app modules already read. Signing: `source scripts/signing.sh` when the signing env is
   readable and export `ROSTY_KEYSTORE`, `ANDROID_STORE_PASSWORD`, `ANDROID_KEY_PASSWORD`, `ROSTY_KEY_ALIAS` for Gradle;
   when it is not (agent machine), build anyway. Copies to `$ROSTY_OUT_DIR` (default `~/Downloads`) as
   `rosty-<app>-release.apk`. The old gpuiforge loop moves to `scripts/legacy/build-gpui-apks.sh` (kept until E8.6);
   `scripts/build-release.sh` becomes a one-line wrapper of `build-apks.sh phone`.
2. AC1 "debug key when no release key": in `AndroidAppConventionPlugin`, when the release key env is missing, sign
   release with the SDK debug keystore (`~/.android/debug.keystore`, created by AGP) **only if** `-Prosty.devSign=true`
   is passed (the gate passes it, so agent APKs are installable for tests); without it the build stays unsigned as
   today. This is not a debug build (still `release`, R8, arm64).
3. `scripts/check-apk.sh` is rewritten for the Kotlin APKs (one or more paths, default the four release outputs):
   application id in `{dev.rosty.contacts, .phone, .messages, .stops}`; `versionCode >= 100` (`aapt2 dump badging`);
   signer via `apksigner verify --print-certs`: prints `SIGNED-RELEASE <sha256>` or `UNSIGNED-FOR-RELEASE` (debug
   cert `CN=Android Debug` or no signature) and exits non-zero on the latter only with `--require-release`; ABIs:
   exactly `lib/arm64-v8a/`; `librosty_ffi.so` exports the eight `RustNative` JNI symbols (reuse the loop in
   `check-catalog-apk.sh`, which then just calls `check-apk.sh` for catalog + the four apps); dexdump check from Step 3.
   The GPUI version moves to `scripts/legacy/check-gpui-apk.sh`.
4. `catalog`: `versionCode = 1` stays (never installed over anything); document in `toolchain.md` "Release signing".
5. Tests: `bash -n` / shellcheck (if present) on the scripts; run `build-apks.sh contacts` once with
   `ROSTY_OUT_DIR=$SCRATCH` and `check-apk.sh` on it; record the output (`UNSIGNED-FOR-RELEASE`, size).

Acceptance: `bash scripts/kotlin-ui-check.sh` green (it now calls `check-apk.sh` for all five APKs); `docs/kotlin-ui/
toolchain.md` "Release signing" and "Check script" describe the new scripts.

### Step 3: E8.2 R8 keep-rule proof (mapping check and dexdump)

1. `build-logic`: `CheckR8KeepsTask` (`@CacheableTask`), registered by the app convention plugin for every release
   variant as `check<Variant>R8Keeps`, wired after `minify<Variant>WithR8`, inputs: `mapping.txt`, the merged manifest
   (`process<Variant>MainManifest` output), a list of required classes. It fails when:
   - `dev.rosty.core.RustNative` or `RustEvents` is renamed, or any of their `native`/`onEvent` members is missing;
   - any class named in the merged manifest (`activity`, `service`, `receiver`, `provider`, `application`,
     `android:name` of meta-data that names a class, `WorkManager` workers reached by name) is renamed or absent from the
     dex (absent = not in `mapping.txt` as `name -> name:`);
   - a `@Serializable` model in `dev.rosty.core.model` lost its `$serializer` or `Companion.serializer()` (kotlinx rules
     ship with the library; the check proves they still apply).
   Pure parsing in a small `R8Mapping` object with JVM unit tests in `build-logic` (`R8MappingTest`: renamed class,
   kept class, missing member, inner class `$serializer`).
2. Audit every `proguard-rules.pro` / `consumer-rules.pro`: no package wildcard, each rule has a one-line reason; add a
   rule only where the check or dexdump proves a need (rule d). `:wa`, `:people`, `:shell`, `:map` have none today;
   confirm with the check.
3. `check-apk.sh` gains the dexdump step: `dexdump -l plain classes*.dex | grep "Class descriptor"` must contain
   `Ldev/rosty/core/RustNative;`, `Ldev/rosty/core/RustEvents;` and each manifest component; it prints counts.
4. The gate runs `check*R8Keeps` via `assembleRelease` (task dependency) for the four apps and catalog.
5. `docs/kotlin-ui/acceptance.md`: an "every app: first bridge call on a device" row (open the app cold, no crash,
   Diagnostics shows the Rust version) for E8.7.

Acceptance: gate green; a deliberately broken rule (remove the `RustNative` keep locally, not committed) makes
`checkReleaseR8Keeps` fail with the class name; recorded in the commit message.

### Step 4: E8.3 baseline profiles and the `:benchmark` module

1. `libs.versions.toml`: `androidx-profileinstaller` (latest stable known to the offline cache; check
   `~/.gradle/caches` / the registry first, do not invent a version) and `androidx-benchmark-macro-junit4`,
   `androidx-test-uiautomator`, `androidx-baselineprofile` plugin **only if** it resolves; otherwise hand-written rules
   alone (AC1 allows it).
2. Every app depends on `profileinstaller` (`implementation`, through the app convention plugin) and ships
   `src/main/baseline-prof.txt` with hand-written `HSPL` rules (SKILL `references/performance.md` 177 ff.): first screen
   of each app (`MainActivity`, `RostyRoot`, the root tab screen and its view model), `IosListRow`/row composables,
   `OverlayHost` + `IosContextMenu`, the backdrop/`liquidGlass` draw path, `:map` map node (Stops), the
   `RustNative.call` path and the JSON codecs. `:design` and `:map` ship library rules in
   `src/main/baseline-prof.txt` too (AGP merges them). A JVM test `BaselineProfileRulesTest` (`:testing` helper) checks
   that every class named in each file exists on the release classpath (catches renames).
3. `android/benchmark` (`com.android.test`, `targetProjectPath = ":phone"` plain flavour first, then one test class per
   app via `-Pbenchmark.target`), build type `benchmark` `initWith(release)` signed like release, `isDebuggable = false`:
   `StartupBenchmark` (cold, warm), `ListScrollBenchmark` (Recents, Contacts list, Messages inbox), `MenuOpenBenchmark`,
   `MapPanBenchmark`; plus a `BaselineProfileGenerator` for when a device exists. The gate only **compiles** it
   (`:benchmark:compileBenchmarkKotlin` or the AGP-equivalent task; find the real name with `./gradlew :benchmark:tasks`)
   - no device here. `settings.gradle.kts` includes it.
4. `docs/kotlin-ui/toolchain.md` "Performance": how to run the benchmarks and regenerate profiles on a device; acceptance
   row in E8.7 (cold start numbers recorded by the owner).
5. Disk: check `df -h .` before; the module adds a test APK only when assembled.

Acceptance: gate green; `unzip -l` of the Phone release APK shows `assets/dexopt/baseline.prof` (and `.profm`);
recorded in the commit.

### Step 5: E8.4 in-place upgrade proof and `upgrade.md`

1. `:testing` helper + one test per app, `UpgradeIdentityTest` (`contacts`, `phone`, `messages`, `stops`), each reading a
   small golden JSON committed beside it (`src/test/resources/upgrade/<app>.json`) that is **generated once from the
   GPUI side** (`apps/<app>/gpuiforge.json` application id, the ejected host's manifest component FQCNs under
   `apps/<app>/platforms/android/app/src/main/AndroidManifest.xml` if present, else `crates/rosty_android/kotlin`
   manifests, the SharedPreferences file names and notification channel ids the GPUI Kotlin host used). The test asserts
   the Kotlin app's `applicationId`, merged-manifest component names (or a deliberate rename listed with its migration),
   prefs names and channel ids are equal or covered by an existing migration (e.g. `WaPlaintextMigration`). Document how
   the JSON was produced in a header comment.
2. Keep the four `*MigrationTest`s; add the missing assertion each lacks (check: the role holder component for Phone and
   Messages, the trip file for Stops, the people provider authority for Contacts).
3. `docs/kotlin-ui/upgrade.md`: release-signed update steps (`build-apks.sh`, `check-apk.sh --require-release`,
   `adb install -r` or the file manager, same signer or Android refuses), and the after-update checks per app: role still
   held (Phone, Messages), WhatsApp still linked (connect key), scheduled SMS still fires, a running trip resumes,
   Favorites order kept, blocked numbers kept, notification channels keep their user settings. Rollback: the GPUI APKs
   (versionCode 1) cannot be installed over versionCode >= 100; the rollback is uninstall + data restore, written down.

Acceptance: gate green; `upgrade.md` linked from `docs/kotlin-ui/architecture.md` and `toolchain.md`.

### Step 6: E8.8 targetSdk 37 review

1. Review the API 37 behaviour changes (from the SDK's `platforms/android-37` release notes / `api-versions.xml` and
   AGP lint `targetSdk` checks; no web if the network blocks it, then say so) against: foreground-service types
   (`TripService` location, `WaCallService` phoneCall/microphone, `PeopleSync`), exact alarms (`CallReminders`,
   `TripAlarm`, scheduled SMS), full-screen intents (incoming call, alarm), predictive back (opt-in already), edge-to-edge,
   background activity starts (Handoff), and the 16 KB page size for `librosty_ffi.so` (`llvm-readelf -l` alignment of
   the release `.so`; add `-C link-arg=-Wl,-z,max-page-size=16384` to the Android cargo target if not 16 KB aligned).
2. Try `RostySdk.TARGET = 37` locally: `lintRelease` + unit tests. Decide: bump (if green and no behaviour change needs
   device proof) or keep 36; write the decision with the reasons in ARCH section 3 and
   `docs/kotlin-ui/decisions/targetsdk-37.md`.
3. If bumped: manifest tests updated, any new permission declared (rule: declare every permission a call needs).

Acceptance: gate green; decision record committed; the 16 KB check result recorded.

### Step 7: E8.5 docs and notices audit

1. `docs/architecture.md`: a top note that the UI is the Kotlin apps (`docs/kotlin-ui/architecture.md`); the GPUI host,
   `rosty_android` JNI seam and `apps/*` sections are marked "Historical (GPUI, retired; removed in E8.6)".
2. `CLAUDE.md` (E8.5 AC2): the Kotlin UI rules (owner rules a-d), "the only JNI crate the apps use is `rosty_ffi`", the
   gate is `scripts/kotlin-ui-check.sh`. Keep it short; it is the owner's file, so change only these lines and do not
   remove existing rules (the `rosty_android` rule stays until E8.6). If the session's permissions refuse the edit,
   write the proposed text into the step summary for the owner.
3. `android/THIRD_PARTY_NOTICES.md` audit: Convx, Kyant0 backdrop / AndroidLiquidGlass (Apache-2.0), compose-hig
   (Apache-2.0), glisse (full MIT text), Flamingo / MeloX / BitChord if any file came from them, Takumi, Coil, AndroidX /
   Compose (Apache-2.0 notice), kotlinx, Robolectric/Roborazzi are test-only (not listed). Cross-check with
   `./gradlew :phone:dependencies --configuration plainReleaseRuntimeClasspath` (group list only).
4. `:testing` JVM test `SourceHeadersTest` (runs in `:catalog` tests, reads `android/*/src/main`): every file that
   mentions `glisse` has the exact glisse header line; every file with "Ported from Convx" has the full attribution form
   with a path; every file under `design/.../backdrop/**` keeps its Apache-2.0 upstream header.
5. `docs/kotlin-ui/screenshots/`: refresh the contact sheet (`ContactSheetTask`) and the README of the folder.

Acceptance: gate green; `SourceHeadersTest` green and fails on a header-less copy (tried locally).

### Step 8: E8.7 acceptance checklist and close the round

1. `docs/kotlin-ui/acceptance.md`: one section per app (Contacts, Phone, Messages, Stops) plus "All apps", each a
   numbered list with expected result and a `[ ]` box, covering E8.7 AC1: cross-app handoff (same signer, `HANDOFF`),
   permission revocation rows (ARCH 7.5), Turkish vs English, Liquid glass look (backdrop refraction visible on tab bar,
   menus, sheets: the R3 glass bug), 120 Hz, incoming call on the lock screen, SMS role, FCM wake, trip and alarm under
   Doze, map pan speed, text selection toolbar and magnifier, IME on the HyperOS phone (rule c), cold start without
   `UnsatisfiedLinkError` (rule b), release-only install with `check-apk.sh --require-release`. Keep the existing
   X.2/X.2b/E7.13 sections. End with "Owner sign-off: ____ (date)"; E8.6 waits for it.
2. Full gate: `cargo fmt --all --check`, clippy and test `--profile checks` on the gate package set,
   `cargo check --release -p rosty_android --target aarch64-linux-android`, `bash scripts/kotlin-ui-check.sh` EXIT 0.
3. `scripts/build-apks.sh` for the four apps (+ catalog through the gate); `check-apk.sh` on each; record sizes, signer
   status, baseline profile presence, dexdump counts. Delete app `build/` dirs after if disk < 6 GB.
4. `epics.md`: E8.1-E8.5, E8.8 -> done (round 21) with Evidence lines; E8.7 -> "checklist written, waiting for owner";
   E8.6 stays todo. Next planner: E8.6 only after the sign-off line is filled; otherwise return the open owner items.

## Screenshot PNGs this round must open

`contacts/x4-call-source-sheet-{tr-light,light,dark}`, `contacts/x4-call-capsule-chevron-{fs2-light,light}`,
`contacts/e4.3-card-light` and any re-recorded card/Phone shot with a number label (Step 1). Steps 2-8 change no UI;
their goldens must verify unchanged.
