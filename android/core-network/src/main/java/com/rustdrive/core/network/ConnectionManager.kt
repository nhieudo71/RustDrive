package com.rustdrive.core.network

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import com.rustdrive.core.network.dto.WellKnownEndpoints
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import java.util.concurrent.TimeUnit
import javax.inject.Inject
import javax.inject.Singleton

enum class EndpointRoute(val displayLabel: String) {
    LAN("LAN"),
    TAILSCALE("Tailscale"),
    QUICK_TUNNEL("Quick Tunnel"),
    OFFLINE("Ngoại tuyến"),
}

data class ProbeResult(
    val ok: Boolean,
    val latencyMs: Long = 0L,
    val error: String? = null,
)

data class ConnectionState(
    val activeRoute: EndpointRoute = EndpointRoute.OFFLINE,
    val activeBaseUrl: String? = null,
    val endpoints: WellKnownEndpoints = WellKnownEndpoints(),
    val priorityOrder: List<EndpointRoute> = ConnectionManager.DEFAULT_PRIORITY,
    val vpnConflictWarning: Boolean = false,
    val lastProbeError: String? = null,
    val isProbing: Boolean = false,
)

fun interface EndpointProber {
    suspend fun probeHealth(baseUrl: String, timeoutMs: Long): ProbeResult
}

fun interface VpnStateProvider {
    fun isNonTailscaleVpnActive(): Boolean
}

class OkHttpEndpointProber(
    private val baseClient: OkHttpClient = OkHttpClient(),
) : EndpointProber {
    override suspend fun probeHealth(baseUrl: String, timeoutMs: Long): ProbeResult {
        val normalized = baseUrl.trim().trimEnd('/')
        val probeClient = baseClient.newBuilder()
            .connectTimeout(timeoutMs, TimeUnit.MILLISECONDS)
            .readTimeout(timeoutMs, TimeUnit.MILLISECONDS)
            .writeTimeout(timeoutMs, TimeUnit.MILLISECONDS)
            .callTimeout(timeoutMs, TimeUnit.MILLISECONDS)
            .build()

        val start = System.currentTimeMillis()
        return try {
            val request = Request.Builder()
                .url("$normalized/health")
                .get()
                .build()
            probeClient.newCall(request).execute().use { response ->
                val elapsed = System.currentTimeMillis() - start
                if (response.isSuccessful) {
                    ProbeResult(ok = true, latencyMs = elapsed)
                } else {
                    ProbeResult(ok = false, latencyMs = elapsed, error = "HTTP ${response.code}")
                }
            }
        } catch (ce: CancellationException) {
            throw ce
        } catch (t: Throwable) {
            val elapsed = System.currentTimeMillis() - start
            ProbeResult(ok = false, latencyMs = elapsed, error = t.message ?: t.javaClass.simpleName)
        }
    }
}

class AndroidVpnStateProvider @Inject constructor(
    @ApplicationContext private val context: Context,
) : VpnStateProvider {
    override fun isNonTailscaleVpnActive(): Boolean {
        val cm = context.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
            ?: return false
        val activeNetwork = cm.activeNetwork ?: return false
        val caps = cm.getNetworkCapabilities(activeNetwork) ?: return false
        return caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN)
    }
}

/**
 * Probes server endpoints in configured priority order (`LAN -> Tailscale -> Quick Tunnel`)
 * with `< 1500 ms` timeout per hop, detects VPN conflicts when `TRANSPORT_VPN` blocks
 * Tailscale, and allows live Quick Tunnel URL updates from `ntfy` notifications.
 */
