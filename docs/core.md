# The shared core

How both apps reach YouTube and YouTube Music, recognize songs, exchange files with other devices, and
keep what the user has, what was decided on the way, and where the work of moving the Android app onto
it stands. Read this first after a break.

## Structure

```
core/             some-core: YouTube, YouTube Music, song recognition, file transfer, the library, and
                  keeping it the same on several devices, in Rust, for both apps
core/localsend/   LocalSend's core, unchanged, which only core/src/nearby/ uses
desktop/          uses it as a Rust dependency
mobile/bridge/    some-bridge: what Kotlin sees of it, through UniFFI
mobile/app/       .../youtube/ keeps the app's own types, filled from the bridge
```

- `some-core` knows nothing of either app's interface, nor of Android.
- `some-bridge` only translates: it holds no logic YouTube's answers need.

## Decisions

- **The core stays in the desktop's Cargo workspace** (`members = ["../core"]`), so its tests run with
  the versions the desktop ships, from either folder, and there is no third lock file. Cargo takes
  `core/localsend` for a member, too, and leaves no way to say otherwise without changing it, so
  `--exclude localsend` leaves its tests out: one of them fails on Windows, whose clock is too coarse.
- **One `rust-toolchain.toml`, at the root**, so every Rust folder is built with the same version.
- **TLS**: Windows keeps its own. Elsewhere it is rustls with Mozilla's roots inside the library.
  Android 8.0 doesn't know Google's own roots, only the older one that vouches for them until January
  2028, so asking the system (rustls-platform-verifier) would stop working there one day, and it needs
  a Kotlin part and a start-up call besides. rustls's cryptography is aws-lc-rs: 600 KB more than ring,
  whose use rustls has deprecated, and the NDK's clang is all it needs. LocalSend's core brings ring
  along and makes it rustls's default, but the core names aws-lc-rs wherever it asks YouTube, so each
  keeps its own.
- **The bridge is UniFFI 0.33 with JNA** (`java_8_compatible`, since minSdk is below 28); its bindings
  without JNA are still experimental. `mobile/bridge` is a workspace of its own, with a release profile
  made for size. It copies the core's types into its own, because a video or song of the core can hold
  a file on this computer, and because Kotlin is easier to write with `Long` than with `ULong`.
- **Gradle builds it**: `buildBridge` runs Cargo for every ABI and `generateBridgeKotlin` runs the
  generator in `mobile/bridge/bindgen`, so its version always matches the library's. Both build types
  use Cargo's release profile: what is tried is what ships. Output is in `mobile/build/rust`, which git
  already ignores.
- **YouTube is asked in English** by both apps. The Android app always was: NewPipe Extractor only
  supports `en-GB`, whatever language is passed to it. The app words counts and dates itself.
- **Region**: the app language's, else the device's, else `US` for YouTube and YouTube Music alike.
  NewPipe Extractor fell back to `GB`.
- **YouTube Music is asked in the app's language**, as it was, since it words its shelves itself. Artists
  without a page of their own are named too, where the old library left them out of a song's line.
- **Songs play as HLS**, the core's address of their sound: AAC of 128 kbit/s, where the old library
  gave Opus of about 145. YouTube has no Opus in HLS, and addresses of whole files break off after the
  first megabyte. The address is looked up when the player opens the song and kept for an hour. If it
  stops working on the way, it is looked up again and the song goes on from where it was.
- **Downloads keep the parts that have come** in a folder of the app, so one goes on after a failure or
  after the app was closed, and the core writes the file from them once all are there. The desktop saves
  straight into the file and keeps none. The tags are still written in Kotlin, as before.
- **A video is saved in the quality that is asked for, always as MP4** with AAC. YouTube has up to 1080p
  in H.264, which plays everywhere, so that is taken wherever there is one; above it there is only VP9,
  which goes into the file as it comes. Of two that are else the same, the one that isn't HDR is taken.
  WebM and Opus aren't offered: YouTube has no Opus in HLS, and WebM can't hold AAC.
- **How large a quality is stands in the address of its list**, so it can be shown before anything is
  fetched. It is that of YouTube's own MP4 file, which ours comes within some KB of.
- **R8 needs rules for JNA** (`mobile/app/src/main/keepRules/app.keep`), which ships none.
- **The Android side keeps its own types** (`YouTubeVideo`, `SearchItem`, …), which screens and saved
  lists use, and only fills them differently. `YouTubeChannel` and `YouTubePlaylist` stand in for the
  library's types that two screens used directly.
- **A Takeout zip is unpacked in Kotlin**, and the core reads the list in it: the core needs a file it
  can move around in, and not every Android app that shares one gives that.
- **Songs are recognized by the core, from sound the app hands it.** Each app only opens its microphone
  and says what went wrong with it. The core decides when it has heard enough: it asks Shazam after
  every three seconds, and gives up after fifteen.
- **The fingerprint is Audile's Rust code**, in `core/src/recognition/`, nearly as it is there, so that
  its fixes can be taken over. Shazam gets the fingerprint, never the sound, and no place: where it asks
  for a time zone, every device names the same one.
- **New versions are looked for on GitHub**, in the list of the latest 30 releases (`core/src/releases.rs`).
  Both apps are released from one repository, so the one GitHub calls the latest may be the other app's.
  A release counts once it has a file to install: the files come some minutes after it.
- **LocalSend's core is a copy, not a dependency** ([why, and how to update it](../core/localsend/README.md)),
  and nothing outside `core/src/nearby/` sees its types, so a new version only changes something there.
