<p align="center">
  <img src="assets/logo.webp" alt="" width="128" height="128">
</p>

<h1 align="center">SOME</h1>

<p align="center">
  Simple, Opinionated Media Experience
</p>

<p align="center">
  <a href="https://github.com/opensome/some/releases/latest"><img src="assets/badges/android.svg" alt="Latest Android release" height="32"></a>
  <a href="https://github.com/opensome/some/releases/tag/desktop-v0.4.0"><img src="assets/badges/windows.svg" alt="Latest Windows release" height="32"></a>
  <a href="LICENSE"><img src="assets/badges/license.svg" alt="License: GPL-3.0" height="32"></a>
</p>

An Android and desktop media app that brings together some of the features of YouTube and YouTube Music clients and local music and video players, plus many tools such as song recognition and file transfer between devices.

<p align="center">
  <img src="assets/screenshots/banner.webp" alt="Some on a computer, showing the video home, and on a phone, playing a song">
</p>

<p align="center">
  <a href="#screenshots">More screenshots</a>
</p>

## Why Some

I used a separate app for each of these: one for YouTube, one for YouTube Music, one for local music, one for local video, one for recognizing songs, and one for sending files between devices. Each of them serves a wide audience and has many great features, but I only used a few of each. So I built one app with just those parts, and replaced all six with it.

It started on my phone, and now it is on my computer too. Some is shaped by how I use the two, so it stays small: it only gets features I use myself. If you use yours the same way, it may suit you too.

## Features

