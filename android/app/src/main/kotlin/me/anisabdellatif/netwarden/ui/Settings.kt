package me.anisabdellatif.netwarden.ui

import android.content.Context
import androidx.core.content.edit
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import uniffi.netandroid.setUnitsBits
import uniffi.netandroid.setUnitsSi

data class AppSettings(
    val bits: Boolean = false,
    val siUnits: Boolean = false,
    val hideSystem: Boolean = false,
    val onboarded: Boolean = false,
    val startOnBoot: Boolean = true,
    val newAppAlert: Boolean = true
)

interface SettingsRepository {
    val settings: StateFlow<AppSettings>
    fun setBits(bits: Boolean)
    fun setSiUnits(si: Boolean)
    fun setHideSystem(hide: Boolean)
    fun setOnboarded(done: Boolean)
    fun setStartOnBoot(start: Boolean)
    fun setNewAppAlert(on: Boolean)
}

class SettingsStore(context: Context) : SettingsRepository {
    private val prefs = context.getSharedPreferences("settings", Context.MODE_PRIVATE)

    private val _settings = MutableStateFlow(
        AppSettings(
            bits = prefs.getBoolean(KEY_BITS, false),
            siUnits = prefs.getBoolean(KEY_SI_UNITS, false),
            hideSystem = prefs.getBoolean(KEY_HIDE_SYSTEM, false),
            onboarded = prefs.getBoolean(KEY_ONBOARDED, false),
            startOnBoot = prefs.getBoolean(KEY_START_ON_BOOT, true),
            newAppAlert = prefs.getBoolean(KEY_NEW_APP_ALERT, true)
        )
    )
    override val settings: StateFlow<AppSettings> = _settings.asStateFlow()

    init {
        setUnitsBits(_settings.value.bits)
        setUnitsSi(_settings.value.siUnits)
    }

    override fun setBits(bits: Boolean) {
        prefs.edit { putBoolean(KEY_BITS, bits) }
        setUnitsBits(bits)
        _settings.update { it.copy(bits = bits) }
    }

    override fun setSiUnits(si: Boolean) {
        prefs.edit { putBoolean(KEY_SI_UNITS, si) }
        setUnitsSi(si)
        _settings.update { it.copy(siUnits = si) }
    }

    override fun setHideSystem(hide: Boolean) {
        prefs.edit { putBoolean(KEY_HIDE_SYSTEM, hide) }
        _settings.update { it.copy(hideSystem = hide) }
    }

    override fun setOnboarded(done: Boolean) {
        prefs.edit { putBoolean(KEY_ONBOARDED, done) }
        _settings.update { it.copy(onboarded = done) }
    }

    override fun setStartOnBoot(start: Boolean) {
        prefs.edit { putBoolean(KEY_START_ON_BOOT, start) }
        _settings.update { it.copy(startOnBoot = start) }
    }

    override fun setNewAppAlert(on: Boolean) {
        prefs.edit { putBoolean(KEY_NEW_APP_ALERT, on) }
        _settings.update { it.copy(newAppAlert = on) }
    }

    private companion object {
        const val KEY_BITS = "bits"
        const val KEY_SI_UNITS = "si_units"
        const val KEY_HIDE_SYSTEM = "hide_system"
        const val KEY_ONBOARDED = "onboarded"
        const val KEY_START_ON_BOOT = "start_on_boot"
        const val KEY_NEW_APP_ALERT = "new_app_alert"
    }
}
