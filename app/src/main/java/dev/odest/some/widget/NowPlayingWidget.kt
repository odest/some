package dev.odest.some.widget

import android.content.Context
import android.graphics.Bitmap
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import dev.odest.some.AppEntry
import dev.odest.some.intent
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import androidx.compose.ui.unit.sp
import androidx.glance.GlanceId
import androidx.glance.GlanceModifier
import androidx.glance.GlanceTheme
import androidx.glance.Image
import androidx.glance.ImageProvider
import androidx.glance.LocalContext
import androidx.glance.LocalSize
import androidx.glance.action.Action
import androidx.glance.action.actionParametersOf
import androidx.glance.action.clickable
import androidx.glance.appwidget.GlanceAppWidget
import androidx.glance.appwidget.GlanceAppWidgetReceiver
import androidx.glance.appwidget.PreviewSizeMode
import androidx.glance.appwidget.SizeMode
import androidx.glance.appwidget.action.actionRunCallback
import androidx.glance.appwidget.action.actionStartActivity
import androidx.glance.appwidget.cornerRadius
import androidx.glance.appwidget.provideContent
import androidx.glance.layout.Alignment
import androidx.glance.layout.Box
import androidx.glance.layout.Column
import androidx.glance.layout.ContentScale
import androidx.glance.layout.Row
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxHeight
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.fillMaxWidth
import androidx.glance.layout.height
import androidx.glance.layout.padding
import androidx.glance.layout.size
import androidx.glance.layout.width
import androidx.glance.text.Text
import androidx.glance.color.ColorProvider
import androidx.glance.unit.ColorProvider
import dev.odest.some.R

/** Below this height the widget is a pill-shaped bar; from it up, a card with the cover behind it. */
private val CardMinHeight = 150.dp

/**
 * The bar's cover and buttons are circles of one size, at most this large, with the same room
 * around them on every side, so the circles at either end are concentric with the pill's ends.
 */
private val BarItemMaxSize = 64.dp

/** The least room around the bar's circles, on launchers with short rows. */
private val BarMinPadding = 8.dp

/** In the bar, from the cover to the text, and from the text to the buttons. */
private val BarGap = 12.dp

/** From the card's edge to its text and buttons. */
private val CardPadding = 16.dp

/** The card's row of buttons, taller on a tall card. */
private val CardControlsHeight = 56.dp
private val CardControlsHeightLarge = 64.dp

/** Cards at least this tall get the larger text and buttons, and a second line of title. */
private val CardLargeHeight = 300.dp

/** Cards at least this wide get the larger text. */
private val CardWideWidth = 240.dp

/** From the song to the buttons below it, and from a note tile to the song. */
private val CardGap = 12.dp

/** The play button in the card, as wide at least as this between the skip buttons. */
private val CardMinPlayWidth = 72.dp

/** The note in the card's tile where the cover would be, large enough to fill it out. */
private val CardNoteSize = 48.dp

/** The narrowest a title gets before it is left out. */
private val MinTextWidth = 88.dp

/** The narrowest the play button gets in the bar, where it spreads into the room the song leaves. */
private val MinPlayWidth = 56.dp

/** Text and buttons drawn over a cover, behind its dark scrim, are white whatever the theme. */
private val OnArtwork = fixedColor(Color.White)
private val OnArtworkVariant = fixedColor(Color.White.copy(alpha = 0.8f))
/**
 * Stronger than the usual 38% for disabled content: on its translucent button over a light cover,
 * that much white blends into the button and the icon disappears.
 */
private val OnArtworkDisabled = fixedColor(Color.White.copy(alpha = 0.6f))
private val ArtworkButton = fixedColor(Color.White.copy(alpha = 0.2f))

private fun fixedColor(color: Color): ColorProvider = ColorProvider(day = color, night = color)

/** The picker's preview sizes, from a 4x2 widget on a small phone to one on a large phone. */
private val PreviewSizes = setOf(DpSize(300.dp, 184.dp), DpSize(360.dp, 224.dp))

/**
 * The song the music service is playing, with play/pause, previous and next. Tapping the song
 * opens the full player. A short widget is a pill with the cover, the song and the buttons in a
 * row; a taller one a card with the cover behind the song and the buttons. With nothing playing,
 * it invites the user to open the app and pick some music.
 */
class NowPlayingWidget : GlanceAppWidget() {

    // Draws for the widget's actual size, so each layout fills all of it.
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
    val size = LocalSize.current
    val openPlayer = actionStartActivity(AppEntry.PLAYER.intent(LocalContext.current))
    if (size.height >= CardMinHeight) {
        Box(GlanceModifier.fillMaxSize().widgetContainer().clickable(openPlayer)) { Card(nowPlaying, size) }
    } else {
        // As tall as the search widget's pill, centred in a taller row.
        val pill = min(size.height, WidgetPillMaxHeight)
        Box(contentAlignment = Alignment.Center, modifier = GlanceModifier.fillMaxSize()) {
            Box(
                GlanceModifier.fillMaxWidth().height(pill).widgetContainer(corner = pill / 2).clickable(openPlayer),
            ) {
                Bar(nowPlaying, DpSize(size.width, pill))
            }
        }
    }
}

