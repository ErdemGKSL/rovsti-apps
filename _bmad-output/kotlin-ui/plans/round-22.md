# Round 22 plan: nothing left that an agent may start

Planned 2026-11-30 at base `95b00f0c` (branch `ui-overhaul`). Result: **done=true** (no steps).

## State found (verified in code and PNGs, not trusted)

- `git status` clean; `stash@{0}` is the deprecated GPUI layout WIP (left untouched, GPUI is retired).
- epics.md: E1-E5, X (X.1-X.5), E6, E6-WA (WA-R1..R7), E7 are done. E8: E8.1-E8.5 and E8.8 done in code:
  `android/build-logic/convention/src/main/kotlin/CheckR8KeepsTask.kt`, `R8Mapping.kt`, test `R8MappingTest.kt` (E8.2);
  `baseline-prof.txt` in design, map, contacts, phone, messages, stops and the `android/benchmark` module (E8.3);
  `docs/kotlin-ui/upgrade.md` (E8.4); `RostySdk.TARGET = 37` (E8.8); docs and notices (E8.5).
- **E8.7** is the owner's device checklist `docs/kotlin-ui/acceptance.md`; its sign-off line (line 241) is still
  `Owner sign-off: ____`. **E8.6** (remove GPUI from the default build) may start only after that line is filled
  (E8.7 AC0). Neither can be done by an agent on this machine (no phone, no release key).
- Owner fixes re-checked: (a) pushed Contacts settings pages show the top-left glass back button and the full tab bar
  (`android/contacts/screenshots/e4.15-name-format-light.png` opened: back chevron top-left, four-tab bar, Settings
  selected); (c) no `imePadding()` / `windowInsetsPadding(WindowInsets.ime)` call in `android/**/src/main` (only the
  explanatory KDoc in `design/.../text/ImeOverlap.kt`); (b) and (d) are guarded by the round-21 gate (`R8MappingTest`,
  `check-apk.sh` dexdump step).
- Disk: 4.3 GB free (89 %), below the 6 GB rule. Whoever runs the next build first deletes `target/debug`, then
  `target/checks` or one `android/<module>/build` (never all, never `target/` itself).

### Screenshots of the previous round (opened)

- `android/contacts/screenshots/x4-card-tr-light.png`: Turkish words from Rust ("WhatsApp'ta", "İş · Türkiye",
  "Cep · Türkiye", "Android Kişiler'de Aç"); action pills "Ara / Mesaj / WhatsApp" fit; nothing clipped. OK.
- `android/contacts/screenshots/x4-call-capsule-chevron-fs2-light.png`: at font scale 2 the action pills drop their
  labels (icons only), "Open in Android Contacts" wraps to two lines inside its row with the chevron centred. OK.
- No fixes needed.

## Next

- When the owner fills the sign-off line in `docs/kotlin-ui/acceptance.md`, the next planner plans **E8 R2 = E8.6**
  (workspace `default-members` without `apps/*`, `rosty_ui`, `rosty_wa_ui`, `liquid_glass_kit`; the owner's delete vs
  `legacy/` choice; `cargo test --workspace` no longer fetches gpui-fusion; retire the Rust side of `rosty_android`).
- Until then there is no story an agent may start; the workflow returns done=true.
