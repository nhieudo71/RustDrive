package com.rustdrive.feature.files

import android.net.Uri
import android.provider.OpenableColumns
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.rustdrive.core.data.DriveNode
import com.rustdrive.core.data.DriveRepository
import com.rustdrive.core.network.ConnectionManager

data class SharedUriPreview(
    val uri: Uri,
    val name: String,
    val sizeBytes: Long,
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ShareIntentBottomSheet(
    uris: List<Uri>,
    repository: DriveRepository,
    connectionManager: ConnectionManager,
    onDismiss: () -> Unit,
    onUploadStarted: (Int) -> Unit,
) {
    val context = LocalContext.current
    var rootFolders by remember { mutableStateOf<List<DriveNode>>(emptyList()) }
    var selectedFolder by remember { mutableStateOf<DriveNode?>(null) }
    var folderMenuExpanded by remember { mutableStateOf(false) }

    val resolvedItems = remember(uris) {
        uris.map { uri ->
            var name = "shared_file"
            var size = 0L
            context.contentResolver.query(
                uri,
                arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE),
                null,
                null,
                null,
            )?.use { c ->
                if (c.moveToFirst()) {
                    val nIdx = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    val sIdx = c.getColumnIndex(OpenableColumns.SIZE)
                    if (nIdx >= 0) name = c.getString(nIdx) ?: name
                    if (sIdx >= 0 && !c.isNull(sIdx)) size = c.getLong(sIdx)
                }
            }
            SharedUriPreview(uri = uri, name = name, sizeBytes = size)
        }
    }

    LaunchedEffect(Unit) {
        runCatching {
            repository.listChildren(parentId = null).items.filter { it.isFolder }
        }.onSuccess { folders ->
            rootFolders = folders
        }
    }

    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                text = "Tải lên RustDrive",
                style = MaterialTheme.typography.headlineSmall,
                fontWeight = FontWeight.SemiBold,
            )
            Text(
                text = "Tệp đã nhận từ ứng dụng khác (${resolvedItems.size})",
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )

            Card(
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                ),
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    resolvedItems.take(5).forEach { item ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(
                                text = item.name,
                                style = MaterialTheme.typography.bodyMedium,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f),
                            )
                            Text(
                                text = formatFileSize(item.sizeBytes),
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                    if (resolvedItems.size > 5) {
                        Text(
                            text = "... và ${resolvedItems.size - 5} tệp khác",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }

            ExposedDropdownMenuBox(
                expanded = folderMenuExpanded,
                onExpandedChange = { folderMenuExpanded = it },
            ) {
                OutlinedTextField(
                    value = selectedFolder?.name ?: "Drive của tôi (Thư mục gốc)",
                    onValueChange = {},
                    readOnly = true,
                    label = { Text("Lưu vào thư mục") },
                    trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(expanded = folderMenuExpanded) },
                    modifier = Modifier
                        .fillMaxWidth()
                        .menuAnchor(),
                )
                ExposedDropdownMenu(
                    expanded = folderMenuExpanded,
                    onDismissRequest = { folderMenuExpanded = false },
                ) {
                    DropdownMenuItem(
                        text = { Text("Drive của tôi (Thư mục gốc)") },
                        onClick = {
                            selectedFolder = null
                            folderMenuExpanded = false
                        },
                    )
                    rootFolders.forEach { folder ->
                        DropdownMenuItem(
                            text = { Text("📁 ${folder.name}") },
                            onClick = {
                                selectedFolder = folder
                                folderMenuExpanded = false
                            },
                        )
                    }
                }
            }

            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text("Kết nối:", style = MaterialTheme.typography.bodySmall)
                ConnectionPill(route = connectionManager.state.value.activeRoute)
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                OutlinedButton(
                    onClick = onDismiss,
                    modifier = Modifier.weight(1f),
                ) { Text("Hủy") }

                Button(
                    onClick = {
                        resolvedItems.forEach { item ->
                            repository.enqueueUpload(
                                uri = item.uri,
                                parentId = selectedFolder?.id,
                                filename = item.name,
                            )
                        }
                        onUploadStarted(resolvedItems.size)
                    },
                    modifier = Modifier.weight(1f),
                ) {
                    Text("Tải lên ngay (${resolvedItems.size})")
                }
            }
        }
    }
}
