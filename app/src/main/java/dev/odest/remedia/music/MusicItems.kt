package dev.odest.remedia.music

import android.content.ContentUris
import android.os.Bundle
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import dev.odest.remedia.library.LocalSong
import dev.odest.remedia.library.MediaThumbnail

private const val EXTRA_ALBUM_ID = "dev.odest.remedia.ALBUM_ID"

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

/** The cover of a song queued with [toMediaItem], or null for other items. */
val MediaItem.thumbnail: MediaThumbnail?
    get() {
        val uri = requestMetadata.mediaUri ?: return null
        return MediaThumbnail(
            uri = uri,
            kind = MediaThumbnail.Kind.SONG,
            id = ContentUris.parseId(uri),
            albumId = mediaMetadata.extras?.getLong(EXTRA_ALBUM_ID) ?: 0,
        )
    }
