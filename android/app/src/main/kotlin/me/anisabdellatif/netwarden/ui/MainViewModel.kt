package me.anisabdellatif.netwarden.ui

import android.os.SystemClock
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider.AndroidViewModelFactory.Companion.APPLICATION_KEY
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import me.anisabdellatif.netwarden.NetWardenApp
import me.anisabdellatif.netwarden.stats.UsageRow
import uniffi.netandroid.AppRow
import uniffi.netandroid.Connection
import uniffi.netandroid.Direction
import uniffi.netandroid.NetCoreInterface
import uniffi.netandroid.RatePoint
import uniffi.netandroid.RuleRow
import uniffi.netandroid.Snapshot

enum class AppSort { Rate, Total, Name }

data class MainUiState(
    val snapshot: Snapshot? = null,
    val deviceHistory: List<RatePoint> = emptyList(),
    val settings: AppSettings = AppSettings(),
    val query: String = "",
    val sort: AppSort = AppSort.Rate,
    val visibleApps: List<AppRow> = emptyList(),
    val rules: List<RuleRow> = emptyList(),
    val hasUsageAccess: Boolean = false,
    val usage: List<UsageRow> = emptyList(),
    val vpnStartedAt: Long? = null,
    val lastErrorAt: Long? = null,
    val lastErrorText: String? = null,
    val todayBytes: Map<String, Long> = emptyMap()
)

private data class PollData(
    val snapshot: Snapshot?,
    val deviceHistory: List<RatePoint>,
    val rules: List<RuleRow>,
    val hasUsageAccess: Boolean,
    val rawUsage: List<UsageRow>,
    val vpnStartedAt: Long?,
    val lastErrorAt: Long?,
    val lastErrorText: String?
)

