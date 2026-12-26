package dev.odest.some.library

import android.content.ContentResolver
import android.content.ContentUris
import android.content.Context
import android.net.Uri
import androidx.core.net.toUri
import dev.odest.some.core.Collection
import dev.odest.some.core.DeviceSync
import dev.odest.some.core.KeptClip
import dev.odest.some.core.KeptSong
import dev.odest.some.core.Link
import dev.odest.some.core.Nearby
import dev.odest.some.core.Playlist
import dev.odest.some.core.Song
import dev.odest.some.core.UserLibrary
import dev.odest.some.core.Video
import dev.odest.some.music.LikedSong
import dev.odest.some.music.YOUTUBE_MUSIC_SCHEME
import dev.odest.some.player.KeptVideo
import dev.odest.some.player.isLocal
import dev.odest.some.share.parseYouTubeLink
import dev.odest.some.youtube.MusicArtistLink
import dev.odest.some.youtube.SavedCollection
import dev.odest.some.youtube.SavedKind
import dev.odest.some.youtube.YouTube
import dev.odest.some.youtube.YouTubeMusic
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

/**
 * What the user keeps, in the database both of Some's apps have: likes, playlists, subscriptions,
 * and the like. Its calls wait for the disk, so they are made on threads for that.
 */
internal object SharedLibrary {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    /** Changes happen one after the other, in the order they were asked for. */
    private val changes = Dispatchers.IO.limitedParallelism(1)

    private var opened: UserLibrary? = null

    /** How often the lists were changed, by this phone or another device. */
    private val revision = MutableStateFlow(0L)

    private fun of(context: Context): UserLibrary = synchronized(this) {
        opened ?: UserLibrary(File(context.applicationContext.filesDir, "library.db").path).also { library ->
            opened = library
            scope.launch {
                while (true) revision.value = library.changedAfter(revision.value) ?: break
            }
        }
    }

    /** Keeps the library the same on the user's devices that are among those of [nearby]. */
    fun syncOver(context: Context, nearby: Nearby): DeviceSync = DeviceSync(of(context), nearby)

    /** What [read] finds, now and whenever that is something else. */
    fun <T> watch(context: Context, read: UserLibrary.() -> T): Flow<T> =
        revision.map { of(context).read() }.distinctUntilChanged().flowOn(Dispatchers.IO)

    /** Makes [change] without waiting: it is kept even if the menu or screen that made it closes at once. */
    fun change(context: Context, change: UserLibrary.() -> Unit): Job = scope.launch(changes) { of(context).change() }

    /** What [question] finds once the changes before it are made. */
    suspend fun <T> ask(context: Context, question: UserLibrary.() -> T): T =
        withContext(changes) { of(context).question() }
}

/** The ID a song has in the library: its video's on YouTube Music, or a file's address. */
internal fun songId(id: String): String = id.removePrefix("$YOUTUBE_MUSIC_SCHEME:")

/** The ID a video has in the library: YouTube's, or a file's address. */
internal fun videoId(id: String): String = parseYouTubeLink(id)?.videoId ?: id

/** The ID a saved collection has in the library, which is YouTube's. */
internal fun collectionId(kind: SavedKind, id: String): String = when (kind) {
    SavedKind.MUSIC -> id
    SavedKind.VIDEO -> id.toUri().getQueryParameter("list") ?: id
}

internal fun LikedSong.toKept(): KeptSong {
    val songId = songId(id)
    val onPhone = songId == id
    return KeptSong(
        song = Song(
            id = songId,
            title = title,
            artists = links(artist.orEmpty(), artistLinks),
            album = null,
            // MediaStore finds a file's cover by its album.
            cover = if (onPhone) albumId.toString() else artworkUrl,
            seconds = durationMs?.div(1_000),
        ),
        onPhone = onPhone,
    )
}

