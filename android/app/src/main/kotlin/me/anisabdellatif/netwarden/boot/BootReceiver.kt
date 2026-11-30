package me.anisabdellatif.netwarden.boot

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.net.VpnService
import me.anisabdellatif.netwarden.NetWardenApp
import me.anisabdellatif.netwarden.vpn.NetWardenVpnService
import me.anisabdellatif.netwarden.vpn.VpnPrefs

class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent?) {
        val action = intent?.action
        if (action != Intent.ACTION_BOOT_COMPLETED && action != Intent.ACTION_MY_PACKAGE_REPLACED) {
            return
        }
        val app = context.applicationContext as? NetWardenApp
        val startOnBoot = app?.settings?.settings?.value?.startOnBoot ?: true
        if (startOnBoot && VpnPrefs.isWanted(context) && VpnService.prepare(context) == null) {
            NetWardenVpnService.start(context)
        }
    }
}
