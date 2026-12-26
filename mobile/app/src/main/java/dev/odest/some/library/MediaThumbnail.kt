package dev.odest.some.library

import android.content.ContentUris
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import android.util.Size
import androidx.compose.runtime.mutableStateMapOf
import androidx.core.net.toUri
import coil3.ImageLoader
import coil3.asImage
import coil3.decode.DataSource
import coil3.fetch.FetchResult
import coil3.fetch.Fetcher
import coil3.fetch.ImageFetchResult
import coil3.key.Keyer
import coil3.request.Options
import coil3.size.pxOrElse
import java.io.IOException

/**
 * The thumbnail MediaStore keeps for a video (a frame) or a song (its album cover). Pass it to
 * Coil as the image model; [MediaThumbnailFetcher] loads it.
 *
 * @param revision Tells the cover a song has now from the one it had before; see [CoverRevisions].
 */
data class MediaThumbnail(
    val uri: Uri,
    val kind: Kind,
    val id: Long,
    val albumId: Long = 0,
    val revision: Int = if (kind == Kind.SONG) CoverRevisions.of(id) else 0,
) {
    enum class Kind { VIDEO, SONG }
}

/** How often the covers of songs have changed since the app started, so what shows one loads it anew. */
internal object CoverRevisions {
    private val revisions = mutableStateMapOf<Long, Int>()

    fun of(songId: Long): Int = revisions[songId] ?: 0

    /** The cover of the song with [songId] is another one from now on. */
    fun changed(songId: Long) {
        revisions[songId] = of(songId) + 1
    }
}

/**
 * Loads a [MediaThumbnail] through MediaStore, which caches thumbnails, instead of decoding the
 * media file. Coil can't decode video files on its own.
 */
class MediaThumbnailFetcher(private val data: MediaThumbnail, private val options: Options) : Fetcher {

    override suspend fun fetch(): FetchResult {
        val resolver = options.context.contentResolver
        val width = options.size.width.pxOrElse { DEFAULT_SIZE_PX }
        val height = options.size.height.pxOrElse { DEFAULT_SIZE_PX }

        val bitmap = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            resolver.loadThumbnail(data.uri, Size(width, height), null)
        } else {
            @Suppress("DEPRECATION")
            when (data.kind) {
                MediaThumbnail.Kind.VIDEO -> MediaStore.Video.Thumbnails.getThumbnail(
                    resolver,
                    data.id,
                    MediaStore.Video.Thumbnails.MINI_KIND,
                    null,
                )
                MediaThumbnail.Kind.SONG -> resolver
                    .openInputStream(ContentUris.withAppendedId(ALBUM_ART, data.albumId))
                    ?.use(BitmapFactory::decodeStream)
            }
        } ?: throw IOException("No thumbnail for ${data.uri}")

        return ImageFetchResult(image = bitmap.asImage(), isSampled = true, dataSource = DataSource.DISK)
    }

    class Factory : Fetcher.Factory<MediaThumbnail> {
        override fun create(data: MediaThumbnail, options: Options, imageLoader: ImageLoader) =
            MediaThumbnailFetcher(data, options)
    }

    /** Lets Coil keep loaded thumbnails in its memory cache. */
    class Key : Keyer<MediaThumbnail> {
        override fun key(data: MediaThumbnail, options: Options) =
            if (data.revision == 0) data.uri.toString() else "${data.uri}#${data.revision}"
    }

    private companion object {
        const val DEFAULT_SIZE_PX = 512
        val ALBUM_ART = "content://media/external/audio/albumart".toUri()
    }
}
