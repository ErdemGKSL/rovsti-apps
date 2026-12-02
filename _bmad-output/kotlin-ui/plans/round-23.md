# Round 23 plan: E8 R2 = E8.6, delete GPUI (apps, GPUI crates, `rosty_android`)

Planned 2026-12-02 at base `d46d90a9` (branch `ui-overhaul`). Epic: **E8. Release, profiles, docs, retiring GPUI**.
E1-E7, X, E6-WA are done; in E8 only **E8.6** (todo) and **E8.7** (owner device run, waiting) are open. E8.6 was
blocked on the E8.7 sign-off, but the owner released it on 2026-12-02 ("gpui sil tamam, denerim bi ara", recorded in
`docs/kotlin-ui/acceptance.md` under "Sign-off" by commit `d46d90a9`): the GPUI apps and crates are **deleted**, not
moved to `legacy/`. The E8.7 device checklist stays open for the owner (do not touch its sign-off line).

Owner rules stay in force for every step:
- (a) every pushed page has the top-left glass back button and the full tab bar;
- (b) no `RustNative` call before `Rust.init`;
- (c) only `imeOverlapPadding`, never `imePadding` / `windowInsetsPadding(WindowInsets.ime)`;
- (d) R8 keep rules for anything reached by name, checked with `dexdump` (`scripts/check-apk.sh`);
- GPL-3.0-or-later; Convx / glisse headers on ported files;
- release builds only (`--profile checks` / `--release`, Gradle `*Release*` tasks); never `cargo clean`, never delete
  `target/` itself; keep 6 GB free.

## State found (verified, not trusted)

- `git status` clean. `stash@{0}` = "deprecated GPUI layout overhaul WIP": left alone (dropping a stash is the owner's
  call; it does not affect the build).
- Workspace (`Cargo.toml`): `members = default-members = ["apps/*", "crates/*", "services/*"]`; `[workspace.dependencies]`
  carries six `gpui*` git deps (gpui-fusion `d6c8412`), `liquid_glass_kit`, `rosty_ui`, `rosty_wa_ui`, `rosty_android`,
  `naga` (only `liquid_glass_kit` uses it), and `[patch.crates-io]` (gpui-fusion's patches: async-process, async-task,
  windows-capture, calloop). `[profile.release.package.*]` names gpui, gpui_wgpu, gpui_android, liquid_glass_kit,
  rosty_ui, rosty_phone and text/layout crates that may only come in through GPUI (taffy, cosmic-text, harfrust,
  rustybuzz, swash, zeno, tiny-skia; takumi may still pull some of them).
