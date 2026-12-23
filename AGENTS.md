# AGENTS.md

## Project

Some (Simple, Opinionated Media Experience) is an Android media app that combines a YouTube client, a YouTube Music client, a local music player, and a local video player.

Scope is deliberately narrow. Implement only what the current features need, and do not add features, settings, or options beyond them without asking first.

## Stack

- Kotlin, Jetpack Compose, Material 3 Expressive
- Single module: `:app`
- Package and application ID: `dev.odest.some`
- `minSdk` 26
- Dependency versions live in `mobile/gradle/libs.versions.toml`. Add new libraries there and reference them through `libs.*` in `mobile/app/build.gradle.kts`.

## Source layout

```
mobile/app/src/main/java/dev/odest/some/   Kotlin sources
mobile/app/src/main/java/dev/odest/some/ui/theme/   Compose theme
mobile/app/src/main/res/                      Resources
mobile/app/src/main/AndroidManifest.xml       Components and permissions
mobile/app/src/test/                          Unit tests (JVM)
mobile/app/src/androidTest/                   Instrumented tests (device)
```

## Commands

Run them from `mobile/`:

```sh
./gradlew assembleDebug    # build
./gradlew installDebug     # install on a connected device
./gradlew test             # unit tests
./gradlew lint             # lint
```

Use `gradlew.bat` on Windows.

## Conventions

- UI is written in Compose. Do not add XML layouts.
- Keep user-facing strings in `mobile/app/src/main/res/values/strings.xml` (English, the default) and translate each one into Turkish in `mobile/app/src/main/res/values-tr/strings.xml`. Mark strings that never change, such as the app name or "720p", `translatable="false"`. A new language goes into `localeFilters` in `mobile/app/build.gradle.kts`.
- Request only the permissions a feature needs, and declare them in the manifest alongside the feature that uses them.
- Commit messages follow Conventional Commits.

## Device verification

- Verify text input by tapping it with the emulator hardware keyboard disabled and checking that the on-screen keyboard appears and typing filters/submits correctly. A focused field or injected adb text is not proof that the keyboard works.
- Verify the voice assistant on a real phone, through its own speaker and microphone. The emulator uses the computer's audio, so it proves neither echo cancellation nor how the assistant hears itself.

## Screenshot tool

- Shared asset generators live under `tools/`, such as `tools/logo/generate_logo.py`. The mobile screenshot tool lives under `mobile/tools/`.
- From the project root, run `./mobile/tools/screenshots/capture.ps1 music-player` in PowerShell to capture the current screen and save `mobile/assets/music-player.webp`. Use `-Serial emulator-5554` when more than one ADB device is connected.
- Requires `adb`, ImageMagick (`magick`), and `cwebp` on PATH. The tool captures the main display, reads its current dimensions and status/navigation bar sizes (including the camera cutout) from Android, crops the top/bottom in portrait and only actual left/right cutout or system-bar bounds in landscape. Android already rotates these bounds: never map a bottom gesture bar onto a side or assume equal output lengths across orientations, then converts with `cwebp -q 80`. Do not hard-code device sizes or bar heights. Wait for rotation/folding to finish before capturing.
- Use lowercase, hyphenated names without an extension, matching the existing assets. A successful capture replaces the WebP with that name; intermediate PNGs are temporary and removed afterward. Navigate to the intended screen and wait for artwork/loading to finish before capturing.

## Task-specific instructions

Read and follow the relevant instructions before working on the areas below. Skip unrelated guides at startup.

- For UI changes, read [UI design](docs/ui-design.md) and the closest existing screen. Follow its layout, component, colour, adaptive design and device verification rules.
- For the voice assistant, widgets, app shortcuts or Quick Settings tile, read the corresponding section of [Features](docs/features.md). Check the voice assistant tool rules when adding a feature that could be used by voice.
