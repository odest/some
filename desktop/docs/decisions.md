# Decisions

What was decided while bringing the mobile app's features to the desktop, and why. The newest is at
the end of its section.

## Structure

- **Our own YouTube and YouTube Music access, in `core/` (`some-core`).** No YouTube library is
  a dependency. The crate knows nothing of the interface, so it can move to a repository of its own.
- **The core's calls block.** They run on threads made for waiting (`blocking::unblock`), never on the
  interface's. It keeps the core free of an async runtime, which GPUI would not share anyway.
- **HTTP with `ureq` over Windows' own TLS.** `ureq` is small and blocking. With Windows' TLS no C
  library has to be built, and the certificates Windows trusts are trusted.
- **Tests read recorded answers** in `core/tests/data`, cut down to what is read and without
  anything about who asked. Tests that ask YouTube itself are ignored by default:
  `cargo test -p some-core -- --ignored` runs them.
- **A page asks for its list by drawing it.** `Feeds` answers with what is there and asks for the rest
  after the frame, in one place for every page. Lists stay for half an hour, so going back is instant.
- **Everything outside the app is behind the `Source` trait.** Tests and screenshots run on made-up
  content and never ask YouTube. `sample.rs` is there for them only; the app itself is to end up without it.
- **What the user keeps is in the [library of the core](../../docs/core.md)**, `library.db`, which the phone has
  too. The app has all of it in memory, where pages read it, and a thread of its own writes each change.
- **What only this computer needs is one JSON file each**: settings, past searches, how lists are shown.
  They are replaced as a whole, so a crash can't leave half a file.
- **Pictures are decoded at the size they are drawn in**, away from the interface's thread, and only
  while something draws them.

## Log

- **What goes wrong is written to `%LOCALAPPDATA%\Some\logs\some.log`.** Started from the Start menu the app
  has no terminal, so nobody could say afterwards why something failed. The folder is the one that
  stays on the computer, and Zed, which is made with GPUI too, has its log in the same place.
- **It holds up to 1 MB, and one older file stays**, `some.old.log`. It goes on from run to run, and each
  line is written at once, so that a crash leaves its reason. Panics are written too.
- **It is made to be shown to others.** Addresses are cut after their host, since YouTube's hold the user's
  own, the user's folder is `~`, and what was searched for isn't named. Nothing is sent anywhere.
- **No logging library.** All this takes is a file and a rule for when it is full.

## Playback

- **The `VISIONOS` client's HLS address plays everything.** It needs no JavaScript and no PO token.
  Direct `googlevideo.com` addresses stop with 403 after the first megabytes without a PO token.
- **When YouTube takes the app for a bot, it waits and asks again** instead of going on to the next song. Of
  120 requests 5 were refused this way, and the same songs came when they were asked for again. Going on
  ran through a whole queue in seconds.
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
  waits for six seconds. It goes up only from below 720p, since what was loaded is loaded again.
- **Another quality takes over once it has loaded**, as on the phone. mpv stops for whatever it opens,
  for two to five seconds, and also if the quality is added as a track. So `stage.rs` opens it in a
  second mpv, paused and as far ahead as the connection needs to load it. Once the first gets there the
  second goes on, and the first one ends. For that time both load, and memory is needed twice. If there
  is nothing to play on with, or the other isn't there after 30 seconds, it is opened in place.
- **Two openings of a live stream are told apart by when each began**, since mpv counts from there. If
  that says they are more than 30 seconds apart, the clocks don't belong together, and it is opened in
  place.
- **Shaders are kept in the folder for caches.** Each mpv would compile them anew, for a fifth of a
  second in which the picture stands still.
- **It goes on by itself after the connection broke off**, up to six times with longer and longer
  waits. FFmpeg skips the parts it can't get and would show the end, so the player notes where parts
  are missing, and the video is opened again once it gets there.
- **SponsorBlock never learns which video plays.** It gets the first four characters of a hash of the
  ID and answers with every video that has them. Parts that touch become one, and a part the user goes
  into plays, as on the phone.
