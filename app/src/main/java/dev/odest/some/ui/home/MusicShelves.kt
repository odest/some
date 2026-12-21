package dev.odest.some.ui.home

import android.widget.Toast
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.snapping.SnapPosition
import androidx.compose.foundation.gestures.snapping.rememberSnapFlingBehavior
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyHorizontalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.ui.semantics.Role
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material3.Button
import androidx.compose.material3.ContainedLoadingIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.IconButton
import androidx.compose.material3.FilterChip
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.carousel.HorizontalUncontainedCarousel
import androidx.compose.material3.carousel.rememberCarouselState
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.material3.ripple
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coil3.compose.AsyncImage
import dev.odest.some.R
import androidx.compose.material.icons.automirrored.filled.ArrowForward
import dev.odest.some.ui.components.CoverBadges
import dev.odest.some.ui.components.CoverCorner
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.EmptyState
import dev.odest.some.ui.components.GroupGap
import dev.odest.some.ui.components.HeaderHeight
import dev.odest.some.ui.components.ImageScrim
import dev.odest.some.ui.components.SelectionOverlay
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.PlaylistStack
import dev.odest.some.ui.components.addPlaylistStack
import dev.odest.some.ui.components.IconButtonEdgeInset
import dev.odest.some.ui.components.RowCoverSize
import dev.odest.some.ui.components.CoverRowVerticalPadding
import dev.odest.some.ui.components.PlaylistStackHeight
import dev.odest.some.ui.components.PressedCoverCorner
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.ScrollToTopOnReselect
import dev.odest.some.ui.components.SectionSwitcherAreaHeight
import dev.odest.some.ui.components.TrackRow
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.ui.music.TrackMenu
import dev.odest.some.youtube.MusicArtistItem
import dev.odest.some.youtube.MusicCollection
import dev.odest.some.youtube.MusicMood
import dev.odest.some.youtube.MusicVideo
import dev.odest.some.ui.components.avatarShape
import androidx.compose.foundation.combinedClickable
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextAlign
import dev.odest.some.youtube.MusicShelf
import dev.odest.some.youtube.MusicTrack
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.min

/**
 * Below the chips, which filter the shelves and so sit closer to them than shelves to each other.
 * With the space a shelf header keeps above its title, the title shows about 18 dp below them.
 */
private val ChipsGap = ItemGap

/** The room a mood's shelves take while they load. */
private val MoodLoadingHeight = 240.dp

