# AGENTS.md

## Project

Some (Simple, Opinionated Media Experience) is an Android media app that combines a YouTube client, a YouTube Music client, a local music player, and a local video player.

Scope is deliberately narrow. Implement only what the current features need, and do not add features, settings, or options beyond them without asking first.

## Stack

- Kotlin, Jetpack Compose, Material 3 Expressive
- Single module: `:app`
- Package and application ID: `dev.odest.some`
- `minSdk` 26
- Dependency versions live in `gradle/libs.versions.toml`. Add new libraries there and reference them through `libs.*` in `app/build.gradle.kts`.

## Source layout

```
app/src/main/java/dev/odest/some/   Kotlin sources
app/src/main/java/dev/odest/some/ui/theme/   Compose theme
app/src/main/res/                      Resources
app/src/main/AndroidManifest.xml       Components and permissions
app/src/test/                          Unit tests (JVM)
app/src/androidTest/                   Instrumented tests (device)
```

## Commands

```sh
./gradlew assembleDebug    # build
./gradlew installDebug     # install on a connected device
./gradlew test             # unit tests
./gradlew lint             # lint
```

Use `gradlew.bat` on Windows.

## Conventions

- UI is written in Compose. Do not add XML layouts.
- Keep user-facing strings in `res/values/strings.xml` (English, the default) and translate each one into Turkish in `res/values-tr/strings.xml`. Mark strings that never change, such as the app name or "720p", `translatable="false"`. A new language goes into `localeFilters` in `app/build.gradle.kts`.
- Request only the permissions a feature needs, and declare them in the manifest alongside the feature that uses them.
- Commit messages follow Conventional Commits.

## Device verification

- Verify text input by tapping it with the emulator hardware keyboard disabled and checking that the on-screen keyboard appears and typing filters/submits correctly. A focused field or injected adb text is not proof that the keyboard works.
- Verify the voice assistant on a real phone, through its own speaker and microphone. The emulator uses the computer's audio, so it proves neither echo cancellation nor how the assistant hears itself.

## Screenshot tool

- Project asset generators live under `tools/`, alongside `tools/logo/generate_logo.py`.
- From the project root, run `./tools/screenshots/capture.ps1 music-player` in PowerShell to capture the current screen and save `assets/music-player.webp`. Use `-Serial emulator-5554` when more than one ADB device is connected.
- Requires `adb`, ImageMagick (`magick`), and `cwebp` on PATH. The tool captures the main display, reads its current dimensions and status/navigation bar sizes (including the camera cutout) from Android, crops the top/bottom in portrait and only actual left/right cutout or system-bar bounds in landscape. Android already rotates these bounds: never map a bottom gesture bar onto a side or assume equal output lengths across orientations, then converts with `cwebp -q 80`. Do not hard-code device sizes or bar heights. Wait for rotation/folding to finish before capturing.
- Use lowercase, hyphenated names without an extension, matching the existing assets. A successful capture replaces the WebP with that name; intermediate PNGs are temporary and removed afterward. Navigate to the intended screen and wait for artwork/loading to finish before capturing.

## UI design

Every screen uses the same spacing, shapes, and colours. The shared values live in `ui/components/Dimens.kt`; the shared parts of covers (badges, the playlist stack) in `ui/components/CoverParts.kt`. Before laying out a screen, read how an existing one does it, and reuse its parts instead of Material defaults that look different.

### Required workflow

These are implementation requirements, not optional styling suggestions.

1. Read this part and the closest existing screen before editing a layout. Use `ui/home/MusicShelves.kt`, `ui/home/CollectionScreen.kt`, `ui/components/ListParts.kt`, and `ui/home/ChannelScreen.kt` as the relevant references.
2. Reuse existing components and shared spacing constants. Use Material 3 Expressive components and motion; do not substitute a different layout just because it is a Material default.
3. Calculate the final visible spacing, including parent padding, child padding, lazy-list arrangement, and built-in component padding. Two individually correct values can still produce an incorrect total.
4. Verify both horizontal and vertical spacing. Check the expanded and collapsed header, every content tab, the last item, and loading/error/empty states.
5. Compare emulator screenshots with an existing tab. A successful build alone does not verify layout. Test a short list as well as a long one, and check that content starts at the top.

