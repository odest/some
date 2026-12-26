package dev.odest.some.ui

import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.hideFromAccessibility
import androidx.compose.ui.semantics.semantics
import dev.odest.some.music.youTubeMusicVideoId
import dev.odest.some.music.sourceCollection
import androidx.compose.runtime.key
import dev.odest.some.ui.music.MusicArtworkBackdrop
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Folder
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.HomeRepairService
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.HomeRepairService
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Badge
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteItem
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteScaffold
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteScaffoldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.viewmodel.navigation3.rememberViewModelStoreNavEntryDecorator
import androidx.navigation3.runtime.NavKey
import androidx.navigation3.runtime.entryProvider
import androidx.navigation3.runtime.rememberNavBackStack
import androidx.navigation3.runtime.rememberSaveableStateHolderNavEntryDecorator
import androidx.navigation3.ui.NavDisplay
import coil3.ImageLoader
import coil3.compose.setSingletonImageLoaderFactory
import dev.odest.some.R
import dev.odest.some.library.LocalSong
import dev.odest.some.youtube.MusicCollection
import dev.odest.some.youtube.MusicTrack
import dev.odest.some.youtube.SavedKind
import dev.odest.some.library.MediaThumbnailFetcher
import dev.odest.some.settings.AppSettings
import androidx.media3.common.C
import androidx.media3.common.Player
import dev.odest.some.assistant.PlaybackAction
import dev.odest.some.ui.assistant.AssistantControl
import dev.odest.some.ui.assistant.AssistantFab
import dev.odest.some.ui.assistant.AssistantSheet
import dev.odest.some.ui.assistant.ControlResult
import kotlinx.coroutines.flow.map
import dev.odest.some.ui.components.MiniPlayerToolbar
import dev.odest.some.ui.components.EmptyState
import dev.odest.some.ui.components.LocalTabReselected
import dev.odest.some.ui.home.HomeScreen
import dev.odest.some.ui.home.CollectionScreen
import dev.odest.some.ui.home.ArtistScreen
import dev.odest.some.ui.home.LocalOpenArtist
import dev.odest.some.ui.home.MusicRoute
import dev.odest.some.music.LikedSong
import dev.odest.some.youtube.MusicArtistLink
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableIntStateOf
import kotlinx.serialization.json.Json
import dev.odest.some.ui.library.DeviceSelection
import dev.odest.some.ui.library.LibraryScreen
import dev.odest.some.ui.library.rememberDeviceSelection
import dev.odest.some.ui.search.SearchScreen
import dev.odest.some.ui.settings.PairingSheet
import dev.odest.some.ui.settings.SettingsScreen
import dev.odest.some.media.MediaTool
import dev.odest.some.ui.tools.Addressed
import dev.odest.some.ui.tools.MediaToolScreen
import dev.odest.some.ui.tools.SongDetailsScreen
import dev.odest.some.ui.tools.SongRewrite
import dev.odest.some.ui.tools.ToolsScreen
import dev.odest.some.ui.tools.TransferNews
import dev.odest.some.ui.tools.TransferScreen
import dev.odest.some.ui.music.MiniPlayer
import dev.odest.some.ui.music.MusicPlayer
import dev.odest.some.ui.music.MusicViewModel
import dev.odest.some.ui.music.PlayerSheetLayout
import dev.odest.some.ui.music.playerSheetDrag
import dev.odest.some.ui.music.rememberNowPlayingState
import dev.odest.some.ui.music.rememberPlayerSheetState
import dev.odest.some.player.OpenVideo
import dev.odest.some.player.PlaybackSpeeds
import dev.odest.some.player.KeptVideo
import dev.odest.some.ui.home.VideoListRoute
import dev.odest.some.player.VideoSource
import dev.odest.some.player.toSource
import dev.odest.some.player.VideoViewModel
import dev.odest.some.ui.player.VideoMiniPlayer
import dev.odest.some.ui.player.VideoSheet
import dev.odest.some.ui.player.ShortsPlayer
import dev.odest.some.player.ShortsViewModel
import dev.odest.some.youtube.YouTubeVideo
import androidx.activity.compose.LocalActivity
import androidx.compose.runtime.derivedStateOf
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.LifecycleStartEffect
import kotlinx.serialization.Serializable
import android.util.Log
import android.widget.Toast
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.platform.LocalContext
import dev.odest.some.share.SharedMedia
import dev.odest.some.share.YouTubeLink
import dev.odest.some.transfer.Transfers
import dev.odest.some.youtube.YouTubeMusic
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import dev.odest.some.AppEntry
import dev.odest.some.settings.AppUpdates
import dev.odest.some.ui.settings.UpdateNews
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.time.Duration.Companion.seconds

/** How long a widget's or shortcut's tap waits for the music service to connect before it gives up. */
private val MusicConnectTimeout = 5.seconds

/** The tabbed main screen with the navigation bar. */
@Serializable
internal data object TabsRoute : NavKey

/** The app's top-level destinations, in navigation bar order. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
private enum class Destination(
    @StringRes val label: Int,
    val selectedIcon: ImageVector,
    val unselectedIcon: ImageVector,
) {
    HOME(R.string.tab_home, Icons.Filled.Home, Icons.Outlined.Home),
    SEARCH(R.string.tab_search, Icons.Filled.Search, Icons.Outlined.Search),
    LIBRARY(R.string.tab_library, Icons.Filled.Folder, Icons.Outlined.Folder),
    TOOLS(R.string.tab_tools, Icons.Filled.HomeRepairService, Icons.Outlined.HomeRepairService),
    SETTINGS(R.string.tab_settings, Icons.Filled.Settings, Icons.Outlined.Settings),
}

/**
 * @param mediaToPlay What a share asked to play, opened in its player as soon as it arrives.
 * @param onMediaPlayed Called once [mediaToPlay] is open, so it doesn't open again.
 * @param appEntry Where a home screen widget or an app shortcut asked to open the app.
 * @param onAppEntryOpened Called once [appEntry] is open, so it doesn't open again.
 */
