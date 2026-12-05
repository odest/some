package dev.odest.remedia.youtube

import com.metrolist.innertubex.InnerTube
import com.metrolist.innertubex.cipher.PlayerConfigRepository
import com.metrolist.innertubex.cipher.RemotePlayerConfigStore
import com.metrolist.innertubex.cipher.YouTubeCipherService
import com.metrolist.innertubex.extraction.AudioQuality
import com.metrolist.innertubex.extraction.ContentHints
import com.metrolist.innertubex.extraction.InnerTubeExtractor
import com.metrolist.innertubex.extraction.YtConfigParserImpl
import com.metrolist.innertubex.models.YouTubeClient
import com.metrolist.innertubex.models.YouTubeLocale
import io.ktor.client.HttpClient
import io.ktor.client.engine.okhttp.OkHttp
import io.ktor.client.plugins.contentnegotiation.ContentNegotiation
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.isSuccess
import io.ktor.serialization.kotlinx.json.json
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import java.io.IOException
import java.util.Locale

/** A song on YouTube Music. */
data class MusicTrack(
    val videoId: String,
    val title: String,
    /** The artists, joined for display, or null if YouTube Music doesn't name any. */
    val artists: String?,
    /** The album, or null where YouTube Music doesn't name it, as on the trending shelf. */
    val album: String?,
    /** A small cover, fit for a list row. */
    val thumbnailUrl: String?,
    /** A cover big enough for the full player. */
    val artworkUrl: String?,
    /** Length in seconds, or null when YouTube Music doesn't show it. */
    val durationSeconds: Long?,
)

/**
 * A song's audio as YouTube serves it. Fetch [url] with [headers]. When [requireBoundedRange] is
 * set, YouTube only answers range requests of at most [rangeChunkSizeBytes].
 */
class MusicAudioStream(
    val url: String,
    val headers: Map<String, String>,
    val mimeType: String?,
    val requireBoundedRange: Boolean,
    val rangeChunkSizeBytes: Long,
    /** When [url] stops working, in epoch milliseconds, or null if YouTube doesn't say. */
    val expiresAtMs: Long?,
    /** The InnerTube client the stream was extracted with, for diagnostics. */
    val clientName: String,
)

/** One page of song search results, and where the next one starts. */
class MusicSearchPage internal constructor(
    val tracks: List<MusicTrack>,
    internal val continuation: String?,
) {
    val hasNext: Boolean get() = continuation != null
}

/** One page of a song's radio, and where the next one starts. */
class RadioPage internal constructor(
    val tracks: List<MusicTrack>,
    internal val playlistId: String,
    internal val continuation: String?,
) {
    val hasNext: Boolean get() = continuation != null
}

/** Fetches YouTube Music content anonymously through InnerTubeX. */
object YouTubeMusic {

    /** YouTube Music's explore page, whose first song shelf is "Trending". */
    private const val EXPLORE_BROWSE_ID = "FEmusic_explore"

    /** Search parameters that keep the results to songs, as YouTube Music's "Songs" chip does. */
    private const val SONGS_SEARCH_PARAMS = "EgWKAQIIAWoMEA4QChADEAQQCRAF"

    /** Cover sizes in Google's image URLs, such as "=w120-h120-l90-rj". */
    private val COVER_SIZE = Regex("=w\\d+-h\\d+")

    /** A run reading like "3:45" or "1:02:03". */
    private val DURATION = Regex("^\\d+(:\\d{2})+$")

    // InnerTubeX sends its request bodies as serializable classes and leaves the JSON setup to us.
    private val httpClient by lazy {
        HttpClient(OkHttp) {
            install(ContentNegotiation) {
                json(Json { ignoreUnknownKeys = true; explicitNulls = false; encodeDefaults = true })
            }
        }
    }

    // Content follows the device's language and region, as on the YouTube side.
    private val innerTube by lazy {
        InnerTube(httpClient).apply {
            val locale = Locale.getDefault()
            this.locale = YouTubeLocale(gl = locale.country.ifEmpty { "US" }, hl = locale.language.ifEmpty { "en" })
        }
    }

