package dev.odest.some.ui.library

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.PlaylistPlay
import androidx.compose.material.icons.automirrored.outlined.QueueMusic
import androidx.compose.material.icons.filled.WatchLater
import androidx.compose.material.icons.outlined.LibraryAdd
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.RemoveCircleOutline
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.SmartDisplay
import androidx.compose.material.icons.outlined.WatchLater
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.core.net.toUri
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.odest.some.R
import dev.odest.some.download.Downloads
import dev.odest.some.download.VideoToDownload
import dev.odest.some.music.LikedSong
import dev.odest.some.music.LikedSongs
import dev.odest.some.music.toLocalSong
import dev.odest.some.music.toTrack
import dev.odest.some.player.KeptVideo
import dev.odest.some.player.LikedVideos
import dev.odest.some.player.WatchLater
import dev.odest.some.player.canWatchLater
import dev.odest.some.player.isLocal
import dev.odest.some.share.parseYouTubeLink
import dev.odest.some.ui.components.LocalVideoDownloader
import dev.odest.some.ui.components.rememberDownloadRequest
import dev.odest.some.ui.home.MenuCollection
import dev.odest.some.ui.home.link
import dev.odest.some.youtube.SavedCollection
import dev.odest.some.ui.music.MusicViewModel

/**
 * The toolbar for the selected songs of a page of kept [songs], in the order shown, or null until
 * they have been read. YouTube Music songs and the device's own share these pages, so only what
 * can be done with every selected song shows: liking them, queueing them and adding them to a
 * playlist always, downloading once they are all from YouTube Music, and sharing once they are
 * all of one kind.
 *
 * @param primary The action kept in view for the selected songs, such as taking them out of the list.
 * @param destructive Whether [primary] can't be undone.
 * @param showLike Whether liking shows, which the liked songs' own page leaves to [primary].
 */
@Composable
internal fun KeptSongSelectionToolbar(
    selection: KeptSelection,
    songs: List<LikedSong>?,
    primary: (List<LikedSong>) -> LibraryAction,
    destructive: Boolean = false,
    showLike: Boolean = true,
) {
    val context = LocalContext.current
    // The queue actions go to the same MusicViewModel as the player.
    val player: MusicViewModel = viewModel()
    val available = remember(songs) { songs?.mapTo(HashSet()) { it.id } }
    // In the list's order, which the queue keeps.
    val selected = remember(songs, selection.ids) { songs.orEmpty().filter { it.id in selection.ids } }
    val tracks = remember(selected) { selected.mapAll { it.toTrack() } }
    val files = remember(selected) { selected.mapAll { it.toLocalSong() } }
    val likedStore = remember(context) { LikedSongs(context) }
    val liked by likedStore.items.collectAsStateWithLifecycle(initialValue = null)
    val allLiked = liked?.mapTo(HashSet()) { it.id }?.containsAll(selection.ids) == true
    val requestDownload = rememberDownloadRequest(onFinished = selection::clear)

    var adding by remember { mutableStateOf(false) }
    var added by remember { mutableStateOf(false) }
    if (adding) {
        AddSongsToPlaylistSheet(selected, onChanged = { added = true }) {
            adding = false
            if (added) selection.clear()
        }
    }
    SelectionToolbar(
        selection = selection,
        available = available,
        actions = listOfNotNull(
            likeAction(allLiked).takeIf { showLike && liked != null }?.let { (icon, label) ->
                LibraryAction(icon, label) { likedStore.set(selected, !allLiked) }
            },
            // The queue first, then the playlists, as in a song's menu.
            LibraryAction(Icons.AutoMirrored.Outlined.PlaylistPlay, R.string.track_play_next) { player.playNext(selected) },
            LibraryAction(Icons.AutoMirrored.Outlined.QueueMusic, R.string.track_add_to_queue) { player.addToQueue(selected) },
            LibraryAction(Icons.Outlined.LibraryAdd, R.string.playlist_add, opensPanel = true) {
                added = false
                adding = true
            },
            // Ends the selection once the permissions it asks for are answered.
            tracks?.let {
                LibraryAction(Icons.Outlined.MusicNote, R.string.track_download_music, opensPanel = true) {
                    requestDownload { tracks.forEach { Downloads.downloadSong(context, it) } }
                }
            },
            when {
                tracks != null -> LibraryAction(Icons.Outlined.Share, R.string.share) {
                    context.shareLinks(tracks.map { "https://music.youtube.com/watch?v=${it.videoId}" })
                }
                files != null -> LibraryAction(Icons.Outlined.Share, R.string.share) {
                    context.shareFiles(files.map { MediaFile(it.uri, it.title) }, "audio/*")
                }
                else -> null
            },
        ),
        primary = primary(selected),
        destructive = destructive,
    )
}

/**
 * The toolbar for the selected videos of a page of kept [videos], or null until they have been
 * read. YouTube videos and the device's own share these pages, so only what can be done with every
 * selected video shows: liking them always, saving them to watch later and downloading them once
 * they are all YouTube videos that aren't live, adding them to a playlist once none is live, and
 * sharing once they are all of one kind.
 *
 * @param primary The action kept in view for the selected videos, such as taking them out of the list.
 * @param showLike Whether liking shows, which the liked videos' own page leaves to [primary].
 * @param showWatchLater Whether saving to watch later shows, which that list's own page leaves to [primary].
 */