- GPUI code: `apps/{phone,messages,contacts,stops}` (458 tracked files, 17 MB, incl. `apps/phone/_bmad-output` 948 KB of
  BMAD history that `_bmad/custom/config.toml` still names as `output_folder`), `crates/rosty_ui`, `crates/rosty_wa_ui`,
  `crates/liquid_glass_kit`. `crates/rosty_android` (Rust + the GPUI host's Kotlin under `kotlin/dev/rosty/bridge`) is
  used only by `apps/*` and `rosty_wa_ui`; no Gradle file includes its Kotlin.
- Kept crates do not depend on any of them: `rosty_core`, `rosty_app_core`, `rosty_ffi`, `rosty_geo`, `rosty_tiles`,
  `rosty_wa_proto`, `rosty_wa_client`, `services/wa_gateway` (checked in each `Cargo.toml`). `rosty_app_core/tests/deps.rs`
  already bans the GPUI crates and `rosty_android` from `rosty_app_core`.
- **Live readers of the GPUI tree that would break on deletion** (must be frozen first):
  - `android/platform/src/test/.../system/permissions/HandoffPermissionsTest.kt:88,133` reads
    `apps/<app>/platforms/android/app/src/main/AndroidManifest.xml` and `apps/<app>/gpuiforge.json`.
  - `android/platform/src/test/.../PendingIntentContractTest.kt:18` reads 7 files of
    `crates/rosty_android/kotlin/dev/rosty/bridge` (ACTION/EXTRA constants; 14 actions).
  - `android/platform/src/test/.../PortInventoryTest.kt:15` lists that bridge dir against
    `docs/kotlin-ui/platform-port.md` "Bridge files".
  - `android/platform/src/test/.../files/NoMediaPermissionTest.kt:29` walks `apps/` (already tolerant of absence).
  - `android/phone/build.gradle.kts:79-84` and `android/messages/build.gradle.kts:79-84` pass
    `rosty.gpuiManifest` = the GPUI manifest to `PhoneManifestTest` / `MessagesManifestTest` (line 21/22) and declare it
    as a task input (a missing file fails configuration).
  - `scripts/gen-upgrade-golden.py` (one-shot generator, its docstring says never regenerate after E8.6).
  - `scripts/kotlin-ui-check.sh:15` has `-p rosty_android` in `RUST_PKGS`, lines 44-46 its aarch64 check.
  - GPUI-only scripts: `scripts/legacy/*`, `perf-build.sh`, `perf-run.sh`, `fix-eject-paths.sh`; `signing.sh`
    `signing_config()` and comments (gpuiforge.json); `setup-android.sh:24-28` installs gpuiforge.
- Comment-only mentions ("Ported from apps/...", "Rebuilt from apps/.../AndroidManifest.xml") in ~40 Kotlin main files:
  they are citations; they stay and are resolved by a note naming the last commit that has the GPUI tree.
- `rosty_core` "Not exposed" modules (ARCH 6.6, `docs/kotlin-ui/architecture.md:358`): grep of the kept crates shows
  `text_edit`, `text_view` are used only by `text_touch`; `text_touch`, `keypad_layout`, `gesture`, `bubble_gesture`,
  `zoom`, `perf` have no user; `small_text` is used by `scene.rs`, `call.rs`, `call_log.rs`, `setup.rs`; `text_scale` by
  `rosty_app_core/src/messages/prefs.rs`. Together the eight unused files are part of 4168 lines.
- Docs: `README.md` still describes the GPUI apps (lines 4-23, 72), `CLAUDE.md` has the GPUI rules (one GPUI source,
  gpui-fusion grep, liquid-glass-gpui skill, `rosty_ui` product choices, GPUiForge packages, `rosty_android` rules),
  `docs/architecture.md` "Why GPUI on Android works here" (line 9). GPUI-only docs: `docs/screenshots.md` +
  `docs/screenshots/` (5.1 MB), `docs/perf/*`, `docs/phone-build.md`, `docs/windows-build.md`,
  `docs/phone-motion-audit.md` (to be confirmed per file in step 5).
- Disk: **4.3 GB free (89 %)**, below the 6 GB rule. Biggest: `target/checks` 1.6G, `target/aarch64-linux-android`
  1.0G, `android/messages/build` 752M, `android/phone/build` 732M, `android/catalog/build` 628M.
- Previous round (22) made no screenshots; round 21's shots were opened and judged then. Nothing to fix from shots.
  Known flaky shot: `E513ShotTest` (`phone/e5.13-viewer-light.png`) under full-suite load (round 21 evidence).

## Steps

### Step 1: Freeze the GPUI-side evidence into test resources (nothing deleted yet)

Free disk first: delete `android/catalog/build` and `android/messages/build` (one module dir at a time, re-check
`df -h .` until >= 6 GB; delete `target/debug` if it exists; never `target/` itself).

- Create `android/platform/src/test/resources/gpui-frozen/` with a `README.md` saying: frozen copies of the GPUI side
  taken at commit `d46d90a9` (E8.6, round 23), never regenerated, read by the upgrade/contract tests only.
  - `<app>/AndroidManifest.xml` and `<app>/gpuiforge.json` for phone, messages, contacts, stops (copied byte for byte
    from `apps/<app>/platforms/android/app/src/main/AndroidManifest.xml` and `apps/<app>/gpuiforge.json`). If a
    `gpuiforge.json` holds a keystore path or signing data, blank those values (keep `permissions` and ids).
  - `bridge-intent-constants.txt`: one line `File.kt NAME="value"` for every `const val ACTION*/EXTRA*` literal of the
    7 files `PendingIntentContractTest.contract` names (generate it with a throw-away shell/python one-liner in the
    scratchpad; commit only the output).
  - `bridge-files.txt`: the sorted `*.kt` names in `crates/rosty_android/kotlin/dev/rosty/bridge`.
- `HandoffPermissionsTest`: read `gpui-frozen/<app>/...` instead of `../../apps/...` (one `private val frozen =
  File("src/test/resources/gpui-frozen")`).
- `PendingIntentContractTest`: build `gpuiContract(file)` from `bridge-intent-constants.txt`; `theGpuiSourcesAreThere`
  becomes "every contract file has lines in the frozen list"; `theContractIsNotEmpty` keeps `assertEquals(14, ...)`.
- `PortInventoryTest`: compare the doc table with `bridge-files.txt` instead of the directory listing.
- `NoMediaPermissionTest.theAppManifestsDeclareNone`: walk `../{phone,messages,contacts,stops}/src/main` (the Kotlin app
  manifests) plus `gpui-frozen`, and assert at least 4 manifests were found (today it silently passes on 0).
- `android/phone/build.gradle.kts` and `android/messages/build.gradle.kts`: `rosty.gpuiManifest` points at
  `platform/src/test/resources/gpui-frozen/<app>/AndroidManifest.xml` (same `inputs.file`).
- `android/testing/.../UpgradeGolden.kt` KDoc and the `scripts/gen-upgrade-golden.py` docstring: say the goldens were
  generated from the GPUI tree before E8.6 and are frozen (the script is deleted in step 2).

Tests: `:platform:testReleaseUnitTest --tests '*HandoffPermissionsTest' '*PendingIntentContractTest' '*PortInventoryTest'
'*NoMediaPermissionTest'`, `:phone:testPlainReleaseUnitTest --tests '*PhoneManifestTest'`,
`:messages:test*ReleaseUnitTest --tests '*MessagesManifestTest'`. Proof the GPUI tree is no longer read: temporarily
`mv apps crates/rosty_android` to the scratchpad, rerun those tests green, move them back (record the run).
Acceptance: `grep -rn '\.\./\.\./apps\|crates/rosty_android\|"apps/' android --include=*.kt --include=*.kts | grep -v
'^\S*: *\(//\|\*\)'` is empty; `bash scripts/kotlin-ui-check.sh` green.

### Step 2: Delete the GPUI apps and crates; workspace without gpui-fusion

- `git rm -r apps crates/rosty_ui crates/rosty_wa_ui crates/liquid_glass_kit` after moving
  `apps/phone/_bmad-output` with `git mv` to `_bmad-output/gpui-phone-history/` (keep the BMAD history), and set
  `_bmad/custom/config.toml` `output_folder`/`planning_artifacts`/`implementation_artifacts` to `{project-root}/_bmad-output`
  (`.../planning-artifacts`, `.../implementation-artifacts`), dropping the "ACTIVE APP" comment.
- Root `Cargo.toml`: `members = ["crates/*", "services/*"]`, drop `default-members` (same set now); remove the six
  `gpui*` deps and the comment above them, `liquid_glass_kit`, `rosty_ui`, `rosty_wa_ui`, `naga`, the whole
  `[patch.crates-io]` block and its comment, the `[profile.dev]` "gpui debug builds" comment (keep the settings),
  the release-profile comment about `gpui_android`'s `catch_unwind` (keep `panic` default: `rosty_ffi` also catches
  panics, check `crates/rosty_ffi/src` for `catch_unwind` and reword the comment to it), and
  `[profile.release.package.{gpui,gpui_wgpu,gpui_android,liquid_glass_kit,rosty_ui,rosty_phone}]`. For taffy,
  cosmic-text, harfrust, rustybuzz, swash, zeno, tiny-skia: keep an override only if `cargo tree --profile checks -i <name>
  -e normal` still finds it (via takumi); reword the comment to "Card Studio rendering (takumi)"; drop the rest.
  Remove workspace deps no member uses any more (check each with `grep -rn '<name>.workspace' crates services`).
