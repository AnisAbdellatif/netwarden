package me.anisabdellatif.netwarden.boot

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.net.VpnService
import me.anisabdellatif.netwarden.vpn.NetWardenVpnService
import me.anisabdellatif.netwarden.vpn.VpnPrefs

class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent?) {
        val action = intent?.action
        if (action != Intent.ACTION_BOOT_COMPLETED && action != Intent.ACTION_MY_PACKAGE_REPLACED) {
            return
        }
        if (VpnPrefs.isWanted(context) && VpnService.prepare(context) == null) {
            NetWardenVpnService.start(context)
        }
    }
}
