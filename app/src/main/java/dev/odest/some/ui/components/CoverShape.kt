package dev.odest.some.ui.components

import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Shape
import kotlin.random.Random

/** The Material shapes song covers are cut to. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
private val CoverPolygons = with(MaterialShapes) {
    listOf(
        Circle, Square, Slanted, Arch, Fan, Arrow, SemiCircle, Oval, Pill, Triangle, Diamond,
        ClamShell, Pentagon, Gem, Sunny, VerySunny, Cookie4Sided, Cookie6Sided, Cookie7Sided,
        Cookie9Sided, Cookie12Sided, Ghostish, Clover4Leaf, Clover8Leaf, Burst, SoftBurst, Boom,
        SoftBoom, Flower, Puffy, PuffyDiamond, PixelCircle, PixelTriangle, Bun, Heart,
    )
}

/**
 * The shape the cover of the song with [songId] is cut to: one of the Material shapes, picked at
 * random but seeded by the song, so it keeps the same shape wherever it shows.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun coverShape(songId: Long): Shape = CoverPolygons[Random(songId).nextInt(CoverPolygons.size)].toShape()

/** The rounder of the cover shapes, which still read as a face or a logo. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
private val AvatarPolygons = with(MaterialShapes) {
    listOf(
        Circle, Cookie4Sided, Cookie6Sided, Cookie7Sided, Cookie9Sided, Cookie12Sided, Clover4Leaf,
        Clover8Leaf, Sunny, VerySunny, SoftBurst, Flower, Puffy, PuffyDiamond,
    )
}

/** The shape the picture of the channel named [channelName] is cut to, the same wherever it shows. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun avatarShape(channelName: String): Shape =
    AvatarPolygons[Random(channelName.hashCode()).nextInt(AvatarPolygons.size)].toShape()
