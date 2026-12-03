package com.rustdrive

import android.content.Context
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.work.WorkManager
import com.rustdrive.core.data.BiometricLockManager
import com.rustdrive.core.data.DriveRepository
import com.rustdrive.core.data.ServerProfile
import com.rustdrive.core.data.ServerProfileStore
import com.rustdrive.core.data.ThemePreference
import com.rustdrive.core.network.ConnectionManager
import com.rustdrive.core.network.ConnectionState
import com.rustdrive.core.network.EndpointRoute
import com.rustdrive.core.network.QuickTunnelUrlValidator
import com.rustdrive.core.network.dto.StorageQuota
import com.rustdrive.feature.monitor.NtfyAlertWorker
import com.rustdrive.feature.monitor.NtfyHelper
import dagger.hilt.android.lifecycle.HiltViewModel
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import javax.inject.Inject

data class AccountUiState(
    val profile: ServerProfile = ServerProfile(),
    val connection: ConnectionState = ConnectionState(),
    val quota: StorageQuota? = null,
    val totalCacheBytes: Long = 0L,
    val canUseBiometrics: Boolean = false,
    val message: String? = null,
)

@HiltViewModel
class AccountSettingsViewModel @Inject constructor(
    @ApplicationContext private val context: Context,
    private val repository: DriveRepository,
    private val profileStore: ServerProfileStore,
    private val connectionManager: ConnectionManager,
    private val biometricLockManager: BiometricLockManager,
    private val workManager: WorkManager,
) : ViewModel() {

    private val quotaFlow = MutableStateFlow<StorageQuota?>(null)
    private val cacheBytesFlow = MutableStateFlow(0L)
    private val messageFlow = MutableStateFlow<String?>(null)

    val uiState: StateFlow<AccountUiState> = combine(
        profileStore.profileFlow,
        connectionManager.state,
        quotaFlow,
        cacheBytesFlow,
        messageFlow,
    ) { profile, conn, quota, cacheBytes, msg ->
        AccountUiState(
            profile = profile,
            connection = conn,
            quota = quota,
            totalCacheBytes = cacheBytes,
            canUseBiometrics = biometricLockManager.canAuthenticate(),
            message = msg,
        )
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5000), AccountUiState())

    init {
        refresh()
    }

    fun refresh() {
        viewModelScope.launch {
            quotaFlow.value = repository.getMyStorageQuota()
            cacheBytesFlow.value = computeCacheBytes()
        }
    }

    private suspend fun computeCacheBytes(): Long = withContext(Dispatchers.IO) {
        val offlineDir = File(context.filesDir, "offline")
        val imageCache = File(context.cacheDir, "image_cache")
        dirSize(offlineDir) + dirSize(imageCache)
    }

    private fun dirSize(dir: File): Long {
        if (!dir.exists()) return 0L
        return dir.walkTopDown().filter { it.isFile }.sumOf { it.length() }
    }

    fun moveRouteUp(route: EndpointRoute) {
        viewModelScope.launch {
            val current = profileStore.current().priorityOrder.toMutableList()
            val idx = current.indexOf(route)
            if (idx > 0) {
                current[idx] = current[idx - 1]
                current[idx - 1] = route
                profileStore.updatePriorityOrder(current)
                connectionManager.updatePriorityOrder(current)
            }
        }
    }

    fun updateQuickTunnelUrl(rawInput: String) {
        val extracted = NtfyHelper.extractQuickTunnelUrl(rawInput) ?: rawInput.trim()
        val validated = QuickTunnelUrlValidator.isValid(extracted)
        if (validated == null) {
            messageFlow.value = "URL Quick Tunnel không hợp lệ (chỉ chấp nhận https://*.trycloudflare.com)"
            return
        }
        viewModelScope.launch {
            profileStore.updateQuickTunnelUrl(validated)
            val state = connectionManager.updateQuickTunnelUrl(validated)
            messageFlow.value = "Đã cập nhật Quick Tunnel (${state.activeRoute.displayLabel})"
        }
    }

    fun setNtfyTopic(topic: String) {
        viewModelScope.launch {
            profileStore.setNtfyTopic(topic)
            messageFlow.value = "Đã lưu ntfy topic"
        }
    }

    fun setNtfyFallbackPoll(enabled: Boolean) {
        viewModelScope.launch {
            profileStore.setNtfyFallbackPoll(enabled)
            NtfyAlertWorker.schedule(workManager, enabled)
        }
    }

    fun setBiometricLock(enabled: Boolean) {
        viewModelScope.launch {
            profileStore.setBiometricLock(enabled)
        }
    }

    fun setThemePreference(theme: ThemePreference) {
        viewModelScope.launch {
            profileStore.setThemePreference(theme)
        }
    }

    fun clearCaches() {
        viewModelScope.launch {
            repository.clearAllCaches()
            cacheBytesFlow.value = computeCacheBytes()
            messageFlow.update { "Đã dọn bộ nhớ đệm ảnh và tệp Offline" }
        }
    }

    fun signOutAndUnpair(onSignedOut: () -> Unit) {
        viewModelScope.launch {
            repository.unpairAndSignOut()
            onSignedOut()
        }
    }

    fun clearMessage() {
        messageFlow.value = null
    }
}
