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
  Changing the quality without a stop was tried with a real video, a live stream, and a short clip that
  repeats.
- YouTube Music search: the best match with shelves of every kind, and each kind by itself.
- Music: a song with its radio, albums and playlists from their first part on, the queue with shuffle,
  repeat, Play next, and Add to queue, going on to the next song, and recovering from a lost
  connection. Tried with real songs at their start, middle, and end, at both window sizes, with the
  sound measured.
- Sharing copies the link, or the files of what is on the computer. Tried by pasting eight of them into
  a folder with the Explorer.
- Channels with each of their lists, playlists of videos with Play all and Shuffle, and what is live
  now. Tried with real channels of every kind, one without lists, and a playlist of 200 videos to its
  end.
- Artists with their top songs, Shuffle, Mix, and shelves; albums and playlists of songs; the home page
  of music with its moods and what is new. Tried with real pages at both window sizes, and by playing
  Shuffle, Mix, and a list of 148 songs.
- Subscriptions: from a channel's page, a search, or a file of Google Takeout; their newest videos and
  Shorts on Home, their page with search and order, writing them to a file, and removing them. Tried
  with twelve real channels, one of which is gone, and without a network, and with a file of 120 whose
  feeds YouTube refused. The button beside the way back, F5, Ctrl+R, or a second press on the open tab
  refreshes a page.
- The library: liked songs and videos, Watch later, playlists of the user's own, and saved albums and
  playlists, from menus, selections, both players, and the pages. The order and the layout of every list
  is remembered. Tried by saving a real album, a playlist, and a video, and opening the app again.
- Settings: the theme, the language, and the quality videos start in, which are kept. The app speaks
  English and Turkish. Tried by picking 480p and English, opening the app again, and playing a real
  video, and by looking at every page in Turkish at both window sizes.
- News of a new version, once a day and when asked for, and About in Settings, with the version, the links,
  and the way to report a problem, which shows the log file. Tried with the releases on GitHub, and with
  a made-up version for the message, the card, and the dot.
- Music and videos on the computer, from the Music, Videos, and Downloads folders: songs, albums,
  artists, folders, and videos with their covers, orders, and layouts, playing them, and deleting files.
  Tried with files of 13 formats at their start, middle, and end, a broken one, and by deleting files
  made for it. The sound tracks and the subtitles in a video can be picked, tried with a Matroska file
  that has three and two.
- SponsorBlock: parts of videos are skipped as playing reaches them, marked on the seek bar, and offered
  back for a moment. Tried with a real video that has ten, by playing into them, going into the middle
  of one, and undoing a skip.
- Downloads: a video as MP4 in the quality set or asked for, a song or a video's sound as M4A with its title, artists,
  album, and cover, from menus, selections, and the video's page, three at once, with a ring that fills up
  in place of the cover, and canceling. Tried with real videos of 25, 30, and 60 frames a second, one
  upright, and seven songs: every file was read to its end by ffmpeg without an error, and played in the
  app at its start, middle, and end.
- Windows' media controls show what plays with its picture and its time, and it can be paused, moved, and
  skipped from there or by media keys. Tried with a real song and a real video by reading and pressing
  them through Windows' own interface to them.
- On the full screen a video can fill it. Tried with a real video of another shape and its subtitles,
  while it played and while it was paused. The pinch itself was only tried in a test.
- The Tools page, with a card for each tool.
- Song recognition, from its card in Tools, with Play, Download as music, and Search
  for it. Tried with a real song from the computer's own speakers. The three choices, and a microphone
  that is missing or not allowed, were only tried in tests and pictures.
- File transfer, from its card in Tools, with the devices nearby that have Some or LocalSend. What was tried is
  in [Tools](../../docs/tools.md#done).
- Syncing what the user keeps with the phone or another computer, from Settings. How it works is in
  [Features](../../docs/features.md#syncing-devices).
- The media tools, a card each: cut a song or a video, take the sound out of a video, remove it, and edit a song's
  details. What was tried is in [Media tools](../../docs/media-tools.md#done). Dragging a file from Explorer onto the
  page was only tried in tests.

## Next

Nothing is left of the list: what the phone has and suits a computer is there. The assistant, widgets,
tiles, shortcuts, and Android's share menu aren't part of the desktop app.

## Known limits

- Videos made for children don't play: YouTube refuses them to the client whose address plays.
- The videos on Home show no length if they come from the feeds YouTube has of channels, which don't say
  it. The phone's don't show it either.
- Shorts of a channel that uploads nothing else come last on Home if YouTube refused its feed: the list
  that stands in for it doesn't say when they came out.
- A download ends with the app. On the phone it goes on without it. What was written until then is
  deleted when the app is opened again.
- A transfer of files ends with the app, too. The other side then says that the connection was lost.
- A new file that is being written ends with the app, too. Nothing of it stays.
- The pointer only goes away over a video on the full screen, not over one on its page.

## Stuck

Nothing.
