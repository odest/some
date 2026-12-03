package dev.odest.remedia

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import dev.odest.remedia.ui.RemediaApp
import dev.odest.remedia.ui.theme.RemediaTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            RemediaTheme {
                RemediaApp()
            }
        }
    }
}
