package dev.odest.some.music

import android.content.ContentResolver
import android.content.ContentUris
import android.content.Context
import android.media.MediaMetadataRetriever
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.net.Uri
import android.os.Bundle
import androidx.core.net.toUri
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.MimeTypes
import dev.odest.some.library.LocalSong
import dev.odest.some.library.MediaThumbnail
import dev.odest.some.ui.components.coverSeed
import dev.odest.some.youtube.MusicTrack
import dev.odest.some.youtube.MusicCollection
import dev.odest.some.youtube.MusicArtistLink

private const val EXTRA_ALBUM_ID = "dev.odest.some.ALBUM_ID"
private const val EXTRA_COVER_SEED = "dev.odest.some.COVER_SEED"
private const val EXTRA_COLLECTION_TITLE = "dev.odest.some.COLLECTION_TITLE"
private const val EXTRA_COLLECTION_ID = "dev.odest.some.COLLECTION_ID"
private const val EXTRA_COLLECTION_SUBTITLE = "dev.odest.some.COLLECTION_SUBTITLE"
private const val EXTRA_COLLECTION_COVER = "dev.odest.some.COLLECTION_COVER"
private const val EXTRA_START_RADIO = "dev.odest.some.START_RADIO"
private const val EXTRA_ARTIST_IDS = "dev.odest.some.ARTIST_IDS"
private const val EXTRA_ARTIST_NAMES = "dev.odest.some.ARTIST_NAMES"

/**
 * The scheme of a YouTube Music song's URI, such as "ytmusic:dQw4w9WgXcQ". [PlaybackService] turns
 * it into the URL of the song's audio when the song starts loading, since those URLs expire.
 */
internal const val YOUTUBE_MUSIC_SCHEME = "ytmusic"

/** The video ID of a YouTube Music song's URI, or null for other URIs. */
internal val Uri.youTubeMusicVideoId: String?
    get() = if (scheme == YOUTUBE_MUSIC_SCHEME) schemeSpecificPart else null

/** Sets what is played. A YouTube Music song comes as an HLS list, which its URI alone doesn't tell the player. */
internal fun MediaItem.Builder.setPlayedUri(uri: Uri?): MediaItem.Builder =
    setUri(uri).setMimeType(if (uri?.youTubeMusicVideoId != null) MimeTypes.APPLICATION_M3U8 else null)

/** The song as a queue item for [PlaybackService]. */
fun LocalSong.toMediaItem(): MediaItem = MediaItem.Builder()
    .setMediaId(uri.toString())
    .setUri(uri)
    .setRequestMetadata(MediaItem.RequestMetadata.Builder().setMediaUri(uri).build())
    .setMediaMetadata(
        MediaMetadata.Builder()
            .setTitle(title)
            .setArtist(artist)
            .setDurationMs(durationMs)
            .setIsPlayable(true)
            .setIsBrowsable(false)
            .setExtras(Bundle().apply { putLong(EXTRA_ALBUM_ID, albumId) })
            .build(),
    )
    .build()

/**
 * The YouTube Music song as a queue item for [PlaybackService].
 *
 * @param startsRadio Whether the service follows the song with its radio when it is queued alone.
 */
fun MusicTrack.toMediaItem(startsRadio: Boolean = false, collection: MusicCollection? = null): MediaItem {
    val uri = Uri.fromParts(YOUTUBE_MUSIC_SCHEME, videoId, null)
    return MediaItem.Builder()
        .setMediaId(uri.toString())
        .setPlayedUri(uri)
        .setRequestMetadata(
            MediaItem.RequestMetadata.Builder()
                .setMediaUri(uri)
                // Request metadata, unlike the item's URI, reaches the service from a controller.
                .setExtras(if (startsRadio) Bundle().apply { putBoolean(EXTRA_START_RADIO, true) } else null)
                .build(),
        )
        .setMediaMetadata(
            MediaMetadata.Builder()
                .setTitle(title)
                .setArtist(artists)
                .setArtworkUri((artworkUrl ?: thumbnailUrl)?.toUri())
                .setDurationMs(durationSeconds?.times(1_000))
                .setIsPlayable(true)
                .setIsBrowsable(false)
                .setExtras(Bundle().apply {
                    putLong(EXTRA_COVER_SEED, coverSeed)
                    if (artistLinks.isNotEmpty()) {
                        putStringArray(EXTRA_ARTIST_IDS, artistLinks.map { it.browseId }.toTypedArray())
                        putStringArray(EXTRA_ARTIST_NAMES, artistLinks.map { it.name }.toTypedArray())
                    }
                    if (collection != null) {
                        putString(EXTRA_COLLECTION_ID, collection.playlistId)
                        putString(EXTRA_COLLECTION_TITLE, collection.title)
                        putString(EXTRA_COLLECTION_SUBTITLE, collection.subtitle)
                        putString(EXTRA_COLLECTION_COVER, collection.thumbnailUrl)
                    }
                })
                .build(),
        )
        .build()
}

/** The collection this item was queued from, when it can be reopened. */
internal val MediaItem.sourceCollection: MusicCollection?
    get() {
        val extras = mediaMetadata.extras ?: return null
        return MusicCollection(
            playlistId = extras.getString(EXTRA_COLLECTION_ID) ?: return null,
            title = extras.getString(EXTRA_COLLECTION_TITLE) ?: return null,
            subtitle = extras.getString(EXTRA_COLLECTION_SUBTITLE),
            thumbnailUrl = extras.getString(EXTRA_COLLECTION_COVER),
        )
    }

