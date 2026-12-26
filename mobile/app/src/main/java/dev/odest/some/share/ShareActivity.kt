package dev.odest.some.share

import android.content.pm.PackageManager
import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.lifecycle.lifecycleScope
import dev.odest.some.R
import dev.odest.some.download.Downloads
import dev.odest.some.download.VideoToDownload
import dev.odest.some.settings.AppSettings
import dev.odest.some.settings.ThemeMode
import dev.odest.some.ui.components.DownloadQualitySheet
import dev.odest.some.ui.components.SetUpImages
import dev.odest.some.ui.theme.SomeTheme
import dev.odest.some.ui.theme.isDark
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/**
 * Receives shares and "open with" requests. The manifest lists it under one alias per entry in
 * the share sheet, each with its own label and icon, and the alias that was picked says what to
 * do. It shows nothing and finishes at once, so the share leads straight to the result; only a
 * download first asks for the permissions it uses, and for a video's quality if Settings says so,
 * as the app's own download menu does.
 */
class ShareActivity : ComponentActivity() {

    private val permissions = registerForActivityResult(RequestMultiplePermissions()) {
        // Notifications are asked for but not needed; saving before Android 10 needs storage.
        if (Downloads.storagePermission.let { it == null || isGranted(it) }) handle() else finish()
    }

    /** Whether the panel with the qualities is open. */
    private var asksQuality = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState != null) {
            // Recreated while it asks for the quality, or while the permission dialog is open, whose
            // answer still comes here.
            if (savedInstanceState.getBoolean(ASKS_QUALITY)) handle()
            return
        }
        val download = intent.component?.className in DOWNLOAD_ALIASES
        val missing = if (download) missingPermissions() else emptyList()
        if (missing.isEmpty()) {
            handle()
        } else {
            permissions.launch(missing.toTypedArray())
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean(ASKS_QUALITY, asksQuality)
    }

    /** Does what the picked alias says with what was shared, and finishes. */
    private fun handle() {
        val media = sharedMedia(this, intent)
        when (intent.component?.className) {
            // Finishes by itself, as it may have a question first.
            DOWNLOAD_VIDEO_ALIAS -> return downloadVideo(media)
            DOWNLOAD_MUSIC_ALIAS -> downloadMusic(media)
            else -> play(media)
        }
        finish()
    }

    private fun missingPermissions() =
        listOfNotNull(Downloads.storagePermission, Downloads.notificationPermission).filterNot(::isGranted)

    private fun isGranted(permission: String) = checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED

    private fun play(media: SharedMedia?) {
        if (media == null) {
            Toast.makeText(this, R.string.share_unsupported, Toast.LENGTH_SHORT).show()
            return
        }
        startActivity(media.playIntent(this))
    }

    /**
     * Downloads a shared YouTube video, or a YouTube Music song's video. A song that is only audio
     * has none, which the download tells once it has looked.
     */
    private fun downloadVideo(media: SharedMedia?) {
        val link = (media as? SharedMedia.Link)?.link
        if (link == null) {
            unsupportedDownload()
            return finish()
        }
        val video = VideoToDownload(link.videoId, title = null, isSong = link is YouTubeLink.Song)
        val settings = AppSettings(this)
        lifecycleScope.launch {
            if (settings.asksDownloadQuality.first()) {
                askQuality(video, settings.themeMode.first())
            } else {
                Downloads.downloadVideo(this@ShareActivity, video)
                finish()
            }
        }
    }

    /** Shows the panel with the qualities of [video] over the app it was shared from. */
    private fun askQuality(video: VideoToDownload, theme: ThemeMode) {
        asksQuality = true
        val videos = listOf(video)
        setContent {
            SetUpImages()
            SomeTheme(darkTheme = theme.isDark()) {
                DownloadQualitySheet(videos, onDismiss = ::finish)
            }
        }
    }

    /**
     * Downloads a shared YouTube Music song, or a YouTube video's audio, as a song. YouTube Music
     * knows any YouTube video, so a video gets its title and channel as the song's details.
     */
    private fun downloadMusic(media: SharedMedia?) {
        val link = (media as? SharedMedia.Link)?.link ?: return unsupportedDownload()
        Downloads.downloadSong(this, link.videoId)
    }

    private fun unsupportedDownload() {
        Toast.makeText(this, R.string.share_download_unsupported, Toast.LENGTH_SHORT).show()
    }

    private companion object {
        /** The aliases for the download entries, as named in the manifest. */
        const val DOWNLOAD_VIDEO_ALIAS = "dev.odest.some.share.DownloadVideoWithSome"
        const val DOWNLOAD_MUSIC_ALIAS = "dev.odest.some.share.DownloadMusicWithSome"
        val DOWNLOAD_ALIASES = setOf(DOWNLOAD_VIDEO_ALIAS, DOWNLOAD_MUSIC_ALIAS)

        /** Where [asksQuality] is kept. */
        const val ASKS_QUALITY = "asksQuality"
    }
}