@Singleton
class ConnectionManager internal constructor(
    private val prober: EndpointProber,
    private val vpnStateProvider: VpnStateProvider,
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO,
    private val probeTimeoutMs: Long = NetworkConfig.PROBE_TIMEOUT_MS,
) {
    @Inject
    constructor(
        vpnStateProvider: VpnStateProvider,
    ) : this(
        prober = OkHttpEndpointProber(),
        vpnStateProvider = vpnStateProvider,
        ioDispatcher = Dispatchers.IO,
        probeTimeoutMs = NetworkConfig.PROBE_TIMEOUT_MS,
    )

    private val probeMutex = Mutex()
    private val _state = MutableStateFlow(ConnectionState())
    val state: StateFlow<ConnectionState> = _state.asStateFlow()

    @Volatile
    private var currentActiveUrl: String? = null

    fun activeBaseUrlOrNull(): String? = currentActiveUrl

    suspend fun configureEndpoints(
        endpoints: WellKnownEndpoints,
        priorityOrder: List<EndpointRoute> = _state.value.priorityOrder,
        autoProbe: Boolean = true,
    ): ConnectionState {
        val cleanEndpoints = WellKnownEndpoints(
            lan = normalizeUrl(endpoints.lan),
            tailscale = normalizeUrl(endpoints.tailscale),
            quickTunnel = normalizeUrl(endpoints.quickTunnel),
        )
        val cleanPriority = sanitizePriority(priorityOrder)
        _state.value = _state.value.copy(
            endpoints = cleanEndpoints,
            priorityOrder = cleanPriority,
        )
        return if (autoProbe) probeAll() else _state.value
    }

    suspend fun updatePriorityOrder(priorityOrder: List<EndpointRoute>): ConnectionState {
        _state.value = _state.value.copy(priorityOrder = sanitizePriority(priorityOrder))
        return probeAll()
    }

    /**
     * Invoked when user taps a Cloudflare Quick Tunnel URL notification from `ntfy`
     * or manually pastes a fresh `*.trycloudflare.com` URL.
     */
    suspend fun updateQuickTunnelUrl(url: String): ConnectionState {
        val normalized = normalizeUrl(url)
        val updated = _state.value.endpoints.copy(quickTunnel = normalized)
        _state.value = _state.value.copy(endpoints = updated)
        return probeAll()
    }

    suspend fun probeAll(): ConnectionState = probeMutex.withLock {
        val snapshot = _state.value
        _state.value = snapshot.copy(isProbing = true)

        val candidates = orderedCandidates(snapshot.endpoints, snapshot.priorityOrder)
        if (candidates.isEmpty()) {
            currentActiveUrl = null
            val offline = snapshot.copy(
                activeRoute = EndpointRoute.OFFLINE,
                activeBaseUrl = null,
                vpnConflictWarning = false,
                lastProbeError = "Chưa cấu hình địa chỉ server",
                isProbing = false,
            )
            _state.value = offline
            return offline
        }

        var tailscaleFailed = false
        var lastError: String? = null
        var winner: Pair<EndpointRoute, String>? = null

        for ((route, url) in candidates) {
            val result = withContext(ioDispatcher) {
                withTimeoutOrNull(probeTimeoutMs) {
                    prober.probeHealth(url, probeTimeoutMs)
                } ?: ProbeResult(ok = false, latencyMs = probeTimeoutMs, error = "Timeout > ${probeTimeoutMs}ms")
            }
            if (result.ok) {
                winner = route to url
                break
            } else {
                if (route == EndpointRoute.TAILSCALE) {
                    tailscaleFailed = true
                }
                lastError = "${route.displayLabel}: ${result.error ?: "Unreachable"}"
            }
        }

        val vpnActive = runCatching { vpnStateProvider.isNonTailscaleVpnActive() }.getOrDefault(false)
        val hasTailscaleConfigured = !snapshot.endpoints.tailscale.isNullOrBlank()
        val vpnConflict = vpnActive && hasTailscaleConfigured && tailscaleFailed &&
            winner?.first != EndpointRoute.TAILSCALE

        currentActiveUrl = winner?.second
        val finalState = snapshot.copy(
            activeRoute = winner?.first ?: EndpointRoute.OFFLINE,
            activeBaseUrl = winner?.second,
            vpnConflictWarning = vpnConflict,
            lastProbeError = if (winner == null) lastError else null,
            isProbing = false,
        )
        _state.value = finalState
        return finalState
    }

    fun buildNodeContentUrl(nodeId: Long, download: Boolean = false): String? {
        val base = currentActiveUrl?.trimEnd('/') ?: return null
        return if (download) {
            "$base/api/v1/nodes/$nodeId/content?download=true"
        } else {
            "$base/api/v1/nodes/$nodeId/content"
        }
    }

    fun buildNodeThumbnailUrl(nodeId: Long, size: Int = 256): String? {
        val base = currentActiveUrl?.trimEnd('/') ?: return null
        return "$base/api/v1/nodes/$nodeId/thumb?size=$size"
    }

    fun buildArchiveEntryUrl(nodeId: Long, path: String, download: Boolean = false): String? {
        val base = currentActiveUrl?.trimEnd('/') ?: return null
        val encoded = java.net.URLEncoder.encode(path, "UTF-8")
        return "$base/api/v1/nodes/$nodeId/archive/entry?path=$encoded&download=$download"
    }

    companion object {
        val DEFAULT_PRIORITY: List<EndpointRoute> = listOf(
            EndpointRoute.LAN,
            EndpointRoute.TAILSCALE,
            EndpointRoute.QUICK_TUNNEL,
        )

        fun normalizeUrl(raw: String?): String? {
            val trimmed = raw?.trim()?.trimEnd('/') ?: return null
            if (trimmed.isEmpty()) return null
            return if (trimmed.startsWith("http://") || trimmed.startsWith("https://")) {
                trimmed
            } else {
                "https://$trimmed"
            }
        }

        fun sanitizePriority(order: List<EndpointRoute>): List<EndpointRoute> {
            val valid = order.filter { it != EndpointRoute.OFFLINE }.distinct()
            val missing = DEFAULT_PRIORITY.filter { it !in valid }
            return valid + missing
        }

        fun orderedCandidates(
            endpoints: WellKnownEndpoints,
            priorityOrder: List<EndpointRoute>,
        ): List<Pair<EndpointRoute, String>> {
            val map = mapOf(
                EndpointRoute.LAN to normalizeUrl(endpoints.lan),
                EndpointRoute.TAILSCALE to normalizeUrl(endpoints.tailscale),
                EndpointRoute.QUICK_TUNNEL to normalizeUrl(endpoints.quickTunnel),
            )
            return sanitizePriority(priorityOrder).mapNotNull { route ->
                map[route]?.let { route to it }
            }
        }
    }
}
