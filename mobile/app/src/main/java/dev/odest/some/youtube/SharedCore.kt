package dev.odest.some.youtube

import dev.odest.some.core.Core
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.util.Locale

/** The core both of Some's apps reach YouTube and YouTube Music with. */
internal object SharedCore {

    /** The core and the locale it was made for, or null before it is first asked. */
    private var current: Pair<Locale, Core>? = null

    /**
     * The core for the app's language and region, which are the device's unless a language is
     * picked in Settings, so a change is picked up on the next request.
     */
    private fun current(): Core = synchronized(this) {
        val locale = Locale.getDefault()
        current?.takeIf { it.first == locale }?.second
            ?: Core(
                region = contentRegion(locale).ifEmpty { "US" },
                language = locale.language.ifEmpty { "en" },
            ).also { current = locale to it }
    }

    /** What the core answers to [question]. It waits for YouTube, so it is asked on a thread made for that. */
    suspend fun <T> ask(question: Core.() -> T): T = withContext(Dispatchers.IO) { current().question() }
}
