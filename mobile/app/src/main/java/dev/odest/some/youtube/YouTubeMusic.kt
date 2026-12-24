package dev.odest.some.youtube

import com.metrolist.innertubex.InnerTube
import com.metrolist.innertubex.cipher.PlayerConfigRepository
import com.metrolist.innertubex.cipher.RemotePlayerConfigStore
import com.metrolist.innertubex.cipher.YouTubeCipherService
import com.metrolist.innertubex.extraction.AudioQuality
import com.metrolist.innertubex.extraction.ContentHints
import com.metrolist.innertubex.extraction.InnerTubeExtractor
import com.metrolist.innertubex.extraction.YtConfigParserImpl
import com.metrolist.innertubex.models.YouTubeLocale
import dev.odest.some.core.Artist
import dev.odest.some.core.Clip
import dev.odest.some.core.Collection
import dev.odest.some.core.Link
import dev.odest.some.core.Match
import dev.odest.some.core.MusicItem
import dev.odest.some.core.MusicItems
import dev.odest.some.core.MusicSearch
import dev.odest.some.core.Shelf
import dev.odest.some.core.Song
import dev.odest.some.core.Watch
import io.ktor.client.HttpClient
import io.ktor.client.engine.okhttp.OkHttp
import io.ktor.client.plugins.contentnegotiation.ContentNegotiation
import io.ktor.serialization.kotlinx.json.json
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.io.IOException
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

/** Fetches YouTube Music content anonymously. */
object YouTubeMusic {

    /** Cover sizes in Google's image URLs, such as "=w120-h120-l90-rj". */
    private val COVER_SIZE = Regex("=w\\d+-h\\d+")

    /** How the playlist of an album or a single starts. */
    private const val ALBUM_PLAYLIST_PREFIX = "OLAK5uy_"

    private const val BYLINE_DOT = " • "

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
    suspend fun home(mood: MusicMood? = null): MusicHome {
        val home = SharedCore.ask { home(mood?.params) }
        return MusicHome(home.moods.map { MusicMood(it.title, it.key) }, home.shelves.toShelves())
    }

    /**
     * The shelves of YouTube Music's explore page that can be played from: the "Trending" songs
     * and the new albums and singles. Its music videos and its moods and genres, which open pages
     * of their own, are left out.
     */
    suspend fun explore(): List<MusicShelf> = SharedCore.ask { explore() }.toShelves()

    /**
     * The first page of the album or playlist with [playlistId], as YouTube Music queues it when
     * it is played. Some albums list a song's music video in its place, which names no album and
     * shows a frame of the video, so when the playlist is an album, such songs are given its
     * [title] and its [coverUrl].
     */
    suspend fun playlist(playlistId: String, title: String? = null, coverUrl: String? = null): RadioPage =
        queue(
            MusicWatch(videoId = null, playlistId, params = null),
            title?.takeIf { playlistId.startsWith(ALBUM_PLAYLIST_PREFIX) }?.let { QueueAlbum(it, coverUrl) },
        )

    /**
     * The page of the artist with [browseId], such as "UC…": the header and the sections that
     * can be shown and played. Shelves of anything else are left out.
     */
    suspend fun artist(browseId: String): MusicArtist {
        val page = SharedCore.ask { artist(browseId) }
        return MusicArtist(
            browseId = browseId,
            name = page.artist.name,
            // The "-p" in the URL crops the wide banner to the size asked for, centred on the artist.
            pictureUrl = page.artist.picture?.large(),
            audience = page.artist.details,
            shuffle = page.shuffle?.toMusicWatch(),
            mix = page.mix?.toMusicWatch(),
            sections = buildList {
                page.songs?.let { top -> add(ArtistSection.TopSongs(top.title, top.songs.map { it.toTrack() }, top.list)) }
                page.shelves.forEach { add(it.toArtistSection()) }
                page.about?.let { add(ArtistSection.About(it.title, it.text, it.views)) }
            },
        )
    }

    /** The first page of what [watch] plays, as YouTube Music queues it. */
    suspend fun watch(watch: MusicWatch): RadioPage = queue(watch)

    /** The first page of songs matching [query]. */
    suspend fun search(query: String): MusicSearchPage =
        SharedCore.ask { searchMusicFor(query, MusicSearch.SONGS) }.toSearchPage()

    /**
     * What YouTube Music's "All" search finds for [query], grouped by kind: the best match with
     * what its card brings along, then songs, videos and podcast episodes, albums, playlists,
     * artists, and podcast shows. YouTube Music sends the results after the best match as one
     * untitled list of mixed kinds, so the groups are made here; each keeps YouTube Music's order
     * within it, and the groups come in the order their first result does. It comes whole, in one
     * page. Profiles of people are left out.
     */
    suspend fun searchAll(query: String): List<MusicSearchSection> {
        val found = SharedCore.ask { searchMusic(query) }
        // An album's card is left out, but the rows it brings along still show.
        val best = found.best?.toSearchItem()?.takeUnless { it is MusicSearchItem.Collection }
        val top = listOfNotNull(best) + found.brought.map { it.toSearchItem() }
        return buildList {
            if (top.isNotEmpty()) add(MusicSearchSection(MusicSearchSection.Kind.TOP_RESULT, top))
            found.groups.forEach { add(MusicSearchSection(it.kind.toKind(), it.items.map { item -> item.toSearchItem() })) }
        }
    }

