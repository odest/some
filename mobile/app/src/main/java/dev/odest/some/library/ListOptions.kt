package dev.odest.some.library

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map
import java.text.Collator

private val Context.listOptionsDataStore: DataStore<Preferences> by preferencesDataStore(name = "list_options")

/** Whether a list shows its items as rows or as a grid of covers. */
enum class ListLayout { LIST, GRID }

/** What a list can be ordered by. */
interface SortKey {
    /**
     * Whether the order starts from the highest: the latest, longest or largest first. Titles and
     * names start from the lowest, A to Z.
     */
    val startsHigh: Boolean
}

/** The orders the songs on the device or in a list of the app's own can be in. */
enum class SongSort(override val startsHigh: Boolean) : SortKey { RECENT(true), TITLE(false), ARTIST(false), LENGTH(true) }

/** The orders the videos on the device can be in. */
enum class VideoSort(override val startsHigh: Boolean) : SortKey { RECENT(true), TITLE(false), SIZE(true), LENGTH(true) }

/** The orders the videos in a list of the app's own can be in. */
enum class KeptVideoSort(override val startsHigh: Boolean) : SortKey { RECENT(true), TITLE(false), CHANNEL(false), LENGTH(true) }

/** The orders a page of playlists or saved collections can be in. */
enum class CollectionSort(override val startsHigh: Boolean) : SortKey { RECENT(true), TITLE(false) }

/** The orders the albums, artists, or folders of the music on the device can be in. */
enum class GroupSort(override val startsHigh: Boolean) : SortKey { RECENT(true), NAME(false) }

/** The orders the subscribed channels can be in. */
enum class SubscriptionSort(override val startsHigh: Boolean) : SortKey { LAST_UPLOAD(true), NAME(false) }

/**
 * One way to order a list: what by, and whether it runs the other way from the key's usual one.
 */
data class ListOrder<T : SortKey>(val sort: T, val reversed: Boolean = false) {
    /** Whether the order runs from the highest to the lowest. */
    val descending: Boolean get() = sort.startsHigh != reversed
}

/** Each list whose order is kept, with the order it starts in. */
enum class OrderedList {
    DEVICE_SONGS,
    DEVICE_ALBUMS,
    DEVICE_ARTISTS,
    DEVICE_FOLDERS,
    DEVICE_GROUP_SONGS,
    DEVICE_VIDEOS,
    MUSIC_PLAYLISTS,
    VIDEO_PLAYLISTS,
    SAVED_MUSIC,
    SAVED_VIDEOS,
    LIKED_SONGS,
    SONG_PLAYLIST,
    LIKED_VIDEOS,
    WATCH_LATER,
    VIDEO_PLAYLIST,
    SUBSCRIPTIONS,
}

/**
 * How the app's lists are shown: each list's order and layout, kept on the device so they stay as
 * they were left.
 */
class ListOptions(context: Context) {

    private val store = context.applicationContext.listOptionsDataStore

    val songLayout: Flow<ListLayout> = store.data.map { layoutOf(it[SONG_LAYOUT], ListLayout.LIST) }
    val videoLayout: Flow<ListLayout> = store.data.map { layoutOf(it[VIDEO_LAYOUT], ListLayout.GRID) }

    suspend fun setSongLayout(layout: ListLayout) = store.edit { it[SONG_LAYOUT] = layout.name }
    suspend fun setVideoLayout(layout: ListLayout) = store.edit { it[VIDEO_LAYOUT] = layout.name }

    /** The layout kept for [list], or [default] until one is chosen. */
    fun layout(list: OrderedList, default: ListLayout): Flow<ListLayout> = store.data.map { layoutOf(it[layoutKey(list)], default) }

    suspend fun setLayout(list: OrderedList, layout: ListLayout) = store.edit { it[layoutKey(list)] = layout.name }

    private fun layoutKey(list: OrderedList) = stringPreferencesKey("${list.name.lowercase()}_layout")

    /** The order kept for [list], or [default] until one is chosen. */
    fun <T> order(list: OrderedList, sorts: List<T>, default: ListOrder<T>): Flow<ListOrder<T>> where T : Enum<T>, T : SortKey =
        store.data.map { prefs ->
            val sort = sorts.firstOrNull { it.name == prefs[sortKey(list)] }
            if (sort == null) default else ListOrder(sort, prefs[reversedKey(list)] ?: false)
        }

    suspend fun <T> setOrder(list: OrderedList, order: ListOrder<T>) where T : Enum<T>, T : SortKey {
        store.edit {
            it[sortKey(list)] = order.sort.name
            it[reversedKey(list)] = order.reversed
        }
    }

    private fun sortKey(list: OrderedList) = stringPreferencesKey("${list.name.lowercase()}_sort")
    private fun reversedKey(list: OrderedList) = booleanPreferencesKey("${list.name.lowercase()}_reversed")

    private fun layoutOf(name: String?, default: ListLayout) = ListLayout.entries.firstOrNull { it.name == name } ?: default

    private companion object {
        val SONG_LAYOUT = stringPreferencesKey("song_layout")
        val VIDEO_LAYOUT = stringPreferencesKey("video_layout")
    }
}

/** [items] ordered by [ascending] when [order] runs from the lowest, the other way otherwise. */
private fun <T> List<T>.sortedBy(order: ListOrder<*>, ascending: Comparator<T>): List<T> =
    sortedWith(if (order.descending) ascending.reversed() else ascending)

