package dev.odest.some.ui.home

import android.content.Context
import android.content.Intent
import android.widget.Toast
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.PlaylistPlay
import androidx.compose.material.icons.automirrored.outlined.QueueMusic
import androidx.compose.material.icons.filled.Bookmark
import androidx.compose.material.icons.outlined.AccountCircle
import androidx.compose.material.icons.outlined.BookmarkBorder
import androidx.compose.material.icons.outlined.Person
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.Shuffle
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.ui.components.rememberPanelSheetState
import dev.odest.some.youtube.MusicCollection
import dev.odest.some.youtube.MusicTrack
import dev.odest.some.youtube.SavedCollection
import dev.odest.some.youtube.SavedCollections
import dev.odest.some.youtube.SavedKind
import dev.odest.some.youtube.YouTubeVideo
import dev.odest.some.youtube.savedMusic
import dev.odest.some.youtube.toMusicCollection
import kotlinx.coroutines.launch

/**
 * A list that holds songs or videos, as its long-press menu knows it: an album, playlist, or mix
 * from YouTube Music, or a playlist or podcast from YouTube.
 */
sealed interface MenuCollection {
    val title: String
    val subtitle: String?
    val thumbnailUrl: String?

    data class Music(val collection: MusicCollection) : MenuCollection {
        override val title get() = collection.title
        override val subtitle get() = collection.subtitle
        override val thumbnailUrl get() = collection.thumbnailUrl
    }

    data class Video(
        val url: String,
        override val title: String,
        val channelName: String?,
        val channelUrl: String?,
        override val thumbnailUrl: String?,
        val videoCount: Long? = null,
        val squareThumbnail: Boolean = false,
    ) : MenuCollection {
        override val subtitle get() = channelName
    }

    companion object {
        /** A saved collection as it was when saved. */
        fun of(saved: SavedCollection): MenuCollection = when (saved.kind) {
            SavedKind.MUSIC -> Music(saved.toMusicCollection())
            SavedKind.VIDEO -> Video(
                url = saved.id,
                title = saved.title,
                channelName = saved.subtitle,
                channelUrl = saved.channelUrl,
                thumbnailUrl = saved.thumbnailUrl,
                videoCount = saved.videoCount,
                squareThumbnail = saved.squareThumbnail,
            )
        }
    }
}

/** The collection as the library keeps it. */
private fun MenuCollection.toSaved(): SavedCollection = when (this) {
    is MenuCollection.Music -> savedMusic(collection)
    is MenuCollection.Video -> SavedCollection(
        kind = SavedKind.VIDEO,
        id = url,
        title = title,
        subtitle = channelName,
        thumbnailUrl = thumbnailUrl,
        videoCount = videoCount,
        squareThumbnail = squareThumbnail,
        channelUrl = channelUrl,
    )
}

/**
 * Plays what a collection's menu loaded, as its page's buttons do, handed down from the tabs,
 * which own the players: music takes the player sheet back from a video, and the queue actions
 * start the music if nothing is playing.
 */
class CollectionPlayer(
    val playMusic: (tracks: List<MusicTrack>, collection: MusicCollection) -> Unit,
    val queueMusic: (tracks: List<MusicTrack>, collection: MusicCollection, next: Boolean) -> Unit,
    val playVideos: (List<YouTubeVideo>) -> Unit,
)

val LocalCollectionPlayer = staticCompositionLocalOf { CollectionPlayer({ _, _ -> }, { _, _, _ -> }, {}) }

/** One choice in [CollectionMenu]. */
private class CollectionAction(val icon: ImageVector, val label: String, val onClick: () -> Unit)

