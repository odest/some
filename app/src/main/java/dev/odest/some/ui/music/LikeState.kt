package dev.odest.some.ui.music

import androidx.annotation.StringRes
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.outlined.FavoriteBorder
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.odest.some.R
import dev.odest.some.music.LikedSong
import dev.odest.some.music.LikedSongs
import dev.odest.some.player.LikedVideo
import dev.odest.some.player.LikedVideos

/**
 * Whether a song or video is liked, for the heart in the player and the like in the menus.
 *
 * @property enabled False until the liked items have been read, and for one that can't be liked,
 *   such as a file another app shared.
 */
class LikeState internal constructor(
    val isLiked: Boolean,
    val enabled: Boolean,
    private val setLiked: (Boolean) -> Unit,
) {
    val icon: ImageVector get() = if (isLiked) Icons.Filled.Favorite else Icons.Outlined.FavoriteBorder

    @get:StringRes
    val label: Int get() = if (isLiked) R.string.music_unlike else R.string.music_like

    /** Likes the item, or takes the like back. */
    fun toggle() {
        if (enabled) setLiked(!isLiked)
    }
}

/** Whether [song] is liked, following the liked songs as they change. */
@Composable
fun rememberLike(song: LikedSong?): LikeState {
    val context = LocalContext.current
    val store = remember(context) { LikedSongs(context) }
    val liked by store.items.collectAsStateWithLifecycle(initialValue = null)
    val isLiked = song != null && liked?.any { it.id == song.id } == true
    return LikeState(isLiked, enabled = song != null && liked != null) { like -> song?.let { store.set(it, like) } }
}

/** Whether [video] is liked, following the liked videos as they change. */
@Composable
fun rememberVideoLike(video: LikedVideo?): LikeState {
    val context = LocalContext.current
    val store = remember(context) { LikedVideos(context) }
    val liked by store.items.collectAsStateWithLifecycle(initialValue = null)
    val isLiked = video != null && liked?.any { it.id == video.id } == true
    return LikeState(isLiked, enabled = video != null && liked != null) { like -> video?.let { store.set(it, like) } }
}
