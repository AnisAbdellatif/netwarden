package me.anisabdellatif.netwarden.ui

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import me.anisabdellatif.netwarden.stats.UsageRow
import uniffi.netandroid.AppRow
import uniffi.netandroid.BudgetStatus
import uniffi.netandroid.CondAction
import uniffi.netandroid.CondRule
import uniffi.netandroid.Connection
import uniffi.netandroid.DayUsage
import uniffi.netandroid.DeviceContext
import uniffi.netandroid.DnsStats
import uniffi.netandroid.DomainRule
import uniffi.netandroid.HostList
import uniffi.netandroid.HostSeen
import uniffi.netandroid.Direction
import uniffi.netandroid.Feature
import uniffi.netandroid.NetCoreInterface
import uniffi.netandroid.RatePoint
import uniffi.netandroid.RuleRow
import uniffi.netandroid.Snapshot
import uniffi.netandroid.Trigger

class FakeNetCore(
    var currentSnapshot: Snapshot = createSnapshot(),
    var rulesList: List<RuleRow> = emptyList(),
    var histories: MutableMap<String?, List<RatePoint>> = mutableMapOf(),
    var connectionsMap: MutableMap<String, List<Connection>> = mutableMapOf()
) : NetCoreInterface {
    data class SetBlockedCall(val key: String, val blocked: Boolean)
    data class SetLimitCall(val key: String, val dir: Direction, val bytesPerSec: UInt?)

    val setBlockedCalls = mutableListOf<SetBlockedCall>()
    val setLimitCalls = mutableListOf<SetLimitCall>()
    val clearRulesCalls = mutableListOf<String>()
    val setBlockerOnCalls = mutableListOf<Boolean>()
    val setLimiterOnCalls = mutableListOf<Boolean>()
    val resetTotalsCalls = mutableListOf<String?>()
    val startVpnCalls = mutableListOf<Int>()
    var stopVpnCalls = 0
    var saveCalls = 0

    override fun setContext(ctx: DeviceContext) = Unit
    override fun condRules(key: String?): List<CondRule> = emptyList()
    override fun addCondRule(key: String, action: CondAction, trigger: Trigger): ULong = 0uL
    override fun setCondRuleEnabled(id: ULong, enabled: Boolean) = Unit
    override fun removeCondRule(id: ULong) = Unit
    override fun activeCondRuleIds(): List<ULong> = emptyList()
    override fun dailyUsage(key: String?, days: UInt): List<DayUsage> = emptyList()
    override fun budgetStatus(): List<BudgetStatus> = emptyList()
    override fun addDomainRule(pattern: String, key: String?) = Unit
    override fun dnsStats() = DnsStats(0uL, 0uL)
    override fun domainRules() = emptyList<DomainRule>()
    override fun hostLists() = emptyList<HostList>()
    override fun recentHosts(key: String) = emptyList<HostSeen>()
    override fun removeDomainRule(pattern: String, key: String?) = Unit
    override fun removeHostList(url: String) = Unit
    override fun setHostList(url: String, name: String, domains: List<String>) = Unit
    override fun setHostListEnabled(url: String, enabled: Boolean) = Unit
    override fun setUpstreamDns(servers: List<String>) = Unit
    var exported = ""
    override fun exportConfig(): String = exported
    val importCalls = mutableListOf<String>()
    override fun importConfig(json: String) {
        importCalls.add(json)
    }

    override fun snapshot(): Snapshot = currentSnapshot

    override fun rules(): List<RuleRow> = rulesList

    override fun history(key: String?): List<RatePoint> = histories[key].orEmpty()

    override fun connections(key: String): List<Connection> = connectionsMap[key].orEmpty()

    override fun setBlocked(key: String, blocked: Boolean) {
        setBlockedCalls.add(SetBlockedCall(key, blocked))
        currentSnapshot = currentSnapshot.copy(
            apps = currentSnapshot.apps.map {
                if (it.key == key) it.copy(blocked = blocked) else it
            }
        )
    }

    override fun setLimit(key: String, dir: Direction, bytesPerSec: UInt?) {
        setLimitCalls.add(SetLimitCall(key, dir, bytesPerSec))
        currentSnapshot = currentSnapshot.copy(
            apps = currentSnapshot.apps.map {
                if (it.key == key) {
                    when (dir) {
                        Direction.DOWN -> it.copy(limitDown = bytesPerSec)
                        Direction.UP -> it.copy(limitUp = bytesPerSec)
                        Direction.BOTH -> it.copy(limitDown = bytesPerSec, limitUp = bytesPerSec)
                    }
                } else it
            }
        )
    }

    override fun setBlockerOn(on: Boolean) {
        setBlockerOnCalls.add(on)
        currentSnapshot = currentSnapshot.copy(blockerOn = on)
    }

    override fun setLimiterOn(on: Boolean) {
        setLimiterOnCalls.add(on)
        currentSnapshot = currentSnapshot.copy(limiterOn = on)
    }

    override fun clearRules(key: String) {
        clearRulesCalls.add(key)
        currentSnapshot = currentSnapshot.copy(
            apps = currentSnapshot.apps.map {
                if (it.key == key) it.copy(blocked = false, limitDown = null, limitUp = null, condRules = 0u, condBlocking = false) else it
            }
        )
        rulesList = rulesList.filter { it.key != key }
    }

    override fun resetTotals(key: String?) {
        resetTotalsCalls.add(key)
        currentSnapshot = currentSnapshot.copy(
            apps = currentSnapshot.apps.map {
                if (key == null || it.key == key) it.copy(totalDown = 0uL, totalUp = 0uL) else it
            }
        )
    }

    override fun save() {
        saveCalls++
    }

    override fun startVpn(fd: Int) {
        startVpnCalls.add(fd)
        currentSnapshot = currentSnapshot.copy(vpnRunning = true)
    }

    override fun stopVpn() {
        stopVpnCalls++
        currentSnapshot = currentSnapshot.copy(vpnRunning = false)
    }

    companion object {
        fun createSnapshot(
            apps: List<AppRow> = emptyList(),
            vpnRunning: Boolean = false,
            blockerOn: Boolean = false,
            limiterOn: Boolean = false
        ) = Snapshot(
            apps = apps,
            rateDown = 0.0,
            rateUp = 0.0,
            vpnRunning = vpnRunning,
            monitor = Feature.Idle,
            firewall = Feature.Idle,
            limiter = Feature.Idle,
            blockerOn = blockerOn,
            limiterOn = limiterOn,
            lastError = null,
            internetDown = 0.0,
            internetUp = 0.0,
            localDown = 0.0,
            localUp = 0.0
        )
    }
}

