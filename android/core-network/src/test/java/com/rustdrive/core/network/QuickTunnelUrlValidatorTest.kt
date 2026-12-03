package com.rustdrive.core.network

import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.IOException

class QuickTunnelUrlValidatorTest {

    @Test
    fun `accepts valid https trycloudflare urls and normalizes case and port 443`() {
        assertEquals(
            "https://abc-123.trycloudflare.com",
            QuickTunnelUrlValidator.isValid("https://abc-123.trycloudflare.com"),
        )
        assertEquals(
            "https://ocean-pine-92.trycloudflare.com",
            QuickTunnelUrlValidator.isValid("  HTTPS://Ocean-Pine-92.TryCloudflare.COM/  "),
        )
        assertEquals(
            "https://abc-123.trycloudflare.com",
            QuickTunnelUrlValidator.isValid("https://abc-123.trycloudflare.com:443"),
        )
    }

    @Test
    fun `rejects http, evil domains, userinfo, custom ports, paths, query, and fragments`() {
        val invalidUrls = listOf(
            "",
            "   ",
            "http://abc-123.trycloudflare.com",
            "javascript:alert(1)",
            "https://evil.com",
            "https://abc.trycloudflare.com.evil.com",
            "https://sub.abc.trycloudflare.com",
            "https://user@abc.trycloudflare.com",
            "https://user:pass@abc.trycloudflare.com",
            "https://abc.trycloudflare.com:8443",
            "https://abc.trycloudflare.com/admin",
            "https://abc.trycloudflare.com?token=1",
            "https://abc.trycloudflare.com/#frag",
            "https://abc_123.trycloudflare.com",
        )
        invalidUrls.forEach { url ->
            assertNull("Expected rejection for: $url", QuickTunnelUrlValidator.isValid(url))
        }
    }

    @Test
    fun `bearer interceptor allows LAN cleartext and blocks non-LAN cleartext http`() {
        assertTrue(BearerDeviceInterceptor.isAllowedCleartextLanHost("localhost"))
        assertTrue(BearerDeviceInterceptor.isAllowedCleartextLanHost("127.0.0.1"))
        assertTrue(BearerDeviceInterceptor.isAllowedCleartextLanHost("10.0.2.2"))
        assertTrue(BearerDeviceInterceptor.isAllowedCleartextLanHost("192.168.1.10"))
        assertTrue(BearerDeviceInterceptor.isAllowedCleartextLanHost("10.10.0.5"))
        assertTrue(BearerDeviceInterceptor.isAllowedCleartextLanHost("172.16.5.4"))
        assertTrue(BearerDeviceInterceptor.isAllowedCleartextLanHost("rustdrive.local"))

        assertFalse(BearerDeviceInterceptor.isAllowedCleartextLanHost("evil.com"))
        assertFalse(BearerDeviceInterceptor.isAllowedCleartextLanHost("172.32.0.1"))
        assertFalse(BearerDeviceInterceptor.isAllowedCleartextLanHost("8.8.8.8"))

        val server = MockWebServer()
        server.start()
        try {
            server.enqueue(MockResponse().setResponseCode(200))
            val tokenProvider = object : TokenProvider {
                override fun getTokenBlocking(): String = "secret_device_token"
                override suspend fun getToken(): String = "secret_device_token"
                override suspend fun saveToken(token: String) = Unit
                override suspend fun clearToken() = Unit
                override suspend fun hasToken(): Boolean = true
            }
            val client = OkHttpClient.Builder()
                .addInterceptor(BearerDeviceInterceptor(tokenProvider))
                .build()

            // localhost cleartext is allowed (LAN/dev) and sends Bearer token
            val localReq = Request.Builder()
                .url(server.url("/api/v1/nodes/root/children"))
                .build()
            client.newCall(localReq).execute().use { resp ->
                assertEquals(200, resp.code)
            }
            val recorded = server.takeRequest()
            assertEquals("Bearer secret_device_token", recorded.getHeader("Authorization"))

            // Non-LAN cleartext HTTP is blocked before touching network
            val publicHttpReq = Request.Builder()
                .url("http://evil.example.com/api/v1/nodes/root/children")
                .build()
            var blocked = false
            try {
                client.newCall(publicHttpReq).execute()
            } catch (_: IOException) {
                blocked = true
            }
            assertTrue("Expected IOException blocking non-LAN cleartext HTTP", blocked)
        } finally {
            server.shutdown()
        }
    }
}
