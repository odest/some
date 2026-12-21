package dev.odest.some.ui.home

import dev.odest.some.library.DeviceGroupKind
import dev.odest.some.youtube.MusicArtistLink
import dev.odest.some.youtube.MusicCollection
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** A YouTube Music page opened over the tabs. They stack, so back returns to the one before. */
@Serializable
sealed interface MusicRoute {
    /** Tells pages apart, so one page doesn't take another's state. */
    val key: String

    @Serializable
    @SerialName("collection")
    data class Collection(val collection: MusicCollection) : MusicRoute {
        override val key get() = "collection:${collection.playlistId}"
    }

    @Serializable
    @SerialName("artist")
    data class Artist(val artist: MusicArtistLink) : MusicRoute {
        override val key get() = "artist:${artist.browseId}"
    }

    /** The songs liked in Some, from the Library. */
    @Serializable
    @SerialName("liked")
    data object Liked : MusicRoute {
        override val key get() = "liked"
    }

    /** A music playlist made in Some, from the Library. */
    @Serializable
    @SerialName("playlist")
    data class Playlist(val id: String) : MusicRoute {
        override val key get() = "playlist:$id"
    }

    /** An album, artist, or folder of the music on the device, from the Library. */
    @Serializable
    @SerialName("device_group")
    data class DeviceGroup(val kind: DeviceGroupKind, val id: String) : MusicRoute {
        override val key get() = "device:${kind.name}:$id"
    }
}