@Composable
fun SomeApp(
    mediaToPlay: SharedMedia?,
    onMediaPlayed: () -> Unit,
    appEntry: AppEntry?,
    onAppEntryOpened: () -> Unit,
) {
    // Adds MediaStore thumbnails to Coil's default loader, which already loads network images.
    setSingletonImageLoaderFactory { context ->
        ImageLoader.Builder(context)
            .components {
                add(MediaThumbnailFetcher.Factory())
                add(MediaThumbnailFetcher.Key())
            }
            .build()
    }

    val backStack = rememberNavBackStack(TabsRoute)

    NavDisplay(
        backStack = backStack,
        onBack = { backStack.removeLastOrNull() },
        // Scopes each entry's ViewModels to that entry, so they're cleared when it is popped.
        entryDecorators = listOf(
            rememberSaveableStateHolderNavEntryDecorator(),
            rememberViewModelStoreNavEntryDecorator(),
        ),
        entryProvider = entryProvider {
            entry<TabsRoute> { Tabs(mediaToPlay, onMediaPlayed, appEntry, onAppEntryOpened) }
        },
    )
}

/**
 * The tabs, with one player sheet over them. An open video takes the sheet and its mini player;
 * otherwise music does.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Tabs(
    mediaToPlay: SharedMedia?,
    onMediaPlayed: () -> Unit,
    appEntry: AppEntry?,
    onAppEntryOpened: () -> Unit,
) {
    // The album, playlist, and artist pages open over the tabs, the last one on top.
    var musicRoutesJson by rememberSaveable { mutableStateOf("[]") }
    val musicRoutes = remember(musicRoutesJson) { Json.decodeFromString<List<MusicRoute>>(musicRoutesJson) }
    fun setMusicRoutes(routes: List<MusicRoute>) {
        musicRoutesJson = Json.encodeToString(routes)
    }
    // Opens [selected] alone, or closes every page for null.
    val openCollection: (MusicCollection?) -> Unit = { selected ->
        setMusicRoutes(listOfNotNull(selected?.let { MusicRoute.Collection(it) }))
    }
    // A page already open is gone back to, rather than opened twice.
    val openMusicPage: (MusicRoute) -> Unit = { route ->
        val open = musicRoutes.indexOfFirst { it.key == route.key }
        setMusicRoutes(if (open >= 0) musicRoutes.take(open + 1) else musicRoutes + route)
    }
    var current by rememberSaveable { mutableStateOf(Destination.HOME) }

    // Back from another destination returns to Home before leaving the app.
    BackHandler(enabled = current != Destination.HOME) {
        current = Destination.HOME
    }

    val musicViewModel: MusicViewModel = viewModel()
    val controller by musicViewModel.controller.collectAsStateWithLifecycle()
    val musicPlayer = controller
    val nowPlaying = musicPlayer?.let { rememberNowPlayingState(it) }
    val hasMusic = nowPlaying?.mediaItem != null
    val musicSource = nowPlaying?.mediaItem?.sourceCollection

    val videoViewModel: VideoViewModel = viewModel()
    val video by videoViewModel.video.collectAsStateWithLifecycle()
    val playbackSpeed by videoViewModel.playbackSpeed.collectAsStateWithLifecycle()
    val skipNotice by videoViewModel.skipNotice.collectAsStateWithLifecycle()
    val openVideo = video

    val shortsViewModel: ShortsViewModel = viewModel()
    val shortsSession by shortsViewModel.session.collectAsStateWithLifecycle()

    // Videos stop when the app goes to the background, but not when the activity is only being
    // recreated because the screen rotated. Music plays on in its service.
    val activity = LocalActivity.current
    LifecycleEventEffect(Lifecycle.Event.ON_STOP) {
        if (activity?.isChangingConfigurations != true) {
            videoViewModel.pause()
            shortsViewModel.pause()
        }
    }

    val playerSheet = rememberPlayerSheetState()
    val openArtist: (MusicArtistLink) -> Unit = { link ->
        openMusicPage(MusicRoute.Artist(link))
        playerSheet.collapse()
    }

    val context = LocalContext.current
    // The devices nearby see the phone only while the app is on screen.
    LifecycleStartEffect(activity) {
        Transfers.appShown(context)
        onStopOrDispose { if (activity?.isChangingConfigurations != true) Transfers.appHidden() }
    }

    // The assistant's button shows only once the assistant is turned on in Settings.
    val assistantOn by remember { AppSettings(context).assistantKey.map { it != null } }
        .collectAsStateWithLifecycle(initialValue = false)
    var assistantOpen by rememberSaveable { mutableStateOf(false) }
    // The music or video the assistant paused, which plays on if it closes without playing
    // something else instead, or being asked to stop.
    var resumeMusic by rememberSaveable { mutableStateOf(false) }
    var resumeVideo by rememberSaveable { mutableStateOf(false) }
    // Talking over music or a video would drown both out, so they pause as the assistant opens.
    fun openAssistant() {
        resumeMusic = controller?.isPlaying == true
        resumeVideo = openVideo != null && videoViewModel.player.isPlaying
        controller?.pause()
        videoViewModel.pause()
        shortsViewModel.pause()
        assistantOpen = true
    }

    // A share, or a link entered in Search, opens in its player, as a tap on it in the app would.
    val scope = rememberCoroutineScope()
    suspend fun open(media: SharedMedia) {
        val opened = when (media) {
            is SharedMedia.File -> if (media.isAudio) {
                musicViewModel.playFile(media.uri).also { if (it) videoViewModel.close() }
            } else {
                videoViewModel.open(VideoSource.Local(media.uri))
                true
            }
            is SharedMedia.Link -> when (val link = media.link) {
                is YouTubeLink.Video -> {
                    videoViewModel.open(VideoSource.YouTube(link.url, title = null, isLive = false))
                    true
                }
                is YouTubeLink.Song -> try {
                    musicViewModel.playWhenConnected(YouTubeMusic.track(link.videoId))
                        .also { if (it) videoViewModel.close() }
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    Log.w("Some", "Couldn't open the song ${link.videoId}", e)
                    false
                }
            }
        }
        if (opened) {
            playerSheet.expand()
        } else {
            Toast.makeText(context, R.string.share_open_failed, Toast.LENGTH_SHORT).show()
        }
    }
    LaunchedEffect(mediaToPlay) {
        val media = mediaToPlay ?: return@LaunchedEffect
        open(media)
        onMediaPlayed()
    }

    // A widget, a shortcut or a notification opens the player over the tabs, the Search tab ready to
    // type, the Tools tab listening for a song or with the transfers over it, or the Library tab.
    var tabEntry by remember { mutableStateOf<AppEntry?>(null) }
    fun openTab(entry: AppEntry) {
        openCollection(null)
        playerSheet.collapse()
        current = when (entry) {
            AppEntry.RECOGNIZE, AppEntry.TRANSFERS -> Destination.TOOLS
            AppEntry.LIBRARY -> Destination.LIBRARY
            else -> Destination.SEARCH
        }
        tabEntry = entry
    }
    val musicReady by rememberUpdatedState(hasMusic)
    LaunchedEffect(appEntry) {
        val entry = appEntry ?: return@LaunchedEffect
        shortsViewModel.close()
        when (entry) {
            AppEntry.PLAYER -> {
                // Right after a cold start, the music service connects a moment after the screen.
                val ready = withTimeoutOrNull(MusicConnectTimeout) { snapshotFlow { musicReady }.first { it } }
                // An open video keeps the sheet; the music is in its queue under it.
                if (ready != null && videoViewModel.video.value == null) playerSheet.expand()
            }
            else -> openTab(entry)
        }
        onAppEntryOpened()
    }
    // A player draws on one surface at a time: the mini player's while the sheet is down.
    val sheetDown by remember(playerSheet) { derivedStateOf { playerSheet.fraction == 0f } }
    val miniPlayerContent: (@Composable (Modifier) -> Unit)? = when {
        openVideo != null -> { modifier ->
            VideoMiniPlayer(
                player = videoViewModel.player,
                video = openVideo,
                showVideo = sheetDown,
                onExpand = playerSheet::expand,
                onRetry = videoViewModel::retry,
                modifier = modifier,
            )
        }
        musicPlayer != null && nowPlaying != null && hasMusic -> { modifier ->
            MiniPlayer(
                player = musicPlayer,
                nowPlaying = nowPlaying,
                onExpand = playerSheet::expand,
                modifier = modifier,
            )
        }
        else -> null
    }

    // What a collection's long-press menu plays, as its page's buttons would.
    val collectionPlayer = remember(musicViewModel, videoViewModel, playerSheet, hasMusic) {
        dev.odest.some.ui.home.CollectionPlayer(
            playMusic = { tracks, collection ->
                if (musicViewModel.playAll(tracks, 0, collection)) {
                    videoViewModel.close()
                    playerSheet.expand()
                }
            },
            queueMusic = { tracks, collection, next ->
                val queued = if (next) musicViewModel.playNext(tracks, collection) else musicViewModel.addToQueue(tracks, collection)
                if (queued && !hasMusic) videoViewModel.close()
            },
            playVideos = { videos ->
                videoViewModel.playAll(videos.map { VideoSource.YouTube(it.url, it.title, it.isLive, it.channelName) })
                playerSheet.expand()
            },
        )
    }
    CompositionLocalProvider(
        LocalOpenArtist provides openArtist,
        dev.odest.some.ui.home.LocalCollectionPlayer provides collectionPlayer,
    ) {
    Box {
        PlayerSheetLayout(
            state = playerSheet,
            enabled = openVideo != null || hasMusic,
            player = { modifier ->
                when {
                    openVideo != null -> VideoSheet(
                        player = videoViewModel.player,
                        video = openVideo,
                        expanded = playerSheet.isOpen,
                        onCollapse = playerSheet::collapse,
                        onRetry = videoViewModel::retry,
                        skipNotice = skipNotice,
                        onUndoSkip = videoViewModel::undoSkip,
                        onSkipNoticeTimeout = videoViewModel::dismissSkipNotice,
                        playbackSpeed = playbackSpeed,
                        onPlaybackSpeedChange = videoViewModel::setPlaybackSpeed,
                        modifier = modifier,
                    )
                    musicPlayer != null && nowPlaying != null -> MusicPlayer(
                        player = musicPlayer,
                        nowPlaying = nowPlaying,
                        source = musicSource,
                        onOpenSource = { selected ->
                            openCollection(selected)
                            playerSheet.collapse()
                        },
                        onCollapse = playerSheet::collapse,
                        modifier = modifier,
                    )
                }
            },
        ) {
            TabsScaffold(
                current = current,
                currentMusicUri = nowPlaying?.mediaItem?.requestMetadata?.mediaUri,
                currentVideoUrl = (openVideo?.source as? VideoSource.YouTube)?.url,
                musicRoutes = musicRoutes,
                onOpenMusicPage = openMusicPage,
                onCloseMusicPage = { setMusicRoutes(musicRoutes.dropLast(1)) },
                onCloseMusicPages = { openCollection(null) },
                onSelect = { current = it },
                tabEntry = tabEntry,
                onTabEntryOpened = { tabEntry = null },
                onOpenTransfers = { openTab(AppEntry.TRANSFERS) },
                isCovered = !sheetDown || shortsSession != null || assistantOpen,
                miniPlayer = {
                    MiniPlayerToolbar(
                        expanded = miniPlayerContent != null,
                        floatingActionButton = if (assistantOn) {
                            { AssistantFab(onClick = ::openAssistant) }
                        } else {
                            null
                        },
                        // Fades out as the full player is dragged up over it.
                        modifier = Modifier.graphicsLayer { alpha = 1f - (playerSheet.fraction * 4f).coerceAtMost(1f) },
                    ) { modifier ->
                        miniPlayerContent?.invoke(modifier.playerSheetDrag(playerSheet))
                    }
                },
                onOpenVideo = { source ->
                    videoViewModel.open(source)
                    playerSheet.expand()
                },
                onPlayMusic = { songs, index ->
                    if (musicViewModel.play(songs, index)) {
                        // The music takes the sheet back from a video.
                        videoViewModel.close()
                        playerSheet.expand()
                    }
                },
                onPlayTrack = { track ->
                    if (musicViewModel.play(track)) {
                        videoViewModel.close()
                        playerSheet.expand()
                    }
                },
                onPlayAll = { tracks ->
                    if (musicViewModel.playAll(tracks)) {
                        videoViewModel.close()
                        playerSheet.expand()
                    }
                },
                onPlayCollection = { tracks, index, source ->
                    if (musicViewModel.playAll(tracks, index, source)) videoViewModel.close()
                },
                onPlayTracks = { tracks, index ->
                    if (musicViewModel.playAll(tracks, index)) videoViewModel.close()
                },
                onPlayLiked = { songs, index ->
                    if (musicViewModel.playLiked(songs, index)) videoViewModel.close()
                },
                onAddCollectionToQueue = { tracks, source ->
                    musicViewModel.addToQueue(tracks, source).also { added ->
                        if (added && !hasMusic) videoViewModel.close()
                    }
                },
                onOpenShort = { shorts, index ->
                    videoViewModel.pause()
                    shortsViewModel.open(shorts, index)
                },
                onOpenLink = { link -> scope.launch { open(SharedMedia.Link(link)) } },
                onPlayFile = { uri, isAudio -> scope.launch { open(SharedMedia.File(uri, isAudio)) } },
                onRewriteSong = musicViewModel::rewriting,
                onPlayVideos = { videos ->
                    videoViewModel.playAll(videos.map { VideoSource.YouTube(it.url, it.title, it.isLive, it.channelName) })
                    playerSheet.expand()
                },
                onPlayKeptVideos = { videos ->
                    videoViewModel.playAll(videos.map { it.toSource() })
                    playerSheet.expand()
                },
            )
        }
        // The Shorts cover everything, the player sheet too, until closed.
        shortsSession?.let { session ->
            ShortsPlayer(viewModel = shortsViewModel, session = session, onClose = shortsViewModel::close)
        }
        // Wherever the app is, over whatever is open.
        PairingSheet()
        Addressed()
        if (assistantOpen) {
            AssistantSheet(
                onDismiss = {
                    assistantOpen = false
                    if (resumeMusic) controller?.play()
                    if (resumeVideo && video != null) videoViewModel.player.play()
                    resumeMusic = false
                    resumeVideo = false
                },
                onPlay = { end ->
                    resumeMusic = false
                    resumeVideo = false
                    val videoSource = end.video
                        ?.let { VideoSource.YouTube(it.url, it.title, it.isLive, it.channelName) }
                        ?: end.localVideo?.let { VideoSource.Local(it.uri) }
                    if (videoSource != null) {
                        videoViewModel.open(videoSource)
                        playerSheet.expand()
                        return@AssistantSheet
                    }
                    scope.launch {
                        val local = end.local
                        val track = end.song
                        val tracks = end.tracks
                        val started = when {
                            local != null -> musicViewModel.playWhenConnected(local.songs, local.index)
                            track != null -> musicViewModel.playWhenConnected(track)
                            tracks != null -> musicViewModel.playAllWhenConnected(tracks)
                            else -> false
                        }
                        // The music takes the sheet back from a video.
                        if (started) videoViewModel.close()
                    }
                },
                onQueue = { request ->
                    val track = request.track
                    val local = request.local
                    // Queuing with nothing queued would start the song over the conversation.
                    when {
                        (controller?.mediaItemCount ?: 0) == 0 -> false
                        track != null -> if (request.next) musicViewModel.playNext(track) else musicViewModel.addToQueue(track)
                        local != null -> if (request.next) musicViewModel.playNext(local) else musicViewModel.addToQueue(local)
                        else -> false
                    }
                },
                onControl = { request ->
                    controlPlayback(
                        request = request,
                        music = controller.takeIf { hasMusic },
                        video = openVideo,
                        videoViewModel = videoViewModel,
                        onStop = {
                            resumeMusic = false
                            resumeVideo = false
                        },
                    )
                },
            )
        }
    }
    }
}

/**
 * Does what the assistant asked, as the players' own controls would: song actions to [music], the
 * music's queue if there is one, and video actions to [video], the open video. [onStop] keeps what
 * is playing paused once the assistant closes.
 */
