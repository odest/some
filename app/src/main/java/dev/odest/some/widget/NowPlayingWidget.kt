package dev.odest.some.widget

import android.content.Context
import android.graphics.Bitmap
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import androidx.glance.ColorFilter
import androidx.glance.GlanceId
import androidx.glance.GlanceModifier
import androidx.glance.GlanceTheme
import androidx.glance.Image
import androidx.glance.ImageProvider
import androidx.glance.LocalContext
import androidx.glance.LocalSize
import androidx.glance.action.Action
import androidx.glance.action.actionParametersOf
import androidx.glance.appwidget.action.actionStartActivity
import androidx.glance.action.clickable
import androidx.glance.appwidget.GlanceAppWidget
import androidx.glance.appwidget.GlanceAppWidgetReceiver
import androidx.glance.appwidget.PreviewSizeMode
import androidx.glance.appwidget.SizeMode
import androidx.compose.ui.unit.DpSize
import androidx.glance.appwidget.action.actionRunCallback
import androidx.glance.appwidget.provideContent
import androidx.glance.background
import androidx.glance.layout.Alignment
import androidx.glance.layout.Box
import androidx.glance.layout.Column
import androidx.glance.layout.Row
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.fillMaxWidth
import androidx.glance.layout.height
import androidx.glance.layout.padding
import androidx.glance.layout.size
import androidx.glance.layout.width
import androidx.glance.layout.ContentScale
import androidx.glance.text.Text
import androidx.glance.text.TextAlign
import dev.odest.some.R

/** Bar layouts end here; a widget at least this tall gets the card with its buttons below. */
private val CardMinHeight = 110.dp

/** The play/pause button of the card, taller than the skip buttons beside it. */
private val CardPlayHeight = 56.dp

/** From the cover and title to the buttons below them in the card. */
private val CardControlsGap = 12.dp

/** The narrowest a title gets before it is left out. */
private val MinTextWidth = 72.dp

/** The width the empty state's text needs before it is shown. */
private val EmptyTextWidth = 120.dp

/** The smallest cover worth showing; below it the room goes to the title and buttons. */
private val MinArtworkSize = 40.dp

/** The tallest a cover gets in the bar, so it stays in proportion with the buttons. */
private val BarMaxArtworkSize = 72.dp

/** The picker's preview sizes, from the drop size of a 4x2 widget up to a large phone's. */
private val PreviewSizes = setOf(DpSize(256.dp, 115.dp), DpSize(300.dp, 160.dp), DpSize(340.dp, 200.dp))

/**
 * The song the music service is playing, with its cover and play/pause, previous and next
 * buttons. Tapping the song opens the full player. A short widget shows one bar; a taller one, a
 * card with the buttons under the song, and a tall one the cover on top. With nothing playing, it
 * invites the user to open the app and pick some music.
 */
class NowPlayingWidget : GlanceAppWidget() {

    // Draws for the widget's actual size, so each layout can use all of it.
    override val sizeMode: SizeMode = SizeMode.Exact

    override suspend fun provideGlance(context: Context, id: GlanceId) {
        provideContent {
            val nowPlaying by NowPlayingStore.state.collectAsState()
            SomeWidgetTheme { NowPlayingContent(nowPlaying) }
        }
    }

    // Drawn for the sizes a 4x2 widget has on most phones, rather than for the smallest it resizes to.
    override val previewSizeMode: PreviewSizeMode = SizeMode.Responsive(PreviewSizes)

    // The picker's preview: a song playing, without naming a real one.
    override suspend fun providePreview(context: Context, widgetCategory: Int) {
        val sample = NowPlaying(
            title = context.getString(R.string.widget_preview_title),
            artist = context.getString(R.string.widget_preview_artist),
            artwork = null,
            showPause = true,
            hasNext = true,
        )
        provideContent {
            SomeWidgetTheme { NowPlayingContent(sample) }
        }
    }
}

/** Registered in the manifest, where the home screen finds the widget. */
class NowPlayingWidgetReceiver : GlanceAppWidgetReceiver() {
    override val glanceAppWidget: GlanceAppWidget = NowPlayingWidget()
}

@Composable
internal fun NowPlayingContent(nowPlaying: NowPlaying?) {
    val context = LocalContext.current
    val size = LocalSize.current
    val card = size.height >= CardMinHeight
    Box(
        contentAlignment = Alignment.CenterStart,
        modifier = GlanceModifier
            .widgetContainer()
            .clickable(actionStartActivity(WidgetEntry.PLAYER.intent(context)))
            .padding(WidgetPadding),
    ) {
        val width = size.width - WidgetPadding * 2
        val height = size.height - WidgetPadding * 2
        when {
            nowPlaying == null -> EmptyContent(width, card)
            !card -> Bar(nowPlaying, width, height)
            else -> Card(nowPlaying, width, height)
        }
    }
}

