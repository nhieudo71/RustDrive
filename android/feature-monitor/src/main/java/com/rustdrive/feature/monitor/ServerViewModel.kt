package com.rustdrive.feature.monitor

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.rustdrive.core.network.ConnectionManager
import com.rustdrive.core.network.ConnectionState
import com.rustdrive.core.network.RustDriveApi
import com.rustdrive.core.network.dto.AlertRule
import com.rustdrive.core.network.dto.ConnectivityStatus
import com.rustdrive.core.network.dto.MetricsHistoryPoint
import com.rustdrive.core.network.dto.SystemStats
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import javax.inject.Inject

data class ServerMonitorUiState(
    val stats: SystemStats? = null,
    val history: List<MetricsHistoryPoint> = emptyList(),
    val connectivity: ConnectivityStatus? = null,
    val alerts: List<AlertRule> = emptyList(),
    val selectedRange: String = "24h",
    val isAdminDenied: Boolean = false,
    val isLoading: Boolean = false,
    val errorMessage: String? = null,
)

@HiltViewModel
class ServerViewModel @Inject constructor(
    private val api: RustDriveApi,
    val connectionManager: ConnectionManager,
) : ViewModel() {

    private val _uiState = MutableStateFlow(ServerMonitorUiState())
    val uiState: StateFlow<ServerMonitorUiState> = _uiState.asStateFlow()

    val connectionState: StateFlow<ConnectionState> = connectionManager.state

    init {
        refresh()
        viewModelScope.launch {
            while (isActive) {
                delay(5000L)
                if (!_uiState.value.isAdminDenied) {
                    fetchStatsSilently()
                }
            }
        }
    }

    fun selectRange(range: String) {
        _uiState.update { it.copy(selectedRange = range) }
        refresh()
    }

    fun refresh() {
        viewModelScope.launch {
            _uiState.update { it.copy(isLoading = true, errorMessage = null) }
            runCatching {
                val statsResp = api.getSystemStats()
                if (statsResp.code() == 403) {
                    _uiState.update {
                        it.copy(
                            isAdminDenied = true,
                            isLoading = false,
                            errorMessage = null,
                        )
                    }
                    return@launch
                }
                val stats = statsResp.body()
                val history = api.getSystemHistory(_uiState.value.selectedRange).body().orEmpty()
                val conn = api.getSystemConnectivity().body()
                val alerts = api.getSystemAlerts().body().orEmpty()
                _uiState.update {
                    it.copy(
                        stats = stats,
                        history = history,
                        connectivity = conn,
                        alerts = alerts,
                        isAdminDenied = false,
                        isLoading = false,
                    )
                }
            }.onFailure { err ->
                _uiState.update {
                    it.copy(
                        isLoading = false,
                        errorMessage = err.message ?: "Không tải được telemetry từ server",
                    )
                }
            }
        }
    }

    private suspend fun fetchStatsSilently() {
        runCatching {
            val resp = api.getSystemStats()
            if (resp.code() == 403) {
                _uiState.update { it.copy(isAdminDenied = true) }
            } else {
                resp.body()?.let { stats ->
                    _uiState.update { it.copy(stats = stats, isAdminDenied = false) }
                }
            }
        }
    }
}
