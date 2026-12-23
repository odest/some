package dev.odest.some.recognition

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.yield
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.IOException

class SongRecognizerTest {

    private val song = RecognizedSong("Song", "Artist", null)

    /**
     * Endless chunks of [CHUNK] samples, counting how many were taken. It gives way after each, as
     * the microphone does while it waits for the next.
     */
    private class Audio {
        var chunksTaken = 0
        val flow: Flow<ShortArray> = flow {
            while (true) {
                chunksTaken++
                emit(ShortArray(CHUNK))
                yield()
            }
        }
    }

    @Test
    fun asksAtEveryCheckpointUntilTheLast() = runBlocking {
        val asked = mutableListOf<Int>()
        var listened = false
        val recognizer = SongRecognizer(
            identify = { signature -> asked += signature.sampleCount; null },
            checkpoints = listOf(300, 600, 900),
            window = 500,
        )

        val result = recognizer.recognize(Audio().flow, onListened = { listened = true })

        assertNull(result)
        assertTrue(listened)
        // The last 500 samples at most; the channel may skip one that a newer checkpoint replaced.
        assertEquals(500, asked.last())
        assertTrue(asked.all { it == 300 || it == 500 })
    }

    @Test
    fun stopsListeningOnceFound() = runBlocking {
        val audio = Audio()
        var listened = false
        val recognizer = SongRecognizer(
            identify = { song },
            checkpoints = listOf(300, 600_000),
        )

        val result = recognizer.recognize(audio.flow, onListened = { listened = true })

        assertEquals(song, result)
        assertFalse(listened)
        assertTrue("took ${audio.chunksTaken} chunks", audio.chunksTaken < 600_000 / CHUNK)
    }

    @Test
    fun findsTheSongAtALaterCheckpoint() = runBlocking {
        val recognizer = SongRecognizer(
            identify = { signature -> if (signature.sampleCount >= 600) song else null },
            checkpoints = listOf(300, 600, 900),
        )

        assertEquals(song, recognizer.recognize(Audio().flow))
    }

    @Test(expected = IOException::class)
    fun lookupErrorsAreThrown(): Unit = runBlocking {
        val recognizer = SongRecognizer(identify = { throw IOException("offline") }, checkpoints = listOf(300))
        recognizer.recognize(Audio().flow)
    }

    @Test(expected = IOException::class)
    fun microphoneErrorsAreThrown(): Unit = runBlocking {
        val recognizer = SongRecognizer(identify = { null }, checkpoints = listOf(300))
        recognizer.recognize(flow { throw IOException("busy") })
    }

    @Test
    fun audioEndingEarlyAsksAboutWhatWasHeard() = runBlocking {
        val asked = mutableListOf<Int>()
        val recognizer = SongRecognizer(identify = { asked += it.sampleCount; null }, checkpoints = listOf(300, 900))

        val result = recognizer.recognize(flow { repeat(5) { emit(ShortArray(CHUNK)) } })

        assertNull(result)
        assertEquals(listOf(300), asked)
    }

    private companion object {
        const val CHUNK = 100
    }
}
