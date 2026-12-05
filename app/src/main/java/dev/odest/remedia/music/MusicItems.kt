package dev.odest.remedia.music

import android.content.ContentResolver
import android.content.ContentUris
import android.net.Uri
import android.os.Bundle
import androidx.core.net.toUri
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import dev.odest.remedia.library.LocalSong
import dev.odest.remedia.library.MediaThumbnail
import dev.odest.remedia.ui.components.coverSeed
import dev.odest.remedia.youtube.MusicTrack

private const val EXTRA_ALBUM_ID = "dev.odest.remedia.ALBUM_ID"
private const val EXTRA_COVER_SEED = "dev.odest.remedia.COVER_SEED"
private const val EXTRA_START_RADIO = "dev.odest.remedia.START_RADIO"

/**
 * The scheme of a YouTube Music song's URI, such as "ytmusic:dQw4w9WgXcQ". [PlaybackService] turns
 * it into the song's audio URL when the song starts loading, since those URLs expire.
 */
internal const val YOUTUBE_MUSIC_SCHEME = "ytmusic"

/** The video ID of a YouTube Music song's URI, or null for other URIs. */
internal val Uri.youTubeMusicVideoId: String?
    get() = if (scheme == YOUTUBE_MUSIC_SCHEME) schemeSpecificPart else null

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
fun MusicTrack.toMediaItem(startsRadio: Boolean = false): MediaItem {
    val uri = Uri.fromParts(YOUTUBE_MUSIC_SCHEME, videoId, null)
    return MediaItem.Builder()
        .setMediaId(uri.toString())
        .setUri(uri)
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
                .setExtras(Bundle().apply { putLong(EXTRA_COVER_SEED, coverSeed) })
                .build(),
        )
        .build()
}

/** The video ID of a YouTube Music song queued to start its radio, or null for other items. */
internal val MediaItem.radioSeed: String?
    get() = requestMetadata.mediaUri?.youTubeMusicVideoId
        ?.takeIf { requestMetadata.extras?.getBoolean(EXTRA_START_RADIO) == true }

/** The cover of a song from the device, or null for other items. */
val MediaItem.thumbnail: MediaThumbnail?
    get() {
        val uri = requestMetadata.mediaUri?.takeIf { it.scheme == ContentResolver.SCHEME_CONTENT } ?: return null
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
