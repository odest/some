package dev.odest.remedia.ui.player

import android.util.Log
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.MimeTypes
import dev.odest.remedia.R
import dev.odest.remedia.ui.theme.RemediaTheme
import dev.odest.remedia.youtube.YouTube
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/** Full-screen playback of the YouTube live stream at [url]. */
@Composable
fun YouTubeStreamScreen(
    url: String,
    title: String,
    onBack: () -> Unit,
) {
    val viewModel: YouTubeStreamViewModel = viewModel(factory = YouTubeStreamViewModel.factory(url, title))
    val state by viewModel.state.collectAsStateWithLifecycle()

    HideSystemBars()
    RotateWithSensor()

    when (val current = state) {
        is StreamState.Ready -> FullScreenPlayer(mediaItem = current.mediaItem, title = title, onBack = onBack)
        StreamState.Loading -> PlayerPlaceholder(onBack) {
            @OptIn(ExperimentalMaterial3ExpressiveApi::class)
            LoadingIndicator()
        }
        StreamState.Error -> PlayerPlaceholder(onBack) {
            Column(
                modifier = Modifier.padding(horizontal = 32.dp),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(
                    text = stringResource(R.string.stream_load_error),
                    color = Color.White,
                    style = MaterialTheme.typography.bodyLarge,
                    textAlign = TextAlign.Center,
                )
                Spacer(Modifier.height(16.dp))
                Button(onClick = viewModel::load) {
                    Text(stringResource(R.string.retry))
                }
            }
        }
    }
}

/** A black screen with a back button, shown in place of the player until the stream is ready. */
@Composable
private fun PlayerPlaceholder(onBack: () -> Unit, content: @Composable () -> Unit) {
    RemediaTheme(darkTheme = true) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black),
            contentAlignment = Alignment.Center,
        ) {
            content()
            FilledTonalIconButton(
                onClick = onBack,
                shapes = IconButtonDefaults.shapes(),
                modifier = Modifier
                    .align(Alignment.TopStart)
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
                    .padding(8.dp),
            ) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.player_back))
            }
        }
    }
}

private sealed interface StreamState {
    data object Loading : StreamState
    data object Error : StreamState
    data class Ready(val mediaItem: MediaItem) : StreamState
}

/** Resolves a live stream's page URL to the HLS manifest the player can play. */
private class YouTubeStreamViewModel(private val url: String, private val title: String) : ViewModel() {

    private val _state = MutableStateFlow<StreamState>(StreamState.Loading)
    val state: StateFlow<StreamState> = _state.asStateFlow()

    init {
        load()
    }

    fun load() {
        _state.value = StreamState.Loading
        viewModelScope.launch {
            _state.value = try {
                val mediaItem = MediaItem.Builder()
                    .setUri(YouTube.liveHlsUrl(url))
                    .setMimeType(MimeTypes.APPLICATION_M3U8)
                    .setMediaMetadata(MediaMetadata.Builder().setTitle(title).build())
                    .build()
                StreamState.Ready(mediaItem)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't load stream $url", e)
                StreamState.Error
            }
        }
    }

    companion object {
        private const val TAG = "YouTubeStreamViewModel"

        fun factory(url: String, title: String) = viewModelFactory {
            initializer { YouTubeStreamViewModel(url, title) }
        }
    }
}