    private val extractor by lazy {
        val configStore = RemotePlayerConfigStore(httpClient, PlayerConfigRepository.disabled())
        val cipher = YouTubeCipherService(httpClient, configStore)
        InnerTubeExtractor(
            configParser = YtConfigParserImpl(httpClient, innerTube, configStore, cipherService = cipher),
            cipherService = cipher,
            innerTube = innerTube,
        )
    }

    /**
     * The songs on YouTube Music's "Trending" shelf. The shelf is told apart by its items, not its
     * title, since the title follows the language: it is the first shelf of songs on the page.
     */
    suspend fun trending(): List<MusicTrack> = withContext(Dispatchers.IO) {
        val root = innerTube.browse(YouTubeClient.WEB_REMIX, browseId = EXPLORE_BROWSE_ID).json()
        root.path("contents", "singleColumnBrowseResultsRenderer", "tabs").array()
            .flatMap { it.path("tabRenderer", "content", "sectionListRenderer", "contents").array() }
            .asSequence()
            .mapNotNull { it.path("musicCarouselShelfRenderer") }
            .map { shelf -> shelf.path("contents").array().mapNotNull { it.path("musicResponsiveListItemRenderer")?.toTrack() } }
            .firstOrNull { it.isNotEmpty() }
            ?: throw IOException("No song shelf on YouTube Music's explore page")
    }

    /** The first page of songs matching [query]. */
    suspend fun search(query: String): MusicSearchPage = withContext(Dispatchers.IO) {
        val root = innerTube.search(YouTubeClient.WEB_REMIX, query, SONGS_SEARCH_PARAMS).json()
        val shelves = root.path("contents", "tabbedSearchResultsRenderer", "tabs").array()
            .flatMap { it.path("tabRenderer", "content", "sectionListRenderer", "contents").array() }
            .mapNotNull { it.path("musicShelfRenderer") }
        // No shelf means nothing matched.
        shelves.firstOrNull()?.toSearchPage() ?: MusicSearchPage(emptyList(), continuation = null)
    }

    /** The page of songs that follows [page]. */
    suspend fun searchAfter(page: MusicSearchPage): MusicSearchPage = withContext(Dispatchers.IO) {
        val continuation = checkNotNull(page.continuation) { "No page after the last one" }
        val root = innerTube.search(YouTubeClient.WEB_REMIX, null, null, continuation).json()
        root.path("continuationContents", "musicShelfContinuation")?.toSearchPage()
            ?: MusicSearchPage(emptyList(), continuation = null)
    }

    /**
     * The first page of the radio YouTube Music plays after the song with [videoId]: songs like
     * it, without the song itself. The radio is the song's watch playlist, "RDAMVM" and its ID,
     * as ytmusicapi and YouTube Music's own client ask for it.
     */
    suspend fun radio(videoId: String): RadioPage = withContext(Dispatchers.IO) {
        val playlistId = "RDAMVM$videoId"
        val root = innerTube.next(YouTubeClient.WEB_REMIX, videoId, playlistId, null, null, RADIO_PARAMS, null).json()
        val panel = root.path(
            "contents", "singleColumnMusicWatchNextResultsRenderer", "tabbedRenderer",
            "watchNextTabbedResultsRenderer", "tabs",
        ).array().firstNotNullOfOrNull {
            it.path("tabRenderer", "content", "musicQueueRenderer", "content", "playlistPanelRenderer")
        } ?: throw IOException("No radio for $videoId")
        panel.toRadioPage(playlistId).let { page ->
            RadioPage(page.tracks.filter { it.videoId != videoId }, playlistId, page.continuation)
        }
    }

    /**
     * The song with [videoId], such as one from a shared link: the first entry of its watch
     * queue, which is the song itself.
     */
    suspend fun track(videoId: String): MusicTrack = withContext(Dispatchers.IO) {
        val root = innerTube.next(YouTubeClient.WEB_REMIX, videoId, null, null, null, null, null).json()
        root.path(
            "contents", "singleColumnMusicWatchNextResultsRenderer", "tabbedRenderer",
            "watchNextTabbedResultsRenderer", "tabs",
        ).array().firstNotNullOfOrNull {
            it.path("tabRenderer", "content", "musicQueueRenderer", "content", "playlistPanelRenderer")
        }?.toRadioPage(playlistId = "")?.tracks?.firstOrNull { it.videoId == videoId }
            ?: throw IOException("No song $videoId")
    }

