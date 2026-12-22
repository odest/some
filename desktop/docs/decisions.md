# Decisions

What was decided while bringing the mobile app's features to the desktop, and why. The newest is at
the end of its section.

## Structure

- **Our own YouTube and YouTube Music access, in `crates/core` (`some-core`).** No YouTube library is
  a dependency. The crate knows nothing of the interface, so it can move to a repository of its own.
- **The core's calls block.** They run on threads made for waiting (`blocking::unblock`), never on the
  interface's. It keeps the core free of an async runtime, which GPUI would not share anyway.
- **HTTP with `ureq` and `rustls`.** Both are small and blocking; `rustls` was in the tree already.

## Playback

- **The `VISIONOS` client's HLS address plays everything.** It needs no JavaScript and no PO token.
  Direct `googlevideo.com` addresses stop with 403 after the first megabytes without a PO token.
- **mpv gets a list with one quality and one sound track**, written by us from YouTube's main list.
  With the main list mpv probes every quality, which took 9 to 19 s before the first frame.

## Requests

- **YouTube is asked in English (`hl=en`)** and the app words counts and dates itself. YouTube only
  gives them as text, and reading that text in every language isn't possible. YouTube Music is asked in
  the app's language, since its shelves' titles are shown as they come.
