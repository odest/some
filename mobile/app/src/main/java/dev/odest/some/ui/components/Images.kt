package dev.odest.some.ui.components

import androidx.compose.runtime.Composable
import coil3.ImageLoader
import coil3.compose.setSingletonImageLoaderFactory
import dev.odest.some.library.MediaThumbnailFetcher

/**
 * Adds MediaStore thumbnails to Coil's default loader, which already loads network images. The
 * loader is shared by the whole process, so each screen that can be its first calls this before it
 * shows a picture.
 */
@Composable
fun SetUpImages() = setSingletonImageLoaderFactory { context ->
    ImageLoader.Builder(context)
        .components {
            add(MediaThumbnailFetcher.Factory())
            add(MediaThumbnailFetcher.Key())
        }
        .build()
}