/** Nothing is playing: what the widget is for, and a tap to open the app. */
@Composable
private fun EmptyContent(width: Dp, card: Boolean) {
    val context = LocalContext.current
    val iconTile = if (card) CardPlayHeight else WidgetButtonSize
    // The empty state's lines are longer than a song's shortest useful title.
    val showText = width >= EmptyTextWidth
    val showIcon = !showText || width >= iconTile + WidgetCoverToText + EmptyTextWidth
    val icon = @Composable {
        Box(
            contentAlignment = Alignment.Center,
            modifier = GlanceModifier
                .size(iconTile)
                .background(GlanceTheme.colors.primaryContainer)
                .systemCorner(),
        ) {
            Image(
                provider = ImageProvider(R.drawable.ic_widget_music_note),
                contentDescription = null,
                colorFilter = ColorFilter.tint(GlanceTheme.colors.onPrimaryContainer),
                modifier = GlanceModifier.size(WidgetIconSize),
            )
        }
    }
    val title = context.getString(R.string.widget_nothing_playing)
    val hint = context.getString(R.string.widget_pick_music)
    if (card) {
        // Centred, so a large widget isn't left mostly empty on one side.
        Column(
            verticalAlignment = Alignment.CenterVertically,
            horizontalAlignment = Alignment.CenterHorizontally,
            modifier = GlanceModifier.fillMaxSize(),
        ) {
            icon()
            if (showText) {
                Spacer(GlanceModifier.height(CardControlsGap))
                Text(title, maxLines = 1, style = widgetTitleStyle().copy(textAlign = TextAlign.Center))
                Text(hint, maxLines = 2, style = widgetSupportingStyle().copy(textAlign = TextAlign.Center))
            }
        }
        return
    }
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalAlignment = if (showText) Alignment.Start else Alignment.CenterHorizontally,
        modifier = GlanceModifier.fillMaxSize(),
    ) {
        if (showIcon) icon()
        if (showText) {
            if (showIcon) Spacer(GlanceModifier.width(WidgetCoverToText))
            Column(GlanceModifier.defaultWeight()) {
                Text(title, maxLines = 1, style = widgetTitleStyle())
                Text(hint, maxLines = 1, style = widgetSupportingStyle())
            }
        }
    }
}

/**
 * One row: the cover, the title and artist, and the buttons. Whatever doesn't fit is left out, the
 * skip buttons first, then the title, then the cover; play/pause always stays.
 */
@Composable
private fun Bar(nowPlaying: NowPlaying, width: Dp, height: Dp) {
    val artwork = min(height, BarMaxArtworkSize)
    val skipButtons = WidgetButtonSize * 2 + WidgetButtonGap * 2
    val showArtwork = artwork >= MinArtworkSize && width >= artwork + WidgetButtonGap + WidgetButtonSize
    val textRoom = width - (if (showArtwork) artwork + WidgetCoverToText else 0.dp) - WidgetButtonGap - WidgetButtonSize
    val showSkip = textRoom - skipButtons >= MinTextWidth
    val showText = textRoom - (if (showSkip) skipButtons else 0.dp) >= MinTextWidth
    Row(verticalAlignment = Alignment.CenterVertically, modifier = GlanceModifier.fillMaxSize()) {
        if (showArtwork) {
            Artwork(nowPlaying.artwork, artwork)
            Spacer(GlanceModifier.width(WidgetCoverToText))
        }
        if (showText) {
            Column(GlanceModifier.defaultWeight()) { SongText(nowPlaying, titleLines = 1) }
            Spacer(GlanceModifier.width(WidgetButtonGap))
        } else {
            Spacer(GlanceModifier.defaultWeight())
        }
        if (showSkip) {
            PreviousButton()
            Spacer(GlanceModifier.width(WidgetButtonGap))
        }
        PlayPauseButton(nowPlaying.showPause, GlanceModifier.size(WidgetButtonSize))
        if (showSkip) {
            Spacer(GlanceModifier.width(WidgetButtonGap))
            NextButton(nowPlaying.hasNext)
        }
    }
}

/**
 * The song above a row of buttons, the wide play/pause between the skip buttons. A widget taller
 * than it is wide puts the cover on top of the title, a wider one beside it.
 */