### Spacing and structure

- Take spacing, corner, and height values from `ui/components/Dimens.kt`. Name a value only one screen needs as a constant at the top of its file, not as a bare number. Never define a shared value again in a file, and never give a local constant the name of a shared one with another value.
- Spacing is on a 4 dp grid. The exceptions are the 2 dp gap between segmented rows and the established 10 dp vertical padding inside cover-led list rows.
- Content sits 16 dp from the screen's sides.
- Tabs have no page title; the navigation bar already names them.
- A floating control at the top, such as the section switcher or the search bar, sits 16 dp from the status bar and the sides. Content starts 16 dp below it (`SectionSwitcherAreaHeight`). Without such a control, content starts 16 dp below the status bar.
- Lists scroll under the floating controls and the mini player. Put the padding inside the list (`contentPadding`) and end it 16 dp above the mini player.
- Any content that can outgrow the screen scrolls: pages, empty and error states, and the choices in a panel. A small phone or a phone held sideways has far less height than it seems, and content that doesn't scroll there is cut off. In a panel, the header (cover, title) may stay in place, with the choices scrolling below it (`verticalScroll` on their `Column`, as in `ui/music/TrackMenu.kt`). Check new screens and panels on a small phone.
- Groups and shelves are 24 dp apart. Items side by side in a row are 8 dp apart.
- A group's title uses `titleLarge`, sits in a 48 dp tall header and lines up with the 16 dp edge.
- Primary collection actions are 64 dp tall. Group headers and author-row touch targets are at least 48 dp tall.
- Touch targets are at least 48 dp, with at least 8 dp between them. The one exception is icon buttons side by side in a header (below), whose touch targets meet with no gap.
- Icon buttons in a header or top bar are `IconButton` without a container, not tonal: back, show all, a shelf's play, a list's controls, a detail page's toolbar actions, and the players' top bars (collapse, back, options). Over a picture or video, give them `onImageIconButtonColors()` from `CoverParts.kt`. This is only for headers: icon buttons elsewhere, such as shuffle, save, and mix beside a primary action, the players' transport controls, a row's trailing action, or the button beside the search bar, stay `FilledTonalIconButton` with the 8 dp gap.
- A panel, such as a menu or a list of choices, is a Material `ModalBottomSheet`, as in `ui/components/VideoMenu.kt` and `ui/music/TrackMenu.kt`. Give it `rememberPanelSheetState()` from `ui/components/PanelSheetState.kt`, so it opens to its content's full height instead of stopping halfway on a short screen, and make its choices scroll for when even that isn't enough. Build it from `ui/components/MenuParts.kt`: `SheetTitle` for a titled panel, `MenuHeader` for a menu about one thing (its art, title, and subtitle), and `Modifier.sheetChoices()` for the choices; a field and its button take `SheetFieldToButtonGap` and `SheetButtonHeight` from `Dimens.kt`. Once a choice is made, hide the sheet state, then dismiss, so the panel closes with its animation.
- `AdaptiveSheet` from `ui/components/AdaptiveSheet.kt` is only for the player's panels (quality, speed, and the like in `player/VideoPlayer.kt`), where the video stays sideways. Don't use it anywhere else. While the screen is upright it is a bottom sheet; while it is sideways it slides in full height from the end side. Place it in a `Box` that fills the screen, give it the title, and call the `close` its content receives once a choice is made.
- After changing a layout, compare a screenshot of it with another tab.

### Rows and Shorts

