package dev.odest.some.player

import android.content.ContentResolver
import android.content.ContentUris
import android.content.Context
import android.net.Uri
import android.provider.MediaStore
import androidx.core.net.toUri
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import dev.odest.some.library.LocalVideo
import dev.odest.some.library.MediaThumbnail
import dev.odest.some.share.parseYouTubeLink
import dev.odest.some.youtube.YouTubeVideo
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * A liked video, from YouTube or the device: enough to show it and open it again.
 *
 * @param id A YouTube video's page URL, the same however its link was written, or a file's
 *   MediaStore address.
 * @param thumbnailUrl A YouTube video's thumbnail; a file's comes from MediaStore.
 * @param mediaId A file's ID in MediaStore, for its thumbnail.
 */
@Serializable
data class LikedVideo(
    val id: String,
    val title: String,
    val channelName: String? = null,
    val channelUrl: String? = null,
    val thumbnailUrl: String? = null,
    val durationSeconds: Long? = null,
    val isLive: Boolean = false,
    val mediaId: Long = 0,
)

private val Context.likedVideosDataStore: DataStore<Preferences> by preferencesDataStore(name = "liked_videos")

/** The videos liked in Some, kept on the device in the order they were liked. */
class LikedVideos(context: Context) {

    private val store = context.applicationContext.likedVideosDataStore

    val items: Flow<List<LikedVideo>> = store.data.map(::decode)

    /** Likes [video], after the others, unless it is already liked. */
    suspend fun add(video: LikedVideo) = update { current ->
        if (current.any { it.id == video.id }) current else current + video
    }

    /** Takes the like back from the video with [id]. */
    suspend fun remove(id: String) = update { current -> current.filterNot { it.id == id } }

    /**
     * Likes [video] or takes the like back, without waiting: the change is kept even if the menu
     * or player that made it closes at once.
     */
    fun set(video: LikedVideo, liked: Boolean) {
        scope.launch { if (liked) add(video) else remove(video.id) }
    }

    private suspend fun update(transform: (List<LikedVideo>) -> List<LikedVideo>) {
        store.edit { prefs -> prefs[KEY] = json.encodeToString(transform(decode(prefs))) }
    }

    private fun decode(prefs: Preferences): List<LikedVideo> =
        prefs[KEY]?.let { json.decodeFromString<List<LikedVideo>>(it) }.orEmpty()

    private companion object {
        val KEY = stringPreferencesKey("items")
        val json = Json { ignoreUnknownKeys = true }
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    }
}

/** A YouTube video's page URL, written one way, so a video is liked once however it was linked. */
private fun likedId(url: String): String =
    parseYouTubeLink(url)?.videoId?.let { "https://www.youtube.com/watch?v=$it" } ?: url

/** A file's address, if it is one MediaStore knows; files other apps shared aren't. */
private fun Uri.mediaStoreId(): Long? =
    takeIf { it.scheme == ContentResolver.SCHEME_CONTENT && it.authority == MediaStore.AUTHORITY }
        ?.let { runCatching { ContentUris.parseId(it) }.getOrNull() }

/** The YouTube video as it is kept when liked. */
fun YouTubeVideo.toLikedVideo() = LikedVideo(
    id = likedId(url),
    title = title,
    channelName = channelName,
    channelUrl = channelUrl,
    thumbnailUrl = thumbnailUrl,
    durationSeconds = durationSeconds,
    isLive = isLive,
)

/** The video on the device as it is kept when liked. */
fun LocalVideo.toLikedVideo() = LikedVideo(
    id = uri.toString(),
    title = title,
    durationSeconds = durationMs.takeIf { it > 0 }?.div(1_000),
    mediaId = id,
)

/**
 * The video open in the player as it is kept when liked, or null for a file MediaStore doesn't
 * know. The player knows no thumbnail, so a YouTube video's is YouTube's own for its ID.
 */
fun VideoSource.toLikedVideo(title: String?, channelName: String?): LikedVideo? = when (this) {
    is VideoSource.YouTube -> LikedVideo(
        id = likedId(url),
        title = title ?: this.title.orEmpty(),
        channelName = channelName,
        thumbnailUrl = parseYouTubeLink(url)?.videoId?.let { "https://i.ytimg.com/vi/$it/hqdefault.jpg" },
        isLive = isLive,
    )
    is VideoSource.Local -> uri.mediaStoreId()?.let { mediaId ->
        LikedVideo(id = uri.toString(), title = title.orEmpty(), mediaId = mediaId)
    }
}

/** Whether the liked video is a file on the device rather than on YouTube. */
val LikedVideo.isLocal: Boolean get() = id.toUri().scheme == ContentResolver.SCHEME_CONTENT

/** What Coil loads for the liked video's thumbnail. */
val LikedVideo.thumbnail: Any?
    get() = if (isLocal) MediaThumbnail(id.toUri(), MediaThumbnail.Kind.VIDEO, mediaId) else thumbnailUrl

/** The liked video as the player opens it. */
fun LikedVideo.toSource(): VideoSource =
    if (isLocal) VideoSource.Local(id.toUri()) else VideoSource.YouTube(id, title, isLive, channelName)

/** The liked YouTube video, for its menu, or null for a file on the device. */
fun LikedVideo.toYouTubeVideo(): YouTubeVideo? = if (isLocal) {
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
        uploaded = null,
        channelUrl = channelUrl,
    )
}

/** The liked file, for its menu, or null for a YouTube video. Its size isn't kept. */
fun LikedVideo.toLocalVideo(): LocalVideo? = if (isLocal) {
    LocalVideo(id = mediaId, uri = id.toUri(), title = title, durationMs = (durationSeconds ?: 0) * 1_000, sizeBytes = 0)
} else {
    null
}
