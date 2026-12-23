package dev.odest.some.youtube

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
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import java.io.IOException
import java.net.URLDecoder
import java.util.Locale

/** A song on YouTube Music. */
@Serializable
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
    /** The artists that have a page on YouTube Music, in the order they are named. */
    val artistLinks: List<MusicArtistLink> = emptyList(),
)

/** An artist named on a song or an album, with the page it links to. */
@Serializable
data class MusicArtistLink(val browseId: String, val name: String)

/** A mood YouTube Music's home can be narrowed to, such as "Relax", named in the device's language. */
@Serializable
data class MusicMood(val title: String, internal val params: String)

/** An album or playlist on a shelf, played as a whole from its [playlistId]. */
@Serializable
data class MusicCollection(
    val playlistId: String,
    val title: String,
    /** Its artists, or for a single or album, the kind and artist, as YouTube Music words it. */
    val subtitle: String?,
    val thumbnailUrl: String?,
    /** The artists its subtitle names that have a page on YouTube Music. */
    val artistLinks: List<MusicArtistLink> = emptyList(),
)

/** A titled row of YouTube Music's home or explore page. */
@Serializable
sealed interface MusicShelf {
    val title: String

    @Serializable
    @SerialName("songs")
    data class Songs(override val title: String, val tracks: List<MusicTrack>) : MusicShelf

    @Serializable
    @SerialName("collections")
    data class Collections(override val title: String, val collections: List<MusicCollection>) : MusicShelf
}

/** YouTube Music's home page: the moods it can be narrowed to, and its shelves. */
@Serializable
data class MusicHome(val moods: List<MusicMood>, val shelves: List<MusicShelf>)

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

/** Where a button on YouTube Music starts playing: a playlist, from a song of it if given. */
data class MusicWatch(val videoId: String?, val playlistId: String, internal val params: String?)

/** An artist on a shelf of another artist's page, such as "Fans might also like". */
data class MusicArtistItem(
    val browseId: String,
    val name: String,
    /** Such as the artist's monthly audience, as YouTube Music words it. */
    val subtitle: String?,
    val thumbnailUrl: String?,
)

/** A music video on a shelf, played as a song, with its line below, such as "Artist • 1.2M views". */
data class MusicVideo(val track: MusicTrack, val subtitle: String?)

/** A part of an artist's page, in the order YouTube Music shows them. */
sealed interface ArtistSection {
    val title: String

    /** The artist's most played songs, and the playlist of all of them when there is one. */
    data class TopSongs(
        override val title: String,
        val tracks: List<MusicTrack>,
        val playlistId: String?,
    ) : ArtistSection

    /** Albums, singles, or playlists. */
    data class Collections(override val title: String, val collections: List<MusicCollection>) : ArtistSection

    data class Videos(override val title: String, val videos: List<MusicVideo>) : ArtistSection

    /** Other artists, such as "Fans might also like". */
    data class Artists(override val title: String, val artists: List<MusicArtistItem>) : ArtistSection

    /** The artist's description, and a line such as their total views. */
    data class About(override val title: String, val description: String, val subtitle: String?) : ArtistSection
}

/** An artist's page on YouTube Music. */
class MusicArtist(
    val browseId: String,
    val name: String,
    /** The artist's picture, cropped square. */
    val pictureUrl: String?,
    /** Such as "505M monthly audience", as YouTube Music words it. */
    val audience: String?,
    /** Plays the artist's songs shuffled. */
    val shuffle: MusicWatch?,
    /** Plays a mix of the artist's songs and others like them. */
    val mix: MusicWatch?,
    val sections: List<ArtistSection>,
)

/** One page of song search results, and where the next one starts. */
class MusicSearchPage internal constructor(
    val tracks: List<MusicTrack>,
    internal val continuation: String?,
) {
    val hasNext: Boolean get() = continuation != null
}

/** Something YouTube Music's "All" search finds. */
sealed interface MusicSearchItem {
    /** Tells results apart, since a best match comes up again among the rows. */
    val key: String

    data class Song(val track: MusicTrack) : MusicSearchItem {
        override val key get() = "song:${track.videoId}"
    }

    /** A music video or a podcast episode, played in the video player from its YouTube [videoId]. */
    data class Video(
        val videoId: String,
        val title: String,
        /** The line below the title, as YouTube Music words it, such as "Video • Artist • 1.2M views". */
        val subtitle: String?,
        val thumbnailUrl: String?,
        val durationSeconds: Long?,
    ) : MusicSearchItem {
        override val key get() = "video:$videoId"
    }

    /**
     * An album or playlist, whose [MusicCollection.subtitle] names its kind.
     *
     * @property isAlbum Whether it is an album, single, or EP rather than a playlist.
     */
    data class Collection(val collection: MusicCollection, val isAlbum: Boolean = false) : MusicSearchItem {
        override val key get() = "collection:${collection.playlistId}"
    }

    data class Artist(val artist: MusicArtistItem) : MusicSearchItem {
        override val key get() = "artist:${artist.browseId}"
    }

