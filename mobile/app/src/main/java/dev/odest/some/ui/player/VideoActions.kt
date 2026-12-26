package dev.odest.some.ui.player

import android.content.Intent
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.LibraryAdd
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.SmartDisplay
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import dev.odest.some.R
import dev.odest.some.download.Downloads
import dev.odest.some.download.VideoToDownload
import dev.odest.some.player.KeptVideo
import dev.odest.some.player.PlayerAction
import dev.odest.some.player.canWatchLater
import dev.odest.some.share.parseYouTubeLink
import dev.odest.some.ui.components.DownloadQualityPanel
import dev.odest.some.ui.components.LocalVideoDownloader
import dev.odest.some.ui.components.ToggleState
import dev.odest.some.ui.components.rememberDownloadRequest
import dev.odest.some.ui.components.rememberVideoLike
import dev.odest.some.ui.components.rememberWatchLater
import dev.odest.some.ui.library.VideoPlaylistPanel

/**
 * What a player's options offer for the YouTube video at [url], as its menu in the lists does:
 * like it, save it to watch later, add it to a playlist, download it as a video or as music, and share
 * its link. A live stream has no file and is gone once it ends, so it is only liked and shared. [title] names the
 * video's download until its page is read.
 *
 * @param kept The video as it is kept in the lists.
 */
@Composable
internal fun rememberVideoActions(url: String, title: String?, isLive: Boolean, kept: KeptVideo?): List<PlayerAction> {
    val context = LocalContext.current
    val requestDownload = rememberDownloadRequest(onFinished = {})
    // Asked for in the options' place, as the player's other choices are.
    val asksQuality = LocalVideoDownloader.current.asks
    val videoId = parseYouTubeLink(url)?.videoId?.takeIf { !isLive }
    return listOfNotNull(
        rememberLikeAction(kept),
        rememberWatchLaterAction(kept),
        kept?.takeIf { !isLive }?.let(::playlistAction),
        videoId?.let { id ->
            val video = VideoToDownload(id, title)
            PlayerAction(
                icon = Icons.Outlined.SmartDisplay,
                label = R.string.track_download_video,
                panel = if (asksQuality) {
                    { close ->
                        DownloadQualityPanel(
                            video = video,
                            onDownload = { lines -> requestDownload { Downloads.downloadVideo(context, video, lines) } },
                            close = close,
                        )
                    }
                } else {
                    null
                },
            ) {
                requestDownload { Downloads.downloadVideo(context, video) }
            }
        },
        videoId?.let { id ->
            PlayerAction(Icons.Outlined.MusicNote, R.string.track_download_music) {
                requestDownload { Downloads.downloadSong(context, id) }
            }
        },
        PlayerAction(Icons.Outlined.Share, R.string.share) {
            val send = Intent(Intent.ACTION_SEND)
                .setType("text/plain")
                .putExtra(Intent.EXTRA_TEXT, url)
            context.startActivity(Intent.createChooser(send, null))
        },
    )
}

/** Likes [video] or takes the like back, or null for a video that can't be liked. */
@Composable
internal fun rememberLikeAction(video: KeptVideo?): PlayerAction? =
    rememberVideoLike(video).takeIf { video != null }?.toAction()

/** Saves [video] to watch later or takes it out, or null for a video that can't be saved. */
@Composable
private fun rememberWatchLaterAction(video: KeptVideo?): PlayerAction? {
    val saved = video?.takeIf(::canWatchLater)
    return rememberWatchLater(saved).takeIf { saved != null }?.toAction()
}

/** Adds [video] to one of the video playlists, or to a new one, in a panel of its own. */
internal fun playlistAction(video: KeptVideo) =
    PlayerAction(Icons.Outlined.LibraryAdd, R.string.playlist_add, panel = { close ->
        VideoPlaylistPanel(video, close)
    })

private fun ToggleState.toAction() = PlayerAction(icon, label) { toggle() }
