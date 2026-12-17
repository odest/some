package dev.odest.some.ui.home

import android.util.Log
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Shuffle
import androidx.compose.material.icons.automirrored.outlined.QueueMusic
import androidx.compose.ui.platform.LocalContext
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.ui.components.ArtistLinks
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.SaveButton
import dev.odest.some.ui.components.TrackRow
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.ui.music.TrackMenu
import dev.odest.some.youtube.*
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

private val Edge = 16.dp
private val GroupGap = 24.dp
private val ItemGap = 8.dp
private val RowGap = 2.dp
private val HeaderHeight = 48.dp
private val ActionHeight = 64.dp
private val CoverSize = 248.dp
private val CoverCorner = 32.dp
private const val COLLECTION_TAG = "MusicCollection"


internal class CollectionViewModel : ViewModel() {
    var tracks by mutableStateOf(emptyList<MusicTrack>())
        private set
    var loading by mutableStateOf(false)
        private set
    var failed by mutableStateOf(false)
        private set
    private var page by mutableStateOf<RadioPage?>(null)
    val hasNext get() = page?.hasNext == true
    fun load(id: String, onAllLoaded: ((List<MusicTrack>) -> Unit)? = null, onFailure: (() -> Unit)? = null) {
        if (loading) return
        val addingToQueue = onAllLoaded != null
        loading = true
        failed = false
        viewModelScope.launch {
            try {
                val seenContinuations = mutableSetOf<String>()
                while (page == null || hasNext) {
                    val previous = page
                    previous?.continuation?.let { seenContinuations.add(it) }
                    val next = previous?.let { YouTubeMusic.radioAfter(it) } ?: YouTubeMusic.playlist(id)
                    val merged = (tracks + next.tracks).distinctBy { it.videoId }
                    // Some mixes keep returning pages of songs we've already seen.
                    val stalled = previous != null &&
                        (merged.size == tracks.size || next.continuation in seenContinuations)
                    tracks = merged
                    page = if (stalled) {
                        RadioPage(next.tracks, next.playlistId, continuation = null)
                    } else {
                        next
                    }
                    if (!addingToQueue) break
                }
                onAllLoaded?.invoke(tracks)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(COLLECTION_TAG, "${if (addingToQueue) "Could not queue" else "Could not load"} $id after ${tracks.size} tracks", e)
                failed = true
                onFailure?.invoke()
            } finally {
                loading = false
            }
        }
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun CollectionScreen(
    collection: MusicCollection,
    bottomPadding: Dp,
    currentVideoId: String?,
    onBack: () -> Unit,
    onPlay: (List<MusicTrack>, Int) -> Unit,
    onAddToQueue: (List<MusicTrack>) -> Boolean,
    isOnTop: Boolean = true,
) {
    val context = LocalContext.current
    val model: CollectionViewModel = viewModel(key = collection.playlistId)
    LaunchedEffect(collection.playlistId) {
        if (model.tracks.isEmpty()) model.load(collection.playlistId)
    }
    BackHandler(enabled = isOnTop, onBack = onBack)
    var menuTrack by remember { mutableStateOf<MusicTrack?>(null) }
    val tracks = model.tracks
    Surface(Modifier.fillMaxSize(), color = androidx.compose.ui.graphics.Color.Transparent, contentColor = MaterialTheme.colorScheme.onBackground) {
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
                        AsyncImage(
                            model = collection.thumbnailUrl, contentDescription = null,
                            contentScale = ContentScale.Crop,
                            modifier = Modifier.size(CoverSize).clip(RoundedCornerShape(CoverCorner))
                                .background(MaterialTheme.colorScheme.surfaceContainerHigh),
                        )
                        Text(
                            collection.title,
                            style = MaterialTheme.typography.headlineLargeEmphasized,
                            textAlign = TextAlign.Center,
                            modifier = Modifier.fillMaxWidth().padding(top = GroupGap),
                        )
                        collection.subtitle?.let {
                            // Tapping the line opens the artists it names.
                            ArtistLinks(collection.artistLinks, Modifier.padding(top = ItemGap)) { linkModifier ->
                                Text(
                                    it, style = MaterialTheme.typography.bodyLarge,
                                    textAlign = TextAlign.Center,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    modifier = linkModifier,
                                )
                            }
                        }
                        Row(
                            Modifier.fillMaxWidth().padding(top = GroupGap),
                            horizontalArrangement = Arrangement.spacedBy(ItemGap),
                        ) {
                            Button(
                                onClick = { onPlay(tracks, 0) },
                                enabled = tracks.isNotEmpty(),
                                shapes = ButtonDefaults.shapes(),
                                modifier = Modifier.weight(1f).height(ActionHeight),
                            ) {
                                Icon(Icons.Filled.PlayArrow, null)
                                Spacer(Modifier.width(ItemGap))
                                Text(stringResource(R.string.home_music_play_all), style = MaterialTheme.typography.titleMedium)
                            }
                            FilledTonalIconButton(
                                onClick = { onPlay(tracks.shuffled(), 0) },
                                enabled = tracks.isNotEmpty(),
                                shapes = IconButtonDefaults.shapes(),
                                modifier = Modifier.size(ActionHeight),
                            ) {
                                Icon(Icons.Filled.Shuffle, stringResource(R.string.music_shuffle))
                            }
                            SaveButton(savedMusic(collection), Modifier.size(ActionHeight), enabled = tracks.isNotEmpty())
                        }
                    }
                }
                if (tracks.isNotEmpty()) {
                    item {
                        Row(Modifier.widthIn(max = ListMaxWidth).fillMaxWidth().height(HeaderHeight), verticalAlignment = Alignment.CenterVertically) {
                            Text(stringResource(R.string.collection_tracks), style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
                            Text(
                                if (model.hasNext) stringResource(R.string.collection_count_more, tracks.size)
                                else pluralStringResource(R.plurals.collection_count, tracks.size, tracks.size),
                                style = MaterialTheme.typography.labelLarge,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }
                itemsIndexed(tracks, key = { _, track -> track.videoId }) { index, track ->
                    TrackRow(
                        track = track,
                        shape = segmentedShape(index, tracks.size),
                        onClick = { onPlay(tracks, index) },
                        onLongClick = { menuTrack = track },
                        modifier = Modifier.widthIn(max = ListMaxWidth),
                        isCurrent = track.videoId == currentVideoId,
                    )
                }
                if (model.hasNext && !model.loading && !model.failed) {
                    item { LaunchedEffect(tracks.size) { model.load(collection.playlistId) } }
                }
                if (model.loading || model.failed || tracks.isEmpty()) {
                item {
                    Column(
                        Modifier.fillMaxWidth().padding(top = GroupGap),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(ItemGap),
                    ) {
                        when {
                            model.loading -> LoadingIndicator()
                            model.failed -> {
                                Text(stringResource(R.string.home_music_error_title), style = MaterialTheme.typography.titleMedium)
                                Text(stringResource(R.string.load_error_message), color = MaterialTheme.colorScheme.onSurfaceVariant)
                                Button(onClick = { model.load(collection.playlistId) }) { Text(stringResource(R.string.retry)) }
                            }
                            tracks.isEmpty() -> Text(stringResource(R.string.collection_empty))
                        }
                    }
                }
            }
            }
            CollectionToolbar(onBack) {
            FilledTonalIconButton(
                onClick = {
                    fun showResult(added: Boolean) {
                        val message = if (added) R.string.collection_queued else R.string.collection_queue_failed
                        Toast.makeText(context, message, Toast.LENGTH_SHORT).show()
                    }
                    model.load(
                        id = collection.playlistId,
                        onAllLoaded = { showResult(onAddToQueue(it)) },
                        onFailure = { showResult(false) },
                    )
                },
                enabled = tracks.isNotEmpty() && !model.loading,
                shapes = IconButtonDefaults.shapes(),
            ) {
                Icon(Icons.AutoMirrored.Outlined.QueueMusic, stringResource(R.string.track_add_to_queue))
            }
            }
            menuTrack?.let { TrackMenu(it, onDismiss = { menuTrack = null }) }
        }
    }
}