    /** A podcast show, which is a YouTube playlist of its episodes. */
    data class Podcast(
        val playlistId: String,
        val title: String,
        val subtitle: String?,
        val thumbnailUrl: String?,
    ) : MusicSearchItem {
        override val key get() = "podcast:$playlistId"
    }
}

/** A group of YouTube Music's "All" search: its results of one [kind], in its order. */
data class MusicSearchSection(val kind: Kind, val items: List<MusicSearchItem>) {
    enum class Kind {
        /** The best match first, then what its card brings along, such as the artist's songs. */
        TOP_RESULT,
        SONGS,

        /** Music videos and podcast episodes, which play as YouTube videos. */
        VIDEOS,
        ALBUMS,
        PLAYLISTS,
        ARTISTS,

        /** Podcast shows. */
        PODCASTS,
    }

    /** Tells sections apart; the first item helps, so a new search's lists start from the top. */
    val key: String get() = "$kind:${items.firstOrNull()?.key}"
}

/** One page of a search narrowed to one [kind] of result, and where the next one starts. */
class MusicSearchKindPage internal constructor(
    val items: List<MusicSearchItem>,
    internal val kind: MusicSearchSection.Kind,
    internal val continuation: String?,
) {
    val hasNext: Boolean get() = continuation != null
}

/** One page of a song's radio or a playlist's queue, and where the next one starts. */
class RadioPage internal constructor(
    val tracks: List<MusicTrack>,
    internal val playlistId: String,
    internal val continuation: String?,
    /** The album the queue plays, given to its songs that leave it out. */
    internal val album: QueueAlbum? = null,
) {
    val hasNext: Boolean get() = continuation != null
}

/** An album's name and cover, for the songs of its queue that don't name it. */
internal class QueueAlbum(val title: String, val coverUrl: String?)

/** Fetches YouTube Music content anonymously through InnerTubeX. */
object YouTubeMusic {

    private const val HOME_BROWSE_ID = "FEmusic_home"

    /** YouTube Music's explore page, with the "Trending" songs and the new albums and singles. */
    private const val EXPLORE_BROWSE_ID = "FEmusic_explore"

    /** Search parameters that keep the results to songs, as YouTube Music's "Songs" chip does. */
    private const val SONGS_SEARCH_PARAMS = "EgWKAQIIAWoMEA4QChADEAQQCRAF"

    // The other chips' parameters, which differ from the songs' only in the kind they name.
    private const val VIDEOS_SEARCH_PARAMS = "EgWKAQIQAWoMEA4QChADEAQQCRAF"
    private const val ALBUMS_SEARCH_PARAMS = "EgWKAQIYAWoMEA4QChADEAQQCRAF"
    private const val ARTISTS_SEARCH_PARAMS = "EgWKAQIgAWoMEA4QChADEAQQCRAF"
    private const val PLAYLISTS_SEARCH_PARAMS = "EgWKAQIoAWoMEA4QChADEAQQCRAF"
    private const val PODCASTS_SEARCH_PARAMS = "EgWKAQJQAWoMEA4QChADEAQQCRAF"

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

    private val innerTubeClient by lazy { InnerTube(httpClient) }

