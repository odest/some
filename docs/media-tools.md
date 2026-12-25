# Media tools

What the tools do with the user's own songs and videos. The work is done in the shared core, and both apps
can call it. No screen uses it yet. This file says what there is, what was decided on the way, and what a
screen has to do.

## The tools

| Tool | In the core |
|---|---|
| Cut a part out of a song or a video | `Make { keep: Keep::All, part: Some(from..until) }` |
| Take the sound out of a video, in the language of choice, whole or a part of it | `Keep::Sound(number)` |
| Remove the sound of a video | `Keep::Silent` |
| Edit what a song says about itself: title, artist, album, album artist, year, track number, cover | `Details`, `correct` |

The first three are one call with other values, so they can also be one screen.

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

## Not done

- The screens, and the texts for them in `i18n/`.
- The bridge compiles and its Kotlin side is written, but no Kotlin code has called it.
- MKV files know the time of a frame of sound but not of a sample, so a sound taken out of a part of one
  starts and ends up to 35 ms from where it was asked to.
- The first tenth of a second of a part can sound slightly different where the coding needs what is no longer
  there and the file can't hide it: Opus in MKV and WebM, and MP3 files of low bit rates.
- An MKV part can show one or two pictures more after its end, as those are needed for the last ones.
