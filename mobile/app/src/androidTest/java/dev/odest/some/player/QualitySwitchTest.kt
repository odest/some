package dev.odest.some.player

import android.os.SystemClock
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import dev.odest.some.youtube.SharedCore
import dev.odest.some.youtube.YouTube
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/** Changes the quality of what plays, without a sound, and checks that it plays on meanwhile. */
@androidx.annotation.OptIn(UnstableApi::class)
@RunWith(AndroidJUnit4::class)
class QualitySwitchTest {

    private val context = InstrumentationRegistry.getInstrumentation().targetContext

    /** Plays the HLS list at [url] in the lowest quality, a higher one, and the lowest again. */
    private fun playsOnThroughSwitches(url: String, loadedMs: Long) = runBlocking(Dispatchers.Main) {
        val seamlessQuality = SeamlessQuality()
        val player = ExoPlayer.Builder(context)
            .setMediaSourceFactory(DefaultMediaSourceFactory(youTubeDataSourceFactory(context)))
            .setTrackSelector(seamlessQuality.createTrackSelector(context))
            .build()
        try {
            player.addListener(seamlessQuality)
            player.volume = 0f
            player.setMediaItem(MediaItem.Builder().setUri(url).setMimeType(MimeTypes.APPLICATION_M3U8).build())
            player.prepare()
            player.play()
            waitFor("the start", player) { player.isPlaying }
            // Any device's own decoder can play these; others may make it start over.
            val qualities = player.currentTracks.videoQualities().filter { it.resolution <= 480 }.sortedBy { it.resolution }
            for (quality in listOf(qualities.first(), qualities.last(), qualities.first())) {
                waitFor("something to play on with", player) { player.isPlaying && player.totalBufferedDuration > loadedMs }
                assertEquals("Stood still for ${quality.resolution}p", 0, switchTo(quality, player))
            }
        } finally {
            player.release()
        }
    }

    /** Picks [quality] and returns for how many milliseconds the player stood still because of it. */
    private suspend fun switchTo(quality: VideoQuality, player: ExoPlayer): Long {
        var stoodStill = 0L
        var since = 0L
        val listener = object : Player.Listener {
            override fun onIsPlayingChanged(isPlaying: Boolean) {
                val now = SystemClock.elapsedRealtime()
                if (isPlaying) stoodStill += now - since else since = now
            }
        }
        player.addListener(listener)
        player.selectQuality(quality)
        val picked = quality.option.format
        waitFor("${quality.resolution}p", player) {
            player.videoFormat?.let { it.height == picked.height && it.bitrate == picked.bitrate } == true
        }
        // Whatever the switch upsets shows soon after.
        delay(3_000)
        waitFor("playing on", player) { player.isPlaying }
        player.removeListener(listener)
        return stoodStill
    }

    private suspend fun waitFor(what: String, player: ExoPlayer, condition: () -> Boolean) {
        repeat(3_000) {
            if (condition()) return
            player.playerError?.let { throw it }
            delay(20)
        }
        throw AssertionError("Waited too long for $what, state ${player.playbackState}")
    }

    @Test
    fun aVideoPlaysOn() {
        val video = runBlocking { SharedCore.ask { stream(VIDEO) } }
        playsOnThroughSwitches(video.list, loadedMs = 20_000)
    }

    @Test
    fun aLiveStreamPlaysOn() {
        val stream = runBlocking {
            val id = YouTube.liveStreams().streams.first().url.substringAfter("v=")
            SharedCore.ask { stream(id) }
        }
        playsOnThroughSwitches(stream.list, loadedMs = 5_000)
    }

    private companion object {
        /** An open film of ten minutes. */
        const val VIDEO = "aqz-KE-bpKQ"
    }
}
