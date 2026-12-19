package dev.odest.some.ui.home

import android.util.Log
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Radio
import androidx.compose.material.icons.filled.Shuffle
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.GroupGap
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.PrimaryActionHeight
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.components.TrackRow
import dev.odest.some.ui.components.avatarShape
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.ui.music.TrackMenu
import dev.odest.some.youtube.ArtistSection
import dev.odest.some.youtube.MusicArtist
import dev.odest.some.youtube.MusicArtistLink
import dev.odest.some.youtube.MusicCollection
import dev.odest.some.youtube.MusicTrack
import dev.odest.some.youtube.MusicWatch
import dev.odest.some.youtube.YouTubeMusic
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

private val PictureSize = 200.dp
/** Inside the About card, as far as the content is from the screen's sides. */
private val AboutPadding = EdgePadding
private val AboutLineGap = 4.dp
private val ButtonIndicatorSize = 24.dp

/** Opens an artist's page over the tabs, from anywhere a song or an album names the artist. */
val LocalOpenArtist = staticCompositionLocalOf<(MusicArtistLink) -> Unit> { {} }

/** How many lines of the artist's description show until it is tapped. */
private const val ABOUT_LINES = 4
private const val ARTIST_TAG = "MusicArtist"

internal class ArtistViewModel : ViewModel() {
    var artist by mutableStateOf<MusicArtist?>(null)
        private set
    var loading by mutableStateOf(false)
        private set
    var failed by mutableStateOf(false)
        private set

    /** The shuffle or the mix loading to play, if one is. */
    var starting by mutableStateOf<MusicWatch?>(null)
        private set

    fun load(browseId: String) {
        if (loading) return
        loading = true
        failed = false
        viewModelScope.launch {
            try {
                artist = YouTubeMusic.artist(browseId)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(ARTIST_TAG, "Could not load $browseId", e)
                failed = true
            } finally {
                loading = false
            }
        }
    }

    /** Loads the first page of what [watch] plays, then hands it to [onReady], or calls [onFailure]. */
    fun start(watch: MusicWatch, onReady: (List<MusicTrack>) -> Unit, onFailure: () -> Unit) {
        if (starting != null) return
        starting = watch
        viewModelScope.launch {
            try {
                val tracks = YouTubeMusic.watch(watch).tracks
                if (tracks.isEmpty()) onFailure() else onReady(tracks)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(ARTIST_TAG, "Could not start ${watch.playlistId}", e)
                onFailure()
            } finally {
                starting = null
            }
        }
    }
}