/** The artists of a YouTube Music song that have a page, or none for other items. */
internal val MediaItem.artistLinks: List<MusicArtistLink>
    get() {
        val extras = mediaMetadata.extras ?: return emptyList()
        val ids = extras.getStringArray(EXTRA_ARTIST_IDS) ?: return emptyList()
        val names = extras.getStringArray(EXTRA_ARTIST_NAMES) ?: return emptyList()
        return ids.zip(names) { id, name -> MusicArtistLink(id, name) }
    }

/**
 * The item as a liked song, or null if it can't be found again later: a file another app shared
 * is readable only while it plays, so only YouTube Music songs and the device's own songs count.
 */
fun MediaItem.toLikedSong(): LikedSong? {
    val uri = requestMetadata.mediaUri ?: return null
    val isDeviceSong = uri.scheme == ContentResolver.SCHEME_CONTENT && uri.authority == MediaStore.AUTHORITY
    if (uri.youTubeMusicVideoId == null && !isDeviceSong) return null
    return LikedSong(
        id = mediaId,
        title = mediaMetadata.title?.toString().orEmpty(),
        artist = mediaMetadata.artist?.toString(),
        artworkUrl = mediaMetadata.artworkUri?.toString(),
        durationMs = mediaMetadata.durationMs,
        albumId = mediaMetadata.extras?.getLong(EXTRA_ALBUM_ID) ?: 0,
        artistLinks = artistLinks,
    )
}

/** The YouTube Music song as it is kept when liked. */
fun MusicTrack.toLikedSong(): LikedSong? = toMediaItem().toLikedSong()

/** The song from the device as it is kept when liked. */
fun LocalSong.toLikedSong(): LikedSong? = toMediaItem().toLikedSong()

/** A liked YouTube Music song as the song it was, or null for a song from the device. */
fun LikedSong.toTrack(): MusicTrack? {
    val videoId = id.toUri().youTubeMusicVideoId ?: return null
    return MusicTrack(
        videoId = videoId,
        title = title,
        artists = artist,
        album = null,
        thumbnailUrl = artworkUrl,
        artworkUrl = artworkUrl,
        durationSeconds = durationMs?.div(1_000),
        artistLinks = artistLinks,
    )
}

/** A liked song from the device as the file it was, or null for a YouTube Music song. */
fun LikedSong.toLocalSong(): LocalSong? {
    val uri = id.toUri().takeIf { it.scheme == ContentResolver.SCHEME_CONTENT } ?: return null
    return LocalSong(
        id = ContentUris.parseId(uri),
        uri = uri,
        title = title,
        artist = artist,
        albumId = albumId,
        durationMs = durationMs ?: 0,
    )
}

/** The liked song as a queue item, as it would be queued from where it was liked. */
fun LikedSong.toMediaItem(): MediaItem? = toTrack()?.toMediaItem() ?: toLocalSong()?.toMediaItem()

/** The video ID of a YouTube Music song queued to start its radio, or null for other items. */
internal val MediaItem.radioSeed: String?
    get() = requestMetadata.mediaUri?.youTubeMusicVideoId
        ?.takeIf { requestMetadata.extras?.getBoolean(EXTRA_START_RADIO) == true }

/**
 * A music file another app shared, as a queue item for [PlaybackService], named by its own tags
 * or else its file name. Reads the file, so call it off the main thread.
 */
fun audioFileMediaItem(context: Context, uri: Uri): MediaItem {
    val (title, artist) = try {
        MediaMetadataRetriever().run {
            try {
                setDataSource(context, uri)
                extractMetadata(MediaMetadataRetriever.METADATA_KEY_TITLE) to
                    extractMetadata(MediaMetadataRetriever.METADATA_KEY_ARTIST)
            } finally {
                release()
            }
        }
    } catch (_: RuntimeException) {
        // Unreadable tags leave the file name.
        null to null
    }
    return MediaItem.Builder()
        .setMediaId(uri.toString())
        .setUri(uri)
        .setRequestMetadata(MediaItem.RequestMetadata.Builder().setMediaUri(uri).build())
        .setMediaMetadata(
            MediaMetadata.Builder()
                .setTitle(title ?: context.contentResolver.displayName(uri))
                .setArtist(artist)
                .setIsPlayable(true)
                .setIsBrowsable(false)
                .build(),
        )
        .build()
}

/** The file name of [uri] without its extension, or null if the provider doesn't report one. */
private fun ContentResolver.displayName(uri: Uri): String? = runCatching {
    query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
        if (cursor.moveToFirst()) cursor.getString(0)?.substringBeforeLast('.') else null
    }
}.getOrNull()

/**
 * The cover of a song from the device, or null for other items. Only MediaStore keeps covers;
 * files shared from other apps' providers have none there.
 */
val MediaItem.thumbnail: MediaThumbnail?
    get() {
        val uri = requestMetadata.mediaUri
            ?.takeIf { it.scheme == ContentResolver.SCHEME_CONTENT && it.authority == MediaStore.AUTHORITY }
            ?: return null
        return MediaThumbnail(
            uri = uri,
            kind = MediaThumbnail.Kind.SONG,
            id = ContentUris.parseId(uri),
            albumId = mediaMetadata.extras?.getLong(EXTRA_ALBUM_ID) ?: 0,
        )
    }

/** What to load the item's cover from, for Coil: the device's thumbnail or the artwork URL. */
val MediaItem.cover: Any?
    get() = thumbnail ?: mediaMetadata.artworkUri

/** The seed of the item's cover shape, the same one the song has in the lists. */
val MediaItem.coverSeed: Long
    get() = thumbnail?.id ?: mediaMetadata.extras?.getLong(EXTRA_COVER_SEED) ?: 0L
