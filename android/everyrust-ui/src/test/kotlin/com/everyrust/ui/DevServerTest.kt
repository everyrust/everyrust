package com.everyrust.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class DevServerTest {
    private val key = "a1".repeat(16)

    @Test
    fun aScanGivesTheComputer() {
        val server = DevServer("192.168.1.5", 7878, key)
        assertEquals(server, DevServer.read("192.168.1.5:7878", key))
        assertEquals("172.20.10.2", DevServer.read("172.20.10.2:7878", key)?.host)
    }

    @Test
    fun onlyAComputerInTheNetworkCounts() {
        val wrong =
            listOf(
                "8.8.8.8:7878",
                "172.32.0.1:7878",
                "example.com:7878",
                "192.168.1.5",
                "192.168.1.5:0",
                "192.168.1:7878",
                "192.168.01.5:7878",
                "192.168.1.5.example.com:7878",
                "192.168.1.5:99999",
            )
        for (address in wrong) assertNull(address, DevServer.read(address, key))
        assertNull(DevServer.read("192.168.1.5:7878", "short"))
        assertNull(DevServer.read("192.168.1.5:7878", null))
        assertNull(DevServer.read(null, key))
    }
}
