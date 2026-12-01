package me.anisabdellatif.netwarden

import android.app.Application
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import me.anisabdellatif.netwarden.ui.SettingsStore
import uniffi.netandroid.NetCore

class NetWardenApp : Application() {
    lateinit var core: NetCore
    lateinit var settings: SettingsStore

    override fun onCreate() {
        super.onCreate()
        val channel = NotificationChannel(
            NOTIFICATION_CHANNEL_VPN,
            getString(R.string.notification_channel_name),
            NotificationManager.IMPORTANCE_LOW
        ).apply {
            description = getString(R.string.notification_channel_description)
        }
        val notificationManager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        notificationManager.createNotificationChannel(channel)
        notificationManager.createNotificationChannel(NotificationChannel(
            NOTIFICATION_CHANNEL_ALERTS,
            getString(R.string.notification_channel_alerts),
            NotificationManager.IMPORTANCE_DEFAULT
        ))

        core = NetCore(filesDir.absolutePath, AndroidShim(this))
        settings = SettingsStore(this)
    }

    companion object {
        const val NOTIFICATION_CHANNEL_ALERTS = "alerts"
        const val NOTIFICATION_CHANNEL_VPN = "vpn"
    }
}
