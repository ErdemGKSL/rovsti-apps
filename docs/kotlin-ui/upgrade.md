# In-place upgrade from the GPUI apps (E8.4)

> Since E8.6 the GPUI sources named in the "Golden source" column (`apps/<app>`, `crates/rosty_android/kotlin`) no longer exist in the tree; the golden JSON files are the record, and a deliberate change is a reasoned line in them.

The Kotlin apps are **updates** of the installed GPUI apps, not new installs: same `applicationId`, same release key, a
higher `versionCode`. Android then keeps the private storage, the granted permissions, the default-app roles and the
per-channel notification settings. This page says what the tests pin, how to install the update, what to check on the
phone afterwards, and how to go back. Background: [architecture.md](architecture.md) (section 7), signing and build
scripts: [toolchain.md](toolchain.md).

## What the tests pin

`UpgradeIdentityTest` in each of `:contacts`, `:phone`, `:messages` and `:stops` reads
`android/<app>/src/test/resources/upgrade/<app>.json` and runs `UpgradeGolden.assertKept` (`android/testing`) against the
merged **release** manifest and the platform tables:

| Identity | Golden source (GPUI side) | Assertion |
|---|---|---|
| `applicationId` | `apps/<app>/gpuiforge.json` `application-id` | the merged manifest's `package` is equal |
| Components | `apps/<app>/platforms/android/app/src/main/AndroidManifest.xml` | every activity, alias, service, receiver and provider exists with the same FQCN, kind, exported flag and authorities, unless `renamed` / `droppedComponents` names it with a reason |
| SharedPreferences | `getSharedPreferences` calls of `crates/rosty_android/kotlin` and the GPUI host | the name is in `PlatformPrefs.ALL`, or listed in `droppedPrefs` with a reason (`gpui-notifications`, Phone) |
| Notification channels | `NotificationChannel(...)` calls of the same sources | the id and importance equal `PlatformChannels.all` (a changed id or importance loses the user's own settings); `droppedChannels` lists the rest |

The `*ManifestTest`s keep the finer detail (intent filters, permissions); the `*MigrationTest`s load the GPUI data files
(`prefs.json`, `trip.json`, ...) through the Rust core and also check the golden's `dataFiles`, role components
(Phone: the dialer and `RostyInCallService`; Messages: the four SMS role components), the trip file (Stops) and the
people provider authority (Contacts).

The golden is **generated once** from the GPUI sources by `python3 scripts/gen-upgrade-golden.py`; the hand-written keys
(`dataFiles`, `roleComponents`, `providers`, `renamed`, `dropped*`) are preserved on a re-run. E8.6 removed the GPUI
sources: the files are now plain data and the script is history. A deliberate change is a line with a reason in the JSON,
never an edited expectation in the test.

## Installing the update (release-signed)

1. Build with the owner's key: `scripts/build-apks.sh` (it reads the signing env through `scripts/signing.sh`; the
   GPUI apps were signed by the same `rovsti-release.jks`, alias `rovsti`). Without the key the APKs are unsigned or
   debug-signed and **Android refuses them over the release install** (`INSTALL_FAILED_UPDATE_INCOMPATIBLE`).
2. `scripts/check-apk.sh --require-release` on the four APKs: it prints `SIGNED-RELEASE <sha256>`, `versionCode >= 100`,
   arm64 only, the JNI symbols and every manifest component class in the dex (R8 proof).
3. Install each over the old app: `adb install -r rosty-<app>-release.apk`, or copy the APK to the phone and open it in
   the file manager (allow installs from that source). Do **not** uninstall first: that deletes the data this page is
   about. Install order does not matter; the signature permissions (`HANDOFF`, `WA_LINK`, `READ_PEOPLE`) are shared by
   whichever app is installed first and stay valid across the update.
4. Open each app once. Rust starts (`Rust.init`) before any screen reads the data directory.

## After the update, per app

| App | Check |
|---|---|
| All | the app opens without a permission re-prompt; Settings, Apps, Rosty `<app>`, Permissions are unchanged; the launcher label and icon are the same |
| Phone | still the default phone app (Settings, Default apps); an incoming call rings the new in-call UI; Favorites (speed dial) keep their order and names; blocked numbers are still blocked; quick replies and call notes are there; the WhatsApp link (connect key) is still linked |
| Messages | still the default SMS app; a test SMS arrives and notifies; a scheduled SMS (Settings, Scheduled) still fires, and after a reboot too; drafts and the WhatsApp link are there |
| Contacts | contact list, groups, trash and preferences load; birthday reminders still fire; the people cache is readable from Phone (WhatsApp names and photos show in Phone) |
| Stops | a running trip resumes (the notification is back and the destination alarm still rings); saved places, history and the offline map areas are there |
| Notifications | Settings, Notifications, Rosty `<app>`: the channels keep the sound and importance the user set (ids: `messages`, `birthdays`, `reminders`, `message_reminders`, `wa_calls`, `wa_missed`, `trip`, `trip_alarm_v2`, `trip_problem`, `ongoing`, `incoming`, `missed_calls`) |

Fill in the owner's sign-off in [acceptance.md](acceptance.md); a failed row is a bug in the identity golden or a missing
migration, never a reason to ask the owner to reinstall.

## Rollback

The GPUI APKs have `versionCode 1`; Android refuses to install a lower `versionCode` over the Kotlin apps
(`>= 100`), even with `adb install -r`. `adb install -r -d` is accepted only for debuggable builds, so it does not help a
release install. The rollback is therefore:

1. Back up first: `adb shell run-as` is not available for release builds, so copy what matters in the app (export
   contacts as vCard, export the WhatsApp connect key, note the settings) before the first update.
2. Uninstall the Kotlin app, install a GPUI APK built from the pre-E8.6 tag (`scripts/legacy/build-gpui-apks.sh` there; the GPUI source and script were deleted in E8.6, so check out the last pre-E8.6 commit and build it there), then restore the data by hand. The roles (default phone and SMS app) and the permissions must be
   granted again.
3. Alternatively build the Kotlin app with a higher `versionCode` and fix forward: this is the normal route, because the
   data files are read by both generations (the migration tests prove it) and a newer build never needs the old one.

The data files the Kotlin apps write stay readable by the GPUI apps (same JSON schemas, the Rust core versions them), so a
reinstall of the old APK plus a restore of `noBackupFilesDir` works; nothing converts the data in place.
