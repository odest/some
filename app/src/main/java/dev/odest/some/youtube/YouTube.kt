package dev.odest.some.youtube

import android.content.res.Resources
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
import org.schabi.newpipe.extractor.exceptions.ContentNotAvailableException
import org.schabi.newpipe.extractor.services.youtube.YoutubeParsingHelper
import org.schabi.newpipe.extractor.services.youtube.YoutubeStreamHelper
import org.schabi.newpipe.extractor.services.youtube.linkHandler.YoutubeSearchQueryHandlerFactory
import org.schabi.newpipe.extractor.stream.StreamInfo
import org.schabi.newpipe.extractor.stream.StreamInfoItem
import org.schabi.newpipe.extractor.channel.ChannelInfoItem
import org.schabi.newpipe.extractor.playlist.PlaylistInfo
import org.schabi.newpipe.extractor.playlist.PlaylistInfoItem
import org.schabi.newpipe.extractor.stream.StreamSegment
import org.schabi.newpipe.extractor.stream.StreamType
import java.io.IOException
import java.time.Instant
import java.util.Locale
import org.schabi.newpipe.extractor.MediaFormat
import org.schabi.newpipe.extractor.stream.AudioStream
import org.schabi.newpipe.extractor.stream.AudioTrackType
import org.schabi.newpipe.extractor.stream.DeliveryMethod
import org.schabi.newpipe.extractor.stream.Frameset
import org.schabi.newpipe.extractor.stream.Stream
import org.schabi.newpipe.extractor.stream.VideoStream

/**
 * The region YouTube content is for: the app language's, or the device's when the language picked
 * in Settings, such as plain "tr", names none. Empty if neither does.
 */
internal fun contentRegion(locale: Locale): String =
    locale.country.ifEmpty { Resources.getSystem().configuration.locales[0].country }

/** A live stream as listed by YouTube. */
data class LiveStream(
    val url: String,
    val title: String,
    val channelName: String?,
    /** The channel's picture, or null if YouTube doesn't give one. */
    val channelAvatarUrl: String?,
    val thumbnailUrl: String?,
    /** Number of people watching, or null if YouTube doesn't report it. */
    val viewerCount: Long?,
    val channelUrl: String? = null,
)

/** A video or live stream found by a search. */
data class YouTubeVideo(
    val url: String,
    val title: String,
    val channelName: String?,
    /** The channel's picture, or null if it isn't known (yet). */
    val channelAvatarUrl: String?,
    val thumbnailUrl: String?,
    val isLive: Boolean,
    /** Length in seconds, or null for live streams and when YouTube doesn't report it. */
    val durationSeconds: Long?,
    /** Views, or for live streams the number of people watching; null if YouTube doesn't report it. */
    val viewCount: Long?,
    /** When it was uploaded, in YouTube's own words, such as "2 days ago". */
    val uploaded: String?,
    val channelUrl: String? = null,
    /** When it was uploaded, in epoch milliseconds, so the app can word it in its own language; null if unknown. */
    val publishedAt: Long? = null,
)

/** Something a YouTube search finds: a video or live stream, a channel, or a playlist. */
sealed interface SearchItem {
    /** Tells results apart, since result pages can overlap. */
    val url: String

    data class Video(val video: YouTubeVideo) : SearchItem {
        override val url: String get() = video.url
    }


    /**
     * @property avatarUrl The channel's picture, or null if YouTube gives none.
     * @property subscriberCount Null if YouTube doesn't report it.
     * @property description The start of the channel's description, or null if it has none.
     * @property isVerified Whether YouTube marks the channel as verified.
     */
    data class Channel(
        override val url: String,
        val name: String,
        val avatarUrl: String?,
        val subscriberCount: Long?,
        val description: String?,
        val isVerified: Boolean,
    ) : SearchItem {
        /** The channel's ID, from its URL, or null if the URL doesn't hold one. */
        val channelId: String?
            get() = url.substringAfter("/channel/", "").substringBefore('/').substringBefore('?').ifEmpty { null }
    }

    /**
     * A playlist, which may be a podcast, or a mix YouTube puts together from a video.
     *
     * @property thumbnailWidth The cover's width in pixels, or 0 if unknown; with
     *   [thumbnailHeight], it tells a square cover, such as a podcast's, from a video's frame.
     * @property channelName Who made it, or null if YouTube names no one, as for mixes.
     * @property videoCount Null if YouTube doesn't report it, as for mixes, which have no end.
     * @property isMix Whether YouTube made it from a video, rather than someone putting it together.
     */
    data class Playlist(
        override val url: String,
        val title: String,
        val thumbnailUrl: String?,
        val thumbnailWidth: Int,
        val thumbnailHeight: Int,
        val channelName: String?,
        val channelUrl: String?,
        val videoCount: Long?,
        val isMix: Boolean,
    ) : SearchItem
}

