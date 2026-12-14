package dev.odest.some.ui.components

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Person
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import dev.odest.some.R
import dev.odest.some.ui.home.LocalOpenArtist
import dev.odest.some.youtube.MusicArtistLink

/**
 * Makes [content], such as a line naming the artists, open their page when tapped: the artist's
 * own when it names one, or a menu to pick from when it names several. Without [links], it is
 * only [content].
 *
 * @param content Gets the modifier that makes it tappable.
 */
@Composable
fun ArtistLinks(
    links: List<MusicArtistLink>,
    modifier: Modifier = Modifier,
    content: @Composable (Modifier) -> Unit,
) {
    val openArtist = LocalOpenArtist.current
    var choosing by remember { mutableStateOf(false) }
    Box(modifier) {
        content(
            if (links.isEmpty()) {
                Modifier
            } else {
                Modifier
                    .clip(MaterialTheme.shapes.small)
                    .clickable(role = Role.Button, onClickLabel = stringResource(R.string.artist_open)) {
                        if (links.size == 1) openArtist(links.single()) else choosing = true
                    }
            },
        )
        DropdownMenu(expanded = choosing, onDismissRequest = { choosing = false }) {
            links.forEach { link ->
                DropdownMenuItem(
                    text = { Text(link.name) },
                    leadingIcon = { Icon(Icons.Outlined.Person, contentDescription = null) },
                    onClick = {
                        choosing = false
                        openArtist(link)
                    },
                )
            }
        }
    }
}
