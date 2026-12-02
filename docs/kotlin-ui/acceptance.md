# Owner-device acceptance (Kotlin apps)

What this machine cannot prove: it has no phone and no GPU. Every entry below is run by the owner on the phone with a
release build installed, and its result is written under the entry (date, phone, numbers, pass or fail). One section per
app; the list of what belongs here is E8.7 AC1 in `_bmad-output/kotlin-ui/epics.md`.

## Every app

### E8.2: first bridge call on a device

Done once per app (Contacts, Phone, Messages, Stops) on the release APK, because R8 and the JNI lookup only behave like
this on a device.

| App | Cold start, no crash (no `UnsatisfiedLinkError`, no `NoSuchMethodError`) | Diagnostics shows the Rust version | Events arrive (a log line from Rust shows in Diagnostics) |
|---|---|---|---|
| Contacts | | | |
| Phone | | | |
| Messages | | | |
| Stops | | | |

Steps: install the release APK, force-stop, open it cold, open Settings, Diagnostics. Fail and look at `adb logcat` for
`UnsatisfiedLinkError`/`ClassNotFoundException` when the Rust version line is missing; the usual cause is a class that is
looked up by name and lost its keep rule (`docs/kotlin-ui/toolchain.md`, R8 keep proof).

## All apps (E8.7 AC1)

Run once per app unless a row says otherwise (Contacts, Phone, Messages, Stops).

- [ ] Handoff between apps: all four APKs carry the same signer (`scripts/check-apk.sh` prints the same fingerprint), the
  signature permission `dev.rosty.permission.HANDOFF` is granted, and links between the apps open the right screen.
- [ ] Permission revocation (ARCH 7.5): for each app revoke every permission and special access of its row in ARCH 7.5 one
  by one, return to the app each time: a banner or Setup row names the missing grant, no crash, other features keep working.
- [ ] Turkish vs English (ARCH 12): switch the phone language to Turkish and to English; every label, date and the Rust
  words on the contact card are in the phone language; note any English word left in Turkish mode. Decision written here:
  .
- [ ] Liquid glass is visible: the tab bar, the context menu, the popover, a sheet and the toast refract and blur what is
  behind them (not a flat grey fill) in light and dark theme; Reduce transparency (system setting) switches to flat glass.
- [ ] 120 Hz: the phone is at 120 Hz (`dumpsys display`); scrolling a long list, opening a menu and a sheet and the tab
  switch feel smooth, no dropped frames while the glass is over moving content.
- [ ] Text selection toolbar and magnifier work in every text field of the app.
- [ ] IME on HyperOS: opening the keyboard in a text field keeps the field and the send button above it (no double lift,
  no gap; fields use `imeOverlapPadding`), closing it returns the layout; check with the floating and the one-handed keyboard.
- [ ] Cold start without `UnsatisfiedLinkError`: install the release APK, force-stop, open cold; Settings, Diagnostics shows
  the Rust version (the E8.2 table above); `adb logcat` has no `UnsatisfiedLinkError` or `NoSuchMethodError`.
- [ ] `bash scripts/check-apk.sh --require-release <apk>` passes for each of the four release APKs signed with the owner key
  (the agent machine can only produce debug-signed ones, which fail this check on purpose).
- [ ] In-place update over the GPUI build keeps data (`upgrade.md`): role still held, WhatsApp still linked, scheduled SMS
  still fires, trip resumes.

Result: .

## Contacts

### X.2: Card Studio on a number-named contact

**Why.** The host proves the renderer (`CardsOpsNativeTest` runs the real `librosty_ffi` with no fakes) and the release
APK (`scripts/check-catalog-apk.sh`, the R8 `dexdump` grep in `_bmad-output/kotlin-ui/plans/round-17.md`). It cannot
prove Share and Save against real chat apps and the real gallery.

**Steps** (Contacts release build, a contact whose name is a phone number, for example "+90 532 000 11 22", with no
birthday):

1. Open the contact, then Make a Card. Card Studio opens without an error.
2. The Birthday and Contact templates both render a preview with the number as the name (no empty name, no crash).
3. Share opens the system sheet with the card; the chat app you pick shows the image (a still as JPEG or PNG, an
   animated card as GIF).
4. Save adds the card to Pictures/Rosty in the gallery, visible at once (not stuck as pending).
5. An animated card plays its GIF once in the preview and then holds the last frame.
6. Cancel during a render returns to the sheet with no leftover file.

Result (date, phone, Android version, pass or fail, what looked wrong): .

### X.2b: GIF in the sheet and the shared GIF play once

**Why.** The host proves the frames (Rust frame proof, `OneShotAnimatedImageTest`) and the release APK. It cannot prove
that `AnimatedImageDrawable` plays smoothly under the real compositor, or that chat apps honour a one-shot GIF.

