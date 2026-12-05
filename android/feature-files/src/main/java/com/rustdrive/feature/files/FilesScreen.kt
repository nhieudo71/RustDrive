package com.rustdrive.feature.files

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.List
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coil.compose.AsyncImage
import com.rustdrive.core.data.DriveNode
import java.io.File

@OptIn(ExperimentalMaterial3Api::class, ExperimentalFoundationApi::class)
@Composable
fun FilesScreen(
    modifier: Modifier = Modifier,
    onOpenPreview: (DriveNode) -> Unit = {},
    viewModel: FilesViewModel = hiltViewModel(),
) {
    val state by viewModel.uiState.collectAsStateWithLifecycle()
    val connState by viewModel.connectionState.collectAsStateWithLifecycle()
    val context = LocalContext.current
    val snackbarHostState = remember { SnackbarHostState() }

    var showFabSheet by remember { mutableStateOf(false) }
    var showCreateFolderDialog by remember { mutableStateOf(false) }
    var actionNode by remember { mutableStateOf<DriveNode?>(null) }
    var renameTarget by remember { mutableStateOf<DriveNode?>(null) }
    var moveTarget by remember { mutableStateOf<DriveNode?>(null) }
    var shareTarget by remember { mutableStateOf<DriveNode?>(null) }
    var showSortMenu by remember { mutableStateOf(false) }
    var pendingPhotoUri by remember { mutableStateOf<Uri?>(null) }

    BackHandler(enabled = state.selectedIds.isNotEmpty() || state.breadcrumbs.size > 1) {
        if (state.selectedIds.isNotEmpty()) {
            viewModel.clearSelection()
        } else {
            viewModel.navigateUp()
        }
    }

    LaunchedEffect(state.message) {
        val msg = state.message ?: return@LaunchedEffect
        snackbarHostState.showSnackbar(msg)
        viewModel.clearMessage()
    }

    val filePickerLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenMultipleDocuments(),
    ) { uris ->
        uris.forEach { uri -> viewModel.enqueueUpload(uri) }
    }

    val cameraLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.TakePicture(),
    ) { success ->
        val uri = pendingPhotoUri
        if (success && uri != null) {
            viewModel.enqueueUpload(uri, filename = "IMG_${System.currentTimeMillis()}.jpg", mime = "image/jpeg")
        }
        pendingPhotoUri = null
    }

    Scaffold(
        modifier = modifier.fillMaxSize(),
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = {
            if (state.selectedIds.isNotEmpty()) {
                TopAppBar(
                    title = { Text("${state.selectedIds.size} đã chọn") },
                    navigationIcon = {
                        IconButton(onClick = viewModel::clearSelection) {
                            Icon(Icons.Default.Close, contentDescription = "Bỏ chọn")
                        }
                    },
                    actions = {
                        IconButton(onClick = viewModel::saveSelectedOffline) {
                            Icon(RustDriveIcons.Download, contentDescription = "Lưu Offline")
                        }
                        IconButton(onClick = viewModel::starSelected) {
                            Icon(Icons.Default.Star, contentDescription = "Gắn sao")
                        }
                        IconButton(onClick = viewModel::trashSelected) {
                            Icon(Icons.Default.Delete, contentDescription = "Xóa")
                        }
                    },
                )
            }
        },
        floatingActionButton = {
            if (state.section != DriveSection.TRASH) {
                FloatingActionButton(
                    onClick = { showFabSheet = true },
                    containerColor = MaterialTheme.colorScheme.secondary,
                    contentColor = MaterialTheme.colorScheme.onSecondary,
                ) {
                    Icon(Icons.Default.Add, contentDescription = "Tải lên hoặc tạo mới")
                }
            }
        },
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
        ) {
            // Search Bar + Connection Pill
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedTextField(
                    value = state.searchQuery,
                    onValueChange = viewModel::onSearchQueryChange,
                    placeholder = { Text("Tìm trong RustDrive...") },
                    leadingIcon = { Icon(Icons.Default.Search, contentDescription = null) },
                    trailingIcon = {
                        if (state.searchQuery.isNotEmpty()) {
                            IconButton(onClick = { viewModel.onSearchQueryChange("") }) {
                                Icon(Icons.Default.Close, contentDescription = "Xóa tìm kiếm")
                            }
                        }
                    },
                    singleLine = true,
                    shape = MaterialTheme.shapes.extraLarge,
                    modifier = Modifier.weight(1f),
                )
                ConnectionPill(route = connState.activeRoute)
            }

            // Section Chips (All / Starred / Recent / Trash)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                DriveSection.entries.forEach { sec ->
                    FilterChip(
                        selected = state.section == sec,
                        onClick = { viewModel.selectSection(sec) },
                        label = { Text(sec.label) },
                    )
                }
                if (state.section == DriveSection.TRASH && state.items.isNotEmpty()) {
                    TextButton(onClick = viewModel::emptyTrash) {
                        Text("Dọn thùng rác", color = MaterialTheme.colorScheme.error)
                    }
                }
            }

            // Breadcrumbs + View/Sort controls
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .horizontalScroll(rememberScrollState()),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    state.breadcrumbs.forEachIndexed { idx, crumb ->
                        if (idx > 0) {
                            Text(" › ", color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                        TextButton(onClick = { viewModel.navigateToBreadcrumb(idx) }) {
                            Text(
                                text = crumb.name,
                                fontWeight = if (idx == state.breadcrumbs.lastIndex) FontWeight.SemiBold else FontWeight.Normal,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
                IconButton(onClick = viewModel::toggleViewMode) {
                    Icon(
                        imageVector = if (state.isGridView) Icons.Default.List else RustDriveIcons.GridView,
                        contentDescription = "Đổi chế độ hiển thị",
                    )
                }
                Box {
                    IconButton(onClick = { showSortMenu = true }) {
                        Icon(Icons.Default.MoreVert, contentDescription = "Sắp xếp")
                    }
                    DropdownMenu(
                        expanded = showSortMenu,
                        onDismissRequest = { showSortMenu = false },
                    ) {
                        DropdownMenuItem(
                            text = { Text("Tên (${state.sortOrder})") },
                            onClick = {
                                showSortMenu = false
                                viewModel.changeSort("name")
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Ngày sửa (${state.sortOrder})") },
                            onClick = {
                                showSortMenu = false
                                viewModel.changeSort("updated_at")
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Dung lượng (${state.sortOrder})") },
                            onClick = {
                                showSortMenu = false
                                viewModel.changeSort("size_bytes")
                            },
                        )
                    }
                }
            }

            // Offline Cache Banner
            if (state.fromCache) {
                Surface(
                    color = MaterialTheme.colorScheme.errorContainer,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            Icons.Default.Warning,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.onErrorContainer,
                            modifier = Modifier.size(18.dp),
                        )
                        Text(
                            text = "Đang xem dữ liệu lưu đệm — Không có kết nối",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onErrorContainer,
                        )
                    }
                }
            }

            PullToRefreshBox(
                isRefreshing = state.isRefreshing,
                onRefresh = viewModel::refresh,
                modifier = Modifier.weight(1f),
            ) {
                if (state.items.isEmpty() && !state.isRefreshing) {
                    Box(
                        modifier = Modifier.fillMaxSize(),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = "Thư mục trống",
                            style = MaterialTheme.typography.bodyLarge,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                } else if (state.isGridView) {
                    LazyVerticalGrid(
                        columns = GridCells.Adaptive(minSize = 156.dp),
                        contentPadding = PaddingValues(12.dp),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                        modifier = Modifier.fillMaxSize(),
                    ) {
                        itemsIndexed(
                            items = state.items,
                            key = { _, item -> item.id },
                        ) { idx, node ->
                            if (idx >= state.items.lastIndex - 6 && state.hasMore) {
                                LaunchedEffect(state.nextCursor) { viewModel.loadMore() }
                            }
                            DriveGridItem(
                                node = node,
                                thumbnailUrl = if (node.hasThumbnail) viewModel.connectionManager.buildNodeThumbnailUrl(node.id, 256) else null,
                                selected = node.id in state.selectedIds,
                                onClick = {
                                    if (state.selectedIds.isNotEmpty()) {
                                        viewModel.toggleSelection(node.id)
                                    } else if (node.isFolder) {
                                        viewModel.openFolder(node)
                                    } else {
                                        onOpenPreview(node)
                                    }
                                },
                                onLongClick = { viewModel.toggleSelection(node.id) },
                                onMoreClick = { actionNode = node },
                            )
                        }
                        if (state.isLoadingMore) {
                            item(span = { GridItemSpan(maxLineSpan) }) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(16.dp),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    CircularProgressIndicator(modifier = Modifier.size(24.dp))
                                }
                            }
                        }
                    }
                } else {
                    LazyColumn(
                        contentPadding = PaddingValues(vertical = 8.dp),
                        modifier = Modifier.fillMaxSize(),
                    ) {
                        itemsIndexed(
                            items = state.items,
                            key = { _, item -> item.id },
                        ) { idx, node ->
                            if (idx >= state.items.lastIndex - 6 && state.hasMore) {
                                LaunchedEffect(state.nextCursor) { viewModel.loadMore() }
                            }
                            DriveListItem(
                                node = node,
                                thumbnailUrl = if (node.hasThumbnail) viewModel.connectionManager.buildNodeThumbnailUrl(node.id, 256) else null,
                                selected = node.id in state.selectedIds,
                                onClick = {
                                    if (state.selectedIds.isNotEmpty()) {
                                        viewModel.toggleSelection(node.id)
                                    } else if (node.isFolder) {
                                        viewModel.openFolder(node)
                                    } else {
                                        onOpenPreview(node)
                                    }
                                },
                                onLongClick = { viewModel.toggleSelection(node.id) },
                                onMoreClick = { actionNode = node },
                            )
                        }
                    }
                }
            }
        }
    }

    // FAB Action Bottom Sheet
    if (showFabSheet) {
        ModalBottomSheet(onDismissRequest = { showFabSheet = false }) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 24.dp),
            ) {
                ListItem(
                    headlineContent = { Text("Tải tệp lên") },
                    leadingContent = { Icon(RustDriveIcons.Upload, contentDescription = null) },
                    modifier = Modifier.combinedClickable(
                        onClick = {
                            showFabSheet = false
                            filePickerLauncher.launch(arrayOf("*/*"))
                        },
                    ),
                )
                ListItem(
                    headlineContent = { Text("Tạo thư mục mới") },
                    leadingContent = { Icon(RustDriveIcons.Folder, contentDescription = null) },
                    modifier = Modifier.combinedClickable(
                        onClick = {
                            showFabSheet = false
                            showCreateFolderDialog = true
                        },
                    ),
                )
                ListItem(
                    headlineContent = { Text("Chụp ảnh & tải lên ngay") },
                    leadingContent = { Icon(RustDriveIcons.Camera, contentDescription = null) },
                    modifier = Modifier.combinedClickable(
                        onClick = {
                            showFabSheet = false
                            val camDir = File(context.cacheDir, "camera").apply { mkdirs() }
                            val photoFile = File(camDir, "capture_${System.currentTimeMillis()}.jpg")
                            val uri = FileProvider.getUriForFile(
                                context,
                                "${context.packageName}.fileprovider",
                                photoFile,
                            )
                            pendingPhotoUri = uri
                            cameraLauncher.launch(uri)
                        },
                    ),
                )
            }
        }
    }

    // Item Overflow Bottom Sheet
    actionNode?.let { node ->
        ModalBottomSheet(onDismissRequest = { actionNode = null }) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 24.dp),
            ) {
                Text(
                    text = node.name,
                    style = MaterialTheme.typography.titleMedium,
                    modifier = Modifier.padding(horizontal = 20.dp, vertical = 8.dp),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                if (state.section == DriveSection.TRASH) {
                    ListItem(
                        headlineContent = { Text("Khôi phục") },
                        modifier = Modifier.combinedClickable {
                            actionNode = null
                            viewModel.restoreNode(node)
                        },
                    )
                    ListItem(
                        headlineContent = { Text("Xóa vĩnh viễn", color = MaterialTheme.colorScheme.error) },
                        leadingContent = { Icon(Icons.Default.Delete, contentDescription = null, tint = MaterialTheme.colorScheme.error) },
                        modifier = Modifier.combinedClickable {
                            actionNode = null
                            viewModel.trashOrDeleteNode(node, permanent = true)
                        },
                    )
                } else {
                    if (!node.isFolder) {
                        ListItem(
                            headlineContent = { Text("Xem trước") },
                            modifier = Modifier.combinedClickable {
                                actionNode = null
                                onOpenPreview(node)
                            },
                        )
                        ListItem(
                            headlineContent = { Text("Lưu Offline (Room)") },
                            leadingContent = { Icon(RustDriveIcons.Download, contentDescription = null) },
                            modifier = Modifier.combinedClickable {
                                actionNode = null
                                viewModel.saveOffline(node)
                            },
                        )
                    }
                    ListItem(
                        headlineContent = { Text("Chia sẻ liên kết") },
                        leadingContent = { Icon(Icons.Default.Share, contentDescription = null) },
                        modifier = Modifier.combinedClickable {
                            actionNode = null
                            shareTarget = node
                        },
                    )
                    ListItem(
                        headlineContent = { Text(if (node.starred) "Bỏ gắn sao" else "Gắn sao") },
                        leadingContent = { Icon(Icons.Default.Star, contentDescription = null) },
                        modifier = Modifier.combinedClickable {
                            actionNode = null
                            viewModel.toggleStar(node)
                        },
                    )
                    ListItem(
                        headlineContent = { Text("Đổi tên") },
                        leadingContent = { Icon(Icons.Default.Edit, contentDescription = null) },
                        modifier = Modifier.combinedClickable {
                            actionNode = null
                            renameTarget = node
                        },
                    )
                    ListItem(
                        headlineContent = { Text("Di chuyển") },
                        leadingContent = { Icon(RustDriveIcons.Folder, contentDescription = null) },
                        modifier = Modifier.combinedClickable {
                            actionNode = null
                            moveTarget = node
                        },
                    )
                    ListItem(
                        headlineContent = { Text("Xóa vào thùng rác", color = MaterialTheme.colorScheme.error) },
                        leadingContent = { Icon(Icons.Default.Delete, contentDescription = null, tint = MaterialTheme.colorScheme.error) },
                        modifier = Modifier.combinedClickable {
                            actionNode = null
                            viewModel.trashOrDeleteNode(node, permanent = false)
                        },
                    )
                }
            }
        }
    }

    if (showCreateFolderDialog) {
        InputNameDialog(
            title = "Tạo thư mục mới",
            initialValue = "",
            confirmLabel = "Tạo",
            onDismiss = { showCreateFolderDialog = false },
            onConfirm = { name ->
                showCreateFolderDialog = false
                viewModel.createFolder(name)
            },
        )
    }

    renameTarget?.let { target ->
        InputNameDialog(
            title = "Đổi tên",
            initialValue = target.name,
            confirmLabel = "Lưu",
            onDismiss = { renameTarget = null },
            onConfirm = { newName ->
                renameTarget = null
                viewModel.renameNode(target.id, newName)
            },
        )
    }

    moveTarget?.let { target ->
        MoveNodeDialog(
            node = target,
            siblingFolders = state.items.filter { it.isFolder && it.id != target.id },
            onDismiss = { moveTarget = null },
            onMoveToRoot = {
                moveTarget = null
                viewModel.moveNodeToRootOrParent(target.id, null)
            },
            onMoveToFolder = { folderId ->
                moveTarget = null
                viewModel.moveNodeToRootOrParent(target.id, folderId)
            },
        )
    }

    shareTarget?.let { target ->
        CreateShareDialog(
            node = target,
            onDismiss = { shareTarget = null },
            onCreate = { pass, expiry ->
                shareTarget = null
                viewModel.createShare(target.id, pass, expiry)
            },
        )
    }

    state.createdShareUrl?.let { url ->
        AlertDialog(
            onDismissRequest = viewModel::clearCreatedShareUrl,
            title = { Text("Liên kết chia sẻ đã sẵn sàng") },
            text = { Text(url) },
            confirmButton = {
                Button(
                    onClick = {
                        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                        cm.setPrimaryClip(ClipData.newPlainText("RustDrive Share", url))
                        viewModel.clearCreatedShareUrl()
                    },
                ) {
                    Text("Sao chép")
                }
            },
            dismissButton = {
                TextButton(onClick = viewModel::clearCreatedShareUrl) { Text("Đóng") }
            },
        )
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun DriveGridItem(
    node: DriveNode,
    thumbnailUrl: String?,
    selected: Boolean,
    onClick: () -> Unit,
    onLongClick: () -> Unit,
    onMoreClick: () -> Unit,
) {
    Card(
        colors = CardDefaults.cardColors(
            containerColor = if (selected) {
                MaterialTheme.colorScheme.primaryContainer
            } else {
                MaterialTheme.colorScheme.surfaceContainerLow
            },
        ),
        modifier = Modifier
            .fillMaxWidth()
            .combinedClickable(onClick = onClick, onLongClick = onLongClick),
    ) {
        Column(modifier = Modifier.padding(10.dp)) {
            if (!node.isFolder) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .aspectRatio(1.35f)
                        .clip(MaterialTheme.shapes.small)
                        .background(MaterialTheme.colorScheme.surfaceContainerHigh),
                    contentAlignment = Alignment.Center,
                ) {
                    if (thumbnailUrl != null) {
                        AsyncImage(
                            model = thumbnailUrl,
                            contentDescription = node.name,
                            contentScale = ContentScale.Crop,
                            modifier = Modifier.fillMaxSize(),
                        )
                    } else {
                        Icon(
                            imageVector = RustDriveIcons.File,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.size(36.dp),
                        )
                    }
                }
                Spacer(Modifier.height(8.dp))
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (node.isFolder) {
                    Icon(
                        imageVector = RustDriveIcons.Folder,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.primary,
                        modifier = Modifier.padding(end = 8.dp),
                    )
                }
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = node.name,
                        style = MaterialTheme.typography.bodyMedium,
                        fontWeight = FontWeight.Medium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    if (!node.isFolder) {
                        Text(
                            text = formatFileSize(node.sizeBytes),
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                IconButton(onClick = onMoreClick, modifier = Modifier.size(32.dp)) {
                    Icon(Icons.Default.MoreVert, contentDescription = "Tùy chọn")
                }
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun DriveListItem(
    node: DriveNode,
    thumbnailUrl: String?,
    selected: Boolean,
    onClick: () -> Unit,
    onLongClick: () -> Unit,
    onMoreClick: () -> Unit,
) {
    Surface(
        color = if (selected) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surface,
        modifier = Modifier
            .fillMaxWidth()
            .combinedClickable(onClick = onClick, onLongClick = onLongClick),
    ) {
        ListItem(
            headlineContent = {
                Text(node.name, maxLines = 1, overflow = TextOverflow.Ellipsis)
            },
            supportingContent = {
                Text(
                    text = if (node.isFolder) "Thư mục" else formatFileSize(node.sizeBytes),
                    style = MaterialTheme.typography.bodySmall,
                )
            },
            leadingContent = {
                if (thumbnailUrl != null) {
                    AsyncImage(
                        model = thumbnailUrl,
                        contentDescription = null,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier
                            .size(40.dp)
                            .clip(MaterialTheme.shapes.small),
                    )
                } else {
                    Icon(
                        imageVector = if (node.isFolder) RustDriveIcons.Folder else RustDriveIcons.File,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.primary,
                    )
                }
            },
            trailingContent = {
                IconButton(onClick = onMoreClick) {
                    Icon(Icons.Default.MoreVert, contentDescription = "Tùy chọn")
                }
            },
        )
    }
}

@Composable
private fun InputNameDialog(
    title: String,
    initialValue: String,
    confirmLabel: String,
    onDismiss: () -> Unit,
    onConfirm: (String) -> Unit,
) {
    var text by remember { mutableStateOf(initialValue) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            OutlinedTextField(
                value = text,
                onValueChange = { text = it },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
        },
        confirmButton = {
            Button(
                onClick = { onConfirm(text.trim()) },
                enabled = text.isNotBlank(),
            ) { Text(confirmLabel) }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Hủy") }
        },
    )
}

@Composable
private fun MoveNodeDialog(
    node: DriveNode,
    siblingFolders: List<DriveNode>,
    onDismiss: () -> Unit,
    onMoveToRoot: () -> Unit,
    onMoveToFolder: (Long) -> Unit,
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Di chuyển \"${node.name}\"") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                TextButton(onClick = onMoveToRoot, modifier = Modifier.fillMaxWidth()) {
                    Text("📁 Drive của tôi (Thư mục gốc)")
                }
                siblingFolders.forEach { folder ->
                    TextButton(
                        onClick = { onMoveToFolder(folder.id) },
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("📁 ${folder.name}")
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text("Đóng") }
        },
    )
}

@Composable
private fun CreateShareDialog(
    node: DriveNode,
    onDismiss: () -> Unit,
    onCreate: (String?, String?) -> Unit,
) {
    var password by remember { mutableStateOf("") }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Chia sẻ \"${node.name}\"") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    text = "Tạo liên kết công khai có thể gửi qua tin nhắn.",
                    style = MaterialTheme.typography.bodySmall,
                )
                OutlinedTextField(
                    value = password,
                    onValueChange = { password = it },
                    label = { Text("Mật khẩu bảo vệ (tuỳ chọn)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        },
        confirmButton = {
            Button(onClick = { onCreate(password.takeIf { it.isNotBlank() }, null) }) {
                Text("Tạo liên kết")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Hủy") }
        },
    )
}
