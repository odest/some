package dev.odest.some.ui.settings

import android.app.Application
import android.net.Uri
import android.util.Log
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.some.assistant.GeminiKey
import dev.odest.some.assistant.KeyCheckResult
import dev.odest.some.search.SearchHistory
import dev.odest.some.settings.AppSettings
import dev.odest.some.settings.AppUpdates
import dev.odest.some.settings.DefaultVideoQuality
import dev.odest.some.settings.KnownUpdates
import dev.odest.some.settings.NewVersion
import dev.odest.some.settings.ThemeMode
import dev.odest.some.youtube.FeedCache
import dev.odest.some.youtube.Subscription
import dev.odest.some.youtube.Subscriptions
import dev.odest.some.youtube.parseSubscriptions
import dev.odest.some.youtube.subscriptionsCsv
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Where importing subscriptions stands. */
enum class ImportState { IDLE, IMPORTING, FAILED }

/** Where checking the assistant's key stands; [SAVED] once it worked and was kept. */
enum class KeyCheckState { IDLE, CHECKING, SAVED, INVALID, OFFLINE, FAILED }

/** Where looking for a new version stands, once the user asked for it. */
enum class UpdateLookState { IDLE, LOOKING, FAILED }

class SettingsViewModel(application: Application) : AndroidViewModel(application) {

    private val settings = AppSettings(application)
    private val subscriptions = Subscriptions(application)
    private val searchHistory = SearchHistory(application)
    private val feedCache = FeedCache(application)
    private val updates = AppUpdates(application)

    /** The theme, or null until it is read. */
    val themeMode: StateFlow<ThemeMode?> = settings.themeMode.stateInScope()

    /** The quality videos start in, or null until it is read. */
    val videoQuality: StateFlow<DefaultVideoQuality?> = settings.videoQuality.stateInScope()

    /** Whether a video's quality is asked for before it is downloaded, or null until it is read. */
    val asksDownloadQuality: StateFlow<Boolean?> = settings.asksDownloadQuality.stateInScope()

    /** How many lines a downloaded video has at most, or null until it is read. */
    val downloadQuality: StateFlow<Int?> = settings.downloadQuality.stateInScope()

    /** Whether videos skip what SponsorBlock marks, or null until it is read. */
    val skipSponsors: StateFlow<Boolean?> = settings.skipSponsors.stateInScope()

    /** How many channels are subscribed to, or null until that is read. */
    val subscriptionCount: StateFlow<Int?> = subscriptions.channels.map { it.size }.stateInScope()

    /** How many searches the history holds, or null until that is read. */
    val searchHistoryCount: StateFlow<Int?> = searchHistory.entries.map { it.size }.stateInScope()

    /** The version of this app. */
    val version: String = updates.version

    /** What is known of newer versions, or null until it is read. */
    val knownUpdates: StateFlow<KnownUpdates?> = updates.known.stateInScope()

    /** The new version to tell of on top, if there is one. */
    val updateNews: StateFlow<NewVersion?> = updates.news.stateInScope()

    /** Whether the app looks for new versions by itself, or null until it is read. */
    val announcesUpdates: StateFlow<Boolean?> = settings.announcesUpdates.stateInScope()

    private val _updateLook = MutableStateFlow(UpdateLookState.IDLE)
    val updateLook: StateFlow<UpdateLookState> = _updateLook.asStateFlow()

    private val _importState = MutableStateFlow(ImportState.IDLE)
    val importState: StateFlow<ImportState> = _importState.asStateFlow()

    private val _exportResults = MutableSharedFlow<Boolean>(extraBufferCapacity = 1)

    /** Emits whether each export succeeded. */
    val exportResults: SharedFlow<Boolean> = _exportResults.asSharedFlow()

    fun setThemeMode(mode: ThemeMode) {
        viewModelScope.launch { settings.setThemeMode(mode) }
    }

    fun setAsksDownloadQuality(ask: Boolean) {
        viewModelScope.launch { settings.setAsksDownloadQuality(ask) }
    }

    fun setDownloadQuality(lines: Int) {
        viewModelScope.launch { settings.setDownloadQuality(lines) }
    }