- **Where videos were left is kept for the last 200**, as on the phone: from five seconds on, and not
  for live streams, Shorts, or what was played to its end.
- **Music has a player of its own**, which mpv gives no picture to. A song's sound is one media list of
  its HLS address, which goes to mpv as it is. Those addresses are kept for five hours, and the next
  song's is asked for while one plays, so that it starts at once.
- **A song brings its radio, a list brings itself.** From search and shelves YouTube Music's radio
  follows the song, and more of it once three songs are left. From an album, a playlist, or the library
  the rest of that list follows. A list starts with its first part while the others join, up to 200
  songs. Shuffled from its start it is loaded whole first, or only its beginning would be shuffled.
- **On an artist's page a music video plays as a song**, with its radio, as on the phone. In a search it
  opens as a video, as there too.
- **A song that isn't available is passed**, with a message. A broken connection is waited for as with
  videos.
- **Shuffling keeps the current song first.** On the phone the player's own order decides, and songs
  can end up behind the current one.
- **An album is known by its playlist's ID**, not its page's. The queue of that playlist is its page,
  and the same ID makes the link that is shared.
- **Every list is asked for with a `Query`**, also to be played or queued as a whole (`gather.rs`). What
  its page has loaded is taken over from there, and the rest joins what plays.
- **What can be done with items is in `actions.rs`**, once for menus, buttons, and selections.
- **The texts the phone has too are in `../i18n/`, the others in `i18n/`**: see
  [The texts of the apps](../../docs/i18n.md). `build/texts.rs` writes a function from each, so the
  compiler finds a text that isn't there, one that gets the wrong values, and one nothing uses.
- **What is kept says nothing that changes by the day.** A liked video is kept without its views and its
  age, which would be wrong soon, and playlists hold songs and videos whole, so they show without a
  network.
- **mpv cuts a video off that fills the window**, rather than GPUI drawing a larger one, so that
  subtitles stay in sight. A pinch on a touchpad does it, as on the phone's screen, and so does the wheel
  with Ctrl held, since most mice can't pinch. On its page a video is always there as a whole.
- **A video on the full screen has nothing over it while the pointer rests.** Its title, the controls, and
  the pointer go together after three seconds, and come back together once it moves. The window's own
  bar isn't there at all, as in other players: Escape, F, and two buttons lead back. GPUI can't hide the
  pointer, so `system.rs` asks Windows to.
- **Windows' media controls stand in for the phone's notification of what plays.** GPUI has nothing for
  them, so `controls.rs` asks Windows for those of the window. Like there, only songs have a button for
  the next and the previous one.

## Layout

- **Every tab keeps the pages that are open over it**, and where they are scrolled, as Android's
  navigation does. A press on the open tab leads to its first page, another one to that page's top. What
  the rail's shortcuts open belongs to no tab, or Home would lead to a channel picked there.
- **The window's width decides how the rail and the queue show.** The rail is wide from 1200 dp on. It
  never lies over the page: opened in a narrower window it takes room from the page, and closes with the
  next change of its size class. The queue closes when the window gets too narrow to have it beside the
  page, and comes back with the room. It can still be opened over the page there by its button.
- **Every page fills the window's width**, also settings and forms, which Material, Windows, and GNOME would
  rather keep to about 1000 pixels. With all pages alike, titles and content stay in place from one to the
  next. In a maximized window at 1536 dp a setting's row is about 1000 dp wide, as Windows' own. At 2560 dp it
  is twice that, with its name far from its switch: if that turns out to be a nuisance, a limit for such
  windows alone is the way.
- **A page about one thing has its cover, words, and buttons at its side, or centred over its list** as on
  the phone. All of its buttons are together. Play all has a row of its own where its label, which is
  longer in Turkish, would leave the others no room.
- **What stands in for a page's content is in the middle of the room that is left**: that there is none,
  that it couldn't be loaded, or that it is on its way. `scroll_page` makes what it holds as high as the
  page for that, so whatever lies between the two has to grow too.
