# Tools

What the apps can do besides playing media is in the Tools tab, a card each. This file says how it is
built, what was decided on the way, and how far the work is.

## Structure

| | Android | Desktop |
|---|---|---|
| The page | `ui/tools/ToolsScreen.kt` | `src/screens/tools.rs` |
| A card | `ui/tools/ToolCard.kt` | `src/screens/tools.rs` |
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
- **Every tool is the same card**, whatever their number: its icon on a Material shape of its own, over its
  name and what it does. The page has no layout for one tool or for two that a third would break.
- **A tool opens over the page, not in the card.** Going back from it returns to the cards, however it was
  opened.
- **A tool the device can't run has no card**, as music recognition without a microphone. There is no
  "coming soon" either.

### On Android

- The cards are as wide as video cards and follow the same grid: one column on a phone, more on a wider
  window. Side by side on a phone, a description of three words would take three lines.
- The picture on a card is tall, so the second card is already within the thumb's reach.
- The app shortcut, the Search widget's button, and the Quick Settings tile open the Tools tab listening.
  Going back closes the panel, then goes to Home as from any tab, then leaves the app.
- "Search for it" closes the panel before it goes to the Search tab, which searches right away without
  opening its keyboard.

### On the desktop

- **A card is lower and wider than the phone's**: the shape beside the words instead of over them. There is
  width to spare and a pointer needs no large target, so more tools fit without scrolling.
- The columns follow from the page's width, at least 320 dp each. A single card stays as wide as one column
  rather than stretching across the page.
- In a wide window Tools is in the rail under Library, and Settings keeps its place at the foot.
- Without a microphone the card stays and its dialog says what is wrong, as before: a computer's microphone
  comes and goes with its plug.

### File transfer

How others do it was looked at first: LocalSend, Quick Share, AirDrop, and PairDrop.

- **The page has two sides, Send and Receive**, on the switch that Home has for Video and Music. Both on
  one page was tried first and was hard to understand: nothing said which part was for what. LocalSend's
  users know the two sides, too.
- **To send, the files come first and the device under them**, in one column on every window. That is the
  order it is done in, and LocalSend's. A device can be pressed without any files, too: then they are picked
  and go there.
- **The devices are looked for all the time, and anew with the button over them.** Without it every address of
  the network is only asked while no device is there, so a second one that doesn't hear the call to all of
  them would stay out of the list. LocalSend empties its list for that; here the devices stay in their
  places. On the desktop F5 does it, too.
- **How it goes is said in the row of the device that was pressed**, with the files, the size, the time
  that is left, and Stop. So files can go to several devices without a mode for that, which LocalSend has.
  AirDrop only draws a ring, and people ask how long it still takes.
- **The files stay picked after they were sent**, for the next device. A row that has ended can be pressed
  again.
- **The question about files from others is asked on every page**, over whatever is open, as they come when
  the other person sends them. It names the device, the files, and their size, and where they will go.
  Pressing beside it does nothing: a press that was meant for what was there a moment ago mustn't decide.
- **Accepting on another page doesn't leave it.** A message says that files are coming, and one how it
  ended, each with a button that leads there. On the page itself the Receive side opens.
- **Receive says what name the others see**, that one is asked first, and where the files that came are:
  "Show in Library" for music and videos, "Show in Downloads" for the others.
- **A device is on the network from the first time the tool is opened**, and after that whenever the app is
  open. Before that Windows' firewall would ask, and Android for a permission, people who never want this.
- **Nothing is refused silently.** Folders and texts, which LocalSend can send, are declined, and the
  Receive side says so. A device that wants a PIN says that this isn't supported.
- **What the network breaks off isn't sent again by itself.** The file that didn't arrive leaves nothing
  behind, both sides count it as missing, and pressing the device sends the files again.

#### On Android

- **The panel for picking files is low**, a shape and a button, so that the devices are in sight under it on
  the smallest phone.
- **The device is on the network while the app is on the screen**, and for up to three minutes behind the
  system's file picker, which would otherwise cut off the search at every pick. A transfer that has begun
  goes on without the app.
- **A foreground service of the type `connectedDevice` carries it on.** `dataSync` may only run six hours a
  day from Android 15 on. Its notification shows the progress and stops the transfer. It also keeps the
  processor and Wi-Fi awake, or both would sleep soon after the screen.
- **Android 17 closes the local network** until the user allows it (`ACCESS_LOCAL_NETWORK`). That is asked
  for when the tool is first opened, and the page says so and offers it again after a refusal. Older ones
  don't ask.
- **Permission for notifications is asked for with the first transfer.** Without it transfers work the same.
- **Music goes to Music, videos to Movies, and everything else to Download**, through MediaStore, which shows
  a file to others only once it is whole and gives a taken name a number.
- **"Show in Library" opens the side where the files are**: Music if any of them is music, else Video.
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
  other side being closed in the middle. The two sides were laid out after that, and tried in tests and in
  pictures.

- File transfer on Android. Tried on a phone's emulator with Android 15, against a program on the computer
  that uses the same core: both ways, with files that came out the same, 200 files at once, an empty one,
  one without an ending, names that are taken or have special characters, no room left, no network, a
  refusal, stopping from both sides, the other side dying in the middle, turning the device, and leaving the
  app or turning off the screen while files move. The page and receiving were also tried on a small phone and
  a foldable, and the shrunk release build along with a search and a video of YouTube.

- LocalSend 1.19.1 for Windows, both ways, with the core on the same computer and with the app on the
  emulator. The files came out the same, and refusing, stopping, and a folder it offers are said rightly on
  both sides. A text was only tried in the core's tests.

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
