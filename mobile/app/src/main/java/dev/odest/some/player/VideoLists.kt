package dev.odest.some.player

import android.content.ContentResolver
import android.content.ContentUris
import android.content.Context
import android.net.Uri
import android.provider.MediaStore
import androidx.core.net.toUri
import dev.odest.some.core.KeptList
import dev.odest.some.library.LocalVideo
import dev.odest.some.library.MediaThumbnail
import dev.odest.some.library.SharedLibrary
import dev.odest.some.library.toKept
import dev.odest.some.library.toKeptVideo
import dev.odest.some.library.videoId
import dev.odest.some.share.parseYouTubeLink
import dev.odest.some.youtube.YouTubeVideo
import kotlinx.coroutines.flow.Flow

/**
 * A video kept in one of the app's lists, from YouTube or the device: enough to show it and open
 * it again.
 *
 * @param id A YouTube video's page URL, the same however its link was written, or a file's
 *   MediaStore address.
 * @param thumbnailUrl A YouTube video's thumbnail; a file's comes from MediaStore.
 * @param mediaId A file's ID in MediaStore, for its thumbnail.
 */
data class KeptVideo(
    val id: String,
    val title: String,
    val channelName: String? = null,
    val channelUrl: String? = null,
    val thumbnailUrl: String? = null,
    val durationSeconds: Long? = null,
    val isLive: Boolean = false,
    val mediaId: Long = 0,
)

/** A list of videos kept on the device in the order they were added. */
sealed class VideoList(private val context: Context, private val list: KeptList) {

    val items: Flow<List<KeptVideo>> = SharedLibrary.watch(context) { videos(list).map { it.toKeptVideo() } }

    /**
     * Adds [video], after the others unless it is already in the list, or takes it out, without
     * waiting: the change is kept even if the menu or player that made it closes at once.
     */
    fun set(video: KeptVideo, inList: Boolean) = set(listOf(video), inList)

    /** Adds [videos], in their order after the others, or takes them out, as [set]. */
    fun set(videos: List<KeptVideo>, inList: Boolean) {
        SharedLibrary.change(context) {
            if (inList) keepVideos(list, videos.map { it.toKept() }) else take(listOf(list), videos.map { videoId(it.id) })
        }
    }
}

/** The videos liked in Some, from YouTube or the device. */
class LikedVideos(context: Context) : VideoList(context, KeptList.LikedVideos)

/**
 * The YouTube videos saved to watch later. They stay until taken out, even once watched. Files on
 * the device and live streams aren't saved: the one is already here, the other is gone once it ends.
 */
class WatchLater(context: Context) : VideoList(context, KeptList.WatchLater)

/** Whether [video] can be saved to watch later. */
fun canWatchLater(video: KeptVideo) = !video.isLocal && !video.isLive

/** A YouTube video's page URL, written one way, so a video is kept once however it was linked. */
private fun keptId(url: String): String =
    parseYouTubeLink(url)?.videoId?.let { "https://www.youtube.com/watch?v=$it" } ?: url

/** A file's address, if it is one MediaStore knows; files other apps shared aren't. */
private fun Uri.mediaStoreId(): Long? =
    takeIf { it.scheme == ContentResolver.SCHEME_CONTENT && it.authority == MediaStore.AUTHORITY }
        ?.let { runCatching { ContentUris.parseId(it) }.getOrNull() }

/** The YouTube video as it is kept in a list. */
fun YouTubeVideo.toKeptVideo() = KeptVideo(
    id = keptId(url),
    title = title,
    channelName = channelName,
    channelUrl = channelUrl,
    thumbnailUrl = thumbnailUrl,
    durationSeconds = durationSeconds,
    isLive = isLive,
)

/** The video on the device as it is kept in a list. */
fun LocalVideo.toKeptVideo() = KeptVideo(
    id = uri.toString(),
    title = title,
    durationSeconds = durationMs.takeIf { it > 0 }?.div(1_000),
    mediaId = id,
)

/**
 * The video open in the player as it is kept in a list, or null for a file MediaStore doesn't
 * know. The player knows no thumbnail, so a YouTube video's is YouTube's own for its ID.
 */
fun VideoSource.toKeptVideo(title: String?, channelName: String?): KeptVideo? = when (this) {
    is VideoSource.YouTube -> KeptVideo(
        id = keptId(url),
        title = title ?: this.title.orEmpty(),
        channelName = channelName,
        thumbnailUrl = parseYouTubeLink(url)?.videoId?.let { "https://i.ytimg.com/vi/$it/hqdefault.jpg" },
        isLive = isLive,
    )
    is VideoSource.Local -> uri.mediaStoreId()?.let { mediaId ->
        KeptVideo(id = uri.toString(), title = title.orEmpty(), mediaId = mediaId)
    }
}

/** Whether the kept video is a file on the device rather than on YouTube. */
val KeptVideo.isLocal: Boolean get() = id.toUri().scheme == ContentResolver.SCHEME_CONTENT

/** What Coil loads for the kept video's thumbnail. */
val KeptVideo.thumbnail: Any?
    get() = if (isLocal) MediaThumbnail(id.toUri(), MediaThumbnail.Kind.VIDEO, mediaId) else thumbnailUrl

/** The kept video as the player opens it. */
fun KeptVideo.toSource(): VideoSource =
    if (isLocal) VideoSource.Local(id.toUri()) else VideoSource.YouTube(id, title, isLive, channelName)

/** The kept YouTube video, for its menu, or null for a file on the device. */
fun KeptVideo.toYouTubeVideo(): YouTubeVideo? = if (isLocal) {
    null
} else {
    YouTubeVideo(
        url = id,
        title = title,
        channelName = channelName,
        channelAvatarUrl = null,
        thumbnailUrl = thumbnailUrl,
        isLive = isLive,
        durationSeconds = durationSeconds,
        viewCount = null,
        channelUrl = channelUrl,
    )
}

/** The kept file, for its menu, or null for a YouTube video. Its size isn't kept. */
fun KeptVideo.toLocalVideo(): LocalVideo? = if (isLocal) {
    LocalVideo(id = mediaId, uri = id.toUri(), title = title, durationMs = (durationSeconds ?: 0) * 1_000, sizeBytes = 0)
} else {
    null
}
