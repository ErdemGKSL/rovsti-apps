# Building on Windows

The scripts in `scripts/` assume Linux (`~/Android/Sdk`, `/usr/lib/jvm`, bash). This is what a Windows machine needs, and
the traps found on the first release build (2026-11-03). Build commands and signing: [kotlin-ui/toolchain.md](kotlin-ui/toolchain.md).

> The GPUI-specific traps of this page (gpuiforge, `os error 33`, symlinked Kotlin sources, the 10-minute GPUI compile)
> were removed in E8.6 with the GPUI build.

## Tools

- Rust through `rustup` (the toolchain file adds the Android targets).
- **Visual Studio Build Tools with the C++ workload.** Git for Windows puts a GNU
  `link.exe` first on `PATH`; without MSVC's linker every build script fails with
  `link: extra operand`. Run cargo from a `vcvars64.bat` environment.
- JDK 21, Android SDK platform 36.1, build-tools 36.0.0, NDK 29.

## Traps

- **Paths with spaces break Gradle's JDK lookup.** Point `JAVA_HOME` at a path without
  one (a junction such as `C:\Users\<you>\jdk21`). In `cmd`, write
  `set "JAVA_HOME=..."`: `set X=val && ...` keeps the space before `&&` in the value.
- **Signing.** All apps use the release key in `<ownCloud>\Personal\rosty` (`rovsti-release.jks`, alias `rovsti`;
  see "Release key" in [kotlin-ui/toolchain.md](kotlin-ui/toolchain.md)). The phone's apps carry it, so never sign
  with a new throwaway key: Linux and Windows builds must match or the update is refused. Pass the key to Gradle with
  `ROSTY_KEYSTORE`, `ROSTY_KEY_ALIAS`, `ANDROID_STORE_PASSWORD` and `ANDROID_KEY_PASSWORD` (from its `signing.env`).
- Gradle release build of one app, from `android/`: `gradlew :phone:assemblePlainRelease` (Phone and Messages have
  flavors; Contacts and Stops use `:contacts:assembleRelease`, `:stops:assembleRelease`).