    // Content follows the app's language and region, as on the YouTube side, and picks up a
    // language picked in Settings on the next request.
    private val innerTube: InnerTube
        get() = innerTubeClient.apply {
            val locale = Locale.getDefault()
            this.locale = YouTubeLocale(gl = contentRegion(locale).ifEmpty { "US" }, hl = locale.language.ifEmpty { "en" })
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
     * YouTube Music's home page as it shows without an account, narrowed to [mood] if given.
     * Without an account the page has no more shelves to load past the first ones.
     */
    suspend fun home(mood: MusicMood? = null): MusicHome = withContext(Dispatchers.IO) {
        val root = innerTube.browse(YouTubeClient.WEB_REMIX, browseId = HOME_BROWSE_ID, params = mood?.params).json()
        val sections = root.sectionList() ?: throw IOException("No sections on YouTube Music's home page")
        MusicHome(
            moods = sections.path("header", "chipCloudRenderer", "chips").array().mapNotNull { chip ->
                val renderer = chip.path("chipCloudChipRenderer")
                val params = renderer.path("navigationEndpoint", "browseEndpoint", "params").string()
                val title = renderer.path("text").text()
                if (params != null && title != null) MusicMood(title, params) else null
            },
            shelves = sections.path("contents").array().toShelves(),
        )
    }

    /**
     * The shelves of YouTube Music's explore page that can be played from: the "Trending" songs
     * and the new albums and singles. Its music videos and its moods and genres, which open pages
     * of their own, are left out.
     */
    suspend fun explore(): List<MusicShelf> = withContext(Dispatchers.IO) {
        val root = innerTube.browse(YouTubeClient.WEB_REMIX, browseId = EXPLORE_BROWSE_ID).json()
        root.sectionList()?.path("contents").array().toShelves()
    }

    /**
     * The first page of the album or playlist with [playlistId], as YouTube Music queues it when
     * it is played. Some albums list a song's music video in its place, which names no album and
     * shows a frame of the video, so when the playlist is an album, such songs are given its
     * [title] and its [coverUrl].
     */
    suspend fun playlist(playlistId: String, title: String? = null, coverUrl: String? = null): RadioPage =
        withContext(Dispatchers.IO) {
            val root = innerTube.next(YouTubeClient.WEB_REMIX, null, playlistId, null, null, null, null).json()
            val album = title?.takeIf { playlistId.startsWith(ALBUM_PLAYLIST_PREFIX) }?.let { QueueAlbum(it, coverUrl) }
            root.queuePanel()?.toRadioPage(playlistId, album) ?: throw IOException("No queue for $playlistId")
        }

    /**
     * The page of the artist with [browseId], such as "UC…": the header and the sections that
     * can be shown and played. Shelves of anything else are left out.
     */
    suspend fun artist(browseId: String): MusicArtist = withContext(Dispatchers.IO) {
        val root = innerTube.browse(YouTubeClient.WEB_REMIX, browseId = browseId).json()
        val header = root.path("header", "musicImmersiveHeaderRenderer")
            ?: root.path("header", "musicVisualHeaderRenderer")
            ?: throw IOException("No header on the artist page $browseId")
        val name = header.path("title").text() ?: throw IOException("No name on the artist page $browseId")
        val picture = (header.path("thumbnail") ?: header.path("foregroundThumbnail"))
            .path("musicThumbnailRenderer", "thumbnail", "thumbnails").array()
            .maxByOrNull { it.path("width").string()?.toIntOrNull() ?: 0 }
            ?.path("url").string()
        MusicArtist(
            browseId = browseId,
            name = name,
            // The "-p" in the URL crops the wide banner to the size asked for, centred on the artist.
            pictureUrl = picture?.replace(COVER_SIZE, "=w544-h544"),
            audience = header.path("monthlyListenerCount").text(),
            shuffle = header.path("playButton", "buttonRenderer").toWatch(),
            mix = header.path("startRadioButton", "buttonRenderer").toWatch(),
            sections = root.sectionList()?.path("contents").array().mapNotNull { it.toArtistSection() },
        )
    }

    /** The first page of what [watch] plays, as YouTube Music queues it. */
    suspend fun watch(watch: MusicWatch): RadioPage = withContext(Dispatchers.IO) {
        val root = innerTube.next(YouTubeClient.WEB_REMIX, watch.videoId, watch.playlistId, null, null, watch.params, null).json()
        root.queuePanel()?.toRadioPage(watch.playlistId) ?: throw IOException("No queue for ${watch.playlistId}")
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

    /**
     * What YouTube Music's "All" search finds for [query], grouped by kind: the best match with
     * what its card brings along, then songs, videos and podcast episodes, albums, playlists,
     * artists, and podcast shows. YouTube Music sends the results after the best match as one
     * untitled list of mixed kinds, so the groups are made here; each keeps YouTube Music's order
     * within it, and the groups come in the order their first result does. It comes whole, in one
     * page. Profiles of people are left out.
     */
    suspend fun searchAll(query: String): List<MusicSearchSection> = withContext(Dispatchers.IO) {
        val root = innerTube.search(YouTubeClient.WEB_REMIX, query, null).json()
        val sections = root.path("contents", "tabbedSearchResultsRenderer", "tabs").array()
            .flatMap { it.path("tabRenderer", "content", "sectionListRenderer", "contents").array() }
        // The card itself is left out when it is something this app can't read, such as an album,
        // but the rows it brings along still show.
        val top = sections.firstNotNullOfOrNull { it.path("musicCardShelfRenderer") }?.let { card ->
            val best = card.toSearchCard()
            listOfNotNull(best) + card.path("contents").array().searchItems(startsWithKind = true, keepKind = true).map { it.byCardArtist(best) }
        }.orEmpty()
        val rest = sections
            .filter { it.path("musicCardShelfRenderer") == null }
            .flatMap { (it.path("itemSectionRenderer") ?: it.path("musicShelfRenderer")).path("contents").array().searchItems(startsWithKind = true) }
        // A result shows once, where it comes first, which keeps the best match on its card.
        val seen = HashSet<String>()
        val topItems = top.filter { seen.add(it.key) }
        val groups = rest.filter { seen.add(it.key) }.groupBy { it.kind }
        buildList {
            if (topItems.isNotEmpty()) add(MusicSearchSection(MusicSearchSection.Kind.TOP_RESULT, topItems))
            groups.forEach { (kind, items) -> add(MusicSearchSection(kind, items)) }
        }
    }

    /**
     * The first page of what YouTube Music finds for [query] of one [kind], as its chip of that
     * kind narrows the search. Unlike the "All" search, it goes on page after page.
     */
    suspend fun search(query: String, kind: MusicSearchSection.Kind): MusicSearchKindPage = withContext(Dispatchers.IO) {
        val root = innerTube.search(YouTubeClient.WEB_REMIX, query, kind.searchParams).json()
        val shelf = root.path("contents", "tabbedSearchResultsRenderer", "tabs").array()
            .flatMap { it.path("tabRenderer", "content", "sectionListRenderer", "contents").array() }
            .firstNotNullOfOrNull { it.path("musicShelfRenderer") }
        // No shelf means nothing matched.
        shelf?.toSearchKindPage(kind) ?: MusicSearchKindPage(emptyList(), kind, continuation = null)
    }

    /** The page of results of the same kind that follows [page]. */
    suspend fun searchAfter(page: MusicSearchKindPage): MusicSearchKindPage = withContext(Dispatchers.IO) {
        val continuation = checkNotNull(page.continuation) { "No page after the last one" }
        val root = innerTube.search(YouTubeClient.WEB_REMIX, null, null, continuation).json()
        root.path("continuationContents", "musicShelfContinuation")?.toSearchKindPage(page.kind)
            ?: MusicSearchKindPage(emptyList(), page.kind, continuation = null)
    }

    /** The parameters of YouTube Music's chip for this kind of result. The best match has none. */
    private val MusicSearchSection.Kind.searchParams: String
        get() = when (this) {
            MusicSearchSection.Kind.SONGS -> SONGS_SEARCH_PARAMS
            MusicSearchSection.Kind.VIDEOS -> VIDEOS_SEARCH_PARAMS
            MusicSearchSection.Kind.ALBUMS -> ALBUMS_SEARCH_PARAMS
            MusicSearchSection.Kind.PLAYLISTS -> PLAYLISTS_SEARCH_PARAMS
            MusicSearchSection.Kind.ARTISTS -> ARTISTS_SEARCH_PARAMS
            MusicSearchSection.Kind.PODCASTS -> PODCASTS_SEARCH_PARAMS
            MusicSearchSection.Kind.TOP_RESULT -> throw IllegalArgumentException("The best match can't be searched on its own")
        }

    /** A shelf of results of one kind, or its continuation; anything of another kind is left out. */
    private fun JsonElement.toSearchKindPage(kind: MusicSearchSection.Kind) = MusicSearchKindPage(
        // A list of one kind doesn't say what each result is.
        items = path("contents").array().searchItems(startsWithKind = false).filter { it.kind == kind },
        kind = kind,
        continuation = shelfContinuation(),
    )

    /**
     * A song brought along by an artist's card, whose byline leaves the artist out because the
     * card names them, with the card's artist in its place.
     */
    private fun MusicSearchItem.byCardArtist(card: MusicSearchItem?): MusicSearchItem {
        if (this !is MusicSearchItem.Song || track.artists != null || card !is MusicSearchItem.Artist) return this
        val artist = card.artist
        return MusicSearchItem.Song(
            track.copy(artists = artist.name, artistLinks = listOf(MusicArtistLink(artist.browseId, artist.name))),
        )
    }

    /** See [toSearchItem] for [startsWithKind] and [keepKind]. */
    private fun List<JsonElement>.searchItems(startsWithKind: Boolean, keepKind: Boolean = false): List<MusicSearchItem> =
        mapNotNull { it.path("musicResponsiveListItemRenderer")?.toSearchItem(startsWithKind, keepKind) }

    /** The group of the results a result goes in. */
    private val MusicSearchItem.kind: MusicSearchSection.Kind
        get() = when (this) {
            is MusicSearchItem.Song -> MusicSearchSection.Kind.SONGS
            is MusicSearchItem.Video -> MusicSearchSection.Kind.VIDEOS
            is MusicSearchItem.Collection -> if (isAlbum) MusicSearchSection.Kind.ALBUMS else MusicSearchSection.Kind.PLAYLISTS
            is MusicSearchItem.Artist -> MusicSearchSection.Kind.ARTISTS
            is MusicSearchItem.Podcast -> MusicSearchSection.Kind.PODCASTS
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
        val panel = root.queuePanel() ?: throw IOException("No radio for $videoId")
        panel.toRadioPage(playlistId).let { page ->
            RadioPage(page.tracks.filter { it.videoId != videoId }, playlistId, page.continuation)
        }
    }

    /**
     * The song with [videoId], such as one from a shared link: the first entry of its watch
     * queue, which is the song itself. A music video without an album takes the album and the
     * cover of the song it is paired with, so it is filed with the rest of that album.
     */
    suspend fun track(videoId: String): MusicTrack = withContext(Dispatchers.IO) {
        val versions = queueVersions(videoId)
        val track = versions.firstOrNull { it.path("videoId").string() == videoId }?.toQueueTrack()
            ?: throw IOException("No song $videoId")
        if (track.album != null) return@withContext track
        val song = versions.firstOrNull { it.musicVideoType() == AUDIO_TRACK_VIDEO_TYPE }?.toQueueTrack()
        if (song?.album == null) track else track.copy(album = song.album, artworkUrl = song.artworkUrl)
    }

    /**
     * The video of the song with [videoId]: the song itself if it is a video, its music video if
     * YouTube Music pairs it with one, or null if it is only audio with a still cover.
     */
    suspend fun musicVideoId(videoId: String): String? = withContext(Dispatchers.IO) {
        val versions = queueVersions(videoId)
        val asked = versions.firstOrNull { it.path("videoId").string() == videoId } ?: throw IOException("No song $videoId")
        if (asked.musicVideoType() != AUDIO_TRACK_VIDEO_TYPE) return@withContext videoId
        versions.firstOrNull { it.musicVideoType() != AUDIO_TRACK_VIDEO_TYPE }?.path("videoId").string()
    }

    /** The versions of the queue entry of [videoId] in its own watch queue: the song and its music video. */
    private suspend fun queueVersions(videoId: String): List<JsonElement> {
        val root = innerTube.next(YouTubeClient.WEB_REMIX, videoId, null, null, null, null, null).json()
        return root.queuePanel()?.path("contents").array().map { it.versions() }
            .firstOrNull { versions -> versions.any { it.path("videoId").string() == videoId } }
            ?: throw IOException("No song $videoId")
    }

    /** The page of the radio that follows [page]. */
    suspend fun radioAfter(page: RadioPage): RadioPage = withContext(Dispatchers.IO) {
        val continuation = checkNotNull(page.continuation) { "No page after the last one" }
        val root = innerTube.next(YouTubeClient.WEB_REMIX, null, page.playlistId, null, null, RADIO_PARAMS, continuation).json()
        root.path("continuationContents", "playlistPanelContinuation")?.toRadioPage(page.playlistId, page.album)
            ?: RadioPage(emptyList(), page.playlistId, continuation = null, page.album)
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

    /** The sections of a browse page's first tab. */
    private fun JsonElement.sectionList(): JsonElement? =
        path("contents", "singleColumnBrowseResultsRenderer", "tabs").array().firstOrNull()
            ?.path("tabRenderer", "content", "sectionListRenderer")

    /** The queue panel of a watch page, which lists a radio's or a playlist's songs. */
    private fun JsonElement.queuePanel(): JsonElement? = path(
        "contents", "singleColumnMusicWatchNextResultsRenderer", "tabbedRenderer",
        "watchNextTabbedResultsRenderer", "tabs",
    ).array().firstNotNullOfOrNull {
        it.path("tabRenderer", "content", "musicQueueRenderer", "content", "playlistPanelRenderer")
    }

    /**
     * The carousel shelves among [this] sections that hold songs, or albums and playlists. Shelves
     * of anything else, such as music videos or links to other pages, are left out.
     */
    private fun List<JsonElement>.toShelves(): List<MusicShelf> = mapNotNull { section ->
        val shelf = section.path("musicCarouselShelfRenderer") ?: return@mapNotNull null
        val title = shelf.path("header", "musicCarouselShelfBasicHeaderRenderer", "title").text()
            ?: return@mapNotNull null
        val items = shelf.path("contents").array()
        val tracks = items.mapNotNull { it.path("musicResponsiveListItemRenderer")?.toTrack() }.distinctBy { it.videoId }
        val collections = items.mapNotNull { it.path("musicTwoRowItemRenderer")?.toCollection() }
        when {
            tracks.isNotEmpty() -> MusicShelf.Songs(title, tracks)
            collections.isNotEmpty() -> MusicShelf.Collections(title, collections)
            else -> null
        }
    }

    /**
     * An album or playlist card, or null for other cards, such as music videos, which have no
     * playlist to play.
     */
    private fun JsonElement.toCollection(): MusicCollection? {
        val playlistId = path(
            "thumbnailOverlay", "musicItemThumbnailOverlayRenderer", "content", "musicPlayButtonRenderer",
            "playNavigationEndpoint", "watchPlaylistEndpoint", "playlistId",
        ).string() ?: return null
        val thumbnail = path("thumbnailRenderer", "musicThumbnailRenderer", "thumbnail", "thumbnails").array()
            .maxByOrNull { it.path("width").string()?.toIntOrNull() ?: 0 }
            ?.path("url").string()
        return MusicCollection(
            playlistId = playlistId,
            title = path("title").text() ?: return null,
            subtitle = path("subtitle").text(),
            thumbnailUrl = thumbnail?.replace(COVER_SIZE, "=w544-h544"),
            artistLinks = path("subtitle", "runs").array().artistLinks(),
        )
    }

    /** A button's watch endpoint, or null if it has none or is turned off. */
    private fun JsonElement?.toWatch(): MusicWatch? {
        if (path("isDisabled").string() == "true") return null
        val endpoint = path("navigationEndpoint", "watchEndpoint")
            ?: path("navigationEndpoint", "watchPlaylistEndpoint")
            ?: return null
        return MusicWatch(
            videoId = endpoint.path("videoId").string(),
            playlistId = endpoint.path("playlistId").string() ?: return null,
            // Sent as found in a URL, escaped.
            params = endpoint.path("params").string()?.let { URLDecoder.decode(it, "UTF-8") },
        )
    }

    /** A section of an artist's page, or null for one this app doesn't show. */
    private fun JsonElement.toArtistSection(): ArtistSection? {
        path("musicShelfRenderer")?.let { shelf ->
            val title = shelf.path("title").text() ?: return null
            val tracks = shelf.path("contents").array()
                .mapNotNull { it.path("musicResponsiveListItemRenderer")?.toTrack() }
                .distinctBy { it.videoId }
            if (tracks.isEmpty()) return null
            // A playlist page's browse ID is its playlist ID after "VL".
            val playlist = (shelf.path("bottomEndpoint") ?: shelf.path("title", "runs").array().firstOrNull()?.path("navigationEndpoint"))
                .path("browseEndpoint", "browseId").string()?.removePrefix("VL")
            return ArtistSection.TopSongs(title, tracks, playlist)
        }
        path("musicDescriptionShelfRenderer")?.let { shelf ->
            val description = shelf.path("description").text() ?: return null
            return ArtistSection.About(shelf.path("header").text() ?: return null, description, shelf.path("subheader").text())
        }
        val shelf = path("musicCarouselShelfRenderer") ?: return null
        val title = shelf.path("header", "musicCarouselShelfBasicHeaderRenderer", "title").text() ?: return null
        val items = shelf.path("contents").array().mapNotNull { it.path("musicTwoRowItemRenderer") }
        val artists = items.mapNotNull { it.toArtistItem() }
        val videos = items.mapNotNull { it.toVideo() }.distinctBy { it.track.videoId }
        val collections = items.mapNotNull { it.toCollection() }
        return when {
            artists.isNotEmpty() -> ArtistSection.Artists(title, artists)
            videos.isNotEmpty() -> ArtistSection.Videos(title, videos)
            collections.isNotEmpty() -> ArtistSection.Collections(title, collections)
            else -> null
        }
    }

    /** A card that links to an artist's page, or null for other cards. */
    private fun JsonElement.toArtistItem(): MusicArtistItem? {
        if (pageType() !in ARTIST_PAGE_TYPES) return null
        return MusicArtistItem(
            browseId = path("navigationEndpoint", "browseEndpoint", "browseId").string() ?: return null,
            name = path("title").text() ?: return null,
            subtitle = path("subtitle").text(),
            thumbnailUrl = twoRowThumbnail()?.replace(COVER_SIZE, "=w544-h544"),
        )
    }

    /** A card that plays a music video, or null for other cards. */
    private fun JsonElement.toVideo(): MusicVideo? {
        val videoId = path("navigationEndpoint", "watchEndpoint", "videoId").string() ?: return null
        val subtitle = path("subtitle", "runs").array()
        val thumbnail = twoRowThumbnail()
        val track = MusicTrack(
            videoId = videoId,
            title = path("title").text() ?: return null,
            artists = subtitle.artists(),
            album = null,
            thumbnailUrl = thumbnail,
            artworkUrl = thumbnail,
            durationSeconds = null,
            artistLinks = subtitle.artistLinks(),
        )
        return MusicVideo(track, path("subtitle").text())
    }

    /** The largest picture of a card. */
    private fun JsonElement.twoRowThumbnail(): String? =
        path("thumbnailRenderer", "musicThumbnailRenderer", "thumbnail", "thumbnails").array()
            .maxByOrNull { it.path("width").string()?.toIntOrNull() ?: 0 }
            ?.path("url").string()

    /** The text of a field made of runs, or null if it is empty. */
    private fun JsonElement?.text(): String? =
        path("runs").array().joinToString("") { it.path("text").string().orEmpty() }.takeIf { it.isNotBlank() }

    /** A shelf of search results, or its continuation; both list songs the same way. */
    private fun JsonElement.toSearchPage(): MusicSearchPage {
        val items = path("contents").array()
        return MusicSearchPage(
            tracks = items.mapNotNull { it.path("musicResponsiveListItemRenderer")?.toTrack() },
            continuation = shelfContinuation(),
        )
    }

    /** Where the page after a shelf of search results starts, or null on the last page. */
    private fun JsonElement.shelfContinuation(): String? =
        path("continuations").array().firstNotNullOfOrNull {
            it.path("nextContinuationData", "continuation").string()
        } ?: path("contents").array().firstNotNullOfOrNull {
            it.path("continuationItemRenderer", "continuationEndpoint", "continuationCommand", "token").string()
        }

    /** The best match of an "All" search, which has its own card above the rows. */
    private fun JsonElement.toSearchCard(): MusicSearchItem? {
        val titleRun = path("title", "runs").array().firstOrNull() ?: return null
        val title = titleRun.path("text").string() ?: return null
        val thumbnail = path("thumbnail", "musicThumbnailRenderer", "thumbnail", "thumbnails").array()
            .maxByOrNull { it.path("width").string()?.toIntOrNull() ?: 0 }
            ?.path("url").string()?.replace(COVER_SIZE, "=w544-h544")
        val subtitle = path("subtitle").text()
        val browseId = titleRun.path("navigationEndpoint", "browseEndpoint", "browseId").string()
        return when (titleRun.pageType()) {
            "MUSIC_PAGE_TYPE_ARTIST" -> MusicSearchItem.Artist(MusicArtistItem(browseId ?: return null, title, subtitle, thumbnail))
            else -> {
                val videoId = titleRun.path("navigationEndpoint", "watchEndpoint", "videoId").string() ?: return null
                val runs = path("subtitle", "runs").array()
                val isSong = titleRun.musicVideoType() == AUDIO_TRACK_VIDEO_TYPE
                if (isSong) {
                    MusicSearchItem.Song(
                        MusicTrack(
                            videoId = videoId,
                            title = title,
                            artists = runs.artists(),
                            album = runs.album(),
                            thumbnailUrl = thumbnail,
                            artworkUrl = thumbnail,
                            durationSeconds = runs.mapNotNull { it.path("text").string() }.lastOrNull { DURATION.matches(it) }?.toSeconds(),
                            artistLinks = runs.artistLinks(),
                        ),
                    )
                } else {
                    MusicSearchItem.Video(videoId, title, subtitle, thumbnail, durationSeconds = null)
                }
            }
        }
    }

    /**
     * A row of an "All" search, or null for one this app doesn't show, such as a person's profile.
     * What it is, is told by the page it links to, or for a song or a video, by its play button.
     *
     * The line below the title names what the result is only where results of every kind mix,
     * as on the best match ([keepKind]); a section or a chip of one kind already names it. An
     * album's kind, such as "Single" or "EP", stays everywhere, since "Albums" doesn't tell them apart.
     *
     * @param startsWithKind Whether the line starts with what the result is, as on the "All" search.
     */
    private fun JsonElement.toSearchItem(startsWithKind: Boolean, keepKind: Boolean): MusicSearchItem? {
        val columns = path("flexColumns").array()
            .map { it.path("musicResponsiveListItemFlexColumnRenderer", "text") }
        val title = columns.firstOrNull().text() ?: return null
        val byline = columns.getOrNull(1).text()
        // An artist's line starts with its kind even in a list of artists.
        val kindFirst = startsWithKind || pageType() == "MUSIC_PAGE_TYPE_ARTIST"
        val subtitle = if (kindFirst && !keepKind) byline?.withoutFirstPart() else byline
        val thumbnail = path("thumbnail", "musicThumbnailRenderer", "thumbnail", "thumbnails").array()
            .maxByOrNull { it.path("width").string()?.toIntOrNull() ?: 0 }
            ?.path("url").string()?.replace(COVER_SIZE, "=w544-h544")
        val browseId = path("navigationEndpoint", "browseEndpoint", "browseId").string()
        val play = path(
            "overlay", "musicItemThumbnailOverlayRenderer", "content", "musicPlayButtonRenderer", "playNavigationEndpoint",
        )
        val pageType = pageType()
        return when (pageType) {
            "MUSIC_PAGE_TYPE_ARTIST" -> MusicSearchItem.Artist(MusicArtistItem(browseId ?: return null, title, subtitle, thumbnail))
            "MUSIC_PAGE_TYPE_ALBUM", "MUSIC_PAGE_TYPE_PLAYLIST" -> {
                val playlistId = play.path("watchPlaylistEndpoint", "playlistId").string()
                    ?: browseId?.removePrefix("VL")
                    ?: return null
                MusicSearchItem.Collection(
                    MusicCollection(
                        playlistId = playlistId,
                        title = title,
                        subtitle = if (pageType == "MUSIC_PAGE_TYPE_ALBUM") byline else subtitle,
                        thumbnailUrl = thumbnail,
                        artistLinks = columns.getOrNull(1).path("runs").array().artistLinks(),
                    ),
                    isAlbum = pageType == "MUSIC_PAGE_TYPE_ALBUM",
                )
            }
            // A podcast show's page is its playlist's, with a prefix.
            "MUSIC_PAGE_TYPE_PODCAST_SHOW_DETAIL_PAGE" ->
                MusicSearchItem.Podcast(browseId?.removePrefix("MPSP") ?: return null, title, subtitle, thumbnail)
            // A profile, which this app has no page for.
            null -> {
                val watch = play.path("watchEndpoint") ?: return null
                val videoId = watch.path("videoId").string() ?: return null
                val type = watch.path("watchEndpointMusicSupportedConfigs", "watchEndpointMusicConfig", "musicVideoType").string()
                if (type == AUDIO_TRACK_VIDEO_TYPE) {
                    toTrack(startsWithKind)?.let { MusicSearchItem.Song(it) }
                } else {
                    MusicSearchItem.Video(
                        videoId = videoId,
                        title = title,
                        subtitle = subtitle,
                        thumbnailUrl = thumbnail,
                        durationSeconds = columns.flatMap { it.path("runs").array() }
                            .mapNotNull { it.path("text").string() }
                            .lastOrNull { DURATION.matches(it) }?.toSeconds(),
                    )
                }
            }
            else -> null
        }
    }

    /** A radio's queue panel, or its continuation; both list songs the same way. */
    private fun JsonElement.toRadioPage(playlistId: String, album: QueueAlbum? = null) = RadioPage(
        tracks = path("contents").array().mapNotNull { song ->
            song.queueSong()?.toQueueTrack()?.let { track ->
                if (album == null || track.album != null) return@let track
                track.copy(
                    album = album.title,
                    thumbnailUrl = album.coverUrl ?: track.thumbnailUrl,
                    artworkUrl = album.coverUrl?.replace(COVER_SIZE, "=w544-h544") ?: track.artworkUrl,
                )
            }
        },
        playlistId = playlistId,
        album = album,
        continuation = path("continuations").array().firstNotNullOfOrNull {
            (it.path("nextRadioContinuationData") ?: it.path("nextContinuationData"))?.path("continuation").string()
        },
    )

    /**
     * A queue panel entry's song. Some entries come wrapped, pairing the song with its music
     * video, and either may come first. The song is taken, since only it names its album and
     * shows the album's cover.
     */
    private fun JsonElement.queueSong(): JsonElement? =
        versions().let { versions -> versions.firstOrNull { it.musicVideoType() == AUDIO_TRACK_VIDEO_TYPE } ?: versions.firstOrNull() }

    /** A queue panel entry's versions: the one shown first, then the one paired with it, if any. */
    private fun JsonElement.versions(): List<JsonElement> = listOfNotNull(
        path("playlistPanelVideoRenderer")
            ?: path("playlistPanelVideoWrapperRenderer", "primaryRenderer", "playlistPanelVideoRenderer"),
    ) + path("playlistPanelVideoWrapperRenderer", "counterpart").array()
        .mapNotNull { it.path("counterpartRenderer", "playlistPanelVideoRenderer") }

    /** What a queue panel song is, such as [AUDIO_TRACK_VIDEO_TYPE] or a music video. */
    private fun JsonElement?.musicVideoType(): String? = path(
        "navigationEndpoint", "watchEndpoint", "watchEndpointMusicSupportedConfigs", "watchEndpointMusicConfig",
        "musicVideoType",
    ).string()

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
            artistLinks = path("longBylineText", "runs").array().artistLinks(),
        )
    }

    /**
     * A song row. Its second column reads like "Artist • Album • 3:45" or "Artist • 1.2M views".
     *
     * @param startsWithKind Whether the row is in a list of results of every kind, where the
     *   second column starts with what the result is, such as "Song • Artist • 3:45". That part
     *   is left out, so it isn't taken for an artist without a page.
     */
    private fun JsonElement.toTrack(startsWithKind: Boolean = false): MusicTrack? {
        val columns = path("flexColumns").array()
            .map { it.path("musicResponsiveListItemFlexColumnRenderer", "text", "runs").array() }
            .mapIndexed { index, runs -> if (startsWithKind && index == 1) runs.withoutKind() else runs }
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
            // In its own column on an artist's top songs, after the plays.
            album = columns.flatten().album(),
            thumbnailUrl = thumbnail,
            // Google's image server scales covers to the size the URL asks for.
            artworkUrl = thumbnail?.replace(COVER_SIZE, "=w544-h544"),
            durationSeconds = duration,
            artistLinks = columns.getOrNull(1).orEmpty().artistLinks(),
        )
    }