@Composable
private fun Card(nowPlaying: NowPlaying, width: Dp, height: Dp) {
    val songHeight = height - CardPlayHeight - CardControlsGap
    // Room for two lines of title and one of artist under a cover on top.
    val textBlock = 64.dp
    val stackedArtwork = min(width, songHeight - CardControlsGap - textBlock)
    val sideArtwork = min(songHeight, width - WidgetCoverToText - MinTextWidth * 1.5f)
    val stacked = stackedArtwork > sideArtwork * 1.25f
    Column(modifier = GlanceModifier.fillMaxSize()) {
        if (stacked) {
            Artwork(nowPlaying.artwork, stackedArtwork)
            Spacer(GlanceModifier.height(CardControlsGap))
            Column(GlanceModifier.defaultWeight().fillMaxWidth()) { SongText(nowPlaying, titleLines = 2) }
        } else {
            Row(GlanceModifier.defaultWeight().fillMaxWidth()) {
                if (sideArtwork >= MinArtworkSize) {
                    Artwork(nowPlaying.artwork, sideArtwork)
                    Spacer(GlanceModifier.width(WidgetCoverToText))
                }
                Column(GlanceModifier.defaultWeight()) { SongText(nowPlaying, titleLines = 2) }
            }
        }
        Spacer(GlanceModifier.height(CardControlsGap))
        val showSkip = width >= WidgetButtonSize * 3 + WidgetButtonGap * 2 + WidgetButtonSize
        Row(verticalAlignment = Alignment.CenterVertically, modifier = GlanceModifier.fillMaxWidth()) {
            if (showSkip) {
                PreviousButton()
                Spacer(GlanceModifier.width(WidgetButtonGap))
            }
            PlayPauseButton(nowPlaying.showPause, GlanceModifier.defaultWeight().height(CardPlayHeight))
            if (showSkip) {
                Spacer(GlanceModifier.width(WidgetButtonGap))
                NextButton(nowPlaying.hasNext)
            }
        }
    }
}

@Composable
private fun SongText(nowPlaying: NowPlaying, titleLines: Int) {
    Text(nowPlaying.title, maxLines = titleLines, style = widgetTitleStyle())
    Text(nowPlaying.artist, maxLines = 1, style = widgetSupportingStyle())
}

/** The song's cover, or a music note while it loads or if the song has none. */
@Composable
private fun Artwork(bitmap: Bitmap?, size: Dp) {
    val modifier = GlanceModifier.size(size).systemCorner()
    if (bitmap != null) {
        Image(
            provider = ImageProvider(bitmap),
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = modifier,
        )
    } else {
        Box(contentAlignment = Alignment.Center, modifier = modifier.background(GlanceTheme.colors.secondaryContainer)) {
            Image(
                provider = ImageProvider(R.drawable.ic_widget_music_note),
                contentDescription = null,
                colorFilter = ColorFilter.tint(GlanceTheme.colors.onSecondaryContainer),
                modifier = GlanceModifier.size(WidgetIconSize),
            )
        }
    }
}

/** Round while paused and a rounded square while playing, as the app's play button morphs. */
@Composable
private fun PlayPauseButton(showPause: Boolean, modifier: GlanceModifier) {
    val context = LocalContext.current
    WidgetIconButton(
        icon = if (showPause) R.drawable.ic_widget_pause else R.drawable.ic_widget_play,
        contentDescription = context.getString(if (showPause) R.string.player_pause else R.string.player_play),
        onClick = playbackAction(PlaybackCommand.PLAY_PAUSE),
        container = GlanceTheme.colors.primary,
        content = GlanceTheme.colors.onPrimary,
        corner = if (showPause) WidgetSquareCorner else WidgetRoundCorner,
        modifier = modifier,
    )
}

@Composable
private fun PreviousButton() {
    WidgetIconButton(
        icon = R.drawable.ic_widget_previous,
        contentDescription = LocalContext.current.getString(R.string.music_previous),
        onClick = playbackAction(PlaybackCommand.PREVIOUS),
        container = GlanceTheme.colors.secondaryContainer,
        content = GlanceTheme.colors.onSecondaryContainer,
        corner = WidgetRoundCorner,
    )
}

@Composable
private fun NextButton(enabled: Boolean) {
    WidgetIconButton(
        icon = R.drawable.ic_widget_next,
        contentDescription = LocalContext.current.getString(R.string.music_next),
        onClick = playbackAction(PlaybackCommand.NEXT),
        container = GlanceTheme.colors.secondaryContainer,
        content = GlanceTheme.colors.onSecondaryContainer,
        corner = WidgetRoundCorner,
        enabled = enabled,
    )
}

private fun playbackAction(command: PlaybackCommand): Action =
    actionRunCallback<PlaybackActionCallback>(actionParametersOf(PlaybackCommandKey to command.name))
