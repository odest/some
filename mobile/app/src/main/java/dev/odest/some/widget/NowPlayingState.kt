package dev.odest.some.widget

import android.content.Context
import android.graphics.Bitmap
import android.util.Log
import androidx.annotation.OptIn
import androidx.glance.appwidget.updateAll
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.common.util.Util
import coil3.ImageLoader
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import coil3.request.allowHardware
import coil3.size.Precision
import coil3.toBitmap
import dev.odest.some.R
import dev.odest.some.library.MediaThumbnailFetcher
import dev.odest.some.music.cover
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/** The song the music service is playing, as the Now playing widget shows it. */
data class NowPlaying(
    val title: String,
    val artist: String,
    /** The song's cover, already scaled down to the widget's size; null while it loads or if it has none. */
    val artwork: Bitmap?,
    /** Whether the play/pause button shows pause, as the player's own button does. */
    val showPause: Boolean,
    val hasNext: Boolean,
)

/**
 * What the music service is playing, for the widget. Null while nothing is queued or the service
 * isn't running, which the widget shows as its empty state.
 */
object NowPlayingStore {
    private val _state = MutableStateFlow<NowPlaying?>(null)
    val state: StateFlow<NowPlaying?> = _state.asStateFlow()

    /** Outlives the music service, so the widget still hears that it stopped. */
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /**
     * Whether this process has told the widgets anything yet. A widget can outlive the process
     * still showing a song, so the first word always redraws it, even when it is "nothing".
     */
    private var published = false

    internal fun set(context: Context, value: NowPlaying?) {
        if (published && _state.value == value) return
        published = true
        _state.value = value
        // A widget whose session has closed only redraws when asked to.
        val appContext = context.applicationContext
        scope.launch { NowPlayingWidget().updateAll(appContext) }
    }
}

/**
 * Follows [player], the music service's own, and keeps [NowPlayingStore] up to date with its
 * current song. Runs on the main thread, where the player lives.
 */
internal class NowPlayingPublisher(
    private val context: Context,
    private val player: Player,
    private val scope: CoroutineScope,
) : Player.Listener {

    private var artworkKey: Any? = null
    private var artwork: Bitmap? = null
    private var artworkJob: Job? = null

    fun start() {
        player.addListener(this)
        publish()
    }

    fun stop() {
        player.removeListener(this)
        artworkJob?.cancel()
        NowPlayingStore.set(context, null)
    }

    override fun onEvents(player: Player, events: Player.Events) {
        if (events.containsAny(
                Player.EVENT_MEDIA_ITEM_TRANSITION,
                Player.EVENT_MEDIA_METADATA_CHANGED,
                Player.EVENT_TIMELINE_CHANGED,
                Player.EVENT_PLAY_WHEN_READY_CHANGED,
                Player.EVENT_PLAYBACK_STATE_CHANGED,
                Player.EVENT_REPEAT_MODE_CHANGED,
                Player.EVENT_SHUFFLE_MODE_ENABLED_CHANGED,
            )
        ) {
            publish()
        }
    }

    @OptIn(UnstableApi::class)
    private fun publish() {
        // From the queued item, which changes at once, as the rest of the app reads it.
        val item = player.currentMediaItem
        if (item == null) {
            NowPlayingStore.set(context, null)
            return
        }
        val cover = item.cover
        if (cover != artworkKey) loadArtwork(cover)
        val metadata = item.mediaMetadata
        NowPlayingStore.set(
            context,
            NowPlaying(
                title = metadata.title?.toString().orEmpty(),
                artist = metadata.artist?.toString() ?: context.getString(R.string.music_unknown_artist),
                artwork = artwork,
                // Not isPlaying, which drops while buffering and would make the button flicker.
                showPause = !Util.shouldShowPlayButton(player),
                hasNext = player.hasNextMediaItem(),
            ),
        )
    }

    private fun loadArtwork(cover: Any?) {
        artworkKey = cover
        artwork = null
        artworkJob?.cancel()
        if (cover == null) return
        artworkJob = scope.launch {
            val loaded = try {
                val request = ImageRequest.Builder(context)
                    .data(cover)
                    // Only as large as the widget draws it, which keeps it far within the
                    // memory the home screen allows a widget's images.
                    .size(ARTWORK_SIZE_PX)
                    .precision(Precision.INEXACT)
                    // Hardware bitmaps can't be sent to the home screen.
                    .allowHardware(false)
                    .build()
                (imageLoader(context).execute(request) as? SuccessResult)?.image?.toBitmap()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't load the widget's artwork", e)
                null
            }
            if (artworkKey == cover) {
                artwork = loaded
                publish()
            }
        }
    }

    private companion object {
        const val TAG = "NowPlayingPublisher"

        /**
         * The cover's longest side: sharp enough behind a 4x2 card on a dense screen, and still
         * far within the memory the home screen allows a widget's images.
         */
        const val ARTWORK_SIZE_PX = 720

        @Volatile
        private var loader: ImageLoader? = null

        /** Coil's loader with the device's song covers, which the app's own adds in its UI. */
        fun imageLoader(context: Context): ImageLoader = loader ?: synchronized(this) {
            loader ?: ImageLoader.Builder(context.applicationContext)
                .components {
                    add(MediaThumbnailFetcher.Factory())
                    add(MediaThumbnailFetcher.Key())
                }
                .build()
                .also { loader = it }
        }
    }
}