    /**
     * The first page of what YouTube Music finds for [query] of one [kind], as its chip of that
     * kind narrows the search. Unlike the "All" search, it goes on page after page.
     */
    suspend fun search(query: String, kind: MusicSearchSection.Kind): MusicSearchKindPage =
        SharedCore.ask { searchMusicFor(query, kind.toSearch()) }.toSearchKindPage(kind)

    /** The page of results of the same kind that follows [page]. */
    suspend fun searchAfter(page: MusicSearchKindPage): MusicSearchKindPage {
        val continuation = checkNotNull(page.continuation) { "No page after the last one" }
        return SharedCore.ask { searchMusicAfter(continuation, page.kind.toSearch()) }.toSearchKindPage(page.kind)
    }

    /** The page of songs that follows [page]. */
    suspend fun searchAfter(page: MusicSearchPage): MusicSearchPage {
        val continuation = checkNotNull(page.continuation) { "No page after the last one" }
        return SharedCore.ask { searchMusicAfter(continuation, MusicSearch.SONGS) }.toSearchPage()
    }

    /**
     * The first page of the radio YouTube Music plays after the song with [videoId]: songs like
     * it, without the song itself. The radio is the song's watch playlist, "RDAMVM" and its ID,
     * as ytmusicapi and YouTube Music's own client ask for it.
     */
    suspend fun radio(videoId: String): RadioPage {
        val page = queue(MusicWatch(videoId, "RDAMVM$videoId", RADIO_PARAMS))
        return RadioPage(page.tracks.filter { it.videoId != videoId }, page.playlistId, page.continuation)
    }

    /**
     * The song with [videoId], such as one from a shared link: the first entry of its watch
     * queue, which is the song itself. A music video without an album takes the album and the
     * cover of the song it is paired with, so it is filed with the rest of that album.
     */
    suspend fun track(videoId: String): MusicTrack = SharedCore.ask { song(videoId) }.toTrack()

    /**
     * The video of the song with [videoId]: the song itself if it is a video, its music video if
     * YouTube Music pairs it with one, or null if it is only audio with a still cover.
     */
    suspend fun musicVideoId(videoId: String): String? = SharedCore.ask { videoOf(videoId) }

    /** The page of the radio that follows [page]. */
    suspend fun radioAfter(page: RadioPage): RadioPage = queue(
        MusicWatch(videoId = null, page.playlistId, params = null),
        page.album,
        checkNotNull(page.continuation) { "No page after the last one" },
    )

