package me.anisabdellatif.netwarden.vpn

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.VpnService
import android.os.ParcelFileDescriptor
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import me.anisabdellatif.netwarden.NetWardenApp
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.ui.MainActivity
import java.net.Inet6Address

class NetWardenVpnService : VpnService() {

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val action = intent?.action
        if (action == ACTION_STOP) {
            stopVpn()
            return START_NOT_STICKY
        }
        if (action == ACTION_START || action == null || action == SERVICE_INTERFACE) {
            startVpn()
        }
        return START_STICKY
    }

    private fun startVpn() {
        val notification = NotificationCompat.Builder(this, NetWardenApp.NOTIFICATION_CHANNEL_VPN)
            .setSmallIcon(R.drawable.ic_stat_vpn)
            .setContentTitle("NetWarden is monitoring traffic")
            .setContentIntent(
                PendingIntent.getActivity(
                    this,
                    0,
                    Intent(this, MainActivity::class.java).apply {
                        flags = Intent.FLAG_ACTIVITY_SINGLE_TOP
                    },
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
                )
            )
            .addAction(
                android.R.drawable.ic_menu_close_clear_cancel,
                "Stop",
                PendingIntent.getService(
                    this,
                    1,
                    Intent(this, NetWardenVpnService::class.java).apply {
                        action = ACTION_STOP
                    },
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
                )
            )
            .setOngoing(true)
            .build()

        ServiceCompat.startForeground(
            this,
            NOTIFICATION_ID,
            notification,
            ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
        )
        // A repeated START (UI tap, always-on restart) must not replace a running tunnel.
        if ((application as NetWardenApp).core.snapshot().vpnRunning) return

        val builder = Builder()
            .setSession("NetWarden")
            .addAddress("10.111.222.1", 30)
            .addRoute("0.0.0.0", 0)
            .setMtu(1500)
            .addDisallowedApplication(packageName)
            .setBlocking(false)

        var hasIpv6 = false
        try {
            builder.addAddress("fd00:6e77::1", 126)
            builder.addRoute("::", 0)
            hasIpv6 = true
        } catch (e: Exception) {
            Log.w(TAG, "IPv6 route setup failed, skipping IPv6", e)
        }

        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
        val activeNet = cm.activeNetwork
        val linkProps = activeNet?.let { cm.getLinkProperties(it) }
        val dnsServers = linkProps?.dnsServers.orEmpty()
        var dnsAdded = false
        for (dns in dnsServers) {
            if (dns is Inet6Address && !hasIpv6) {
                continue
            }
            try {
                builder.addDnsServer(dns)
                dnsAdded = true
            } catch (e: Exception) {
                Log.w(TAG, "Failed to add DNS $dns", e)
            }
        }
        if (!dnsAdded) {
            builder.addDnsServer("1.1.1.1")
        }

        val pfd: ParcelFileDescriptor? = builder.establish()
        if (pfd == null) {
            Log.e(TAG, "VpnService.Builder.establish() returned null")
            stopSelf()
            return
        }

        val core = (application as NetWardenApp).core
        try {
            core.startVpn(pfd.detachFd())
        } catch (e: Exception) {
            Log.e(TAG, "core.startVpn failed", e)
            stopVpn()
        }
    }

    private fun stopVpn() {
        val app = application as? NetWardenApp
        try {
            app?.core?.stopVpn()
        } catch (e: Exception) {
            Log.w(TAG, "core.stopVpn error", e)
        }
        try {
            app?.core?.save()
        } catch (e: Exception) {
            Log.w(TAG, "core.save error", e)
        }
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    override fun onRevoke() {
        stopVpn()
        super.onRevoke()
    }

    override fun onDestroy() {
        stopVpn()
        super.onDestroy()
    }

    companion object {
        private const val TAG = "NetWardenVpn"
        const val ACTION_START = "me.anisabdellatif.netwarden.vpn.START"
        const val ACTION_STOP = "me.anisabdellatif.netwarden.vpn.STOP"
        private const val NOTIFICATION_ID = 1

        fun start(context: Context) {
            val intent = Intent(context, NetWardenVpnService::class.java).apply {
                action = ACTION_START
            }
            ContextCompat.startForegroundService(context, intent)
        }

        fun stop(context: Context) {
            val intent = Intent(context, NetWardenVpnService::class.java).apply {
                action = ACTION_STOP
            }
            context.startService(intent)
        }
    }
}
