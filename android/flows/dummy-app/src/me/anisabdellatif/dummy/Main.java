package me.anisabdellatif.dummy;

import android.app.Activity;
import android.content.Intent;
import android.net.VpnService;
import android.os.Bundle;
import android.widget.TextView;
import java.net.HttpURLConnection;
import java.net.URL;

/** With --ez loop true it refetches every 2 s (keeps the app "live" in NetWarden's Apps list). With --ez vpn true, also establishes a local-only VPN (revokes any other VPN app). Fetches --es url <url> (default https://example.com) once and shows "RESULT: OK <code>" or "RESULT: FAIL <error>". */
public class Main extends Activity {
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        final TextView t = new TextView(this);
        t.setText("RESULT: PENDING");
        setContentView(t);
        String u = getIntent().getStringExtra("url");
        final String url = u == null ? "https://example.com" : u;
        if (getIntent().getBooleanExtra("vpn", false)) {
            Intent i = VpnService.prepare(this);
            if (i == null) startService(new Intent(this, Vpn.class)); else startActivityForResult(i, 1);
        }
        final boolean loop = getIntent().getBooleanExtra("loop", false);
        new Thread(new Runnable() { public void run() { do {
            String r;
            try {
                HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
                c.setConnectTimeout(6000); c.setReadTimeout(6000);
                r = "RESULT: OK " + c.getResponseCode();
            } catch (Exception e) { r = "RESULT: FAIL " + e.getClass().getSimpleName(); }
            final String res = r;
            runOnUiThread(new Runnable() { public void run() { t.setText(res); } });
            if (loop) try { Thread.sleep(2000); } catch (InterruptedException e) { return; }
        } while (loop && !isFinishing()); } }).start();
    }
    @Override protected void onActivityResult(int req, int res, Intent d) {
        if (res == RESULT_OK) startService(new Intent(this, Vpn.class));
    }
}
