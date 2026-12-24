package dev.odest.some.recognition

import androidx.test.ext.junit.runners.AndroidJUnit4
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Asks Shazam through the bridge. What the core does with what it hears is tested there. */
@RunWith(AndroidJUnit4::class)
class SongRecognizerTest {

    /** Endless silence, as fast as it is taken. */
    private val silence: Flow<ByteArray> = flow { while (true) emit(ByteArray(Microphone.CHUNK_BYTES)) }

    @Test
    fun silenceIsNoSong() = runBlocking {
        var listened = false
        assertNull(recognizeSong(silence, onListened = { listened = true }))
        assertTrue(listened)
    }

    @Test
    fun microphoneErrorsAreThrown() {
        assertThrows(MicrophoneException::class.java) {
            runBlocking { recognizeSong(flow { throw MicrophoneException("busy") }) }
        }
    }

    @Test
    fun cancellingEndsTheListening() = runBlocking {
        val quiet = flow {
            emit(ByteArray(Microphone.CHUNK_BYTES))
            awaitCancellation()
        }
        val listening = launch(Dispatchers.Default) { recognizeSong(quiet) }
        // The core would wait for more forever.
        withTimeout(5_000) {
            listening.cancel()
            listening.join()
        }
    }
}