/**
 * The Music page of Home: mood chips, then YouTube Music's shelves. Song shelves are grids of
 * four rows scrolling sideways, where a tap plays the song and its radio; album and playlist
 * shelves are carousels of cards, where a tap plays the whole album or playlist. Pulling down
 * fetches the page again.
 *
 * @param fill Fills the page below the section switcher, for the loading and error states.
 * @param onPlayAll Plays a song shelf from its first song.
 * @param onPlayCollection Plays an album or playlist; its card shows a loading indicator until
 *   this returns.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun MusicPage(
    viewModel: MusicPageViewModel,
    fill: Modifier,
    bottomPadding: Dp,
    onPlayTrack: (MusicTrack) -> Unit,
    onPlayAll: (List<MusicTrack>) -> Unit,
    onPlayCollection: suspend (MusicCollection) -> Unit,
) {
    val state by viewModel.uiState.collectAsStateWithLifecycle()

    val context = LocalContext.current
    LaunchedEffect(viewModel) {
        viewModel.failures.collect {
            Toast.makeText(context, R.string.home_music_load_failed, Toast.LENGTH_SHORT).show()
        }
    }

    // As on the videos, a pull spins the indicator for a moment even when the page is fresh.
    var pulled by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val isRefreshing = pulled || (state as? MusicPageUiState.Loaded)?.isRefreshing == true
    val pullState = rememberPullToRefreshState()
    PullToRefreshBox(
        isRefreshing = isRefreshing,
        onRefresh = {
            pulled = true
            viewModel.refresh()
            scope.launch {
                delay(MinRefreshDuration)
                pulled = false
            }
        },
        state = pullState,
        modifier = Modifier.fillMaxSize(),
        indicator = {
            PullToRefreshDefaults.LoadingIndicator(
                state = pullState,
                isRefreshing = isRefreshing,
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .padding(top = SectionSwitcherAreaHeight),
            )
        },
    ) {
        when (val current = state) {
            MusicPageUiState.Loading -> Box(fill, contentAlignment = Alignment.Center) {
                LoadingIndicator()
            }
            MusicPageUiState.Error -> EmptyState(
                icon = Icons.Outlined.MusicNote,
                shape = MaterialShapes.Cookie9Sided,
                title = stringResource(R.string.home_music_error_title),
                message = stringResource(R.string.load_error_message),
                modifier = fill,
                action = {
                    Button(onClick = viewModel::retry) {
                        Text(stringResource(R.string.retry))
                    }
                },
            )
            is MusicPageUiState.Loaded -> Shelves(
                state = current,
                bottomPadding = bottomPadding,
                onSelectMood = viewModel::select,
                onPlayTrack = onPlayTrack,
                onPlayAll = onPlayAll,
                onPlayCollection = onPlayCollection,
            )
        }
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Shelves(
    state: MusicPageUiState.Loaded,
    bottomPadding: Dp,
    onSelectMood: (MusicMood?) -> Unit,
    onPlayTrack: (MusicTrack) -> Unit,
    onPlayAll: (List<MusicTrack>) -> Unit,
    onPlayCollection: suspend (MusicCollection) -> Unit,
) {
    var menuTrack by remember { mutableStateOf<MusicTrack?>(null) }

    // One album or playlist loads at a time; its card shows it.
    var opening by remember { mutableStateOf<MusicCollection?>(null) }
    val scope = rememberCoroutineScope()
    val playCollection: (MusicCollection) -> Unit = { collection ->
        if (opening == null) {
            opening = collection
            scope.launch {
                try {
                    onPlayCollection(collection)
                } finally {
                    opening = null
                }
            }
        }
    }

    val listState = rememberLazyListState()
    ScrollToTopOnReselect(listState)
    LazyColumn(
        state = listState,
        // The switcher area already ends 16 dp above the first item, as on the videos.
        contentPadding = PaddingValues(top = SectionSwitcherAreaHeight, bottom = EdgePadding + bottomPadding),
        modifier = Modifier.fillMaxSize(),
    ) {
        val hasMoods = state.moods.isNotEmpty()
        if (hasMoods) {
            item(key = KEY_MOODS, contentType = KEY_MOODS) {
                MoodChips(state.moods, state.mood, onSelectMood)
            }
        }
        // The space above each item: less below the chips than between shelves.
        fun gapAbove(index: Int) = when {
            index > 0 -> GroupGap
            hasMoods -> ChipsGap
            else -> 0.dp
        }
        if (state.isLoadingMood) {
            item(key = KEY_MOOD_LOADING, contentType = KEY_MOOD_LOADING) {
                Box(
                    Modifier
                        .padding(top = gapAbove(0))
                        .fillMaxWidth()
                        .height(MoodLoadingHeight),
                    contentAlignment = Alignment.Center,
                ) {
                    LoadingIndicator()
                }
            }
        } else {
            // Titles can repeat across the home and explore pages, so the index is part of the key.
            itemsIndexed(
                state.shelves,
                key = { index, shelf -> "$index:${shelf.title}" },
                contentType = { _, shelf -> if (shelf is MusicShelf.Songs) CONTENT_TYPE_SONGS else CONTENT_TYPE_COLLECTIONS },
            ) { index, shelf ->
                Box(Modifier.padding(top = gapAbove(index))) {
                    when (shelf) {
                        is MusicShelf.Songs -> SongShelf(
                            shelf = shelf,
                            onPlayTrack = onPlayTrack,
                            onPlayAll = { onPlayAll(shelf.tracks) },
                            onLongClick = { menuTrack = it },
                        )
                        is MusicShelf.Collections -> CollectionShelf(shelf, opening, playCollection)
                    }
                }
            }
        }
    }
    menuTrack?.let { TrackMenu(it, onDismiss = { menuTrack = null }) }
}

/**
 * YouTube Music's moods as filter chips. Tapping one narrows the page to it, tapping it again
 * shows the whole page. A picked chip rounds its corners and shows a check.
 */
@Composable
private fun MoodChips(moods: List<MusicMood>, selected: MusicMood?, onSelect: (MusicMood?) -> Unit) {
    FilterChipRow(
        items = moods,
        selected = selected,
        key = { it.params },
        label = { it.title },
        onSelect = { mood -> onSelect(if (mood == selected) null else mood) },
    )
}

