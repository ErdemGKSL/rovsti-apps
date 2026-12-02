# Rosty apps

Kotlin + Jetpack Compose Android apps with an iOS-style liquid-glass UI, tuned for Xiaomi (MIUI / HyperOS) phones.
The domain logic is platform-free Rust, reached from Kotlin through one JNI crate (`rosty_ffi`). Everything runs on the
device except WhatsApp, which runs on your own gateway (`services/wa_gateway`). The gateway holds your WhatsApp session
and wakes the phone for calls and messages; there are no Rosty-operated servers, no analytics and no accounts.

| App | Module | What it does |
| --- | --- | --- |
| **Rosty Phone** | `android/phone` | Default dialer: keypad, recents, contacts, favourites, in-call UI |
| **Rosty Messages** | `android/messages` | Default SMS app plus WhatsApp (through your gateway) in one inbox |
| **Rosty Contacts** | `android/contacts` | Address book: search, favorites, contact cards with call, message and share |
| **Rosty Stops** | `android/stops` | "Wake me there": offline GPS arrival alarm for buses, trains and ferries |

## Layout

```
android/               Gradle build (Kotlin, Compose)
  phone/ messages/ contacts/ stops/   the four apps
  catalog/             component catalog app (screenshots and device checks of the design system)
  design/ shell/ platform/ people/ wa/ map/   shared modules: glass UI kit, app shell, Android glue, people, WhatsApp, map tiles
  core-bridge/         Kotlin side of rosty_ffi (Rust.init, RustNative, events)
  testing/ build-logic/ benchmark/   test helpers, convention plugins, benchmarks
crates/
  rosty_core/        platform-free domain types (phone numbers, contacts, messages)
  rosty_geo/         offline geometry and the arrival-alarm state machine
  rosty_tiles/       map tile fetch and disk cache
  rosty_wa_proto/    platform-free WhatsApp gateway protocol: wire types, connect keys, events
  rosty_wa_client/   HTTP + WebSocket client for the gateway (rustls, builds for Android)
  rosty_app_core/    app-level logic of the four apps, without UI or JNI
  rosty_ffi/         the JNI crate (cdylib) the Kotlin apps load
services/
  wa_gateway/        the WhatsApp gateway: owns the whatsapp-rust sessions (axum + tokio)
docs/                architecture, Kotlin UI docs, Xiaomi notes, roadmap
scripts/             build, check and release scripts
_bmad/  .claude/skills/   BMAD method + project skills
```

## Quick start

```bash
cargo test --workspace --profile checks     # Rust domain logic
bash scripts/kotlin-ui-check.sh             # the full gate: Rust, Gradle release builds, screenshot tests, APK checks
```

## Run the gateway (WhatsApp)

WhatsApp needs the gateway. It is a single binary that keeps its data in a directory:

```bash
cargo run -p wa_gateway            # http://127.0.0.1:8787, data in ./wa-gateway-data
```

Then open an app's WhatsApp settings (Messages: the WhatsApp tab; Phone: Settings),
set the gateway address (the Android emulator reaches your machine at
`http://10.0.2.2:8787`) and choose **Link WhatsApp for the first time**. Scan the QR code
from WhatsApp, Linked devices. Every other Rosty app joins with **Connect to an existing
instance**: copy a connect key from a connected app (**Show connect key**) and paste it.
For a real device deploy it with the files in
[services/wa_gateway/deploy](services/wa_gateway/deploy) (Dockerfile, systemd unit, Caddy
proxy, example config) and optionally set up FCM push; see
[docs/whatsapp-gateway.md](docs/whatsapp-gateway.md). Unofficial WhatsApp clients can get
an account restricted; read the warning there first.

## Build the apps

Release builds only (see [CLAUDE.md](CLAUDE.md)). One-time setup of the Android SDK and NDK, then the APKs:

```bash
bash scripts/android-setup.sh      # SDK, build tools, NDK (idempotent)
bash scripts/build-apks.sh         # all four apps, or e.g. `build-apks.sh phone`
bash scripts/check-apk.sh          # application id, versionCode, signer, JNI exports, R8 keeps
```

Signing, flavors and the check script: [docs/kotlin-ui/toolchain.md](docs/kotlin-ui/toolchain.md). Architecture:
[docs/kotlin-ui/architecture.md](docs/kotlin-ui/architecture.md).

## Agent skills

`.claude/skills/` holds `convx-motion-compose` (the Compose UI and motion guide), `rust-best-practices` and the BMAD
method (`bmad-*`, configured in `_bmad/`). Start planning with `/bmad-help`.

## Licence

Rosty is licensed under the GNU General Public License, version 3 or (at your option) any later version
(`GPL-3.0-or-later`); see [LICENSE](LICENSE). The Android UI contains code ported from
[Convx](https://github.com/cosmictaserdev-creator/Convx) (GPL-3.0) and from Apache-2.0 and MIT projects, all listed
in [android/THIRD_PARTY_NOTICES.md](android/THIRD_PARTY_NOTICES.md). Each ported file names its source in its header.
Convx states "GPL-3.0" without "or later", so the combined Android apps are distributed under GPL-3.0 (version 3),
which `GPL-3.0-or-later` permits.
