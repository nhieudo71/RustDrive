package com.rustdrive.feature.monitor

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SshScreen(
    lanHost: String?,
    tailscaleHost: String?,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val snackbarHostState = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    var showKeyGuideDialog by remember { mutableStateOf(false) }

    val lanCmd = "ssh user@${lanHost ?: "nas"}"
    val tsCmd = "ssh user@${tailscaleHost ?: "nas-ts"}"
    val keygenCmd = "ssh-keygen -t ed25519 -C \"android-rustdrive\""

    fun copyText(label: String, value: String) {
        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        cm.setPrimaryClip(ClipData.newPlainText(label, value))
        scope.launch { snackbarHostState.showSnackbar("Đã sao chép: $value") }
    }

    Scaffold(
        modifier = modifier.fillMaxSize(),
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = {
            TopAppBar(
                title = { Text("Truy cập SSH tới Server") },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Quay lại")
                    }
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
            Surface(
                color = MaterialTheme.colorScheme.primaryContainer,
                shape = MaterialTheme.shapes.medium,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(modifier = Modifier.padding(12.dp)) {
                    Text(
                        text = "🔒 Bảo mật: Chỉ dùng khóa ed25519",
                        style = MaterialTheme.typography.titleSmall,
                        color = MaterialTheme.colorScheme.onPrimaryContainer,
                    )
                    Text(
                        text = "Mạng cho phép: LAN & Tailscale (ufw chặn cổng 22 từ Internet).",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onPrimaryContainer,
                    )
                }
            }

            SshCommandCard(
                title = "1. Khi ở nhà (Mạng LAN)",
                command = lanCmd,
                subtitle = "${lanHost ?: "192.168.1.x"} · cổng 22",
                onCopy = { copyText("SSH LAN", lanCmd) },
            )

            SshCommandCard(
                title = "2. Khi ở ngoài (Qua Tailscale)",
                command = tsCmd,
                subtitle = "${tailscaleHost ?: "nas.tailnet.ts.net"} · Tailscale SSH",
                onCopy = { copyText("SSH Tailscale", tsCmd) },
            )

            HorizontalDivider()

            Text(
                text = "Mở nhanh ứng dụng SSH",
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
            )

            Button(
                onClick = {
                    val launchTermius = context.packageManager.getLaunchIntentForPackage("com.server.auditor.ssh.client")
                        ?: Intent(Intent.ACTION_VIEW, Uri.parse("https://play.google.com/store/apps/details?id=com.server.auditor.ssh.client"))
                    launchTermius.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    runCatching { context.startActivity(launchTermius) }
                },
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text("🚀 Mở Termius (Deeplink)")
            }

            OutlinedButton(
                onClick = {
                    val launchTermux = context.packageManager.getLaunchIntentForPackage("com.termux")
                    if (launchTermux != null) {
                        launchTermux.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                        context.startActivity(launchTermux)
                    } else {
                        showKeyGuideDialog = true
                    }
                },
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text("🐧 Mở Termux / Xem hướng dẫn")
            }

            HorizontalDivider()

            Text(
                text = "Quản lý khóa SSH ed25519",
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
            )
            OutlinedButton(
                onClick = { showKeyGuideDialog = true },
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text("🔑 Xem hướng dẫn tạo & xuất Public Key")
            }
            Text(
                text = "ℹ Terminal SSH tích hợp sẽ có ở phiên bản v1.x.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }

    if (showKeyGuideDialog) {
        AlertDialog(
            onDismissRequest = { showKeyGuideDialog = false },
            title = { Text("Hướng dẫn khóa ed25519 (Termux / Termius)") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        text = "1. Trong Termux, cài OpenSSH và tạo khóa ed25519:",
                        style = MaterialTheme.typography.bodySmall,
                    )
                    Text(
                        text = "pkg install openssh && $keygenCmd",
                        fontFamily = FontFamily.Monospace,
                        style = MaterialTheme.typography.bodySmall,
                    )
                    Text(
                        text = "2. Sao chép nội dung ~/.ssh/id_ed25519.pub và dán vào ~/.ssh/authorized_keys trên laptop NAS.",
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
            },
            confirmButton = {
                Button(onClick = {
                    copyText("ssh-keygen", keygenCmd)
                    showKeyGuideDialog = false
                }) {
                    Text("Copy lệnh ssh-keygen")
                }
            },
            dismissButton = {
                TextButton(onClick = { showKeyGuideDialog = false }) { Text("Đóng") }
            },
        )
    }
}

@Composable
private fun SshCommandCard(
    title: String,
    command: String,
    subtitle: String,
    onCopy: () -> Unit,
) {
    Card(
        colors = CardDefaults.cardColors(
            containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
        ),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Text(title, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Medium)
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = command,
                    fontFamily = FontFamily.Monospace,
                    style = MaterialTheme.typography.bodyMedium,
                    modifier = Modifier.weight(1f),
                )
                FilledTonalButton(onClick = onCopy) {
                    Text("Copy")
                }
            }
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}
