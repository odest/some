package dev.odest.some.youtube

import android.content.res.Resources
import androidx.core.net.toUri
import dev.odest.some.core.ChannelTab
import dev.odest.some.core.Item
import dev.odest.some.core.Items
import dev.odest.some.core.Playlist
import dev.odest.some.core.Search
import dev.odest.some.core.Video
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.schabi.newpipe.extractor.NewPipe
import org.schabi.newpipe.extractor.ServiceList
import org.schabi.newpipe.extractor.exceptions.ExtractionException
import org.schabi.newpipe.extractor.localization.ContentCountry
import org.schabi.newpipe.extractor.localization.Localization
import org.schabi.newpipe.extractor.exceptions.ContentNotAvailableException
import org.schabi.newpipe.extractor.services.youtube.YoutubeParsingHelper
import org.schabi.newpipe.extractor.services.youtube.YoutubeStreamHelper
import org.schabi.newpipe.extractor.stream.StreamInfo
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
    val channelUrl: String? = null,
    /** When it was uploaded, in epoch milliseconds, so the app can word it in its own language; null if unknown. */
    val publishedAt: Long? = null,
)

/** Something YouTube lists, as a search does: a video or live stream, a channel, or a playlist. */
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
     * @property squareThumbnail Whether the cover is square, as a podcast's or an album's own is,
     *   so it is shown whole instead of cropped to 16:9. Other playlists show a video's frame.
     * @property channelName Who made it, or null if YouTube names no one, as for mixes.
     * @property videoCount Null if YouTube doesn't report it, as for mixes, which have no end.
     * @property isMix Whether YouTube made it from a video, rather than someone putting it together.
     */
    data class Playlist(
        override val url: String,
        val title: String,
        val thumbnailUrl: String?,
        val squareThumbnail: Boolean,
        val channelName: String?,
        val channelUrl: String?,
        val videoCount: Long?,
        val isMix: Boolean,
    ) : SearchItem
}

/** A kind of YouTube search result that the search can be narrowed to, with the core's name for it. */
enum class SearchKind(internal val search: Search) {
    /** Videos and live streams. */
    VIDEOS(Search.VIDEOS),
    CHANNELS(Search.CHANNELS),
    PLAYLISTS(Search.PLAYLISTS),
}

/** One page of search results, and where the next one starts. */
class SearchPage internal constructor(
    val items: List<SearchItem>,
    internal val search: Search,
    internal val next: String?,
) {
    /** The videos and live streams among the results. */
    val videos: List<YouTubeVideo> get() = YouTube.videos(items)

    val hasNext: Boolean get() = next != null
}

/** One page of live streams, and where the next one starts. */
class LiveStreamsPage internal constructor(
    val streams: List<LiveStream>,
    internal val next: String?,
) {
    val hasNext: Boolean get() = next != null
}

/**
 * A channel's page.
 *
 * @property bannerUrl The wide picture at its top, or null if it has none.
 * @property subscriberCount Null if YouTube doesn't report it.
 * @property tabs The lists it has, in YouTube's order; posts and featured channels are left out.
 * @property open Which of [tabs] came with the page, or null if it has none.
 * @property opened The first page of [open].
 */
class YouTubeChannel internal constructor(
    val id: String,
    val name: String,
    val avatarUrl: String?,
    val bannerUrl: String?,
    val subscriberCount: Long?,
    val tabs: List<ChannelTab>,
    internal val open: ChannelTab?,
    internal val opened: BrowsePage,
)

/**
 * A playlist's page, or a podcast's or mix's.
 *
 * @property squareThumbnail Whether the cover is square, as for [SearchItem.Playlist].
 * @property videoCount Null if YouTube doesn't report it, as for mixes, which have no end.
 * @property videos The first page of its videos.
 */
class YouTubePlaylist internal constructor(
    val title: String,
    val thumbnailUrl: String?,
    val squareThumbnail: Boolean,
    val channelName: String?,
    val channelUrl: String?,
    val channelAvatarUrl: String?,
    val videoCount: Long?,
    internal val videos: BrowsePage,
)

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

/** Fetches YouTube content anonymously, through the core Some's apps share. */
object YouTube {

