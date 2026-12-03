package com.rustdrive.core.network

import okhttp3.Interceptor
import okhttp3.Response
import java.io.IOException
import java.util.Locale

/**
 * Attaches `Authorization: Bearer <device_token>` to authenticated RustDrive API requests.
 * Public endpoints (`/health`, `/.well-known/rustdrive`, `/api/v1/devices/pair`, `/api/v1/auth/login`)
 * do not require a device bearer header.
 *
 * Security guard (`MEDIUM-07`): refuses to transmit Bearer tokens over cleartext `http://`
 * unless the target host is a private RFC1918 LAN IP, `.local` mDNS host, or loopback address.
 */
class BearerDeviceInterceptor(
    private val tokenProvider: TokenProvider,
) : Interceptor {

    override fun intercept(chain: Interceptor.Chain): Response {
        val original = chain.request()
        val path = original.url.encodedPath
        val isPublic = path == "/health" ||
            path == "/.well-known/rustdrive" ||
            path == "/api/v1/devices/pair" ||
            path == "/api/v1/auth/login" ||
            path == "/api/v1/auth/setup" ||
            path.startsWith("/api/v1/s/")

        if (!original.isHttps && !isAllowedCleartextLanHost(original.url.host)) {
            throw IOException("Refusing cleartext HTTP request to non-LAN host: ${original.url.host}")
        }

        if (isPublic || original.header("Authorization") != null) {
            return chain.proceed(original)
        }

        val token = tokenProvider.getTokenBlocking()?.takeIf { it.isNotBlank() }
        val request = if (token != null) {
            original.newBuilder()
                .header("Authorization", "Bearer $token")
                .build()
        } else {
            original
        }
        return chain.proceed(request)
    }

    companion object {
        fun isAllowedCleartextLanHost(host: String): Boolean {
            val lower = host.trim().lowercase(Locale.US)
            if (lower == "localhost" || lower == "127.0.0.1" || lower == "::1" || lower == "10.0.2.2") {
                return true
            }
            if (lower.endsWith(".local")) {
                return true
            }
            val octets = lower.split(".")
            if (octets.size != 4) return false
            val nums = octets.map { it.toIntOrNull() ?: return false }
            if (nums.any { it !in 0..255 }) return false
            val (a, b, _, _) = nums
            return when {
                a == 10 -> true // 10.0.0.0/8
                a == 192 && b == 168 -> true // 192.168.0.0/16
                a == 172 && b in 16..31 -> true // 172.16.0.0/12
                a == 169 && b == 254 -> true // link-local
                else -> false
            }
        }
    }
}
