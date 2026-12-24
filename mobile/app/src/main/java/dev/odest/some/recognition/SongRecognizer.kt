package dev.odest.some.recognition

import dev.odest.some.core.CoreException
import dev.odest.some.core.Listening
import dev.odest.some.youtube.SharedCore
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.collect
import kotlinx.coroutines.flow.takeWhile
import kotlinx.coroutines.launch

/**
 * A song Shazam recognised.
 *
 * @property artist The artists, as Shazam names them for display.
 * @property coverUrl The album cover, or null if Shazam has none.
 */
data class RecognizedSong(val title: String, val artist: String, val coverUrl: String?)

/**
 * Listens to [audio], which is what [Microphone] gives, until the shared core knows the song in it
 * or has heard enough, and returns the song, or null if none matched. The core asks Shazam while
 * still listening. [onListened] is called if the listening ends without a song, while the last
 * question is still out.
 *
 * Errors from [audio] are thrown.
 *
 * @throws CoreException If Shazam can't be reached or answers with an error.
 */
internal suspend fun recognizeSong(audio: Flow<ByteArray>, onListened: () -> Unit = {}): RecognizedSong? =
    Listening().use { listening ->
        coroutineScope {
            val microphone = launch(Dispatchers.Default) {
                audio.takeWhile { listening.hear(it) }.collect()
                onListened()
            }
            // The core waits for more until it is told that none comes, even if this never got to start.
            microphone.invokeOnCompletion { cause -> if (cause != null) listening.stop() }
            val song = try {
                SharedCore.ask { recognize(listening) }
            } catch (e: CoreException.Stopped) {
                throw CancellationException("The listening was stopped", e)
            }
            microphone.cancel()
            song?.let { RecognizedSong(title = it.title, artist = it.artist, coverUrl = it.cover) }
        }
    }
