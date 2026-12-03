package com.rustdrive

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.rustdrive.core.data.ThemePreference
import com.rustdrive.feature.files.ConnectionPill
import com.rustdrive.feature.files.formatFileSize
import com.rustdrive.feature.monitor.NtfyHelper

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AccountSettingsScreen(
    onSignedOut: () -> Unit,
    modifier: Modifier = Modifier,
    viewModel: AccountSettingsViewModel = hiltViewModel(),
) {
    val state by viewModel.uiState.collectAsStateWithLifecycle()
    val context = LocalContext.current
    val snackbarHostState = remember { SnackbarHostState() }

    var showTunnelDialog by remember { mutableStateOf(false) }
    var showNtfyTopicDialog by remember { mutableStateOf(false) }
    var showSignOutConfirm by remember { mutableStateOf(false) }

    LaunchedEffect(state.message) {
        val msg = state.message ?: return@LaunchedEffect
        snackbarHostState.showSnackbar(msg)
        viewModel.clearMessage()
    }

    Scaffold(
        modifier = modifier.fillMaxSize(),
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = {
            TopAppBar(
                title = { Text("Tài khoản & Cài đặt") },
                actions = {
                    ConnectionPill(
                        route = state.connection.activeRoute,
                        modifier = Modifier.padding(end = 12.dp),
                    )
                },
            )
        },
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            // User & Storage Quota Card
            Card(
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                ),
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    val roleLabel = if (state.profile.userRole == "admin") "Quản trị viên" else "Thành viên"
                    Text(
                        text = "${state.profile.username.ifBlank { "RustDrive User" }} · $roleLabel",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        text = "Thiết bị: ${state.profile.deviceName}",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    val quota = state.quota
                    if (quota != null) {
                        val quotaText = if (quota.quotaBytes > 0L) {
                            "Bộ nhớ: ${formatFileSize(quota.usedBytes)} / ${formatFileSize(quota.quotaBytes)}"
                        } else {
                            "Đã dùng: ${formatFileSize(quota.usedBytes)} (Không giới hạn)"
                        }
                        Text(quotaText, style = MaterialTheme.typography.bodySmall)
                        if (quota.quotaBytes > 0L) {
                            LinearProgressIndicator(
                                progress = {
                                    (quota.usedBytes.toFloat() / quota.quotaBytes.toFloat()).coerceIn(0f, 1f)
                                },
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }
                    }
                }
            }

            // Server Connection & Priority Order
            Text("Kết nối Server", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
            Card(
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                ),
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text("Hồ sơ: ${state.profile.serverName}", style = MaterialTheme.typography.bodyMedium)
                    Text(
                        text = "Thứ tự ưu tiên (chạm để đẩy lên):",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        state.profile.priorityOrder.forEachIndexed { idx, route ->
                            FilterChip(
                                selected = state.connection.activeRoute == route,
                                onClick = { viewModel.moveRouteUp(route) },
                                label = { Text("${idx + 1}. ${route.displayLabel}") },
                            )
                        }
                    }
                    Text(
                        text = "Quick Tunnel: ${state.profile.endpoints.quickTunnel ?: "Chưa có"}",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    OutlinedButton(
                        onClick = { showTunnelDialog = true },
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Cập nhật URL từ liên kết ntfy")
                    }
                }
            }

            // ntfy Alerts
            Text("Cảnh báo & Thông báo (ntfy)", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "Topic: ${state.profile.ntfyTopic.ifBlank { "Chưa thiết lập" }}",
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    TextButton(onClick = { showNtfyTopicDialog = true }) {
                        Text("Đặt topic ntfy")
                    }
                }
                OutlinedButton(
                    onClick = { NtfyHelper.openNtfyTopic(context, state.profile.ntfyTopic) },
                    enabled = state.profile.ntfyTopic.isNotBlank(),
                ) {
                    Text("Mở ntfy")
                }
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Poll dự phòng mỗi 15 phút", style = MaterialTheme.typography.bodyMedium)
                Switch(
                    checked = state.profile.ntfyFallbackPollEnabled,
                    onCheckedChange = viewModel::setNtfyFallbackPoll,
                )
            }

            HorizontalDivider()

            // Security & Appearance
            Text("Bảo mật & Giao diện", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Khóa app bằng vân tay / khuôn mặt", style = MaterialTheme.typography.bodyMedium)
                Switch(
                    checked = state.profile.biometricLockEnabled,
                    enabled = state.canUseBiometrics,
                    onCheckedChange = viewModel::setBiometricLock,
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                ThemePreference.entries.forEach { pref ->
                    FilterChip(
                        selected = state.profile.themePreference == pref,
                        onClick = { viewModel.setThemePreference(pref) },
                        label = { Text(pref.label) },
                    )
                }
            }

            OutlinedButton(
                onClick = viewModel::clearCaches,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text("Dọn cache ảnh & offline (${formatFileSize(state.totalCacheBytes)})")
            }

            TextButton(
                onClick = { showSignOutConfirm = true },
                colors = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.error),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text("Đăng xuất & Hủy ghép thiết bị")
            }
        }
    }

    if (showTunnelDialog) {
        var input by remember { mutableStateOf(state.profile.endpoints.quickTunnel.orEmpty()) }
        AlertDialog(
            onDismissRequest = { showTunnelDialog = false },
            title = { Text("Cập nhật Quick Tunnel URL") },
            text = {
                OutlinedTextField(
                    value = input,
                    onValueChange = { input = it },
                    label = { Text("Dán liên kết hoặc tin nhắn từ ntfy") },
                    placeholder = { Text("https://ocean-pine-92.trycloudflare.com") },
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                Button(onClick = {
                    viewModel.updateQuickTunnelUrl(input)
                    showTunnelDialog = false
                }) { Text("Cập nhật") }
            },
            dismissButton = {
                TextButton(onClick = { showTunnelDialog = false }) { Text("Hủy") }
            },
        )
    }

    if (showNtfyTopicDialog) {
        var topic by remember { mutableStateOf(state.profile.ntfyTopic) }
        AlertDialog(
            onDismissRequest = { showNtfyTopicDialog = false },
            title = { Text("Topic ntfy cảnh báo NAS") },
            text = {
                OutlinedTextField(
                    value = topic,
                    onValueChange = { topic = it },
                    label = { Text("Tên topic (ví dụ: rd-9f3a8c...)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                Button(onClick = {
                    viewModel.setNtfyTopic(topic)
                    showNtfyTopicDialog = false
                }) { Text("Lưu") }
            },
            dismissButton = {
                TextButton(onClick = { showNtfyTopicDialog = false }) { Text("Hủy") }
            },
        )
    }

    if (showSignOutConfirm) {
        AlertDialog(
            onDismissRequest = { showSignOutConfirm = false },
            title = { Text("Hủy ghép thiết bị?") },
            text = { Text("Token thiết bị trong Android Keystore sẽ bị xóa và thu hồi trên NAS.") },
            confirmButton = {
                Button(
                    onClick = {
                        showSignOutConfirm = false
                        viewModel.signOutAndUnpair(onSignedOut)
                    },
                    colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.error),
                ) { Text("Đăng xuất") }
            },
            dismissButton = {
                TextButton(onClick = { showSignOutConfirm = false }) { Text("Hủy") }
            },
        )
    }
}
