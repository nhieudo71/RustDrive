package com.rustdrive.core.data

import com.rustdrive.core.network.EndpointRoute
import com.rustdrive.core.network.dto.WellKnownEndpoints
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class EndpointOrderTest {

    @Test
    fun `encode and decode priority preserves custom order and appends missing defaults`() {
        val encoded = EndpointOrderHelper.encodePriority(
            listOf(EndpointRoute.TAILSCALE, EndpointRoute.LAN),
        )
        val decoded = EndpointOrderHelper.decodePriority(encoded)
        assertEquals(
            listOf(EndpointRoute.TAILSCALE, EndpointRoute.LAN, EndpointRoute.QUICK_TUNNEL),
            decoded,
        )
    }

    @Test
    fun `orderedUrls filters blank endpoints and normalizes trailing slashes`() {
        val endpoints = WellKnownEndpoints(
            lan = "http://192.168.1.10:8080/",
            tailscale = " ",
            quickTunnel = "ocean-pine-92.trycloudflare.com",
        )
        val ordered = EndpointOrderHelper.orderedUrls(
            endpoints = endpoints,
            priorityOrder = listOf(EndpointRoute.QUICK_TUNNEL, EndpointRoute.LAN, EndpointRoute.TAILSCALE),
        )
        assertEquals(
            listOf(
                EndpointRoute.QUICK_TUNNEL to "https://ocean-pine-92.trycloudflare.com",
                EndpointRoute.LAN to "http://192.168.1.10:8080",
            ),
            ordered,
        )
        assertNull(EndpointOrderHelper.normalizeUrl("   "))
    }
}
