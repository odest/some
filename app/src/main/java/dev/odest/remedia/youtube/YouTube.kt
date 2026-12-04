package dev.odest.remedia.youtube

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.schabi.newpipe.extractor.ListExtractor
import org.schabi.newpipe.extractor.NewPipe
import org.schabi.newpipe.extractor.Page
import org.schabi.newpipe.extractor.ServiceList
import org.schabi.newpipe.extractor.exceptions.ExtractionException
import org.schabi.newpipe.extractor.localization.ContentCountry
import org.schabi.newpipe.extractor.localization.Localization
import org.schabi.newpipe.extractor.stream.StreamInfo
import org.schabi.newpipe.extractor.stream.StreamInfoItem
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

/** One page of live streams, and where the next one starts. */
class LiveStreamsPage internal constructor(
    val streams: List<LiveStream>,
    internal val next: Page?,
) {
    val hasNext: Boolean get() = next != null
}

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

    /** The HLS manifest URL of the live stream at [streamUrl]. */
    suspend fun liveHlsUrl(streamUrl: String): String = withContext(Dispatchers.IO) {
        initialized
        StreamInfo.getInfo(ServiceList.YouTube, streamUrl).hlsUrl
            .ifEmpty { throw ExtractionException("No HLS manifest for $streamUrl") }
    }
}
