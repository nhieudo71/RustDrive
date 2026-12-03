package com.rustdrive.core.network

import java.net.URI
import java.util.Locale

/**
 * Strict validator for Cloudflare Quick Tunnel URLs received via deep links (`ACTION_VIEW`)
 * or `ntfy` alerts (`HIGH-01` remediation).
 */
object QuickTunnelUrlValidator {

    private val TRYCLOUDFLARE_HOST_REGEX = Regex("^[a-z0-9-]+\\.trycloudflare\\.com$")

    /**
     * Validates [rawUrl] and returns canonical `https://<lowercase-host>`, or `null` if invalid.
     *
     * Rules:
     * - Must parse as `https://` ONLY (`http://`, `javascript:`, etc. rejected)
     * - Must have no `userInfo`, no `query`, no `fragment`, no non-root path, and no custom port (`-1` or `443`)
     * - Hostname must strictly match `^[a-z0-9-]+\.trycloudflare\.com$`
     */
    fun isValid(rawUrl: String?): String? {
        val trimmed = rawUrl?.trim()?.takeIf { it.isNotEmpty() } ?: return null
        if (!trimmed.startsWith("https://", ignoreCase = true)) return null

        val uri = runCatching { URI(trimmed) }.getOrNull() ?: return null
        if (!"https".equals(uri.scheme, ignoreCase = true)) return null
        if (uri.rawUserInfo != null || uri.userInfo != null) return null
        if (uri.rawAuthority?.contains('@') == true) return null
        if (uri.rawQuery != null || uri.query != null) return null
        if (uri.rawFragment != null || uri.fragment != null) return null
        if (uri.port != -1 && uri.port != 443) return null

        val path = uri.rawPath
        if (!path.isNullOrEmpty() && path != "/") return null

        val host = uri.host?.lowercase(Locale.US) ?: return null
        if (!TRYCLOUDFLARE_HOST_REGEX.matches(host)) return null

        return "https://$host"
    }
}
