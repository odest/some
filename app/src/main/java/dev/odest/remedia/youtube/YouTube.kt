package dev.odest.remedia.youtube

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.schabi.newpipe.extractor.InfoItem
import org.schabi.newpipe.extractor.ListExtractor
import org.schabi.newpipe.extractor.NewPipe
import org.schabi.newpipe.extractor.Page
import org.schabi.newpipe.extractor.ServiceList
import org.schabi.newpipe.extractor.exceptions.ExtractionException
import org.schabi.newpipe.extractor.localization.ContentCountry
import org.schabi.newpipe.extractor.linkhandler.SearchQueryHandler
import org.schabi.newpipe.extractor.localization.Localization
import org.schabi.newpipe.extractor.search.SearchInfo
import org.schabi.newpipe.extractor.services.youtube.YoutubeParsingHelper
import org.schabi.newpipe.extractor.services.youtube.linkHandler.YoutubeSearchQueryHandlerFactory
import org.schabi.newpipe.extractor.stream.StreamInfo
import org.schabi.newpipe.extractor.stream.StreamInfoItem
import org.schabi.newpipe.extractor.stream.StreamType
import java.util.Locale

/** A live stream as listed by YouTube. */
data class LiveStream(
    val url: String,
    val title: String,
    val channelName: String?,
    val thumbnailUrl: String?,
    /** Number of people watching, or null if YouTube doesn't report it. */
    val viewerCount: Long?,
)

/** A video or live stream found by a search. */
data class YouTubeVideo(
    val url: String,
    val title: String,
    val channelName: String?,
    val thumbnailUrl: String?,
    val isLive: Boolean,
    /** Length in seconds, or null for live streams and when YouTube doesn't report it. */
    val durationSeconds: Long?,
    /** Views, or for live streams the number of people watching; null if YouTube doesn't report it. */
    val viewCount: Long?,
    /** When it was uploaded, in YouTube's own words, such as "2 days ago". */
    val uploaded: String?,
)

/** One page of search results, and where the next one starts. */
class SearchPage internal constructor(
    val videos: List<YouTubeVideo>,
    internal val query: SearchQueryHandler,
    internal val next: Page?,
) {
    val hasNext: Boolean get() = next != null
}

/** One page of live streams, and where the next one starts. */
class LiveStreamsPage internal constructor(
    val streams: List<LiveStream>,
    internal val next: Page?,
) {
    val hasNext: Boolean get() = next != null
}

/** A video or live stream as the player needs it. */
class PlayableVideo(val hlsUrl: String, val title: String, val isLive: Boolean)

/** Fetches YouTube content anonymously through NewPipe Extractor. */
object YouTube {

    /** ID of YouTube's "Live" kiosk in NewPipe Extractor. */
    private const val LIVE_KIOSK_ID = "live"

    // Content follows the device's language and region.
    private val initialized by lazy {
        val locale = Locale.getDefault()
        val country = locale.country.takeIf { it.isNotEmpty() }?.let(::ContentCountry) ?: ContentCountry.DEFAULT
        NewPipe.init(OkHttpDownloader(), Localization.fromLocale(locale), country)
    }

    /** The first page of streams that are live now. */
    suspend fun liveStreams(): LiveStreamsPage = withContext(Dispatchers.IO) {
        initialized
        val extractor = ServiceList.YouTube.kioskList.getExtractorById(LIVE_KIOSK_ID, null)
        extractor.fetchPage()
        extractor.initialPage.toLiveStreamsPage()
    }

    /** The page of live streams that follows [page]. */
    suspend fun liveStreamsAfter(page: LiveStreamsPage): LiveStreamsPage = withContext(Dispatchers.IO) {
        initialized
        val next = checkNotNull(page.next) { "No page after the last one" }
        ServiceList.YouTube.kioskList.getExtractorById(LIVE_KIOSK_ID, next).getPage(next).toLiveStreamsPage()
    }

    private fun ListExtractor.InfoItemsPage<*>.toLiveStreamsPage() = LiveStreamsPage(
        streams = items
            .filterIsInstance<StreamInfoItem>()
            .map { item ->
                LiveStream(
                    url = item.url,
                    title = item.name,
                    channelName = item.uploaderName?.takeIf { it.isNotBlank() },
                    thumbnailUrl = item.thumbnails.maxByOrNull { it.height }?.url,
                    viewerCount = item.viewCount.takeIf { it >= 0 },
                )
            },
        next = nextPage?.takeIf { hasNextPage() },
    )

    /**
     * The first page of videos and live streams matching [query]. Channels and playlists are left
     * out, since only videos can be played.
     */
    suspend fun search(query: String): SearchPage = withContext(Dispatchers.IO) {
        initialized
        val handler = ServiceList.YouTube.searchQHFactory
            .fromQuery(query, listOf(YoutubeSearchQueryHandlerFactory.VIDEOS), "")
        val info = SearchInfo.getInfo(ServiceList.YouTube, handler)
        SearchPage(
            videos = info.relatedItems.toVideos(),
            query = handler,
            next = info.nextPage?.takeIf { info.hasNextPage() },
        )
    }

    /** The page of search results that follows [page]. */
    suspend fun searchAfter(page: SearchPage): SearchPage = withContext(Dispatchers.IO) {
        initialized
        val next = checkNotNull(page.next) { "No page after the last one" }
        val items = SearchInfo.getMoreItems(ServiceList.YouTube, page.query, next)
        SearchPage(
            videos = items.items.toVideos(),
            query = page.query,
            next = items.nextPage?.takeIf { items.hasNextPage() },
        )
    }

    /** What YouTube suggests searching for as [query] is being typed. */
    suspend fun searchSuggestions(query: String): List<String> = withContext(Dispatchers.IO) {
        initialized
        ServiceList.YouTube.suggestionExtractor.suggestionList(query)
    }

    private fun List<InfoItem>.toVideos(): List<YouTubeVideo> = filterIsInstance<StreamInfoItem>()
        .filter { it.streamType == StreamType.VIDEO_STREAM || it.streamType == StreamType.LIVE_STREAM }
        .map { item ->
            val isLive = item.streamType == StreamType.LIVE_STREAM
            YouTubeVideo(
                url = item.url,
                title = item.name,
                channelName = item.uploaderName?.takeIf { it.isNotBlank() },
                thumbnailUrl = item.thumbnails.maxByOrNull { it.height }?.url,
                isLive = isLive,
                durationSeconds = item.duration.takeIf { !isLive && it > 0 },
                viewCount = item.viewCount.takeIf { it >= 0 },
                uploaded = item.textualUploadDate?.takeIf { it.isNotBlank() },
            )
        }

    /**
     * The video or live stream at [streamUrl], ready to play. YouTube serves an adaptive HLS
     * manifest for both, with every quality in it.
     */
    suspend fun playableVideo(streamUrl: String): PlayableVideo = withContext(Dispatchers.IO) {
        initialized
        val info = StreamInfo.getInfo(ServiceList.YouTube, streamUrl)
        PlayableVideo(
            hlsUrl = info.hlsUrl.ifEmpty { throw ExtractionException("No HLS manifest for $streamUrl") },
            title = info.name,
            isLive = info.streamType == StreamType.LIVE_STREAM,
        )
    }

    /**
     * The User-Agent YouTube expects when fetching [url], or null for the player's default.
     * Streams for the visionOS client must be fetched as that client, as NewPipe does.
     */
    fun userAgentFor(url: String): String? =
        if (YoutubeParsingHelper.isVisionOsStreamingUrl(url)) YoutubeParsingHelper.getVisionOsUserAgent(null) else null
}
