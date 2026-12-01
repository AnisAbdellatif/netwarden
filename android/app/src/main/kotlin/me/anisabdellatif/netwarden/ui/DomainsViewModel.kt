package me.anisabdellatif.netwarden.ui

import androidx.annotation.StringRes
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.rules.HostListDownloader
import uniffi.netandroid.DomainRule
import uniffi.netandroid.HostList
import uniffi.netandroid.NetCore

class DomainsViewModel(private val core: NetCore) : ViewModel() {
    data class State(
        val rules: List<DomainRule> = emptyList(),
        val lists: List<HostList> = emptyList(),
        val downloading: Set<String> = emptySet(),
        @param:StringRes val error: Int? = null
    )

    private val mutableState = MutableStateFlow(State())
    val state = mutableState.asStateFlow()

    init {
        viewModelScope.launch {
            reload()
            val now = System.currentTimeMillis() / 1000
            state.value.lists.filter { it.enabled && now - it.updatedUnix.toLong() > 7 * 86400 }
                .forEach { download(it.url, it.name) }
        }
    }

    private suspend fun reload() {
        val (rules, lists) = withContext(Dispatchers.IO) { core.domainRules() to core.hostLists() }
        mutableState.update { it.copy(rules = rules, lists = lists) }
    }

    suspend fun recentHosts(key: String) = withContext(Dispatchers.IO) { core.recentHosts(key) }
    suspend fun exportConfig(): String = withContext(Dispatchers.IO) { core.exportConfig() }

    /** Replaces all rules, then re-downloads the enabled host lists (backups hold URLs only). */
    suspend fun importConfig(json: String): Boolean {
        try {
            withContext(Dispatchers.IO) { core.importConfig(json) }
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            return false
        }
        reload()
        state.value.lists.filter { it.enabled }.forEach { download(it.url, it.name) }
        return true
    }

    suspend fun dnsStats() = withContext(Dispatchers.IO) { core.dnsStats() }

    private fun change(@StringRes error: Int = R.string.domains_save_failed, action: () -> Unit) {
        viewModelScope.launch {
            mutableState.update { it.copy(error = null) }
            try {
                withContext(Dispatchers.IO) { action() }
                reload()
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                mutableState.update { it.copy(error = error) }
            }
        }
    }

    fun block(pattern: String, key: String?) = change(R.string.domains_invalid_or_save_failed) {
        core.addDomainRule(pattern, key)
    }
    fun unblock(pattern: String, key: String?) = change { core.removeDomainRule(pattern, key) }
    fun setListEnabled(url: String, enabled: Boolean) = change { core.setHostListEnabled(url, enabled) }
    fun removeList(url: String) = change { core.removeHostList(url) }

    fun download(url: String, name: String = url) {
        if (url in state.value.downloading) return
        mutableState.update { it.copy(error = null, downloading = it.downloading + url) }
        viewModelScope.launch {
            try {
                val hosts = HostListDownloader.download(url)
                withContext(Dispatchers.IO) { core.setHostList(url, name, hosts) }
                reload()
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                mutableState.update { it.copy(error = R.string.domains_download_failed) }
            } finally {
                mutableState.update { it.copy(downloading = it.downloading - url) }
            }
        }
    }
}