    /** The page of the radio that follows [page]. */
    suspend fun radioAfter(page: RadioPage): RadioPage = withContext(Dispatchers.IO) {
        val continuation = checkNotNull(page.continuation) { "No page after the last one" }
        val root = innerTube.next(YouTubeClient.WEB_REMIX, null, page.playlistId, null, null, RADIO_PARAMS, continuation).json()
        root.path("continuationContents", "playlistPanelContinuation")?.toRadioPage(page.playlistId)
            ?: RadioPage(emptyList(), page.playlistId, continuation = null)
    }

    /**
     * The audio of the song with [videoId]. SABR streams are left out, since ExoPlayer can't play
     * them on its own.
     */
    suspend fun audioStream(videoId: String): MusicAudioStream = audioStream(videoId, AudioQuality.HIGH)

    /**
     * The best M4A (AAC) audio of the song with [videoId], for saving as a file the device's
     * players and media scanner read as is.
     */
    suspend fun m4aStream(videoId: String): MusicAudioStream = audioStream(videoId, AudioQuality.MP4)

    private suspend fun audioStream(videoId: String, quality: AudioQuality): MusicAudioStream = withContext(Dispatchers.IO) {
        val stream = extractor.extract(
            videoId = videoId,
            hints = ContentHints(wantVideo = false).withStreamCapabilities(allowSabr = false),
            audioQuality = quality,
        ) ?: throw IOException("No playable audio for $videoId")
        MusicAudioStream(
            url = stream.audioUrl,
            headers = stream.headers,
            mimeType = stream.mimeType,
            requireBoundedRange = stream.requireBoundedRange,
            rangeChunkSizeBytes = stream.rangeChunkSizeBytes,
            expiresAtMs = stream.expiresAt?.toEpochMilliseconds(),
            clientName = stream.clientName,
        )
    }

    private suspend fun HttpResponse.json(): JsonElement {
        if (!status.isSuccess()) throw IOException("YouTube Music answered $status")
        return Json.parseToJsonElement(bodyAsText())
    }

    /** A shelf of search results, or its continuation; both list songs the same way. */
    private fun JsonElement.toSearchPage(): MusicSearchPage {
        val items = path("contents").array()
        return MusicSearchPage(
            tracks = items.mapNotNull { it.path("musicResponsiveListItemRenderer")?.toTrack() },
            continuation = path("continuations").array().firstNotNullOfOrNull {
                it.path("nextContinuationData", "continuation").string()
            } ?: items.firstNotNullOfOrNull {
                it.path("continuationItemRenderer", "continuationEndpoint", "continuationCommand", "token").string()
            },
        )
    }

    /** A radio's queue panel, or its continuation; both list songs the same way. */
    private fun JsonElement.toRadioPage(playlistId: String) = RadioPage(
        tracks = path("contents").array().mapNotNull { item ->
            // Some songs come wrapped, with their music video as the alternative.
            (item.path("playlistPanelVideoRenderer")
                ?: item.path("playlistPanelVideoWrapperRenderer", "primaryRenderer", "playlistPanelVideoRenderer"))
                ?.toQueueTrack()
        },
        playlistId = playlistId,
        continuation = path("continuations").array().firstNotNullOfOrNull {
            (it.path("nextRadioContinuationData") ?: it.path("nextContinuationData"))?.path("continuation").string()
        },
    )

