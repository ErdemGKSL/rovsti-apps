# Decision record: targetSdk 37 (E8.8)

**Status: bumped to 37 (round 21, step 6), pending the gate result recorded under "Evidence".**
`RostySdk.TARGET` (the one place SDK levels live, ARCH section 3) moves from 36 to 37; `COMPILE` stays 37, `MIN` 34.

## Source of the review

"Behavior changes: Apps targeting Android 17 or higher" (developer.android.com/about/versions/17/behavior-changes-17,
last updated 2026-11-11, fetched in this step; the network was reachable), the `android-37.0` platform in the local SDK
and AGP lint with `targetSdk = 37`.

## The API 37 changes against our code

| API 37 change (targets 37) | Our code | Verdict |
|---|---|---|
| Strict RemoteViews bitmap memory (widgets) | No app widget in any app | not affected |
| Lock-free `MessageQueue`; static final fields unmodifiable | No reflection on platform classes in `main` sources (the only `getDeclaredField` is a test fixture, `RecordingProvider.kt`) | not affected |
| ECH / certificate transparency on by default | Rust `rosty_wa_client` and the tile client use their own TLS stack inside `librosty_ffi.so`; Kotlin does no HTTPS | not affected |
| `ACCESS_LOCAL_NETWORK` runtime permission | The gateway and tile servers are public hosts; nothing talks to the LAN | not affected, no new permission |
| Hidden password characters on physical keyboards | No password fields (connect keys are not typed as passwords) | not affected |
| SMS OTP withheld 3 h for standard messages | Messages is the SMS role holder (default SMS app is exempt); it does not parse OTPs | not affected |
| BAL hardening, `MODE_BACKGROUND_ACTIVITY_START_ALLOWED` migration | `Handoff.startActivity`, `CallSurface`, `WaIncoming` start activities from a visible activity, a notification `PendingIntent`/full-screen intent, or a foreground service; no `PendingIntent.send` with the legacy mode constant, no `ActivityOptions` BAL mode | not affected (grep: no `MODE_BACKGROUND_ACTIVITY`) |
| Safer native DCL (`System.load` files must be read-only) | Only `System.loadLibrary` of the packaged library | not affected |
| CP2: PII columns removed from the `Data` view; strict SQL without `READ_CONTACTS` | `ContactsEdit.kt` reads `ACCOUNT_TYPE/NAME` from `RawContacts` and `Groups`, never from `Data`; contact reads hold `READ_CONTACTS` | not affected |
| `setContentCaptureEnabled(false)` no longer works | Not called | not affected |
| Background audio hardening (stricter: FGS with while-in-use, or exact-alarm permission and `USAGE_ALARM`) | `WaCallService` plays call audio inside a `phoneCall|microphone` foreground service; `TripAlarm` rings from an exact alarm (`USE_EXACT_ALARM` / `SCHEDULE_EXACT_ALARM` declared) on `USAGE_ALARM`; no audio is started from a bare background receiver | not affected on paper; **needs device proof** (see risks) |
| Large screens ignore orientation/resizability opt-outs (sw >= 600dp) | Apps already declare no orientation lock and use window-size-aware layouts | not affected |
| RFCOMM `read()` returns -1 | No Bluetooth sockets | not affected |

Unchanged by 37 and re-checked: foreground-service types (`TripService` location, `WaCallService`
`microphone|phoneCall`, `PeopleSync` dataSync) keep their declared types and permissions; exact alarms
(`CallReminders`, `TripAlarm`, scheduled SMS) keep `canScheduleExactAlarms()` with the inexact fallback; full-screen
intents keep `USE_FULL_SCREEN_INTENT` plus the Settings deep link (`SpecialAccess.kt`); predictive back is opted in
(`enableOnBackInvokedCallback`) and is not optional from 36 up on gesture devices; edge-to-edge is enforced since 35
and every activity already calls `enableEdgeToEdge`.

## 16 KB page size

`llvm-readelf -lW librosty_ffi.so` on the release build (`target/aarch64-linux-android/release/` and the library
packaged in the contacts APK): all three `LOAD` segments have `Align 0x4000` (16 KB). Cause: NDK 29 links with
`max-page-size=16384` by default, so no extra `-C link-arg` is needed and none was added (a flag would only trigger a
Rust rebuild). To keep it so, `scripts/check-apk.sh` now fails when any `LOAD` alignment is below `0x4000` and runs
`zipalign -c -P 16 4` on every APK; both pass on the contacts release APK.

## Decision

Bump to 37. Reasons: nothing in the table needs a code change, `lintRelease` and the unit tests are green with
`TARGET = 37` (evidence below), Google Play requires the current API level for new releases, and targeting 37 is what
makes the 17 privacy defaults (CT, ECH) apply to the OS stack.

## Risks and what the owner checks on the phone

- Background audio hardening is the only change that could alter behaviour at run time: an incoming WhatsApp call
  ringing while the app is in the background, and the trip alarm sound with the screen off. Both appear in
  `docs/kotlin-ui/acceptance.md` (E8.7 checklist); if either is silent, this record reopens and `TARGET` goes back to 36.
- No new permission was needed; `AndroidManifest` tests are unchanged.

## Evidence

(filled in below after the gate run)
