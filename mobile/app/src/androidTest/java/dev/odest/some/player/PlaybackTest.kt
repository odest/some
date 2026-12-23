package dev.odest.some.player

import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import dev.odest.some.youtube.MusicShelf
import dev.odest.some.youtube.SharedCore
import dev.odest.some.youtube.YouTube
import dev.odest.some.youtube.YouTubeMusic
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Plays what the shared core gives in the app's own player, without a sound. */
@androidx.annotation.OptIn(UnstableApi::class)
@RunWith(AndroidJUnit4::class)
class PlaybackTest {

    private val context = InstrumentationRegistry.getInstrumentation().targetContext

    /** Plays the HLS list at [url] and does [then] with its player once it is ready. */
    private fun play(url: String, then: suspend (ExoPlayer) -> Unit) = runBlocking(Dispatchers.Main) {
        val player = ExoPlayer.Builder(context)
            .setMediaSourceFactory(DefaultMediaSourceFactory(youTubeDataSourceFactory(context)))
            .build()
        var failure: PlaybackException? = null
        player.addListener(object : Player.Listener {
            override fun onPlayerError(error: PlaybackException) {
                failure = error
            }
        })
        try {
            player.volume = 0f
            player.setMediaItem(MediaItem.Builder().setUri(url).setMimeType(MimeTypes.APPLICATION_M3U8).build())
            player.prepare()
            player.play()
            then(player)
            failure?.let { throw it }
        } finally {
            player.release()
        }
    }

    /** Waits until [player] has played on for two seconds from wherever it is. */
    private suspend fun playsOn(player: ExoPlayer) {
        repeat(300) {
            if (player.isPlaying) {
                val from = player.currentPosition
                delay(2_000)
                println("PLAY from $from to ${player.currentPosition} of ${player.duration}, video ${player.videoFormat?.run { "$codecs ${width}x$height" }}, sound ${player.audioFormat?.run { "$sampleMimeType $codecs $sampleRate Hz $bitrate" }}")
                assertTrue("Stuck at $from", player.currentPosition >= from + 1_000)
                return
            }
            player.playerError?.let { throw it }
            delay(100)
        }
        throw AssertionError("Didn't start, state ${player.playbackState}")
    }

    @Test
    fun aVideoPlaysFromAnywhere() {
        val video = runBlocking { SharedCore.ask { stream(VIDEO) } }
        play(video.list) { player ->
            playsOn(player)
            assertNotNull(player.videoFormat)
            assertNotNull(player.audioFormat)
            player.seekTo(player.duration / 2)
            playsOn(player)
            player.seekTo(player.duration - 5_000)
            playsOn(player)
        }
    }

    @Test
    fun aSongPlaysFromAnywhere() {
        val song = runBlocking {
            val songs = YouTubeMusic.explore().filterIsInstance<MusicShelf.Songs>().first().tracks
            SharedCore.ask { sound(songs.first().videoId) }
        }
        play(song) { player ->
            playsOn(player)
            assertEquals(null, player.videoFormat)
            player.seekTo(player.duration / 2)
            playsOn(player)
            player.seekTo(player.duration - 5_000)
            playsOn(player)
        }
    }

    @Test
    fun aLiveStreamPlays() {
        val stream = runBlocking {
            val id = YouTube.liveStreams().streams.first().url.substringAfter("v=")
            SharedCore.ask { stream(id) }
        }
        assertTrue(stream.live)
        play(stream.list) { player ->
            playsOn(player)
            assertTrue(player.isCurrentMediaItemLive)
            assertNotNull(player.videoFormat)
        }
    }

    private companion object {
        /** An open film of ten minutes. */
        const val VIDEO = "aqz-KE-bpKQ"
    }
}