@Composable
internal fun KeptVideoSelectionToolbar(
    selection: KeptSelection,
    videos: List<KeptVideo>?,
    primary: (List<KeptVideo>) -> LibraryAction,
    showLike: Boolean = true,
    showWatchLater: Boolean = true,
) {
    val context = LocalContext.current
    val available = remember(videos) { videos?.mapTo(HashSet()) { it.id } }
    val selected = remember(videos, selection.ids) { videos.orEmpty().filter { it.id in selection.ids } }
    val anyLive = selected.any { it.isLive }
    // The YouTube IDs, or null once a file from the device or a live stream is among them.
    val youTubeIds = remember(selected) { selected.mapAll { video -> parseYouTubeLink(video.id)?.videoId?.takeIf { !video.isLive } } }
    val likedStore = remember(context) { LikedVideos(context) }
    val liked by likedStore.items.collectAsStateWithLifecycle(initialValue = null)
    val allLiked = liked.containsAll(selection.ids)
    val watchLaterStore = remember(context) { WatchLater(context) }
    val watchLater by watchLaterStore.items.collectAsStateWithLifecycle(initialValue = null)
    val allSaved = watchLater.containsAll(selection.ids)
    val downloader = LocalVideoDownloader.current
    val requestDownload = rememberDownloadRequest(onFinished = {})

    var adding by remember { mutableStateOf(false) }
    var added by remember { mutableStateOf(false) }
    if (adding) {
        AddVideosToPlaylistSheet(selected, onChanged = { added = true }) {
            adding = false
            if (added) selection.clear()
        }
    }
    SelectionToolbar(
        selection = selection,
        available = available,
        actions = listOfNotNull(
            likeAction(allLiked).takeIf { showLike && liked != null }?.let { (icon, label) ->
                LibraryAction(icon, label) { likedStore.set(selected, !allLiked) }
            },
            if (showWatchLater && watchLater != null && selected.all(::canWatchLater)) {
                if (allSaved) {
                    LibraryAction(Icons.Filled.WatchLater, R.string.video_watch_later_remove) { watchLaterStore.set(selected, false) }
                } else {
                    LibraryAction(Icons.Outlined.WatchLater, R.string.video_watch_later_add) { watchLaterStore.set(selected, true) }
                }
            } else {
                null
            },
            // A live stream is gone once it ends.
            if (anyLive) null else LibraryAction(Icons.Outlined.LibraryAdd, R.string.playlist_add, opensPanel = true) {
                added = false
                adding = true
            },
            // Ends the selection once the downloads have started.
            youTubeIds?.let { ids ->
                LibraryAction(Icons.Outlined.SmartDisplay, R.string.track_download_video, opensPanel = true) {
                    requestDownload {
                        val wanted = ids.zip(selected) { id, video ->
                            VideoToDownload(id, video.title, video.channelName, video.thumbnailUrl)
                        }
                        downloader.download(wanted, onStarted = selection::clear)
                    }
                }
            },
            when {
                selected.none { it.isLocal } -> LibraryAction(Icons.Outlined.Share, R.string.share) {
                    context.shareLinks(selected.map { it.id })
                }
                selected.all { it.isLocal } -> LibraryAction(Icons.Outlined.Share, R.string.share) {
                    context.shareFiles(selected.map { MediaFile(it.id.toUri(), it.title) }, "video/*")
                }
                else -> null
            },
        ),
        primary = primary(selected),
    )
}

/**
 * The toolbar for the selected collections of the saved [items] shown all at once: taking them out
 * of the saved ones through [onRemove], and sharing their links.
 */
@Composable
internal fun SavedSelectionToolbar(
    selection: KeptSelection,
    items: List<SavedCollection>,
    onRemove: (List<SavedCollection>) -> Unit,
) {
    val context = LocalContext.current
    val available = remember(items) { items.mapTo(HashSet()) { it.id } }
    val selected = remember(items, selection.ids) { items.filter { it.id in selection.ids } }
    SelectionToolbar(
        selection = selection,
        available = available,
        actions = listOf(
            LibraryAction(Icons.Outlined.Share, R.string.share) {
                context.shareLinks(selected.map { MenuCollection.of(it).link })
            },
        ),
        primary = ListRemoval(R.string.collection_unsave, onRemove).action(selected),
    )
}

/** Whether the list, once it has been read, holds every one of [ids]. */
private fun List<KeptVideo>?.containsAll(ids: Set<String>) =
    this != null && mapTo(HashSet()) { it.id }.containsAll(ids)

/** Every item transformed, or null if any of them can't be. */
private inline fun <T, R : Any> List<T>.mapAll(transform: (T) -> R?): List<R>? =
    map { transform(it) ?: return null }

/**
 * How a page of kept items takes selected ones out of its list, as its toolbar's primary action:
 * their like, their save to watch later or their place in a playlist, which can be given back, so
 * it doesn't ask first.
 */
internal class ListRemoval<T>(@param:StringRes val label: Int, val remove: (List<T>) -> Unit)

/** The action taking [items] out of the list. */
internal fun <T> ListRemoval<T>.action(items: List<T>) =
    LibraryAction(Icons.Outlined.RemoveCircleOutline, label) { remove(items) }