    fun setVideoQuality(quality: DefaultVideoQuality) {
        viewModelScope.launch { settings.setVideoQuality(quality) }
    }

    fun setSkipSponsors(skip: Boolean) {
        viewModelScope.launch { settings.setSkipSponsors(skip) }
    }

    fun setAnnouncesUpdates(announce: Boolean) {
        viewModelScope.launch {
            settings.setAnnouncesUpdates(announce)
            updates.lookIfDue()
        }
    }

    fun lookForUpdate() {
        if (_updateLook.value == UpdateLookState.LOOKING) return
        _updateLook.value = UpdateLookState.LOOKING
        viewModelScope.launch {
            _updateLook.value = if (updates.look(pressed = true)) UpdateLookState.IDLE else UpdateLookState.FAILED
        }
    }

    fun closeUpdateNews(version: NewVersion) {
        viewModelScope.launch { updates.close(version) }
    }

    /** Whether the assistant is on, or null until it is read. */
    val assistantOn: StateFlow<Boolean?> = settings.assistantKey.map { it != null }.stateInScope()

    private val _keyCheck = MutableStateFlow(KeyCheckState.IDLE)

    /** Where checking the key given to turn the assistant on stands. */
    val keyCheck: StateFlow<KeyCheckState> = _keyCheck.asStateFlow()

    private var keyCheckJob: Job? = null

    /** Checks [key] with Gemini and, if it works, keeps it, which turns the assistant on. */
    fun turnOnAssistant(key: String) {
        if (_keyCheck.value == KeyCheckState.CHECKING) return
        _keyCheck.value = KeyCheckState.CHECKING
        keyCheckJob = viewModelScope.launch {
            _keyCheck.value = when (GeminiKey.check(key)) {
                KeyCheckResult.VALID -> {
                    settings.setAssistantKey(key)
                    KeyCheckState.SAVED
                }
                KeyCheckResult.INVALID -> KeyCheckState.INVALID
                KeyCheckResult.OFFLINE -> KeyCheckState.OFFLINE
                KeyCheckResult.FAILED -> KeyCheckState.FAILED
            }
        }
    }

    /** Stops a check under way and forgets how the last one went, as when the sheet closes or the key is edited. */
    fun resetKeyCheck() {
        keyCheckJob?.cancel()
        keyCheckJob = null
        _keyCheck.value = KeyCheckState.IDLE
    }

    /** Removes the key, which turns the assistant off. */
    fun turnOffAssistant() {
        viewModelScope.launch { settings.setAssistantKey(null) }
    }

    /**
     * Reads the subscriptions in the file at [uri] and adds the channels not yet subscribed to,
     * keeping the ones subscribed to in Some.
     */
    fun importSubscriptions(uri: Uri) {
        if (_importState.value == ImportState.IMPORTING) return
        _importState.value = ImportState.IMPORTING
        viewModelScope.launch {
            _importState.value = try {
                subscriptions.merge(read(uri))
                ImportState.IDLE
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't import subscriptions from $uri", e)
                ImportState.FAILED
            }
        }
    }

    /** Writes the subscriptions to the file at [uri] as YouTube's `subscriptions.csv`. */
    fun exportSubscriptions(uri: Uri) {
        viewModelScope.launch {
            val exported = try {
                val csv = subscriptionsCsv(subscriptions.channels.first())
                withContext(Dispatchers.IO) {
                    val resolver = getApplication<Application>().contentResolver
                    checkNotNull(resolver.openOutputStream(uri, "wt")) { "Couldn't open $uri" }
                        .use { it.write(csv.toByteArray()) }
                }
                true
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't export subscriptions to $uri", e)
                false
            }
            _exportResults.tryEmit(exported)
        }
    }

    /** Drops every subscription and their saved videos; Home goes back to live streams. */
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
        val stream = checkNotNull(resolver.openInputStream(uri)) { "Couldn't open $uri" }
        stream.use(::parseSubscriptions)
    }

    private fun <T> Flow<T>.stateInScope(): StateFlow<T?> =
        stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)

    private companion object {
        const val TAG = "SettingsViewModel"
    }
}
