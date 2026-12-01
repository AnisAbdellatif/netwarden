package me.anisabdellatif.netwarden.ui

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.netandroid.BudgetStatus
import uniffi.netandroid.CondAction
import uniffi.netandroid.CondRule
import uniffi.netandroid.NetCoreInterface
import uniffi.netandroid.Trigger

class ConditionsViewModel internal constructor(private val core: NetCoreInterface) : ViewModel() {
    data class State(
        val rules: List<CondRule> = emptyList(),
        val active: Set<ULong> = emptySet(),
        val budgets: Map<ULong, BudgetStatus> = emptyMap()
    )

    private val mutableState = MutableStateFlow(State())
    val state = mutableState.asStateFlow()

    suspend fun refresh(key: String) {
        val next = withContext(Dispatchers.IO) {
            State(core.condRules(key), core.activeCondRuleIds().toSet(), core.budgetStatus().associateBy { it.ruleId })
        }
        mutableState.value = next
    }

    private fun change(key: String, action: () -> Unit) {
        viewModelScope.launch {
            withContext(Dispatchers.IO) { action() }
            refresh(key)
        }
    }

    fun add(key: String, action: CondAction, trigger: Trigger) = change(key) { core.addCondRule(key, action, trigger) }
    fun setEnabled(key: String, id: ULong, enabled: Boolean) = change(key) { core.setCondRuleEnabled(id, enabled) }
    fun remove(key: String, id: ULong) = change(key) { core.removeCondRule(id) }
}