- **YouTube:** watch videos, live streams and Shorts. A feed of your subscriptions on Home, channel and playlist pages, and Watch later.
- **YouTube Music:** browse the home page, artists, albums and playlists, search with filters, like songs and build a queue.
- **Local music and video:** play the files on your device, choosing the audio track and subtitles when a video embeds several.
- **Video player:** quality and speed selection, chapters and SponsorBlock, and it picks up where you left off. On Android, swipe for brightness and volume.
- **Downloads:** one tap saves a video or a song as video or as music, tagged and ready in your library. Videos come in the quality you set, up to 4K, or the app asks each time.
- **Music recognition:** identify a song playing nearby through the microphone, then play, download or search for it.
- **File transfer:** send files, folders and text to a phone or computer on the same network and receive theirs, with Some or [LocalSend](https://localsend.org) on the other side.
- **Song and video tools:** cut out the part you want, save a video's sound as a song, remove the sound of a video, and correct a song's title, artist, album and cover.
- **Subscriptions without an account:** subscribe in the app, or import and export them as YouTube's `subscriptions.csv`.
- **Sync:** likes, playlists, saved albums, Watch later, subscriptions and where you left off stay the same on your devices. Pair them once with a code, and they sync over your own network while Some is open on both.
- **Around the phone (Android):** Now playing and Search widgets, app shortcuts, a Quick Settings tile for recognition, and Play and Download entries in the share menu.
- **Privacy:** no account, no sign-in, no ads. Search history and downloads stay on your device, and your library goes only to the devices you pair with it.
- **Assistant (Android, optional):** a voice assistant for finding things and doing tasks in the app. Off by default; it needs your own Gemini API key.

## Desktop app

It runs on Windows only for now. Linux and macOS versions are planned, but there is nothing to download for them yet.

## Install

<p align="center">
  <a href="https://github.com/opensome/some/releases/latest"><img src="assets/badges/get-android.svg" alt="Get it for Android" height="60"></a>
  <a href="https://github.com/opensome/some/releases/tag/desktop-v0.4.0"><img src="assets/badges/get-windows.svg" alt="Get it for Windows" height="60"></a>
</p>

Some tells you when a new version is out, unless you turn that off in Settings.

### Android

Each Android release has two signed APKs. Pick the one for your phone's processor:

- `arm64-v8a`: almost every phone from the last several years. Start with this one.
- `armeabi-v7a`: older phones, or phones running 32-bit Android.

Requires Android 8.0 (API 26) or newer. `SHA256SUMS` in the release lets you check the download.

### Windows

Download `Some-v<version>-x64-setup.exe` from the release and run it. It installs the app for your user only, so it doesn't ask for an administrator.

The installer isn't signed yet, so Windows may show "Windows protected your PC". To go on, choose **More info**, then **Run anyway**.

Requires 64-bit Windows 10 or 11.

## Tech stack

**Android**

- Kotlin
- Jetpack Compose with Material 3 Expressive
- Gradle (Kotlin DSL) with a version catalog

**Desktop**

- Rust
- GPUI with [gpui-kit](https://github.com/longbridge/gpui-kit)
- libmpv for playback

**Both**

- A shared core in Rust, which gets everything from YouTube and YouTube Music, keeps your library, and moves files and syncs between devices. The Android app calls it through [UniFFI](https://github.com/mozilla/uniffi-rs).

## Building

### Android

Requires Android Studio or the Android SDK with a JDK, and for the shared core [Rust](https://rustup.rs) and the NDK version that `ndkVersion` in `mobile/app/build.gradle.kts` names. Gradle builds the core along with the app. Add Rust's Android targets once, from the repository's folder:

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi
```

The Android project is in `mobile/`: open that folder in Android Studio, or run the commands from it.

```sh
cd mobile
./gradlew assembleDebug    # build a debug APK
./gradlew installDebug     # build and install on a connected device
./gradlew test             # run unit tests
```

On Windows, use `gradlew.bat`. For an emulator, also add the target `x86_64-linux-android`, and pass `-PsomeEmulator=true` to Gradle or put `someEmulator=true` in your `~/.gradle/gradle.properties`.

### Desktop

Requires Windows, [Rust](https://rustup.rs) and the Visual Studio Build Tools with the C++ workload. The desktop project is in `desktop/`: run the commands from it, in PowerShell.

```powershell
cd desktop
./scripts/get-libmpv.ps1   # download libmpv, once
cargo run                  # build and start the app
cargo test --workspace --exclude localsend   # run unit tests
```

## Screenshots

### On the desktop

<table align="center">
  <tr>
    <th>Video home</th>
    <th>Music home</th>
  </tr>
  <tr>
    <td><img src="assets/screenshots/desktop/home-video.webp" alt="Video home with subscriptions, Shorts and new videos" width="380"></td>
    <td><img src="assets/screenshots/desktop/home-music.webp" alt="Music home with playlists and song mixes" width="380"></td>
  </tr>
  <tr>
    <th>Channel</th>
    <th>Music playlist</th>
  </tr>
  <tr>
    <td><img src="assets/screenshots/desktop/channel.webp" alt="Channel with its banner, content tabs and videos" width="380"></td>
    <td><img src="assets/screenshots/desktop/music-playlist.webp" alt="Music playlist with artwork and tracks" width="380"></td>
  </tr>
  <tr>
    <th>Video player</th>
    <th>Music player</th>
  </tr>
  <tr>
    <td><img src="assets/screenshots/desktop/video-player.webp" alt="Video player with playback controls and actions" width="380"></td>
    <td><img src="assets/screenshots/desktop/music-player.webp" alt="Music player with artwork, playback controls and the queue" width="380"></td>
  </tr>
  <tr>
    <th>Tools</th>
    <th>File transfer</th>
  </tr>
  <tr>
    <td><img src="assets/screenshots/desktop/tools.webp" alt="Tools with cards for identifying music, transferring files and changing songs and videos" width="380"></td>
    <td><img src="assets/screenshots/desktop/file-transfer-tool.webp" alt="File transfer with buttons for what to send and the devices nearby" width="380"></td>
  </tr>
  <tr>
    <th>Cut</th>
    <th>Edit song details</th>
  </tr>
  <tr>
    <td><img src="assets/screenshots/desktop/cut-tool.webp" alt="Cutting a video, with its preview, the start and end times and a timeline" width="380"></td>
    <td><img src="assets/screenshots/desktop/edit-info-tool.webp" alt="Editing a song's cover, title, artist, album, year and track number" width="380"></td>
  </tr>
</table>

### On the phone

<table align="center">
  <tr>
    <th>Video home</th>
    <th>Video playlist</th>
    <th>Search</th>
  </tr>
  <tr>
    <td><img src="assets/screenshots/mobile/home-video.webp" alt="Video home with subscriptions and Shorts" width="240"></td>
    <td><img src="assets/screenshots/mobile/video-playlist.webp" alt="Video playlist with channel details and videos" width="240"></td>
    <td><img src="assets/screenshots/mobile/search.webp" alt="YouTube video search results" width="240"></td>
  </tr>
  <tr>
    <th>Music home</th>
    <th>Music player</th>
    <th>Tools</th>
  </tr>
  <tr>
    <td><img src="assets/screenshots/mobile/home-music.webp" alt="Music home with playlists and song mixes" width="240"></td>
    <td><img src="assets/screenshots/mobile/music-player.webp" alt="Music player with artwork and playback controls" width="240"></td>
    <td><img src="assets/screenshots/mobile/tools.webp" alt="Tools with cards for identifying music, transferring files and changing songs and videos" width="240"></td>
  </tr>
  <tr>
    <th>File transfer</th>
    <th>Cut</th>
    <th>Edit song details</th>
  </tr>
  <tr>
    <td><img src="assets/screenshots/mobile/file-transfer-tool.webp" alt="File transfer with buttons for what to send and the devices nearby" width="240"></td>
    <td><img src="assets/screenshots/mobile/cut-tool.webp" alt="Cutting a video, with its preview, a timeline and the start and end times" width="240"></td>
    <td><img src="assets/screenshots/mobile/edit-info-tool.webp" alt="Editing a song's cover, title, artist and album" width="240"></td>
  </tr>
  <tr>
    <th>On a foldable</th>
    <th colspan="2">Video player</th>
  </tr>
  <tr>
    <td><img src="assets/screenshots/mobile/home-music-fold.webp" alt="Music home on an unfolded device with a navigation rail" width="240"></td>
    <td colspan="2" align="center"><img src="assets/screenshots/mobile/video-player.webp" alt="Landscape video player with playback and quality controls" width="485"></td>
  </tr>
</table>

## License and credits

Some is licensed under [GPL-3.0](LICENSE).

- [NewPipe Extractor](https://github.com/TeamNewPipe/NewPipeExtractor): how YouTube is asked and its answers are read, ported to Rust
- [mpv](https://mpv.io): playback in the desktop app
- [SponsorBlock](https://sponsor.ajay.app): segment data, CC BY-NC-SA 4.0
- [LocalSend](https://github.com/localsend/localsend): its core finds the devices nearby and connects them for file transfer and sync, Apache-2.0
- [SongRec](https://github.com/marin-m/SongRec) by way of [Audile](https://github.com/AudileTeam/Audile): music recognition fingerprinting.

## Disclaimer

Some is not affiliated with, endorsed by, or sponsored by YouTube or Google LLC. YouTube and YouTube Music are trademarks of Google LLC.