    /** A byline without its first part, the kind of result, and the dot after it. */
    /** A byline without its first part, such as the kind of result; null if nothing follows it. */
    private fun String.withoutFirstPart(): String? = substringAfter(BYLINE_DOT, "").takeIf { it.isNotBlank() }

    private fun List<JsonElement>.withoutKind(): List<JsonElement> {
        val dot = indexOfFirst { it.path("text").string() == BYLINE_DOT }
        return if (dot < 0) emptyList() else drop(dot + 1)
    }

    private const val BYLINE_DOT = " • "

    private val ARTIST_PAGE_TYPES = setOf("MUSIC_PAGE_TYPE_ARTIST", "MUSIC_PAGE_TYPE_USER_CHANNEL")

    private const val ALBUM_PAGE_TYPE = "MUSIC_PAGE_TYPE_ALBUM"

    /** How the playlist of an album or a single starts. */
    private const val ALBUM_PLAYLIST_PREFIX = "OLAK5uy_"

    /** A song uploaded as audio with a still cover, which has no video of its own. */
    private const val AUDIO_TRACK_VIDEO_TYPE = "MUSIC_VIDEO_TYPE_ATV"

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
        .ifEmpty {
            // Not a length, which is all some bylines hold besides the kind of result.
            joinToString("") { it.path("text").string().orEmpty() }.substringBefore(BYLINE_DOT)
                .takeUnless { DURATION.matches(it) }.orEmpty()
        }
        .takeIf { it.isNotBlank() }

    /** The runs of a byline that link to an artist's page, once each. */
    private fun List<JsonElement>.artistLinks(): List<MusicArtistLink> = mapNotNull { run ->
        if (run.pageType() !in ARTIST_PAGE_TYPES) return@mapNotNull null
        MusicArtistLink(
            browseId = run.path("navigationEndpoint", "browseEndpoint", "browseId").string() ?: return@mapNotNull null,
            name = run.path("text").string() ?: return@mapNotNull null,
        )
    }.distinctBy { it.browseId }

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
