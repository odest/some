package dev.odest.some.player

import android.content.Context
import dev.odest.some.library.SharedLibrary

/**
 * Where each video was left, kept on the device so it plays on from there next time. A video
 * watched to its end, or left in its first seconds, starts from the beginning again.
 */
class WatchPositions(private val context: Context) {

    /** Where the video with [key] was left, or null to start it from the beginning. */
    suspend fun positionOf(key: String): Long? =
        SharedLibrary.ask(context) { left(key) }?.let { (it * 1_000).toLong() }

    /** Keeps [positionMs] for the video with [key], or forgets it once the video has [ended]. */
    fun save(key: String, positionMs: Long, ended: Boolean) {
        val keep = !ended && positionMs >= MIN_POSITION_MS
        SharedLibrary.change(context) { leave(key, if (keep) positionMs / 1_000.0 else null) }
    }

    private companion object {
        /** A video left before this starts from the beginning anyway. */
        const val MIN_POSITION_MS = 5_000L
    }
}
