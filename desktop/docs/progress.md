# Progress

Where the work of bringing the mobile app's features to the desktop stands. Read this first after a
break. Decisions and their reasons are in [decisions.md](decisions.md).

## Done

- License, this file, and the decisions.
- `some-core`: requests to InnerTube, search, suggestions, the player's and the watch page's answers,
  HLS lists, storyboards, a cache of files, and the store of what the user keeps.
- YouTube search in the app: results of every kind and by filter, more on scrolling, suggestions, past
  searches, failure and retry. Tried with real answers at both window sizes and without a network.
- YouTube playback: quality and Auto, speed, dubs, subtitles, chapters, live streams, Shorts, frames
  over the seek bar, holding down for 2x, playing on from where a video was left, and recovering from a
  lost connection. Tried with real videos at their start, middle, and end, on a slow connection, and
  with the connection gone for a while. That sound comes out was measured with Windows' own meter.
- Sharing copies the link.

## Next

1. YouTube Music search, playback, queue
2. Channel, artist, album, and playlist pages, and the home pages
3. Subscriptions, library, history, settings
4. Local music and video
5. Downloads, SponsorBlock
6. Song recognition

## Known limits

- Videos made for children don't play: YouTube refuses them to the client whose address plays.
- The pointer doesn't go away over a playing video. GPUI has no way to hide it.

## Stuck

Nothing.
