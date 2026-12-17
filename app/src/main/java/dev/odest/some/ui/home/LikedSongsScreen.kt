package dev.odest.some.ui.home

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Shuffle
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.odest.some.R
import dev.odest.some.music.LikedSong
import dev.odest.some.music.LikedSongs
import dev.odest.some.music.toLocalSong
import dev.odest.some.music.toTrack
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.TrackRow
import dev.odest.some.ui.components.coverShape
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.ui.library.SongRow
import dev.odest.some.ui.library.LocalSongMenu
import dev.odest.some.ui.library.rememberMediaDelete
import dev.odest.some.ui.components.EmptyState
import dev.odest.some.library.LocalSong
import dev.odest.some.music.toLikedSong
import androidx.compose.material.icons.outlined.FavoriteBorder
import androidx.compose.material3.MaterialShapes
import dev.odest.some.ui.music.TrackMenu
import dev.odest.some.youtube.MusicTrack

private val Edge = 16.dp
private val GroupGap = 24.dp
private val ItemGap = 8.dp
private val RowGap = 2.dp
private val HeaderHeight = 48.dp
private val ActionHeight = 64.dp
private val CoverSize = 248.dp
private val CoverCorner = 32.dp

/**
 * The liked songs, as an album's page shows its songs: the heart cover and the title, play all and
 * shuffle, and the songs, the latest liked first. YouTube Music songs and the device's own share
 * the list.
 *
 * @param currentMusicUri The song playing, to mark its row.
 * @param onPlay Plays the liked songs in the order given, from the one at the index.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun LikedSongsScreen(
    bottomPadding: Dp,
    currentMusicUri: String?,
    onBack: () -> Unit,
    onPlay: (List<LikedSong>, Int) -> Unit,
    isOnTop: Boolean = true,
) {
    val context = LocalContext.current
    val likedSongs = remember(context) { LikedSongs(context) }
    val liked by likedSongs.items.collectAsStateWithLifecycle(initialValue = null)
    val songs = remember(liked) { liked.orEmpty().asReversed() }
    BackHandler(enabled = isOnTop, onBack = onBack)
    var menuTrack by remember { mutableStateOf<MusicTrack?>(null) }
    var menuSong by remember { mutableStateOf<LocalSong?>(null) }
    // Asked here rather than in the menu, which closes while the system asks. A deleted song
    // can't be played any more, so its like goes with it.
    var deletingSong by remember { mutableStateOf<LocalSong?>(null) }
    val deleteSong = rememberMediaDelete(onDeleted = {
        deletingSong?.toLikedSong()?.let { likedSongs.set(it, false) }
    })
    Surface(Modifier.fillMaxSize(), color = Color.Transparent, contentColor = MaterialTheme.colorScheme.onBackground) {
        Box(Modifier.fillMaxSize()) {
            LazyColumn(
                contentPadding = PaddingValues(
                    start = Edge, end = Edge,
                    top = CollectionContentTop, bottom = Edge + bottomPadding,
                ),
                verticalArrangement = Arrangement.spacedBy(RowGap),
                // The whole width scrolls, even beside the column the page keeps to.
                horizontalAlignment = Alignment.CenterHorizontally,
                modifier = Modifier.fillMaxSize(),
            ) {
                item {
                    Column(
                        Modifier.widthIn(max = ListMaxWidth).fillMaxWidth().padding(bottom = GroupGap),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        IconCover(Icons.Filled.Favorite, Modifier.size(CoverSize).clip(RoundedCornerShape(CoverCorner)))
                        Text(
                            stringResource(R.string.library_liked_songs),
                            style = MaterialTheme.typography.headlineLargeEmphasized,
                            textAlign = TextAlign.Center,
                            modifier = Modifier.fillMaxWidth().padding(top = GroupGap),
                        )
                        Row(
                            Modifier.fillMaxWidth().padding(top = GroupGap),
                            horizontalArrangement = Arrangement.spacedBy(ItemGap),
                        ) {
                            Button(
                                onClick = { onPlay(songs, 0) },
                                enabled = songs.isNotEmpty(),
                                shapes = ButtonDefaults.shapes(),
                                modifier = Modifier.weight(1f).height(ActionHeight),
                            ) {
                                Icon(Icons.Filled.PlayArrow, null)
                                Spacer(Modifier.width(ItemGap))
                                Text(stringResource(R.string.home_music_play_all), style = MaterialTheme.typography.titleMedium)
                            }
                            FilledTonalIconButton(
                                onClick = { onPlay(songs.shuffled(), 0) },
                                enabled = songs.isNotEmpty(),
                                shapes = IconButtonDefaults.shapes(),
                                modifier = Modifier.size(ActionHeight),
                            ) {
                                Icon(Icons.Filled.Shuffle, stringResource(R.string.music_shuffle))
                            }
                        }
                    }
                }
                if (songs.isNotEmpty()) {
                    item {
                        Row(Modifier.widthIn(max = ListMaxWidth).fillMaxWidth().height(HeaderHeight), verticalAlignment = Alignment.CenterVertically) {
                            Text(stringResource(R.string.collection_tracks), style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
                            Text(
                                pluralStringResource(R.plurals.collection_count, songs.size, songs.size),
                                style = MaterialTheme.typography.labelLarge,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                } else if (liked != null) {
                    // Once the last like is taken back here; the Library shows no card without likes.
                    item {
                        EmptyState(
                            icon = Icons.Outlined.FavoriteBorder,
                            shape = MaterialShapes.Clover4Leaf,
                            title = stringResource(R.string.empty_title),
                            message = stringResource(R.string.library_liked_empty),
                            modifier = Modifier.widthIn(max = ListMaxWidth).fillMaxWidth(),
                        )
                    }
                }
                itemsIndexed(songs, key = { _, song -> song.id }) { index, song ->
                    val shape = segmentedShape(index, songs.size)
                    val rowModifier = Modifier.widthIn(max = ListMaxWidth)
                    val isCurrent = song.id == currentMusicUri
                    val track = song.toTrack()
                    if (track != null) {
                        TrackRow(
                            track = track,
                            shape = shape,
                            onClick = { onPlay(songs, index) },
                            onLongClick = { menuTrack = track },
                            modifier = rowModifier,
                            isCurrent = isCurrent,
                        )
                    } else {
                        song.toLocalSong()?.let { local ->
                            SongRow(
                                song = local,
                                shape = shape,
                                artShape = coverShape(local.id),
                                isCurrent = isCurrent,
                                onClick = { onPlay(songs, index) },
                                onLongClick = { menuSong = local },
                                modifier = rowModifier,
                            )
                        }
                    }
                }
            }
            CollectionToolbar(onBack)
            menuTrack?.let { TrackMenu(it, onDismiss = { menuTrack = null }) }
            menuSong?.let { song ->
                LocalSongMenu(
                    song = song,
                    onDelete = {
                        deletingSong = song
                        deleteSong(song.uri, song.title)
                    },
                    onDismiss = { menuSong = null },
                )
            }
        }
    }
}