/** A kind of YouTube search result that the search can be narrowed to, with NewPipe's filter for it. */
enum class SearchKind(internal val filter: String) {
    /** Videos and live streams. */
    VIDEOS(YoutubeSearchQueryHandlerFactory.VIDEOS),
    CHANNELS(YoutubeSearchQueryHandlerFactory.CHANNELS),
    PLAYLISTS(YoutubeSearchQueryHandlerFactory.PLAYLISTS),
}

/** One page of search results, and where the next one starts. */
class SearchPage internal constructor(
    val items: List<SearchItem>,
    internal val query: SearchQueryHandler,
    internal val next: Page?,
) {
    /** The videos and live streams among the results. */
    val videos: List<YouTubeVideo> get() = items.mapNotNull { (it as? SearchItem.Video)?.video }

    val hasNext: Boolean get() = next != null
}

/** One page of live streams, and where the next one starts. */
class LiveStreamsPage internal constructor(
    val streams: List<LiveStream>,
    internal val next: Page?,
) {
    val hasNext: Boolean get() = next != null
}

/** One file of a [VideoDownload], fetched with [headers]. Its [itag] names YouTube's format. */
class DownloadStream(val url: String, val headers: Map<String, String>, val itag: Int)

/**
 * The files that make up a downloaded video: video and audio to mux, in that order, or a single
 * file that already holds both.
 */
class VideoDownload(val title: String, val parts: List<DownloadStream>)

/** Live streams can't be downloaded; they have no file, only a feed that keeps going. */
class LiveStreamDownloadException(url: String) : IOException("$url is live")

/** A video or Short from a subscribed channel's feed, and when it was published, if known. */
class FeedVideo(val video: YouTubeVideo, val publishedAt: Instant?, val isShort: Boolean)

/**
 * A video or live stream as the player needs it.
 *
 * @property videoId YouTube's ID of the video, as in its URL.
 * @property channelName The uploader's name, or null if YouTube gives none.
 * @property storyboard Frames to preview the seek bar with, or null if there are none, as for
 *   live streams.
 * @property chapters The video's chapters in order; empty if it has none.
 */
class PlayableVideo(
    val videoId: String,
    val hlsUrl: String,
    val title: String,
    val isLive: Boolean,
    val channelName: String?,
    val storyboard: Storyboard?,
    val chapters: List<Chapter>,
)

/**
 * A part of a video its uploader named, from a timestamp in its description.
 *
 * @property thumbnailUrl A frame from the chapter, or null if YouTube gives none.
 */
data class Chapter(val title: String, val startMs: Long, val thumbnailUrl: String?)

/**
 * The sharpest of the storyboards YouTube offers, such as 160x90 frames over 80x45 ones; they
 * cover the same frames. Null if there is none or it is malformed.
 */
private fun List<Frameset>.storyboard(): Storyboard? {
    val frames = filter { it.urls.isNotEmpty() }.maxByOrNull { it.frameWidth } ?: return null
    return runCatching {
        Storyboard(
            pageUrls = frames.urls,
            frameWidth = frames.frameWidth,
            frameHeight = frames.frameHeight,
            frameCount = frames.totalCount,
            frameDurationMs = frames.durationPerFrame,
            columns = frames.framesPerPageX,
            rows = frames.framesPerPageY,
        )
    }.getOrNull()
}

/** The chapters YouTube lists, in order, keeping one per start time. */
private fun List<StreamSegment>.chapters(): List<Chapter> =
    sortedBy { it.startTimeSeconds }
        .distinctBy { it.startTimeSeconds }
        .map { Chapter(title = it.title.orEmpty(), startMs = it.startTimeSeconds * 1_000L, thumbnailUrl = it.previewUrl) }

/** Fetches YouTube content anonymously through NewPipe Extractor. */
object YouTube {

    suspend fun channel(url: String) = withContext(Dispatchers.IO) {
        initialized
        org.schabi.newpipe.extractor.channel.ChannelInfo.getInfo(ServiceList.YouTube, url)
    }

    internal suspend fun channelItems(handler: org.schabi.newpipe.extractor.linkhandler.ListLinkHandler, page: Page? = null) = withContext(Dispatchers.IO) {
        initialized
        if (page == null) {
            val info = org.schabi.newpipe.extractor.channel.tabs.ChannelTabInfo.getInfo(ServiceList.YouTube, handler)
            BrowsePage(info.relatedItems, info.nextPage)
        } else {
            val info = org.schabi.newpipe.extractor.channel.tabs.ChannelTabInfo.getMoreItems(ServiceList.YouTube, handler, page)
            BrowsePage(info.items, info.nextPage)
        }
    }

