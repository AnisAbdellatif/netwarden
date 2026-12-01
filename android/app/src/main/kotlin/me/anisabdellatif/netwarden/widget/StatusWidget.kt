package me.anisabdellatif.netwarden.widget

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.VpnService
import android.widget.RemoteViews
import me.anisabdellatif.netwarden.NetWardenApp
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.ui.MainActivity
import me.anisabdellatif.netwarden.vpn.NetWardenVpnService
import uniffi.netandroid.formatRate

class StatusWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        val snapshot = (context.applicationContext as? NetWardenApp)?.core?.snapshot()
        ids.forEach { manager.updateAppWidget(it, build(context, snapshot?.vpnRunning == true, snapshot?.rateDown ?: 0.0)) }
    }

    override fun onReceive(context: Context, intent: Intent) {
        super.onReceive(context, intent)
        if (intent.action != ACTION_TOGGLE) return
        // Same logic as VpnTileService.onClick; consent is requested by MainActivity.
        val running = (context.applicationContext as? NetWardenApp)?.core?.snapshot()?.vpnRunning == true
        when {
            running -> NetWardenVpnService.stop(context)
            VpnService.prepare(context) == null -> NetWardenVpnService.start(context)
            else -> context.startActivity(
                Intent(context, MainActivity::class.java).apply {
                    action = MainActivity.ACTION_START_VPN
                    flags = Intent.FLAG_ACTIVITY_NEW_TASK
                }
            )
        }
    }

    companion object {
        private const val ACTION_TOGGLE = "me.anisabdellatif.netwarden.widget.TOGGLE"

        private fun ids(context: Context): IntArray =
            AppWidgetManager.getInstance(context).getAppWidgetIds(ComponentName(context, StatusWidget::class.java))

        /** True when at least one widget is placed; lets callers skip work. */
        fun hasWidgets(context: Context) = ids(context).isNotEmpty()

        fun update(context: Context, running: Boolean, rateDown: Double) {
            val ids = ids(context)
            if (ids.isEmpty()) return
            val views = build(context, running, rateDown)
            AppWidgetManager.getInstance(context).updateAppWidget(ids, views)
        }

        private fun build(context: Context, running: Boolean, rateDown: Double): RemoteViews {
            val flags = PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
            return RemoteViews(context.packageName, R.layout.widget_status).apply {
                setTextViewText(
                    R.id.widget_status,
                    context.getString(if (running) R.string.tile_subtitle_on else R.string.tile_subtitle_off, formatRate(rateDown))
                )
                val label = context.getString(if (running) R.string.cd_stop_monitoring else R.string.cd_start_monitoring)
                setContentDescription(R.id.widget_toggle, label)
                setInt(R.id.widget_toggle, "setImageAlpha", if (running) 255 else 140)
                setOnClickPendingIntent(
                    R.id.widget_toggle,
                    PendingIntent.getBroadcast(
                        context, 0,
                        Intent(context, StatusWidget::class.java).apply { action = ACTION_TOGGLE },
                        flags
                    )
                )
                setOnClickPendingIntent(
                    R.id.widget_root,
                    PendingIntent.getActivity(context, 1, Intent(context, MainActivity::class.java), flags)
                )
            }
        }
    }
}
