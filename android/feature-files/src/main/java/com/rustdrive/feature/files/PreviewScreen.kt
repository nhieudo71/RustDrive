package com.rustdrive.feature.files

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Share
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.FileProvider
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackParameters
import androidx.media3.datasource.okhttp.OkHttpDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.ui.PlayerView
import coil.compose.AsyncImage
import com.rustdrive.core.data.DriveNode
import com.rustdrive.core.data.DriveRepository
import com.rustdrive.core.data.db.OfflineFileEntity
import com.rustdrive.core.network.ConnectionManager
import com.rustdrive.core.network.EndpointRoute
import com.rustdrive.core.network.RustDriveApi
import com.rustdrive.core.network.di.AuthenticatedOkHttp
import com.rustdrive.core.network.dto.ArchiveEntryDto
import com.rustdrive.core.network.dto.SheetsPreviewResponse
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import java.io.ByteArrayOutputStream
import java.io.File
import javax.inject.Inject

private const val MAX_TEXT_PREVIEW_BYTES = 2 * 1024 * 1024 // 2 MB

data class PreviewUiState(
    val offlineFile: OfflineFileEntity? = null,
    val textContent: String? = null,
    val textTruncated: Boolean = false,
    val pdfTempFile: File? = null,
    val docxBlocks: List<DocxBlock>? = null,
    val spreadsheet: SheetsPreviewResponse? = null,
    val isLoadingMoreRows: Boolean = false,
    val archiveEntries: List<ArchiveEntryDto>? = null,
    val archiveCurrentDir: String = "",
    val archiveEntryPreview: ZipEntryPreviewData? = null,
    val isExtractingArchive: Boolean = false,
    val snackbarMessage: String? = null,
    val isLoading: Boolean = false,
    val error: String? = null,
)

