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
- Keep user-facing strings in `res/values/strings.xml`.
- Request only the permissions a feature needs, and declare them in the manifest alongside the feature that uses them.
- Commit messages follow Conventional Commits.
