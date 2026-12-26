package dev.odest.some.library

import android.Manifest
import android.content.ContentResolver
import android.content.ContentUris
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.text.Collator

/** A video file on the device. */
data class LocalVideo(
    val id: Long,
    val uri: Uri,
    val title: String,
    val durationMs: Long,
    val sizeBytes: Long,
    /** When the file was added to the device, in seconds since the epoch, or 0 if unknown. */
    val dateAdded: Long = 0,
    /** What the file is called, with its ending, or null if unknown. */
    val fileName: String? = null,
) {
    val thumbnail: MediaThumbnail get() = MediaThumbnail(uri, MediaThumbnail.Kind.VIDEO, id)
}

/** A music file on the device. */
data class LocalSong(
    val id: Long,
    val uri: Uri,
    val title: String,
    val artist: String?,
    val albumId: Long,
    val durationMs: Long,
    /** When the file was added to the device, in seconds since the epoch, or 0 if unknown. */
    val dateAdded: Long = 0,
    /** The album's name from the file's tags, or null if it has none. */
    val album: String? = null,
    /** The folder the file is in, such as "Music/Album/", or null if unknown. */
    val folder: String? = null,
    /** What the file is called, with its ending, or null if unknown. */
    val fileName: String? = null,
) {
    /** The album cover, which may not exist. */
    val thumbnail: MediaThumbnail get() = MediaThumbnail(uri, MediaThumbnail.Kind.SONG, id, albumId)
}

/** Reads the videos and music on the device from MediaStore. */
object LocalMedia {

    /** The permission needed to read videos. */
    val videoPermission: String =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) Manifest.permission.READ_MEDIA_VIDEO
        else Manifest.permission.READ_EXTERNAL_STORAGE

    /** The permission needed to read music. */
    val musicPermission: String =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) Manifest.permission.READ_MEDIA_AUDIO
        else Manifest.permission.READ_EXTERNAL_STORAGE

    internal val videoCollection: Uri =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL)
        else MediaStore.Video.Media.EXTERNAL_CONTENT_URI

    internal val audioCollection: Uri =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) MediaStore.Audio.Media.getContentUri(MediaStore.VOLUME_EXTERNAL)
        else MediaStore.Audio.Media.EXTERNAL_CONTENT_URI

    /**
     * Where a song's folder is read from: its path in the volume from Android 10, before that the
     * whole file path, whose last part is the file's own name.
     */
    private val FolderColumn: String =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) MediaStore.Audio.Media.RELATIVE_PATH
        else @Suppress("DEPRECATION") MediaStore.Audio.Media.DATA

    /** The folder from [FolderColumn]'s value, ending in a slash, or null if there is none. */
    private fun folderOf(value: String): String? {
        val path = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) value else value.substringBeforeLast('/', "")
        return path.trimEnd('/').takeIf { it.isNotEmpty() }?.let { "$it/" }
    }

    /** All videos, newest first. */
    suspend fun videos(resolver: ContentResolver): List<LocalVideo> = withContext(Dispatchers.IO) {
        val projection = arrayOf(
            MediaStore.Video.Media._ID,
            MediaStore.Video.Media.DISPLAY_NAME,
            MediaStore.Video.VideoColumns.DURATION,
            MediaStore.Video.Media.SIZE,
            MediaStore.Video.Media.DATE_ADDED,
        )
        val sortOrder = "${MediaStore.Video.Media.DATE_ADDED} DESC"
        val selection = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            "${MediaStore.MediaColumns.IS_PENDING} = 0"
        } else null
        resolver.query(videoCollection, projection, selection, null, sortOrder)?.use { cursor ->
            val idColumn = cursor.getColumnIndexOrThrow(MediaStore.Video.Media._ID)
            val nameColumn = cursor.getColumnIndexOrThrow(MediaStore.Video.Media.DISPLAY_NAME)
            val durationColumn = cursor.getColumnIndexOrThrow(MediaStore.Video.VideoColumns.DURATION)
            val sizeColumn = cursor.getColumnIndexOrThrow(MediaStore.Video.Media.SIZE)
            val dateColumn = cursor.getColumnIndexOrThrow(MediaStore.Video.Media.DATE_ADDED)
            buildList(cursor.count) {
                while (cursor.moveToNext()) {
                    val id = cursor.getLong(idColumn)
                    val name = cursor.getString(nameColumn)
                    add(
                        LocalVideo(
                            id = id,
                            uri = ContentUris.withAppendedId(videoCollection, id),
                            title = name?.substringBeforeLast('.').orEmpty(),
                            durationMs = cursor.getLong(durationColumn),
                            sizeBytes = cursor.getLong(sizeColumn),
                            dateAdded = cursor.getLong(dateColumn),
                            fileName = name,
                        ),
                    )
                }
            }
        }.orEmpty()
    }

    /** All music, by title in the device's language order. */
    suspend fun music(resolver: ContentResolver): List<LocalSong> = withContext(Dispatchers.IO) {
        val selection = "${MediaStore.Audio.Media.IS_MUSIC} != 0" +
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) " AND ${MediaStore.MediaColumns.IS_PENDING} = 0" else ""
        val collator = Collator.getInstance()
        songs(resolver, selection).sortedWith { a, b -> collator.compare(a.title, b.title) }
    }

    /** The song with [id], or null if it is gone or can't be read. */
    suspend fun song(resolver: ContentResolver, id: Long): LocalSong? = withContext(Dispatchers.IO) {
        songs(resolver, "${MediaStore.Audio.Media._ID} = $id").firstOrNull()
    }

    private fun songs(resolver: ContentResolver, selection: String): List<LocalSong> {
        val projection = arrayOf(
            MediaStore.Audio.Media._ID,
            MediaStore.Audio.Media.TITLE,
            MediaStore.Audio.Media.ARTIST,
            MediaStore.Audio.Media.ALBUM_ID,
            MediaStore.Audio.AudioColumns.DURATION,
            MediaStore.Audio.Media.DATE_ADDED,
            MediaStore.Audio.Media.ALBUM,
            FolderColumn,
            MediaStore.Audio.Media.DISPLAY_NAME,
        )
        return resolver.query(audioCollection, projection, selection, null, null)?.use { cursor ->
            val idColumn = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media._ID)
            val titleColumn = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.TITLE)
            val artistColumn = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.ARTIST)
            val albumIdColumn = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.ALBUM_ID)
            val durationColumn = cursor.getColumnIndexOrThrow(MediaStore.Audio.AudioColumns.DURATION)
            val dateColumn = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.DATE_ADDED)
            val albumColumn = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.ALBUM)
            val folderColumn = cursor.getColumnIndexOrThrow(FolderColumn)
            val nameColumn = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.DISPLAY_NAME)
            buildList(cursor.count) {
                while (cursor.moveToNext()) {
                    val id = cursor.getLong(idColumn)
                    add(
                        LocalSong(
                            id = id,
                            uri = ContentUris.withAppendedId(audioCollection, id),
                            title = cursor.getString(titleColumn).orEmpty(),
                            artist = cursor.getString(artistColumn)?.takeIf { it != MediaStore.UNKNOWN_STRING },
                            albumId = cursor.getLong(albumIdColumn),
                            durationMs = cursor.getLong(durationColumn),
                            dateAdded = cursor.getLong(dateColumn),
                            album = cursor.getString(albumColumn)?.takeIf { it.isNotBlank() && it != MediaStore.UNKNOWN_STRING },
                            folder = cursor.getString(folderColumn)?.let(::folderOf),
                            fileName = cursor.getString(nameColumn),
                        ),
                    )
                }
            }
        }.orEmpty()
    }
}
