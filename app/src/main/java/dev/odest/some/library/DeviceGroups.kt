package dev.odest.some.library

import kotlinx.serialization.Serializable
import java.util.Locale

/** How the music on the device can be grouped, by the tags MediaStore read from each file. */
@Serializable
enum class DeviceGroupKind { ALBUM, ARTIST, FOLDER }

/**
 * Songs on the device that share an album, an artist, or a folder.
 *
 * @property key Tells groups of one kind apart, and finds the group again when its page opens.
 * @property name What the group is called, or null when the files don't say.
 * @property songs The group's songs, the first added first; never empty.
 */
data class DeviceGroup(
    val kind: DeviceGroupKind,
    val key: String,
    val name: String?,
    val songs: List<LocalSong>,
) {
    /** The song whose cover stands for the group. */
    val coverSong: LocalSong get() = songs.last()

    /** When the latest of the songs was added. */
    val latestAdded: Long get() = songs.maxOf { it.dateAdded }

    /** The artist most of an album's songs are by, or null if none says. */
    val mainArtist: String? get() = songs.mostCommon { it.artist }
}

/** The value most of the songs have, or null if none has one. */
private fun List<LocalSong>.mostCommon(value: (LocalSong) -> String?): String? =
    mapNotNull(value).groupingBy { it }.eachCount().maxByOrNull { it.value }?.key

/** The songs on the device grouped by [kind], in no particular order. */
fun groupSongs(songs: List<LocalSong>, kind: DeviceGroupKind): List<DeviceGroup> {
    val oldestFirst = songs.sortedBy { it.dateAdded }
    return when (kind) {
        // An album's ID tells two albums of the same name apart.
        DeviceGroupKind.ALBUM -> oldestFirst.groupBy { it.albumId }.map { (id, group) ->
            DeviceGroup(kind, id.toString(), group.firstNotNullOfOrNull { it.album }, group)
        }
        // YouTube Music writes one artist's name in different cases in different places, such as
        // on an artist's card and in a song's byline, so the case doesn't tell artists apart. The
        // group takes the spelling most of its songs have.
        DeviceGroupKind.ARTIST -> oldestFirst.groupBy { it.artist?.lowercase(Locale.ROOT) }.map { (key, group) ->
            DeviceGroup(kind, key.orEmpty(), group.mostCommon { it.artist }, group)
        }
        DeviceGroupKind.FOLDER -> oldestFirst.groupBy { it.folder }.map { (folder, group) ->
            DeviceGroup(kind, folder.orEmpty(), folder?.trimEnd('/')?.substringAfterLast('/'), group)
        }
    }
}
