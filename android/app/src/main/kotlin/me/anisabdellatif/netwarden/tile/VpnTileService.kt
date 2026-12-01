package me.anisabdellatif.netwarden.tile

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.Intent
import android.graphics.drawable.Icon
import android.net.VpnService
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import me.anisabdellatif.netwarden.NetWardenApp
import me.anisabdellatif.netwarden.R
import me.anisabdellatif.netwarden.ui.MainActivity
import me.anisabdellatif.netwarden.vpn.NetWardenVpnService
import uniffi.netandroid.formatRate

class VpnTileService : TileService() {

    override fun onStartListening() {
        super.onStartListening()
        val app = application as? NetWardenApp
        val snapshot = app?.core?.snapshot()
        val isRunning = snapshot?.vpnRunning == true
        renderTile(isRunning, snapshot?.rateDown ?: 0.0)
    }

    private fun renderTile(isRunning: Boolean, rateDown: Double) {
        val tile = qsTile ?: return
        tile.state = if (isRunning) Tile.STATE_ACTIVE else Tile.STATE_INACTIVE
        tile.label = getString(R.string.tile_label)
        tile.icon = Icon.createWithResource(this, R.drawable.ic_shield)
        tile.subtitle = if (isRunning) {
            getString(R.string.tile_subtitle_on, formatRate(rateDown))
        } else {
            getString(R.string.tile_subtitle_off)
        }
        tile.updateTile()
    }

    @SuppressLint("StartActivityAndCollapseDeprecated")
    override fun onClick() {
        super.onClick()
        val app = application as? NetWardenApp
        val isRunning = app?.core?.snapshot()?.vpnRunning == true
        if (isRunning) {
            NetWardenVpnService.stop(this)
            renderTile(false, 0.0)
        } else {
            if (VpnService.prepare(this) == null) {
                NetWardenVpnService.start(this)
                renderTile(true, 0.0)
            } else {
                val intent = Intent(this, MainActivity::class.java).apply {
                    flags = Intent.FLAG_ACTIVITY_NEW_TASK
                }
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                    val pendingIntent = PendingIntent.getActivity(
                        this,
                        0,
                        intent,
                        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
                    )
                    startActivityAndCollapse(pendingIntent)
                } else {
                    @Suppress("DEPRECATION")
                    startActivityAndCollapse(intent)
                }
            }
        }
    }
}