class FakeSettings(
    initial: AppSettings = AppSettings()
) : SettingsRepository {
    private val _settings = MutableStateFlow(initial)
    override val settings: StateFlow<AppSettings> = _settings

    override fun setBits(bits: Boolean) {
        _settings.update { it.copy(bits = bits) }
    }

    override fun setSiUnits(si: Boolean) {
        _settings.update { it.copy(siUnits = si) }
    }

    override fun setHideSystem(hide: Boolean) {
        _settings.update { it.copy(hideSystem = hide) }
    }

    override fun setOnboarded(done: Boolean) {
        _settings.update { it.copy(onboarded = done) }
    }

    override fun setStartOnBoot(start: Boolean) {
        _settings.update { it.copy(startOnBoot = start) }
    }

    override fun setNewAppAlert(on: Boolean) {
        _settings.update { it.copy(newAppAlert = on) }
    }
}

class FakeDeviceInfo(
    var systemPackages: Set<String> = emptySet(),
    var usageAccessGranted: Boolean = false,
    var usageRows: List<UsageRow> = emptyList(),
    var vpnStartedAtTime: Long? = null,
    var recordedErrorText: String? = null,
    var recordedErrorAt: Long? = null
) : DeviceInfo {
    override fun isSystemApp(packageName: String): Boolean {
        if (packageName == "system" || packageName.startsWith("uid:")) {
            return true
        }
        return systemPackages.contains(packageName)
    }

    override fun hasUsageAccess(): Boolean = usageAccessGranted

    override fun usageToday(): List<UsageRow> = usageRows

    override fun vpnStartedAt(): Long? = vpnStartedAtTime

    override fun lastErrorText(): String? = recordedErrorText

    override fun lastErrorAt(errorText: String): Long? =
        if (recordedErrorText == errorText) recordedErrorAt else null

    override fun recordError(errorText: String, at: Long) {
        recordedErrorText = errorText
        recordedErrorAt = at
    }
}
