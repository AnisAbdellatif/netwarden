package me.anisabdellatif.netwarden.tile

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.Intent
import android.net.VpnService
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import me.anisabdellatif.netwarden.NetWardenApp
import me.anisabdellatif.netwarden.ui.MainActivity
import me.anisabdellatif.netwarden.vpn.NetWardenVpnService

class VpnTileService : TileService() {

    override fun onStartListening() {
        super.onStartListening()
        val tile = qsTile ?: return
        val app = application as? NetWardenApp
        val isRunning = app?.core?.snapshot()?.vpnRunning == true
        tile.state = if (isRunning) Tile.STATE_ACTIVE else Tile.STATE_INACTIVE
        tile.updateTile()
    }

    @SuppressLint("StartActivityAndCollapseDeprecated")
    override fun onClick() {
        super.onClick()
        val app = application as? NetWardenApp
        val isRunning = app?.core?.snapshot()?.vpnRunning == true
        if (isRunning) {
            NetWardenVpnService.stop(this)
        } else {
            if (VpnService.prepare(this) == null) {
                NetWardenVpnService.start(this)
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