/** What the widget draws in: over a cover, white on its scrim; otherwise the theme's colors. */
private class Palette(
    val title: ColorProvider,
    val supporting: ColorProvider,
    val skipContainer: ColorProvider,
    val skipContent: ColorProvider,
    val skipDisabled: ColorProvider,
)

@Composable
private fun themePalette() = Palette(
    title = GlanceTheme.colors.onSurface,
    supporting = GlanceTheme.colors.onSurfaceVariant,
    skipContainer = GlanceTheme.colors.secondaryContainer,
    skipContent = GlanceTheme.colors.onSecondaryContainer,
    skipDisabled = GlanceTheme.colors.outline,
)

private val ArtworkPalette = Palette(
    title = OnArtwork,
    supporting = OnArtworkVariant,
    skipContainer = ArtworkButton,
    skipContent = OnArtwork,
    skipDisabled = OnArtworkDisabled,
)

/**
 * One row in a pill: a round cover, the song, and round buttons as large as the cover. Whatever
 * doesn't fit is left out, the previous button first, then the song, then the next button; the
 * play button spreads into the room they leave, so no part of the pill stays empty.
 */
@Composable
private fun Bar(nowPlaying: NowPlaying?, size: DpSize) {
    val item = min(size.height - BarMinPadding * 2, BarItemMaxSize)
    val padding = (size.height - item) / 2
    val width = size.width - padding * 2
    val palette = themePalette()
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = GlanceModifier.fillMaxSize().padding(padding),
    ) {
        if (nowPlaying == null) {
            EmptyBar(width, item, palette)
            return@Row
        }
        val showCover = width >= item + WidgetButtonGap + MinPlayWidth
        val room = width - if (showCover) item else 0.dp
        // Each button after the first takes its own size and the gap before it.
        val skip = WidgetButtonGap + item
        val withText = BarGap + MinTextWidth + BarGap + item + skip
        val showText = room >= withText
        val showNext = showText || room >= WidgetButtonGap + MinPlayWidth + skip
        val showPrevious = if (showText) {
            room >= withText + skip
        } else {
            room >= WidgetButtonGap + MinPlayWidth + skip * 2
        }
        if (showCover) {
            Cover(nowPlaying.artwork, item)
            Spacer(GlanceModifier.width(if (showText) BarGap else WidgetButtonGap))
        }
        if (showText) {
            Column(GlanceModifier.defaultWeight()) {
                Text(nowPlaying.title, maxLines = 1, style = widgetTitleStyle(palette.title))
                Text(nowPlaying.artist, maxLines = 1, style = widgetSupportingStyle(palette.supporting))
            }
            Spacer(GlanceModifier.width(BarGap))
        }
        val skipModifier = GlanceModifier.size(item)
        val skipCorner = item / 2
        if (showPrevious) {
            PreviousButton(palette, skipCorner, skipModifier)
            Spacer(GlanceModifier.width(WidgetButtonGap))
        }
        PlayPauseButton(
            showPause = nowPlaying.showPause,
            pill = item / 2,
            modifier = if (showText) GlanceModifier.size(item) else GlanceModifier.defaultWeight().height(item),
            morph = false,
        )
        if (showNext) {
            Spacer(GlanceModifier.width(WidgetButtonGap))
            NextButton(nowPlaying.hasNext, palette, skipCorner, skipModifier)
        }
    }
}

/** Nothing is playing: a note where the cover would be, and what to do about it. */
@Composable
private fun EmptyBar(width: Dp, height: Dp, palette: Palette) {
    val context = LocalContext.current
    val showText = width >= height + BarGap + MinTextWidth
    NoteTile(
        container = GlanceTheme.colors.primaryContainer,
        content = GlanceTheme.colors.onPrimaryContainer,
        corner = height / 2,
        // Without the text, the tile fills the pill rather than leave it empty.
        modifier = if (showText) GlanceModifier.size(height) else GlanceModifier.fillMaxSize(),
    )
    if (showText) {
        Spacer(GlanceModifier.width(BarGap))
        Column {
            Text(context.getString(R.string.widget_nothing_playing), maxLines = 1, style = widgetTitleStyle(palette.title))
            Text(context.getString(R.string.widget_pick_music), maxLines = 1, style = widgetSupportingStyle(palette.supporting))
        }
    }
}

/**
 * The cover behind the whole card, darkened at the bottom, with the song and a row of buttons over
 * it: the play button spreads between the round skip buttons. Without a cover, a note tile takes
 * its place above the song, so the card has no empty part.
 */
