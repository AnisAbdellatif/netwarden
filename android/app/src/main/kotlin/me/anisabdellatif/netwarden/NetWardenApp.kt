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
            "NetWarden VPN",
            NotificationManager.IMPORTANCE_LOW
        ).apply {
            description = "Ongoing NetWarden VPN service status"
        }
        val notificationManager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        notificationManager.createNotificationChannel(channel)

        core = NetCore(filesDir.absolutePath, AndroidShim(this))
        settings = SettingsStore(this)
    }

    companion object {
        const val NOTIFICATION_CHANNEL_VPN = "vpn"
    }
}