- **The selection's toolbar floats over the page's foot**, unlike the phone's at the top. Pages have no
  bar there that it could stand in for, so it lay over the first items and the cover.
- **Chapters are in one place at a time**: beside the video from 860 dp on, where the chapter's name opens
  and closes them, and over the video in a narrower window and on the full screen.
- **A button that is only an icon has its name in a tooltip.** One with a label has none, which would only
  say it again.
- **The interface is laid out from left to right in every language.** GPUI Kit follows Windows' language, and in
  Arabic or Hebrew put every text at the right while icons and pages stayed. `main.rs` holds it until the pages
  can be mirrored too.

## Files on the computer

- **They are looked for in the folders of Windows' Music and Videos libraries, in the user's own Music
  and Videos folders, and in Downloads.** The phone asks Android's index of media for all there is, which
  Windows has nothing like. Whoever keeps media elsewhere adds the folder to the library in the Explorer.
  A library can be without the user's own folder, or name only one that is gone, so that one is always
  looked through.
- **They are looked for again when the library is opened or the window is come back to**, and only files
  that changed are read again. What they say is kept in the folder for caches.
- **`lofty` reads what songs say, and Windows what videos say.** Windows gives a wrong length for MP3
  files with a cover in them, and it takes longer. It is asked about the few songs `lofty` can't read.
- **Thumbnails of videos come from Windows**, which keeps them for the Explorer too. mpv makes those it
  can't: it has nothing for HEVC until that is installed from the Store.
- **Only subtitles inside a video are offered**, not files beside it, as on the phone.
- **Windows' copy of ICU names languages, writes numbers and ages, and tells one from many**, since it can
  do so in the app's language, which may be another than Windows'. Android does it with the same library,
  so both apps say the same.
- **Files that are only in OneDrive show by their name.** Reading them would download them.
- **A deleted file is gone from every list too**, and isn't in the recycle bin, as the dialog says. The
  phone deletes for good as well.

- **Sharing a file puts it on the clipboard**, from where it can be pasted into a folder, a mail, or a
  chat. GPUI's clipboard leaves files out on Windows, so `system.rs` hands them to Windows itself.

## Downloads

- **They come through the same HLS streams as for playing.** The addresses of whole files that the phone
  uses break off after the first megabyte without a token that only a browser can make.
- **The app writes the MP4 files itself.** The streams have H.264 in MPEG-TS, VP9 in pieces of MP4, and AAC
  with ADTS headers, and all only need another wrapping, which `mp4.rs` and `segments.rs` in `some-core` do. ffmpeg would
  add tens of megabytes to the app, and mpv can only record what it plays.
- **Videos are saved in up to 1080p unless more is asked for**, as on the phone: up to there YouTube has
  H.264, which Windows' own player and the thumbnails in the Explorer can read. Above that it only has VP9.
- **A quality is set once in Settings, or asked for with each video.** The dialog waits for what the video
  has, with the size of each. For several videos at once nothing is looked up: it offers every quality, and
  each video is saved in the best one it has up to there. Music has nothing to pick, as YouTube's only
  other sound is worse and saves some 2 MB a song.
- **Every list of qualities has all of them**, from 2160p to 144p, and names them alike (`words::quality`).
- **Five parts of a stream are fetched at once, and three downloads.** A part is asked for again for half
  a minute, and if its address has expired the stream is asked for anew, up to three times, and goes on
  where it was.
- **They go where Windows saves to its Music and Videos libraries**, so that they show up in the
  library. They are put together in the folder for caches and only moved there once they are whole.
- **The rings on covers and on the video's page stand in for the phone's notification**, and "Cancel
  download" in the menus for its button.

## File transfer

- **The computer is on the network from the first time the tool is opened**, and from then on while the
  app is open. The identity it has there, `nearby.json`, says that it was. Windows' firewall asks about an
  app that listens, which would be out of place before anybody wanted it.