**Steps** (Contacts release build, a birthday contact, Card Studio, Animated switched on):

1. The preview plays the card once: the panel drops in and squashes, a lens ring sweeps across the headline bending the
   letters at its rim, a faint glint runs along the card edge, confetti falls; then it holds the clean last frame. It
   must not loop.
2. Tap the preview: it replays once with a small press and a haptic tick.
3. Settings, Accessibility, remove animations (or the system reduce-motion setting): the preview shows the final still
   and never plays.
4. Drag the sheet between the two detents: the preview keeps its 3:4 shape and nothing overlaps; at the large detent it
   fills the width.
5. Share the animated card to a chat app: the received GIF plays once (or, where the app turns GIFs into video, a short
   clip) and ends on the clean card. Save puts the same GIF in Pictures/Rosty.

Result (date, phone, Android version, pass or fail, what looked wrong): .

## Phone

E8.7 AC1, run with the release-signed Phone update installed over the GPUI build. Write date, phone, Android version and
pass or fail under each item.

- [ ] Incoming call on the lock screen: lock the phone, call it from another phone. The full-screen call screen appears over
  the lock screen with Answer and Decline; answering and declining both work, the screen turns off afterwards.
- [ ] Revocation (ARCH 7.5): in system settings revoke full-screen intent, then exact alarms, then the dialer role, then
  Contacts permission, one at a time. After each, return to Phone: Setup shows the matching row, the rest of the app keeps
  working, nothing crashes. Grant it again: the row disappears on resume.
- [ ] Call-back reminder fires on time (exact alarm granted), and again after a reboot (`BootReceiver`).
- [ ] WhatsApp call audio keeps playing with the screen off (`wa-call-audio.md`).
- [ ] Handoff: from Contacts and Messages, "Call" opens Phone with the number filled in (same signer, `HANDOFF` permission).

Result: .

## Messages

E8.7 AC1, release-signed Messages update.

- [ ] SMS role: Messages asks for `ROLE_SMS`, an SMS arrives and shows in the thread and in the notification, a reply sends.
  Revoke the role: the "make default" row appears and the provider is read-only; grant it again and sending works.
- [ ] FCM wake (firebase flavor): force-stop the app, send a WhatsApp message to the linked number; the notification arrives
  within a few seconds and opens the thread. Without the firebase flavor the gateway poll still delivers it.
- [ ] Scheduled SMS fires under Doze: schedule one a few minutes ahead, lock the phone, leave it still. It is sent on time
  with exact alarms granted; with the grant revoked the inexact-window note shows and it is still sent.
- [ ] Text selection toolbar and magnifier: in the composer long-press a word: the handles, magnifier and Cut/Copy/Paste
  toolbar appear, the caret moves where the finger is; the same in a received message (selection in a bubble).
- [ ] Voice note record and location send ask for their permission at first use only; refusing keeps the screen usable.

Result: .

## Stops

### E7.13 AC2: the map at 120 Hz

**Why.** Stops draws its map with its own tile renderer ([architecture.md](architecture.md) section 8.4). On the host
it is fast (the numbers are in the [decision record](decisions/stops-map-renderer.md)), but a host JVM is not a phone.
This check says whether panning and pinching hold the 120 Hz frame budget on the real screen.

**Target.** 90th percentile frame time at most **8.3 ms** in each of the three runs below. Above it after the listed
fixes: the decision record on MapLibre is opened.

**Before you start.**

1. Install the release build of Stops (`dev.rosty.stops`). A debug build is not valid for this check.
2. Set the screen to 120 Hz (on the Xiaomi: Settings, Display, Refresh rate, 120 Hz) and switch battery saver off.
   Check the mode the phone is really in:
   `adb shell dumpsys display | grep -m1 -i "mActiveSfDisplayMode\|refreshRate"` (it must say 120).
3. Open Stops, let it download a city: centre the map on a dense city centre (Kadıköy or Eminönü are good) at about
   the 200 m scale bar, then pan around for a minute so the tiles are cached. The check measures drawing, not the
   network, so do it once more with the tiles already there.
4. No trip running, the sheet at its peek detent, light theme first.

**The three runs.** Each run is 20 seconds of continuous movement. Before each run reset the counters, after it save
the output.

| Run | What to do |
|---|---|
| A. Pan | Drag the map in long strokes in every direction, letting it fling between strokes. |
| B. Pinch | Pinch in and out between the 100 m and the 2 km scale bar, without stopping. |
| C. Pan with the sheet | Sheet at its medium detent, pan as in A (the glass of the sheet and the chrome lies over the moving map). |

```
adb shell dumpsys gfxinfo dev.rosty.stops reset
# ... 20 seconds of the run ...
adb shell dumpsys gfxinfo dev.rosty.stops framestats > stops-run-A.txt
```