    /** What [watch] plays from [after] on, whose songs are given [album] where they don't name one. */
    private suspend fun queue(watch: MusicWatch, album: QueueAlbum? = null, after: String? = null): RadioPage {
        val page = SharedCore.ask {
            if (album == null) {
                queue(Watch(watch.videoId, watch.playlistId, watch.params), after)
            } else {
                songs(watch.playlistId, album.title, album.coverUrl, after)
            }
        }
        return RadioPage(page.songs.map { it.toTrack() }, watch.playlistId, page.next, album)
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

    /** Radio mode for a song's watch playlist, as ytmusicapi sends it. */
    private const val RADIO_PARAMS = "wAEB"

    /** Google's image server scales covers to the size the URL asks for. */
    private fun String.large(): String = replace(COVER_SIZE, "=w544-h544")

    private fun List<Shelf>.toShelves(): List<MusicShelf> = map { shelf ->
        val tracks = shelf.items.mapNotNull { (it as? MusicItem.Song)?.song?.toTrack() }
        if (tracks.isNotEmpty()) {
            MusicShelf.Songs(shelf.title, tracks)
        } else {
            MusicShelf.Collections(shelf.title, shelf.items.mapNotNull { (it as? MusicItem.Collection)?.collection?.toCollection() })
        }
    }

    private fun Song.toTrack() = MusicTrack(
        videoId = id,
        title = title,
        artists = artists.joinToString(", ") { it.name }.ifEmpty { null },
        album = album,
        thumbnailUrl = cover,
        artworkUrl = cover?.large(),
        durationSeconds = seconds,
        artistLinks = artists.toArtistLinks(),
    )

    /** Those of the artists that have a page, once each. */
    private fun List<Link>.toArtistLinks(): List<MusicArtistLink> =
        mapNotNull { link -> link.id?.let { MusicArtistLink(it, link.name) } }.distinctBy { it.browseId }

    private fun Collection.toCollection() = MusicCollection(id, title, details, cover?.large(), artists.toArtistLinks())

    private fun Artist.toArtistItem() = MusicArtistItem(id, name, details, picture?.large())

    /** A music video, played as a song. */
    private fun Clip.toMusicVideo() = MusicVideo(
        MusicTrack(
            videoId = video.id,
            title = video.title,
            artists = artists.joinToString(", ") { it.name }.ifEmpty { video.channel },
            album = null,
            thumbnailUrl = video.thumbnail,
            artworkUrl = video.thumbnail,
            durationSeconds = null,
            artistLinks = artists.toArtistLinks(),
        ),
        subtitle = details,
    )

    private fun Watch.toMusicWatch(): MusicWatch? = playlist?.let { MusicWatch(song, it, params) }

    /** A shelf of an artist's page, whose items are of one kind. */
    private fun Shelf.toArtistSection(): ArtistSection = when (items.first()) {
        is MusicItem.Artist ->
            ArtistSection.Artists(title, items.mapNotNull { (it as? MusicItem.Artist)?.artist?.toArtistItem() })
        is MusicItem.Video ->
            ArtistSection.Videos(title, items.mapNotNull { (it as? MusicItem.Video)?.clip?.toMusicVideo() })
        is MusicItem.Song ->
            ArtistSection.TopSongs(title, items.mapNotNull { (it as? MusicItem.Song)?.song?.toTrack() }, playlistId = null)
        else ->
            ArtistSection.Collections(title, items.mapNotNull { (it as? MusicItem.Collection)?.collection?.toCollection() })
    }

    private fun MusicItems.toSearchPage() =
        MusicSearchPage(items.mapNotNull { (it as? MusicItem.Song)?.song?.toTrack() }, next)

    private fun MusicItems.toSearchKindPage(kind: MusicSearchSection.Kind) =
        MusicSearchKindPage(items.map { it.toSearchItem() }, kind, next)

    /** A result as its group or its chip shows it, which already name what it is. */
    private fun MusicItem.toSearchItem(): MusicSearchItem = when (this) {
        is MusicItem.Song -> MusicSearchItem.Song(song.toTrack())
        is MusicItem.Video ->
            MusicSearchItem.Video(clip.video.id, clip.video.title, clip.details, clip.video.thumbnail?.large(), clip.video.seconds)
        is MusicItem.Collection -> MusicSearchItem.Collection(collection.toCollection(), collection.album)
        is MusicItem.Artist -> MusicSearchItem.Artist(artist.toArtistItem())
        is MusicItem.Podcast ->
            MusicSearchItem.Podcast(podcast.id, podcast.title, podcast.channel, podcast.thumbnail?.large())
    }

    /**
     * The best match or what comes with it. The line below its title names what it is, since
     * results of every kind mix there. An album's already does, everywhere, since "Albums" doesn't
     * tell a "Single" from an "EP", and a song's is worded by the screen.
     */
    private fun Match.toSearchItem(): MusicSearchItem {
        fun String?.withKind() = listOfNotNull(kind, this).joinToString(BYLINE_DOT).ifEmpty { null }
        return when (val item = item.toSearchItem()) {
            is MusicSearchItem.Song -> item
            is MusicSearchItem.Video -> item.copy(subtitle = item.subtitle.withKind())
            is MusicSearchItem.Collection ->
                if (item.isAlbum) item else item.copy(collection = item.collection.copy(subtitle = item.collection.subtitle.withKind()))
            is MusicSearchItem.Artist -> item.copy(artist = item.artist.copy(subtitle = item.artist.subtitle.withKind()))
            is MusicSearchItem.Podcast -> item.copy(subtitle = item.subtitle.withKind())
        }
    }

    /** What YouTube Music's chip for this kind of result asks for. The best match has none. */
    private fun MusicSearchSection.Kind.toSearch(): MusicSearch = when (this) {
        MusicSearchSection.Kind.SONGS -> MusicSearch.SONGS
        MusicSearchSection.Kind.VIDEOS -> MusicSearch.VIDEOS
        MusicSearchSection.Kind.ALBUMS -> MusicSearch.ALBUMS
        MusicSearchSection.Kind.PLAYLISTS -> MusicSearch.PLAYLISTS
        MusicSearchSection.Kind.ARTISTS -> MusicSearch.ARTISTS
        MusicSearchSection.Kind.PODCASTS -> MusicSearch.PODCASTS
        MusicSearchSection.Kind.TOP_RESULT -> throw IllegalArgumentException("The best match can't be searched on its own")
    }

    private fun MusicSearch.toKind(): MusicSearchSection.Kind = when (this) {
        MusicSearch.SONGS -> MusicSearchSection.Kind.SONGS
        MusicSearch.VIDEOS -> MusicSearchSection.Kind.VIDEOS
        MusicSearch.ALBUMS -> MusicSearchSection.Kind.ALBUMS
        MusicSearch.PLAYLISTS -> MusicSearchSection.Kind.PLAYLISTS
        MusicSearch.ARTISTS -> MusicSearchSection.Kind.ARTISTS
        MusicSearch.PODCASTS -> MusicSearchSection.Kind.PODCASTS
    }
}