/**
 * Filter chips in a row scrolling sideways, 16 dp in from the edges. A picked chip rounds its
 * corners and shows a check.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun <T> FilterChipRow(
    items: List<T>,
    selected: T?,
    key: (T) -> Any,
    label: @Composable (T) -> String,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
) {
    val cornerSpec = MaterialTheme.motionScheme.fastSpatialSpec<Dp>()
    LazyRow(
        contentPadding = PaddingValues(horizontal = EdgePadding),
        horizontalArrangement = Arrangement.spacedBy(ItemGap),
        modifier = modifier,
    ) {
        items(items, key = key) { item ->
            val isSelected = item == selected
            val corner by animateDpAsState(if (isSelected) ChipSelectedCorner else ChipCorner, cornerSpec, label = "corner")
            FilterChip(
                selected = isSelected,
                onClick = { onSelect(item) },
                label = { Text(label(item)) },
                leadingIcon = if (isSelected) {
                    { Icon(Icons.Filled.Check, contentDescription = null, modifier = Modifier.size(FilterChipDefaults.IconSize)) }
                } else {
                    null
                },
                shape = RoundedCornerShape(corner),
            )
        }
    }
}

/**
 * A shelf's title, with an optional action at its end. Every header is as tall as the action's
 * touch target, so shelves with and without one sit the same distance apart.
 */
@Composable
internal fun ShelfHeader(title: String, action: (@Composable () -> Unit)? = null) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(HeaderHeight)
            // The action's container 16 dp from the edge, in line with the content below.
            .padding(start = EdgePadding, end = IconButtonEdgeInset),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleLarge,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        action?.invoke()
    }
}

/** A shelf's or a group's action that opens everything in it, at the end of its [ShelfHeader]. */
@Composable
internal fun ShowAllButton(onClick: () -> Unit) {
    IconButton(onClick = onClick, shapes = IconButtonDefaults.shapes()) {
        Icon(Icons.AutoMirrored.Filled.ArrowForward, contentDescription = stringResource(R.string.show_all))
    }
}

/** How many songs a song shelf stacks in each column. */
private const val SONG_ROWS = 4

/** A song row's height: its 52 dp cover and 10 dp of padding above and below. */
private val SongRowHeight = RowCoverSize + CoverRowVerticalPadding * 2

/** A chip's corners, Material's, rounding further while it is selected. */
private val ChipCorner = 8.dp
private val ChipSelectedCorner = 16.dp

/** How much of the next column of songs shows at the end of the screen. */
private val ColumnPeek = 24.dp

/**
 * The songs as a grid of four rows scrolling sideways, a column at a time. Each column is a
 * segmented group, a little narrower than the screen so the next one peeks in.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun SongShelf(
    shelf: MusicShelf.Songs,
    onPlayTrack: (MusicTrack) -> Unit,
    onPlayAll: () -> Unit,
    onLongClick: (MusicTrack) -> Unit,
) {
    val tracks = shelf.tracks
    val rows = min(SONG_ROWS, tracks.size)
    Column {
        ShelfHeader(shelf.title) {
            IconButton(onClick = onPlayAll, shapes = IconButtonDefaults.shapes()) {
                Icon(Icons.Filled.PlayArrow, contentDescription = stringResource(R.string.home_music_play_all))
            }
        }
        val gridState = rememberLazyGridState()
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            // No wider than a page of rows, so on a wide window more columns show side by side.
            val columnWidth = minOf(maxWidth - EdgePadding - ItemGap - ColumnPeek, ListMaxWidth)
            LazyHorizontalGrid(
                rows = GridCells.Fixed(rows),
                state = gridState,
                flingBehavior = rememberSnapFlingBehavior(gridState, SnapPosition.Start),
                contentPadding = PaddingValues(horizontal = EdgePadding),
                horizontalArrangement = Arrangement.spacedBy(ItemGap),
                verticalArrangement = Arrangement.spacedBy(SegmentGap),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(SongRowHeight * rows + SegmentGap * (rows - 1)),
            ) {
                itemsIndexed(tracks, key = { _, track -> track.videoId }, contentType = { _, _ -> CONTENT_TYPE_SONG }) { index, track ->
                    val inColumn = min(rows, tracks.size - index / rows * rows)
                    TrackRow(
                        track = track,
                        shape = segmentedShape(index % rows, inColumn),
                        onClick = { onPlayTrack(track) },
                        onLongClick = { onLongClick(track) },
                        modifier = Modifier.width(columnWidth),
                    )
                }
            }
        }
    }
}

private val CollectionWidth = 152.dp

/** Between a cover and the title below it. */
private val CollectionTextGap = ItemGap

/** The text under a cover, a little in from the cover's rounded edges. */
private val ItemTextInset = 4.dp

