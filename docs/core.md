# The shared core

How both apps reach YouTube and YouTube Music, what was decided on the way, and where the work of
moving the Android app onto it stands. Read this first after a break.

## Structure

```
core/             some-core: YouTube and YouTube Music, in Rust, for both apps
desktop/          uses it as a Rust dependency
mobile/bridge/    some-bridge: what Kotlin sees of it, through UniFFI
mobile/app/       .../youtube/ keeps the app's own types, filled from the bridge
```

- `some-core` knows nothing of either app's interface, nor of Android.
- `some-bridge` only translates: it holds no logic YouTube's answers need.

## Decisions

- **The core stays in the desktop's Cargo workspace** (`members = ["../core"]`), so its tests run with
  the versions the desktop ships, from either folder, and there is no third lock file.
- **One `rust-toolchain.toml`, at the root**, so every Rust folder is built with the same version.
- **TLS**: Windows keeps its own. Elsewhere it is rustls with Mozilla's roots inside the library.
  Android 8.0 doesn't know Google's own roots, only the older one that vouches for them until January
  2028, so asking the system (rustls-platform-verifier) would stop working there one day, and it needs
  a Kotlin part and a start-up call besides. rustls's cryptography is aws-lc-rs: 600 KB more than ring,
  whose use rustls has deprecated, and the NDK's clang is all it needs.
- **The bridge is UniFFI 0.33 with JNA** (`java_8_compatible`, since minSdk is below 28); its bindings
  without JNA are still experimental. `mobile/bridge` is a workspace of its own, with a release profile
  made for size. It copies the core's types into its own, because a video or song of the core can hold
  a file on this computer, and because Kotlin is easier to write with `Long` than with `ULong`.
- **Gradle builds it**: `buildBridge` runs Cargo for every ABI and `generateBridgeKotlin` runs the
  generator in `mobile/bridge/bindgen`, so its version always matches the library's. Both build types
  use Cargo's release profile: what is tried is what ships. Output is in `mobile/build/rust`, which git
  already ignores.
- **`-PsomeEmulator=true`** adds an APK for `x86_64`. Without it the two released ones are built.

## Done

- The core moved from `desktop/crates/core` to `core/`.
- Gate 1: a YouTube search through the bridge finds videos, page after page, on an emulator with memory
  pages of 16 KB (`SharedCoreTest`). Every `.so` in the APKs is aligned to them.
- Gate 2: a video, a song, and a live stream play in Media3 from the core's HLS addresses, and go on
  after seeking to their middle and their end (`PlaybackTest`).

## Next

- YouTube, YouTube Music, downloads; then the old libraries go.

## Stuck

Nothing yet.
