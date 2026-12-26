# Media tools

What the tools do with the user's own songs and videos. The work is done in the shared core, and both apps
have screens for it. This file says what there is, what was decided on the way, and what a screen has to do.

## The tools

| Tool | In the core |
|---|---|
| Cut a part out of a song or a video | `Make { keep: Keep::All, part: Some(from..until) }` |
| Take the sound out of a video, in the language of choice, whole or a part of it | `Keep::Sound(number)` |
| Remove the sound of a video | `Keep::Silent` |
| Edit what a song says about itself: title, artist, album, album artist, year, track number, cover | `Details`, `correct` |

The first three are one call with other values, and each app has one page for them.

## Structure

```
core/src/media.rs           Media: what a file holds, and making a new one of it
core/src/media/mp4.rs       MP4, M4A, MOV, and 3GP
core/src/media/matroska.rs  MKV, WebM, and MKA
core/src/media/mp3.rs, ogg.rs, flac.rs, wave.rs
core/src/media/details.rs   Reading and correcting tags, through lofty
core/tests/data/            Small files for the tests, made by make_media.py with ffmpeg
mobile/bridge/src/media.rs  The same for Kotlin
```

The desktop's screens:

```
desktop/src/bench.rs            What is open in a tool, its preview, and saving
desktop/src/screens/bench.rs    The page where a file is chosen, and the one of the first three tools
desktop/src/ui/timeline.rs      The timeline, whose ends are dragged
desktop/src/player/still.rs     Frames of a video and how loud a song is, through mpv
desktop/src/details.rs          Correcting a song in its place
desktop/src/screens/details.rs  The page for that
```

Android's, under `mobile/app/src/main/java/dev/odest/some/`:

```
media/OpenMedia.kt, MediaLook.kt      What is open in a tool, what its timeline shows, and saving
media/MediaPreview.kt                 Its preview, through Media3
media/SongFile.kt, CoverPicture.kt    Correcting a song in its place, and its new cover
ui/tools/MediaToolScreen.kt           The page of the first three tools
ui/tools/MediaChooser.kt              Where a file is chosen, for all four
ui/tools/MediaTimeline.kt             The timeline, whose ends are dragged
ui/tools/SongDetailsScreen.kt         The page for correcting a song
```

## Which files

| File | Cut | Where a part starts | Sound out of it | Edit details |
|---|---|---|---|---|
| MP4, MOV, 3GP | yes | the last key picture before | M4A | yes |
| M4A | yes | where asked, to the sample | | yes |
| MKV, WebM | yes | the last key picture before | M4A for AAC, Opus for Opus, else MKA | no |
| MP3 | yes | where asked, to the sample | | yes |
| Opus | yes | where asked, to the sample | | yes |
| FLAC | yes | up to a tenth of a second before | | yes |
| WAV | yes | where asked, to the sample | | yes |
| Ogg Vorbis, AAC without a container, AIFF | no | | | yes |

Everything else, such as AVI or WMA, is `Error::Unsupported`, as are protected files. Files are told apart by
what is in them, not by their names.

## Decisions

- **Pictures and sound are never coded anew.** They are copied as they are, so nothing of their quality is
  lost, a cut takes as long as copying the part, and the core needs no decoder: ffmpeg would add many
  megabytes to both apps. Smaller videos and other formats would need one, so they aren't among the tools.
- **A video starts at a key picture**, often a few seconds before the time that was asked for: the ones in
  between can't be shown without it. `Media::start` says where, so a screen can show it before the user
  decides. MP4 can hide what is too early instead, but players don't agree on that, and the hidden part
  would still be in a file that somebody cuts to share.
- **A song starts where it was asked to.** MP3, M4A, and Opus files need a few frames before that to sound right.
  They are kept, and the file says not to play them.
- **The new file is of the same kind.** Only a sound taken out of a video changes: to what music players know,
  where its coding allows that.
- **Subtitles, chapters, and tags come along**, and move with the start of the part.
- **The original is never written to.** Correcting a song writes a copy too: if the app is closed in the
  middle, the song is still there. The app puts the copy in its place.
- **Only what was changed is written into the tags.** A song can say more than these fields hold, such as the
  day it came out, or each of its artists on their own.
- **`some_core::media` has errors of its own**, since none of those for YouTube fit.
- **No new dependency.** The containers are read and written here, and lofty, which was already used, does
  the tags. It can panic on damaged files, which `details.rs` makes an error of.

### On the screen

- **Each tool has a card and a page of its own**, though three of them share the code. "Remove sound" says
  what it does; an editor with everything in it would have to be understood first.
- **A file is chosen on the tool's page**: dropped there on the desktop, picked in the system's dialog, or
  taken from the list of what is on the device, which only has what the tool can do something with. The card
  for the first two looks like the one for what a transfer sends.
- **What was begun stays** when the page is left: a part that was chosen, or a file that is being written.
  Another tool, or the same one after it has saved, starts anew, and so does one whose file was only opened.
  Corrections to a song also wait while other tools are used, and another song asks before they go.
- **An open file can be closed**, which leads back to the list of what is on the device: with a button beside
  the one for another file on the desktop, and by going back on Android.
- **Only a part to cut can be chosen, not one to take the sound of or to silence**: these are done in one step,
  and a part can be cut before or after.
- **The ends of a part can be dragged, typed, moved with buttons and keys, and set to where it plays.**
  Dragging alone is too coarse on a long video, and not everybody can drag.
