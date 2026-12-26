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

### Tools

What the app can do besides playing is a card in the Tools tab. How it is built and why is in [Tools](tools.md).

### Quality of downloaded videos

Both apps work the same way: `ui/components/DownloadQuality.kt` on Android, `desktop/src/downloads.rs` on the desktop.

- Settings says whether a video is downloaded right away, in the quality set there, or whether the app asks each time. The quality is hidden in Settings while it asks, and is the one the panel starts with.
- A single video offers the qualities it has, with the size of each. For several at once nothing is looked up: every quality is offered, and each video is saved in its best one up to there.
- On Android, download videos through `LocalVideoDownloader`, which asks if it should. The players show the choices in their own panel (`DownloadQualityPanel`), and a share shows the sheet over the app it came from.
- The voice assistant never asks: it takes the quality set in Settings.
- Music has nothing to pick, and there is no choice of format: videos are MP4, music is M4A.
- Every list of qualities, the players' and the default one for playing too, goes from 2160p to 144p.

### New versions

Both apps work the same way: `settings/AppUpdates.kt` on Android, `desktop/src/updates.rs` on the desktop.

- The app only tells of a new version and leads to its page on GitHub. It doesn't download or install one, and shows no release notes.
- It looks once a day while it is open, unless "Announce new versions" is off in Settings. Then it looks only when Check is pressed.
- One message tells of a version, once, and never over an open player. In Settings there is none, since the card is there.
- Until the card on top of Settings is closed, a dot on the Settings tab leads to it. The version's row under About names the new version even after that.
- A look that fails says so only where the user pressed Check. Otherwise it is only logged.
- What was found is forgotten once the app itself is another version.
- To see it all, build the app with an older version name, and don't commit that.

### Syncing devices

"Sync your devices" in Settings keeps likes, playlists, saved albums, Watch later, subscriptions, and where videos were left the same on the user's own devices. How the devices talk and why is in [The shared core](core.md#decisions); the state both apps show is `core/src/sync.rs`.

- It only works while Some is open on both devices and they are on the same network. There is no account and no server.
- It is off until a device is paired: turning it on without one opens "Add device", and closing that leaves it off. When the last device is unpaired it turns itself off, on both sides.
- Both devices show a code of six digits, and the user says on both that it is the same. Either side can decline.
- Devices sync when they meet and a few seconds after every change. "Sync now" doesn't wait for that, and isn't there for a device that isn't connected.
- The list of devices to add has only those that run Some, never LocalSend's.
- Unpairing deletes nothing. Settings, past searches, downloads, and files on the device are never synced.
- On the phone the steps of pairing are bottom sheets, on the desktop dialogs. Only unpairing is a dialog on both.
- If the devices' versions of Some don't understand each other, each says which one is to be updated (`VERSION` in `core/src/sync.rs`). Raise it only when what the devices say to each other changes in a way the older one can't take.

### App shortcuts

Long-pressing the app's icon offers Search, Identify music, and Library (`AppShortcuts.kt`).

- They are dynamic shortcuts, set with `ShortcutManagerCompat` each time the app starts, not declared in the manifest. That way Identify music is left out on a device without a microphone, and the labels follow the app's language.
- A shortcut opens the app through an `AppEntry`, as the widgets do, so it lands where a tap in the app would and only the app can start it. A new shortcut gets its own `AppEntry`, handled in `ui/SomeApp.kt`.
- Each icon is an adaptive icon in `mipmap-anydpi` on the launcher icon's background, with a 24 dp Material symbol scaled into the safe zone, as the share entries' icons are.
- Keep the list short, at most four, and only for places the app already has. Labels reuse the app's own strings.
- Check each shortcut on the emulator both while the app is running and after `am force-stop`.

### Quick Settings tile

The Identify music tile (`recognition/RecognitionTileService.kt`) opens the Tools tab listening for a song.

- It is an action, not a toggle: it always shows as inactive, and a tap closes the panel and opens `AppEntry.RECOGNIZE`, as the shortcut does. The listening, its permission, and the result stay in the app; there is no background listening or foreground service.
- On a locked phone it asks to unlock first, since the app doesn't show over the lock screen.
- It is an active tile (`ACTIVE_TILE` in the manifest): the system keeps its last state and binds the service only for a tap. Without it, a slow phone shows the tile as unavailable for the seconds the app's process takes to start each time the panel opens.
- It is turned off at launch on a device without a microphone (`updateAvailability`).
- Don't add a tile for the assistant: while the assistant is off, nothing of it may show, and a tile the user placed can't disappear on its own.
- Check it on the emulator: add it with `adb shell cmd statusbar add-tile dev.odest.some/.recognition.RecognitionTileService`, open the panel with `adb shell cmd statusbar expand-settings`, and tap it both after `am force-stop` and over another app.
