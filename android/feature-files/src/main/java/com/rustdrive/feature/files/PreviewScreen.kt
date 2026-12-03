package com.rustdrive.feature.files

import android.graphics.Bitmap
import android.graphics.pdf.PdfRenderer
import android.net.Uri
import android.os.ParcelFileDescriptor
import androidx.compose.foundation.Image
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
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
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import java.io.File
import javax.inject.Inject

data class PreviewUiState(
    val offlineFile: OfflineFileEntity? = null,
    val textContent: String? = null,
    val pdfTempFile: File? = null,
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

    fun loadNode(node: DriveNode, cacheDir: File) {
        viewModelScope.launch {
            _uiState.value = PreviewUiState(isLoading = true)
            val offline = repository.getOfflineFile(node.id)
            val mime = node.mimeType.orEmpty()
            when {
                isPdf(node, mime) -> {
                    val file = if (offline != null && File(offline.localPath).exists()) {
                        File(offline.localPath)
                    } else {
                        downloadTempFile(node.id, "preview_${node.id}.pdf", cacheDir)
                    }
                    _uiState.value = PreviewUiState(
                        offlineFile = offline,
                        pdfTempFile = file,
                        isLoading = false,
                        error = if (file == null) "Không tải được tài liệu PDF" else null,
                    )
                }
                isTextOrCode(node, mime) -> {
                    val text = if (offline != null && File(offline.localPath).exists()) {
                        withContext(Dispatchers.IO) {
                            File(offline.localPath).readText().take(200_000)
                        }
                    } else {
                        fetchTextContent(node.id)
                    }
                    _uiState.value = PreviewUiState(
                        offlineFile = offline,
                        textContent = text,
                        isLoading = false,
                        error = if (text == null) "Không đọc được nội dung văn bản" else null,
                    )
                }
                else -> {
                    _uiState.value = PreviewUiState(offlineFile = offline, isLoading = false)
                }
            }
        }
    }

    fun saveOffline(node: DriveNode) {
        repository.enqueueOfflineDownload(node)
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

    private suspend fun fetchTextContent(nodeId: Long): String? = withContext(Dispatchers.IO) {
        runCatching {
            val resp = api.downloadNodeContent(nodeId)
            if (!resp.isSuccessful) return@withContext null
            resp.body()?.string()?.take(200_000)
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
    val mime = node.mimeType.orEmpty()

    LaunchedEffect(node.id) {
        viewModel.loadNode(node, context.cacheDir)
    }

    Scaffold(
        modifier = modifier.fillMaxSize(),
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
                    isTextOrCode(node, mime) && state.textContent != null -> {
                        SelectionContainer {
                            Text(
                                text = state.textContent!!,
                                fontFamily = FontFamily.Monospace,
                                style = MaterialTheme.typography.bodySmall,
                                modifier = Modifier
                                    .fillMaxSize()
                                    .verticalScroll(rememberScrollState())
                                    .padding(16.dp),
                            )
                        }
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

@Composable
private fun PdfPagesViewer(file: File) {
    var pageIndex by remember { mutableIntStateOf(0) }
    var pageCount by remember { mutableIntStateOf(1) }
    var bitmap by remember { mutableStateOf<Bitmap?>(null) }

    DisposableEffect(file, pageIndex) {
        val pfd = ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
        val renderer = PdfRenderer(pfd)
        pageCount = renderer.pageCount.coerceAtLeast(1)
        val safeIdx = pageIndex.coerceIn(0, pageCount - 1)
        val page = renderer.openPage(safeIdx)
        val bmp = Bitmap.createBitmap(
            (page.width * 2).coerceAtLeast(1),
            (page.height * 2).coerceAtLeast(1),
            Bitmap.Config.ARGB_8888,
        )
        bmp.eraseColor(android.graphics.Color.WHITE)
        page.render(bmp, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
        page.close()
        bitmap = bmp
        onDispose {
            renderer.close()
            pfd.close()
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .background(MaterialTheme.colorScheme.surfaceContainerLowest),
            contentAlignment = Alignment.Center,
        ) {
            bitmap?.let { bmp ->
                Image(
                    bitmap = bmp.asImageBitmap(),
                    contentDescription = "PDF Page ${pageIndex + 1}",
                    contentScale = ContentScale.Fit,
                    modifier = Modifier.fillMaxSize(),
                )
            }
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Trang ${pageIndex + 1} / $pageCount", style = MaterialTheme.typography.bodyMedium)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FilledTonalButton(
                    onClick = { if (pageIndex > 0) pageIndex-- },
                    enabled = pageIndex > 0,
                ) { Text("‹ Trước") }
                FilledTonalButton(
                    onClick = { if (pageIndex < pageCount - 1) pageIndex++ },
                    enabled = pageIndex < pageCount - 1,
                ) { Text("Sau ›") }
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

private fun isTextOrCode(node: DriveNode, mime: String): Boolean =
    mime.startsWith("text/") || mime == "application/json" || mime == "application/xml" ||
        node.name.lowercase().endsWithAny(".txt", ".md", ".json", ".yaml", ".yml", ".rs", ".kt", ".ts", ".js", ".py", ".log", ".csv", ".toml")

private fun String.endsWithAny(vararg suffixes: String): Boolean = suffixes.any { this.endsWith(it) }
