package dev.odest.some.recognition

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.collect
import kotlinx.coroutines.flow.transformWhile
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Listens for a song and asks about it while still listening, as Shazam's own apps do: a few
 * seconds are often enough, so it asks early, and again with more of the song each time until
 * one is found or [checkpoints] run out.
 *
 * @param identify Looks up a signature, null if no song matches it; it is given at most the last
 *   [window] of the audio, the most a signature should hold.
 * @param checkpoints When to ask, in samples listened to; the last one ends the listening.
 */
internal class SongRecognizer(
    private val identify: suspend (ShazamSignature) -> RecognizedSong?,
    private val checkpoints: List<Int> = DEFAULT_CHECKPOINTS,
    private val window: Int = DEFAULT_WINDOW,
) {
    init {
        require(checkpoints.isNotEmpty() && checkpoints.zipWithNext().all { (a, b) -> a < b }) {
            "Checkpoints must be increasing"
        }
    }

    /**
     * Listens to [audio] until a song is found or the last checkpoint is reached, and returns the
     * song, or null if none matched. [onListened] is called if the listening ends without a song,
     * while the last question is still out.
     *
     * Errors from [audio] or [identify] are thrown; a song can't be told from a failed lookup.
     */
    suspend fun recognize(audio: Flow<ShortArray>, onListened: () -> Unit = {}): RecognizedSong? = coroutineScope {
        // Only the latest audio is worth asking about; a newer checkpoint replaces one not yet asked.
        val heard = Channel<ShortArray>(Channel.CONFLATED)
        val listening = launch {
            try {
                record(audio) { samples -> heard.send(samples) }
                onListened()
            } finally {
                heard.close()
            }
        }
        for (samples in heard) {
            val signature = withContext(Dispatchers.Default) { ShazamSignature.generate(samples) }
            val song = identify(signature)
            if (song != null) {
                listening.cancel()
                return@coroutineScope song
            }
        }
        null
    }

    /** Collects [audio] up to the last checkpoint, handing [onCheckpoint] the window at each one. */
    private suspend fun record(audio: Flow<ShortArray>, onCheckpoint: suspend (ShortArray) -> Unit) {
        val buffer = ShortArray(checkpoints.last())
        var size = 0
        var next = 0
        audio.transformWhile<ShortArray, Unit> { chunk ->
            val taken = minOf(chunk.size, buffer.size - size)
            chunk.copyInto(buffer, size, 0, taken)
            size += taken
            while (next < checkpoints.size && size >= checkpoints[next]) {
                onCheckpoint(buffer.copyOfRange(maxOf(0, checkpoints[next] - window), checkpoints[next]))
                next++
            }
            size < buffer.size
        }.collect()
    }

    companion object {
        private const val SECOND = ShazamSignature.SAMPLE_RATE

        /** Every 3 seconds, for up to 15. */
        val DEFAULT_CHECKPOINTS = listOf(3 * SECOND, 6 * SECOND, 9 * SECOND, 12 * SECOND, 15 * SECOND)

        /** SongRec and Shazam's apps sign at most 12 seconds at a time. */
        const val DEFAULT_WINDOW = 12 * SECOND
    }
}
