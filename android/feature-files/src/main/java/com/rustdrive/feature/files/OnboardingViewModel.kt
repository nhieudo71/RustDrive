package com.rustdrive.feature.files

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.os.Build
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.rustdrive.core.data.SecureTokenStore
import com.rustdrive.core.data.ServerProfileStore
import com.rustdrive.core.network.ConnectionManager
import com.rustdrive.core.network.ConnectionState
import com.rustdrive.core.network.EndpointRoute
import com.rustdrive.core.network.RustDriveApi
import com.rustdrive.core.network.dto.LoginRequest
import com.rustdrive.core.network.dto.PairCompleteRequest
import com.rustdrive.core.network.dto.ParsedQrPairing
import com.rustdrive.core.network.dto.WellKnownEndpoints
import dagger.hilt.android.lifecycle.HiltViewModel
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import okhttp3.MediaType.Companion.toMediaType
import java.net.Inet4Address
import javax.inject.Inject

data class DiscoveredLanServer(
    val serviceName: String,
    val host: String,
    val port: Int,
) {
    val baseUrl: String get() = "http://$host:$port"
}

data class OnboardingUiState(
    val manualUrl: String = "https://nas.tail093960.ts.net",
    val deviceName: String = Build.MODEL ?: "Android",
    val discoveredEndpoints: WellKnownEndpoints = WellKnownEndpoints(
        lan = "http://192.168.1.20:8181",
        tailscale = "https://nas.tail093960.ts.net",
    ),
    val discoveredLanServers: List<DiscoveredLanServer> = emptyList(),
    val isScanningMdns: Boolean = false,
    val isLoading: Boolean = false,
    val showQrScanner: Boolean = false,
    val showManualLoginDialog: Boolean = false,
    val qrErrorDialogMessage: String? = null,
    val errorMessage: String? = null,
    val serverDisplayName: String = "RustDrive NAS",
)