    suspend fun playlist(url: String) = withContext(Dispatchers.IO) {
        initialized
        org.schabi.newpipe.extractor.playlist.PlaylistInfo.getInfo(ServiceList.YouTube, url)
    }

    internal suspend fun playlistAfter(url: String, page: Page) = withContext(Dispatchers.IO) {
        initialized
        val info = org.schabi.newpipe.extractor.playlist.PlaylistInfo.getMoreItems(ServiceList.YouTube, url, page)
        BrowsePage(info.items, info.nextPage)
    }

    internal fun videos(items: List<InfoItem>) = items.toVideos()

    /** ID of YouTube's "Live" kiosk in NewPipe Extractor. */
    private const val LIVE_KIOSK_ID = "live"

    /** The locale the content was last set up for, or null before NewPipe is set up. */
    private var contentLocale: Locale? = null

    /**
     * Sets up NewPipe on first use. Content follows the app's language and region, which are the
     * device's unless a language is picked in Settings, so a change is picked up on the next request.
     */
    private val initialized: Unit
        get() = synchronized(this) {
            val locale = Locale.getDefault()
            if (locale == contentLocale) return
            val country = contentRegion(locale).takeIf { it.isNotEmpty() }?.let(::ContentCountry) ?: ContentCountry.DEFAULT
            if (contentLocale == null) {
                NewPipe.init(OkHttpDownloader(), Localization.fromLocale(locale), country)
            } else {
                NewPipe.setupLocalization(Localization.fromLocale(locale), country)
            }
            contentLocale = locale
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
                    channelAvatarUrl = item.uploaderAvatars.maxByOrNull { it.height }?.url,
                    thumbnailUrl = item.thumbnails.maxByOrNull { it.height }?.url,
                    viewerCount = item.viewCount.takeIf { it >= 0 },
                    channelUrl = item.uploaderUrl,
                )
            },
        next = nextPage?.takeIf { hasNextPage() },
    )

    /** The first page of videos and live streams matching [query], without channels or playlists. */
    suspend fun search(query: String): SearchPage = search(query, SearchKind.VIDEOS)

    /** The first page of results of one [kind] matching [query], as YouTube's search filter gives them. */
    suspend fun search(query: String, kind: SearchKind): SearchPage = search(query, listOf(kind.filter))

    /**
     * The first page of everything matching [query], in YouTube's order: videos and live streams,
     * channels, and playlists.
     */
    suspend fun searchAll(query: String): SearchPage = search(query, emptyList())

    private suspend fun search(query: String, filters: List<String>): SearchPage = withContext(Dispatchers.IO) {
        initialized
        val handler = ServiceList.YouTube.searchQHFactory.fromQuery(query, filters, "")
        val info = SearchInfo.getInfo(ServiceList.YouTube, handler)
        SearchPage(
            items = info.relatedItems.toSearchItems(),
            query = handler,
            next = info.nextPage?.takeIf { info.hasNextPage() },
        )
    }

    /** The page of search results that follows [page], of the same kinds. */
    suspend fun searchAfter(page: SearchPage): SearchPage = withContext(Dispatchers.IO) {
        initialized
        val next = checkNotNull(page.next) { "No page after the last one" }
        val items = SearchInfo.getMoreItems(ServiceList.YouTube, page.query, next)
        SearchPage(
            items = items.items.toSearchItems(),
            query = page.query,
            next = items.nextPage?.takeIf { items.hasNextPage() },
        )
    }

    /**
     * The latest videos of the channel [channelId], newest first, from its RSS feed, which needs
     * no account and holds the last 15 uploads, Shorts among them.
     */
    suspend fun channelFeed(channelId: String): List<FeedVideo> = withContext(Dispatchers.IO) {
        initialized
        val extractor = checkNotNull(ServiceList.YouTube.getFeedExtractor(CHANNEL_URL + channelId)) {
            "No feed for $channelId"
        }
        extractor.fetchPage()
        extractor.initialPage.items
            .map { item ->
                FeedVideo(
                    video = YouTubeVideo(
                        url = item.url,
                        title = item.name,
                        channelName = item.uploaderName?.takeIf { it.isNotBlank() },
                        // The feed has no channel pictures; channelAvatarUrl fetches them.
                        channelAvatarUrl = null,
                        // The feed links the 320 px thumbnail; the 480 px one is sharper. For
                        // Shorts it is the vertical frame between black bars, which a 9:16 crop
                        // cuts away.
                        thumbnailUrl = item.thumbnails.maxByOrNull { it.height }?.url
                            ?.replace("/mqdefault.", "/hqdefault."),
                        isLive = false,
                        // The feed doesn't say how long a video is.
                        durationSeconds = null,
                        viewCount = item.viewCount.takeIf { it >= 0 },
                        uploaded = null,
                        channelUrl = CHANNEL_URL + channelId,
                    ),
                    publishedAt = item.uploadDate?.offsetDateTime()?.toInstant(),
                    // The feed links Shorts under /shorts/ and videos under /watch.
                    isShort = SHORTS_PATH in item.url,
                )
            }
    }

    /**
     * The picture of the channel [channelId], from the channel's page, or null if it has none.
     * The smallest one that is still sharp at the size it shows.
     */
    suspend fun channelAvatarUrl(channelId: String): String? = withContext(Dispatchers.IO) {
        initialized
        val extractor = ServiceList.YouTube.getChannelExtractor(CHANNEL_URL + channelId)
        extractor.fetchPage()
        val avatars = extractor.avatars
        (avatars.filter { it.height >= AVATAR_MIN_HEIGHT }.minByOrNull { it.height } ?: avatars.maxByOrNull { it.height })?.url
    }

    private const val CHANNEL_URL = "https://www.youtube.com/channel/"

    /** In pixels; the picture shows at 48 dp, which is 126 px on a 420 dpi screen. */
    private const val AVATAR_MIN_HEIGHT = 176
    private const val SHORTS_PATH = "/shorts/"

    /** What YouTube suggests searching for as [query] is being typed. */
    suspend fun searchSuggestions(query: String): List<String> = withContext(Dispatchers.IO) {
        initialized
        ServiceList.YouTube.suggestionExtractor.suggestionList(query)
    }

    private fun List<InfoItem>.toVideos(): List<YouTubeVideo> =
        filterIsInstance<StreamInfoItem>().mapNotNull { it.toVideo() }

    /** The videos, live streams, channels, and playlists among [this], in order. */
    private fun List<InfoItem>.toSearchItems(): List<SearchItem> = mapNotNull { item ->
        when (item) {
            is StreamInfoItem -> item.toVideo()?.let(SearchItem::Video)
            is ChannelInfoItem -> SearchItem.Channel(
                url = item.url,
                name = item.name,
                avatarUrl = item.thumbnails.maxByOrNull { it.height }?.url,
                subscriberCount = item.subscriberCount.takeIf { it >= 0 },
                description = item.description?.trim()?.ifEmpty { null },
                isVerified = item.isVerified,
            )
            is PlaylistInfoItem -> {
                val thumbnail = item.thumbnails.maxByOrNull { it.height }
                val isMix = item.playlistType != PlaylistInfo.PlaylistType.NORMAL
                SearchItem.Playlist(
                    url = item.url,
                    title = item.name,
                    thumbnailUrl = thumbnail?.url,
                    thumbnailWidth = thumbnail?.width?.coerceAtLeast(0) ?: 0,
                    thumbnailHeight = thumbnail?.height?.coerceAtLeast(0) ?: 0,
                    // A mix's maker is YouTube's own wording, such as "Personalized mix for you".
                    channelName = item.uploaderName?.takeIf { it.isNotBlank() && !isMix },
                    channelUrl = item.uploaderUrl?.takeIf { it.isNotBlank() && !isMix },
                    videoCount = item.streamCount.takeIf { it >= 0 },
                    isMix = isMix,
                )
            }
            else -> null
        }
    }

    /** The video or live stream, or null for anything else, such as a premiere yet to start. */
    private fun StreamInfoItem.toVideo(): YouTubeVideo? {
        if (streamType != StreamType.VIDEO_STREAM && streamType != StreamType.LIVE_STREAM) return null
        val isLive = streamType == StreamType.LIVE_STREAM
        return YouTubeVideo(
            url = url,
            title = name,
            channelName = uploaderName?.takeIf { it.isNotBlank() },
            channelAvatarUrl = uploaderAvatars.maxByOrNull { it.height }?.url,
            thumbnailUrl = thumbnails.maxByOrNull { it.height }?.url,
            isLive = isLive,
            durationSeconds = duration.takeIf { !isLive && it > 0 },
            viewCount = viewCount.takeIf { it >= 0 },
            uploaded = textualUploadDate?.takeIf { it.isNotBlank() },
            channelUrl = uploaderUrl,
            publishedAt = uploadDate?.offsetDateTime()?.toInstant()?.toEpochMilli(),
        )
    }

    /**
     * The video or live stream at [streamUrl], ready to play. YouTube serves an adaptive HLS
     * manifest for both, with every quality in it.
     */
    suspend fun playableVideo(streamUrl: String): PlayableVideo = withContext(Dispatchers.IO) {
        initialized
        val info = StreamInfo.getInfo(ServiceList.YouTube, streamUrl)
        val isLive = info.streamType == StreamType.LIVE_STREAM
        PlayableVideo(
            videoId = info.id,
            hlsUrl = info.hlsUrl.ifEmpty { throw ExtractionException("No HLS manifest for $streamUrl") },
            title = info.name,
            isLive = isLive,
            channelName = info.uploaderName?.takeIf { it.isNotBlank() },
            storyboard = if (isLive) null else info.previewFrames.storyboard(),
            chapters = if (isLive) emptyList() else info.streamSegments.chapters(),
        )
    }

    /**
     * The HLS manifest of the video [videoId], from YouTube's player alone. [playableVideo] also
     * fetches the title, description and related videos, which made it take two to three times
     * longer; Shorts have what they show from the feed already.
     */
    suspend fun hlsUrl(videoId: String): String = withContext(Dispatchers.IO) {
        initialized
        val response = YoutubeStreamHelper.getVisionOsPlayerResponse(
            ServiceList.YouTube.contentCountry,
            ServiceList.YouTube.localization,
            videoId,
            YoutubeParsingHelper.generateContentPlaybackNonce(),
        )
        val status = response.getObject("playabilityStatus").getString("status")
        if (status != "OK") throw ContentNotAvailableException("$videoId is $status")
        response.getObject("streamingData").getString("hlsManifestUrl")?.ifEmpty { null }
            ?: throw ExtractionException("No HLS manifest for $videoId")
    }

    /**
     * What to download for the video at [streamUrl]: at most 1080p H.264 with the best AAC audio,
     * which mux into an MP4 every player opens without converting either. Above 1080p YouTube
     * only has VP9 and AV1. Videos without separate streams in those formats come as the one
     * stream that holds both.
     *
     * @throws LiveStreamDownloadException for live streams, which have no file to download.
     */
    suspend fun videoDownload(streamUrl: String): VideoDownload = withContext(Dispatchers.IO) {
        initialized
        val info = StreamInfo.getInfo(ServiceList.YouTube, streamUrl)
        if (info.streamType != StreamType.VIDEO_STREAM) throw LiveStreamDownloadException(streamUrl)

        val video = info.videoOnlyStreams
            .filter { it.isDownloadable() && it.format == MediaFormat.MPEG_4 && it.codec.orEmpty().startsWith("avc1") }
            .filter { it.height <= MAX_DOWNLOAD_HEIGHT }
            .maxWithOrNull(compareBy<VideoStream> { it.height }.thenBy { it.fps }.thenBy { it.bitrate })
        // Dubbed videos have an audio track per language; the original is the one to keep.
        val audio = info.audioStreams
            .filter { it.isDownloadable() && it.format == MediaFormat.M4A }
            .maxWithOrNull(
                compareBy<AudioStream> { it.audioTrackType == null || it.audioTrackType == AudioTrackType.ORIGINAL }
                    .thenBy { it.averageBitrate },
            )
        val parts = if (video != null && audio != null) {
            listOf(video.toDownloadStream(video.itag), audio.toDownloadStream(audio.itag))
        } else {
            val muxed = info.videoStreams
                .filter { it.isDownloadable() && it.format == MediaFormat.MPEG_4 }
                .maxByOrNull { it.height }
                ?: throw ExtractionException("No downloadable stream for $streamUrl")
            listOf(muxed.toDownloadStream(muxed.itag))
        }
        VideoDownload(title = info.name, parts = parts)
    }

    private fun Stream.isDownloadable() = isUrl && deliveryMethod == DeliveryMethod.PROGRESSIVE_HTTP

    private fun Stream.toDownloadStream(itag: Int) = DownloadStream(
        url = content,
        headers = userAgentFor(content)?.let { mapOf("User-Agent" to it) }.orEmpty(),
        itag = itag,
    )

    /** The highest resolution YouTube serves in H.264. */
    private const val MAX_DOWNLOAD_HEIGHT = 1080

    /**
     * The User-Agent YouTube expects when fetching [url], or null for the player's default.
     * Streams for the visionOS client must be fetched as that client, as NewPipe does.
     */
    fun userAgentFor(url: String): String? =
        if (YoutubeParsingHelper.isVisionOsStreamingUrl(url)) YoutubeParsingHelper.getVisionOsUserAgent(null) else null
}
