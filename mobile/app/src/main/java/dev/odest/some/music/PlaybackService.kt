package dev.odest.some.music

import android.app.PendingIntent
import android.content.Intent
import android.util.Log
import android.util.LruCache
import androidx.annotation.OptIn
import androidx.core.net.toUri
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.Timeline
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.ResolvingDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.source.ShuffleOrder.DefaultShuffleOrder
import androidx.media3.session.DefaultMediaNotificationProvider
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import dev.odest.some.MainActivity
import dev.odest.some.R
import dev.odest.some.core.CoreException
import dev.odest.some.player.youTubeDataSourceFactory
import dev.odest.some.widget.NowPlayingPublisher
import dev.odest.some.youtube.RadioPage
import dev.odest.some.youtube.YouTubeMusic
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import java.io.IOException
import kotlin.random.Random

/**
 * Plays music in the background and shows the media notification. The app's UI talks to it
 * through a MediaController, like the system media controls do.
 */
class PlaybackService : MediaSessionService() {

    private var session: MediaSession? = null

    /** Shows the current song on the Now playing widget. */
    private var widget: NowPlayingPublisher? = null

    /** Runs on the main thread, where the player lives. */
    private val scope = MainScope()

    @OptIn(UnstableApi::class)
    override fun onCreate() {
        super.onCreate()
        val player = ExoPlayer.Builder(this)
            .setMediaSourceFactory(DefaultMediaSourceFactory(dataSourceFactory()))
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(C.USAGE_MEDIA)
                    .setContentType(C.AUDIO_CONTENT_TYPE_MUSIC)
                    .build(),
                /* handleAudioFocus = */ true,
            )
            .setHandleAudioBecomingNoisy(true)
            // Streamed songs need the network kept awake as well as the CPU.
            .setWakeMode(C.WAKE_MODE_NETWORK)
            .build()
        player.addListener(object : Player.Listener {
            override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
                continueRadio(player)
            }

            override fun onShuffleModeEnabledChanged(shuffleModeEnabled: Boolean) {
                if (shuffleModeEnabled) shuffleFromCurrent(player)
            }

            override fun onTimelineChanged(timeline: Timeline, reason: Int) {
                if (reason == Player.TIMELINE_CHANGE_REASON_PLAYLIST_CHANGED && player.shuffleModeEnabled) {
                    keepAddedUpcoming(player)
                }
            }

            override fun onPlayerError(error: PlaybackException) {
                recoverExpired(player, error)
            }
        })
        // Tapping the notification brings the app forward, like its launcher icon, rather than
        // stacking a second copy of it.
        val launchIntent = packageManager.getLaunchIntentForPackage(packageName)
            ?: Intent(this, MainActivity::class.java)
        val openApp = PendingIntent.getActivity(
            this,
            0,
            launchIntent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        session = MediaSession.Builder(this, player)
            .setSessionActivity(openApp)
            .setCallback(SessionCallback())
            .build()
        // The notification's corner shows the app's logo rather than Media3's play icon.
        setMediaNotificationProvider(
            DefaultMediaNotificationProvider(this).apply { setSmallIcon(R.drawable.ic_notification) },
        )
        widget = NowPlayingPublisher(this, player, scope).also { it.start() }
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? = session

    override fun onDestroy() {
        // The widget goes back to its empty state; nothing plays once the service is gone.
        widget?.stop()
        widget = null
        scope.cancel()
        session?.run {
            player.release()
            release()
        }
        session = null
        super.onDestroy()
    }

    private class CachedStream(val url: String, val foundAtMs: Long) {
        val isFresh get() = System.currentTimeMillis() - foundAtMs < STREAM_LIFETIME_MS
    }

    /** The audio streams of YouTube Music songs played lately, by video ID. */
    private val streams = LruCache<String, CachedStream>(STREAM_CACHE_SIZE)

    /**
     * Reads songs on the device as they are, and YouTube Music songs from the URL of their audio,
     * which is looked up when the song starts loading and reused when it is played again soon.
     */
    @OptIn(UnstableApi::class)
    private fun dataSourceFactory(): DataSource.Factory =
        ResolvingDataSource.Factory(youTubeDataSourceFactory(this)) { dataSpec ->
            val videoId = dataSpec.uri.youTubeMusicVideoId ?: return@Factory dataSpec
            dataSpec.withUri(audioStream(videoId).toUri())
        }

    /** Runs on the player's loading thread, which may block. */
    private fun audioStream(videoId: String): String {
        streams.get(videoId)?.takeIf { it.isFresh }?.let { return it.url }
        val url = try {
            runBlocking { YouTubeMusic.audioStream(videoId) }
        } catch (e: CoreException.Network) {
            // The player tries again after an IOException, but gives up after any other.
            throw IOException(e)
        } catch (e: CoreException.Refused) {
            // It passes, so trying again helps here, too.
            throw IOException(e)
        }
        streams.put(videoId, CachedStream(url, System.currentTimeMillis()))
        return url
    }

    /**
     * Goes on with a song whose audio has expired, such as one paused overnight, from where it
     * was. Its audio is a list of parts with URLs of their own, so it is looked up again as a whole.
     */
    private fun recoverExpired(player: Player, error: PlaybackException) {
        if (error.errorCode != PlaybackException.ERROR_CODE_IO_BAD_HTTP_STATUS) return
        val videoId = player.currentMediaItem?.requestMetadata?.mediaUri?.youTubeMusicVideoId ?: return
        // What was just looked up can't have expired, so asking again wouldn't help.
        if (streams.get(videoId)?.isFresh == true) return
        Log.i(TAG, "Looking the audio of $videoId up again")
        streams.remove(videoId)
        player.prepare()
    }

    /** The queue's media IDs as of the last shuffle order set, to tell the songs added since. */
    private var shuffledIds: Set<String> = emptySet()

    /**
     * Shuffles the queue the way music apps do: the current song first, the rest in random order
     * after it. ExoPlayer's own shuffle puts the current song anywhere, which made the songs
     * before it count as played.
     */
    private fun shuffleFromCurrent(player: ExoPlayer) {
        if (player.mediaItemCount == 0) return
        val current = player.currentMediaItemIndex
        val rest = (0 until player.mediaItemCount).filter { it != current }.shuffled()
        setShuffleOrder(player, listOf(current) + rest)
    }

    /**
     * Moves songs added while shuffled, such as a radio's next page or a new queue, from before the
     * current song to random places after it. ExoPlayer inserts them anywhere in the order, and
     * those before the current song would never play.
     */
    private fun keepAddedUpcoming(player: ExoPlayer) {
        val ids = (0 until player.mediaItemCount).map { player.getMediaItemAt(it).mediaId }
        val order = shuffledOrder(player.currentTimeline)
        val current = player.currentMediaItemIndex
        val position = order.indexOf(current)
        if (position < 0) return
        val added = order.take(position).filter { ids[it] !in shuffledIds }.toSet()
        if (added.isEmpty()) {
            shuffledIds = ids.toSet()
            return
        }
        val upcoming = order.drop(position + 1).toMutableList()
        added.forEach { upcoming.add(Random.nextInt(upcoming.size + 1), it) }
        setShuffleOrder(player, order.take(position).filterNot { it in added } + current + upcoming)
    }

    /** The queue's indices in the order they play while shuffled. */
    private fun shuffledOrder(timeline: Timeline): List<Int> = buildList {
        var index = timeline.getFirstWindowIndex(true)
        while (index != C.INDEX_UNSET) {
            add(index)
            index = timeline.getNextWindowIndex(index, Player.REPEAT_MODE_OFF, true)
        }
    }

    @OptIn(UnstableApi::class)
    private fun setShuffleOrder(player: ExoPlayer, order: List<Int>) {
        shuffledIds = (0 until player.mediaItemCount).mapTo(HashSet()) { player.getMediaItemAt(it).mediaId }
        player.setShuffleOrder(DefaultShuffleOrder(order.toIntArray(), Random.nextLong()))
    }

    /** The radio's last loaded page, which knows where the next one starts; null with no radio. */
    private var radio: RadioPage? = null
    private var radioJob: Job? = null

    /**
     * Follows the song with [videoId] with its radio, as YouTube Music does: the first page joins
     * the queue once it loads, and later pages as the queue nears its end.
     */
    private fun startRadio(player: Player, videoId: String) {
        stopRadio()
        loadRadio(player) { YouTubeMusic.radio(videoId) }
    }

    private fun stopRadio() {
        radioJob?.cancel()
        radioJob = null
        radio = null
    }

    /** Adds the radio's next page once only a few songs are left to play. */
    private fun continueRadio(player: Player) {
        val page = radio ?: return
        if (radioJob?.isActive == true || !page.hasNext) return
        if (player.mediaItemCount - 1 - player.currentMediaItemIndex > RADIO_SONGS_LEFT) return
        loadRadio(player) { YouTubeMusic.radioAfter(page) }
    }

    private fun loadRadio(player: Player, load: suspend () -> RadioPage) {
        radioJob = scope.launch {
            try {
                val page = load()
                radio = page
                // Radio pages can repeat songs that are already queued.
                val queued = (0 until player.mediaItemCount).mapTo(HashSet()) { player.getMediaItemAt(it).mediaId }
                val added = page.tracks.map { it.toMediaItem() }.filter { it.mediaId !in queued }
                player.addMediaItems(added)
                Log.d(TAG, "Radio queued ${added.size} songs, more=${page.hasNext}")
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                // The queue still plays what it has.
                Log.w(TAG, "Couldn't load the radio", e)
            }
        }
    }

    private inner class SessionCallback : MediaSession.Callback {

        /**
         * A new queue replaces the radio along with the old queue. A song queued to start a radio
         * starts its own here, in the same step, so the two can't arrive out of order.
         */
        override fun onSetMediaItems(
            mediaSession: MediaSession,
            controller: MediaSession.ControllerInfo,
            mediaItems: MutableList<MediaItem>,
            startIndex: Int,
            startPositionMs: Long,
        ): ListenableFuture<MediaSession.MediaItemsWithStartPosition> {
            stopRadio()
            val result = super.onSetMediaItems(mediaSession, controller, mediaItems, startIndex, startPositionMs)
            mediaItems.singleOrNull()?.radioSeed?.let { videoId ->
                Log.d(TAG, "Starting the radio of $videoId")
                // Its first page loads over the network, by when the song is queued.
                startRadio(mediaSession.player, videoId)
            }
            return result
        }
        /**
         * Controllers can't send a media item's URI, so it travels as the request URI and is
         * restored here. Only this app may add items, so other apps can't make the service open
         * files with its storage access.
         */
        override fun onAddMediaItems(
            mediaSession: MediaSession,
            controller: MediaSession.ControllerInfo,
            mediaItems: MutableList<MediaItem>,
        ): ListenableFuture<MutableList<MediaItem>> {
            if (controller.packageName != packageName) {
                return Futures.immediateFailedFuture(UnsupportedOperationException())
            }
            return Futures.immediateFuture(
                mediaItems.mapTo(mutableListOf()) { item ->
                    item.buildUpon().setPlayedUri(item.requestMetadata.mediaUri).build()
                },
            )
        }
    }

    private companion object {
        const val TAG = "PlaybackService"

        /** How few songs may be left in the queue before the radio's next page is loaded. */
        const val RADIO_SONGS_LEFT = 3

        const val STREAM_CACHE_SIZE = 16

        /** How long a stream is trusted. YouTube lets it be read for about six hours. */
        const val STREAM_LIFETIME_MS = 60 * 60_000L
    }
}