@Composable
private fun Card(nowPlaying: NowPlaying?, size: DpSize) {
    val context = LocalContext.current
    val width = size.width - CardPadding * 2
    val large = size.height >= CardLargeHeight
    val wide = size.width >= CardWideWidth
    val controls = if (large) CardControlsHeightLarge else CardControlsHeight
    val artwork = nowPlaying?.artwork
    val palette = if (artwork != null) ArtworkPalette else themePalette()
    if (artwork != null) {
        Image(
            provider = ImageProvider(artwork),
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = GlanceModifier.fillMaxSize(),
        )
        Image(
            provider = ImageProvider(R.drawable.widget_scrim),
            contentDescription = null,
            contentScale = ContentScale.FillBounds,
            modifier = GlanceModifier.fillMaxSize(),
        )
    }
    Column(GlanceModifier.fillMaxSize().padding(CardPadding)) {
        if (artwork != null) {
            Spacer(GlanceModifier.defaultWeight())
        } else {
            NoteTile(
                container = GlanceTheme.colors.primaryContainer,
                content = GlanceTheme.colors.onPrimaryContainer,
                corner = null,
                modifier = GlanceModifier.defaultWeight().fillMaxWidth(),
                iconSize = CardNoteSize,
            )
            Spacer(GlanceModifier.height(CardGap))
        }
        val titleSize = if (wide || large) 22.sp else 16.sp
        val supportingSize = if (wide || large) 16.sp else 14.sp
        Text(
            text = nowPlaying?.title ?: context.getString(R.string.widget_nothing_playing),
            maxLines = if (large) 2 else 1,
            style = widgetTitleStyle(palette.title, titleSize),
        )
        Text(
            text = nowPlaying?.artist ?: context.getString(R.string.widget_pick_music),
            // The hint is longer than an artist's name, and has the buttons' room below it.
            maxLines = if (nowPlaying == null) 2 else 1,
            style = widgetSupportingStyle(palette.supporting, supportingSize),
        )
        if (nowPlaying == null) return@Column
        Spacer(GlanceModifier.height(CardGap))
        // As in the bar, the previous button goes first where both don't fit.
        val skip = controls + WidgetButtonGap
        val showPrevious = width >= CardMinPlayWidth + skip * 2
        val showNext = width >= CardMinPlayWidth + skip
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = GlanceModifier.fillMaxWidth().height(controls),
        ) {
            if (showPrevious) {
                PreviousButton(palette, controls / 2, GlanceModifier.size(controls))
                Spacer(GlanceModifier.width(WidgetButtonGap))
            }
            PlayPauseButton(
                showPause = nowPlaying.showPause,
                pill = controls / 2,
                modifier = GlanceModifier.defaultWeight().fillMaxHeight(),
            )
            if (showNext) {
                Spacer(GlanceModifier.width(WidgetButtonGap))
                NextButton(nowPlaying.hasNext, palette, controls / 2, GlanceModifier.size(controls))
            }
        }
    }
}

/** The song's cover in a circle, concentric with the pill, or a music note if it has none yet. */
@Composable
private fun Cover(bitmap: Bitmap?, size: Dp) {
    if (bitmap == null) {
        NoteTile(
            container = GlanceTheme.colors.secondaryContainer,
            content = GlanceTheme.colors.onSecondaryContainer,
            corner = size / 2,
            modifier = GlanceModifier.size(size),
        )
        return
    }
    Image(
        provider = ImageProvider(bitmap),
        contentDescription = null,
        contentScale = ContentScale.Crop,
        modifier = GlanceModifier.size(size).cornerRadius(size / 2),
    )
}

/**
 * A pill while paused and a rounded square while playing, as the app's play button morphs. [pill]
 * is half the button's height, which rounds its ends fully. Inside the one-row bar it stays a pill
 * ([morph] off), so it follows the bar's round ends like the cover and skip buttons beside it.
 */
@Composable
private fun PlayPauseButton(showPause: Boolean, pill: Dp, modifier: GlanceModifier, morph: Boolean = true) {
    val context = LocalContext.current
    WidgetIconButton(
        icon = if (showPause) R.drawable.ic_widget_pause else R.drawable.ic_widget_play,
        contentDescription = context.getString(if (showPause) R.string.player_pause else R.string.player_play),
        onClick = playbackAction(PlaybackCommand.PLAY_PAUSE),
        container = GlanceTheme.colors.primary,
        content = GlanceTheme.colors.onPrimary,
        corner = if (showPause && morph) min(WidgetSquareCorner, pill) else pill,
        modifier = modifier,
    )
}

@Composable
private fun PreviousButton(palette: Palette, corner: Dp, modifier: GlanceModifier) {
    WidgetIconButton(
        icon = R.drawable.ic_widget_previous,
        contentDescription = LocalContext.current.getString(R.string.music_previous),
        onClick = playbackAction(PlaybackCommand.PREVIOUS),
        container = palette.skipContainer,
        content = palette.skipContent,
        corner = corner,
        modifier = modifier,
    )
}

@Composable
private fun NextButton(enabled: Boolean, palette: Palette, corner: Dp, modifier: GlanceModifier) {
    WidgetIconButton(
        icon = R.drawable.ic_widget_next,
        contentDescription = LocalContext.current.getString(R.string.music_next),
        onClick = playbackAction(PlaybackCommand.NEXT),
        container = palette.skipContainer,
        content = palette.skipContent,
        corner = corner,
        modifier = modifier,
        enabled = enabled,
        disabledContent = palette.skipDisabled,
    )
}

private fun playbackAction(command: PlaybackCommand): Action =
    actionRunCallback<PlaybackActionCallback>(actionParametersOf(PlaybackCommandKey to command.name))
