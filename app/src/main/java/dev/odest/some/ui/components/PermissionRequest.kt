package dev.odest.some.ui.components

import android.content.Intent
import android.provider.Settings
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.core.app.ActivityCompat
import androidx.core.net.toUri
import dev.odest.some.R

/**
 * Explains why access is needed, with a button that asks for it. Once the system stops showing
 * the dialog (after the user denies it repeatedly), the button opens the app's settings instead.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun PermissionRequest(
    permission: String,
    icon: ImageVector,
    title: String,
    message: String,
    onGranted: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val activity = LocalActivity.current
    var blocked by rememberSaveable(permission) { mutableStateOf(false) }
    val launcher = rememberLauncherForActivityResult(RequestPermission()) { granted ->
        if (granted) {
            onGranted()
        } else if (activity != null && !ActivityCompat.shouldShowRequestPermissionRationale(activity, permission)) {
            blocked = true
        }
    }

    EmptyState(
        icon = icon,
        shape = MaterialShapes.Clover4Leaf,
        title = title,
        message = message,
        modifier = modifier,
        action = {
            if (blocked) {
                Button(
                    onClick = {
                        context.startActivity(
                            Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, "package:${context.packageName}".toUri()),
                        )
                    },
                ) {
                    Text(stringResource(R.string.open_settings))
                }
            } else {
                Button(onClick = { launcher.launch(permission) }) {
                    Text(stringResource(R.string.allow_access))
                }
            }
        },
    )
}
