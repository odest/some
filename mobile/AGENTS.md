# AGENTS.md

The Android app. The [instructions for the whole repository](../AGENTS.md) apply here too. Paths and commands below are relative to `mobile/`.

## Stack

- Kotlin, Jetpack Compose, Material 3 Expressive
- Single module: `:app`
- YouTube, YouTube Music, song recognition, file transfer, the media tools, and the user's library come from the [shared core](../docs/core.md), in Rust, through `bridge/`. Gradle builds both and writes their Kotlin side, `dev.odest.some.core`.
- Package and application ID: `dev.odest.some`
- `minSdk` 26
- Dependency versions live in `gradle/libs.versions.toml`. Add new libraries there and reference them through `libs.*` in `app/build.gradle.kts`.

## Source layout

```
app/src/main/java/dev/odest/some/   Kotlin sources
app/src/main/java/dev/odest/some/ui/theme/   Compose theme
app/src/main/res/                      Resources
app/src/main/AndroidManifest.xml       Components and permissions
app/src/test/                          Unit tests (JVM)
app/src/androidTest/                   Instrumented tests (device)
bridge/                                What Kotlin sees of the shared core, in Rust
```

## Commands

```sh
./gradlew assembleDebug    # build
./gradlew installDebug     # install on a connected device
./gradlew test             # unit tests
./gradlew lint             # lint
```

Use `gradlew.bat` on Windows. Add `-PsomeEmulator=true` to build for an emulator, too.

## Conventions

- UI is written in Compose. Do not add XML layouts.
- User-facing strings that the desktop app has too are in `../i18n/`, the others in `app/src/main/res/`. Write each one in English and translate it into every language there. [The texts of the apps](../docs/i18n.md) has the rules.
- Only `youtube/`, `download/`, `recognition/`, `transfer/`, and `media/` call the core, and never on the main thread: its calls wait for the answer. What the user keeps is read and changed through `library/SharedLibrary.kt`, as `LikedSongs` and its like do, and synced through `library/Syncing.kt`. What screens show comes in the types of `youtube/`.
- Whatever calls the core is tested in `app/src/androidTest/`, since the JVM can't load it. How YouTube's answers are read is tested in `../core`, with recorded ones.
- After changing `bridge/`, also try a release build: it is shrunk, and what the bridge needs is kept by `app/src/main/keepRules/app.keep`.
- Request only the permissions a feature needs, and declare them in the manifest alongside the feature that uses them.

## Device verification

- Verify text input by tapping it with the emulator hardware keyboard disabled and checking that the on-screen keyboard appears and typing filters/submits correctly. A focused field or injected adb text is not proof that the keyboard works.
- Verify the voice assistant on a real phone, through its own speaker and microphone. The emulator uses the computer's audio, so it proves neither echo cancellation nor how the assistant hears itself.

## Screenshot tool

- Run `../tools/screenshots/mobile.ps1 music-player` in PowerShell to capture the current screen and save `../assets/screenshots/mobile/music-player.webp`. Use `-Serial emulator-5554` when more than one ADB device is connected.
- Requires `adb`, ImageMagick (`magick`), and `cwebp` on PATH. The tool captures the main display, reads its current dimensions and status/navigation bar sizes (including the camera cutout) from Android, crops the top/bottom in portrait and only actual left/right cutout or system-bar bounds in landscape. Android already rotates these bounds: never map a bottom gesture bar onto a side or assume equal output lengths across orientations, then converts with `cwebp -q 80`. Do not hard-code device sizes or bar heights. Wait for rotation/folding to finish before capturing.
- Use lowercase, hyphenated names without an extension, matching the existing assets. A successful capture replaces the WebP with that name; intermediate PNGs are temporary and removed afterward. Navigate to the intended screen and wait for artwork/loading to finish before capturing.

## Task-specific instructions

Read and follow the relevant instructions before working on the areas below. Skip unrelated guides at startup.

- For UI changes, read [UI design](../docs/ui-design.md) and the closest existing screen. Follow its layout, component, colour, adaptive design and device verification rules.
- For the voice assistant, widgets, app shortcuts or Quick Settings tile, read the corresponding section of [Features](../docs/features.md). Check the voice assistant tool rules when adding a feature that could be used by voice.