/**
 * A YouTube Music artist's page, laid out as the album and playlist pages are: the picture, cut
 * to the artist's own shape, over a blurred copy of it, the name and the monthly audience, Shuffle
 * and Mix, then YouTube Music's sections in its order. Songs and videos play as a tap in the
 * lists does; albums, playlists, and other artists open their own pages.
 *
 * @param artistLink The artist, named so the page has a title before it loads.
 * @param isOnTop Whether this page is the one showing, which takes the back gesture.
 * @param onPlay Plays the songs from the one at the index, as an album page does.
 * @param onPlayTrack Plays a song followed by its radio, as on Home.
 * @param onArtwork Gets the picture to blur behind the page, once it is known.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun ArtistScreen(
    artistLink: MusicArtistLink,
    bottomPadding: Dp,
    currentVideoId: String?,
    isOnTop: Boolean,
    onBack: () -> Unit,
    onPlay: (List<MusicTrack>, Int) -> Unit,
    onPlayTrack: (MusicTrack) -> Unit,
    onOpenCollection: (MusicCollection) -> Unit,
    onOpenArtist: (MusicArtistLink) -> Unit,
    onArtwork: (String?) -> Unit,
) {
    val context = LocalContext.current
    val model: ArtistViewModel = viewModel(key = "artist-${artistLink.browseId}")
    LaunchedEffect(artistLink.browseId) {
        if (model.artist == null) model.load(artistLink.browseId)
    }
    val artist = model.artist
    LaunchedEffect(artist?.pictureUrl, isOnTop) {
        if (isOnTop) onArtwork(artist?.pictureUrl)
    }
    BackHandler(enabled = isOnTop, onBack = onBack)
    var menuTrack by remember { mutableStateOf<MusicTrack?>(null) }
    val start: (MusicWatch) -> Unit = { watch ->
        model.start(
            watch,
            onReady = { onPlay(it, 0) },
            onFailure = { Toast.makeText(context, R.string.home_music_playlist_failed, Toast.LENGTH_SHORT).show() },
        )
    }
    val name = artist?.name ?: artistLink.name

    Surface(Modifier.fillMaxSize(), color = Color.Transparent, contentColor = MaterialTheme.colorScheme.onSurface) {
        Box(Modifier.fillMaxSize()) {
            LazyColumn(
                contentPadding = PaddingValues(top = CollectionContentTop, bottom = EdgePadding + bottomPadding),
                // The whole width scrolls, even beside the column the page keeps to.
                horizontalAlignment = Alignment.CenterHorizontally,
                modifier = Modifier.fillMaxSize(),
            ) {
                item(key = "header") {
                    Header(
                        name = name,
                        browseId = artistLink.browseId,
                        artist = artist,
                        starting = model.starting,
                        onStart = start,
                    )
                }
                when {
                    artist != null -> itemsIndexed(
                        artist.sections,
                        key = { index, section -> "$index:${section.title}" },
                    ) { _, section ->
                        // Shelves that scroll sideways reach the screen's edges on a phone and keep
                        // their 16 dp inside; on a wide window they keep to the page's column.
                        Box(
                            Modifier
                                .padding(top = GroupGap)
                                .widthIn(max = ListMaxWidth + EdgePadding * 2)
                                .fillMaxWidth(),
                        ) {
                            Section(
                                section = section,
                                artist = artist,
                                currentVideoId = currentVideoId,
                                onPlay = onPlay,
                                onPlayTrack = onPlayTrack,
                                onLongClick = { menuTrack = it },
                                onOpenCollection = onOpenCollection,
                                onOpenArtist = onOpenArtist,
                            )
                        }
                    }
                    else -> item(key = "status") {
                        Column(
                            Modifier.fillMaxWidth().padding(top = GroupGap),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(ItemGap),
                        ) {
                            if (model.failed) {
                                Text(stringResource(R.string.home_music_error_title), style = MaterialTheme.typography.titleMedium)
                                Text(stringResource(R.string.load_error_message), style = MaterialTheme.typography.bodyMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant)
                                Button(onClick = { model.load(artistLink.browseId) }) { Text(stringResource(R.string.retry)) }
                            } else {
                                LoadingIndicator()
                            }
                        }
                    }
                }
            }
            CollectionToolbar(onBack)
            menuTrack?.let { TrackMenu(it, onDismiss = { menuTrack = null }) }
        }
    }
}

/** The picture, the name, the monthly audience, and Shuffle and Mix. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Header(
    name: String,
    browseId: String,
    artist: MusicArtist?,
    starting: MusicWatch?,
    onStart: (MusicWatch) -> Unit,
) {
    Column(
        Modifier.padding(horizontal = EdgePadding).widthIn(max = ListMaxWidth).fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        AsyncImage(
            model = artist?.pictureUrl,
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = Modifier
                .size(PictureSize)
                .clip(avatarShape(name, browseId))
                .background(MaterialTheme.colorScheme.surfaceContainerHighest),
        )
        Text(
            name,
            style = MaterialTheme.typography.headlineLargeEmphasized,
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth().padding(top = GroupGap),
        )
        artist?.audience?.let {
            Text(
                it,
                style = MaterialTheme.typography.bodyLarge,
                textAlign = TextAlign.Center,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.fillMaxWidth().padding(top = ItemGap),
            )
        }
        val shuffle = artist?.shuffle
        val mix = artist?.mix
        Row(
            Modifier.fillMaxWidth().padding(top = GroupGap),
            horizontalArrangement = Arrangement.spacedBy(ItemGap),
        ) {
            Button(
                onClick = { shuffle?.let(onStart) },
                enabled = shuffle != null && starting == null,
                shapes = ButtonDefaults.shapes(),
                modifier = Modifier.weight(1f).height(PrimaryActionHeight),
            ) {
                if (starting != null && starting == shuffle) {
                    LoadingIndicator(Modifier.size(ButtonIndicatorSize))
                } else {
                    Icon(Icons.Filled.Shuffle, null)
                }
                Spacer(Modifier.width(ItemGap))
                Text(stringResource(R.string.music_shuffle), style = MaterialTheme.typography.titleMedium)
            }
            if (mix != null) {
                FilledTonalIconButton(
                    onClick = { onStart(mix) },
                    enabled = starting == null,
                    shapes = IconButtonDefaults.shapes(),
                    modifier = Modifier.size(PrimaryActionHeight),
                ) {
                    if (starting == mix) {
                        LoadingIndicator(Modifier.size(ButtonIndicatorSize))
                    } else {
                        Icon(Icons.Filled.Radio, stringResource(R.string.artist_mix))
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Section(
    section: ArtistSection,
    artist: MusicArtist,
    currentVideoId: String?,
    onPlay: (List<MusicTrack>, Int) -> Unit,
    onPlayTrack: (MusicTrack) -> Unit,
    onLongClick: (MusicTrack) -> Unit,
    onOpenCollection: (MusicCollection) -> Unit,
    onOpenArtist: (MusicArtistLink) -> Unit,
) {
    when (section) {
        is ArtistSection.TopSongs -> Column {
            val allSongs = section.playlistId?.let { playlistId ->
                MusicCollection(
                    playlistId = playlistId,
                    title = section.title,
                    subtitle = artist.name,
                    thumbnailUrl = artist.pictureUrl,
                    artistLinks = listOf(MusicArtistLink(artist.browseId, artist.name)),
                )
            }
            ShelfHeader(section.title, action = allSongs?.let { collection ->
                { ShowAllButton { onOpenCollection(collection) } }
            })
            Column(
                Modifier.padding(horizontal = EdgePadding),
                verticalArrangement = Arrangement.spacedBy(SegmentGap),
            ) {
                section.tracks.forEachIndexed { index, track ->
                    TrackRow(
                        track = track,
                        shape = segmentedShape(index, section.tracks.size),
                        onClick = { onPlay(section.tracks, index) },
                        onLongClick = { onLongClick(track) },
                        isCurrent = track.videoId == currentVideoId,
                    )
                }
            }
        }
        is ArtistSection.Collections -> CollectionShelf(section.title, section.collections, opening = null) { collection ->
            // Its own albums don't name the artist; the album page links back to them.
            onOpenCollection(
                if (collection.artistLinks.isEmpty()) {
                    collection.copy(artistLinks = listOf(MusicArtistLink(artist.browseId, artist.name)))
                } else {
                    collection
                },
            )
        }
        is ArtistSection.Videos -> VideoShelf(section.title, section.videos, onPlay = onPlayTrack, onLongClick = onLongClick)
        is ArtistSection.Artists -> ArtistShelf(section.title, section.artists) {
            onOpenArtist(MusicArtistLink(it.browseId, it.name))
        }
        is ArtistSection.About -> Column {
            ShelfHeader(section.title)
            var expanded by rememberSaveable { mutableStateOf(false) }
            Surface(
                shape = segmentedShape(0, 1),
                color = MaterialTheme.colorScheme.surfaceContainer,
                modifier = Modifier.padding(horizontal = EdgePadding).fillMaxWidth(),
            ) {
                Column(
                    Modifier
                        .clickable(role = Role.Button) { expanded = !expanded }
                        .animateContentSize(MaterialTheme.motionScheme.defaultSpatialSpec())
                        .padding(AboutPadding),
                    verticalArrangement = Arrangement.spacedBy(AboutLineGap),
                ) {
                    section.subtitle?.let {
                        Text(it, style = MaterialTheme.typography.titleMedium)
                    }
                    Text(
                        section.description,
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = if (expanded) Int.MAX_VALUE else ABOUT_LINES,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}
