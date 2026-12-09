package dev.odest.some.ui.settings

import android.app.Application
import android.net.Uri
import android.provider.OpenableColumns
import android.util.Log
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.some.search.SearchHistory
import dev.odest.some.settings.AppSettings
import dev.odest.some.settings.DefaultVideoQuality
import dev.odest.some.settings.ThemeMode
import dev.odest.some.youtube.FeedCache
import dev.odest.some.youtube.Subscription
import dev.odest.some.youtube.Subscriptions
import dev.odest.some.youtube.parseSubscriptions
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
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

    private val settings = AppSettings(application)
    private val subscriptions = Subscriptions(application)
    private val searchHistory = SearchHistory(application)
    private val feedCache = FeedCache(application)

    /** The theme, or null until it is read. */
    val themeMode: StateFlow<ThemeMode?> = settings.themeMode.stateInScope()

    /** The quality videos start in, or null until it is read. */
    val videoQuality: StateFlow<DefaultVideoQuality?> = settings.videoQuality.stateInScope()

    /** Whether videos skip what SponsorBlock marks, or null until it is read. */
    val skipSponsors: StateFlow<Boolean?> = settings.skipSponsors.stateInScope()

    /** How many channels are imported, or null until that is read. */
    val subscriptionCount: StateFlow<Int?> = subscriptions.channels.map { it.size }.stateInScope()

    /** How many searches the history holds, or null until that is read. */
    val searchHistoryCount: StateFlow<Int?> = searchHistory.entries.map { it.size }.stateInScope()

    private val _importState = MutableStateFlow(ImportState.IDLE)
    val importState: StateFlow<ImportState> = _importState.asStateFlow()

    fun setThemeMode(mode: ThemeMode) {
        viewModelScope.launch { settings.setThemeMode(mode) }
    }

    fun setVideoQuality(quality: DefaultVideoQuality) {
        viewModelScope.launch { settings.setVideoQuality(quality) }
    }

    fun setSkipSponsors(skip: Boolean) {
        viewModelScope.launch { settings.setSkipSponsors(skip) }
    }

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

    /** Drops the imported subscriptions and their saved videos; Home goes back to live streams. */
    fun removeSubscriptions() {
        viewModelScope.launch {
            subscriptions.clear()
            feedCache.clear()
        }
    }

    fun clearSearchHistory() {
        viewModelScope.launch { searchHistory.clear() }
    }

    /** Drops the saved videos of the subscriptions, so Home fetches every channel again. */
    fun clearFeedCache() {
        viewModelScope.launch { feedCache.clear() }
    }

    private suspend fun read(uri: Uri): List<Subscription> = withContext(Dispatchers.IO) {
        val resolver = getApplication<Application>().contentResolver
        val name = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) cursor.getString(0) else null
        }
        val stream = checkNotNull(resolver.openInputStream(uri)) { "Couldn't open $uri" }
        stream.use { parseSubscriptions(it, resolver.getType(uri), name) }
    }

    private fun <T> Flow<T>.stateInScope(): StateFlow<T?> =
        stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)

    private companion object {
        const val TAG = "SettingsViewModel"
    }
}
