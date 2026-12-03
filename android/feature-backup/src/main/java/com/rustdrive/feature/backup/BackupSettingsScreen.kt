package com.rustdrive.feature.backup

import androidx.compose.foundation.clickable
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
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BackupSettingsScreen(
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    viewModel: BackupViewModel = hiltViewModel(),
) {
    val state by viewModel.uiState.collectAsStateWithLifecycle()
    val profile = state.profile

    LaunchedEffect(Unit) {
        if (state.albums.isEmpty()) {
            viewModel.refreshLocalMedia()
        }
    }

    Scaffold(
        modifier = modifier.fillMaxSize(),
        topBar = {
            TopAppBar(
                title = { Text("Cài đặt Tự động Sao lưu") },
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
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "Tự động sao lưu ảnh & video",
                        style = MaterialTheme.typography.titleMedium,
                    )
                    Text(
                        text = "Chống trùng SHA-256 trước khi đẩy lên NAS",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                Switch(
                    checked = profile.backupEnabled,
                    onCheckedChange = viewModel::setBackupEnabled,
                )
            }

            HorizontalDivider()

            Text(
                text = "Thư mục nguồn (MediaStore)",
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
            )
            val displayAlbums = if (state.albums.isNotEmpty()) {
                state.albums
            } else {
                listOf(
                    MediaAlbumSummary("Camera", 0),
                    MediaAlbumSummary("Screenshots", 0),
                )
            }
            displayAlbums.forEach { album ->
                val checked = album.bucketName in profile.backupSelectedBuckets
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { viewModel.toggleAlbum(album.bucketName) }
                        .padding(vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(
                            checked = checked,
                            onCheckedChange = { viewModel.toggleAlbum(album.bucketName) },
                        )
                        Text(album.bucketName, style = MaterialTheme.typography.bodyMedium)
                    }
                    if (album.count > 0) {
                        Text(
                            text = "${album.count}",
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }

            HorizontalDivider()

            Text(
                text = "Điều kiện chạy nền (WorkManager)",
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Chỉ tải lên qua Wi-Fi", style = MaterialTheme.typography.bodyMedium)
                Switch(
                    checked = profile.backupWifiOnly,
                    onCheckedChange = viewModel::setWifiOnly,
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Chỉ sao lưu khi đang cắm sạc", style = MaterialTheme.typography.bodyMedium)
                Switch(
                    checked = profile.backupChargingOnly,
                    onCheckedChange = viewModel::setChargingOnly,
                )
            }

            HorizontalDivider()

            Text(
                text = "Quản lý bản gốc trên điện thoại",
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
            )
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { viewModel.setDeleteOriginal(false) },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                RadioButton(
                    selected = !profile.backupDeleteOriginal,
                    onClick = { viewModel.setDeleteOriginal(false) },
                )
                Text("Giữ lại bản gốc trên máy", style = MaterialTheme.typography.bodyMedium)
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { viewModel.setDeleteOriginal(true) },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                RadioButton(
                    selected = profile.backupDeleteOriginal,
                    onClick = { viewModel.setDeleteOriginal(true) },
                )
                Text(
                    text = "Xóa bản gốc sau khi khớp SHA-256 trên NAS",
                    style = MaterialTheme.typography.bodyMedium,
                )
            }

            HorizontalDivider()

            Text(
                text = "Thư mục đích trên NAS: /Ảnh sao lưu",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )

            Button(
                onClick = {
                    viewModel.triggerBackupNow()
                    onBack()
                },
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text("Quét & Sao lưu ngay bây giờ")
            }
        }
    }
}
