package dev.odest.some.ui.components

import android.icu.text.RelativeDateTimeFormatter
import java.util.Locale

/** Relative upload time in the app's language, including on older Android versions. */
internal fun uploadTimeFormatter(locale: Locale): RelativeDateTimeFormatter =
    RelativeDateTimeFormatter.getInstance(android.icu.util.ULocale.forLocale(locale), null,
        RelativeDateTimeFormatter.Style.SHORT, android.icu.text.DisplayContext.CAPITALIZATION_NONE)

internal fun relativeUploadTime(publishedAt: Long, now: Long, formatter: RelativeDateTimeFormatter): String {
    val minutes = ((now - publishedAt).coerceAtLeast(0) / 60_000).coerceAtLeast(1).toDouble()
    val (amount, unit) = when {
        minutes < 60 -> minutes to RelativeDateTimeFormatter.RelativeUnit.MINUTES
        minutes < 1_440 -> minutes / 60 to RelativeDateTimeFormatter.RelativeUnit.HOURS
        minutes < 10_080 -> minutes / 1_440 to RelativeDateTimeFormatter.RelativeUnit.DAYS
        minutes < 43_200 -> minutes / 10_080 to RelativeDateTimeFormatter.RelativeUnit.WEEKS
        minutes < 525_600 -> minutes / 43_200 to RelativeDateTimeFormatter.RelativeUnit.MONTHS
        else -> minutes / 525_600 to RelativeDateTimeFormatter.RelativeUnit.YEARS
    }
    return formatter.format(kotlin.math.floor(amount), RelativeDateTimeFormatter.Direction.LAST, unit)
}
