# Round 24 plan: nothing left for agents (E8.7 waits for the owner)

Planned 2026-12-02 at base `bdd9315c` (branch `ui-overhaul`). Owner message for this run: "gpui sil tamam, tmm denerim
bi ara" (delete GPUI, fine; I will try it on the phone some time). That deletion is E8.6, done in round 23.

## State found (verified in code, not trusted)

- `git status` clean. `stash@{0}` ("deprecated GPUI layout overhaul WIP") left alone: dropping it is the owner's call.
- Workspace `Cargo.toml`: `members = ["crates/*", "services/*"]`; `crates/` holds only `rosty_app_core`, `rosty_core`,
  `rosty_ffi`, `rosty_geo`, `rosty_tiles`, `rosty_wa_client`, `rosty_wa_proto`. No `apps/` directory.
- `git ls-files | grep -E '^(apps/|crates/(rosty_ui|rosty_wa_ui|liquid_glass_kit|rosty_android)/)'` is empty;
  `grep -rln gpui Cargo.toml Cargo.lock scripts` is empty; `crates/rosty_app_core/tests/no_gpui.rs` guards it.
- Remaining `gpui` strings under `android/` are comments citing the GPUI build's behaviour (e.g.
  `platform/.../notify/PlatformChannels.kt`, `stops/.../saved/SavedTransfer.kt`) and the frozen test fixtures; no
  import, dependency or module. Intended (round 23 decision).
- `epics.md`: E1-E7, X, E6-WA and E8.1-E8.6, E8.8 are done (E1.5 is "replaced" by E1.24-E1.26). The only open story is
  **E8.7**, the owner's device run: `docs/kotlin-ui/acceptance.md` "Sign-off" line is still blank. Agents cannot do it
  (no physical device).
- No screenshots were made since round 23's closing step (which only rebuilt APKs and ran the gate); nothing to fix.

## Steps

None. Every epic an agent can work on is done; the planner returns `done=true`.

## For the owner

- Install the four release APKs (`scripts/build-apks.sh` output, round 23 step 6) over the old apps and walk through
  `docs/kotlin-ui/acceptance.md`; fill the sign-off line, or report what fails so the next round can plan fixes.
- Rollback: a GPUI APK can still be built from commit `d46d90a9`.
