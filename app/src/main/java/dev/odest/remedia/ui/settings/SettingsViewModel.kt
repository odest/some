package dev.odest.remedia.ui.settings

import android.app.Application
import android.net.Uri
import android.provider.OpenableColumns
import android.util.Log
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.remedia.youtube.Subscription
import dev.odest.remedia.youtube.Subscriptions
import dev.odest.remedia.youtube.parseSubscriptions
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Where importing subscriptions stands. */
enum class ImportState { IDLE, IMPORTING, FAILED }

class SettingsViewModel(application: Application) : AndroidViewModel(application) {

    private val subscriptions = Subscriptions(application)

    /** How many channels are imported, or null until that is read. */
    val subscriptionCount: StateFlow<Int?> = subscriptions.channels
        .map { it.size }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)

    private val _importState = MutableStateFlow(ImportState.IDLE)
    val importState: StateFlow<ImportState> = _importState.asStateFlow()

    /** Reads the subscriptions in the file at [uri] and puts them in place of the imported ones. */
    fun importSubscriptions(uri: Uri) {
        if (_importState.value == ImportState.IMPORTING) return
        _importState.value = ImportState.IMPORTING
        viewModelScope.launch {
            _importState.value = try {
                subscriptions.replace(read(uri))
                ImportState.IDLE
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't import subscriptions from $uri", e)
                ImportState.FAILED
            }
        }
    }

    private suspend fun read(uri: Uri): List<Subscription> = withContext(Dispatchers.IO) {
        val resolver = getApplication<Application>().contentResolver
        val name = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) cursor.getString(0) else null
        }
        val stream = checkNotNull(resolver.openInputStream(uri)) { "Couldn't open $uri" }
        stream.use { parseSubscriptions(it, resolver.getType(uri), name) }
    }

    private companion object {
        const val TAG = "SettingsViewModel"
    }
}
