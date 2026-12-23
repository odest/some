package dev.odest.some.share

import java.net.URI

/** What a shared YouTube or YouTube Music link points to. */
sealed interface YouTubeLink {
    val videoId: String

    /** A song on YouTube Music, from a music.youtube.com link. */
    data class Song(override val videoId: String) : YouTubeLink

    /** A video or live stream on YouTube. */
    data class Video(override val videoId: String) : YouTubeLink {
        /** The page URL the video player opens. */
        val url: String get() = "https://www.youtube.com/watch?v=$videoId"
    }
}

/** A URL inside shared text, which often holds a title around the link. */
private val URL = Regex("https?://\\S+", RegexOption.IGNORE_CASE)

/** Longer than any YouTube link; anything this long typed in search is searched as text. */
private const val MAX_TYPED_LINK_LENGTH = 2048

/** YouTube's video IDs: 11 characters of URL-safe Base64. */
private val VIDEO_ID = Regex("[A-Za-z0-9_-]{11}")

/** Paths that carry the video ID as their second segment, such as "/shorts/<id>". */
private val ID_PATHS = setOf("shorts", "live", "embed", "v")

/**
 * The first YouTube or YouTube Music video in [text], a link or text with one in it, or null if
 * there is none. Playlists, channels and other pages aren't videos.
 */
fun parseYouTubeLink(text: String): YouTubeLink? = URL.findAll(text).firstNotNullOfOrNull { match ->
    val uri = runCatching { URI(match.value.trimEnd('.', ',', ')', '"', '\'')) }.getOrNull() ?: return@firstNotNullOfOrNull null
    val host = uri.host?.lowercase()?.removePrefix("www.")?.removePrefix("m.") ?: return@firstNotNullOfOrNull null
    val segments = uri.path.orEmpty().split('/').filter { it.isNotEmpty() }
    val videoId = when (host) {
        "youtu.be" -> segments.firstOrNull()
        "youtube.com", "music.youtube.com" -> when {
            segments.firstOrNull() == "watch" -> uri.query("v")
            segments.firstOrNull() in ID_PATHS -> segments.getOrNull(1)
            else -> null
        }
        else -> null
    }?.takeIf { VIDEO_ID.matches(it) } ?: return@firstNotNullOfOrNull null
    if (host == "music.youtube.com") YouTubeLink.Song(videoId) else YouTubeLink.Video(videoId)
}

/**
 * The video [text] links to, if all of it is a YouTube or YouTube Music link, as typed or pasted
 * into the search field; null if it is anything else, which is then searched as text. The scheme
 * may be left out, as in "youtu.be/<id>".
 *
 * Only the video ID is taken from it, and only once it is checked to be one, so nothing else from
 * what was typed reaches the player.
 */
fun parseTypedYouTubeLink(text: String): YouTubeLink? {
    val typed = text.trim()
    if (typed.isEmpty() || typed.length > MAX_TYPED_LINK_LENGTH || typed.any(Char::isWhitespace)) return null
    // Other schemes, such as "javascript:" or "intent:", become a host no YouTube link has.
    val url = if (typed.contains("://")) typed else "https://$typed"
    if (!url.startsWith("http://", ignoreCase = true) && !url.startsWith("https://", ignoreCase = true)) return null
    return parseYouTubeLink(url)
}

private fun URI.query(name: String): String? = rawQuery?.split('&')
    ?.map { it.split('=', limit = 2) }
    ?.firstOrNull { it.first() == name }
    ?.getOrNull(1)
