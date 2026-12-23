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

## Done

- The core moved from `desktop/crates/core` to `core/`.

## Next

- Gate 1: a YouTube search through the bridge on an emulator.
- Gate 2: the core's HLS address playing in Media3: a video, a song, and a live stream.
- YouTube, YouTube Music, downloads; then the old libraries go.

## Stuck

Nothing yet.
