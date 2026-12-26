package dev.odest.some.ui.library

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.PlaylistPlay
import androidx.compose.material.icons.automirrored.outlined.QueueMusic
import androidx.compose.material.icons.filled.WatchLater
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.outlined.LibraryAdd
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.SmartDisplay
import androidx.compose.material.icons.outlined.WatchLater
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.odest.some.R
import dev.odest.some.download.Downloads
import dev.odest.some.download.VideoToDownload
import dev.odest.some.download.toVideoToDownload
import dev.odest.some.music.LikedSongs
import dev.odest.some.music.toLikedSong
import dev.odest.some.player.LikedVideos
import dev.odest.some.player.WatchLater
import dev.odest.some.player.toKeptVideo
import dev.odest.some.ui.components.LocalVideoDownloader
import dev.odest.some.ui.components.rememberDownloadRequest
import dev.odest.some.ui.components.videoId
import dev.odest.some.ui.music.MusicViewModel
import dev.odest.some.youtube.MusicCollection
import dev.odest.some.youtube.MusicTrack
import dev.odest.some.youtube.YouTubeVideo

/**
 * The toolbar for the selected songs of a YouTube Music album, playlist or search, in the order shown:
 * downloading them as music kept in view, and in the menu liking, queueing and adding them to a
 * playlist, downloading their videos and sharing their links, as a song's own menu offers.
 *
 * @param collection The album or playlist the songs are queued from, or null for songs found apart.
 * @param tracks The songs loaded so far, selected by their video IDs.
 * @param partial Whether more songs are still to load.
 */
@Composable
internal fun TrackSelectionToolbar(
    selection: KeptSelection,
    collection: MusicCollection?,
    tracks: List<MusicTrack>,
    partial: Boolean,
) {
    val context = LocalContext.current
    // The queue actions go to the same MusicViewModel as the player.
    val player: MusicViewModel = viewModel()
    val available = remember(tracks) { tracks.mapTo(HashSet()) { it.videoId } }
    val selected = remember(tracks, selection.ids) { tracks.filter { it.videoId in selection.ids } }
    val likable = remember(selected) { selected.mapNotNull { it.toLikedSong() } }
    val likedStore = remember(context) { LikedSongs(context) }
    val liked by likedStore.items.collectAsStateWithLifecycle(initialValue = null)
    val allLiked = liked?.mapTo(HashSet()) { it.id }?.containsAll(likable.map { it.id }) == true
    val requestDownload = rememberDownloadRequest(onFinished = selection::clear)
    val downloader = LocalVideoDownloader.current
    val requestVideos = rememberDownloadRequest(onFinished = {})

    var adding by remember { mutableStateOf(false) }
    var added by remember { mutableStateOf(false) }
    if (adding) {
        AddSongsToPlaylistSheet(likable, onChanged = { added = true }) {
            adding = false
            if (added) selection.clear()
        }
    }
    SelectionToolbar(
        selection = selection,
        available = available,
        actions = listOfNotNull(
            likeAction(allLiked).takeIf { liked != null && likable.isNotEmpty() }?.let { (icon, label) ->
                LibraryAction(icon, label) { likedStore.set(likable, !allLiked) }
            },
            // The queue first, then the playlists, as in a song's menu.
            LibraryAction(Icons.AutoMirrored.Outlined.PlaylistPlay, R.string.track_play_next) {
                if (collection != null) player.playNext(selected, collection) else player.playNext(likable)
            },
            LibraryAction(Icons.AutoMirrored.Outlined.QueueMusic, R.string.track_add_to_queue) {
                if (collection != null) player.addToQueue(selected, collection) else player.addToQueue(likable)
            },
            if (likable.isEmpty()) null else LibraryAction(Icons.Outlined.LibraryAdd, R.string.playlist_add, opensPanel = true) {
                added = false
                adding = true
            },
            // Ends the selection once the downloads have started.
            LibraryAction(Icons.Outlined.SmartDisplay, R.string.track_download_video, opensPanel = true) {
                requestVideos { downloader.download(selected.map { it.toVideoToDownload() }, onStarted = selection::clear) }
            },
            LibraryAction(Icons.Outlined.Share, R.string.share) {
                context.shareLinks(selected.map { "https://music.youtube.com/watch?v=${it.videoId}" })
            },
        ),
        primary = LibraryAction(Icons.Outlined.Download, R.string.track_download_music, opensPanel = true) {
            requestDownload { selected.forEach { Downloads.downloadSong(context, it) } }
        },
        partial = partial,
    )
}

