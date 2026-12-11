package dev.odest.some.ui.components

import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Shape
import kotlin.random.Random

/** The Material shapes that show a picture well, shared by song covers and channel pictures. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
private val PicturePolygons = with(MaterialShapes) {
    listOf(
        Circle, Square, Slanted, Arch, Pentagon, Gem, VerySunny, Sunny, Cookie4Sided, Cookie6Sided,
        Cookie7Sided, Cookie9Sided, Cookie12Sided, Ghostish, Clover4Leaf, Clover8Leaf,
    )
}

/**
 * The shape the cover of the song with [songId] is cut to: one of the Material shapes, picked at
 * random but seeded by the song, so it keeps the same shape wherever it shows.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun coverShape(songId: Long): Shape = PicturePolygons[Random(songId).nextInt(PicturePolygons.size)].toShape()

/**
 * The shape the picture of a channel is cut to, the same wherever it shows. It is seeded by the
 * channel's id from [channelUrl], which is known before the channel loads, and falls back to
 * [channelName] when there is no URL.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun avatarShape(channelName: String, channelUrl: String? = null): Shape {
    val seed = channelUrl?.trimEnd('/')?.substringAfterLast('/')?.takeIf { it.isNotEmpty() } ?: channelName
    return PicturePolygons[Random(seed.hashCode()).nextInt(PicturePolygons.size)].toShape()
}