- Rows that belong together form a segmented group: each row is a `Surface` in `surfaceContainer` with `segmentedShape(index, count)` from `ui/components/ListParts.kt`, 2 dp apart. On the page background, don't use Material's `SegmentedListItem`; its container blends into the background. It is fine inside bottom sheets.
- A row that starts with an icon has 16 dp horizontal and 12 dp vertical padding. A row that starts with a 52 dp cover, including a channel's video rows, has 12 dp horizontal and 10 dp vertical padding. The icon or cover is 16 dp from the text. Icons use `onSurfaceVariant`. Do not apply these row insets to full video cards, which retain `VideoCard`'s own padding.
- Row text: the title is `titleMedium`, at most two lines with an ellipsis; the line under it is `bodyMedium` in `onSurfaceVariant`, 4 dp below.
- Home and channel Shorts use the shared `ShortTextPadding` (12 dp on the sides and bottom) and `ShortDetailsGap` (4 dp). The gradient area starts with 24 dp top padding. Keep text at the bottom of the image, inside the same rounded clip. Channel Shorts show only the title. Do not fetch individual video details to fill in missing Shorts view counts; Home may show counts already supplied by its RSS feed.

### Covers, badges, and shelf actions

What a cover shows and where it shows it is the same on every screen, for cards, rows, shelves, and grids alike.

- **On the cover, top end:** how much is inside, for a video playlist: the playlist icon and "N videos". Nothing else goes there.
- **On the cover, bottom end:** time, for a video: its length, or the live badge for a live stream. `CoverBadges` places both. Show the length wherever it is known, on cards, rows, and shelves; leave the badge out only when the service doesn't give it.
- Every badge is the same: `labelMedium`, `shapes.small`, 8 dp across and 4 dp down inside, 8 dp from the cover's edges, whatever the cover's size. Count and length badges are `OnImage` text on `ImageBadgeColor`; the live badge is `error`/`onError`. Download progress takes the middle of the cover.
- **Below the cover:** the title, then one supporting line: `Kind · Owner`, such as "Playlist · Channel" or "Album · Artist". Leave the kind out where the section, chip, or page already names it. For a list made in the app, the owner is the user, so the line says how many songs it has instead; a video list made in the app has its count on the cover and no supporting line. Lines YouTube Music words itself, such as its search results' subtitles, show as given, except for the kind: in music search it leads the line ("Song · Artist") only in the best match, where results of every kind mix, and is left out in the All search's sections and under the chips. An album's kind ("Album", "Single", "EP") is not a repeat of the section's name, so it leads the line everywhere.
- **A detail page** (playlist, album, artist songs) puts its count in the metadata below the title, not on the cover and not beside a section header. It has no section header that repeats the page's title.
- **Video playlists** are stacked (`PlaylistStack`) wherever they show, among videos or not, including the liked videos and the playlists made in the app, so they never pass for one video. A square cover, such as a podcast's, shows whole in the middle of the 16:9 frame, still stacked; only a channel's grid where every cover is square and the playlist page give it a square frame (see "Channel and playlist structure").
- The stack reserves its own 8 dp above the cover, in 4 dp steps. This is part of the cover, not an extra gap between rows. In a carousel, its mask draws the stack too (`addPlaylistStack`), so the covers behind stay narrower than the one in front as the item narrows.
- **Music collections** (albums, playlists, podcasts on YouTube Music, the liked songs) are flat square covers: no stack and no badge, as on YouTube Music.
- **Live streams** show the live badge on the cover and a `LiveDot` before the viewers in the supporting line, on cards and rows alike.
- **Shapes:** a song's cover uses `coverShape`, a channel's or an artist's picture uses `avatarShape` everywhere, including the best match in Search. Video thumbnails and collection covers are rounded rectangles, except in the rows of a segmented group of music results, where every 52 dp cover uses `coverShape` like the songs beside it.
- **Corners** come from `Dimens.kt`, and an inner corner is the outer one less the padding between them:
  - `ContainerCorner` (28 dp, `extraLarge`): cards and the ends of a segmented group, whose rows meet at `SegmentInnerCorner` (4 dp).
  - `CardCoverCorner` (20 dp): a thumbnail inside a card's 8 dp padding.
  - `CoverCorner` (16 dp, `large`): a cover on its own, in a shelf, a grid, a row, or a Short. It rounds to `PressedCoverCorner` (32 dp) while pressed.
  - `HeroCoverCorner` (32 dp): the large cover at the top of a detail page.
