package dev.odest.some.ui.library

import dev.odest.some.library.Playlist
import dev.odest.some.music.LikedSong
import dev.odest.some.music.toLocalSong
import dev.odest.some.player.KeptVideo
import dev.odest.some.player.thumbnail
import dev.odest.some.ui.home.CoverMosaic

/** What a song's cover loads from: a file's album cover, or a YouTube Music song's artwork. */
internal val LikedSong.cover: Any? get() = toLocalSong()?.thumbnail ?: artworkUrl

/**
 * A music playlist's cover: the first four songs' covers from four songs up, the first song's
 * below that, and null while it is empty, for its icon to stand in.
 */
internal fun Playlist<LikedSong>.musicCover(): Any? = when {
    items.size >= MOSAIC_SIZE -> CoverMosaic(items[0].cover, items[1].cover, items[2].cover, items[3].cover)
    items.isNotEmpty() -> items.first().cover
    else -> null
}

/** A video playlist's cover: its first video's thumbnail, or null while it is empty. */
internal fun Playlist<KeptVideo>.videoCover(): Any? = items.firstOrNull()?.thumbnail

/** How many songs a playlist needs for its cover to be a [CoverMosaic]. */
private const val MOSAIC_SIZE = 4