/** [items], kept oldest first, in the order they were added, the latest first when [order] says so. */
private fun <T> List<T>.byAdding(order: ListOrder<*>): List<T> = if (order.descending) asReversed() else this

/** Compares text in the device's language order. */
private fun <T> textOrder(text: (T) -> String): Comparator<T> {
    val collator = Collator.getInstance()
    return Comparator { a, b -> collator.compare(text(a), text(b)) }
}

/** What has [text] first, whichever way the order runs, and the rest by it; what has none last. */
private fun <T> List<T>.sortedByText(order: ListOrder<*>, text: (T) -> String?, then: Comparator<T>): List<T> {
    val (with, without) = partition { text(it) != null }
    return with.sortedBy(order, textOrder<T> { text(it).orEmpty() }.then(then)) + without.sortedWith(then)
}

/** The songs on the device in [order]. */
fun sortSongs(songs: List<LocalSong>, order: ListOrder<SongSort>): List<LocalSong> = when (order.sort) {
    SongSort.RECENT -> songs.sortedBy(order, compareBy { it.dateAdded })
    SongSort.TITLE -> songs.sortedBy(order, textOrder { it.title })
    SongSort.ARTIST -> songs.sortedByText(order, { it.artist }, textOrder { it.title })
    SongSort.LENGTH -> songs.sortedBy(order, compareBy { it.durationMs })
}

/** The videos on the device in [order]. */
fun sortVideos(videos: List<LocalVideo>, order: ListOrder<VideoSort>): List<LocalVideo> = when (order.sort) {
    VideoSort.RECENT -> videos.sortedBy(order, compareBy { it.dateAdded })
    VideoSort.TITLE -> videos.sortedBy(order, textOrder { it.title })
    VideoSort.SIZE -> videos.sortedBy(order, compareBy { it.sizeBytes })
    VideoSort.LENGTH -> videos.sortedBy(order, compareBy { it.durationMs })
}

/**
 * Songs kept in a list of the app's own, given oldest first, in [order]. Songs whose length isn't
 * known go last.
 */
fun <T> sortKeptSongs(
    songs: List<T>,
    order: ListOrder<SongSort>,
    title: (T) -> String,
    artist: (T) -> String?,
    durationMs: (T) -> Long?,
): List<T> = when (order.sort) {
    SongSort.RECENT -> songs.byAdding(order)
    SongSort.TITLE -> songs.sortedBy(order, textOrder(title))
    SongSort.ARTIST -> songs.sortedByText(order, artist, textOrder(title))
    SongSort.LENGTH -> {
        val (known, unknown) = songs.partition { durationMs(it) != null }
        known.sortedBy(order, compareBy { durationMs(it) }) + unknown
    }
}

/** Videos kept in a list of the app's own, given oldest first, in [order], as [sortKeptSongs] does. */
fun <T> sortKeptVideos(
    videos: List<T>,
    order: ListOrder<KeptVideoSort>,
    title: (T) -> String,
    channel: (T) -> String?,
    durationSeconds: (T) -> Long?,
): List<T> = when (order.sort) {
    KeptVideoSort.RECENT -> videos.byAdding(order)
    KeptVideoSort.TITLE -> videos.sortedBy(order, textOrder(title))
    KeptVideoSort.CHANNEL -> videos.sortedByText(order, channel, textOrder(title))
    KeptVideoSort.LENGTH -> {
        val (known, unknown) = videos.partition { durationSeconds(it) != null }
        known.sortedBy(order, compareBy { durationSeconds(it) }) + unknown
    }
}

/**
 * [items], given the latest first, in [order]. The [pinned] ones, such as the liked songs, stay
 * first in the order given.
 */
fun <T> sortCollections(items: List<T>, order: ListOrder<CollectionSort>, title: (T) -> String, pinned: (T) -> Boolean): List<T> {
    val (first, rest) = items.partition(pinned)
    val sorted = when (order.sort) {
        // Given the latest first, so the other way round is the oldest first.
        CollectionSort.RECENT -> if (order.descending) rest else rest.asReversed()
        CollectionSort.TITLE -> rest.sortedBy(order, textOrder(title))
    }
    return first + sorted
}

/**
 * The albums, artists, or folders of the music on the device in [order]: by the latest song added
 * to each, or by name. Those without a name go last.
 */
fun sortGroups(groups: List<DeviceGroup>, order: ListOrder<GroupSort>): List<DeviceGroup> = when (order.sort) {
    GroupSort.RECENT -> groups.sortedBy(order, compareBy { it.latestAdded })
    GroupSort.NAME -> groups.sortedByText(order, { it.name }, compareByDescending { it.latestAdded })
}

/**
 * Channels in [order]: by when each last uploaded, or by name. Channels whose last upload isn't
 * known go last.
 */
fun <T> sortSubscriptions(channels: List<T>, order: ListOrder<SubscriptionSort>, name: (T) -> String, lastUploadAt: (T) -> Long?): List<T> =
    when (order.sort) {
        SubscriptionSort.LAST_UPLOAD -> {
            val (known, unknown) = channels.partition { lastUploadAt(it) != null }
            known.sortedBy(order, compareBy { lastUploadAt(it) }) + unknown.sortedWith(textOrder(name))
        }
        SubscriptionSort.NAME -> channels.sortedBy(order, textOrder(name))
    }