- **Text:** items under a cover in a shelf or grid use `titleSmall` and `bodySmall`; rows and cards use `titleMedium` and `bodyMedium`.
- **A shelf's or group's action** sits at the end of its header (`ShelfHeader`), as one `IconButton` whose icon says what it does: `ShowAllButton` (an arrow, "Show all") opens everything in the group; a play icon plays it. Don't put "All" or "See all" as text, and don't add a card at the end of a row to open the rest.
- **A list's controls**, which change how the list below shows (its order, rows or a grid), sit at the end of its header (`ListControls` in `ui/library/ListControls.kt`). Order comes first, the layout switch last.
- **Sub-pages** opened inside a tab, such as all the saved collections, start with a 48 dp header: an `IconButton` back button, its 40 dp button 16 dp from the edge, and the page's title beside it in `titleLarge`. Detail pages use `CollectionToolbar`, whose back button is the same.
- **Empty and failed states:** a whole page with nothing to show uses `EmptyState`; one empty shelf on a page with others uses `EmptyShelf`, with an icon for the kind of thing that will show there. A list whose next page failed shows the error message with the retry button 8 dp below it (`LoadMoreFooter`).

### Colour

Colours come from `MaterialTheme.colorScheme` roles, which follow the device's dynamic colours. Most of a screen is surface; colour is kept for what needs attention, in the spirit of 60-30-10: about 60% surfaces, 30% containers, 10% accents.

