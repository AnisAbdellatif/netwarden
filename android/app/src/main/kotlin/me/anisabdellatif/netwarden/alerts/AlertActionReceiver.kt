package me.anisabdellatif.netwarden.alerts

import android.app.NotificationManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import me.anisabdellatif.netwarden.NetWardenApp

class AlertActionReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val key = intent.getStringExtra(EXTRA_KEY) ?: return
        val id = intent.getIntExtra(EXTRA_ID, 0)
        (context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager)
            .cancel(NewAppWatcher.NOTIFICATION_TAG, id)
        if (intent.action != ACTION_BLOCK) return
        val core = (context.applicationContext as? NetWardenApp)?.core ?: return
        val pending = goAsync()
        // setBlocked takes the engine lock; keep it off the main thread.
        Thread {
            try {
                core.setBlocked(key, true)
            } finally {
                pending.finish()
            }
        }.start()
    }

    companion object {
        const val ACTION_BLOCK = "me.anisabdellatif.netwarden.alerts.BLOCK"
        const val ACTION_ALLOW = "me.anisabdellatif.netwarden.alerts.ALLOW"
        const val EXTRA_KEY = "key"
        const val EXTRA_ID = "id"
    }
}
