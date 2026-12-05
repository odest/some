package dev.odest.remedia

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.odest.remedia.share.SharedMedia
import dev.odest.remedia.share.mediaToPlay
import dev.odest.remedia.ui.RemediaApp
import dev.odest.remedia.ui.theme.RemediaTheme

class MainActivity : ComponentActivity() {

    /** What a share asked to play and the app hasn't opened yet. */
    private var mediaToPlay by mutableStateOf<SharedMedia?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        // A recreated activity gets its old intent again, which was already played.
        if (savedInstanceState == null) mediaToPlay = intent.mediaToPlay()
        setContent {
            RemediaTheme {
                RemediaApp(
                    mediaToPlay = mediaToPlay,
                    onMediaPlayed = { mediaToPlay = null },
                )
            }
        }
    }

    /** A share while the app is open reaches the running screen here. */
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        intent.mediaToPlay()?.let { mediaToPlay = it }
    }
}
