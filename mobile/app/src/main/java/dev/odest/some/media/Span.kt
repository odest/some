package dev.odest.some.media

import dev.odest.some.player.formatTime
import kotlin.math.abs
import kotlin.math.roundToLong

/** The shortest part that can be kept, in seconds. */
private const val SHORTEST = 0.5

/** How far a press moves an end that can be anywhere, in seconds. */
internal const val NUDGE = 0.1

/** How close to the end it counts as being there, in seconds. */
internal const val AT_END = 0.05

/**
 * The part of a file that is kept, in seconds.
 *
 * @property length How long the file is.
 * @property starts Where the part can start, or nothing if it can anywhere.
 */
internal data class Span(val length: Double, val starts: List<Double>, val from: Double, val until: Double) {

    /** All of a file that is [length] long. */
    constructor(length: Double, starts: List<Double>) : this(length, starts, starts.firstOrNull() ?: 0.0, length)

    private val first get() = starts.firstOrNull() ?: 0.0

    /** How long it is, between its ends as they are shown. */
    val seconds get() = tenths(until) - tenths(from)

    /** Whether nothing would be cut off. */
    val isWhole get() = from <= first && until >= length

    /** Where it can start, up to the last place that leaves enough of it. */
    private val fitting: List<Double>
        get() = starts.takeWhile { it <= until - SHORTEST }.ifEmpty { starts.take(1) }

    private fun startAnywhere(second: Double) =
        copy(from = tenths(second).coerceAtMost(until - SHORTEST).coerceAtLeast(0.0))

    /** Starts it as close to [second] as it can. */
    fun startNear(second: Double): Span {
        val nearest = fitting.minByOrNull { abs(it - second) } ?: return startAnywhere(second)
        return copy(from = nearest)
    }

    /** Starts it so that what is at [second] is in it. */
    fun startWith(second: Double): Span {
        if (starts.isEmpty()) return startAnywhere(second)
        // What is shown of a time is rounded, and is typed so.
        return copy(from = fitting.lastOrNull { it <= second + NUDGE / 2 } ?: first)
    }

    fun endAt(second: Double): Span {
        val end = if (second > length - AT_END) length else tenths(second)
        return copy(until = end.coerceAtLeast(from + SHORTEST).coerceAtMost(length))
    }

    /** Moves its start by [seconds], and at least to the next place where it can be. */
    fun moveStart(seconds: Double): Span {
        val to = from + seconds
        if (starts.isEmpty()) return startAnywhere(to)
        val next = if (seconds > 0) {
            // The last one, where there is none so far
            fitting.firstOrNull { it > from && it >= to } ?: fitting.last()
        } else {
            fitting.lastOrNull { it < from && it <= to } ?: first
        }
        return copy(from = if (seconds > 0) next.coerceAtLeast(from) else next)
    }

    fun moveEnd(seconds: Double): Span = endAt(until + seconds)
}

private fun tenths(second: Double) = (second * 10).roundToLong() / 10.0

/** [seconds] with their tenths, such as "1:02:03.4". */
internal fun exactTime(seconds: Double): String {
    val tenths = (seconds.coerceAtLeast(0.0) * 10).roundToLong()
    return "${formatTime(tenths / 10 * 1_000)}.${tenths % 10}"
}

/** The seconds that somebody typed, such as "1:02.4", "62.4", or "62,4", or null if it is no time. */
internal fun readTime(text: String): Double? {
    val parts = text.trim().replace(',', '.').split(':')
    if (parts.size > 3) return null
    return parts.fold(0.0) { whole, part ->
        if (part.any { it !in '0'..'9' && it != '.' }) return null
        whole * 60 + (part.toDoubleOrNull() ?: return null)
    }
}
