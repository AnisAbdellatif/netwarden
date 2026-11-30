package me.anisabdellatif.netwarden.ui

import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider.AndroidViewModelFactory.Companion.APPLICATION_KEY
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import me.anisabdellatif.netwarden.NetWardenApp
import uniffi.netandroid.Connection
import uniffi.netandroid.Direction
import uniffi.netandroid.NetCore
import uniffi.netandroid.RatePoint
import uniffi.netandroid.Snapshot

data class MainUiState(
    val snapshot: Snapshot? = null,
    val deviceHistory: List<RatePoint> = emptyList()
)

class MainViewModel(private val core: NetCore) : ViewModel() {
    private val refreshTrigger = Channel<Unit>(Channel.CONFLATED)

    private suspend fun fetchState(): MainUiState = withContext(Dispatchers.Default) {
        MainUiState(
            snapshot = core.snapshot(),
            deviceHistory = core.history(null)
        )
    }

    val state: StateFlow<MainUiState> = flow {
        while (true) {
            emit(fetchState())
            withTimeoutOrNull(1000) {
                refreshTrigger.receive()
            }
        }
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), MainUiState())

    fun refresh() {
        refreshTrigger.trySend(Unit)
    }

    suspend fun appHistory(key: String): List<RatePoint> = withContext(Dispatchers.Default) {
        core.history(key)
    }

    suspend fun connections(key: String): List<Connection> = withContext(Dispatchers.Default) {
        core.connections(key)
    }

    fun setBlocked(key: String, blocked: Boolean) {
        viewModelScope.launch(Dispatchers.Default) {
            core.setBlocked(key, blocked)
            refreshTrigger.trySend(Unit)
        }
    }

    fun setLimit(key: String, dir: Direction, bytesPerSec: UInt?) {
        viewModelScope.launch(Dispatchers.Default) {
            core.setLimit(key, dir, bytesPerSec)
            refreshTrigger.trySend(Unit)
        }
    }

    fun setBlockerOn(on: Boolean) {
        viewModelScope.launch(Dispatchers.Default) {
            core.setBlockerOn(on)
            refreshTrigger.trySend(Unit)
        }
    }

    fun setLimiterOn(on: Boolean) {
        viewModelScope.launch(Dispatchers.Default) {
            core.setLimiterOn(on)
            refreshTrigger.trySend(Unit)
        }
    }

    fun resetTotals(key: String?) {
        viewModelScope.launch(Dispatchers.Default) {
            core.resetTotals(key)
            refreshTrigger.trySend(Unit)
        }
    }

    companion object {
        val Factory = viewModelFactory {
            initializer {
                MainViewModel((this[APPLICATION_KEY] as NetWardenApp).core)
            }
        }
    }
}
