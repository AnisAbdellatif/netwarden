package me.anisabdellatif.netwarden.vpn

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import androidx.core.content.ContextCompat
import uniffi.netandroid.DeviceContext
import uniffi.netandroid.NetCoreInterface
import uniffi.netandroid.NetKind
import java.util.TimeZone

internal class ContextReporter(
    private val context: Context,
    private val core: NetCoreInterface
) {
    private val handler = Handler(Looper.getMainLooper())
    private val power = context.getSystemService(Context.POWER_SERVICE) as PowerManager
    private var network: Network? = null
    private var state = DeviceContext(NetKind.OFFLINE, false, true, null, 0)
    private var started = false

    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            refreshClockAndScreen()
        }
    }

    private val refresh = object : Runnable {
        override fun run() {
            synchronized(this@ContextReporter) {
                if (!started) return
                refreshClockAndScreen()
                handler.postDelayed(this, 60_000)
            }
        }
    }

    @Synchronized
    fun start(initialNetwork: Network?, caps: NetworkCapabilities?) {
        ContextCompat.registerReceiver(context, receiver, IntentFilter().apply {
            addAction(Intent.ACTION_SCREEN_ON)
            addAction(Intent.ACTION_SCREEN_OFF)
            addAction(Intent.ACTION_TIMEZONE_CHANGED)
            addAction(Intent.ACTION_TIME_CHANGED)
        }, ContextCompat.RECEIVER_NOT_EXPORTED)
        started = true
        network = initialNetwork
        state = withNetwork(state.copy(screenOn = power.isInteractive, utcOffsetMinutes = utcOffsetMinutes()), initialNetwork, caps)
        core.setContext(state)
        handler.postDelayed(refresh, 60_000)
    }

    @Synchronized
    fun setNetwork(network: Network, caps: NetworkCapabilities?) {
        if (!started) return
        this.network = network
        update(withNetwork(state, network, caps))
    }

    @Synchronized
    fun lostNetwork(network: Network) {
        if (started && this.network == network) {
            this.network = null
            update(withNetwork(state, null, null))
        }
    }

    @Synchronized
    fun setForeground(pkg: String?) {
        if (started) update(state.copy(foregroundPackage = pkg))
    }

    @Synchronized
    fun stop() {
        if (!started) return
        started = false
        handler.removeCallbacks(refresh)
        context.unregisterReceiver(receiver)
        update(DeviceContext(NetKind.OFFLINE, false, true, null, utcOffsetMinutes()))
    }

    @Synchronized
    private fun refreshClockAndScreen() {
        if (started) update(state.copy(screenOn = power.isInteractive, utcOffsetMinutes = utcOffsetMinutes()))
    }

    private fun update(next: DeviceContext) {
        if (next != state) {
            core.setContext(next)
            state = next
        }
    }

    private fun utcOffsetMinutes() = TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 60_000
}

private fun withNetwork(state: DeviceContext, network: Network?, caps: NetworkCapabilities?) = state.copy(
    network = networkKind(
        network != null,
        caps?.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) == true,
        caps?.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) == true
    ),
    roaming = network != null && caps?.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_ROAMING) == false
)

internal fun networkKind(connected: Boolean, wifi: Boolean, cellular: Boolean) = when {
    !connected -> NetKind.OFFLINE
    wifi -> NetKind.WIFI
    cellular -> NetKind.CELLULAR
    else -> NetKind.OTHER
}
