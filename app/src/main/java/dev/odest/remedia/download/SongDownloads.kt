package dev.odest.remedia.download

import android.Manifest
import android.content.ContentValues
import android.content.Context
import android.media.MediaScannerConnection
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.util.Log
import android.widget.Toast
import androidx.annotation.StringRes
import dev.odest.remedia.R
import dev.odest.remedia.youtube.MusicTrack
import dev.odest.remedia.youtube.YouTubeMusic
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.io.IOException

/**
 * Downloads YouTube Music songs as tagged M4A files into the device's Music folder, where the
 * Library and other players find them.
 */
object SongDownloads {

    private const val TAG = "SongDownloads"
    private const val MIME_TYPE = "audio/mp4"

    /** Characters file systems don't allow in names. */
    private val UNSAFE_NAME = Regex("[\\\\/:*?\"<>|\\p{Cntrl}]")

    /** Downloads outlive the screen that started them, but not the app's process. */
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    private val _progress = MutableStateFlow<Map<String, Float>>(emptyMap())

    /**
     * The songs downloading now, by video ID, with how much of each has arrived, from 0 to 1. A
     * song leaves once its file is saved or its download fails.
     */
    val progress: StateFlow<Map<String, Float>> = _progress.asStateFlow()

    /**
     * The permission saving into the Music folder needs, or null if it needs none. Since Android
     * 10, apps add media through MediaStore without one.
     */
    val storagePermission: String? =
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) Manifest.permission.WRITE_EXTERNAL_STORAGE else null

    /**
     * The permission downloads need to show in a notification, or null before Android 13, which
     * needs none. Downloads work without it.
     */
    val notificationPermission: String? =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) Manifest.permission.POST_NOTIFICATIONS else null

    /**
     * Downloads the song with [videoId], such as one from a shared link, once its title and
     * artists are known; [download] tells the user the rest.
     */
    fun download(context: Context, videoId: String) {
        val app = context.applicationContext
        scope.launch {
            val track = try {
                YouTubeMusic.track(videoId)
            } catch (e: Exception) {
                Log.e(TAG, "Couldn't find $videoId to download", e)
                withContext(Dispatchers.Main) {
                    Toast.makeText(app, R.string.download_not_found, Toast.LENGTH_SHORT).show()
                }
                return@launch
            }
            download(app, track)
        }
    }

    /**
     * Starts downloading [track], unless it is downloading already. Its progress shows in
     * [progress] and in a notification; without notifications, a toast tells how it ended.
     */
    fun download(context: Context, track: MusicTrack) {
        val app = context.applicationContext
        var started = false
        _progress.update { downloads ->
            started = track.videoId !in downloads
            if (started) downloads + (track.videoId to 0f) else downloads
        }
        if (!started) return

        val notifications = DownloadNotifications(app, track)
        notifications.showProgress(percent = 0)
        scope.launch {
            var shownPercent = 0
            val result = runCatching {
                save(app, track) { fraction ->
                    _progress.update { it + (track.videoId to fraction) }
                    // Android drops notification updates that come too often.
                    val percent = (fraction * 100).toInt()
                    if (percent - shownPercent >= NOTIFICATION_STEP_PERCENT) {
                        shownPercent = percent
                        notifications.showProgress(percent)
                    }
                }
            }
            _progress.update { it - track.videoId }
            result.exceptionOrNull()?.let { Log.e(TAG, "Couldn't download ${track.videoId}", it) }
            notifications.showResult(succeeded = result.isSuccess)
            if (!notifications.canShow()) {
                withContext(Dispatchers.Main) {
                    toast(app, if (result.isSuccess) R.string.download_done else R.string.download_failed, track.title)
                }
            }
        }
    }

    private suspend fun save(context: Context, track: MusicTrack, onProgress: (Float) -> Unit) {
        val stream = YouTubeMusic.m4aStream(track.videoId)
        val audio = File.createTempFile("download", ".m4a", context.cacheDir)
        try {
            stream.saveTo(audio) { saved, total -> onProgress(saved.toFloat() / total) }
            val tags = SongTags(
                title = track.title,
                artist = track.artists,
                // A song without a known album is filed as its own single, so its cover stays its own.
                album = track.album ?: track.title,
                cover = (track.artworkUrl ?: track.thumbnailUrl)?.let { url ->
                    runCatching { fetchBytes(url) }.onFailure { Log.w(TAG, "No cover for ${track.videoId}", it) }.getOrNull()
                },
            )
            val name = listOfNotNull(track.artists, track.title).joinToString(" - ")
                .replace(UNSAFE_NAME, "_").trim().take(120)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                saveToMediaStore(context, name, audio, tags)
            } else {
                saveToMusicFolder(context, name, audio, tags)
            }
        } finally {
            audio.delete()
        }
    }

    /** Adds the song through MediaStore, hidden from other apps until it is complete. */
    private fun saveToMediaStore(context: Context, name: String, audio: File, tags: SongTags) {
        val resolver = context.contentResolver
        val values = ContentValues().apply {
            put(MediaStore.Audio.Media.DISPLAY_NAME, "$name.m4a")
            put(MediaStore.Audio.Media.MIME_TYPE, MIME_TYPE)
            put(MediaStore.Audio.Media.RELATIVE_PATH, Environment.DIRECTORY_MUSIC)
            put(MediaStore.Audio.Media.IS_PENDING, 1)
        }
        val collection = MediaStore.Audio.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        val uri = resolver.insert(collection, values) ?: throw IOException("MediaStore didn't add $name")
        try {
            val out = resolver.openOutputStream(uri) ?: throw IOException("Can't write $uri")
            out.buffered().use { writeTagged(audio, it, tags) }
            resolver.update(uri, ContentValues().apply { put(MediaStore.Audio.Media.IS_PENDING, 0) }, null, null)
        } catch (e: Throwable) {
            resolver.delete(uri, null, null)
            throw e
        }
    }

    /** Writes the song into the Music folder directly, then has the media scanner add it. */
    @Suppress("DEPRECATION")
    private fun saveToMusicFolder(context: Context, name: String, audio: File, tags: SongTags) {
        val folder = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_MUSIC)
        if (!folder.isDirectory && !folder.mkdirs()) throw IOException("Can't create $folder")
        // Keeps an earlier download of the same name, as MediaStore does.
        val file = generateSequence(1) { it + 1 }
            .map { File(folder, if (it == 1) "$name.m4a" else "$name ($it).m4a") }
            .first { !it.exists() }
        try {
            file.outputStream().buffered().use { writeTagged(audio, it, tags) }
        } catch (e: Throwable) {
            file.delete()
            throw e
        }
        MediaScannerConnection.scanFile(context, arrayOf(file.path), arrayOf(MIME_TYPE), null)
    }

    private fun toast(context: Context, @StringRes message: Int, title: String) {
        Toast.makeText(context, context.getString(message, title), Toast.LENGTH_SHORT).show()
    }

    /** How far a download moves before its notification is updated. */
    private const val NOTIFICATION_STEP_PERCENT = 5
}
