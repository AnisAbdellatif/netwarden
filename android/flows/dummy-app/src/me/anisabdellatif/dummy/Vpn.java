package me.anisabdellatif.dummy;

import android.net.VpnService;
import android.os.ParcelFileDescriptor;

/** Minimal VPN: no catch-all route, so traffic is untouched; it exists to take the VPN slot from another app. */
public class Vpn extends VpnService {
    private ParcelFileDescriptor fd;
    @Override public int onStartCommand(android.content.Intent i, int f, int id) {
        if (fd == null) fd = new Builder().setSession("dummy").addAddress("10.9.9.1", 32).addRoute("10.9.9.0", 24).establish();
        return START_STICKY;
    }
    @Override public void onRevoke() { close(); stopSelf(); }
    @Override public void onDestroy() { close(); }
    private void close() { try { if (fd != null) fd.close(); } catch (Exception ignored) { } fd = null; }
}
