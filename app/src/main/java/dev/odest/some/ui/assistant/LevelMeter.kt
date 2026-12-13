package dev.odest.some.ui.assistant

/**
 * Stretches the microphone's level over the full range of the shape, whatever the phone's
 * microphone: a quiet one would barely move it, a loud one would keep it at full size.
 *
 * It learns the room's noise as the lowest level lately, and the voice as the highest, and
 * reports a level between the two. Call [normalize] for every chunk of sound, in order.
 */
internal class LevelMeter {
    private var floor = INITIAL_FLOOR
    private var peak = INITIAL_FLOOR + MIN_SPAN

    /** [level], from 0 to 1, as a share of what this microphone has recently heard. */
    fun normalize(level: Float): Float {
        // The noise floor drops at once and rises slowly, so speech doesn't lift it.
        floor = if (level < floor) level else floor + ((level - floor) * FLOOR_RISE)
        // The peak rises at once and settles back slowly, never closer than MIN_SPAN to the floor,
        // so room noise isn't stretched into speech.
        val lowest = floor + MIN_SPAN
        peak = if (level > peak) level else peak + ((lowest - peak) * PEAK_FALL)
        peak = maxOf(peak, lowest)
        return ((level - floor) / (peak - floor)).coerceIn(0f, 1f)
    }

    private companion object {
        /** Where the room's noise starts out, before anything has been heard. */
        const val INITIAL_FLOOR = 0.03f

        /** The least range between noise and voice; below it, the room's noise would look like speech. */
        const val MIN_SPAN = 0.4f

        /** How much of the gap to the level the floor closes with each chunk (50 ms), about 25 s. */
        const val FLOOR_RISE = 0.002f

        /** How much of the gap to the lowest peak is closed with each chunk, about 5 s. */
        const val PEAK_FALL = 0.01f
    }
}
