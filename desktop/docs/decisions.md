# Decisions

What was decided while bringing the mobile app's features to the desktop, and why. The newest is at
the end of its section.

## Structure

- **Our own YouTube and YouTube Music access, in `crates/core` (`some-core`).** No YouTube library is
  a dependency. The crate knows nothing of the interface, so it can move to a repository of its own.
- **The core's calls block.** They run on threads made for waiting (`blocking::unblock`), never on the
  interface's. It keeps the core free of an async runtime, which GPUI would not share anyway.
- **HTTP with `ureq` over Windows' own TLS.** `ureq` is small and blocking. With Windows' TLS no C
  library has to be built, and the certificates Windows trusts are trusted.
- **Tests read recorded answers** in `crates/core/tests/data`, cut down to what is read and without
  anything about who asked. Tests that ask YouTube itself are ignored by default:
  `cargo test -p some-core -- --ignored` runs them.
- **A page asks for its list by drawing it.** `Feeds` answers with what is there and asks for the rest
  after the frame, in one place for every page. Lists stay for half an hour, so going back is instant.
- **Everything outside the app is behind the `Source` trait.** Tests and screenshots run on made-up
  content and never ask YouTube. `sample.rs` is there for them only; the app itself is to end up without it.
- **What the user keeps is one JSON file per list**, written by a thread of its own and replaced as a
  whole, so a crash can't leave half a file. The lists are small, and a database would add more than it saves.
- **Pictures are decoded at the size they are drawn in**, away from the interface's thread, and only
  while something draws them.

## Playback

- **The `VISIONOS` client's HLS address plays everything.** It needs no JavaScript and no PO token.
  Direct `googlevideo.com` addresses stop with 403 after the first megabytes without a PO token.
- **mpv gets a list with one quality and one sound track**, written by us from YouTube's main list.
  With the main list mpv probes every quality, which took 9 to 19 s before the first frame.
- **A dubbed video plays in its original sound** unless another is picked. YouTube's list marks no track
  as the default for these, so the core reads which one is the original from its name.
- **The stream and what surrounds it are two requests.** The stream is all that playing needs. The
  channel, views, date, and chapters come from a second, slower one that runs beside it.
- **libmpv is loaded when it is first needed**, from beside the program. Linking against it would keep
  the whole app from starting without it. It is 120 MB, so it isn't in the repository:
  `scripts/get-libmpv.ps1` fetches it. It has to be from 15 October 2026 or later, when mpv learned to
  draw with Direct3D 11 for others.
- **mpv runs on a thread of its own** and is only sent commands it answers later. The interface never
  waits for it. A frame is handed to the window once the graphics card has finished it; the window
  would wait for the card otherwise.
- **The list goes to mpv as text (`memory://`)**, so no file is written for each video. FFmpeg doesn't
  recognize an HLS list without a name, so its format is named. Without that mpv takes it for a playlist
  and plays the picture without the sound.
- **The picture is drawn as large as the player is**, in the screen's pixels, and not at all while
  nobody sees it. While the window's size changes the last size is stretched for a moment.
- **Auto picks the sharpest quality the connection carries**, by YouTube's peak rate and what came in
  lately, and nothing sharper than the screen shows. It goes down when the video runs out twice or
  waits for six seconds. It goes up only from below 720p, since a change breaks off for a moment.
- **It goes on by itself after the connection broke off**, up to six times with longer and longer
  waits. FFmpeg skips the parts it can't get and would show the end, so the player notes where parts
  are missing, and the video is opened again once it gets there.
- **Where videos were left is kept for the last 200**, as on the phone: from five seconds on, and not
  for live streams, Shorts, or what was played to its end.
- **What can be done with items is in `actions.rs`**, once for menus, buttons, and selections.

## Requests

- **YouTube is asked in English (`hl=en`)** and the app words counts and dates itself. YouTube only
  gives them as text, and reading that text in every language isn't possible. YouTube Music is asked in
  the app's language, since its shelves' titles are shown as they come.
