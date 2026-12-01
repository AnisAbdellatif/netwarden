package me.anisabdellatif.netwarden.vpn

import android.content.Context
import androidx.core.content.edit

object VpnPrefs {
    private const val PREFS_NAME = "vpn"
    private const val KEY_WANTED = "wanted"
    private const val KEY_STARTED_AT = "started_at"
    private const val KEY_LAST_ERROR_TEXT = "last_error_text"
    private const val KEY_LAST_ERROR_AT = "last_error_at"

    fun isWanted(ctx: Context): Boolean =
        ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .getBoolean(KEY_WANTED, false)

    fun setWanted(ctx: Context, wanted: Boolean) {
        ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).edit {
            putBoolean(KEY_WANTED, wanted)
        }
    }

    fun startedAt(ctx: Context): Long? {
        val prefs = ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        return if (prefs.contains(KEY_STARTED_AT)) prefs.getLong(KEY_STARTED_AT, 0L) else null
    }

    fun setStartedAt(ctx: Context, startedAt: Long?) {
        ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).edit {
            if (startedAt != null) putLong(KEY_STARTED_AT, startedAt) else remove(KEY_STARTED_AT)
        }
    }

    fun lastErrorText(ctx: Context): String? =
        ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).getString(KEY_LAST_ERROR_TEXT, null)

    fun lastErrorAt(ctx: Context): Long? {
        val prefs = ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        return if (prefs.contains(KEY_LAST_ERROR_AT)) prefs.getLong(KEY_LAST_ERROR_AT, 0L) else null
    }

    fun lastErrorAt(ctx: Context, errorText: String): Long? {
        val prefs = ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val text = prefs.getString(KEY_LAST_ERROR_TEXT, null)
        return if (text == errorText && prefs.contains(KEY_LAST_ERROR_AT)) {
            prefs.getLong(KEY_LAST_ERROR_AT, 0L)
        } else {
            null
        }
    }

    fun recordError(ctx: Context, errorText: String, at: Long) {
        ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).edit {
            putString(KEY_LAST_ERROR_TEXT, errorText)
            putLong(KEY_LAST_ERROR_AT, at)
        }
    }

    fun clearError(ctx: Context) {
        ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).edit {
            remove(KEY_LAST_ERROR_TEXT)
            remove(KEY_LAST_ERROR_AT)
        }
    }
}
