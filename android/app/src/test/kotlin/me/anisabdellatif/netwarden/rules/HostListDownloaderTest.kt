package me.anisabdellatif.netwarden.rules

import org.junit.Assert.assertEquals
import org.junit.Test

class HostListDownloaderTest {
    @Test
    fun parsesHostsAndPlainDomains() {
        val entries = sequenceOf(
            "# Header", "0.0.0.0 A.example b.example # metadata", "127.0.0.1 a.example.",
            "c.example", "127.0.0.1 localhost localhost.localdomain", "127.0.0.1",
            "::1 localhost", "prefix.localhost", "d.example bad.example", "bad-.example", "https://bad.example",
            "0.0.0.0 0.0.0.0", "", "0.0.0.0 x..example"
        )
        assertEquals(listOf("a.example", "b.example", "c.example"), HostListDownloader.parse(entries))
    }
}
