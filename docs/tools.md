# Tools

What the apps can do besides playing media is in the Tools tab, a card each. This file says how it is
built, what was decided on the way, and how far the work is.

## Structure

| | Android | Desktop |
|---|---|---|
| The page | `ui/tools/ToolsScreen.kt` | `src/screens/tools.rs` |
| A card | `ui/tools/ToolCard.kt` | `src/screens/tools.rs` |
| Music recognition | `ui/tools/RecognitionSheet.kt`, `recognition/` | `src/screens/dialogs.rs`, `src/recognition.rs` |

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

## Done

- The Tools tab on Android, with music recognition moved there from Search. Tried on the emulator: the
  card, the widget, the shortcut, and the tile, both after a force stop and over another app; not found,
  play, and search for a song put in by hand.

- The Tools page on the desktop, with music recognition moved there from Search. Tried in tests and in
  pictures of a narrow, a medium, and a wide window, in both themes and both languages.

## Next

Nothing.

## Stuck

Nothing.
