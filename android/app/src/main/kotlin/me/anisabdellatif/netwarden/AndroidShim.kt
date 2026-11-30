package me.anisabdellatif.netwarden

import android.content.Context
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import uniffi.netandroid.AppInfo
import uniffi.netandroid.PlatformShim
import java.net.InetAddress
import java.net.InetSocketAddress

class AndroidShim(private val context: Context) : PlatformShim {
    private val connectivityManager =
        context.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
    private val packageManager = context.packageManager

    override fun ownerUid(
        protocol: Int,
        localIp: String,
        localPort: UShort,
        remoteIp: String,
        remotePort: UShort
    ): Int {
        return try {
            val local = InetSocketAddress(InetAddress.getByName(localIp), localPort.toInt())
            val remote = InetSocketAddress(InetAddress.getByName(remoteIp), remotePort.toInt())
            connectivityManager.getConnectionOwnerUid(protocol, local, remote)
        } catch (_: SecurityException) {
            -1
        } catch (_: IllegalArgumentException) {
            -1
        } catch (_: Exception) {
            -1
        }
    }

    override fun appForUid(uid: UInt): AppInfo? {
        val uidInt = uid.toInt()
        val pkg = packageManager.getPackagesForUid(uidInt)?.firstOrNull() ?: return null
        return try {
            val appInfo = packageManager.getApplicationInfo(pkg, 0)
            val label = packageManager.getApplicationLabel(appInfo).toString()
            AppInfo(pkg, label)
        } catch (_: PackageManager.NameNotFoundException) {
            null
        }
    }
}