/**
 * The albums or playlists in a Material 3 carousel, which composes only the items on screen. Each
 * item is a cover with its title and subtitle below, without a card around them.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun CollectionShelf(shelf: MusicShelf.Collections, opening: MusicCollection?, onPlay: (MusicCollection) -> Unit) {
    CollectionShelf(shelf.title, shelf.collections, opening, onPlay = onPlay)
}

/**
 * A card at the start of a shelf that makes something new instead of opening it, such as a
 * playlist: a dashed cover with a plus, and [label] below it.
 */
internal class NewShelfItem(val label: String, val onClick: () -> Unit)

/**
 * Albums or playlists under [title], as on Home, with [action] at the end of the title. A long
 * press opens the collection's menu; [menuFor] says what it is, as a podcast is a YouTube playlist.
 * A collection [coverIcon] gives an icon for, such as the liked songs, shows it as its cover;
 * the others show what [cover] gives, a picture or a [CoverMosaic]. [newItem], when given, leads
 * the shelf.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun CollectionShelf(
    title: String,
    collections: List<MusicCollection>,
    opening: MusicCollection?,
    action: (@Composable () -> Unit)? = null,
    menuFor: (MusicCollection) -> MenuCollection? = { MenuCollection.Music(it) },
    coverIcon: (MusicCollection) -> ImageVector? = { null },
    cover: (MusicCollection) -> Any? = { it.thumbnailUrl },
    newItem: NewShelfItem? = null,
    onPlay: (MusicCollection) -> Unit,
) {
    var menu by remember { mutableStateOf<MenuCollection?>(null) }
    menu?.let { CollectionMenu(it, onDismiss = { menu = null }) }
    // A title line and a subtitle line at the user's font size, below the cover. Nothing is drawn
    // behind the text, so any rounding up shows as no more than spacing.
    val typography = MaterialTheme.typography
    val textHeight = with(LocalDensity.current) {
        typography.titleSmall.lineHeight.toDp() + typography.bodySmall.lineHeight.toDp()
    }
    val cornerSpec = MaterialTheme.motionScheme.fastSpatialSpec<Dp>()
    Column {
        ShelfHeader(title, action)
        val leading = if (newItem != null) 1 else 0
        ShelfRow(collections.size + leading, CollectionWidth, CollectionWidth + CollectionTextGap + textHeight) { index, mask, maskBounds ->
            val interactions = remember { MutableInteractionSource() }
            val pressed by interactions.collectIsPressedAsState()
            val corner by animateDpAsState(if (pressed) PressedCoverCorner else CoverCorner, cornerSpec, label = "corner")
            if (newItem != null && index == 0) {
                NewItemCard(newItem, CollectionWidth, corner, interactions, maskBounds, mask(CoverMaskShape(CollectionWidth, corner)))
                return@ShelfRow
            }
            val collection = collections[index - leading]
            CollectionItem(
                collection = collection,
                icon = coverIcon(collection),
                cover = cover(collection),
                isOpening = collection == opening,
                interactions = interactions,
                onClick = { onPlay(collection) },
                onLongClick = { menu = menuFor(collection) },
                // The carousel narrows items at its edges with a mask. Shaped like the cover, the
                // mask keeps its corners round as it narrows, and rounds them further while pressed.
                modifier = mask(CoverMaskShape(CollectionWidth, corner)),
            )
        }
    }
}

/**
 * [count] items [itemWidth] wide in a carousel, or in a plain row when they all fit. The
 * uncontained carousel always cuts its last item short, even with room to spare, so a shelf of one
 * or two would show them cut. Each item gets the modifier that cuts it to a shape: the carousel's
 * mask, or a plain clip in the row. It also gets where the mask shows it, in its own bounds, for
 * an edge drawn to line up with the mask; null in the row, where all of it shows.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun ShelfRow(
    count: Int,
    itemWidth: Dp,
    height: Dp,
    item: @Composable (index: Int, mask: @Composable (Shape) -> Modifier, maskBounds: () -> Rect?) -> Unit,
) {
    BoxWithConstraints {
        val fits = itemWidth * count + ItemGap * (count - 1) + EdgePadding * 2 <= maxWidth
        if (fits) {
            Row(
                Modifier.padding(horizontal = EdgePadding).height(height),
                horizontalArrangement = Arrangement.spacedBy(ItemGap),
            ) {
                repeat(count) { index ->
                    Box(Modifier.width(itemWidth).fillMaxHeight()) { item(index, { Modifier.clip(it) }, { null }) }
                }
            }
        } else {
            HorizontalUncontainedCarousel(
                state = rememberCarouselState { count },
                itemWidth = itemWidth,
                itemSpacing = ItemGap,
                contentPadding = PaddingValues(horizontal = EdgePadding),
                modifier = Modifier.height(height),
            ) { index ->
                // The carousel lays items out wider than its mask shows them.
                item(index, { Modifier.maskClip(it) }, { carouselItemDrawInfo.maskRect })
            }
        }
    }
}

/**
 * A carousel item's mask: the cover, [coverTop] down and [coverHeight] tall, with rounded corners,
 * and the text below it cut straight, so text narrows with the cover at the carousel's edges. With
 * a [coverTop], the room above holds a playlist's stack, which the mask draws narrower than the
 * cover however narrow the item gets.
 */