- **The start of a video jumps from key picture to key picture**, so it always shows where the new file
  really begins.
- **The preview plays the part and stops at its end.** It is a player of its own: the queue stays as it is, and
  one of the two is heard at a time. With a sound to take it plays that one, and without sound none.
- **The preview is a card like the others**, with the video in it as large as it fits, never on black bars:
  those are lost on a dark page. A loader shows until the first picture is there, which takes up to half a
  second for a large video. On the desktop the last picture stays while the page is left.
- **Only what is needed is said, in one line**: the file's name, and what was saved. Its length is at the
  timeline already. Nothing repeats what the tool does or how its handles are used.
- **The new file goes beside the original**, called after it, such as "Name (cut)". Where nothing can be
  written it goes where downloads do.
- **A song is corrected in its own file**, unlike the other tools: a second one with the right title would be
  in the library beside the wrong one. The song keeps its place in lists and in the queue, which say the new
  title at once, and it plays on.
- **A cover becomes a JPEG of at most 1500 pixels** if it is of a kind that few players know, is larger than
  4 MB, or is only turned by a note of the camera. Any other is kept as it is.
- **A cover can be saved as a picture**, where the user picks in the system's dialog. It is the one that shows,
  so also a new one that isn't in the song yet, and byte for byte as it is there.

### On Android

- **Back closes the file first**, and the list is where it was left. Corrections that aren't saved are asked
  about. Going to another tab asks nothing: the tool still has them when it is opened again.
- **A song is written over where it is**, once the user has allowed it. A new file would be another song to
  MediaStore, and would leave the likes and the playlists. All of the new file lies in the app's own folder
  first, with a note of where it goes, so a song that is half written is finished at the next start. If the
  app may no longer write it then, the corrected song is saved as a new one.
- **The player stops while its song is written**, and plays on from there. It would read half of either file.
- **Times are typed on the keyboard for times**, as the one for numbers has no colon.
- **In a low window, such as a phone's on its side, the header goes while something is typed.** The keyboard
  leaves room for little more than the field.
- **The system's picker for pictures can be missing**, even where the version of Android should have it. The
  one for files takes its place.
- **Up to Android 9, lists show the cover of the album**, as MediaStore has none for each song there. A new
  cover may not show in them.

## What a screen has to do

On the desktop:

```rust
let mut file = File::open(&path)?;
let media = Media::read(&mut file)?;
let about = media.about();                 // its length, whether it is a video, and its sounds
let start = media.start(Keep::All, 83.2);  // show this as where it starts
let starts = media.starts();               // all the places a video can start at; none for a song
let mut out = File::create(&new)?;         // named with media.ending(keep)
media.make(&mut file, &make, &mut out, &Work { stop: &stop, progress: &progress })?;
```

On Android, `MediaFile.open(descriptor)` stands for the first two, and `MediaWork` for `Work`.
`songDetails`, `songCover`, and `correctSong` edit a song. A descriptor that is handed over belongs to the core,
so detach it: `openFileDescriptor(uri, "r")!!.detachFd()`. The new file of `correctSong` has to be open for
reading too, as `"rw"`.

- Reading and making block: use `Dispatchers.IO`, or a background task. `about`, `start`, `starts`, and
  `ending` are quick, also while a file is being made.
- Write to a new file, and delete it on any error, also after stopping.
- On Android, a new file in `MediaStore` should be pending until it is whole. Replacing a song the app didn't
  make needs the user's consent (`MediaStore.createWriteRequest`).
- `Sound::language` is a code of two or three letters. Show the platform's name for it, or else `name`, or
  else the number of the sound.
- With `Error::Unsupported`, say that this kind of file can't be cut.

## Done

- The core and the bridge. Cuts of files made by ffmpeg were decoded and compared with the originals, picture
  by picture and sample by sample: H.264, HEVC, VP8, and VP9, with AAC, AC-3, Opus, Vorbis, FLAC, ALAC, and
  plain sound, with and without open groups of pictures, in fragments, live, and turned on their side.
- Hundreds of thousands of files damaged at random: every one ends with a file or an error.
- The core on an Android emulator, on shared storage: the files are the same as those made on Windows, and
  Android's own scanner reads their length and titles.
- A part of a minute of a video of 356 MB takes a tenth of a second on the development computer.
- The desktop's screens. Tried in tests, in pictures of narrow, low, and wide windows, and with files made by
  ffmpeg: a part of a video in two languages, stopping while 1.5 GB are written, the sound of either
  language, a silent copy, and corrections to all kinds of songs, also while mpv plays them. ffprobe read
  what came out.
- The screens on Android. Tried in tests and by hand on emulators of a small phone, a phone, and a foldable
  with Android 15, also on their side and with the keyboard open: a part of a video, the sound of either
  language, a silent copy, and corrections to a song that plays and is liked, one from the system's picker,
  and one that the user first refused to have changed. The release build cuts and corrects too.

## Not done

- The screens on Android haven't been tried on a version before 15, where writing another app's song takes
  other ways: a permission up to Android 9, and a question of its own on Android 10. The system's picker for
  pictures hasn't been either, as the emulators lack it.
- MKV files know the time of a frame of sound but not of a sample, so a sound taken out of a part of one
  starts and ends up to 35 ms from where it was asked to.
- The first tenth of a second of a part can sound slightly different where the coding needs what is no longer
  there and the file can't hide it: Opus in MKV and WebM, and MP3 files of low bit rates.
- An MKV part can show one or two pictures more after its end, as those are needed for the last ones.
