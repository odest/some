package dev.odest.some.ui.components

import android.content.Context
import android.text.format.Formatter
import android.util.Log
import android.widget.Toast
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.RadioButton
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.download.DownloadChoices
import dev.odest.some.download.DownloadQuality
import dev.odest.some.download.Downloads
import dev.odest.some.download.LiveStreamDownloadException
import dev.odest.some.download.NoVideoException
import dev.odest.some.download.VideoToDownload
import dev.odest.some.download.downloadChoices
import dev.odest.some.player.qualityName
import dev.odest.some.settings.AppSettings
import dev.odest.some.settings.DownloadQualities
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/** The height the choices take while they are looked up. */
private val LoadingHeight = 160.dp

/**
 * Downloads videos as Settings says: right away in the quality picked there, or in the one picked
 * in a panel that asks each time.
 *
 * @property asks Whether that panel opens.
 */
class VideoDownloader internal constructor(
    private val context: Context,
    private val isAsking: () -> Boolean,
    private val ask: (List<VideoToDownload>, onStarted: () -> Unit) -> Unit,
) {
    val asks: Boolean get() = isAsking()

    /** Downloads [videos], and calls [onStarted] unless the panel is closed without an answer. */
    fun download(videos: List<VideoToDownload>, onStarted: () -> Unit = {}) {
        if (asks) {
            ask(videos, onStarted)
        } else {
            videos.forEach { Downloads.downloadVideo(context, it) }
            onStarted()
        }
    }

    fun download(video: VideoToDownload) = download(listOf(video))
}

/** What downloads videos from anywhere in the app, so a menu can close while its panel is open. */
val LocalVideoDownloader = staticCompositionLocalOf<VideoDownloader> { error("Not in a VideoDownloaderHost") }

/** Gives [content] the [LocalVideoDownloader], and shows its panel over it. */
@Composable
fun VideoDownloaderHost(content: @Composable () -> Unit) {
    val context = LocalContext.current
    val asks by remember(context) { AppSettings(context).asksDownloadQuality }
        .collectAsStateWithLifecycle(initialValue = false)
    var asked by remember { mutableStateOf<Pair<List<VideoToDownload>, () -> Unit>?>(null) }
    val downloader = remember(context) {
        VideoDownloader(context, isAsking = { asks }, ask = { videos, onStarted -> asked = videos to onStarted })
    }
    CompositionLocalProvider(LocalVideoDownloader provides downloader, content = content)
    asked?.let { (videos, onStarted) ->
        DownloadQualitySheet(videos, onStarted = onStarted, onDismiss = { asked = null })
    }
}

/**
 * Asks for the quality to download [videos] in, in a bottom sheet with what they are on top. A
 * single video offers what it has, with the size of each. For several, what they have isn't looked
 * up: every quality is offered, and each video is saved in its best one up to there.
 *
 * @param onStarted Called once the downloads have started, before [onDismiss].
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DownloadQualitySheet(videos: List<VideoToDownload>, onStarted: () -> Unit = {}, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val sheetState = rememberPanelSheetState()
    val scope = rememberCoroutineScope()
    val close: () -> Unit = { scope.launch { sheetState.hide() }.invokeOnCompletion { onDismiss() } }
    val choices = rememberDownloadChoices(videos, onFailed = close)
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        SheetTitle(stringResource(R.string.track_download_video))
        QualityChoices(
            choices = choices,
            header = {
                val video = videos.singleOrNull()
                if (video != null) {
                    // A shared link only says what it is once it has been looked up.
                    MenuHeader(video.title ?: choices?.title.orEmpty(), video.by) { Art(video) }
                } else {
                    Text(
                        text = pluralStringResource(R.plurals.video_count, videos.size, videos.size),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(horizontal = SheetTitleHorizontalPadding),
                    )
                }
            },
        ) { lines ->
            videos.forEach { Downloads.downloadVideo(context, it, lines) }
            onStarted()
            close()
        }
    }
}

/**
 * The choices of [DownloadQualitySheet] for a player's own panel, which gives the title and
 * [close]. The player shows what is downloaded.
 *
 * @param onDownload Given how many lines the picture is to have at most.
 */
@Composable
fun DownloadQualityPanel(video: VideoToDownload, onDownload: (lines: Int) -> Unit, close: () -> Unit) {
    val videos = remember(video) { listOf(video) }
    QualityChoices(rememberDownloadChoices(videos, onFailed = close)) { lines ->
        onDownload(lines)
        close()
    }
}