private class CoverMaskShape(
    private val coverHeight: Dp,
    private val corner: Dp,
    private val coverTop: Dp = 0.dp,
) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline {
        // Rounded to whole pixels as the cover's height is, so on a density where the cover isn't
        // a whole number of pixels tall, no sliver of it falls below the rounded corners.
        val top = with(density) { coverTop.roundToPx() }.toFloat().coerceAtMost(size.height)
        val bottom = (top + with(density) { coverHeight.roundToPx() }).coerceAtMost(size.height)
        val radius = with(density) { corner.toPx() }
        val path = Path().apply {
            if (top > 0f) addPlaylistStack(this, size.width, top, bottom - top, radius, density)
            addRoundRect(RoundRect(0f, top, size.width, bottom, CornerRadius(radius)))
            addRect(Rect(0f, bottom, size.width, size.height))
        }
        return Outline.Generic(path)
    }
}

/**
 * A cover with the title and subtitle below it. While it loads to play, a loading indicator
 * covers the cover.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun CollectionItem(
    collection: MusicCollection,
    icon: ImageVector?,
    cover: Any?,
    isOpening: Boolean,
    interactions: MutableInteractionSource,
    onClick: () -> Unit,
    onLongClick: () -> Unit,
    modifier: Modifier,
) {
    Column(
        modifier
            .fillMaxSize()
            .combinedClickable(interactionSource = interactions, indication = ripple(), onClick = onClick, onLongClick = onLongClick),
    ) {
        // As tall as the mask's rounded part, even when the carousel makes items a little wider.
        Box(
            Modifier
                .fillMaxWidth()
                .height(CollectionWidth)
                .background(MaterialTheme.colorScheme.surfaceContainerHighest),
            contentAlignment = Alignment.Center,
        ) {
            if (icon != null) {
                IconCover(icon, Modifier.fillMaxSize())
            } else {
                CoverImage(cover, Modifier.fillMaxSize())
            }
            if (isOpening) {
                Box(
                    Modifier
                        .fillMaxSize()
                        .background(ImageScrim),
                )
                ContainedLoadingIndicator()
            }
        }
        Column(Modifier.padding(start = ItemTextInset, end = ItemTextInset, top = CollectionTextGap)) {
            Text(
                text = collection.title,
                style = MaterialTheme.typography.titleSmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            collection.subtitle?.let {
                Text(
                    text = it,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

/**
 * The card a [NewShelfItem] shows: a cover [coverHeight] tall with a dashed edge and a plus, as an
 * empty shelf's cover, and the label below it. It acts as a button. [coverTop] lowers it in line
 * with covers that have a playlist's stack above them.
 */