private fun controlPlayback(
    request: AssistantControl,
    music: Player?,
    video: OpenVideo?,
    videoViewModel: VideoViewModel,
    onStop: () -> Unit,
): ControlResult {
    val noMusic = ControlResult.Failed("No music is playing.")
    val noVideo = ControlResult.Failed("No video is open.")
    // From the queued item: the controller moves to it at once, while the player's metadata
    // follows only once the music service answers, so right after a skip it is still the last song's.
    fun Player.songTitle(): String? {
        val metadata = currentMediaItem?.mediaMetadata ?: return null
        val title = metadata.title?.toString() ?: return null
        return metadata.artist?.let { "$title by $it" } ?: title
    }
    fun Player.musicDone(change: Player.() -> Unit) = ControlResult.Done(also(change).songTitle())
    return when (request.action) {
        PlaybackAction.STOP -> if (music == null && video == null) {
            ControlResult.Failed("Nothing is playing.")
        } else {
            onStop()
            ControlResult.Done()
        }
        PlaybackAction.NEXT -> when {
            music == null -> noMusic
            !music.hasNextMediaItem() -> ControlResult.Failed("This is the last song in the queue.")
            else -> music.musicDone { seekToNextMediaItem() }
        }
        // Back to the start of the song, or to the one before it near its start, as the button does.
        PlaybackAction.PREVIOUS -> music?.musicDone { seekToPrevious() } ?: noMusic
        PlaybackAction.SHUFFLE_ON -> music?.musicDone { shuffleModeEnabled = true } ?: noMusic
        PlaybackAction.SHUFFLE_OFF -> music?.musicDone { shuffleModeEnabled = false } ?: noMusic
        PlaybackAction.REPEAT_OFF -> music?.musicDone { repeatMode = Player.REPEAT_MODE_OFF } ?: noMusic
        PlaybackAction.REPEAT_ALL -> music?.musicDone { repeatMode = Player.REPEAT_MODE_ALL } ?: noMusic
        PlaybackAction.REPEAT_ONE -> music?.musicDone { repeatMode = Player.REPEAT_MODE_ONE } ?: noMusic
        PlaybackAction.SEEK -> {
            val seconds = request.seconds
            when {
                video == null -> noVideo
                seconds == null -> ControlResult.Failed("No seconds were given.")
                else -> {
                    val player = videoViewModel.player
                    val end = player.duration.takeIf { it != C.TIME_UNSET } ?: Long.MAX_VALUE
                    val target = (player.currentPosition + (seconds * 1_000).toLong()).coerceIn(0, end)
                    player.seekTo(target)
                    val total = target / 1_000
                    ControlResult.Done("at %d:%02d".format(total / 60, total % 60))
                }
            }
        }
        PlaybackAction.LIVE -> when {
            video == null -> noVideo
            !video.isLive -> ControlResult.Failed("This video isn't a live stream.")
            else -> {
                videoViewModel.player.seekToDefaultPosition()
                ControlResult.Done()
            }
        }
        PlaybackAction.SPEED -> {
            val speed = request.speed
            when {
                video == null -> noVideo
                // As in the player, which hides its speed button for them.
                video.isLive -> ControlResult.Failed("Live streams play at normal speed.")
                speed == null -> ControlResult.Failed("No speed was given.")
                else -> {
                    // The nearest of the speeds the player offers.
                    val picked = PlaybackSpeeds.minBy { kotlin.math.abs(it - speed) }
                    videoViewModel.setPlaybackSpeed(picked)
                    ControlResult.Done("at ${picked}x speed")
                }
            }
        }
    }
}