/** What [videos] can be saved in, or null until it is known. Says why if it can't be, and calls [onFailed]. */
@Composable
private fun rememberDownloadChoices(videos: List<VideoToDownload>, onFailed: () -> Unit): DownloadChoices? {
    val context = LocalContext.current
    val resources = LocalResources.current
    var choices by remember(videos) { mutableStateOf<DownloadChoices?>(null) }
    LaunchedEffect(videos) {
        val most = AppSettings(context).downloadQuality.first()
        val video = videos.singleOrNull()
        if (video == null) {
            val all = DownloadQualities.map { DownloadQuality(it, "${it}p", size = null) }
            choices = DownloadChoices(title = null, all, most)
            return@LaunchedEffect
        }
        try {
            choices = downloadChoices(video, most)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            Log.w("DownloadQuality", "No qualities of ${video.videoId}", e)
            val message = when (e) {
                is LiveStreamDownloadException -> resources.getString(R.string.download_live_unsupported)
                is NoVideoException -> resources.getString(R.string.download_no_video)
                else -> video.title?.let { resources.getString(R.string.download_failed, it) }
                    ?: resources.getString(R.string.download_notification_failed)
            }
            Toast.makeText(context, message, Toast.LENGTH_SHORT).show()
            onFailed()
        }
    }
    return choices
}

/**
 * The [choices] as radio choices above the button that starts the download. The [header] scrolls
 * with them, since a phone held sideways has no room for both, and the picked one is in view.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun QualityChoices(
    choices: DownloadChoices?,
    header: @Composable () -> Unit = {},
    onDownload: (lines: Int) -> Unit,
) {
    val context = LocalContext.current
    var picked by remember(choices) { mutableStateOf(choices?.preselected) }
    val preselected = remember { BringIntoViewRequester() }
    LaunchedEffect(choices) { if (choices != null) preselected.bringIntoView() }
    Column {
        Column(
            Modifier
                .weight(1f, fill = false)
                .verticalScroll(rememberScrollState()),
        ) {
            header()
            if (choices == null) {
                Box(Modifier.fillMaxWidth().height(LoadingHeight), contentAlignment = Alignment.Center) {
                    LoadingIndicator()
                }
                return@Column
            }
            Column(
                verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
                modifier = Modifier.padding(
                    start = SheetContentHorizontalPadding,
                    end = SheetContentHorizontalPadding,
                    top = SheetContentTopPadding,
                ),
            ) {
                choices.qualities.forEachIndexed { index, quality ->
                    val isPicked = quality == picked
                    SegmentedListItem(
                        selected = isPicked,
                        onClick = { picked = quality },
                        shapes = ListItemDefaults.segmentedShapes(index, choices.qualities.size),
                        colors = ListItemDefaults.segmentedColors(),
                        modifier = if (quality == choices.preselected) {
                            Modifier.bringIntoViewRequester(preselected)
                        } else {
                            Modifier
                        },
                        leadingContent = { RadioButton(selected = isPicked, onClick = null) },
                        trailingContent = quality.size?.let { size ->
                            {
                                Text(
                                    text = Formatter.formatShortFileSize(context, size),
                                    style = MaterialTheme.typography.bodyMedium,
                                )
                            }
                        },
                    ) {
                        Text(qualityName(quality.name, quality.lines))
                    }
                }
            }
        }
        Button(
            onClick = { picked?.let { onDownload(it.lines) } },
            enabled = picked != null,
            shapes = ButtonDefaults.shapes(),
            modifier = Modifier
                .padding(
                    start = SheetContentHorizontalPadding,
                    end = SheetContentHorizontalPadding,
                    top = SheetFieldToButtonGap,
                    bottom = SheetBottomPadding,
                )
                .fillMaxWidth()
                .height(SheetButtonHeight),
        ) {
            Text(stringResource(R.string.download))
        }
    }
}

/** The picture of what is downloaded, as its menu shows it. */
@Composable
private fun Art(video: VideoToDownload) {
    val frame = if (video.isSong && video.title != null) {
        Modifier.size(MenuArtSize).clip(coverShape(video.videoId.hashCode().toLong()))
    } else {
        Modifier.width(MenuArtWideWidth).aspectRatio(16f / 9f).clip(RoundedCornerShape(CoverCorner))
    }
    Box(frame.background(MaterialTheme.colorScheme.surfaceContainerHighest)) {
        AsyncImage(
            model = video.thumbnailUrl,
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = Modifier.fillMaxSize(),
        )
    }
}