**What to read.** The summary at the top of the file is enough for pass or fail:

```
Total frames rendered: ...
Janky frames: ... (..%)
50th percentile: ..ms
90th percentile: ..ms      <- the target: at most 8.3 ms (the summary rounds to whole ms: 8 passes, 9 fails)
95th percentile: ..ms
99th percentile: ..ms
```

The rounding matters at this budget, so also take the exact value from the per-frame table (between the two
`---PROFILEDATA---` lines): a frame's time is `FrameCompleted - IntendedVsync` in nanoseconds, rows whose `Flags` is
not 0 are skipped. This prints the percentiles in milliseconds:

```
awk -F, '/---PROFILEDATA---/{on=!on; next} on && $1=="0" {print ($14-$2)/1e6}' stops-run-A.txt \
  | sort -n | awk '{v[NR]=$1} END {print "frames", NR, "p50", v[int(NR*.5)], "p90", v[int(NR*.9)], "p99", v[int(NR*.99)]}'
```

(`$2` is `IntendedVsync` and `$14` is `FrameCompleted` on Android 12 and later; the header row of the table names the
columns, check it once on the phone.)

**What to record here.** For each run: frames, janky percent, p50, p90, p95, p99, and what the map showed (city,
scale). Plus the phone, its Android version, the Stops version, the date, and whether anything looked wrong (a blank
band at the edge while panning, tiles popping in late, a stutter when a new zoom level loads).

| Run | Frames | Janky | p50 | p90 | p95 | p99 | Notes |
|---|---|---|---|---|---|---|---|
| A. Pan | | | | | | | |
| B. Pinch | | | | | | | |
| C. Pan with the sheet | | | | | | | |

Phone: . Android: . Stops: . Date: . Result: .

**If a run misses the target**, these are the fixes to try first, in this order, each followed by the same run. They
are listed with what each one costs in the [decision record](decisions/stops-map-renderer.md):

1. Run C only: the glass over the map must keep its last capture while the map moves (`MapMotionEffect`); if C is
   slower than A, it is re-capturing, and the fix is the Flat tier for the chrome while the map moves.
2. Fewer and larger bitmaps in view: raster tiles of 1024 px instead of 512 px halve the draw calls per frame.
3. No rasterising while a finger is down: new bitmaps are made only when the camera settles (stand-ins until then).
4. Hardware bitmaps for the cached tiles (`Bitmap.Config.HARDWARE`), so drawing them uploads no texture.

Still above 8.3 ms after all four: fill in the numbers in the decision record and open it.

### E8.7 AC1: trip and alarm under Doze, map pan

- [ ] Trip under Doze: start a trip with an alarm at the destination, lock the phone and leave it still for 10 minutes
  (or `adb shell dumpsys deviceidle force-idle`): the trip keeps recording and the alarm rings at the destination, the
  trip notification stays.
- [ ] Revocation: revoke background location, then exact alarms: Stops names the missing grant and keeps the map usable.
- [ ] Map pan and pinch feel smooth at 120 Hz with the controls floating over the full-screen map (numbers in E7.13 AC2).

Result: .

## Cold start with and without the baseline profile (E8.3)

Run `StartupBenchmark` per app on the phone (`docs/kotlin-ui/toolchain.md`, Performance) and fill in the median
`timeToInitialDisplayMs`:

| App | Cold, no compilation | Cold, with the profile | Warm, with the profile |
| --- | --- | --- | --- |
| Phone | | | |
| Contacts | | | |
| Messages | | | |
| Stops | | | |

## Background audio on targetSdk 37 (E8.8)

The only API 37 change that can alter run-time behaviour ([decision](decisions/targetsdk-37.md)). On the phone:

1. With Phone in the background and the screen off, a WhatsApp call from another phone rings and can be answered.
2. A trip alarm (Stops) with the screen off plays its sound at the set time.

If either is silent, set `RostySdk.TARGET` back to 36 and reopen the decision record.

## Sign-off

Owner sign-off: ____ (name, date). E8.6 (removing the GPUI apps) starts only after this line is filled.

Owner decision, 2026-12-02: E8.6 may start now, before the device run ("gpui sil tamam, denerim bi ara"). The GPUI apps
and crates are **deleted**, not moved to `legacy/`. The device checklist above stays open: the owner runs it later and
fills the sign-off line then.

E8.6 done (round 23 step 6, 2026-12-02): the GPUI apps and crates are gone from the repository, the full gate and the four release APKs are green (evidence in `_bmad-output/kotlin-ui/epics.md`). Rollback: a GPUI APK can be built from commit `d46d90a9` (the last commit that still has `apps/*`); the in-place upgrade path is in `upgrade.md`. E8.7, the device run, is the only open item.
