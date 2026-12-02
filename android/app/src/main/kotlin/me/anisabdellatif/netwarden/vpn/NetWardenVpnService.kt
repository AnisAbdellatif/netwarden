package me.anisabdellatif.netwarden.vpn

import android.Manifest
import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.VpnService
import android.os.Build
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import android.service.quicksettings.TileService
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import me.anisabdellatif.netwarden.NetWardenApp
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.alerts.NewAppWatcher
import me.anisabdellatif.netwarden.tile.VpnTileService
import me.anisabdellatif.netwarden.widget.StatusWidget
import me.anisabdellatif.netwarden.ui.MainActivity
import uniffi.netandroid.Snapshot
import uniffi.netandroid.formatRate
import java.util.concurrent.Executors
import java.util.concurrent.RejectedExecutionException
import java.util.concurrent.ScheduledExecutorService
import java.util.concurrent.TimeUnit

class NetWardenVpnService : VpnService() {

    private val executor = Executors.newSingleThreadExecutor()
    private var notificationUpdateExecutor: ScheduledExecutorService? = null
    @Volatile private var isRunning = false
    private var contextReporter: ContextReporter? = null
    @Volatile private var foregroundWatcher: ForegroundWatcher? = null
    @Volatile private var budgetNotifier: BudgetNotifier? = null
    private var networkCallback: ConnectivityManager.NetworkCallback? = null
    private var newAppWatcher: NewAppWatcher? = null
    private var lastWidgetAt = 0L

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val action = intent?.action
        if (action == ACTION_STOP) {
            VpnPrefs.setWanted(this, false)
            stopVpn()
            return START_NOT_STICKY
        }
        if (action == ACTION_START || action == null || action == SERVICE_INTERFACE) {
            startVpn()
        }
        return START_STICKY
    }

    private fun buildNotification(snapshot: Snapshot? = null): Notification {
        val snap = snapshot ?: (application as? NetWardenApp)?.core?.snapshot()
        val appCount = snap?.apps?.count { it.connections > 0u } ?: 0
        val title = resources.getQuantityString(R.plurals.notification_monitoring_title, appCount, appCount)
        val blockerState = getString(if (snap?.blockerOn == true) R.string.notification_switch_on else R.string.notification_switch_off)
        val limiterState = getString(if (snap?.limiterOn == true) R.string.notification_switch_on else R.string.notification_switch_off)
        val down = formatRate(snap?.rateDown ?: 0.0)
        val up = formatRate(snap?.rateUp ?: 0.0)
        val text = getString(R.string.notification_monitoring_text, down, up, blockerState, limiterState)

        val openIntent = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP
            },
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )

        return NotificationCompat.Builder(this, NetWardenApp.NOTIFICATION_CHANNEL_VPN)
            .setSmallIcon(R.drawable.ic_shield)
            .setContentTitle(title)
            .setContentText(text)
            .setContentIntent(openIntent)
            .addAction(
                android.R.drawable.ic_menu_close_clear_cancel,
                getString(R.string.notification_action_stop),
                PendingIntent.getService(
                    this,
                    1,
                    Intent(this, NetWardenVpnService::class.java).apply {
                        action = ACTION_STOP
                    },
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
                )
            )
            .addAction(
                0,
                getString(R.string.notification_action_open),
                openIntent
            )
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setSilent(true)
            .build()
    }

    private fun startNotificationUpdates() {
        stopNotificationUpdates()
        val executor = Executors.newSingleThreadScheduledExecutor()
        notificationUpdateExecutor = executor
        executor.scheduleWithFixedDelay({
            try {
                if (!isRunning) return@scheduleWithFixedDelay
                updateWidgetAndWatchNewApps()
                foregroundWatcher?.tick()
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                    ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
                ) {
                    return@scheduleWithFixedDelay
                }
                val app = application as? NetWardenApp ?: return@scheduleWithFixedDelay
                budgetNotifier?.tick()
                val snapshot = app.core.snapshot()
                val nm = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
                nm?.notify(NOTIFICATION_ID, buildNotification(snapshot))
            } catch (e: Exception) {
                Log.d(TAG, "Notification rate update failed", e)
            }
        }, 2, 2, TimeUnit.SECONDS)
    }

    private fun updateWidgetAndWatchNewApps() {
        val app = application as? NetWardenApp ?: return
        val widgets = StatusWidget.hasWidgets(this)
        val now = SystemClock.elapsedRealtime()
        val widgetDue = widgets && now - lastWidgetAt >= WIDGET_INTERVAL_MS
        val alert = app.settings.settings.value.newAppAlert
        // The watcher always runs so apps seen while alerts are off are not announced later.
        val snapshot = app.core.snapshot()
        if (widgetDue) {
            lastWidgetAt = now
            StatusWidget.update(this, true, snapshot.rateDown)
        }
        val watcher = newAppWatcher ?: NewAppWatcher(this).also { newAppWatcher = it }
        watcher.check(snapshot.apps, alert)
    }

    private fun stopNotificationUpdates() {
        notificationUpdateExecutor?.shutdownNow()
        notificationUpdateExecutor = null
    }

    private fun notifyRevoked() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            return
        }
        val restartIntent = PendingIntent.getActivity(
            this,
            REVOKED_ACTION_RESTART_REQUEST_CODE,
            Intent(this, MainActivity::class.java).apply {
                action = MainActivity.ACTION_START_VPN
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP
            },
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        val notification = NotificationCompat.Builder(this, NetWardenApp.NOTIFICATION_CHANNEL_VPN)
            .setSmallIcon(R.drawable.ic_shield)
            .setContentTitle(getString(R.string.notification_revoked_title))
            .setContentText(getString(R.string.notification_revoked_body))
            .setAutoCancel(true)
            .setContentIntent(
                PendingIntent.getActivity(
                    this,
                    REVOKED_NOTIFICATION_ID,
                    Intent(this, MainActivity::class.java).apply {
                        flags = Intent.FLAG_ACTIVITY_SINGLE_TOP
                    },
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
                )
            )
            .addAction(
                0,
                getString(R.string.notification_action_restart),
                restartIntent
            )
            .build()

        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
        nm?.notify(REVOKED_NOTIFICATION_ID, notification)
    }

    private fun requestTileStateUpdate() {
        try {
            TileService.requestListeningState(this, ComponentName(this, VpnTileService::class.java))
        } catch (e: Exception) {
            Log.w(TAG, "Failed to request tile listening state", e)
        }
    }

    private fun startVpn() {
        val notification = buildNotification()

        val fgsType = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
        } else {
            0
        }
        ServiceCompat.startForeground(
            this,
            NOTIFICATION_ID,
            notification,
            fgsType
        )
        // A repeated START (UI tap, always-on restart) must not replace a running tunnel.
        if ((application as? NetWardenApp)?.core?.snapshot()?.vpnRunning == true) return

        runOnExecutor {
            if (isRunning || (application as? NetWardenApp)?.core?.snapshot()?.vpnRunning == true) {
                return@runOnExecutor
            }

            val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
            val activeNet = cm.activeNetwork
            val initialCapabilities = activeNet?.let(cm::getNetworkCapabilities)
            val linkProps = activeNet?.let { cm.getLinkProperties(it) }
            val dnsServers = linkProps?.dnsServers.orEmpty()

            val pfd = establishTunnel()
            if (pfd == null) {
                Log.e(TAG, "VpnService.Builder.establish() returned null")
                stopForeground(STOP_FOREGROUND_REMOVE)
                stopSelf()
                return@runOnExecutor
            }

            val app = application as? NetWardenApp
            val core = app?.core
            if (core == null) {
                Log.e(TAG, "NetWardenApp or core is null")
                pfd.close()
                stopForeground(STOP_FOREGROUND_REMOVE)
                stopSelf()
                return@runOnExecutor
            }

            try {
                core.setUpstreamDns(dnsServers.mapNotNull { it.hostAddress })
                pfd.use {
                    ContextReporter(this, core).also { reporter ->
                        contextReporter = reporter
                        reporter.start(activeNet, initialCapabilities)
                        foregroundWatcher = ForegroundWatcher(this, core) { contextReporter }
                        budgetNotifier = BudgetNotifier(this, core)
                    }
                    core.startVpn(it.detachFd())
                }
                isRunning = true
                VpnPrefs.clearError(this@NetWardenVpnService)
                VpnPrefs.setStartedAt(this@NetWardenVpnService, System.currentTimeMillis())
                VpnPrefs.setWanted(this@NetWardenVpnService, true)
                (getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager)?.cancel(REVOKED_NOTIFICATION_ID)
                startNotificationUpdates()
                requestTileStateUpdate()
                StatusWidget.update(this@NetWardenVpnService, true, 0.0)
                if (activeNet != null) {
                    try {
                        setUnderlyingNetworks(arrayOf(activeNet))
                    } catch (e: Exception) {
                        Log.w(TAG, "Failed to set underlying network at start", e)
                    }
                }
                registerNetworkCallback(cm)
            } catch (e: Exception) {
                Log.e(TAG, "core.startVpn failed", e)
                stopVpnInternal()
            }
        }
    }

    private fun establishTunnel(): ParcelFileDescriptor? {
        val builder = Builder()
            .setSession(getString(R.string.app_name))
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

        builder.addDnsServer("10.111.222.2")
        if (hasIpv6) builder.addDnsServer("fd00:6e77::2")
        return builder.establish()
    }

    // The default-network callback reports this VPN itself, so track the physical networks instead.
    private fun registerNetworkCallback(cm: ConnectivityManager) {
        if (networkCallback != null) return
        val physical = LinkedHashMap<Network, NetworkCapabilities>() // touched on the executor only
        var current: Network? = null
        fun applyBest() {
            if (!isRunning) return
            // A validated network first (a captive or broken Wi-Fi isn't the system's default), then Wi-Fi.
            val best = physical.entries.sortedWith(
                compareByDescending<Map.Entry<Network, NetworkCapabilities>> {
                    it.value.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
                }.thenByDescending { it.value.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) }
            ).firstOrNull()
            try {
                if (best == null) {
                    current?.let { contextReporter?.lostNetwork(it) }
                    current = null
                    setUnderlyingNetworks(null)
                    return
                }
                if (best.key != current) {
                    current = best.key
                    setUnderlyingNetworks(arrayOf(best.key))
                    val dns = cm.getLinkProperties(best.key)?.dnsServers.orEmpty()
                    (application as? NetWardenApp)?.core?.setUpstreamDns(dns.mapNotNull { it.hostAddress })
                }
                contextReporter?.setNetwork(best.key, best.value)
            } catch (e: Exception) {
                Log.w(TAG, "Failed to follow the physical network", e)
            }
        }
        val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onCapabilitiesChanged(network: Network, networkCapabilities: NetworkCapabilities) {
                runOnExecutor {
                    physical[network] = networkCapabilities
                    applyBest()
                }
            }

            override fun onLinkPropertiesChanged(network: Network, linkProperties: LinkProperties) {
                runOnExecutor {
                    if (isRunning && network == current) {
                        (application as? NetWardenApp)?.core?.setUpstreamDns(
                            linkProperties.dnsServers.mapNotNull { it.hostAddress }
                        )
                    }
                }
            }

            override fun onLost(network: Network) {
                runOnExecutor {
                    physical.remove(network)
                    applyBest()
                }
            }
        }
        networkCallback = callback
        try {
            cm.registerNetworkCallback(
                NetworkRequest.Builder()
                    .addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                    .addCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN)
                    .build(),
                callback
            )
        } catch (e: Exception) {
            Log.e(TAG, "Failed to register network callback", e)
        }
    }

    private fun unregisterNetworkCallback(cm: ConnectivityManager) {
        networkCallback?.let {
            try {
                cm.unregisterNetworkCallback(it)
            } catch (e: Exception) {
                Log.w(TAG, "Failed to unregister network callback", e)
            }
            networkCallback = null
        }
    }

    private fun stopVpn() {
        runOnExecutor {
            stopVpnInternal()
        }
    }

    private fun stopVpnInternal() {
        foregroundWatcher = null
        budgetNotifier = null
        try {
            contextReporter?.stop()
        } catch (e: Exception) {
            Log.w(TAG, "Failed to stop context reporting", e)
        } finally {
            contextReporter = null
        }
        stopNotificationUpdates()
        VpnPrefs.setStartedAt(this, null)
        checkAndRecordError()
        if (!isRunning) {
            requestTileStateUpdate()
            StatusWidget.update(this, false, 0.0)
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
            return
        }
        isRunning = false
        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
        if (cm != null) {
            unregisterNetworkCallback(cm)
        }
        val app = application as? NetWardenApp
        try {
            app?.core?.stopVpn()
        } catch (e: Exception) {
            Log.w(TAG, "core.stopVpn error", e)
        }
        checkAndRecordError()
        try {
            app?.core?.save()
        } catch (e: Exception) {
            Log.w(TAG, "core.save error", e)
        }
        try {
            setUnderlyingNetworks(null)
        } catch (e: Exception) {
            Log.w(TAG, "Failed to clear underlying networks", e)
        }
        requestTileStateUpdate()
        StatusWidget.update(this, false, 0.0)
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    private fun checkAndRecordError() {
        val app = application as? NetWardenApp ?: return
        val err = try {
            app.core.snapshot().lastError
        } catch (_: Exception) {
            null
        }
        if (err != null && err != VpnPrefs.lastErrorText(this)) {
            VpnPrefs.recordError(this, err, System.currentTimeMillis())
        }
    }

    private fun runOnExecutor(block: () -> Unit) {
        try {
            executor.execute(block)
        } catch (e: RejectedExecutionException) {
            Log.d(TAG, "Executor rejected task", e)
        }
    }

    override fun onRevoke() {
        VpnPrefs.setWanted(this, false)
        VpnPrefs.recordError(this, getString(R.string.vpn_error_revoked), System.currentTimeMillis())
        notifyRevoked()
        checkAndRecordError()
        stopVpn()
        super.onRevoke()
    }

    override fun onDestroy() {
        stopNotificationUpdates()
        stopVpn()
        executor.shutdown()
        super.onDestroy()
    }

    companion object {
        private const val TAG = "NetWardenVpn"
        const val ACTION_START = "me.anisabdellatif.netwarden.vpn.START"
        const val ACTION_STOP = "me.anisabdellatif.netwarden.vpn.STOP"
        private const val NOTIFICATION_ID = 1
        private const val WIDGET_INTERVAL_MS = 5_000L
        private const val REVOKED_NOTIFICATION_ID = 2
        private const val REVOKED_ACTION_RESTART_REQUEST_CODE = 3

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
