package dev.odest.some.ui.player

import android.content.Intent
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.SmartDisplay
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import dev.odest.some.R
import dev.odest.some.download.Downloads
import dev.odest.some.player.PlayerAction
import dev.odest.some.share.parseYouTubeLink
import dev.odest.some.ui.components.rememberDownloadRequest

/**
 * What a player's options offer for the YouTube video at [url], as its menu in the lists does:
 * download it as a video or as music, and share its link. A live stream has no file, so it is
 * only shared. [title] names the video's download until its page is read.
 */
@Composable
internal fun rememberVideoActions(url: String, title: String?, isLive: Boolean): List<PlayerAction> {
    val context = LocalContext.current
    val requestDownload = rememberDownloadRequest(onFinished = {})
    val videoId = parseYouTubeLink(url)?.videoId?.takeIf { !isLive }
    return listOfNotNull(
        videoId?.let { id ->
            PlayerAction(Icons.Outlined.SmartDisplay, R.string.track_download_video) {
                requestDownload { Downloads.downloadVideo(context, id, title) }
            }
        },
        videoId?.let { id ->
            PlayerAction(Icons.Outlined.MusicNote, R.string.track_download_music) {
                requestDownload { Downloads.downloadSong(context, id) }
            }
        },
        PlayerAction(Icons.Outlined.Share, R.string.track_share) {
            val send = Intent(Intent.ACTION_SEND)
                .setType("text/plain")
                .putExtra(Intent.EXTRA_TEXT, url)
            context.startActivity(Intent.createChooser(send, null))
        },
    )
}
