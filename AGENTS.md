# AGENTS.md

## Project

Some (Simple, Opinionated Media Experience) is an Android media app that combines a YouTube client, a YouTube Music client, a local music player, and a local video player.

Scope is deliberately narrow. Implement only what the current features need, and do not add features, settings, or options beyond them without asking first.

## Stack

- Kotlin, Jetpack Compose, Material 3 Expressive
- Single module: `:app`
- Package and application ID: `dev.odest.some`
- `minSdk` 26
- Dependency versions live in `gradle/libs.versions.toml`. Add new libraries there and reference them through `libs.*` in `app/build.gradle.kts`.

## Layout

```
app/src/main/java/dev/odest/some/   Kotlin sources
app/src/main/java/dev/odest/some/ui/theme/   Compose theme
app/src/main/res/                      Resources
app/src/main/AndroidManifest.xml       Components and permissions
app/src/test/                          Unit tests (JVM)
app/src/androidTest/                   Instrumented tests (device)
```

## Commands

```sh
./gradlew assembleDebug    # build
./gradlew installDebug     # install on a connected device
./gradlew test             # unit tests
./gradlew lint             # lint
```

Use `gradlew.bat` on Windows.

## Conventions

- UI is written in Compose. Do not add XML layouts.
- Keep user-facing strings in `res/values/strings.xml` (English, the default) and translate each one into Turkish in `res/values-tr/strings.xml`. Mark strings that never change, such as the app name or "720p", `translatable="false"`. A new language goes into `localeFilters` in `app/build.gradle.kts`.
- Request only the permissions a feature needs, and declare them in the manifest alongside the feature that uses them.
- Commit messages follow Conventional Commits.

## Layout and spacing

Every screen uses the same spacing. Before laying out a screen, read how an existing one does it (`ui/home/MusicShelves.kt` keeps the values in one place), and reuse its parts instead of Material defaults that look different.

- Spacing is on a 4 dp grid. The only exception is the 2 dp gap between the rows of a segmented group.
- Content sits 16 dp from the screen's sides.
- Tabs have no page title; the navigation bar already names them.
- A floating control at the top, such as the section switcher or the search bar, sits 16 dp from the status bar and the sides. Content starts 16 dp below it (`SectionSwitcherAreaHeight`). Without such a control, content starts 16 dp below the status bar.
- Lists scroll under the floating controls and the mini player. Put the padding inside the list (`contentPadding`) and end it 16 dp above the mini player.
- Groups and shelves are 24 dp apart. Items side by side in a row are 8 dp apart.
- A group's title uses `titleLarge`, sits in a 48 dp tall header and lines up with the 16 dp edge.
- A panel, such as a menu or a list of choices, is a Material `ModalBottomSheet`, as in `ui/components/VideoMenu.kt` and `ui/music/TrackMenu.kt`. Once a choice is made, hide the sheet state, then dismiss, so the panel closes with its animation.
- `AdaptiveSheet` from `ui/components/AdaptiveSheet.kt` is only for the player's panels (quality, speed, and the like in `player/VideoPlayer.kt`), where the video stays sideways. Don't use it anywhere else. While the screen is upright it is a bottom sheet; while it is sideways it slides in full height from the end side. Place it in a `Box` that fills the screen, give it the title, and call the `close` its content receives once a choice is made.
- Rows that belong together form a segmented group: each row is a `Surface` in `surfaceContainer` with `segmentedShape(index, count)` from `ui/components/ListParts.kt`, 2 dp apart. On the page background, don't use Material's `SegmentedListItem`; its container blends into the background. It is fine inside bottom sheets.
- A row that starts with an icon has 16 dp horizontal and 12 dp vertical padding. A row that starts with a 52 dp cover has 12 dp horizontal and 10 dp vertical padding. The icon or cover is 16 dp from the text. Icons use `onSurfaceVariant`.
- Row text: the title is `titleMedium`, the line under it is `bodyMedium` in `onSurfaceVariant`.
- Touch targets are at least 48 dp, with at least 8 dp between them.
- Name spacing values as constants at the top of the file, not as bare numbers.
- After changing a layout, compare a screenshot of it with another tab.
