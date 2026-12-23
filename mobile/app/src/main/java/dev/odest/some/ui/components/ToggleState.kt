package dev.odest.some.ui.components

import androidx.annotation.StringRes
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.WatchLater
import androidx.compose.material.icons.outlined.FavoriteBorder
import androidx.compose.material.icons.outlined.WatchLater
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.odest.some.R
import dev.odest.some.music.LikedSong
import dev.odest.some.music.LikedSongs
import dev.odest.some.player.KeptVideo
import dev.odest.some.player.LikedVideos
import dev.odest.some.player.VideoList
import dev.odest.some.player.WatchLater

/**
 * Whether a song or video is in one of the app's lists, such as the liked ones, for the heart in
 * the player and the choices in the menus: the icon and label it shows now, and the toggle.
 *
 * @property enabled False until the list has been read, and for an item that can't be in it,
 *   such as a file another app shared.
 */
class ToggleState internal constructor(
    val isOn: Boolean,
    val enabled: Boolean,
    private val onIcon: ImageVector,
    private val offIcon: ImageVector,
    @param:StringRes private val onLabel: Int,
    @param:StringRes private val offLabel: Int,
    private val set: (Boolean) -> Unit,
) {
    val icon: ImageVector get() = if (isOn) onIcon else offIcon

    /** What a tap does: adds the item, or takes it out. */
    @get:StringRes
    val label: Int get() = if (isOn) onLabel else offLabel

    fun toggle() {
        if (enabled) set(!isOn)
    }
}

/** Whether [song] is liked, following the liked songs as they change. */
@Composable
fun rememberLike(song: LikedSong?): ToggleState {
    val context = LocalContext.current
    val store = remember(context) { LikedSongs(context) }
    val liked by store.items.collectAsStateWithLifecycle(initialValue = null)
    return ToggleState(
        isOn = song != null && liked?.any { it.id == song.id } == true,
        enabled = song != null && liked != null,
        onIcon = Icons.Filled.Favorite,
        offIcon = Icons.Outlined.FavoriteBorder,
        onLabel = R.string.music_unlike,
        offLabel = R.string.music_like,
    ) { like -> song?.let { store.set(it, like) } }
}

/** Whether [video] is liked, following the liked videos as they change. */
@Composable
fun rememberVideoLike(video: KeptVideo?): ToggleState {
    val context = LocalContext.current
    val store = remember(context) { LikedVideos(context) }
    return rememberInList(video, store, Icons.Filled.Favorite, Icons.Outlined.FavoriteBorder, R.string.music_unlike, R.string.music_like)
}

/** Whether [video] is saved to watch later, following the list as it changes. */
@Composable
fun rememberWatchLater(video: KeptVideo?): ToggleState {
    val context = LocalContext.current
    val store = remember(context) { WatchLater(context) }
    return rememberInList(
        video, store, Icons.Filled.WatchLater, Icons.Outlined.WatchLater,
        R.string.video_watch_later_remove, R.string.video_watch_later_add,
    )
}

@Composable
private fun rememberInList(
    video: KeptVideo?,
    store: VideoList,
    onIcon: ImageVector,
    offIcon: ImageVector,
    @StringRes onLabel: Int,
    @StringRes offLabel: Int,
): ToggleState {
    val items by store.items.collectAsStateWithLifecycle(initialValue = null)
    return ToggleState(
        isOn = video != null && items?.any { it.id == video.id } == true,
        enabled = video != null && items != null,
        onIcon = onIcon,
        offIcon = offIcon,
        onLabel = onLabel,
        offLabel = offLabel,
    ) { inList -> video?.let { store.set(it, inList) } }
}
