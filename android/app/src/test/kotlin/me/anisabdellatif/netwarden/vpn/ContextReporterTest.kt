package me.anisabdellatif.netwarden.vpn

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.netandroid.NetKind

class ContextReporterTest {
    @Test
    fun classifiesUnderlyingTransport() {
        assertEquals(NetKind.OFFLINE, networkKind(false, true, true))
        assertEquals(NetKind.WIFI, networkKind(true, true, false))
        assertEquals(NetKind.CELLULAR, networkKind(true, false, true))
        assertEquals(NetKind.OTHER, networkKind(true, false, false))
    }
}