class MainViewModel(
    private val core: NetCoreInterface,
    private val settings: SettingsRepository,
    private val device: DeviceInfo,
    private val dispatcher: CoroutineDispatcher = Dispatchers.Default,
    private val clock: () -> Long = { SystemClock.elapsedRealtime() },
    private val wallClock: () -> Long = { System.currentTimeMillis() }
) : ViewModel() {
    private val refreshTrigger = Channel<Unit>(Channel.CONFLATED)
    private val queryFlow = MutableStateFlow("")
    private val sortFlow = MutableStateFlow(AppSort.Rate)

    @Volatile private var forceUsageRefresh = false
    private var lastUsageTime = -30_000L
    private var cachedUsage: List<UsageRow> = emptyList()

    private suspend fun fetchPollData(): PollData = withContext(dispatcher) {
        val snapshot = core.snapshot()
        val history = core.history(null)
        val rules = core.rules()
        val hasAccess = device.hasUsageAccess()
        val now = clock()

        if (hasAccess) {
            if (forceUsageRefresh || (now - lastUsageTime >= 30_000L)) {
                forceUsageRefresh = false
                lastUsageTime = now
                cachedUsage = withContext(dispatcher) {
                    device.usageToday()
                }
            }
        } else {
            cachedUsage = emptyList()
        }

        val errorText = snapshot.lastError ?: if (!snapshot.vpnRunning) device.lastErrorText() else null
        val errorAt = if (errorText != null) {
            val existingAt = device.lastErrorAt(errorText)
            if (existingAt != null) {
                existingAt
            } else {
                val stamp = wallClock()
                device.recordError(errorText, stamp)
                stamp
            }
        } else {
            null
        }

        val startedAt = if (snapshot.vpnRunning) device.vpnStartedAt() else null

        PollData(
            snapshot = snapshot,
            deviceHistory = history,
            rules = rules,
            hasUsageAccess = hasAccess,
            rawUsage = cachedUsage,
            vpnStartedAt = startedAt,
            lastErrorAt = errorAt,
            lastErrorText = errorText
        )
    }

    private val pollFlow = flow {
        while (true) {
            emit(fetchPollData())
            withTimeoutOrNull(1000) {
                refreshTrigger.receive()
            }
        }
    }

    val state: StateFlow<MainUiState> = combine(
        pollFlow,
        settings.settings,
        queryFlow,
        sortFlow
    ) { pollData, appSettings, query, sort ->
        val q = query.trim()
        val apps = pollData.snapshot?.apps.orEmpty()
        val filteredApps = apps.asSequence()
            .filter { app ->
                if (appSettings.hideSystem && device.isSystemApp(app.packageName)) {
                    false
                } else if (q.isNotEmpty()) {
                    app.name.contains(q, ignoreCase = true) ||
                        app.packageName.contains(q, ignoreCase = true)
                } else {
                    true
                }
            }
            .let { seq ->
                when (sort) {
                    AppSort.Rate -> seq.sortedWith(
                        compareByDescending<AppRow> { it.rateDown + it.rateUp }
                            .thenByDescending { it.totalDown + it.totalUp }
                    )
                    AppSort.Total -> seq.sortedByDescending { it.totalDown + it.totalUp }
                    AppSort.Name -> seq.sortedWith(compareBy(String.CASE_INSENSITIVE_ORDER) { it.name })
                }
            }
            .toList()

        val filteredUsage = if (pollData.snapshot?.vpnRunning == false && pollData.hasUsageAccess) {
            pollData.rawUsage.filter { row ->
                if (appSettings.hideSystem) {
                    val isSys = row.packageName == null || device.isSystemApp(row.packageName)
                    !isSys
                } else {
                    true
                }
            }
        } else {
            emptyList()
        }

        val todayBytes = if (pollData.hasUsageAccess) {
            val map = mutableMapOf<String, Long>()
            pollData.rawUsage.forEach { row ->
                if (row.packageName != null) {
                    map[row.packageName] = (map[row.packageName] ?: 0L) + (row.rxBytes + row.txBytes)
                }
            }
            map
        } else {
            emptyMap()
        }

        MainUiState(
            snapshot = pollData.snapshot,
            deviceHistory = pollData.deviceHistory,
            settings = appSettings,
            query = query,
            sort = sort,
            visibleApps = filteredApps,
            rules = pollData.rules,
            hasUsageAccess = pollData.hasUsageAccess,
            usage = filteredUsage,
            vpnStartedAt = pollData.vpnStartedAt,
            lastErrorAt = pollData.lastErrorAt,
   lastErrorText = pollData.lastErrorText,
            todayBytes = todayBytes
        )
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), MainUiState(settings = settings.settings.value))

    fun setQuery(query: String) {
        queryFlow.value = query
    }

    fun setSort(sort: AppSort) {
        sortFlow.value = sort
    }

    fun setBits(bits: Boolean) {
        settings.setBits(bits)
    }

    fun setSiUnits(si: Boolean) {
        settings.setSiUnits(si)
    }

    fun setHideSystem(hide: Boolean) {
        settings.setHideSystem(hide)
    }

    fun setOnboarded(done: Boolean) {
        settings.setOnboarded(done)
    }

    fun setNewAppAlert(on: Boolean) {
        settings.setNewAppAlert(on)
    }

    fun setStartOnBoot(start: Boolean) {
        settings.setStartOnBoot(start)
    }

    fun refresh() {
        refreshTrigger.trySend(Unit)
    }

    fun refreshUsage() {
        forceUsageRefresh = true
        refreshTrigger.trySend(Unit)
    }

    suspend fun appHistory(key: String): List<RatePoint> = withContext(dispatcher) {
        core.history(key)
    }

    suspend fun connections(key: String): List<Connection> = withContext(dispatcher) {
        core.connections(key)
    }

    fun setBlocked(key: String, blocked: Boolean) {
        viewModelScope.launch(dispatcher) {
            core.setBlocked(key, blocked)
            refreshTrigger.trySend(Unit)
        }
    }

    fun setLimit(key: String, dir: Direction, bytesPerSec: UInt?) {
        viewModelScope.launch(dispatcher) {
            core.setLimit(key, dir, bytesPerSec)
            refreshTrigger.trySend(Unit)
        }
    }

    fun setBlockerOn(on: Boolean) {
        viewModelScope.launch(dispatcher) {
            core.setBlockerOn(on)
            refreshTrigger.trySend(Unit)
        }
    }

    fun setLimiterOn(on: Boolean) {
        viewModelScope.launch(dispatcher) {
            core.setLimiterOn(on)
            refreshTrigger.trySend(Unit)
        }
    }

    fun clearRules(key: String) {
        viewModelScope.launch(dispatcher) {
            core.clearRules(key)
            refreshTrigger.trySend(Unit)
        }
    }

    fun resetTotals(key: String?) {
        viewModelScope.launch(dispatcher) {
            core.resetTotals(key)
            refreshTrigger.trySend(Unit)
        }
    }

    companion object {
        val Factory = viewModelFactory {
            initializer {
                val app = this[APPLICATION_KEY] as NetWardenApp
                MainViewModel(app.core, app.settings, AndroidDeviceInfo(app))
            }
        }
    }
}