    /** The channel at [url], which may hold its ID or a name, as in "/@name". */
    suspend fun channel(url: String): YouTubeChannel = SharedCore.ask {
        val page = channel(channelId(url), tab = null)
        YouTubeChannel(
            id = page.channel.id,
            name = page.channel.name,
            avatarUrl = page.channel.avatar,
            bannerUrl = page.banner,
            subscriberCount = page.channel.subscribers,
            tabs = page.tabs.sorted(),
            open = page.open,
            opened = page.list.toBrowsePage(page.channel.id, page.channel.name),
        )
    }

    /** What [tab] of [channel] lists: its first page, or the one [next] leads to. */
    internal suspend fun channelItems(channel: YouTubeChannel, tab: ChannelTab, next: String? = null): BrowsePage = when {
        next != null -> SharedCore.ask { after(next) }.toBrowsePage(channel.id, channel.name)
        tab == channel.open -> channel.opened
        else -> SharedCore.ask { channel(channel.id, tab) }.list.toBrowsePage(channel.id, channel.name)
    }

    /** The playlist, podcast, or mix at [url]. */
    suspend fun playlist(url: String): YouTubePlaylist {
        val id = requireNotNull(url.toUri().getQueryParameter("list")) { "Not a playlist's address: $url" }
        val page = SharedCore.ask { playlist(id) }
        return YouTubePlaylist(
            title = page.playlist.title,
            thumbnailUrl = page.playlist.thumbnail,
            squareThumbnail = page.playlist.square,
            // YouTube makes the mixes.
            channelName = page.playlist.channel ?: "YouTube".takeIf { page.playlist.mix },
            channelUrl = page.playlist.channelId?.let(::channelUrl),
            channelAvatarUrl = page.playlist.avatar,
            videoCount = page.playlist.videos,
            videos = page.list.toBrowsePage(),
        )
    }

    /** The page of a playlist's videos that [next] leads to. */
    internal suspend fun playlistAfter(next: String): BrowsePage = SharedCore.ask { after(next) }.toBrowsePage()

    /** The videos and live streams among [items]. */
    internal fun videos(items: List<SearchItem>): List<YouTubeVideo> = items.mapNotNull { (it as? SearchItem.Video)?.video }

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
    suspend fun liveStreams(): LiveStreamsPage = SharedCore.ask { live() }.toLiveStreamsPage()

    /** The page of live streams that follows [page]. */
    suspend fun liveStreamsAfter(page: LiveStreamsPage): LiveStreamsPage {
        val next = checkNotNull(page.next) { "No page after the last one" }
        return SharedCore.ask { liveAfter(next) }.toLiveStreamsPage()
    }

    private fun Items.toLiveStreamsPage() = LiveStreamsPage(
        streams = items.filterIsInstance<Item.Video>().map { (video) ->
            LiveStream(
                url = videoUrl(video.id),
                title = video.title,
                channelName = video.channel,
                channelAvatarUrl = video.avatar,
                thumbnailUrl = video.thumbnail,
                viewerCount = video.views,
                channelUrl = video.channelId?.let(::channelUrl),
            )
        },
        next = next,
    )

    /** The first page of videos and live streams matching [query], without channels or playlists. */
    suspend fun search(query: String): SearchPage = search(query, SearchKind.VIDEOS)

    /** The first page of results of one [kind] matching [query], as YouTube's search filter gives them. */
    suspend fun search(query: String, kind: SearchKind): SearchPage = search(query, kind.search)

    /**
     * The first page of everything matching [query], in YouTube's order: videos and live streams,
     * channels, and playlists.
     */
    suspend fun searchAll(query: String): SearchPage = search(query, Search.ALL)

    private suspend fun search(query: String, kind: Search): SearchPage {
        val page = SharedCore.ask { search(query, kind) }
        return SearchPage(page.items.map { it.toSearchItem() }, kind, page.next)
    }

    /** The page of search results that follows [page], of the same kinds. */
    suspend fun searchAfter(page: SearchPage): SearchPage {
        val next = checkNotNull(page.next) { "No page after the last one" }
        val following = SharedCore.ask { searchAfter(next, page.search) }
        return SearchPage(following.items.map { it.toSearchItem() }, page.search, following.next)
    }

