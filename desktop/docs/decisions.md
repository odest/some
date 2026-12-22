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

## Playback

- **The `VISIONOS` client's HLS address plays everything.** It needs no JavaScript and no PO token.
  Direct `googlevideo.com` addresses stop with 403 after the first megabytes without a PO token.
- **mpv gets a list with one quality and one sound track**, written by us from YouTube's main list.
  With the main list mpv probes every quality, which took 9 to 19 s before the first frame.
- **A dubbed video plays in its original sound** unless another is picked. YouTube's list marks no track
  as the default for these, so the core reads which one is the original from its name.
- **The stream and what surrounds it are two requests.** The stream is all that playing needs. The
  channel, views, date, and chapters come from a second, slower one that runs beside it.

## Requests

- **YouTube is asked in English (`hl=en`)** and the app words counts and dates itself. YouTube only
  gives them as text, and reading that text in every language isn't possible. YouTube Music is asked in
  the app's language, since its shelves' titles are shown as they come.
