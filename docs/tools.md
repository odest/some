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

## Done

- The Tools tab on Android, with music recognition moved there from Search. Tried on the emulator: the
  card, the widget, the shortcut, and the tile, both after a force stop and over another app; not found,
  play, and search for a song put in by hand.

- The Tools page on the desktop, with music recognition moved there from Search. Tried in tests and in
  pictures of a narrow, a medium, and a wide window, in both themes and both languages.

- The core's file exchange, over a copy of LocalSend's core, and its bridge to Kotlin. Tried between the
  emulator and a computer both ways, with files of 30 and 25 MB that came out the same.

- File transfer on the desktop. Tried in the real window with a second device on the same computer: files
  picked in the system's dialog, one of 2 GB, an empty one, one without an ending, and one with special
  characters in its name, a name that is there already, a taken port, stopping from both sides, and the
  other side being closed in the middle. The two sides were laid out after that, and tried in tests and in
  pictures.

## Next

- File transfer on Android: the page, the permission, saving, and the notification.
- Trying it with LocalSend itself.
- The README and the other documents.

## Stuck

Nothing.
