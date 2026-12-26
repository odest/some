# Tools

What the apps can do besides playing media is in the Tools tab. This file says how it is
built, what was decided on the way, and how far the work is.

## Structure

| | Android | Desktop |
|---|---|---|
| The page | `ui/tools/ToolsScreen.kt` | `src/screens/tools.rs` |
| A card, and a row of the list | `ui/tools/ToolCard.kt` | `src/screens/tools.rs` |
| Music recognition | `ui/tools/RecognitionSheet.kt`, `recognition/` | `src/screens/dialogs.rs`, `src/recognition.rs` |
| File transfer | `ui/tools/`, `transfer/` | `src/screens/transfer.rs`, `src/transfers.rs` |
| Media tools | `ui/tools/MediaToolScreen.kt`, `ui/tools/SongDetailsScreen.kt`, `media/` | `src/screens/bench.rs`, `src/screens/details.rs` |

The media tools cut songs and videos, take the sound out of a video or remove it, and correct what a song says
about itself. [Media tools](media-tools.md) is about them.

What happens on the network is in the core for both: `core/src/nearby.rs` and its folder, over the copy of
LocalSend's core in `core/localsend/`.

## Decisions

### The page

- **Tools is the fourth of five tabs**: Home, Search, Library, Tools, Settings. Its icon is a toolbox. A
  wrench beside Settings' gear would look like more settings.
- **Music recognition and file transfer have large cards, the other tools small ones under them.** These two are
  used for their own sake and in a hurry, the others once there is a file to change. All have the icon on a
  Material shape of its own, the name, and what the tool does.
- **The page's width decides, on both apps.** The large cards are side by side from 220 dp each on, so also on a
  phone that is held sideways. The small ones are a list, and from 320 dp each on cards in two columns or in
  four, never three: none is alone in a row, and their edges are those of the large ones.
- **A tool opens over the page, not in the card.** Going back from it returns to the cards, however it was
  opened.
- **A tool the device can't run has no card**, as music recognition without a microphone. There is no
  "coming soon" either.

### On Android

- The large cards are one below the other on a phone, and only so high that on the smallest one the list
  shows under them.
- The app shortcut, the Search widget's button, and the Quick Settings tile open the Tools tab listening.
  Going back closes the panel, then goes to Home as from any tab, then leaves the app.
- "Search for it" closes the panel before it goes to the Search tab, which searches right away without
  opening its keyboard.

### On the desktop

- In a wide window Tools is in the rail under Library, and Settings keeps its place at the foot.
- Without a microphone the card stays and its dialog says what is wrong, as before: a computer's microphone
  comes and goes with its plug.

### File transfer

How others do it was looked at first: LocalSend, Quick Share, AirDrop, and PairDrop. The page follows
LocalSend's flow, in the apps' own look.

- **There is one page, without sides for sending and receiving.** It has what is selected and the devices
  nearby under it. Receiving needs no page: others see the device while the app is open, and it asks when
  something comes.
- **Files, folders, texts, and what was copied can be sent**, on the phone also pictures and videos from the
  system's photo picker. Each has a button on one card, which shows the selection in their place once there is
  one. "Edit" opens a page where parts of it are left out and texts are changed.
- **The files come first and the device under them.** A device can be pressed without any files, too: then
  they are picked and go there.
- **The devices are looked for all the time, and anew with the button over them.** Without it every address of
  the network is only asked while no device is there, so a second one that doesn't hear the call to all of
  them would stay out of the list. LocalSend empties its list for that; here the devices stay in their
  places. On the desktop F5 does it, too.
- **Each transfer has a page of its own**, with the total over the files and how far each file is. Who the other
  device is, how many files there are, and how fast it goes is behind "Advanced". Going back asks whether to
  cancel; on any other page of the app it goes on, and the device's row leads back to it.
- **The files stay selected until a transfer that brought all of them there is closed.** If the other side
  declines, or some of it fails or is canceled, everything is still there to be sent again.
- **A file that didn't arrive says why, and can be sent again alone.** It joins the transfer it was part of. What
  the network breaks off isn't sent again by itself. It leaves nothing behind, and both sides count it as
  missing.
- **What others send is asked about over whatever is open**, on the whole screen of a phone and in a small dialog
  on the desktop. It names the device and says how many files there are. If the sender takes it back, it says
  so instead of only going away. Pressing beside it does nothing: a press that was meant for what was there a
  moment ago mustn't decide.
- **A text shows at once**, with a button that copies it, and one that opens it if it is a link. Nothing is asked
  before, as nothing is saved.
