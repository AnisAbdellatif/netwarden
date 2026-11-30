package me.anisabdellatif.netwarden.vpn

import android.content.Context
import androidx.core.content.edit

object VpnPrefs {
    private const val PREFS_NAME = "vpn"
    private const val KEY_WANTED = "wanted"

    fun isWanted(ctx: Context): Boolean =
        ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .getBoolean(KEY_WANTED, false)

    fun setWanted(ctx: Context, wanted: Boolean) {
        ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).edit {
            putBoolean(KEY_WANTED, wanted)
        }
    }
}
