package dev.odest.remedia.share

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.core.content.IntentCompat
import dev.odest.remedia.MainActivity

/** Something shared with Remedia or opened in it, for the app to play. */
sealed interface SharedMedia {
    /** A YouTube video or YouTube Music song. */
    data class Link(val link: YouTubeLink) : SharedMedia

    /** A music or video file from another app. */
    data class File(val uri: Uri, val isAudio: Boolean) : SharedMedia
}

/** The action [MainActivity] gets when it is asked to play [SharedMedia]. */
private const val ACTION_PLAY = "dev.odest.remedia.action.PLAY"
private const val EXTRA_SONG = "dev.odest.remedia.extra.SONG"
private const val EXTRA_VIDEO = "dev.odest.remedia.extra.VIDEO"

/**
 * What [intent], a share or an "open with", carries, or null if it is nothing Remedia can play:
 * a YouTube or YouTube Music link, or a music or video file.
 */
fun sharedMedia(context: Context, intent: Intent): SharedMedia? = when (intent.action) {
    Intent.ACTION_SEND ->
        intent.getStringExtra(Intent.EXTRA_TEXT)?.let(::parseYouTubeLink)?.let(SharedMedia::Link)
            ?: IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java)
                ?.let { file(context, it, intent.type) }
    Intent.ACTION_VIEW -> intent.data?.let { uri ->
        if (uri.scheme == "http" || uri.scheme == "https") {
            parseYouTubeLink(uri.toString())?.let(SharedMedia::Link)
        } else {
            file(context, uri, intent.type)
        }
    }
    else -> null
}

/** A file by its MIME type, which senders often leave vague, so the file's own is asked for then. */
private fun file(context: Context, uri: Uri, type: String?): SharedMedia.File? {
    val mimeType = type?.takeIf { it.startsWith("audio/") || it.startsWith("video/") }
        ?: runCatching { context.contentResolver.getType(uri) }.getOrNull()
    return when {
        mimeType == null -> null
        mimeType.startsWith("audio/") -> SharedMedia.File(uri, isAudio = true)
        mimeType.startsWith("video/") -> SharedMedia.File(uri, isAudio = false)
        else -> null
    }
}

/**
 * Asks [MainActivity] to play this, bringing the app's task to the front and reusing the running
 * screen. A file's read access is passed on with it.
 */
fun SharedMedia.playIntent(context: Context): Intent =
    Intent(context, MainActivity::class.java)
        .setAction(ACTION_PLAY)
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)
        .apply {
            when (this@playIntent) {
                is SharedMedia.Link -> when (link) {
                    is YouTubeLink.Song -> putExtra(EXTRA_SONG, link.videoId)
                    is YouTubeLink.Video -> putExtra(EXTRA_VIDEO, link.videoId)
                }
                is SharedMedia.File -> {
                    setDataAndType(uri, if (isAudio) "audio/*" else "video/*")
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                }
            }
        }

/** What a [playIntent] asks to play, or null for other intents, such as the launcher's. */
fun Intent.mediaToPlay(): SharedMedia? {
    if (action != ACTION_PLAY) return null
    getStringExtra(EXTRA_SONG)?.let { return SharedMedia.Link(YouTubeLink.Song(it)) }
    getStringExtra(EXTRA_VIDEO)?.let { return SharedMedia.Link(YouTubeLink.Video(it)) }
    return data?.let { SharedMedia.File(it, isAudio = type?.startsWith("audio/") == true) }
}