- **Accepting on another page doesn't leave it.** A message says that files are coming, and one how it ended,
  each with a button that opens the transfer. On the tool's own pages it opens by itself.
- **A folder stays together among the downloads**, with the folders in it, also when there are songs or videos in
  it. One whose name is taken gets a number, so nothing is mixed up with what is there. Empty folders aren't
  sent.
- **The button at the page's end says what name the others see**, and the address and the port they reach.
- **A device is on the network from the first time the tool is opened**, and after that whenever the app is
  open. Before that Windows' firewall would ask, and Android for a permission, people who never want this.
- **A device that wants a PIN isn't supported**, and the page says so.

#### On Android

- **The device is on the network while the app is on the screen**, and for up to three minutes behind the
  system's file picker, which would otherwise cut off the search at every pick. A transfer that has begun
  goes on without the app.
- **A foreground service of the type `connectedDevice` carries it on.** `dataSync` may only run six hours a
  day from Android 15 on. Its notification shows the progress, stops the transfer, and opens its page. It also
  keeps the processor and Wi-Fi awake, or both would sleep soon after the screen.
- **Android 17 closes the local network** until the user allows it (`ACCESS_LOCAL_NETWORK`). That is asked
  for when the tool is first opened, and the page says so and offers it again after a refusal. Older ones
  don't ask.
- **Permission for notifications is asked for with the first transfer.** Without it transfers work the same.
- **Media comes from the system's photo picker**, which needs no access to the gallery. It may name a picture by a
  number instead of its file's name. Where there is no photo picker, the file picker shows pictures and videos.
- **Music goes to Music, videos to Movies, and everything else to Download**, through MediaStore, which shows
  a file to others only once it is whole and gives a taken name a number.
- **A received song or video opens in the app**, any other file in the app the system has for it. "Show in folder"
  opens the system's file manager there, and the list of downloads where it can't.
- **It isn't in the share menu, nor in the menus of songs and videos.** It starts in Tools alone.

## Done

- The Tools tab on Android, with music recognition moved there from Search. Tried on the emulator: the
  card, the widget, the shortcut, and the tile, both after a force stop and over another app; not found,
  play, and search for a song put in by hand.

- The Tools page on the desktop, with music recognition moved there from Search. Tried in tests and in
  pictures of a narrow, a medium, and a wide window, in both themes and both languages.

- The media tools on both. [What was tried](media-tools.md#done) is with their decisions.

- The core's file exchange, over a copy of LocalSend's core, and its bridge to Kotlin. Tried between the
  emulator and a computer both ways, with files of 30 and 25 MB that came out the same.

- File transfer on the desktop. Tried in the real window with a second device on the same computer: files
  picked in the system's dialog, one of 2 GB, an empty one, one without an ending, and one with special
  characters in its name, a name that is there already, a taken port, stopping from both sides, and the
  other side being closed in the middle. The pages came after that, along with folders and texts, and were
  tried in tests and in pictures.

- File transfer on Android. Tried on a phone's emulator with Android 15, against a program on the computer
  that uses the same core: both ways, with files that came out the same, 200 files at once, an empty one,
  one without an ending, names that are taken or have special characters, no room left, no network, a
  refusal, stopping from both sides, the other side dying in the middle, turning the device, and leaving the
  app or turning off the screen while files move. The shrunk release build was tried then, too.

- The pages for each transfer on Android, with folders, texts, media, and what was copied. Tried on the same
  emulator against a program inside it that uses the same core: sending and receiving, a file that fails and is
  sent again, a refusal, an offer that is taken back, stopping, opening what came, the notification, and
  leaving and turning the device. They were also looked at in the sizes of a small phone and of a foldable, in
  both themes and both languages.

- LocalSend 1.19.1 for Windows, both ways, with the core on the same computer and with the app on the
  emulator. The files came out the same, and refusing and stopping are said rightly on both sides. That was
  before folders and texts could be exchanged, which was only tried between two copies of the core.

## Next

To be tried on a real phone, where the emulator says nothing:

- Finding each other over real Wi-Fi in both directions, and how fast a large file goes. The emulator is on
  a network of its own, which the computer's multicast doesn't reach.
- The permission of Android 17. The page's side of it was only tried with another permission in its place.
- LocalSend on a phone.

## Stuck

- Once, right after the foldable's emulator had started, the connection broke off near the end of a file of
  60 MB. It was handled rightly: three of four files arrived, both sides said so, and nothing of the fourth
  was left. It didn't come back in 14 more tries there, some under load, nor in 40 between two copies on the
  computer, so why is open.
