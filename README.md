# Some

One Android app for streaming and local media: YouTube, YouTube Music, and on-device music and video, without the feature bloat of separate apps.

## Features

- **YouTube:** watch live streams and videos
- **YouTube Music:** search and play music
- **Music recognition:** identify a song playing nearby through the microphone, then play, download or search for it. Signatures are made on the device with a Kotlin port of [SongRec](https://github.com/marin-m/SongRec)'s fingerprinting, by way of [Audile](https://github.com/AudileTeam/Audile); only the signature goes to Shazam, never the audio
- **Local music:** play audio files stored on the device
- **Local video:** play video files, with audio track and subtitle selection for files that embed several

## Tech stack

- Kotlin
- Jetpack Compose with Material 3 Expressive
- Gradle (Kotlin DSL) with a version catalog

Minimum Android version: 8.0 (API 26).

## Building

Requires Android Studio or the Android SDK with a JDK.

```sh
./gradlew assembleDebug    # build a debug APK
./gradlew installDebug     # build and install on a connected device
./gradlew test             # run unit tests
```

On Windows, use `gradlew.bat`.
