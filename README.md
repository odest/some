<p align="center">
  <img src="assets/logo.webp" alt="" width="128" height="128">
</p>

<h1 align="center">SOME</h1>

<p align="center">
  Simple, Opinionated Media Experience
</p>

Some is an Android app for watching YouTube, listening to YouTube Music, and playing the music and videos stored on your phone.

## Features

- **YouTube:** watch live streams and videos, with quality selection, SponsorBlock and chapters. Shorts and a feed of your subscriptions on Home.
- **YouTube Music:** browse the home page, search and play, download songs.
- **Local music:** play the audio files on your device.
- **Local video:** play video files, choosing the audio track and subtitles when a file embeds several.
- **Music recognition:** identify a song playing nearby through the microphone, then play, download or search for it.
- **Assistant (optional):** a voice assistant for finding things and doing tasks in the app. Off by default; it needs your own Gemini API key.

## Privacy

No account, no sign-in, no ads. Subscriptions, search history and downloads stay on your phone.

## Install

Download the latest signed APK from [Releases](https://github.com/odest/some/releases/latest). Requires Android 8.0 (API 26) or newer.

## Tech stack

- Kotlin
- Jetpack Compose with Material 3 Expressive
- Gradle (Kotlin DSL) with a version catalog

## Building

Requires Android Studio or the Android SDK with a JDK.

```sh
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

## Screenshots

<table align="center">
  <tr>
    <th>Video home</th>
    <th>Video Playlist</th>
    <th>Search</th>
  </tr>
  <tr>
    <td><img src="assets/home-video.webp" alt="Video home with subscriptions and Shorts" width="240"></td>
    <td align="center"><img src="assets/video-playlist.webp" alt="Video playlist with channel details and the mini player" height="460"></td>
    <td><img src="assets/search.webp" alt="YouTube video search results" width="240"></td>
  </tr>
  <tr>
    <th>Music home</th>
    <th>Music Playlist</th>
    <th>Music player</th>
  </tr>
  <tr>
    <td><img src="assets/home-music.webp" alt="Music home with playlists and song mixes" width="240"></td>
    <td><img src="assets/music-playlist.webp" alt="Music playlist with artwork and tracks" width="240"></td>
    <td><img src="assets/music-player.webp" alt="Music player with artwork and playback controls" width="240"></td>
  </tr>
</table>

<table align="center">
  <tr>
    <th>Video player</th>
  </tr>
  <tr>
    <td><img src="assets/video-player.webp" alt="Landscape video player with playback and quality controls" width="760"></td>
  </tr>
</table>

<table align="center">
  <tr>
    <th>Music home on a foldable</th>
    <th>Channel</th>
  </tr>
  <tr>
    <td align="center"><img src="assets/home-music-fold.webp" alt="Music home on an unfolded device with a navigation rail" height="460"></td>
    <td><img src="assets/channel.webp" alt="Channel with videos and content tabs" width="240"></td>
  </tr>
</table>