@HiltViewModel
class PreviewViewModel @Inject constructor(
    private val repository: DriveRepository,
    private val api: RustDriveApi,
    val connectionManager: ConnectionManager,
    @AuthenticatedOkHttp val authenticatedOkHttpClient: OkHttpClient,
) : ViewModel() {

    private val _uiState = MutableStateFlow(PreviewUiState())
    val uiState: StateFlow<PreviewUiState> = _uiState.asStateFlow()

    private var currentNode: DriveNode? = null
    private var currentCacheDir: File? = null

    fun loadNode(node: DriveNode, cacheDir: File) {
        currentNode = node
        currentCacheDir = cacheDir
        viewModelScope.launch {
            _uiState.value = PreviewUiState(isLoading = true)
            val offline = repository.getOfflineFile(node.id)
            val localFile = offline?.localPath?.let { File(it) }?.takeIf { it.exists() }
            val mime = node.mimeType.orEmpty()

            when {
                isPdf(node, mime) -> {
                    val file = localFile ?: downloadTempFile(node.id, "preview_${node.id}.pdf", cacheDir)
                    _uiState.value = PreviewUiState(
                        offlineFile = offline,
                        pdfTempFile = file,
                        isLoading = false,
                        error = if (file == null) "Không tải được tài liệu PDF" else null,
                    )
                }

                isDocx(node, mime) -> {
                    val file = localFile ?: downloadTempFile(node.id, "preview_${node.id}.docx", cacheDir)
                    if (file == null) {
                        _uiState.value = PreviewUiState(
                            offlineFile = offline,
                            isLoading = false,
                            error = "Không tải được tài liệu DOCX",
                        )
                    } else {
                        val parsed = withContext(Dispatchers.IO) { DocxParser.parse(file) }
                        _uiState.value = PreviewUiState(
                            offlineFile = offline,
                            docxBlocks = parsed.getOrNull(),
                            isLoading = false,
                            error = parsed.exceptionOrNull()?.message,
                        )
                    }
                }

                isSpreadsheet(node, mime) -> {
                    loadSpreadsheet(node, offline, localFile, sheetIndex = 0)
                }

                isZip(node, mime) -> {
                    if (localFile != null) {
                        val entries = withContext(Dispatchers.IO) {
                            runCatching { ArchiveExplorer.readOfflineZipEntries(localFile) }
                        }
                        _uiState.value = PreviewUiState(
                            offlineFile = offline,
                            archiveEntries = entries.getOrNull(),
                            isLoading = false,
                            error = entries.exceptionOrNull()?.let { "Không đọc được tệp ZIP ngoại tuyến" },
                        )
                    } else {
                        val resp = runCatching { repository.listArchiveEntries(node.id) }
                        _uiState.value = PreviewUiState(
                            offlineFile = null,
                            archiveEntries = resp.getOrNull()?.entries,
                            isLoading = false,
                            error = resp.exceptionOrNull()?.let { "Không tải được danh sách tệp trong ZIP" },
                        )
                    }
                }

                isTextOrCode(node, mime) -> {
                    val result = if (localFile != null) {
                        readBoundedTextFromFile(localFile)
                    } else {
                        fetchBoundedText(node.id)
                    }
                    _uiState.value = PreviewUiState(
                        offlineFile = offline,
                        textContent = result?.first,
                        textTruncated = result?.second == true,
                        isLoading = false,
                        error = if (result == null) "Không đọc được nội dung văn bản" else null,
                    )
                }

                else -> {
                    _uiState.value = PreviewUiState(offlineFile = offline, isLoading = false)
                }
            }
        }
    }

    private suspend fun loadSpreadsheet(
        node: DriveNode,
        offline: OfflineFileEntity?,
        localFile: File?,
        sheetIndex: Int,
    ) {
        val isCsv = node.name.lowercase().endsWith(".csv") || node.mimeType == "text/csv"
        if (isCsv) {
            val textPair = if (localFile != null) {
                readBoundedTextFromFile(localFile)
            } else {
                fetchBoundedText(node.id)
            }
            if (textPair == null) {
                _uiState.value = PreviewUiState(
                    offlineFile = offline,
                    isLoading = false,
                    error = "Không đọc được tệp CSV",
                )
            } else {
                val parsed = withContext(Dispatchers.IO) {
                    SpreadsheetParser.parseCsv(textPair.first, sheetName = node.name)
                }
                _uiState.value = PreviewUiState(
                    offlineFile = offline,
                    spreadsheet = parsed,
                    isLoading = false,
                )
            }
            return
        }

        if (localFile != null) {
            if (node.name.lowercase().endsWith(".xlsx")) {
                val parsed = withContext(Dispatchers.IO) {
                    SpreadsheetParser.parseXlsxFile(localFile, sheetIndex = sheetIndex)
                }
                _uiState.value = PreviewUiState(
                    offlineFile = offline,
                    spreadsheet = parsed.getOrNull(),
                    isLoading = false,
                    error = parsed.exceptionOrNull()?.let { "Không đọc được tệp XLSX ngoại tuyến" },
                )
            } else {
                _uiState.value = PreviewUiState(
                    offlineFile = offline,
                    isLoading = false,
                    error = "Định dạng bảng tính này cần kết nối mạng để xem trước",
                )
            }
            return
        }

        val resp = runCatching { repository.previewSheets(node.id, sheet = sheetIndex, offset = 0, limit = 200) }
        _uiState.value = PreviewUiState(
            offlineFile = null,
            spreadsheet = resp.getOrNull(),
            isLoading = false,
            error = resp.exceptionOrNull()?.let { "Không tải được bảng tính" },
        )
    }

    fun selectSheet(sheetIndex: Int) {
        val node = currentNode ?: return
        val offline = _uiState.value.offlineFile
        val localFile = offline?.localPath?.let { File(it) }?.takeIf { it.exists() }
        viewModelScope.launch {
            _uiState.update { it.copy(isLoading = true, error = null) }
            loadSpreadsheet(node, offline, localFile, sheetIndex = sheetIndex)
        }
    }

    fun loadMoreSpreadsheetRows() {
        val node = currentNode ?: return
        val current = _uiState.value.spreadsheet ?: return
        if (_uiState.value.isLoadingMoreRows || current.rows.size >= current.totalRows) return
        val offline = _uiState.value.offlineFile
        val localFile = offline?.localPath?.let { File(it) }?.takeIf { it.exists() }

        viewModelScope.launch {
            _uiState.update { it.copy(isLoadingMoreRows = true) }
            val nextOffset = current.rows.size
            val nextPage = if (localFile != null) {
                withContext(Dispatchers.IO) {
                    if (node.name.lowercase().endsWith(".csv")) {
                        SpreadsheetParser.parseCsvFile(localFile, offset = nextOffset, limit = 200)
                    } else {
                        SpreadsheetParser.parseXlsxFile(localFile, sheetIndex = current.activeSheet, offset = nextOffset, limit = 200).getOrNull()
                    }
                }
            } else {
                runCatching {
                    repository.previewSheets(node.id, sheet = current.activeSheet, offset = nextOffset, limit = 200)
                }.getOrNull()
            }

            if (nextPage != null) {
                _uiState.update {
                    it.copy(
                        spreadsheet = current.copy(rows = current.rows + nextPage.rows),
                        isLoadingMoreRows = false,
                    )
                }
            } else {
                _uiState.update {
                    it.copy(
                        isLoadingMoreRows = false,
                        snackbarMessage = "Không tải thêm được dòng",
                    )
                }
            }
        }
    }

    fun navigateZipDir(dir: String) {
        _uiState.update { it.copy(archiveCurrentDir = dir) }
    }

    fun openZipEntry(item: ArchiveNodeItem) {
        val node = currentNode ?: return
        val localFile = _uiState.value.offlineFile?.localPath?.let { File(it) }?.takeIf { it.exists() }
        val lower = item.name.lowercase()
        val isImg = lower.endsWithAny(".jpg", ".jpeg", ".png", ".webp", ".gif")
        val isTxt = lower.endsWithAny(".txt", ".md", ".json", ".yaml", ".yml", ".rs", ".kt", ".ts", ".js", ".py", ".log", ".csv", ".toml", ".xml", ".html")

        if (!isImg && !isTxt) {
            _uiState.update {
                it.copy(
                    archiveEntryPreview = ZipEntryPreviewData(
                        name = item.name,
                        path = item.path,
                        error = "Bấm nút Chia sẻ ở bên phải để mở tệp này bằng ứng dụng khác",
                    ),
                )
            }
            return
        }

        viewModelScope.launch {
            _uiState.update {
                it.copy(archiveEntryPreview = ZipEntryPreviewData(name = item.name, path = item.path, isLoading = true))
            }
            val bytes = if (localFile != null) {
                withContext(Dispatchers.IO) {
                    ArchiveExplorer.readOfflineZipEntryBytes(localFile, item.path)
                }
            } else {
                repository.downloadArchiveEntryBytes(node.id, item.path)
            }

            if (bytes == null) {
                _uiState.update {
                    it.copy(
                        archiveEntryPreview = ZipEntryPreviewData(
                            name = item.name,
                            path = item.path,
                            error = "Không đọc được nội dung tệp trong ZIP",
                        ),
                    )
                }
            } else if (isImg) {
                _uiState.update {
                    it.copy(
                        archiveEntryPreview = ZipEntryPreviewData(
                            name = item.name,
                            path = item.path,
                            imageBytes = bytes,
                        ),
                    )
                }
            } else {
                _uiState.update {
                    it.copy(
                        archiveEntryPreview = ZipEntryPreviewData(
                            name = item.name,
                            path = item.path,
                            textContent = bytes.toString(Charsets.UTF_8),
                        ),
                    )
                }
            }
        }
    }

    fun dismissZipEntryPreview() {
        _uiState.update { it.copy(archiveEntryPreview = null) }
    }

    suspend fun prepareZipEntryShareFile(item: ArchiveNodeItem, cacheDir: File): File? {
        val node = currentNode ?: return null
        val localFile = _uiState.value.offlineFile?.localPath?.let { File(it) }?.takeIf { it.exists() }
        val safeName = item.name.replace(Regex("[^A-Za-z0-9._-]"), "_").ifBlank { "entry" }
        val dest = File(File(cacheDir, "preview_share"), safeName)
        return if (localFile != null) {
            withContext(Dispatchers.IO) {
                ArchiveExplorer.extractOfflineZipEntryToFile(localFile, item.path, dest)
            }
        } else {
            repository.downloadArchiveEntryToFile(node.id, item.path, dest)
        }
    }

    fun extractArchiveToDrive() {
        val node = currentNode ?: return
        if (_uiState.value.isExtractingArchive) return
        viewModelScope.launch {
            _uiState.update { it.copy(isExtractingArchive = true) }
            val result = runCatching {
                repository.extractArchive(nodeId = node.id, targetParentId = node.parentId)
            }
            result.onSuccess { resp ->
                _uiState.update {
                    it.copy(
                        isExtractingArchive = false,
                        snackbarMessage = "Đã giải nén ${resp.extractedFiles} tệp, ${resp.createdFolders} thư mục vào Drive",
                    )
                }
            }.onFailure { err ->
                _uiState.update {
                    it.copy(
                        isExtractingArchive = false,
                        snackbarMessage = "Giải nén thất bại: ${err.message ?: "Lỗi mạng"}",
                    )
                }
            }
        }
    }

    fun clearSnackbar() {
        _uiState.update { it.copy(snackbarMessage = null) }
    }

    fun saveOffline(node: DriveNode) {
        repository.enqueueOfflineDownload(node)
        _uiState.update { it.copy(snackbarMessage = "Đã thêm vào hàng đợi tải Offline") }
    }

    private suspend fun downloadTempFile(nodeId: Long, name: String, cacheDir: File): File? =
        withContext(Dispatchers.IO) {
            runCatching {
                val resp = api.downloadNodeContent(nodeId)
                if (!resp.isSuccessful) return@withContext null
                val out = File(cacheDir, name)
                resp.body()?.byteStream()?.use { input ->
                    out.outputStream().use { output -> input.copyTo(output) }
                }
                out
            }.getOrNull()
        }

    private suspend fun readBoundedTextFromFile(file: File): Pair<String, Boolean>? =
        withContext(Dispatchers.IO) {
            runCatching {
                val totalLen = file.length()
                val truncated = totalLen > MAX_TEXT_PREVIEW_BYTES
                val bytes = file.inputStream().use { input ->
                    val out = ByteArrayOutputStream()
                    val buf = ByteArray(8192)
                    var readTotal = 0
                    while (readTotal < MAX_TEXT_PREVIEW_BYTES) {
                        val toRead = minOf(buf.size, MAX_TEXT_PREVIEW_BYTES - readTotal)
                        val r = input.read(buf, 0, toRead)
                        if (r <= 0) break
                        out.write(buf, 0, r)
                        readTotal += r
                    }
                    out.toByteArray()
                }
                bytes.toString(Charsets.UTF_8) to truncated
            }.getOrNull()
        }

    private suspend fun fetchBoundedText(nodeId: Long): Pair<String, Boolean>? =
        withContext(Dispatchers.IO) {
            runCatching {
                val resp = api.downloadNodeContent(nodeId)
                if (!resp.isSuccessful) return@withContext null
                val body = resp.body() ?: return@withContext null
                body.byteStream().use { input ->
                    val out = ByteArrayOutputStream()
                    val buf = ByteArray(8192)
                    var readTotal = 0
                    var truncated = false
                    while (true) {
                        if (readTotal >= MAX_TEXT_PREVIEW_BYTES) {
                            // Check if there is at least 1 more byte
                            if (input.read() != -1) truncated = true
                            break
                        }
                        val toRead = minOf(buf.size, MAX_TEXT_PREVIEW_BYTES - readTotal)
                        val r = input.read(buf, 0, toRead)
                        if (r <= 0) break
                        out.write(buf, 0, r)
                        readTotal += r
                    }
                    out.toByteArray().toString(Charsets.UTF_8) to truncated
                }
            }.getOrNull()
        }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PreviewScreen(
    node: DriveNode,
    onBack: () -> Unit,
    onShare: (DriveNode) -> Unit = {},
    modifier: Modifier = Modifier,
    viewModel: PreviewViewModel = hiltViewModel(),
) {
    val context = LocalContext.current
    val state by viewModel.uiState.collectAsStateWithLifecycle()
    val connState by viewModel.connectionManager.state.collectAsStateWithLifecycle()
    val snackbarHostState = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val mime = node.mimeType.orEmpty()

    LaunchedEffect(node.id) {
        viewModel.loadNode(node, context.cacheDir)
    }

    LaunchedEffect(state.snackbarMessage) {
        val msg = state.snackbarMessage
        if (msg != null) {
            snackbarHostState.showSnackbar(msg)
            viewModel.clearSnackbar()
        }
    }

    Scaffold(
        modifier = modifier.fillMaxSize(),
        snackbarHost = { SnackbarHost(hostState = snackbarHostState) },
        topBar = {
            TopAppBar(
                title = {
                    Text(
                        text = node.name,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Quay lại")
                    }
                },
                actions = {
                    IconButton(onClick = { viewModel.saveOffline(node) }) {
                        Icon(RustDriveIcons.Download, contentDescription = "Lưu Offline")
                    }
                    IconButton(onClick = { onShare(node) }) {
                        Icon(Icons.Default.Share, contentDescription = "Chia sẻ")
                    }
                },
            )
        },
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
        ) {
            if ((isVideo(node, mime) || isAudio(node, mime)) &&
                connState.activeRoute == EndpointRoute.QUICK_TUNNEL &&
                state.offlineFile == null
            ) {
                Surface(
                    color = MaterialTheme.colorScheme.secondaryContainer,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(
                        text = "Đang phát qua Quick Tunnel — khuyến nghị bật Tailscale để tua mượt hơn",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSecondaryContainer,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
                    )
                }
            }

            if (state.offlineFile != null) {
                Surface(
                    color = MaterialTheme.colorScheme.primaryContainer,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(
                        text = "Đang mở từ bộ nhớ Offline (không tốn băng thông mạng)",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onPrimaryContainer,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp),
                    )
                }
            }

            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .weight(1f),
                contentAlignment = Alignment.Center,
            ) {
                when {
                    state.isLoading -> CircularProgressIndicator()
                    state.error != null -> Text(
                        text = state.error!!,
                        color = MaterialTheme.colorScheme.error,
                        modifier = Modifier.padding(16.dp),
                    )
                    isImage(node, mime) -> {
                        val model: Any? = state.offlineFile?.localPath?.let { File(it) }
                            ?: viewModel.connectionManager.buildNodeContentUrl(node.id)
                        ZoomableImagePreview(model = model, contentDescription = node.name)
                    }
                    isVideo(node, mime) || isAudio(node, mime) -> {
                        val mediaUri = state.offlineFile?.localPath?.let { Uri.fromFile(File(it)).toString() }
                            ?: viewModel.connectionManager.buildNodeContentUrl(node.id)
                        if (mediaUri != null) {
                            Media3PreviewPlayer(
                                uri = mediaUri,
                                okHttpClient = viewModel.authenticatedOkHttpClient,
                                onSaveOffline = { viewModel.saveOffline(node) },
                            )
                        } else {
                            Text("Không có kết nối để phát media")
                        }
                    }
                    isPdf(node, mime) && state.pdfTempFile != null -> {
                        PdfPagesViewer(file = state.pdfTempFile!!)
                    }
                    isDocx(node, mime) && state.docxBlocks != null -> {
                        DocxViewer(blocks = state.docxBlocks!!)
                    }
                    isSpreadsheet(node, mime) && state.spreadsheet != null -> {
                        SpreadsheetViewer(
                            data = state.spreadsheet!!,
                            isLoadingMore = state.isLoadingMoreRows,
                            onSelectSheet = { viewModel.selectSheet(it) },
                            onLoadMore = { viewModel.loadMoreSpreadsheetRows() },
                        )
                    }
                    isZip(node, mime) && state.archiveEntries != null -> {
                        ZipArchiveViewer(
                            entries = state.archiveEntries!!,
                            currentDir = state.archiveCurrentDir,
                            isOnline = state.offlineFile == null && connState.activeRoute != EndpointRoute.OFFLINE,
                            isExtracting = state.isExtractingArchive,
                            entryPreview = state.archiveEntryPreview,
                            onNavigateDir = { viewModel.navigateZipDir(it) },
                            onOpenEntry = { viewModel.openZipEntry(it) },
                            onShareEntry = { item ->
                                scope.launch {
                                    val file = viewModel.prepareZipEntryShareFile(item, context.cacheDir)
                                    if (file != null) {
                                        val uri = FileProvider.getUriForFile(
                                            context,
                                            "${context.packageName}.fileprovider",
                                            file,
                                        )
                                        val sendIntent = Intent(Intent.ACTION_SEND).apply {
                                            type = "*/*"
                                            putExtra(Intent.EXTRA_STREAM, uri)
                                            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                                        }
                                        context.startActivity(Intent.createChooser(sendIntent, item.name))
                                    } else {
                                        snackbarHostState.showSnackbar("Không thể tải tệp ${item.name}")
                                    }
                                }
                            },
                            onExtractAllToDrive = { viewModel.extractArchiveToDrive() },
                            onDismissEntryPreview = { viewModel.dismissZipEntryPreview() },
                        )
                    }
                    isTextOrCode(node, mime) && state.textContent != null -> {
                        TextCodeViewer(
                            text = state.textContent!!,
                            isTruncated = state.textTruncated,
                        )
                    }
                    else -> {
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                            modifier = Modifier.padding(24.dp),
                        ) {
                            Icon(
                                imageVector = RustDriveIcons.File,
                                contentDescription = null,
                                modifier = Modifier.size(56.dp),
                                tint = MaterialTheme.colorScheme.primary,
                            )
                            Text(node.name, style = MaterialTheme.typography.titleMedium)
                            Text(
                                text = "${formatFileSize(node.sizeBytes)} · ${mime.ifEmpty { "Tệp nhị phân" }}",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            Button(onClick = { viewModel.saveOffline(node) }) {
                                Text("Lưu Offline để mở bằng ứng dụng khác")
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ZoomableImagePreview(
    model: Any?,
    contentDescription: String,
) {
    var scale by remember { mutableFloatStateOf(1f) }
    var offset by remember { mutableStateOf(Offset.Zero) }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black)
            .pointerInput(Unit) {
                detectTapGestures(
                    onDoubleTap = {
                        if (scale > 1f) {
                            scale = 1f
                            offset = Offset.Zero
                        } else {
                            scale = 2.5f
                        }
                    },
                )
            }
            .pointerInput(Unit) {
                detectTransformGestures { _, pan, zoom, _ ->
                    val newScale = (scale * zoom).coerceIn(1f, 5f)
                    scale = newScale
                    offset = if (newScale > 1f) offset + pan else Offset.Zero
                }
            },
        contentAlignment = Alignment.Center,
    ) {
        AsyncImage(
            model = model,
            contentDescription = contentDescription,
            contentScale = ContentScale.Fit,
            modifier = Modifier
                .fillMaxSize()
                .graphicsLayer(
                    scaleX = scale,
                    scaleY = scale,
                    translationX = offset.x,
                    translationY = offset.y,
                ),
        )
    }
}

@Composable
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
private fun Media3PreviewPlayer(
    uri: String,
    okHttpClient: OkHttpClient,
    onSaveOffline: () -> Unit,
) {
    val context = LocalContext.current
    var playbackSpeed by remember { mutableFloatStateOf(1.0f) }

    val exoPlayer = remember(uri) {
        val dataSourceFactory = OkHttpDataSource.Factory(okHttpClient)
        ExoPlayer.Builder(context)
            .setMediaSourceFactory(DefaultMediaSourceFactory(dataSourceFactory))
            .build()
            .apply {
                setMediaItem(MediaItem.fromUri(uri))
                prepare()
                playWhenReady = true
            }
    }

    DisposableEffect(exoPlayer) {
        onDispose { exoPlayer.release() }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black),
    ) {
        AndroidView(
            factory = { ctx ->
                PlayerView(ctx).apply {
                    player = exoPlayer
                    useController = true
                }
            },
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f),
        )
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(MaterialTheme.colorScheme.surface)
                .padding(horizontal = 16.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            listOf(1.0f, 1.25f, 1.5f, 2.0f).forEach { speed ->
                AssistChip(
                    onClick = {
                        playbackSpeed = speed
                        exoPlayer.playbackParameters = PlaybackParameters(speed)
                    },
                    label = { Text("${speed}x") },
                )
            }
            Spacer(Modifier.weight(1f))
            FilledTonalButton(onClick = onSaveOffline) {
                Text("Lưu Offline")
            }
        }
    }
}

private fun isImage(node: DriveNode, mime: String): Boolean =
    mime.startsWith("image/") || node.name.lowercase().endsWithAny(".jpg", ".jpeg", ".png", ".webp", ".gif", ".heic")

private fun isVideo(node: DriveNode, mime: String): Boolean =
    mime.startsWith("video/") || node.name.lowercase().endsWithAny(".mp4", ".mkv", ".mov", ".webm")

private fun isAudio(node: DriveNode, mime: String): Boolean =
    mime.startsWith("audio/") || node.name.lowercase().endsWithAny(".mp3", ".flac", ".wav", ".m4a", ".ogg")

private fun isPdf(node: DriveNode, mime: String): Boolean =
    mime == "application/pdf" || node.name.lowercase().endsWith(".pdf")

private fun isDocx(node: DriveNode, mime: String): Boolean =
    mime == "application/vnd.openxmlformats-officedocument.wordprocessingml.document" ||
        node.name.lowercase().endsWith(".docx")

private fun isSpreadsheet(node: DriveNode, mime: String): Boolean =
    mime == "text/csv" ||
        mime == "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" ||
        mime == "application/vnd.ms-excel" ||
        mime == "application/vnd.oasis.opendocument.spreadsheet" ||
        node.name.lowercase().endsWithAny(".xlsx", ".xls", ".xlsm", ".xlsb", ".ods", ".csv")

private fun isZip(node: DriveNode, mime: String): Boolean =
    mime == "application/zip" || mime == "application/x-zip-compressed" ||
        node.name.lowercase().endsWith(".zip")

private fun isTextOrCode(node: DriveNode, mime: String): Boolean =
    (mime.startsWith("text/") && mime != "text/csv") ||
        mime == "application/json" ||
        mime == "application/xml" ||
        node.name.lowercase().endsWithAny(".txt", ".md", ".json", ".yaml", ".yml", ".rs", ".kt", ".ts", ".js", ".py", ".log", ".toml")

private fun String.endsWithAny(vararg suffixes: String): Boolean = suffixes.any { this.endsWith(it) }