/**
 * The navigation bar or rail, the current destination's screen, and the mini player bar floating over the
 * bottom of the screen. Screens get the bar's height as extra bottom padding, so their lists
 * scroll under it but can still reveal their last items.
 *
 * @param isCovered Whether something lies over all of it, such as a player.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun TabsScaffold(
    current: Destination,
    currentMusicUri: Uri?,
    currentVideoUrl: String?,
    musicRoutes: List<MusicRoute>,
    onOpenMusicPage: (MusicRoute) -> Unit,
    onCloseMusicPage: () -> Unit,
    onCloseMusicPages: () -> Unit,
    onSelect: (Destination) -> Unit,
    tabEntry: AppEntry?,
    onTabEntryOpened: () -> Unit,
    onOpenTransfers: () -> Unit,
    isCovered: Boolean,
    miniPlayer: @Composable () -> Unit,
    onOpenVideo: (VideoSource) -> Unit,
    onPlayMusic: (List<LocalSong>, Int) -> Unit,
    onPlayTrack: (MusicTrack) -> Unit,
    onPlayAll: (List<MusicTrack>) -> Unit,
    onPlayCollection: (List<MusicTrack>, Int, MusicCollection) -> Unit,
    onAddCollectionToQueue: (List<MusicTrack>, MusicCollection) -> Boolean,
    onPlayTracks: (List<MusicTrack>, Int) -> Unit,
    onPlayLiked: (List<LikedSong>, Int) -> Unit,
    onOpenShort: (List<YouTubeVideo>, Int) -> Unit,
    onOpenLink: (YouTubeLink) -> Unit,
    onPlayFile: (uri: Uri, isAudio: Boolean) -> Unit,
    onRewriteSong: SongRewrite,
    onPlayVideos: (List<YouTubeVideo>) -> Unit,
    onPlayKeptVideos: (List<KeptVideo>) -> Unit,
) {
    var channelUrl by rememberSaveable { mutableStateOf<String?>(null) }
    var playlistUrl by rememberSaveable { mutableStateOf<String?>(null) }
    var subscriptionsOpen by rememberSaveable { mutableStateOf(false) }
    var transfersOpen by rememberSaveable { mutableStateOf(false) }
    // The tool open over the Tools tab that makes something of a song or a video.
    var mediaTool by rememberSaveable { mutableStateOf<MediaTool?>(null) }
    // The video list open over the tab, if any: one of the app's own or a playlist made in it.
    var videoListJson by rememberSaveable { mutableStateOf<String?>(null) }
    // What a tool asked the Search tab to search for, until it does.
    var searchRequest by remember { mutableStateOf<String?>(null) }
    // The side of the Library that a new file is on, until it shows.
    var librarySide by remember { mutableStateOf<SavedKind?>(null) }
    val videoListOpen = remember(videoListJson) { videoListJson?.let { Json.decodeFromString<VideoListRoute>(it) } }
    // A tap on the tab already showing, which the tab answers itself, as by scrolling back to the top.
    val tabReselected = remember { MutableSharedFlow<Unit>(extraBufferCapacity = 1) }
    var playlistArtwork by remember(playlistUrl) { mutableStateOf<String?>(null) }
    // The picture of the artist whose page is on top, once it has loaded.
    var artistArtwork by remember { mutableStateOf<String?>(null) }
    // A music page opened from the player shows over a channel page that was open.
    var shownMusicPages by rememberSaveable { mutableIntStateOf(musicRoutes.size) }
    LaunchedEffect(musicRoutes.size) {
        if (musicRoutes.size > shownMusicPages) {
            channelUrl = null
            playlistUrl = null
            subscriptionsOpen = false
            transfersOpen = false
            mediaTool = null
            videoListJson = null
        }
        shownMusicPages = musicRoutes.size
    }
    // A widget's or shortcut's search opens on the tab itself, not on a page opened from it.
    LaunchedEffect(tabEntry) {
        if (tabEntry == null) return@LaunchedEffect
        channelUrl = null
        playlistUrl = null
        subscriptionsOpen = false
        transfersOpen = tabEntry == AppEntry.TRANSFERS
        mediaTool = null
        videoListJson = null
        // The Search tab opens its bar and the Tools tab the panel; the others are open by now.
        if (tabEntry == AppEntry.LIBRARY || tabEntry == AppEntry.TRANSFERS) onTabEntryOpened()
    }
    androidx.compose.runtime.CompositionLocalProvider(
        dev.odest.some.ui.home.LocalOpenChannel provides { channelUrl = it; playlistUrl = null },
        // Over the tab, or over the channel open now, which going back returns to.
        dev.odest.some.ui.home.LocalOpenVideoPlaylist provides { playlistUrl = it },
        dev.odest.some.ui.home.LocalOpenSubscriptions provides { subscriptionsOpen = true },
    ) {
    // A navigation bar on a narrow window and a navigation rail at the start on a wide one, as
    // Material 3 Expressive picks from the window size class.
    val context = LocalContext.current
    val updateNews by remember { AppUpdates(context).news }.collectAsStateWithLifecycle(initialValue = null)
    val navigationSuiteType = NavigationSuiteScaffoldDefaults.navigationSuiteType(currentWindowAdaptiveInfoV2())
    NavigationSuiteScaffold(
        navigationSuiteType = navigationSuiteType,
        navigationItemVerticalArrangement = Arrangement.Center,
        navigationItems = {
            Destination.entries.forEach { destination ->
                val selected = destination == current
                NavigationSuiteItem(
                    navigationSuiteType = navigationSuiteType,
                    selected = selected,
                    onClick = {
                        // A page open over the tab closes first; only the tab itself answers a second tap.
                        val onTab = musicRoutes.isEmpty() && channelUrl == null && playlistUrl == null &&
                            !subscriptionsOpen && !transfersOpen && mediaTool == null && videoListOpen == null
                        if (selected && onTab) tabReselected.tryEmit(Unit)
                        onCloseMusicPages()
                        channelUrl = null
                        playlistUrl = null
                        subscriptionsOpen = false
                        transfersOpen = false
                        mediaTool = null
                        videoListJson = null
                        onSelect(destination)
                    },
                    icon = {
                        Icon(
                            imageVector = if (selected) destination.selectedIcon else destination.unselectedIcon,
                            contentDescription = null,
                        )
                    },
                    label = { Text(stringResource(destination.label)) },
                    badge = updateNews?.takeIf { destination == Destination.SETTINGS }?.let { version ->
                        {
                            val news = stringResource(R.string.update_title, version.name)
                            Badge(Modifier.semantics { contentDescription = news })
                        }
                    },
                )
            }
        },
    ) {
        val density = LocalDensity.current
        var miniPlayerHeight by remember { mutableStateOf(0.dp) }
        Box(Modifier.fillMaxSize()) {
            if (playlistUrl != null || musicRoutes.isNotEmpty() || videoListOpen != null) {
                val top = musicRoutes.lastOrNull()
                val artwork = when {
                    playlistUrl != null -> playlistArtwork
                    top is MusicRoute.Collection -> top.collection.thumbnailUrl
                    top is MusicRoute.Artist -> artistArtwork
                    else -> null
                }
                MusicArtworkBackdrop(artwork, MaterialTheme.colorScheme.surface)
            }
            // The navigation component has already taken its side's insets.
            Box(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.systemBars)) {
                // Selection survives rotation, but not leaving the library for another tab or page.
                val libraryVisible = current == Destination.LIBRARY && musicRoutes.isEmpty() &&
                    channelUrl == null && playlistUrl == null && videoListOpen == null && !subscriptionsOpen && !transfersOpen && mediaTool == null
                val deviceSelection = rememberDeviceSelection(libraryVisible)
                // Keep the shelf and its scroll position while the collection is open.
                Box(if (musicRoutes.isEmpty() && channelUrl == null && playlistUrl == null && !subscriptionsOpen && !transfersOpen && mediaTool == null && videoListOpen == null) Modifier else Modifier.graphicsLayer { alpha = 0f }
                    .semantics { hideFromAccessibility() }) {
                    androidx.compose.runtime.CompositionLocalProvider(LocalTabReselected provides tabReselected) {
                    TabContent(
                        deviceSelection = deviceSelection,
                        current = current,
                        currentMusicUri = currentMusicUri,
                        currentVideoUrl = currentVideoUrl,
                        extraBottomPadding = miniPlayerHeight,
                        onOpenVideo = onOpenVideo,
                        onPlayMusic = onPlayMusic,
                        onPlayTrack = onPlayTrack,
                        onPlayAll = onPlayAll,
                        onPlayCollection = { onOpenMusicPage(MusicRoute.Collection(it)) },
                        onOpenLiked = { onOpenMusicPage(MusicRoute.Liked) },
                        onOpenMusicPlaylist = { onOpenMusicPage(MusicRoute.Playlist(it)) },
                        onOpenDeviceGroup = { kind, id -> onOpenMusicPage(MusicRoute.DeviceGroup(kind, id)) },
                        onOpenVideoList = { videoListJson = Json.encodeToString<VideoListRoute>(it) },
                        onOpenShort = onOpenShort,
                        onOpenLink = onOpenLink,
                        entry = tabEntry,
                        onEntryOpened = onTabEntryOpened,
                        searchRequest = searchRequest,
                        onSearchRequested = { searchRequest = null },
                        librarySide = librarySide,
                        onLibrarySideOpened = { librarySide = null },
                        onSearchFor = { text ->
                            searchRequest = text
                            onSelect(Destination.SEARCH)
                        },
                        onOpenTransfers = { transfersOpen = true },
                        onOpenMediaTool = { mediaTool = it },
                        searchReselected = tabReselected,
                    )
                    }
                }
                // Pages under the top one stay composed, hidden, so they keep their scroll position.
                musicRoutes.forEachIndexed { index, route ->
                    val isOnTop = index == musicRoutes.lastIndex
                    key(route.key) {
                        Box(if (isOnTop) Modifier else Modifier.graphicsLayer { alpha = 0f }.semantics { hideFromAccessibility() }) {
                            when (route) {
                                is MusicRoute.Collection -> CollectionScreen(
                                    collection = route.collection,
                                    bottomPadding = miniPlayerHeight,
                                    currentVideoId = currentMusicUri?.youTubeMusicVideoId,
                                    isOnTop = isOnTop,
                                    onBack = onCloseMusicPage,
                                    onPlay = { tracks, index -> onPlayCollection(tracks, index, route.collection) },
                                    onAddToQueue = { tracks -> onAddCollectionToQueue(tracks, route.collection) },
                                )
                                is MusicRoute.Artist -> ArtistScreen(
                                    artistLink = route.artist,
                                    bottomPadding = miniPlayerHeight,
                                    currentVideoId = currentMusicUri?.youTubeMusicVideoId,
                                    isOnTop = isOnTop,
                                    onBack = onCloseMusicPage,
                                    onPlay = onPlayTracks,
                                    onPlayTrack = onPlayTrack,
                                    onOpenCollection = { onOpenMusicPage(MusicRoute.Collection(it)) },
                                    onOpenArtist = { onOpenMusicPage(MusicRoute.Artist(it)) },
                                    onArtwork = { artistArtwork = it },
                                )
                                MusicRoute.Liked -> dev.odest.some.ui.home.LikedSongsScreen(
                                    bottomPadding = miniPlayerHeight,
                                    currentMusicUri = currentMusicUri?.toString(),
                                    isOnTop = isOnTop,
                                    onBack = onCloseMusicPage,
                                    onPlay = onPlayLiked,
                                )
                                is MusicRoute.Playlist -> dev.odest.some.ui.home.MusicPlaylistScreen(
                                    id = route.id,
                                    bottomPadding = miniPlayerHeight,
                                    currentMusicUri = currentMusicUri?.toString(),
                                    isOnTop = isOnTop,
                                    onBack = onCloseMusicPage,
                                    onPlay = onPlayLiked,
                                )
                                is MusicRoute.DeviceGroup -> dev.odest.some.ui.home.DeviceGroupScreen(
                                    kind = route.kind,
                                    id = route.id,
                                    bottomPadding = miniPlayerHeight,
                                    currentMusicUri = currentMusicUri?.toString(),
                                    isOnTop = isOnTop,
                                    onBack = onCloseMusicPage,
                                    onPlay = onPlayLiked,
                                )
                            }
                        }
                    }
                }
                if (subscriptionsOpen) {
                    // Kept under the channel pages it opens, so going back returns to the list.
                    Box(if (channelUrl == null) Modifier else Modifier.graphicsLayer { alpha = 0f }.semantics { hideFromAccessibility() }) {
                        dev.odest.some.ui.home.SubscriptionsScreen(
                            bottomPadding = miniPlayerHeight,
                            onBack = { subscriptionsOpen = false },
                        )
                    }
                }
                if (transfersOpen) {
                    // Kept under a channel opened from the player over it, as the subscriptions are.
                    Box(if (channelUrl == null && playlistUrl == null) Modifier else Modifier.graphicsLayer { alpha = 0f }.semantics { hideFromAccessibility() }) {
                        TransferScreen(
                            bottomPadding = miniPlayerHeight,
                            onBack = { transfersOpen = false },
                            onPlayFile = onPlayFile,
                        )
                    }
                }
                mediaTool?.let { tool ->
                    // Kept under a channel opened from the player over it, too.
                    Box(if (channelUrl == null && playlistUrl == null) Modifier else Modifier.graphicsLayer { alpha = 0f }.semantics { hideFromAccessibility() }) {
                        if (tool == MediaTool.DETAILS) {
                            SongDetailsScreen(bottomPadding = miniPlayerHeight, onBack = { mediaTool = null }, onRewrite = onRewriteSong)
                        } else MediaToolScreen(
                            tool = tool,
                            bottomPadding = miniPlayerHeight,
                            onBack = { mediaTool = null },
                            onPlay = { onPlayFile(it.uri, it.isSong) },
                            onOpenLibrary = { side ->
                                mediaTool = null
                                librarySide = side
                                onSelect(Destination.LIBRARY)
                            },
                        )
                    }
                }
                videoListOpen?.let { route ->
                    // Kept under a channel or playlist opened over it, as the subscriptions are.
                    Box(if (channelUrl == null && playlistUrl == null) Modifier else Modifier.graphicsLayer { alpha = 0f }.semantics { hideFromAccessibility() }) {
                        key(route) {
                            when (route) {
                                is VideoListRoute.Own -> dev.odest.some.ui.home.VideoListScreen(
                                    kind = route.kind,
                                    bottomPadding = miniPlayerHeight,
                                    onBack = { videoListJson = null },
                                    onOpen = { onOpenVideo(it.toSource()) },
                                    onPlayAll = onPlayKeptVideos,
                                )
                                is VideoListRoute.Playlist -> dev.odest.some.ui.home.VideoPlaylistScreen(
                                    id = route.id,
                                    bottomPadding = miniPlayerHeight,
                                    onBack = { videoListJson = null },
                                    onOpen = { onOpenVideo(it.toSource()) },
                                    onPlayAll = onPlayKeptVideos,
                                )
                            }
                        }
                    }
                }
                listOfNotNull(channelUrl, playlistUrl).distinct().forEach { url ->
                    key(url) {
                        Box(if (url == channelUrl && playlistUrl != null) Modifier.graphicsLayer { alpha = 0f }.semantics { hideFromAccessibility() } else Modifier) {
                        dev.odest.some.ui.home.ChannelScreen(
                            url = url, bottomPadding = miniPlayerHeight,
                            playlistMode = url == playlistUrl,
                            onArtwork = { playlistArtwork = it },
                            onBack = { if (playlistUrl != null) playlistUrl = null else channelUrl = null },
                            onPlaylist = { playlistUrl = it },
                            onVideo = { onOpenVideo(VideoSource.YouTube(it.url, it.title, it.isLive, it.channelName)) },
                            onShort = onOpenShort,
                            onPlayAll = onPlayVideos,
                        )
                        }
                    }
                }
                Box(
                    Modifier.align(Alignment.BottomCenter)
                        .onSizeChanged { miniPlayerHeight = with(density) { it.height.toDp() } },
                ) {
                    miniPlayer()
                }
                TransferNews(
                    toolOpen = transfersOpen,
                    onShow = onOpenTransfers,
                    modifier = Modifier.align(Alignment.BottomCenter).padding(bottom = miniPlayerHeight),
                )
                UpdateNews(
                    canTell = !isCovered,
                    inSettings = current == Destination.SETTINGS,
                    modifier = Modifier.align(Alignment.BottomCenter).padding(bottom = miniPlayerHeight),
                )
            }
        }
    }
}

}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun TabContent(
    deviceSelection: DeviceSelection,
    current: Destination,
    currentMusicUri: Uri?,
    currentVideoUrl: String?,
    extraBottomPadding: Dp,
    onOpenVideo: (VideoSource) -> Unit,
    onPlayMusic: (List<LocalSong>, Int) -> Unit,
    onPlayTrack: (MusicTrack) -> Unit,
    onPlayAll: (List<MusicTrack>) -> Unit,
    onPlayCollection: suspend (MusicCollection) -> Unit,
    onOpenLiked: () -> Unit,
    onOpenMusicPlaylist: (String) -> Unit,
    onOpenDeviceGroup: (dev.odest.some.library.DeviceGroupKind, String) -> Unit,
    onOpenVideoList: (VideoListRoute) -> Unit,
    onOpenShort: (List<YouTubeVideo>, Int) -> Unit,
    onOpenLink: (YouTubeLink) -> Unit,
    entry: AppEntry?,
    onEntryOpened: () -> Unit,
    searchRequest: String?,
    onSearchRequested: () -> Unit,
    librarySide: SavedKind?,
    onLibrarySideOpened: () -> Unit,
    onSearchFor: (String) -> Unit,
    onOpenTransfers: () -> Unit,
    onOpenMediaTool: (MediaTool) -> Unit,
    searchReselected: Flow<Unit>,
) {
    // The scaffold around the tabs already keeps them clear of the status bar.
    val contentPadding = PaddingValues(bottom = extraBottomPadding)
    // A tab that leaves the composition keeps what it saved, such as the section it was on, until
    // it comes back.
    val stateHolder = rememberSaveableStateHolder()
    stateHolder.SaveableStateProvider(current.name) {
    when (current) {
        Destination.HOME -> HomeScreen(
            contentPadding = contentPadding,
            emptyState = { modifier ->
                EmptyState(
                    icon = Icons.Outlined.Home,
                    shape = MaterialShapes.Cookie9Sided,
                    title = stringResource(R.string.empty_title),
                    message = stringResource(R.string.empty_home),
                    modifier = modifier,
                )
            },
            onOpenStream = { stream -> onOpenVideo(VideoSource.YouTube(stream.url, stream.title, isLive = true, stream.channelName)) },
            onOpenVideo = { video -> onOpenVideo(VideoSource.YouTube(video.url, video.title, video.isLive, video.channelName)) },
            onOpenShort = onOpenShort,
            onPlayTrack = onPlayTrack,
            onPlayAll = onPlayAll,
            onPlayCollection = onPlayCollection,
        )
        Destination.SEARCH -> SearchScreen(
            contentPadding = contentPadding,
            onOpenCollection = onPlayCollection,
            currentVideoUrl = currentVideoUrl,
            onOpenVideo = { video -> onOpenVideo(VideoSource.YouTube(video.url, video.title, video.isLive, video.channelName)) },
            onPlayTrack = onPlayTrack,
            onOpenLink = onOpenLink,
            currentVideoId = currentMusicUri?.youTubeMusicVideoId,
            entry = entry,
            onEntryOpened = onEntryOpened,
            request = searchRequest,
            onRequestSearched = onSearchRequested,
            reselected = searchReselected,
        )
        Destination.LIBRARY -> LibraryScreen(
            selection = deviceSelection,
            contentPadding = contentPadding,
            currentMusicUri = currentMusicUri,
            onOpenVideo = { uri -> onOpenVideo(VideoSource.Local(uri)) },
            onPlayMusic = onPlayMusic,
            onOpenCollection = onPlayCollection,
            onOpenLiked = onOpenLiked,
            onOpenMusicPlaylist = onOpenMusicPlaylist,
            onOpenDeviceGroup = onOpenDeviceGroup,
            onOpenVideoList = onOpenVideoList,
            side = librarySide,
            onSideOpened = onLibrarySideOpened,
        )
        Destination.TOOLS -> ToolsScreen(
            contentPadding = contentPadding,
            onPlayTrack = onPlayTrack,
            onSearch = onSearchFor,
            onOpenTransfers = onOpenTransfers,
            onOpenMediaTool = onOpenMediaTool,
            entry = entry,
            onEntryOpened = onEntryOpened,
        )
        Destination.SETTINGS -> SettingsScreen(contentPadding = contentPadding)
    }
    }
}
