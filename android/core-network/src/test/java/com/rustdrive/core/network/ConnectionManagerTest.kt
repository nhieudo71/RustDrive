package com.rustdrive.core.network

import com.rustdrive.core.network.dto.WellKnownEndpoints
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.runTest
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.TimeUnit

class ConnectionManagerTest {

    @Test
    fun `probes in priority order LAN then Tailscale then Quick Tunnel`() = runTest {
        val lanServer = MockWebServer()
        val tsServer = MockWebServer()
        val qtServer = MockWebServer()
        lanServer.start()
        tsServer.start()
        qtServer.start()

        try {
            lanServer.enqueue(MockResponse().setResponseCode(200).setBody("""{"status":"ok","version":"1.0.0","setup_required":false}"""))
            tsServer.enqueue(MockResponse().setResponseCode(200).setBody("""{"status":"ok"}"""))
            qtServer.enqueue(MockResponse().setResponseCode(200).setBody("""{"status":"ok"}"""))

            val manager = ConnectionManager(
                prober = OkHttpEndpointProber(),
                vpnStateProvider = { false },
                probeTimeoutMs = 1400L,
            )
            val state = manager.configureEndpoints(
                WellKnownEndpoints(
                    lan = lanServer.url("/").toString().trimEnd('/'),
                    tailscale = tsServer.url("/").toString().trimEnd('/'),
                    quickTunnel = qtServer.url("/").toString().trimEnd('/'),
                ),
            )

            assertEquals(EndpointRoute.LAN, state.activeRoute)
            assertEquals(1, lanServer.requestCount)
            // Short-circuits after LAN succeeds
            assertEquals(0, tsServer.requestCount)
            assertEquals(0, qtServer.requestCount)
            assertFalse(state.vpnConflictWarning)
        } finally {
            lanServer.shutdown()
            tsServer.shutdown()
            qtServer.shutdown()
        }
    }

    @Test
    fun `falls back from failing LAN and Tailscale with VPN conflict warning to Quick Tunnel`() = runTest {
        val lanServer = MockWebServer()
        val tsServer = MockWebServer()
        val qtServer = MockWebServer()
        lanServer.start()
        tsServer.start()
        qtServer.start()

        try {
            // LAN returns 503, Tailscale times out (> 300ms test probe timeout), Quick Tunnel succeeds
            lanServer.enqueue(MockResponse().setResponseCode(503))
            tsServer.enqueue(MockResponse().setHeadersDelay(500, TimeUnit.MILLISECONDS).setResponseCode(200))
            qtServer.enqueue(MockResponse().setResponseCode(200).setBody("""{"status":"ok"}"""))

            val manager = ConnectionManager(
                prober = OkHttpEndpointProber(),
                vpnStateProvider = { true }, // Another VPN is active on Android
                probeTimeoutMs = 200L,
            )

            val state = manager.configureEndpoints(
                WellKnownEndpoints(
                    lan = lanServer.url("/").toString().trimEnd('/'),
                    tailscale = tsServer.url("/").toString().trimEnd('/'),
                    quickTunnel = qtServer.url("/").toString().trimEnd('/'),
                ),
            )

            assertEquals(EndpointRoute.QUICK_TUNNEL, state.activeRoute)
            assertTrue(state.vpnConflictWarning)
        } finally {
            lanServer.shutdown()
            tsServer.shutdown()
            qtServer.shutdown()
        }
    }

    @Test
    fun `updateQuickTunnelUrl replaces tunnel endpoint and switches active route`() = runTest {
        val prober = EndpointProber { baseUrl, _ ->
            if (baseUrl == "https://new-tunnel.trycloudflare.com") {
                ProbeResult(ok = true, latencyMs = 45)
            } else {
                ProbeResult(ok = false, latencyMs = 100, error = "unreachable")
            }
        }
        val manager = ConnectionManager(
            prober = prober,
            vpnStateProvider = { false },
            probeTimeoutMs = 1400L,
        )

        val initial = manager.configureEndpoints(
            WellKnownEndpoints(
                lan = "http://192.168.1.10:8080",
                tailscale = "https://nas.tailnet.ts.net",
                quickTunnel = "https://old-tunnel.trycloudflare.com",
            ),
        )
        assertEquals(EndpointRoute.OFFLINE, initial.activeRoute)
        assertNull(initial.activeBaseUrl)

        val updated = manager.updateQuickTunnelUrl("https://new-tunnel.trycloudflare.com/")
        assertEquals(EndpointRoute.QUICK_TUNNEL, updated.activeRoute)
        assertEquals("https://new-tunnel.trycloudflare.com", updated.activeBaseUrl)
    }

    @Test
    fun `slow probe exceeding 1500ms budget times out cleanly`() = runTest {
        val prober = EndpointProber { baseUrl, _ ->
            if (baseUrl.contains("lan")) {
                delay(500) // exceeds 150ms configured timeout
                ProbeResult(ok = true, latencyMs = 500)
            } else {
                ProbeResult(ok = true, latencyMs = 20)
            }
        }
        val manager = ConnectionManager(
            prober = prober,
            vpnStateProvider = { false },
            probeTimeoutMs = 150L,
        )

        val state = manager.configureEndpoints(
            WellKnownEndpoints(
                lan = "http://lan.local:8080",
                tailscale = "https://nas.tailnet.ts.net",
                quickTunnel = null,
            ),
        )
        assertEquals(EndpointRoute.TAILSCALE, state.activeRoute)
    }
}