internal fun KeptSong.toLikedSong() = LikedSong(
    id = if (onPhone) song.id else "$YOUTUBE_MUSIC_SCHEME:${song.id}",
    title = song.title,
    artist = song.artists.joinToString(ARTISTS_APART) { it.name }.ifEmpty { null },
    artworkUrl = if (onPhone) null else song.cover?.let(YouTubeMusic::largeCover),
    durationMs = song.seconds?.times(1_000),
    albumId = if (onPhone) song.cover?.toLongOrNull() ?: 0 else 0,
    artistLinks = song.artists.toArtistLinks(),
)

internal fun KeptVideo.toKept() = KeptClip(
    video = Video(
        id = videoId(id),
        title = title,
        channel = channelName,
        channelId = channelUrl?.let(YouTube::idOfChannel),
        avatar = null,
        thumbnail = thumbnailUrl,
        live = isLive,
        seconds = durationSeconds,
        views = null,
        published = null,
    ),
    onPhone = isLocal,
)

internal fun KeptClip.toKeptVideo() = KeptVideo(
    id = if (onPhone) video.id else YouTube.videoUrl(video.id),
    title = video.title,
    channelName = video.channel,
    channelUrl = video.channelId?.let(YouTube::channelUrl),
    thumbnailUrl = video.thumbnail,
    durationSeconds = video.seconds,
    isLive = video.live,
    mediaId = if (onPhone) video.id.toUri().mediaId() else 0,
)

/** The music collection as the library keeps it. */
internal fun SavedCollection.toCollection() = Collection(
    id = id,
    title = title,
    details = subtitle,
    cover = thumbnailUrl,
    artists = artistLinks.map { Link(it.browseId, it.name) },
    // The library tells it by the ID.
    album = false,
)

internal fun Collection.toSaved() = SavedCollection(
    kind = SavedKind.MUSIC,
    id = id,
    title = title,
    subtitle = details,
    thumbnailUrl = cover?.let(YouTubeMusic::largeCover),
    artistLinks = artists.toArtistLinks(),
)

/** The video playlist as the library keeps it. */
internal fun SavedCollection.toPlaylist() = Playlist(
    id = collectionId(kind, id),
    title = title,
    thumbnail = thumbnailUrl,
    square = squareThumbnail,
    channel = subtitle,
    channelId = channelUrl?.let(YouTube::idOfChannel),
    avatar = null,
    videos = videoCount,
    // A mix is opened from the video it was made of.
    mix = id.toUri().getQueryParameter("v") != null,
)

internal fun Playlist.toSaved() = SavedCollection(
    kind = SavedKind.VIDEO,
    id = YouTube.playlistUrl(this),
    title = title,
    subtitle = channel,
    thumbnailUrl = thumbnail,
    videoCount = videos,
    squareThumbnail = square,
    channelUrl = channelId?.let(YouTube::channelUrl),
)

private const val ARTISTS_APART = ", "

/** The artists named in [line], with the pages that some of them have among [pages]. */
private fun links(line: String, pages: List<MusicArtistLink>): List<Link> = buildList {
    var rest = line
    while (rest.isNotEmpty()) {
        // A name can have a comma itself.
        val page = pages.firstOrNull { rest == it.name || rest.startsWith(it.name + ARTISTS_APART) }
        val name = page?.name ?: rest.substringBefore(ARTISTS_APART)
        add(Link(page?.browseId, name))
        rest = rest.removePrefix(name).removePrefix(ARTISTS_APART)
    }
}

/** Those of the artists that have a page, once each. */
private fun List<Link>.toArtistLinks(): List<MusicArtistLink> =
    mapNotNull { link -> link.id?.let { MusicArtistLink(it, link.name) } }.distinctBy { it.browseId }

private fun Uri.mediaId(): Long =
    takeIf { it.scheme == ContentResolver.SCHEME_CONTENT }?.let { runCatching { ContentUris.parseId(it) }.getOrNull() } ?: 0