@HiltViewModel
class OnboardingViewModel @Inject constructor(
    @ApplicationContext private val context: Context,
    private val api: RustDriveApi,
    private val connectionManager: ConnectionManager,
    private val profileStore: ServerProfileStore,
    private val tokenStore: SecureTokenStore,
) : ViewModel() {

    private val _uiState = MutableStateFlow(OnboardingUiState())
    val uiState: StateFlow<OnboardingUiState> = _uiState.asStateFlow()
    val connectionState: StateFlow<ConnectionState> = connectionManager.state

    private var nsdManager: NsdManager? = null
    private var discoveryListener: NsdManager.DiscoveryListener? = null

    init {
        startMdnsDiscovery()
        probePresetServer()
    }

    fun probePresetServer() {
        viewModelScope.launch {
            val preset = _uiState.value.discoveredEndpoints
            val state = connectionManager.configureEndpoints(
                endpoints = preset,
                priorityOrder = ConnectionManager.DEFAULT_PRIORITY,
                autoProbe = true,
            )
            state.activeBaseUrl?.let { active ->
                _uiState.update { it.copy(manualUrl = active) }
            }
        }
    }

    fun updateManualUrl(url: String) {
        _uiState.update { it.copy(manualUrl = url, errorMessage = null) }
    }

    fun updateDeviceName(name: String) {
        _uiState.update { it.copy(deviceName = name) }
    }

    fun setShowQrScanner(show: Boolean) {
        _uiState.update { it.copy(showQrScanner = show, errorMessage = null) }
    }

    fun dismissQrErrorDialog() {
        _uiState.update { it.copy(qrErrorDialogMessage = null) }
    }

    fun dismissManualLoginDialog() {
        _uiState.update { it.copy(showManualLoginDialog = false) }
    }

    fun selectMdnsServer(server: DiscoveredLanServer) {
        _uiState.update { it.copy(manualUrl = server.baseUrl, errorMessage = null) }
        probeWellKnownAndOpenLogin(server.baseUrl)
    }

    fun handleQrScanned(rawPayload: String, onPaired: () -> Unit) {
        _uiState.update { it.copy(showQrScanner = false) }
        val parsed = ParsedQrPairing.parse(rawPayload).getOrElse { err ->
            _uiState.update {
                it.copy(
                    qrErrorDialogMessage = "Mã QR không hợp lệ (${err.message ?: "định dạng sai"}).",
                )
            }
            return
        }

        viewModelScope.launch {
            _uiState.update { it.copy(isLoading = true, errorMessage = null) }
            try {
                val endpoints = parsed.toWellKnownEndpoints()
                val conn = connectionManager.configureEndpoints(
                    endpoints = endpoints,
                    priorityOrder = ConnectionManager.DEFAULT_PRIORITY,
                    autoProbe = true,
                )
                val targetBase = conn.activeBaseUrl
                    ?: endpoints.lan
                    ?: endpoints.tailscale
                    ?: endpoints.quickTunnel
                    ?: throw IllegalStateException("Không thể kết nối tới bất kỳ địa chỉ nào trong mã QR")

                val pairResp = withContext(Dispatchers.IO) {
                    api.completeDevicePairingAtUrl(
                        url = "${targetBase.trimEnd('/')}/api/v1/devices/pair",
                        request = PairCompleteRequest(
                            pairingToken = parsed.token,
                            deviceName = _uiState.value.deviceName.ifBlank { Build.MODEL ?: "Android" },
                            platform = "android",
                        ),
                    )
                }

                if (pairResp.code() == 410 || pairResp.code() == 401) {
                    _uiState.update {
                        it.copy(
                            isLoading = false,
                            qrErrorDialogMessage = "Mã QR đã hết hạn hoặc đã được sử dụng. Vui lòng tạo mã mới trên trang Kết nối Web.",
                        )
                    }
                    return@launch
                }

                if (!pairResp.isSuccessful || pairResp.body() == null) {
                    _uiState.update {
                        it.copy(
                            isLoading = false,
                            errorMessage = "Ghép thiết bị thất bại (HTTP ${pairResp.code()})",
                        )
                    }
                    return@launch
                }

                val body = pairResp.body()!!
                tokenStore.saveToken(body.deviceToken)
                profileStore.savePairingProfile(
                    serverName = body.wellKnown.serverName,
                    endpoints = body.wellKnown.endpoints,
                    username = body.user.username,
                    userRole = body.user.role,
                    deviceId = body.device.id,
                    deviceName = body.device.name,
                )
                connectionManager.configureEndpoints(
                    endpoints = body.wellKnown.endpoints,
                    priorityOrder = ConnectionManager.DEFAULT_PRIORITY,
                    autoProbe = true,
                )
                _uiState.update { it.copy(isLoading = false) }
                onPaired()
            } catch (t: Throwable) {
                _uiState.update {
                    it.copy(
                        isLoading = false,
                        errorMessage = "Lỗi kết nối khi ghép thiết bị: ${t.message ?: t.javaClass.simpleName}",
                    )
                }
            }
        }
    }

    fun probeWellKnownAndOpenLogin(rawUrl: String = _uiState.value.manualUrl) {
        val normalized = ConnectionManager.normalizeUrl(rawUrl)
        if (normalized == null) {
            _uiState.update { it.copy(errorMessage = "Vui lòng nhập URL server hợp lệ") }
            return
        }

        viewModelScope.launch {
            _uiState.update { it.copy(isLoading = true, errorMessage = null) }
            try {
                val info = withContext(Dispatchers.IO) {
                    api.getWellKnownInfoAtUrl("$normalized/.well-known/rustdrive")
                }
                val merged = WellKnownEndpoints(
                    lan = info.endpoints.lan ?: normalized.takeIf { it.startsWith("http://") },
                    tailscale = info.endpoints.tailscale ?: normalized.takeIf { it.contains("ts.net") },
                    quickTunnel = info.endpoints.quickTunnel ?: normalized.takeIf { it.contains("trycloudflare.com") },
                )
                connectionManager.configureEndpoints(merged, autoProbe = true)
                _uiState.update {
                    it.copy(
                        isLoading = false,
                        discoveredEndpoints = merged,
                        serverDisplayName = info.serverName,
                        showManualLoginDialog = true,
                    )
                }
            } catch (_: Throwable) {
                // Even if /.well-known/rustdrive fails, allow manual login directly against entered URL
                val fallback = WellKnownEndpoints(
                    lan = normalized.takeIf { it.startsWith("http://") },
                    tailscale = normalized.takeIf { it.contains("ts.net") },
                    quickTunnel = normalized.takeIf { !it.startsWith("http://") && !it.contains("ts.net") },
                )
                val state = connectionManager.configureEndpoints(fallback, autoProbe = true)
                if (state.activeRoute == EndpointRoute.OFFLINE) {
                    _uiState.update {
                        it.copy(
                            isLoading = false,
                            errorMessage = "Không thể kết nối tới $normalized. Kiểm tra lại địa chỉ hoặc mạng.",
                        )
                    }
                } else {
                    _uiState.update {
                        it.copy(
                            isLoading = false,
                            discoveredEndpoints = fallback,
                            showManualLoginDialog = true,
                        )
                    }
                }
            }
        }
    }

    /**
     * Manual fallback login: authenticates with username/password to acquire session cookie,
     * initializes a single-use pairing token via `/api/v1/devices/pair/init`, and exchanges it
     * for a long-lived Device Bearer Token stored in Android Keystore.
     */
    fun loginAndPairManual(username: String, password: String, onPaired: () -> Unit) {
        val baseUrl = connectionManager.activeBaseUrlOrNull()
            ?: ConnectionManager.normalizeUrl(_uiState.value.manualUrl)
        if (baseUrl == null) {
            _uiState.update { it.copy(errorMessage = "Không tìm thấy địa chỉ server") }
            return
        }

        viewModelScope.launch {
            _uiState.update { it.copy(isLoading = true, errorMessage = null) }
            try {
                // Direct OkHttp call with temporary CookieJar to bridge cookie login -> pair/init -> device token
                val result = withContext(Dispatchers.IO) {
                    performManualCookieToDevicePair(
                        baseUrl = baseUrl,
                        username = username.trim(),
                        password = password,
                        deviceName = _uiState.value.deviceName.ifBlank { Build.MODEL ?: "Android" },
                    )
                }
                tokenStore.saveToken(result.deviceToken)
                profileStore.savePairingProfile(
                    serverName = result.wellKnown.serverName,
                    endpoints = result.wellKnown.endpoints,
                    username = result.user.username,
                    userRole = result.user.role,
                    deviceId = result.device.id,
                    deviceName = result.device.name,
                )
                connectionManager.configureEndpoints(result.wellKnown.endpoints, autoProbe = true)
                _uiState.update { it.copy(isLoading = false, showManualLoginDialog = false) }
                onPaired()
            } catch (t: Throwable) {
                _uiState.update {
                    it.copy(
                        isLoading = false,
                        errorMessage = t.message ?: "Đăng nhập thất bại",
                    )
                }
            }
        }
    }

    private fun performManualCookieToDevicePair(
        baseUrl: String,
        username: String,
        password: String,
        deviceName: String,
    ): com.rustdrive.core.network.dto.PairCompleteResponse {
        val cleanBase = baseUrl.trimEnd('/')
        val jsonCodec = kotlinx.serialization.json.Json {
            ignoreUnknownKeys = true
            encodeDefaults = true
        }
        val cookieStore = mutableListOf<okhttp3.Cookie>()
        val client = okhttp3.OkHttpClient.Builder()
            .cookieJar(
                object : okhttp3.CookieJar {
                    override fun saveFromResponse(url: okhttp3.HttpUrl, cookies: List<okhttp3.Cookie>) {
                        cookieStore.addAll(cookies)
                    }

                    override fun loadForRequest(url: okhttp3.HttpUrl): List<okhttp3.Cookie> = cookieStore
                },
            )
            .build()

        val mediaJson = "application/json".toMediaType()
        val loginBody = okhttp3.RequestBody.Companion.create(
            mediaJson,
            jsonCodec.encodeToString(LoginRequest.serializer(), LoginRequest(username, password)),
        )
        val loginReq = okhttp3.Request.Builder()
            .url("$cleanBase/api/v1/auth/login")
            .post(loginBody)
            .build()
        client.newCall(loginReq).execute().use { resp ->
            if (!resp.isSuccessful) {
                throw IllegalStateException("Đăng nhập thất bại (HTTP ${resp.code})")
            }
        }

        val initReq = okhttp3.Request.Builder()
            .url("$cleanBase/api/v1/devices/pair/init")
            .post(okhttp3.RequestBody.Companion.create(mediaJson, "{}"))
            .build()
        val initJson = client.newCall(initReq).execute().use { resp ->
            if (!resp.isSuccessful) {
                throw IllegalStateException("Không khởi tạo được ghép thiết bị (HTTP ${resp.code})")
            }
            resp.body?.string() ?: throw IllegalStateException("Empty pair/init response")
        }
        val initData = jsonCodec.decodeFromString<com.rustdrive.core.network.dto.PairInitResponse>(initJson)

        val pairBody = okhttp3.RequestBody.Companion.create(
            mediaJson,
            jsonCodec.encodeToString(
                PairCompleteRequest.serializer(),
                PairCompleteRequest(
                    pairingToken = initData.pairingToken,
                    deviceName = deviceName,
                    platform = "android",
                ),
            ),
        )
        val pairReq = okhttp3.Request.Builder()
            .url("$cleanBase/api/v1/devices/pair")
            .post(pairBody)
            .build()
        val pairJson = client.newCall(pairReq).execute().use { resp ->
            if (!resp.isSuccessful) {
                throw IllegalStateException("Không hoàn tất ghép thiết bị (HTTP ${resp.code})")
            }
            resp.body?.string() ?: throw IllegalStateException("Empty pair response")
        }
        return jsonCodec.decodeFromString(pairJson)
    }

    fun startMdnsDiscovery() {
        stopMdnsDiscovery()
        runCatching {
            val manager = context.getSystemService(Context.NSD_SERVICE) as? NsdManager ?: return
            nsdManager = manager
            _uiState.update { it.copy(isScanningMdns = true) }

            val listener = object : NsdManager.DiscoveryListener {
                override fun onDiscoveryStarted(regType: String) = Unit
                override fun onDiscoveryStopped(serviceType: String) {
                    _uiState.update { it.copy(isScanningMdns = false) }
                }
                override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) {
                    _uiState.update { it.copy(isScanningMdns = false) }
                }
                override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) = Unit
                override fun onServiceLost(serviceInfo: NsdServiceInfo) {
                    _uiState.update { state ->
                        state.copy(
                            discoveredLanServers = state.discoveredLanServers.filterNot {
                                it.serviceName == serviceInfo.serviceName
                            },
                        )
                    }
                }

                override fun onServiceFound(serviceInfo: NsdServiceInfo) {
                    @Suppress("DEPRECATION")
                    manager.resolveService(
                        serviceInfo,
                        object : NsdManager.ResolveListener {
                            override fun onResolveFailed(info: NsdServiceInfo, errorCode: Int) = Unit
                            override fun onServiceResolved(info: NsdServiceInfo) {
                                @Suppress("DEPRECATION")
                                val host = info.host
                                val ip = (host as? Inet4Address)?.hostAddress ?: host?.hostAddress ?: return
                                val entry = DiscoveredLanServer(
                                    serviceName = info.serviceName,
                                    host = ip,
                                    port = info.port.takeIf { it > 0 } ?: 8080,
                                )
                                _uiState.update { state ->
                                    val updated = (state.discoveredLanServers.filterNot {
                                        it.host == entry.host && it.port == entry.port
                                    } + entry)
                                    state.copy(discoveredLanServers = updated)
                                }
                            }
                        },
                    )
                }
            }
            discoveryListener = listener
            manager.discoverServices("_rustdrive._tcp.", NsdManager.PROTOCOL_DNS_SD, listener)
        }
    }

    private fun stopMdnsDiscovery() {
        val manager = nsdManager
        val listener = discoveryListener
        if (manager != null && listener != null) {
            runCatching { manager.stopServiceDiscovery(listener) }
        }
        discoveryListener = null
    }

    override fun onCleared() {
        stopMdnsDiscovery()
        super.onCleared()
    }
}
