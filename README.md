<p align="center">
  <img src="assets/logo.webp" alt="" width="128" height="128">
</p>

<h1 align="center">SOME</h1>

<p align="center">
  Simple, Opinionated Media Experience
</p>

<p align="center">
  <img src="assets/badges/android.svg" alt="Android 8.0+" height="32">
  <a href="https://github.com/opensome/some/releases/latest"><img src="assets/badges/release.svg" alt="Latest release" height="32"></a>
  <a href="LICENSE"><img src="assets/badges/license.svg" alt="License: GPL-3.0" height="32"></a>
  <a href="https://github.com/opensome/some/releases/latest"><img src="assets/badges/signed.svg" alt="Signed APKs with SHA-256 checksums" height="32"></a>
</p>

An Android media app that brings together some of the features of YouTube and YouTube Music clients, local music and video players, and a song recognizer.

## Why Some

I used a separate app for each of these: one for YouTube, one for YouTube Music, one for local music, one for local video, and one for recognizing songs. Each of them serves a wide audience and has many great features, but I only used a few of each. So I built one app with just those parts, and replaced all five with it.

Some is shaped by how I use my phone, so it stays small: it only gets features I use myself. If you use yours the same way, it may suit you too.

## Features

- **YouTube:** watch videos, live streams and Shorts. A feed of your subscriptions on Home, channel and playlist pages, and Watch later.
- **YouTube Music:** browse the home page, artists, albums and playlists, search with filters, like songs and build a queue.
- **Local music and video:** play the files on your phone, choosing the audio track and subtitles when a video embeds several.
- **Video player:** quality and speed selection, chapters, SponsorBlock, brightness and volume gestures, and it picks up where you left off.
- **Downloads:** one tap saves a video or a song as video or as music, tagged and ready in your library.
- **Music recognition:** identify a song playing nearby through the microphone, then play, download or search for it.
- **Subscriptions without an account:** subscribe in the app, or import and export them as YouTube's `subscriptions.csv`.
- **Around the phone:** Now playing and Search widgets, app shortcuts, a Quick Settings tile for recognition, and Play and Download entries in the share menu.
- **Privacy:** no account, no sign-in, no ads. Subscriptions, search history and downloads stay on your phone.
- **Assistant (optional):** a voice assistant for finding things and doing tasks in the app. Off by default; it needs your own Gemini API key.

## Screenshots

<table align="center">
  <tr>
    <th>Video home</th>
    <th>Video Playlist</th>
    <th>Search</th>
  </tr>
  <tr>
    <td><img src="mobile/assets/home-video.webp" alt="Video home with subscriptions and Shorts" width="240"></td>
    <td><img src="mobile/assets/video-playlist.webp" alt="Video playlist with channel details and the mini player" width="240"></td>
    <td><img src="mobile/assets/search.webp" alt="YouTube video search results" width="240"></td>
  </tr>
  <tr>
    <th>Music home</th>
    <th>Music Playlist</th>
    <th>Music player</th>
  </tr>
  <tr>
    <td><img src="mobile/assets/home-music.webp" alt="Music home with playlists and song mixes" width="240"></td>
    <td><img src="mobile/assets/music-playlist.webp" alt="Music playlist with artwork and tracks" width="240"></td>
    <td><img src="mobile/assets/music-player.webp" alt="Music player with artwork and playback controls" width="240"></td>
  </tr>
</table>

<table align="center">
  <tr>
    <th>Music home on a foldable</th>
    <th>Channel</th>
  </tr>
  <tr>
    <td align="center"><img src="mobile/assets/home-music-fold.webp" alt="Music home on an unfolded device with a navigation rail" height="460"></td>
    <td align="center"><img src="mobile/assets/channel.webp" alt="Channel with videos and content tabs" height="460"></td>
  </tr>
</table>

<table align="center">
  <tr>
    <th>Video player</th>
  </tr>
  <tr>
    <td><img src="mobile/assets/video-player.webp" alt="Landscape video player with playback and quality controls" width="760"></td>
  </tr>
</table>

## Install

<p align="center">
  <a href="https://github.com/opensome/some/releases/latest"><img src="assets/badges/get-github.svg" alt="Get it on GitHub" height="60"></a>
</p>

Each release has two signed APKs. Pick the one for your phone's processor:

- `arm64-v8a`: almost every phone from the last several years. Start with this one.
- `armeabi-v7a`: older phones, or phones running 32-bit Android.

Requires Android 8.0 (API 26) or newer. `SHA256SUMS` in the release lets you check the download.

## Tech stack

- Kotlin
- Jetpack Compose with Material 3 Expressive
- Gradle (Kotlin DSL) with a version catalog

## Building

Requires Android Studio or the Android SDK with a JDK. The Android project is in `mobile/`: open that folder in Android Studio, or run the commands from it.

```sh
cd mobile
./gradlew assembleDebug    # build a debug APK
./gradlew installDebug     # build and install on a connected device
./gradlew test             # run unit tests
```

On Windows, use `gradlew.bat`.

## License and credits

Some is licensed under [GPL-3.0](LICENSE).

- [NewPipe Extractor](https://github.com/TeamNewPipe/NewPipeExtractor): YouTube
- [InnerTubeX](https://github.com/MetrolistGroup/innertubex): YouTube Music
- [SponsorBlock](https://sponsor.ajay.app): segment data, CC BY-NC-SA 4.0
- [SongRec](https://github.com/marin-m/SongRec) by way of [Audile](https://github.com/AudileTeam/Audile): music recognition fingerprinting, ported to Kotlin.

## Disclaimer

Some is not affiliated with, endorsed by, or sponsored by YouTube or Google LLC. YouTube and YouTube Music are trademarks of Google LLC.
