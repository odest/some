package dev.odest.some.ui.tools

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.ripple
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.graphics.shapes.RoundedPolygon
import dev.odest.some.ui.components.CardCoverCorner
import dev.odest.some.ui.components.CardPadding
import dev.odest.some.ui.components.ContainerCorner
import dev.odest.some.ui.components.IconRowHorizontalPadding
import dev.odest.some.ui.components.IconRowVerticalPadding
import dev.odest.some.ui.components.RowLeadingGap
import dev.odest.some.ui.components.SupportingGap

/** The part of the card with the tool's shape, and the shape and the icon on it. */
private val StageHeight = 128.dp
private val StageShapeSize = 96.dp
private val StageIconSize = 40.dp

/** The shape that the row of a tool starts with. */
private val RowShapeSize = 56.dp

/** Around the text, on top of [CardPadding], so it lines up with a video card's. */
private val TextInset = 8.dp
private val TextTop = 12.dp
private val TextBottom = 8.dp

/** The card while pressed, which springs back once let go, as a video card does. */
private val PressedCorner = 20.dp
private const val PRESSED_SCALE = 0.98f
private const val PRESSED_TURN = 20f

/**
 * A tool that stands out, as a large card: its icon on a Material shape of its own, over its name and
 * what it does. The card squeezes while pressed, and the shape turns a little.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun ToolCard(
    icon: ImageVector,
    shape: RoundedPolygon,
    title: String,
    summary: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val interactions = remember { MutableInteractionSource() }
    val pressed by interactions.collectIsPressedAsState()
    val motion = MaterialTheme.motionScheme
    val corner by animateDpAsState(if (pressed) PressedCorner else ContainerCorner, motion.fastSpatialSpec(), label = "corner")
    val scale by animateFloatAsState(if (pressed) PRESSED_SCALE else 1f, motion.fastSpatialSpec(), label = "scale")
    val turn by animateFloatAsState(if (pressed) PRESSED_TURN else 0f, motion.defaultSpatialSpec(), label = "turn")
    val cardShape = RoundedCornerShape(corner)
    Surface(
        shape = cardShape,
        color = MaterialTheme.colorScheme.surfaceContainer,
        modifier = modifier
            .fillMaxWidth()
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
            },
    ) {
        Column(
            Modifier
                .clip(cardShape)
                .clickable(interactionSource = interactions, indication = ripple(), role = Role.Button, onClick = onClick)
                .padding(CardPadding),
        ) {
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(StageHeight)
                    .clip(RoundedCornerShape(CardCoverCorner))
                    .background(MaterialTheme.colorScheme.surfaceContainerHighest),
            ) {
                Sign(icon, shape, StageShapeSize, StageIconSize) { turn }
            }
            Text(
                text = title,
                style = MaterialTheme.typography.titleLarge,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(start = TextInset, top = TextTop, end = TextInset),
            )
            Text(
                text = summary,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(start = TextInset, top = SupportingGap, end = TextInset, bottom = TextBottom),
            )
        }
    }
}

/**
 * A tool in a list, or on a wide window in a small card: its icon on a Material shape of its own, beside
 * its name and what it does. The shape turns a little while it is pressed, as on a [ToolCard].
 *
 * @param rowShape The corners of the row, which follow its place in the list.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun ToolRow(
    icon: ImageVector,
    shape: RoundedPolygon,
    title: String,
    summary: String,
    rowShape: Shape,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val interactions = remember { MutableInteractionSource() }
    val pressed by interactions.collectIsPressedAsState()
    val turn by animateFloatAsState(if (pressed) PRESSED_TURN else 0f, MaterialTheme.motionScheme.defaultSpatialSpec(), label = "turn")
    Surface(
        onClick = onClick,
        shape = rowShape,
        color = MaterialTheme.colorScheme.surfaceContainer,
        interactionSource = interactions,
        modifier = modifier.fillMaxWidth().semantics { role = Role.Button },
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(RowLeadingGap),
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.padding(horizontal = IconRowHorizontalPadding, vertical = IconRowVerticalPadding),
        ) {
            Box(contentAlignment = Alignment.Center) { Sign(icon, shape, RowShapeSize, iconSize = 24.dp) { turn } }
            Column(Modifier.weight(1f)) {
                Text(title, style = MaterialTheme.typography.titleMedium)
                Text(summary, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}

/** A tool's [icon] on its [shape], which is turned by [turn] degrees. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Sign(icon: ImageVector, shape: RoundedPolygon, size: Dp, iconSize: Dp, turn: () -> Float) {
    Box(
        Modifier
            .size(size)
            .graphicsLayer { rotationZ = turn() }
            .clip(shape.toShape())
            .background(MaterialTheme.colorScheme.primaryContainer),
    )
    Icon(
        imageVector = icon,
        contentDescription = null,
        tint = MaterialTheme.colorScheme.onPrimaryContainer,
        modifier = Modifier.size(iconSize),
    )
}