- **LocalSend's core is asynchronous and `some-core` waits.** `nearby` has a small tokio runtime of its
  own, and an app waits for its next `State` on a thread it has for that, as for any call.
- **The app opens the files and the core moves the bytes**, piece by piece. On Android a picked file is
  only an address the system opens, and a saved one belongs to MediaStore: both give a file descriptor,
  which the bridge takes over. A file is only reported as arrived once the app has put it in its place.
- **What comes from the network isn't trusted.** `nearby/names.rs` makes every name one that can't leave
  its folder or pass for another, a file may not be larger than it was said to be, and a device is known
  by the hash of its certificate.
- **The devices are found again by themselves**: by multicast, by asking each address of the network, and
  whenever the network changes. A device that stops answering disappears from the list.
- **The media tools are in the core too**, in `core/src/media/`: cutting songs and videos and editing tags
  is the same work in both apps. [Media tools](media-tools.md) has the rest.
- **What the user keeps is one SQLite database**, `library.db`, laid out the same in both apps
  (`core/src/library.rs`): likes, Watch later, saved albums and playlists, playlists of the user's own,
  subscriptions, and where videos were left. Two devices can only have the same if each entry says when it
  was changed, which one file per list couldn't. SQLite is in the public domain and is built along.
- **Every list is in one table**, an entry as the JSON of the core's own type. A new field of a song or a
  new kind of list needs no new layout, and entries are only ever read as whole lists.
- **An entry has the same ID everywhere**: YouTube's for what is there, a UUID for a playlist of the user's
  own. A file is marked as being only on this device.
- **A list is in the order things were added in**, each later than the last one whatever the clock says.
  What is taken out and added again comes last.
- **A database that can't be read is put aside** as `library.unreadable.db` and a new one begun. One of a
  newer version isn't touched: what is changed then is gone once the app is closed.
- **Paired devices are kept the same without a server** (`core/src/sync.rs`), while Some is open on both
  and they are on the same network. Each one asks the other what has changed after the last thing it
  knows of, when they meet and after every change.
- **The last change of an entry counts**, and the first time both get everything. What was taken out is
  remembered until every paired device knows of it. Files are left out, as the other device hasn't got them.
- **Devices say it over file transfer's connection**, as the preview of a file of a kind that only Some
  knows (`core/src/nearby/words.rs`): encrypted, and each side is known by its certificate. LocalSend's
  core stays as it is, and there is no second port for a firewall to ask about. Some says after its
  model that it is Some, so LocalSend is never told any of this.
- **Two devices are paired by a code that both show.** It is made of both certificates and of a number
  from each side, the first of which is settled before the second is known, so nobody in between can have
  both show the same (`core/src/sync/pairing.rs`).
- **A library that comes to another device isn't paired there**, as from a backup: the others know the
  device by its certificate, which stays where it was.
- **What belongs to one device stays out of it**, in the apps: settings, past searches, how lists are shown,
  and the speed of the connection.
- **The core has no version of its own**, since it is only released inside the apps. release-please
  looks for changes in `mobile/` and `desktop/`, so the release workflow repeats each `feat`, `fix`, and
  `perf` commit in `core/` alone as an empty one on `main`, which counts for both apps. A commit that
  also touches one app counts for that app alone, so keep the core's changes in commits of their own.
- **`-PsomeEmulator=true`** adds an APK for `x86_64`. Without it the two released ones are built.

## Done

- The core moved from `desktop/crates/core` to `core/`.
- Gate 1: a YouTube search through the bridge finds videos, page after page, on an emulator with memory
  pages of 16 KB (`SharedCoreTest`). Every `.so` in the APKs is aligned to them.
- Gate 2: a video, a song, and a live stream play in Media3 from the core's HLS addresses, and go on
  after seeking to their middle and their end (`PlaybackTest`).
- YouTube in the Android app: search with its filters and suggestions, channels and their lists,
  playlists, mixes, live streams, the subscriptions' feed and pictures, reading subscriptions, videos,
  Shorts, chapters, storyboards, and subtitles. Compared field by field with what the old library gave
  for the same requests.

- YouTube Music in the Android app: home and its moods, explore, search, artists, albums, playlists,
  radios, the queue, and playing.
- Downloads of songs and videos. The pictures of a downloaded video are the same, bit by bit, as those
  the old library's download gave.
- Song recognition in both apps. The Kotlin port of the fingerprint is gone. Tried with a real song: on
  the desktop from its speakers through its microphone, and on an emulator with the sound fed to its
  microphone, also in a shrunk build.
- NewPipe Extractor, InnerTubeX, and what only they needed are gone from the Android app: ktor,
  nanojson, desugaring, JitPack, and their keep rules.
- File transfer in both apps. How it was tried is in [Tools](tools.md#done). LocalSend's core makes each
  APK about 3 MB larger: it has an HTTP client and server and cryptography of its own.
- Syncing in both apps. Tried between the desktop's real window and the app on an emulator, and between that
  and a program on the computer that uses the same core: pairing from either side, a refusal, changes on
  both sides, 2500 songs at once, changes made while the app was in the background, a device that leaves
  and comes back, and unpairing. The shrunk release build was tried then, too. An emulator is on a network
  of its own, so two devices finding each other over real Wi-Fi is still to be tried.
- The release workflow installs Rust and the NDK for the APKs. It couldn't be tried before a release.

## Stuck

- YouTube Music answers 403 for some ten minutes after about a hundred requests for queues in a few
  minutes. Run its tests one at a time, with pauses.
