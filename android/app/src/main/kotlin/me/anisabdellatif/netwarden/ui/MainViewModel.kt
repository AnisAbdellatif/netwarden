package me.anisabdellatif.netwarden.ui

import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider.AndroidViewModelFactory.Companion.APPLICATION_KEY
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import me.anisabdellatif.netwarden.NetWardenApp
import uniffi.netandroid.Direction
import uniffi.netandroid.NetCore
import uniffi.netandroid.Snapshot

class MainViewModel(private val core: NetCore) : ViewModel() {
    val state: StateFlow<Snapshot?> = flow {
        while (true) {
            emit(withContext(Dispatchers.Default) { core.snapshot() })
            delay(1000)
        }
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)

    fun setBlocked(key: String, blocked: Boolean) {
        viewModelScope.launch(Dispatchers.Default) {
            core.setBlocked(key, blocked)
        }
    }

    fun setLimit(key: String, dir: Direction, bytesPerSec: UInt?) {
        viewModelScope.launch(Dispatchers.Default) {
            core.setLimit(key, dir, bytesPerSec)
        }
    }

    fun setBlockerOn(on: Boolean) {
        viewModelScope.launch(Dispatchers.Default) {
            core.setBlockerOn(on)
        }
    }

    fun setLimiterOn(on: Boolean) {
        viewModelScope.launch(Dispatchers.Default) {
            core.setLimiterOn(on)
        }
    }

    fun resetTotals(key: String?) {
        viewModelScope.launch(Dispatchers.Default) {
            core.resetTotals(key)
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