    /**
     * The latest videos of the channel [channelId], from its RSS feed, which needs no account and
     * holds the last 15 uploads, Shorts among them.
     */
    suspend fun channelFeed(channelId: String): List<FeedVideo> {
        val newest = SharedCore.ask { newest(channelId) }
        return newest.videos.map { it.toFeedVideo(isShort = false) } + newest.shorts.map { it.toFeedVideo(isShort = true) }
    }

    /** The feed has no channel pictures, which [channelAvatarUrl] fetches, nor says how long a video is. */
    private fun Video.toFeedVideo(isShort: Boolean): FeedVideo {
        val video = toYouTubeVideo()
        return FeedVideo(
            video = if (isShort) video.copy(url = "https://www.youtube.com/shorts/$id") else video,
            publishedAt = published?.let(Instant::ofEpochSecond),
            isShort = isShort,
        )
    }

    /**
     * The picture of the channel [channelId], from the channel's page, or null if it has none.
     * It comes at the size it shows at, where the page has a larger one.
     */
    suspend fun channelAvatarUrl(channelId: String): String? =
        SharedCore.ask { channel(channelId, tab = null) }.channel.avatar?.replace(AvatarSize, "=s$AVATAR_PIXELS")

    /** How Google's picture addresses ask for a size, such as "=s900-c-k". */
    private val AvatarSize = Regex("=s\\d+")

    /** The picture shows at 48 dp, which is 126 px on a 420 dpi screen. */
    private const val AVATAR_PIXELS = 176

    /** What YouTube suggests searching for as [query] is being typed. */
    suspend fun searchSuggestions(query: String): List<String> = SharedCore.ask { suggestions(query) }

    private fun videoUrl(id: String) = "https://www.youtube.com/watch?v=$id"

    private fun channelUrl(id: String) = "https://www.youtube.com/channel/$id"

    /** A mix is an address of the video YouTube made it from, whose ID its own ends with. */
    private fun playlistUrl(playlist: Playlist) =
        if (playlist.mix) "${videoUrl(playlist.id.takeLast(VIDEO_ID_LENGTH))}&list=${playlist.id}"
        else "https://www.youtube.com/playlist?list=${playlist.id}"

    private const val VIDEO_ID_LENGTH = 11

    /**
     * The page as the app lists it. What the channel with [channelId] and [channelName] lists is its
     * own, which its page doesn't say of everything, or names others along with it.
     */
    private fun Items.toBrowsePage(channelId: String? = null, channelName: String? = null) = BrowsePage(
        items = items.map { item ->
            when (item) {
                is Item.Video -> Item.Video(item.video.copy(
                    channel = channelName ?: item.video.channel, channelId = channelId ?: item.video.channelId))
                is Item.Playlist -> Item.Playlist(item.playlist.copy(
                    channel = item.playlist.channel ?: channelName, channelId = item.playlist.channelId ?: channelId))
                is Item.Channel -> item
            }.toSearchItem()
        },
        next = next,
    )

    private fun Item.toSearchItem(): SearchItem = when (this) {
        is Item.Video -> SearchItem.Video(video.toYouTubeVideo())
        is Item.Channel -> SearchItem.Channel(
            url = channelUrl(channel.id),
            name = channel.name,
            avatarUrl = channel.avatar,
            subscriberCount = channel.subscribers,
            description = channel.about,
            isVerified = channel.verified,
        )
        is Item.Playlist -> SearchItem.Playlist(
            url = playlistUrl(playlist),
            title = playlist.title,
            thumbnailUrl = playlist.thumbnail,
            squareThumbnail = playlist.square,
            channelName = playlist.channel,
            channelUrl = playlist.channelId?.let(::channelUrl),
            videoCount = playlist.videos,
            isMix = playlist.mix,
        )
    }

    private fun Video.toYouTubeVideo() = YouTubeVideo(
        url = videoUrl(id),
        title = title,
        channelName = channel,
        channelAvatarUrl = avatar,
        thumbnailUrl = thumbnail,
        isLive = live,
        durationSeconds = seconds,
        viewCount = views,
        channelUrl = channelId?.let(::channelUrl),
        publishedAt = published?.let { it * 1_000 },
    )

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