- **Page background:** `surface`, with `onSurface` on it. Don't use `background`/`onBackground`.
- **Rows, cards, and segmented groups:** `surfaceContainer`. Don't mix container levels for the same kind of thing.
- **Behind a picture while it loads, or when there is none:** `surfaceContainerHighest`. When something is drawn in the picture's place, such as a note, an icon, or a channel's initial, it is `onSecondaryContainer` on `secondaryContainer`.
- **Selected or playing now:** `secondaryContainer`, with `onSecondaryContainer` for its text and icons.
- **Secondary text and row icons:** `onSurfaceVariant`. Don't lower an "on" colour's alpha for emphasis; that is only for disabled states. The one exception is text on a container with no variant role, such as the mini players on the vibrant floating toolbar, where the line under the title is the content colour at 0.8 alpha.
- **Accents (`primary`):** only for the main action (a filled button), progress, and the active state of a control. Not for plain text or decoration. A tonal button or icon button uses the secondary container colours Material gives it.
- **Illustrations:** the empty-state shape (`EmptyState`) and a cover drawn for a list of the app's own (`IconCover`) use `primaryContainer`/`onPrimaryContainer`, as the single accent on an otherwise empty area.
- **Decorative lines** (dashed edges, the playlist stack's middle layer) use `outlineVariant`.
- **`error`** is for errors, destructive actions, and live streams only.
- **Over images and video:** text and icons are `OnImage` (white, fixed). Badges sit on `ImageBadgeColor`; a dimmed picture uses `ImageScrim`, and text at a picture's bottom sits on `rememberImageTextGradient()`, all drawn from `colorScheme.scrim` in `CoverParts.kt`. These are the only fixed colours outside the players and the widgets; don't write `Color.Black` or `Color.White` elsewhere, and don't write hex colours.
- Pair each colour with its own content colour (`onX` on `X`), so contrast holds in every dynamic scheme.

### Adaptive layout

The app adapts to the window's width, not to the kind of device. A foldable, split screen, or desktop window changes the width at runtime.

- Feeds of video cards are a `LazyVerticalGrid` with `GridCells.Adaptive(VideoCardMinWidth)` from `ui/components/VideoCard.kt`, so a phone shows one column and wider windows more. Do not hard-code column counts or write your own width breakpoints for this.
- Cards in such a grid are `VideoCardGap` apart, both between rows and between columns. The grid's `contentPadding` holds the 16 dp side edges; cards add no side padding of their own.
- Shelves, headers, and footers in a grid span every column with `GridItemSpan(maxLineSpan)`. Shelves that scroll sideways reach the screen edges with `fullBleed` and keep the 16 dp inside themselves, as in `ui/home/HomeScreen.kt`.
- Pages of rows, such as segmented groups, stay one column. The scrolling container fills the window so it scrolls everywhere, but the rows, and a search bar above them, are at most `ListMaxWidth` (640 dp, from `ui/components/ListParts.kt`) wide and centred, as in `ui/home/SubscriptionsScreen.kt` and `ui/settings/SettingsScreen.kt`. Don't stretch rows from edge to edge on a wide window. 640 dp is also the widest a Material bottom sheet gets, so sheets line up with the rows they open from.
- Feeds of cards fill the width with more columns instead; don't give them a maximum width.
- Detail pages about one thing, such as a channel, a playlist, an album, or an artist, keep everything — header, primary action, tabs, and content — in one `ListMaxWidth` column centred on a wide window, as in `ui/home/ChannelScreen.kt`, `ui/home/VideoPlaylistScreen.kt`, `ui/home/CollectionScreen.kt`, and `ui/home/ArtistScreen.kt`. A grid inside such a page, like the channel's Shorts, stays in that column: `BoxWithConstraints` gives its side padding as `max(16 dp, (maxWidth - ListMaxWidth) / 2)`, so the grid still scrolls across the whole window.
- Don't build a grid by chunking items into `Row`s; use `LazyVerticalGrid` with `GridCells.Adaptive`.
- A single page whose choices open in sheets or dialogs, such as Settings, is not a list-detail layout. Use list-detail (Navigation 3 `ListDetailSceneStrategy`) only when rows open pages of their own.
- When a layout must change by window size rather than by available width, use the window size class from `currentWindowAdaptiveInfoV2()` (`libs.androidx.material3.adaptive`) and `isWidthAtLeastBreakpoint(WindowSizeClass.WIDTH_DP_MEDIUM_LOWER_BOUND)` and the like: compact below 600 dp, medium 600–840 dp, expanded 840 dp and above. For example, a row's icon button gains its label from medium up.
- The tabs' navigation is a `NavigationSuiteScaffold` (`libs.androidx.material3.navigation.suite`) with the type from `NavigationSuiteScaffoldDefaults.navigationSuiteType(currentWindowAdaptiveInfoV2())`: a short navigation bar on a narrow window, a navigation rail on a wide one. It takes its own side's insets, so the content pads only for what is left of `WindowInsets.systemBars`.
- The mini player bar is at most `ListMaxWidth` wide and centred, in line with pages of rows.
- A Short keeps its 9:16 frame: on a window wider than that, its thumbnail, details, and progress stay in a centred column `maxHeight * 9 / 16` wide, with the video, instead of spreading to the edges.
- Shelves of song columns that scroll sideways, as in `ui/home/MusicShelves.kt`, cap each column at `ListMaxWidth`, so a wide window shows more columns instead of stretched rows.
- The music player puts the cover beside the controls only when the window's height is compact (below `WindowSizeClass.HEIGHT_DP_MEDIUM_LOWER_BOUND`, 480 dp), as on a phone held sideways; then each takes half the width. Otherwise the cover sits above the controls and shrinks to the room left. Don't decide this by comparing width with height: an unfolded foldable is nearly square.
- A shape drawn to line up with a sized child, such as the cover mask on music cards, converts dp with `roundToPx()`, as `Modifier.height` does. Converting with `toPx()` leaves a hairline on densities that don't divide evenly.
- Verify adaptive layouts on a foldable emulator both unfolded and folded (`adb emu fold` / `adb emu unfold`), and check that the scroll position survives the change.

### Channel and playlist structure

- Use official Compose `HorizontalPager`, `PrimaryTabRow` (or `PrimaryScrollableTabRow` when localized labels do not fit), and `Tab` for channel content tabs.
- The shared channel header is outside the horizontal pager. A horizontal swipe changes only the content page.
- Vertical scrolling collapses the shared header; content tabs remain above the content. Scrolling back to the top restores the header. Use `TwoRowsTopAppBar` with its official nested-scroll behavior, not manual drag handling.
- Tabs of playlists (playlists, podcasts, courses, releases) are a grid like the Shorts tab's: `GridCells.Adaptive` with two columns on a phone, in the page's centred column, 8 dp apart. Each item is a stacked cover with its count badge and the title below in `titleSmall`, without a card, as on the Library's shelves. The frames are square when every cover on the page is square, horizontal otherwise. Tabs of videos stay segmented rows.
- Set pager page alignment to the top and let each lazy list fill its page. A single item must not appear centered vertically.
- Account for the app bar's built-in padding before adding local padding. Keep the visible cover edge at 16 dp and the visible gap below the top control consistent with the rest of the app.
- Playlist detail metadata is one row: channel avatar and localized “by channel name” on the left, video count right-aligned on the same row. The title is above it. Keep the author group at least 48 dp tall.
- The playlist detail page has no ordering chips or reversal behavior. Do not leave spacing reserved for removed controls.
- Music album/playlist, music artist, and video playlist detail pages share the artwork-backdrop layout: blur extends behind the status bar, content scrolls under floating controls, and the toolbar has no panel background. No page pins its title: the large heading scrolls away with the content, leaving only the floating back/action buttons over the artwork. Use `CollectionToolbar` and `CollectionContentTop` for all of them. Keep the collapsing app bar only on channel pages. A video playlist page's cover follows the cover's own shape: square when YouTube's largest thumbnail is square, as a podcast's or an album's own cover is, horizontal otherwise (`isSquare` in `ui/home/ChannelScreen.kt`); a channel's playlist grid follows its covers as above. Don't decide it by tab or playlist type; Music covers remain square; an artist's picture uses `avatarShape`.
- Music detail pages (albums, playlists, artists) open on a stack of `MusicRoute`s in `ui/SomeApp.kt`: opening one pushes it, back pops it, and the pages under the top one stay composed but hidden so they keep their scroll position. Open an artist from anywhere through `LocalOpenArtist`.

### Spacing reference

| Relationship | Required spacing |
| --- | --- |
| Screen edge to content | 16 dp on both sides |
| Status bar to floating control | 16 dp |
| Floating control or content tabs to list content | 16 dp |
| Groups, shelves, cover to detail heading, information group to primary action | 24 dp |
| Primary action to list on a collection/playlist detail page | 24 dp total |
| Sibling cards or grid cells, horizontally and vertically | 8 dp |
| Rows within one segmented group | 2 dp |
| Cover or leading icon to row text | 16 dp |
| Row title to supporting text in video/playlist rows | 4 dp |
| Detail heading to its metadata group | 8 dp |
| Channel avatar to author label in playlist metadata | 8 dp |
| Author group to trailing video count | At least 16 dp; count aligns to the right content edge |
| Error message to retry action | 8 dp |
| Final content item to mini player | 16 dp, in addition to the supplied mini-player height |

- Do not add row padding on top of `Arrangement.spacedBy` to create the same gap. An 8 dp item margin plus a 2 dp list gap is 10 dp, not an 8 dp grid.
- Do not leave an empty padded footer in a list. Compose a loading/error/empty footer only when it has visible content. A pagination trigger must not add a visible spacer.
- The list's final 16 dp clearance must not include an extra empty footer or trailing item margin.
- Do not retain a padded tab container on a page with no tabs. This must not turn a 24 dp action-to-list gap into 48 dp.
- Use start/end padding so alignment follows layout direction. Match both text and cover insets between equivalent rows; do not add an extra end inset to only one row type.

## Features

### Voice assistant

The assistant is a voice conversation with Gemini over the Live API (`gemini-4-live`), opened from the FAB in the mini player bar. The model calls tools to do things in the app.

- It is off by default. Settings turns it on only after the user's own Gemini API key passes a check (`assistant/GeminiKey.kt`); turning it off deletes the key. While it is off, nothing of it shows: no FAB, no microphone request, no requests to Gemini. `AppSettings.assistantKey` being non-null is what "on" means.
- The microphone permission is asked for when the assistant first opens, not in Settings.
- One conversation per opening: nothing is saved, and there is no history or typed chat.
- Music and video pause while it is open and play on once it closes, unless it played something else or was asked to stop.

#### Tools

Tools wrap features the app already has, such as playing, queuing, downloading, and the player's controls. Don't add a tool for something the app can't do on its own, like web search. When a new feature is worth doing by voice, give it a tool in the same change or a following one.

A tool runs through these files:

1. `assistant/LiveConnection.kt`: the declaration in `setup` (name, description, parameters, `"behavior": "BLOCKING"` so the model speaks only once it has the result), parsing the call into a `LiveEvent`, and an `answerX` function for its response.
2. `ui/assistant/AssistantViewModel.kt`: handling the event, mostly through `startSearch` or `lookUp`, and a line in `INSTRUCTION` saying when to call the tool and what to say after it. Update the instruction's list of what the assistant can't do yet.
3. `ui/assistant/AssistantSheet.kt` and `ui/SomeApp.kt`: anything that needs the UI or the players, handed over through a flow and, when the model must hear the outcome, a `CompletableDeferred`.

Rules for tools:

- Reuse the app's own code for the feature, such as `MusicViewModel`, `VideoViewModel`, `Downloads`, `rememberDownloadRequest`, and `SongSearch`, so the assistant behaves as a tap in the app would.
- Check what would fail before acting, and answer with an error the model can say: a live stream can't be downloaded, a song without a video can't be saved as one, a queue can't be added to with nothing playing.
- Nothing may start playing over the conversation. Playing tools end it: what was found plays once the model has said what it is. Other tools keep the conversation going.
- Tool descriptions, results, errors, and `INSTRUCTION` are written in English for the model and are not user-facing strings. The model answers in the user's language.
- Only search the phone when the user said so, or when the tool's own rule says so (songs look on the phone first, then YouTube Music; videos only on the phone when asked).
- Read the player's state from what changes at once, such as `currentMediaItem` on the `MediaController`, not from what follows the music service's answer, such as `mediaMetadata`.

### Widgets

Home screen widgets live in `widget/` and are written with Glance (`libs.androidx.glance.*`), not XML layouts. There are two: Now playing and Search.

#### Content

- Now playing follows music only: `NowPlayingPublisher` reads the `PlaybackService` player into `NowPlayingStore`. Video pauses when the app stops, so a video widget would need background video playback, which the app doesn't have. Don't add it without asking.
- Buttons reuse what the app already does: playback goes through a `MediaController` (`PlaybackActions.kt`), and screens open through `AppEntry` (player, search, song recognition). The recognize button shows only on devices with a microphone.
- Every state has content: with nothing playing, a note tile stands in for the artwork and the text says what a tap does. No empty areas at any size.

#### Design

- Material 3 Expressive, drawn from `GlanceTheme` (`SomeWidgetTheme`), so it follows the device's dynamic colours. Colours fixed regardless of theme (`fixedColor`) are only for content drawn over artwork, with `widget_scrim` behind it.
- Shared parts and sizes are in `WidgetParts.kt`: `widgetContainer`, `WidgetIconButton`, `NoteTile`, the text styles, and `WidgetPillMaxHeight` (80 dp). Reuse them.
- One row is a pill: the container's corner is half its height, and the circles inside it have equal padding on every side, so they share the pill's rounded ends. The pill is at most `WidgetPillMaxHeight` tall and centred in the space the launcher gives it, so Search and the Now playing bar are the same height. Inside the bar the play button stays a pill; the pill-to-rounded-square morph while playing is only on the card.
- From `CardMinHeight` up, Now playing is a card: artwork fills it full-bleed under a scrim, with title, artist, and controls on top.
- Drop parts by the room `LocalSize` gives (`SizeMode.Exact`) instead of squeezing them: text, then the previous and next buttons, then the cover. Buttons never shrink below their circle.
- Glance has no `MaterialShapes` and corners work only from API 31. Don't work around missing shapes with bitmap masks or similar; use what Glance supports.

#### Size

- Sizes are in `res/values/dimens.xml`, read by `res/xml/*_widget_info.xml`. Use `targetCellWidth`/`targetCellHeight` for the drop size, and keep `minHeight`/`minResizeHeight` at 40 dp for one row. Launcher3 counts every grid it may use, including its short landscape rows and widget padding, so a taller minimum takes two rows on a small phone.
- Search resizes only sideways. Some launchers still offer vertical handles; the pill stays capped and centred.

#### Previews

- From Android 15, the picker shows previews drawn from the widgets themselves (`providePreview`, published by `WidgetPreviews.kt`). Raise `PreviewsVersion` whenever a preview changes, or devices keep the old one.
- Below Android 15 the picker shows the static `previewImage`: `res/drawable-xxhdpi/widget_*_preview.webp`. These are screenshots of the generated previews in the Pixel emulator's widget picker, in its green theme to match the app. They must stay in `drawable-xxhdpi`; in `drawable-nodpi` a low-density phone draws them too large and the picker cuts them off. Crop to the widget, make the corners outside its rounded shape transparent, convert with `cwebp -q 80`, and recapture them whenever the design changes.
- Don't add `previewLayout`: it needs XML layouts.

#### Verification

- Check each widget on the Pixel emulator at every size from 1 row up, both empty and while playing, and on a small phone if one is connected. Open the resize handles with a long press and release, not a held swipe.
- A launcher reads widget sizes when it places a widget: a widget placed before a size change keeps its old span until it is removed and added again.

### App shortcuts

Long-pressing the app's icon offers Search, Identify music, and Library (`AppShortcuts.kt`).

- They are dynamic shortcuts, set with `ShortcutManagerCompat` each time the app starts, not declared in the manifest. That way Identify music is left out on a device without a microphone, and the labels follow the app's language.
- A shortcut opens the app through an `AppEntry`, as the widgets do, so it lands where a tap in the app would and only the app can start it. A new shortcut gets its own `AppEntry`, handled in `ui/SomeApp.kt`.
- Each icon is an adaptive icon in `mipmap-anydpi` on the launcher icon's background, with a 24 dp Material symbol scaled into the safe zone, as the share entries' icons are.
- Keep the list short, at most four, and only for places the app already has. Labels reuse the app's own strings.
- Check each shortcut on the emulator both while the app is running and after `am force-stop`.

### Quick Settings tile

The Identify music tile (`recognition/RecognitionTileService.kt`) opens the app listening for a song.

- It is an action, not a toggle: it always shows as inactive, and a tap closes the panel and opens `AppEntry.RECOGNIZE`, as the shortcut does. The listening, its permission, and the result stay in the app; there is no background listening or foreground service.
- On a locked phone it asks to unlock first, since the app doesn't show over the lock screen.
- It is an active tile (`ACTIVE_TILE` in the manifest): the system keeps its last state and binds the service only for a tap. Without it, a slow phone shows the tile as unavailable for the seconds the app's process takes to start each time the panel opens.
- It is turned off at launch on a device without a microphone (`updateAvailability`).
- Don't add a tile for the assistant: while the assistant is off, nothing of it may show, and a tile the user placed can't disappear on its own.
- Check it on the emulator: add it with `adb shell cmd statusbar add-tile dev.odest.some/.recognition.RecognitionTileService`, open the panel with `adb shell cmd statusbar expand-settings`, and tap it both after `am force-stop` and over another app.
