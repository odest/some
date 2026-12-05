package dev.odest.remedia.share

import android.app.Activity
import android.os.Bundle
import android.widget.Toast
import dev.odest.remedia.R
import dev.odest.remedia.download.SongDownloads

/**
 * Receives shares and "open with" requests. The manifest lists it under one alias per entry in
 * the share sheet, each with its own label and icon, and the alias that was picked says what to
 * do. It shows nothing and finishes at once, so the share leads straight to the result.
 */
class ShareActivity : Activity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val media = sharedMedia(this, intent)
        when (intent.component?.className) {
            DOWNLOAD_ALIAS -> download(media)
            else -> play(media)
        }
        finish()
    }

    private fun play(media: SharedMedia?) {
        if (media == null) {
            Toast.makeText(this, R.string.share_unsupported, Toast.LENGTH_SHORT).show()
            return
        }
        startActivity(media.playIntent(this))
    }

    /** Downloads a shared YouTube Music song; there are no video downloads yet. */
    private fun download(media: SharedMedia?) {
        val song = (media as? SharedMedia.Link)?.link as? YouTubeLink.Song
        if (song == null) {
            Toast.makeText(this, R.string.share_download_unsupported, Toast.LENGTH_SHORT).show()
            return
        }
        SongDownloads.download(this, song.videoId)
    }

    private companion object {
        /** The alias for "Download with Remedia", as named in the manifest. */
        const val DOWNLOAD_ALIAS = "dev.odest.remedia.share.DownloadWithRemedia"
    }
}