/**
 * What can be done with an album, playlist, or podcast besides opening it, in a bottom sheet
 * opened by a long press on it anywhere: the collection on top, its choices below as one
 * segmented group. Playing and queueing load the whole collection first, as its page's buttons
 * do, and the sheet closes at once; the music or video starts once it is in.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun CollectionMenu(collection: MenuCollection, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val sheetState = rememberPanelSheetState()
    val scope = rememberCoroutineScope()
    val player = LocalCollectionPlayer.current
    val openArtist = LocalOpenArtist.current
    val openChannel = LocalOpenChannel.current

    val savedStore = remember(context) { SavedCollections(context) }
    val savedItems by savedStore.items.collectAsStateWithLifecycle(initialValue = null)
    val saved = remember(collection) { collection.toSaved() }
    val isSaved = savedItems?.any { it.kind == saved.kind && it.id == saved.id } == true

    // Slides the sheet away before it leaves, instead of cutting it off.
    val close = {
        scope.launch { sheetState.hide() }.invokeOnCompletion { onDismiss() }
    }
    val choose = { action: () -> Unit ->
        action()
        close()
    }
    val failed = {
        Toast.makeText(context, R.string.load_error_message, Toast.LENGTH_SHORT).show()
    }

    // The same ViewModels as the collection's page, so a page already open has its songs ready.
    val actions = when (collection) {
        is MenuCollection.Music -> {
            val model: CollectionViewModel = viewModel(key = collection.collection.playlistId)
            val withTracks = { use: (List<MusicTrack>) -> Unit ->
                choose { model.load(collection.collection.playlistId, onAllLoaded = use, onFailure = failed) }
            }
            listOf(
                CollectionAction(Icons.Outlined.PlayArrow, stringResource(R.string.home_music_play_all)) {
                    withTracks { player.playMusic(it, collection.collection) }
                },
                CollectionAction(Icons.Outlined.Shuffle, stringResource(R.string.music_shuffle)) {
                    withTracks { player.playMusic(it.shuffled(), collection.collection) }
                },
                CollectionAction(Icons.AutoMirrored.Outlined.PlaylistPlay, stringResource(R.string.track_play_next)) {
                    withTracks { player.queueMusic(it, collection.collection, true) }
                },
                CollectionAction(Icons.AutoMirrored.Outlined.QueueMusic, stringResource(R.string.track_add_to_queue)) {
                    withTracks { player.queueMusic(it, collection.collection, false) }
                },
            ) + collection.collection.artistLinks.map { link ->
                CollectionAction(Icons.Outlined.Person, stringResource(R.string.artist_open_named, link.name)) {
                    choose { openArtist(link) }
                }
            }
        }
        is MenuCollection.Video -> {
            val model: ChannelViewModel = viewModel(key = collection.url)
            listOfNotNull(
                CollectionAction(Icons.Outlined.PlayArrow, stringResource(R.string.home_music_play_all)) {
                    choose { model.playAll(collection.url, onFailure = failed, onReady = player.playVideos) }
                },
                CollectionAction(Icons.Outlined.Shuffle, stringResource(R.string.music_shuffle)) {
                    choose { model.playAll(collection.url, onFailure = failed) { player.playVideos(it.shuffled()) } }
                },
                collection.channelUrl?.let { url ->
                    CollectionAction(Icons.Outlined.AccountCircle, stringResource(R.string.collection_open_channel)) {
                        choose { openChannel(url) }
                    }
                },
            )
        }
    } + listOfNotNull(
        // Waits until the saved ones are read, so it says the right one.
        savedItems?.let {
            CollectionAction(
                if (isSaved) Icons.Filled.Bookmark else Icons.Outlined.BookmarkBorder,
                stringResource(if (isSaved) R.string.collection_unsave else R.string.collection_save),
            ) {
                // Closes once it is written, before the sheet's scope goes with it.
                scope.launch { if (isSaved) savedStore.remove(saved.kind, saved.id) else savedStore.add(saved) }
                    .invokeOnCompletion { close() }
            }
        },
        CollectionAction(Icons.Outlined.Share, stringResource(R.string.track_share)) {
            choose { context.share(collection) }
        },
    )

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        Header(collection)
        Column(
            verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
            modifier = Modifier.padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 24.dp),
        ) {
            actions.forEachIndexed { index, action ->
                SegmentedListItem(
                    onClick = action.onClick,
                    shapes = ListItemDefaults.segmentedShapes(index, actions.size),
                    colors = ListItemDefaults.segmentedColors(),
                    leadingContent = { Icon(action.icon, contentDescription = null) },
                ) {
                    Text(action.label)
                }
            }
        }
    }
}

/**
 * The collection the menu is for: its cover, square for music and for a video playlist with a
 * square cover, horizontal for other video playlists, as in the lists, and its names.
 */
@Composable
private fun Header(collection: MenuCollection) {
    val wide = collection is MenuCollection.Video && !collection.squareThumbnail
    Row(
        modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = (if (wide) Modifier.width(112.dp).aspectRatio(16f / 9f) else Modifier.size(64.dp))
                .clip(MaterialTheme.shapes.large)
                .background(MaterialTheme.colorScheme.surfaceContainerHighest),
        ) {
            AsyncImage(
                model = collection.thumbnailUrl,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
        Spacer(Modifier.width(16.dp))
        Column {
            Text(
                text = collection.title,
                style = MaterialTheme.typography.titleLarge,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            collection.subtitle?.let {
                Text(
                    text = it,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

/** Shares the collection's link through the system's share sheet: YouTube Music's for music. */
private fun Context.share(collection: MenuCollection) {
    val link = when (collection) {
        is MenuCollection.Music -> "https://music.youtube.com/playlist?list=${collection.collection.playlistId}"
        is MenuCollection.Video -> collection.url
    }
    val send = Intent(Intent.ACTION_SEND)
        .setType("text/plain")
        .putExtra(Intent.EXTRA_TEXT, link)
    startActivity(Intent.createChooser(send, null))
}