- **The identity is in the local folder of the app's data**, not in the one that follows the user to other
  computers: two computers with the same one would take each other for themselves.
- **What comes is put together in the folder for downloads' parts** and moved to its place once it is whole,
  so nothing broken off is ever seen there. A name that is taken gets a number.
- **Music and videos go where downloads go**, and everything else to Windows' Downloads folder.
- **The taskbar's button flashes when files are offered** while another window is in front. A notification of
  Windows would need the app to be registered for them.
- **Escape declines what is offered**, as the dialog's own cancel. Enter accepts nothing by itself.

## Media tools

What the tools do and how their pages work is in [Media tools](../../docs/media-tools.md#on-the-screen). Here is
what only concerns Windows.

- **Frames for the timeline come from mpv**, one player that jumps through the file and draws small pictures,
  so there is no second decoder. How loud a song is comes from it, too, played as fast as it can be.
- **On the pages of the first three tools single keys belong to the file**: Space plays, the arrows go a second
  on or back, and I and O start and end the part, as in many editors. They do nothing while something is typed.
- **In a low window the timeline is beside the pane with the fields** rather than under it, so that the video,
  the timeline, and Save are seen at once.
- **A corrected song takes the old one's place with `ReplaceFileW`.** The file keeps its age, by which the library
  is sorted, and its permissions. mpv reads on from the old one, which Windows deletes once it is let go of.
- **Save is always there, and only pressed once something was changed**, so the page never jumps.

## Microphone

- **It is heard as it is (`AUDCLNT_STREAMOPTIONS_RAW`).** The noise suppression many drivers have takes
  music for noise: with it a song in the room came out as near silence, and nothing was recognized.
- **WASAPI is used directly**, and turns the sound into what the fingerprint needs, 16 kHz in mono, so
  no library for sound is added for it.
- **It is open only while the dialog listens.** Closing the dialog lets go of it at once.

## Syncing

- **What another device has changed is read whole**, on the thread that writes, so it is read after
  everything that was changed here. If something changes here meanwhile, it is read once more.
- **Syncing puts the computer on the network**, as opening the file transfer does, so it is there the next
  time the app is opened. Turning it on is when Windows' firewall asks.
- **Another device's wish to be paired opens a dialog over any page**, as files that are offered do, and
  flashes the taskbar's button.

## Requests

- **YouTube is asked in English (`hl=en`)** and the app words counts and dates itself. YouTube only
  gives them as text, and reading that text in every language isn't possible. YouTube Music is asked in
  the app's language, since its shelves' titles are shown as they come. What it says about songs and
  lists is shown in its own words too.
- **What is live is asked for as a visitor** that YouTube gave a name to. Without one it answers the
  first part and nothing for the next.
- **Covers are asked for in the size they are drawn in.** Google's picture servers scale them by a part
  of the address. Only a few sizes are used, so that a cover is seldom fetched twice.
- **What subscriptions uploaded comes from the channels' RSS feeds.** They are a tenth of the size of a
  channel's page and need no key. YouTube makes them anew every 15 minutes, so a channel isn't asked
  sooner. Eight are asked at once, and what came is kept even if the rest is broken off. Pictures aren't
  in the feeds: they come from the channels' pages, once in 30 days.
- **The lists of a channel's uploads stand in for a feed that YouTube refuses.** It answers 503 to nearly
  all feeds once hundreds are asked for: of 315 channels 8 came, and asking again brought 10 more. The
  lists came for all 315, in 42 seconds. They take ten times as much, so the feeds are still asked
  first, and rest for 15 minutes after one was refused. One list has everything with its dates, and a
  second one says which of that are Shorts. It is only asked for if something is short enough to be one.
- **The home page of YouTube Music is kept for the next time the app is opened**, where it shows at once.
  It is asked for again if it is older than an hour, as on the phone.
- **What can be asked for again is in the folder for caches**, the pictures, that page, and what
  subscriptions uploaded, and what the user made is in the one for the app's data.