    /** A song in a queue panel. Its byline reads like "Artist • Album • 2023". */
    private fun JsonElement.toQueueTrack(): MusicTrack? {
        val videoId = path("videoId").string() ?: return null
        val title = path("title", "runs").array().joinToString("") { it.path("text").string().orEmpty() }
            .takeIf { it.isNotBlank() } ?: return null
        val thumbnail = path("thumbnail", "thumbnails").array()
            .maxByOrNull { it.path("width").string()?.toIntOrNull() ?: 0 }
            ?.path("url").string()
        return MusicTrack(
            videoId = videoId,
            title = title,
            artists = path("longBylineText", "runs").array().artists(),
            album = path("longBylineText", "runs").array().album(),
            thumbnailUrl = thumbnail,
            artworkUrl = thumbnail?.replace(COVER_SIZE, "=w544-h544"),
            durationSeconds = path("lengthText", "runs").array().firstOrNull()?.path("text").string()?.toSeconds(),
        )
    }

    /** A song row. Its second column reads like "Artist • Album • 3:45" or "Artist • 1.2M views". */
    private fun JsonElement.toTrack(): MusicTrack? {
        val columns = path("flexColumns").array()
            .map { it.path("musicResponsiveListItemFlexColumnRenderer", "text", "runs").array() }
        val titleRun = columns.firstOrNull()?.firstOrNull() ?: return null
        val title = titleRun.path("text").string() ?: return null
        val videoId = path("playlistItemData", "videoId").string()
            ?: titleRun.path("navigationEndpoint", "watchEndpoint", "videoId").string()
            ?: return null

        val artists = columns.getOrNull(1).orEmpty().artists()
        val duration = columns.flatten()
            .mapNotNull { it.path("text").string() }
            .lastOrNull { DURATION.matches(it) }
            ?.toSeconds()
        val thumbnail = path("thumbnail", "musicThumbnailRenderer", "thumbnail", "thumbnails").array()
            .maxByOrNull { it.path("width").string()?.toIntOrNull() ?: 0 }
            ?.path("url").string()

        return MusicTrack(
            videoId = videoId,
            title = title,
            artists = artists,
            album = columns.getOrNull(1).orEmpty().album(),
            thumbnailUrl = thumbnail,
            // Google's image server scales covers to the size the URL asks for.
            artworkUrl = thumbnail?.replace(COVER_SIZE, "=w544-h544"),
            durationSeconds = duration,
        )
    }

    private val ARTIST_PAGE_TYPES = setOf("MUSIC_PAGE_TYPE_ARTIST", "MUSIC_PAGE_TYPE_USER_CHANNEL")

    private const val ALBUM_PAGE_TYPE = "MUSIC_PAGE_TYPE_ALBUM"

    /** Radio mode for a song's watch playlist, as ytmusicapi sends it. */
    private const val RADIO_PARAMS = "wAEB"

    /**
     * The artists in a byline's runs, joined, or null if it names none. Artists are the runs that
     * link to an artist page; artists without a page aren't links, so they are then the text
     * before the first dot.
     */
    private fun List<JsonElement>.artists(): String? = filter { it.pageType() in ARTIST_PAGE_TYPES }
        .mapNotNull { it.path("text").string() }
        .joinToString(", ")
        .ifEmpty { joinToString("") { it.path("text").string().orEmpty() }.substringBefore(" • ") }
        .takeIf { it.isNotBlank() }

    /** The album in a byline's runs: the run that links to an album page. */
    private fun List<JsonElement>.album(): String? = firstOrNull { it.pageType() == ALBUM_PAGE_TYPE }
        ?.path("text").string()

    private fun JsonElement.pageType(): String? = path(
        "navigationEndpoint", "browseEndpoint", "browseEndpointContextSupportedConfigs",
        "browseEndpointContextMusicConfig", "pageType",
    ).string()

    /** "3:45" or "1:02:03" in seconds, or null if it reads otherwise. */
    private fun String.toSeconds(): Long? =
        takeIf { DURATION.matches(it) }?.split(':')?.fold(0L) { total, part -> total * 60 + part.toLong() }

    private fun JsonElement?.path(vararg keys: String): JsonElement? =
        keys.fold(this) { element, key -> (element as? JsonObject)?.get(key) }

    private fun JsonElement?.array(): List<JsonElement> = (this as? JsonArray).orEmpty()

    private fun JsonElement?.string(): String? = (this as? JsonPrimitive)?.contentOrNull
}