@Composable
private fun NewItemCard(
    item: NewShelfItem,
    coverHeight: Dp,
    corner: Dp,
    interactions: MutableInteractionSource,
    maskBounds: () -> Rect?,
    modifier: Modifier,
    coverTop: Dp = 0.dp,
) {
    Column(
        modifier
            .fillMaxSize()
            .clickable(interactionSource = interactions, indication = ripple(), role = Role.Button, onClick = item.onClick),
    ) {
        Box(
            Modifier
                .padding(top = coverTop)
                .fillMaxWidth()
                .height(coverHeight)
                .dashedCoverEdge(MaterialTheme.colorScheme.outlineVariant, corner, maskBounds),
            contentAlignment = Alignment.Center,
        ) {
            Icon(Icons.Filled.Add, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        ItemText(item.label, null)
    }
}

/**
 * A dashed edge inside the bounds, so it lines up with a cover's, with [corner] rounding. Across,
 * it follows [maskBounds] when a carousel's mask shows less than the whole width.
 */
private fun Modifier.dashedCoverEdge(color: Color, corner: Dp, maskBounds: () -> Rect? = { null }): Modifier = drawBehind {
    val stroke = EmptyCoverStroke.toPx()
    val dash = EmptyCoverDash.toPx()
    val bounds = maskBounds()
    val left = bounds?.left ?: 0f
    val right = bounds?.right ?: size.width
    drawRoundRect(
        color = color,
        topLeft = Offset(left + stroke / 2, stroke / 2),
        size = Size(right - left - stroke, size.height - stroke),
        cornerRadius = CornerRadius(corner.toPx() - stroke / 2),
        style = Stroke(stroke, pathEffect = PathEffect.dashPathEffect(floatArrayOf(dash, dash))),
    )
}

private val VideoWidth = 256.dp

/** A video cover's height in its 16:9 frame. */
private val VideoCoverHeight = VideoWidth * 9 / 16

/** The dashed edge of an empty shelf's cover: its width, and each dash and gap. */
private val EmptyCoverStroke = 2.dp
private val EmptyCoverDash = 8.dp

/**
 * A shelf with nothing on it yet: under [title], one empty cover with a dashed edge where the first
 * item will go, as big as an album's or, when [wide], a video's, with [icon] in it and [message]
 * below it saying what will show there.
 */
@Composable
internal fun EmptyShelf(title: String, message: String, icon: ImageVector, wide: Boolean) {
    val width = if (wide) VideoWidth else CollectionWidth
    val coverHeight = if (wide) VideoCoverHeight else CollectionWidth
    val outline = MaterialTheme.colorScheme.outlineVariant
    Column {
        ShelfHeader(title)
        Column(Modifier.padding(horizontal = EdgePadding).width(width)) {
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(coverHeight)
                    .dashedCoverEdge(outline, CoverCorner),
                contentAlignment = Alignment.Center,
            ) {
                Icon(icon, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            Text(
                text = message,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(start = ItemTextInset, end = ItemTextInset, top = CollectionTextGap),
            )
        }
    }
}

/**
 * Music videos in a carousel like the albums', with wide covers. A tap plays the video as a song,
 * as YouTube Music does.
 */
@Composable
internal fun VideoShelf(title: String, videos: List<MusicVideo>, onPlay: (MusicTrack) -> Unit, onLongClick: (MusicTrack) -> Unit) {
    VideoShelf(
        title = title,
        videos = videos,
        thumbnailUrl = { it.track.thumbnailUrl },
        videoTitle = { it.track.title },
        subtitle = { it.subtitle },
        onClick = { onPlay(it.track) },
        onLongClick = { onLongClick(it.track) },
    )
}

/**
 * Videos of any kind under [title], in the carousel music videos have on Home, with [action] at
 * the end of the title. [coverIcon] fills the cover of one that has no picture of its own, such as
 * the liked videos. [newItem], when given, leads the shelf.
 *
 * @param durationSeconds A video's length, shown on its cover where known.
 * @param stacked Whether the shelf holds video playlists, drawn in a [PlaylistStack] with
 *   [videoCount] on the cover; [squareThumbnail] shows a square one, such as a podcast's, whole.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun <T> VideoShelf(
    title: String,
    videos: List<T>,
    thumbnailUrl: (T) -> Any?,
    videoTitle: (T) -> String,
    subtitle: (T) -> String?,
    onClick: (T) -> Unit,
    onLongClick: ((T) -> Unit)? = null,
    action: (@Composable () -> Unit)? = null,
    coverIcon: (T) -> ImageVector? = { null },
    newItem: NewShelfItem? = null,
    durationSeconds: (T) -> Long? = { null },
    stacked: Boolean = false,
    videoCount: (T) -> Long? = { null },
    squareThumbnail: (T) -> Boolean = { false },
) {
    val typography = MaterialTheme.typography
    val textHeight = with(LocalDensity.current) {
        typography.titleSmall.lineHeight.toDp() + typography.bodySmall.lineHeight.toDp()
    }
    // A playlist's stack takes room of its own above its cover, the same for every item.
    val coverTop = if (stacked) PlaylistStackHeight else 0.dp
    val cornerSpec = MaterialTheme.motionScheme.fastSpatialSpec<Dp>()
    Column {
        ShelfHeader(title, action)
        val leading = if (newItem != null) 1 else 0
        ShelfRow(videos.size + leading, VideoWidth, coverTop + VideoCoverHeight + CollectionTextGap + textHeight) { index, mask, maskBounds ->
            val interactions = remember { MutableInteractionSource() }
            val pressed by interactions.collectIsPressedAsState()
            val corner by animateDpAsState(if (pressed) PressedCoverCorner else CoverCorner, cornerSpec, label = "corner")
            val itemMask = mask(CoverMaskShape(VideoCoverHeight, corner, coverTop))
            if (newItem != null && index == 0) {
                NewItemCard(newItem, VideoCoverHeight, corner, interactions, maskBounds, itemMask, coverTop)
                return@ShelfRow
            }
            val video = videos[index - leading]
            Column(
                itemMask
                    .fillMaxSize()
                    .combinedClickable(
                        interactionSource = interactions,
                        indication = ripple(),
                        onClick = { onClick(video) },
                        onLongClick = onLongClick?.let { { it(video) } },
                    ),
            ) {
                val cover: @Composable () -> Unit = {
                    ShelfVideoCover(
                        model = thumbnailUrl(video),
                        icon = coverIcon(video),
                        corner = corner,
                        square = squareThumbnail(video),
                        videoCount = videoCount(video),
                        durationSeconds = durationSeconds(video),
                    )
                }
                if (stacked) PlaylistStack(corner) { cover() } else cover()
                ItemText(videoTitle(video), subtitle(video))
            }
        }
    }
}

/**
 * A video's or a video playlist's cover on a shelf, with its [CoverBadges]: [icon] for a list of
 * the app's own, or the picture, a [square] one whole in the middle of the frame.
 */
@Composable
private fun ShelfVideoCover(model: Any?, icon: ImageVector?, corner: Dp, square: Boolean, videoCount: Long?, durationSeconds: Long?) {
    Box(
        Modifier
            .fillMaxWidth()
            .height(VideoCoverHeight)
            .clip(RoundedCornerShape(corner))
            .background(MaterialTheme.colorScheme.surfaceContainerHighest),
    ) {
        if (icon != null) {
            IconCover(icon, Modifier.fillMaxSize())
        } else {
            AsyncImage(
                model = model,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = if (square) {
                    Modifier.fillMaxHeight().aspectRatio(1f).align(Alignment.Center)
                } else {
                    Modifier.fillMaxSize()
                },
            )
        }
        CoverBadges(videoCount = videoCount, durationSeconds = durationSeconds)
    }
}

private val ArtistWidth = 128.dp

/**
 * Other artists in a row, each picture cut to the artist's own shape, as channels are, with
 * [action] at the end of the title.
 */
@Composable
internal fun ArtistShelf(
    title: String,
    artists: List<MusicArtistItem>,
    action: (@Composable () -> Unit)? = null,
    onOpen: (MusicArtistItem) -> Unit,
) {
    Column {
        ShelfHeader(title, action)
        LazyRow(
            contentPadding = PaddingValues(horizontal = EdgePadding),
            horizontalArrangement = Arrangement.spacedBy(ItemGap),
        ) {
            items(artists, key = { it.browseId }) { artist ->
                Column(
                    Modifier
                        .width(ArtistWidth)
                        .clip(RoundedCornerShape(CoverCorner))
                        .clickable { onOpen(artist) },
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    AsyncImage(
                        model = artist.thumbnailUrl,
                        contentDescription = null,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier
                            .size(ArtistWidth)
                            .clip(avatarShape(artist.name, artist.browseId))
                            .background(MaterialTheme.colorScheme.surfaceContainerHighest),
                    )
                    ItemText(artist.name, artist.subtitle, centered = true)
                }
            }
        }
    }
}

/** The narrowest a cover gets in a grid of albums or playlists, as wide as on a shelf. */
internal val CollectionGridMinWidth = CollectionWidth

/** The narrowest an artist's picture gets in a grid of artists, as wide as on a shelf. */
internal val ArtistGridMinWidth = ArtistWidth

/**
 * An album, playlist, or podcast in a grid: its square cover, filling the cell's width, with the
 * title and subtitle below it, as on a shelf. The cover's corners round further while pressed. A
 * long press opens [menu], the collection's menu.
 *
 * @param checked Whether the collection is selected, which a check over the cover marks.
 * @param onLongClick Takes the long press in the menu's place, such as while selecting.
 * @param onSelect Starts selecting from the menu, or null where the page can't.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun CollectionGridItem(
    thumbnailUrl: Any?,
    title: String,
    subtitle: String?,
    menu: MenuCollection?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    checked: Boolean = false,
    onLongClick: (() -> Unit)? = null,
    onSelect: (() -> Unit)? = null,
) {
    var menuOpen by remember { mutableStateOf(false) }
    if (menuOpen && menu != null) CollectionMenu(menu, onDismiss = { menuOpen = false }, onSelect = onSelect)
    val interactions = remember { MutableInteractionSource() }
    val pressed by interactions.collectIsPressedAsState()
    val cornerSpec = MaterialTheme.motionScheme.fastSpatialSpec<Dp>()
    val corner by animateDpAsState(if (pressed) PressedCoverCorner else CoverCorner, cornerSpec, label = "corner")
    Column(
        modifier
            .clip(RoundedCornerShape(CoverCorner))
            .semantics { if (checked) selected = true }
            .combinedClickable(
                interactionSource = interactions,
                indication = ripple(),
                onClick = onClick,
                onLongClick = onLongClick ?: menu?.let { { menuOpen = true } },
            ),
    ) {
        val shape = RoundedCornerShape(corner)
        val cover = Modifier
            .fillMaxWidth()
            .aspectRatio(1f)
            .clip(shape)
        Box {
            if (icon != null) {
                IconCover(icon, cover)
            } else {
                CoverImage(thumbnailUrl, cover.background(MaterialTheme.colorScheme.surfaceContainerHighest))
            }
            if (checked) SelectionOverlay(Modifier.clip(shape))
        }
        ItemText(title, subtitle)
    }
}

/** Four song covers in two rows, the cover of a playlist made in the app with four songs or more. */
internal data class CoverMosaic(val first: Any?, val second: Any?, val third: Any?, val fourth: Any?)

/** A cover loaded from [model], or the four covers of a [CoverMosaic]. */
@Composable
internal fun CoverImage(model: Any?, modifier: Modifier = Modifier) {
    if (model is CoverMosaic) {
        Column(modifier) {
            Row(Modifier.weight(1f).fillMaxWidth()) {
                MosaicTile(model.first)
                MosaicTile(model.second)
            }
            Row(Modifier.weight(1f).fillMaxWidth()) {
                MosaicTile(model.third)
                MosaicTile(model.fourth)
            }
        }
    } else {
        AsyncImage(model = model, contentDescription = null, contentScale = ContentScale.Crop, modifier = modifier)
    }
}

/** A quarter of a [CoverMosaic], with the plain surface behind a song without a cover. */
@Composable
private fun androidx.compose.foundation.layout.RowScope.MosaicTile(model: Any?) {
    AsyncImage(
        model = model,
        contentDescription = null,
        contentScale = ContentScale.Crop,
        modifier = Modifier
            .weight(1f)
            .fillMaxHeight()
            .background(MaterialTheme.colorScheme.surfaceContainerHighest),
    )
}

/**
 * A cover drawn rather than loaded, for a list of the app's own such as the liked songs: [icon]
 * large on the primary container colour.
 */
@Composable
internal fun IconCover(icon: ImageVector, modifier: Modifier = Modifier) {
    Box(modifier.background(MaterialTheme.colorScheme.primaryContainer), contentAlignment = Alignment.Center) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onPrimaryContainer,
            modifier = Modifier.fillMaxSize(IconCoverFraction),
        )
    }
}

/** How much of an [IconCover] its icon fills. */
private const val IconCoverFraction = 0.4f

/** An artist in a grid: the picture in the artist's own shape, with the name centred below it. */
@Composable
internal fun ArtistGridItem(artist: MusicArtistItem, onClick: () -> Unit, modifier: Modifier = Modifier) {
    ArtistGridItem(
        name = artist.name,
        subtitle = artist.subtitle,
        picture = artist.thumbnailUrl,
        shape = avatarShape(artist.name, artist.browseId),
        onClick = onClick,
        modifier = modifier,
    )
}

/** An artist in a grid from its [picture], cut to the artist's own [shape]. */
@Composable
internal fun ArtistGridItem(
    name: String,
    subtitle: String?,
    picture: Any?,
    shape: Shape,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier
            .clip(RoundedCornerShape(CoverCorner))
            .clickable(onClick = onClick),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        AsyncImage(
            model = picture,
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(1f)
                .clip(shape)
                .background(MaterialTheme.colorScheme.surfaceContainerHighest),
        )
        ItemText(name, subtitle, centered = true)
    }
}

/** The title and the line below it, under a cover. */
@Composable
internal fun ItemText(title: String, subtitle: String?, centered: Boolean = false) {
    val align = if (centered) TextAlign.Center else TextAlign.Start
    Column(Modifier.fillMaxWidth().padding(start = ItemTextInset, end = ItemTextInset, top = CollectionTextGap)) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleSmall,
            textAlign = align,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.fillMaxWidth(),
        )
        subtitle?.let {
            Text(
                text = it,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = align,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

private const val KEY_MOODS = "moods"
private const val KEY_MOOD_LOADING = "mood-loading"
private const val CONTENT_TYPE_SONGS = "songs"
private const val CONTENT_TYPE_COLLECTIONS = "collections"
private const val CONTENT_TYPE_SONG = "song"
