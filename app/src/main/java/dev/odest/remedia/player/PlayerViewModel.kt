package dev.odest.remedia.player

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.ViewModelProvider.AndroidViewModelFactory.Companion.APPLICATION_KEY
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import androidx.media3.common.AudioAttributes
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer

/**
 * Owns an [ExoPlayer] that plays a single [MediaItem].
 *
 * The player outlives configuration changes and is released when the owning screen leaves
 * the back stack.
 */
class PlayerViewModel(application: Application, mediaItem: MediaItem) : AndroidViewModel(application) {

    private val exoPlayer: ExoPlayer = ExoPlayer.Builder(application)
        .setAudioAttributes(AudioAttributes.DEFAULT, /* handleAudioFocus = */ true)
        .setHandleAudioBecomingNoisy(true)
        .setSeekBackIncrementMs(SEEK_INCREMENT_MS)
        .setSeekForwardIncrementMs(SEEK_INCREMENT_MS)
        .build()
        .apply {
            setMediaItem(mediaItem)
            prepare()
            playWhenReady = true
        }

    val player: Player get() = exoPlayer

    override fun onCleared() {
        exoPlayer.release()
    }

    companion object {
        /** Seek step for the back and forward buttons; their icons show 10 seconds. */
        private const val SEEK_INCREMENT_MS = 10_000L

        fun factory(mediaItem: MediaItem): ViewModelProvider.Factory = viewModelFactory {
            initializer { PlayerViewModel(checkNotNull(this[APPLICATION_KEY]), mediaItem) }
        }
    }
}