/**
 * Ends [selection] once [key], what the list shows, such as its search or filter, changes, so a
 * selection doesn't carry over to other items. It survives the page being made again, as on a
 * rotation.
 */
@Composable
internal fun ClearSelectionOnChange(selection: KeptSelection, key: String?) {
    var shownKey by rememberSaveable { mutableStateOf(key) }
    LaunchedEffect(key) {
        if (key != shownKey) {
            selection.clear()
            shownKey = key
        }
    }
}

/**
 * The toolbar for the selected videos of a YouTube playlist, channel or search, in the order shown: downloading them
 * kept in view, and in the menu liking them, saving them to watch later, adding them to a playlist,
 * downloading them as music and sharing their links, as a video's own menu offers. A live stream
 * has no file, so downloads leave it out, and is gone once it ends, so the lists only show while
 * none is selected.
 *
 * @param videos The videos loaded so far, selected by their URLs.
 * @param partial Whether more videos are still to load.
 */
@Composable
internal fun YouTubeVideoSelectionToolbar(
    selection: KeptSelection,
    videos: List<YouTubeVideo>,
    partial: Boolean,
) {
    val context = LocalContext.current
    val available = remember(videos) { videos.mapTo(HashSet()) { it.url } }
    val selected = remember(videos, selection.ids) { videos.filter { it.url in selection.ids } }
    val kept = remember(selected) { selected.map { it.toKeptVideo() } }
    val keptIds = remember(kept) { kept.mapTo(HashSet()) { it.id } }
    val anyLive = selected.any { it.isLive }
    // What can be downloaded: the videos that aren't live.
    val downloadable = remember(selected) { selected.filter { !it.isLive }.mapNotNull { video ->
        video.videoId?.let { VideoToDownload(it, video.title, video.channelName, video.thumbnailUrl) }
    } }
    val likedStore = remember(context) { LikedVideos(context) }
    val liked by likedStore.items.collectAsStateWithLifecycle(initialValue = null)
    val allLiked = liked?.mapTo(HashSet()) { it.id }?.containsAll(keptIds) == true
    val watchLaterStore = remember(context) { WatchLater(context) }
    val watchLater by watchLaterStore.items.collectAsStateWithLifecycle(initialValue = null)
    val allSaved = watchLater?.mapTo(HashSet()) { it.id }?.containsAll(keptIds) == true
    val requestDownload = rememberDownloadRequest(onFinished = selection::clear)
    val downloader = LocalVideoDownloader.current
    val requestVideos = rememberDownloadRequest(onFinished = {})

    var adding by remember { mutableStateOf(false) }
    var added by remember { mutableStateOf(false) }
    if (adding) {
        AddVideosToPlaylistSheet(kept, onChanged = { added = true }) {
            adding = false
            if (added) selection.clear()
        }
    }
    SelectionToolbar(
        selection = selection,
        available = available,
        actions = listOfNotNull(
            likeAction(allLiked).takeIf { liked != null }?.let { (icon, label) ->
                LibraryAction(icon, label) { likedStore.set(kept, !allLiked) }
            },
            when {
                anyLive || watchLater == null -> null
                allSaved -> LibraryAction(Icons.Filled.WatchLater, R.string.video_watch_later_remove) { watchLaterStore.set(kept, false) }
                else -> LibraryAction(Icons.Outlined.WatchLater, R.string.video_watch_later_add) { watchLaterStore.set(kept, true) }
            },
            if (anyLive) null else LibraryAction(Icons.Outlined.LibraryAdd, R.string.playlist_add, opensPanel = true) {
                added = false
                adding = true
            },
            // Ends the selection once the permissions it asks for are answered.
            if (downloadable.isEmpty()) null else LibraryAction(Icons.Outlined.MusicNote, R.string.track_download_music, opensPanel = true) {
                requestDownload { downloadable.forEach { Downloads.downloadSong(context, it.videoId) } }
            },
            LibraryAction(Icons.Outlined.Share, R.string.share) {
                context.shareLinks(selected.map { it.url })
            },
        ),
        primary = LibraryAction(Icons.Outlined.Download, R.string.track_download_video, opensPanel = true) {
            requestVideos { downloader.download(downloadable, onStarted = selection::clear) }
        },
        primaryEnabled = downloadable.isNotEmpty(),
        partial = partial,
    )
}