- `Cargo.lock` rewritten by `cargo check --profile checks --workspace` (no gpui, liquid_glass_kit, naga).
- Scripts: `git rm -r scripts/legacy scripts/perf-build.sh scripts/perf-run.sh scripts/fix-eject-paths.sh
  scripts/gen-upgrade-golden.py`; `signing.sh`: drop `signing_config()` and the gpuiforge comments (check
  `grep -rn signing_config scripts` is empty first); `setup-android.sh`: drop the gpuiforge install block.
- New guard in `crates/rosty_app_core/tests/deps.rs` (or a new `tests/no_gpui.rs`): `include_str!("../../../Cargo.lock")`
  contains no `name = "gpui`, `"liquid_glass_kit"`, `"rosty_ui"`, `"rosty_wa_ui"`, `"naga"`; and
  `include_str!("../../../Cargo.toml")` contains no `gpui-fusion` and no `apps/*`.
- Disk: after this, `~/.cargo/git/checkouts/gpui-fusion-*` and the other gpui-fusion patch checkouts (accesskit,
  async-process, async-task, calloop, font-kit, scap, windows-capture) are unused; delete them only if no kept crate
  resolves them (`grep -c 'git+' Cargo.lock` lists the remaining git sources).

Checks: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --profile checks -- -D warnings`,
`cargo test --workspace --profile checks` (AC2: the whole workspace now, no gpui fetch: run with `CARGO_NET_OFFLINE=true`
after the lockfile update to prove it), `bash scripts/kotlin-ui-check.sh`.

### Step 3: Retire `rosty_android` (Rust side and the GPUI host Kotlin)

- `git rm -r crates/rosty_android`; remove `rosty_android` from `[workspace.dependencies]`.
- `scripts/kotlin-ui-check.sh`: drop `-p rosty_android` from `RUST_PKGS` and the guarded `cargo check --release
  --target aarch64-linux-android -p rosty_android` step (the `rosty_ffi` aarch64 check stays); replace the "deprecated
  GPUI crates ... excluded" comment with: the host tests now cover the whole workspace (`cargo test --workspace
  --profile checks`, `cargo clippy --workspace --all-targets --profile checks`), so `RUST_PKGS` can go if every member
  builds in the gate's time budget; keep the list only if `services/wa_gateway` tests exceed it (record the timing).
- `docs/kotlin-ui/platform-port.md`: a line above "Bridge files": "The GPUI bridge was deleted in E8.6 (round 23,
  last commit with it: `d46d90a9`); this table is the historical record, checked against
  `platform/src/test/resources/gpui-frozen/bridge-files.txt`."
- `crates/rosty_app_core/tests/deps.rs` keeps banning `rosty_android` (harmless, documents the rule).
- Check `scripts/check-ffi-exports.sh`, `check-apk.sh`, `build-apks.sh` and `android/**/proguard-rules.pro` for
  `rosty_android`, `dev.rosty.bridge` or `RostyBridge` references (rule d: no keep rule may name a class that no longer
  exists; `R8MappingTest` must still pass).

Checks: as step 2 plus `cargo check --release --target aarch64-linux-android -p rosty_ffi`.

### Step 4: Remove the GPUI-only `rosty_core` modules (ARCH 6.6 "Not exposed")

- Delete `text_edit`, `text_touch`, `text_view`, `keypad_layout`, `gesture`, `bubble_gesture`, `zoom`, `perf`
  (`crates/rosty_core/src/<m>.rs`, their `pub mod` lines and tests) after confirming each again with
  `grep -rn '\b<m>::\|mod <m>\|{[^}]*\b<m>\b' crates services --include=*.rs` and that no `rosty_ffi` op names them.
- Keep `small_text` (used by `scene`, `call`, `call_log`, `setup`) and `text_scale` (used by
  `rosty_app_core::messages::prefs`): write the reason in `docs/kotlin-ui/architecture.md` 6.6 in place of "They stay
  for the GPUI apps until E8 and are then deleted or kept only if another crate uses them."
- Then sweep the rest of `rosty_core/src/lib.rs` once: any module with no user outside its own file in the kept crates
  and not in an ARCH 6.6 row is listed in the step evidence; delete it only if it is clearly UI-only (GPUI layout,
  gestures, frame timing). Domain modules stay even when only tested.
- Drop `rosty_core` dependencies that became unused (e.g. check `unicode-segmentation` with
  `grep -rn unicode_segmentation crates/rosty_core/src`).

Checks: `cargo clippy --workspace --all-targets --profile checks -- -D warnings`, `cargo test --workspace --profile
checks`, the Gradle part of the gate (the FFI contract fixtures `crates/rosty_ffi/fixtures` must not change).

### Step 5: Docs, CLAUDE.md, README

- `CLAUDE.md` (this is the step E8.5 AC2 and CLAUDE.md itself announce: "the `rosty_android` rules above stay until E8.6
  removes it"): drop the "One GPUI source", "Never invent GPUI APIs", liquid-glass-gpui / `rosty_ui` product choices,
  "GPUiForge binary packages", `rosty_android` and "GPUI apps are retired" bullets; first line becomes "Rust monorepo of
  Android apps (Phone, Messages, Contacts, Stops): Kotlin + Jetpack Compose UI under `android/`, domain logic in Rust
  crates reached through `rosty_ffi`"; UI rule points at `.claude/skills/convx-motion-compose` and
  `docs/kotlin-ui/architecture.md`; the checks block becomes `bash scripts/kotlin-ui-check.sh` plus the two cargo lines
  with `--profile checks` and `cargo check --release -p rosty_ffi --target aarch64-linux-android`. Keep the Kotlin UI
  rules (a)-(d) (with "The only JNI crate is `rosty_ffi`" and without the E8.6 sentence), the licence line, the
  WhatsApp/tiles locality paragraph, disk and release-only rules.
- `README.md`: apps table points at `android/<app>`; layout tree = `android/` modules, `crates/*` (kept list),
  `services/wa_gateway`; build section = `scripts/android-setup.sh`, `scripts/build-apks.sh`, `scripts/check-apk.sh`;
  remove the GPUI/gpui-fusion/GPUiForge text.
- `docs/architecture.md`: delete "Why GPUI on Android works here" and the GPUI layer rows; keep the per-app decision
  records (AD-*) and the WhatsApp gateway sections, pointing UI questions to `docs/kotlin-ui/architecture.md`.
- GPUI-only docs: for each of `docs/screenshots.md` + `docs/screenshots/`, `docs/perf/*`, `docs/phone-build.md`,
  `docs/windows-build.md`, `docs/phone-motion-audit.md`, `docs/design/layout.md`, `docs/ux-audit.md`,
  `docs/phone-review-notes.md`: delete when it only describes the GPUI build or GPUI screens; otherwise add a one-line
  "historical (GPUI, removed in E8.6)" note. Record the decision per file in the step evidence; then
  `grep -rn '](\.\./\?docs/\|](docs/' --include=*.md .` finds no link to a deleted file (fix links).
- `docs/kotlin-ui/toolchain.md`, `docs/kotlin-ui/upgrade.md`, `docs/android.md`: remove instructions that build the GPUI
  apps; `upgrade.md` keeps the "GPUI build -> Kotlin build" update steps (the owner's phone still runs GPUI builds).
- `.claude/skills/liquid-glass-gpui`: **not** deleted (skill configuration; owner's call, listed below).

Checks: the gate (docs-only, but `PortInventoryTest` and the source-header test read docs).

### Step 6: Close E8.6: full gate, release APKs, guard, epics

- `df -h .` >= 6 GB (delete one `android/<module>/build` at a time as needed).
- `bash scripts/kotlin-ui-check.sh` EXIT 0 (record a rerun of `E513ShotTest` alone if it flakes, as in round 21).
- `ROSTY_DEV_SIGN=1 scripts/build-apks.sh` and `scripts/check-apk.sh` on the four APKs: sizes, dex class counts,
  RustNative exports and `baseline.prof` within a few percent of round 21's (27/28/28/27 MB; 7015/7505/8156/6024
  classes); dexdump still finds every required descriptor (rule d).
- Repo guard: `git ls-files | grep -E '^(apps/|crates/(rosty_ui|rosty_wa_ui|liquid_glass_kit|rosty_android)/)'` is empty;
  `grep -rln 'gpui' Cargo.toml Cargo.lock scripts android --include=*.kts --include=*.sh --include=*.toml` is empty
  (comments in Kotlin sources and docs are allowed).
- `_bmad-output/kotlin-ui/epics.md`: E8.6 -> done with this evidence; E8 table note: only E8.7 (owner device run) open.
  `docs/kotlin-ui/acceptance.md`: under the owner decision add "E8.6 done in round 23 (commit ...); the rollback is a
  GPUI APK built from `d46d90a9`".

## Open for the owner (not agent work)

- E8.7 device checklist and sign-off line (`docs/kotlin-ui/acceptance.md`).
- Whether to delete `.claude/skills/liquid-glass-gpui` (1.6 MB) and drop `stash@{0}` (GPUI layout WIP); both are left
  in place because they are agent configuration / unrecoverable state.

## r23-s5 decisions (docs without GPUI)

- Deleted: `docs/screenshots.md` + `docs/screenshots/baseline` (GPUI headless shot tool), `docs/perf/*` (GPUI frame recorder), `docs/phone-build.md` (gpuiforge build; its "Release key" section moved to `docs/kotlin-ui/toolchain.md`).
- Rewritten: `CLAUDE.md`, `README.md`, `docs/windows-build.md` (GPUI traps removed), top of `docs/android.md` (setup/build now `scripts/android-setup.sh`, `build-apks.sh`, `check-apk.sh`; eject, GPUI checks and text-field checklist removed).
- `docs/architecture.md`: "Why GPUI on Android works here", GPUI layer rows and GPUI text-field notes removed; AD-* and WhatsApp sections kept; UI questions point to `docs/kotlin-ui/architecture.md`.
- Historical one-line note added: `docs/design/layout.md` (Part 1 historical, Part 2 live spec), `docs/phone-motion-audit.md`, `docs/ux-audit.md`, `docs/phone-review-notes.md`, `docs/kotlin-ui/upgrade.md`.
- Link check: every relative markdown link of every tracked `*.md` resolves (0 broken), including links that pointed at the deleted files; `.claude/skills/liquid-glass-gpui` untouched.
