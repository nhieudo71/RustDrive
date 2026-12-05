package com.rustdrive.feature.files

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.pdf.PdfRenderer
import android.os.ParcelFileDescriptor
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Clear
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Share
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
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
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import com.rustdrive.core.network.dto.ArchiveEntryDto
import com.rustdrive.core.network.dto.SheetsPreviewResponse
import java.io.File

@Composable
internal fun PdfPagesViewer(file: File) {
    var pageIndex by remember { mutableIntStateOf(0) }
    var pageCount by remember { mutableIntStateOf(1) }
    var bitmap by remember { mutableStateOf<Bitmap?>(null) }
    var scale by remember(pageIndex) { mutableFloatStateOf(1f) }
    var offset by remember(pageIndex) { mutableStateOf(Offset.Zero) }
    var showJumpDialog by remember { mutableStateOf(false) }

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
                .background(MaterialTheme.colorScheme.surfaceContainerLowest)
                .pointerInput(pageIndex) {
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
                .pointerInput(pageIndex) {
                    detectTransformGestures { _, pan, zoom, _ ->
                        val newScale = (scale * zoom).coerceIn(1f, 5f)
                        scale = newScale
                        offset = if (newScale > 1f) offset + pan else Offset.Zero
                    }
                },
            contentAlignment = Alignment.Center,
        ) {
            bitmap?.let { bmp ->
                Image(
                    bitmap = bmp.asImageBitmap(),
                    contentDescription = "PDF Page ${pageIndex + 1}",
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
            if (scale > 1.01f) {
                Surface(
                    color = MaterialTheme.colorScheme.surface.copy(alpha = 0.85f),
                    shape = MaterialTheme.shapes.small,
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .padding(12.dp),
                ) {
                    Text(
                        text = "${String.format(java.util.Locale.US, "%.1f", scale)}x",
                        style = MaterialTheme.typography.labelMedium,
                        modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                    )
                }
            }
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OutlinedButton(onClick = { showJumpDialog = true }) {
                Text("Trang ${pageIndex + 1} / $pageCount")
            }
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                FilledTonalButton(
                    onClick = { pageIndex = 0 },
                    enabled = pageIndex > 0,
                    contentPadding = PaddingValues(horizontal = 10.dp),
                ) { Text("«") }
                FilledTonalButton(
                    onClick = { if (pageIndex > 0) pageIndex-- },
                    enabled = pageIndex > 0,
                    contentPadding = PaddingValues(horizontal = 12.dp),
                ) { Text("‹ Trước") }
                FilledTonalButton(
                    onClick = { if (pageIndex < pageCount - 1) pageIndex++ },
                    enabled = pageIndex < pageCount - 1,
                    contentPadding = PaddingValues(horizontal = 12.dp),
                ) { Text("Sau ›") }
                FilledTonalButton(
                    onClick = { pageIndex = pageCount - 1 },
                    enabled = pageIndex < pageCount - 1,
                    contentPadding = PaddingValues(horizontal = 10.dp),
                ) { Text("»") }
            }
        }
    }

    if (showJumpDialog) {
        var pageInput by remember { mutableStateOf((pageIndex + 1).toString()) }
        AlertDialog(
            onDismissRequest = { showJumpDialog = false },
            title = { Text("Nhảy tới trang (1 – $pageCount)") },
            text = {
                OutlinedTextField(
                    value = pageInput,
                    onValueChange = { value -> pageInput = value.filter { it.isDigit() } },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    label = { Text("Số trang") },
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val target = pageInput.toIntOrNull()
                        if (target != null) {
                            pageIndex = (target - 1).coerceIn(0, pageCount - 1)
                        }
                        showJumpDialog = false
                    },
                ) { Text("Đi tới") }
            },
            dismissButton = {
                TextButton(onClick = { showJumpDialog = false }) { Text("Huỷ") }
            },
        )
    }
}

@Composable
internal fun TextCodeViewer(
    text: String,
    isTruncated: Boolean,
) {
    var showLineNumbers by remember { mutableStateOf(true) }
    var searchQuery by remember { mutableStateOf("") }

    val lines = remember(text) { text.lines() }
    val matchCount = remember(text, searchQuery) {
        if (searchQuery.isBlank()) 0
        else {
            var count = 0
            var idx = 0
            while (true) {
                idx = text.indexOf(searchQuery, idx, ignoreCase = true)
                if (idx < 0) break
                count++
                idx += searchQuery.length
            }
            count
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        if (isTruncated) {
            Surface(
                color = MaterialTheme.colorScheme.tertiaryContainer,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(
                    text = "Tệp lớn — chỉ hiển thị tối đa 2 MB đầu tiên",
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onTertiaryContainer,
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp),
                )
            }
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            OutlinedTextField(
                value = searchQuery,
                onValueChange = { searchQuery = it },
                placeholder = { Text("Tìm từ khóa...") },
                leadingIcon = { Icon(Icons.Default.Search, contentDescription = null) },
                trailingIcon = {
                    if (searchQuery.isNotEmpty()) {
                        IconButton(onClick = { searchQuery = "" }) {
                            Icon(Icons.Default.Clear, contentDescription = "Xóa tìm kiếm")
                        }
                    }
                },
                singleLine = true,
                modifier = Modifier.weight(1f),
            )
            FilterChip(
                selected = showLineNumbers,
                onClick = { showLineNumbers = !showLineNumbers },
                label = { Text("Số dòng") },
            )
        }

        if (searchQuery.isNotBlank()) {
            Text(
                text = "$matchCount kết quả cho \"$searchQuery\"",
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.primary,
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 2.dp),
            )
        }

        HorizontalDivider()

        val hScroll = rememberScrollState()
        val lineNumWidth = remember(lines.size) {
            (lines.size.toString().length * 10 + 16).coerceAtLeast(36).dp
        }
        val highlightColor = MaterialTheme.colorScheme.primaryContainer
        val highlightTextColor = MaterialTheme.colorScheme.onPrimaryContainer

        SelectionContainer {
            LazyColumn(
                modifier = Modifier
                    .fillMaxSize()
                    .horizontalScroll(hScroll),
                contentPadding = PaddingValues(vertical = 8.dp, horizontal = 12.dp),
            ) {
                itemsIndexed(lines) { index, line ->
                    Row(verticalAlignment = Alignment.Top) {
                        if (showLineNumbers) {
                            Text(
                                text = "${index + 1}",
                                fontFamily = FontFamily.Monospace,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier
                                    .width(lineNumWidth)
                                    .padding(end = 8.dp),
                            )
                        }
                        Text(
                            text = highlightMatches(
                                line = line,
                                query = searchQuery,
                                highlightBg = highlightColor,
                                highlightFg = highlightTextColor,
                            ),
                            fontFamily = FontFamily.Monospace,
                            style = MaterialTheme.typography.bodySmall,
                            softWrap = false,
                        )
                    }
                }
            }
        }
    }
}

private fun highlightMatches(
    line: String,
    query: String,
    highlightBg: Color,
    highlightFg: Color,
): AnnotatedString {
    if (query.isBlank()) return AnnotatedString(line)
    return buildAnnotatedString {
        var cursor = 0
        while (cursor < line.length) {
            val match = line.indexOf(query, cursor, ignoreCase = true)
            if (match < 0) {
                append(line.substring(cursor))
                break
            }
            if (match > cursor) {
                append(line.substring(cursor, match))
            }
            withStyle(SpanStyle(background = highlightBg, color = highlightFg, fontWeight = FontWeight.Bold)) {
                append(line.substring(match, match + query.length))
            }
            cursor = match + query.length
        }
    }
}

@Composable
internal fun DocxViewer(blocks: List<DocxBlock>) {
    if (blocks.isEmpty()) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text("Tài liệu DOCX trống", color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        return
    }

    SelectionContainer {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            items(blocks) { block ->
                when (block) {
                    is DocxBlock.Heading -> {
                        val style = when (block.level) {
                            1 -> MaterialTheme.typography.headlineSmall
                            2 -> MaterialTheme.typography.titleLarge
                            3 -> MaterialTheme.typography.titleMedium
                            else -> MaterialTheme.typography.titleSmall
                        }
                        Text(
                            text = runsToAnnotatedString(block.runs, forceBold = true),
                            style = style,
                            color = MaterialTheme.colorScheme.onSurface,
                            modifier = Modifier.padding(top = 6.dp),
                        )
                    }

                    is DocxBlock.Paragraph -> {
                        val startPadding = if (block.isListItem) ((block.listLevel + 1) * 12).dp else 0.dp
                        Row(modifier = Modifier.padding(start = startPadding)) {
                            if (block.isListItem) {
                                Text(
                                    text = "• ",
                                    style = MaterialTheme.typography.bodyMedium,
                                    fontWeight = FontWeight.Bold,
                                )
                            }
                            Text(
                                text = runsToAnnotatedString(block.runs),
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurface,
                            )
                        }
                    }

                    is DocxBlock.Table -> {
                        val hScroll = rememberScrollState()
                        val borderColor = MaterialTheme.colorScheme.outlineVariant
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .horizontalScroll(hScroll)
                                .border(1.dp, borderColor),
                        ) {
                            block.rows.forEachIndexed { rowIdx, row ->
                                Row(
                                    modifier = Modifier.background(
                                        if (rowIdx == 0) {
                                            MaterialTheme.colorScheme.surfaceContainerHigh
                                        } else {
                                            Color.Transparent
                                        },
                                    ),
                                ) {
                                    row.forEach { cell ->
                                        Text(
                                            text = cell,
                                            style = MaterialTheme.typography.bodySmall,
                                            fontWeight = if (rowIdx == 0) FontWeight.SemiBold else FontWeight.Normal,
                                            modifier = Modifier
                                                .width(140.dp)
                                                .border(0.5.dp, borderColor)
                                                .padding(8.dp),
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

private fun runsToAnnotatedString(
    runs: List<DocxRun>,
    forceBold: Boolean = false,
): AnnotatedString = buildAnnotatedString {
    for (run in runs) {
        withStyle(
            SpanStyle(
                fontWeight = if (forceBold || run.bold) FontWeight.Bold else FontWeight.Normal,
                fontStyle = if (run.italic) FontStyle.Italic else FontStyle.Normal,
            ),
        ) {
            append(run.text)
        }
    }
}

@Composable
internal fun SpreadsheetViewer(
    data: SheetsPreviewResponse,
    isLoadingMore: Boolean,
    onSelectSheet: (Int) -> Unit,
    onLoadMore: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxSize()) {
        if (data.sheets.size > 1) {
            LazyRow(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                itemsIndexed(data.sheets) { idx, name ->
                    FilterChip(
                        selected = idx == data.activeSheet,
                        onClick = { onSelectSheet(idx) },
                        label = { Text(name) },
                    )
                }
            }
        }

        Surface(
            color = MaterialTheme.colorScheme.surfaceContainerLow,
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text(
                text = "${data.sheetName} · ${data.rows.size}/${data.totalRows} dòng · ${data.totalCols} cột",
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp),
            )
        }

        if (data.rows.isEmpty()) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text("Trang tính trống", color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            return
        }

        val hScroll = rememberScrollState()
        val borderColor = MaterialTheme.colorScheme.outlineVariant
        val headerRow = data.rows.first()
        val bodyRows = data.rows.drop(1)

        // Sticky header row
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(hScroll)
                .background(MaterialTheme.colorScheme.surfaceContainerHigh),
        ) {
            Text(
                text = "#",
                style = MaterialTheme.typography.labelSmall,
                fontWeight = FontWeight.Bold,
                modifier = Modifier
                    .width(48.dp)
                    .border(0.5.dp, borderColor)
                    .padding(8.dp),
            )
            headerRow.forEach { cell ->
                Text(
                    text = cell,
                    style = MaterialTheme.typography.labelMedium,
                    fontWeight = FontWeight.Bold,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier
                        .width(130.dp)
                        .border(0.5.dp, borderColor)
                        .padding(8.dp),
                )
            }
        }

        LazyColumn(modifier = Modifier.weight(1f).fillMaxWidth()) {
            itemsIndexed(bodyRows) { idx, row ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(hScroll)
                        .background(
                            if (idx % 2 == 1) {
                                MaterialTheme.colorScheme.surfaceContainerLowest
                            } else {
                                Color.Transparent
                            },
                        ),
                ) {
                    Text(
                        text = "${idx + 2}",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier
                            .width(48.dp)
                            .border(0.5.dp, borderColor)
                            .padding(8.dp),
                    )
                    row.forEach { cell ->
                        Text(
                            text = cell,
                            style = MaterialTheme.typography.bodySmall,
                            maxLines = 3,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier
                                .width(130.dp)
                                .border(0.5.dp, borderColor)
                                .padding(8.dp),
                        )
                    }
                }
            }

            if (data.rows.size < data.totalRows) {
                item {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(16.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        if (isLoadingMore) {
                            CircularProgressIndicator(modifier = Modifier.size(28.dp))
                        } else {
                            FilledTonalButton(onClick = onLoadMore) {
                                Text("Tải thêm dòng (${data.rows.size}/${data.totalRows})")
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
internal fun ZipArchiveViewer(
    entries: List<ArchiveEntryDto>,
    currentDir: String,
    isOnline: Boolean,
    isExtracting: Boolean,
    entryPreview: ZipEntryPreviewData?,
    onNavigateDir: (String) -> Unit,
    onOpenEntry: (ArchiveNodeItem) -> Unit,
    onShareEntry: (ArchiveNodeItem) -> Unit,
    onExtractAllToDrive: () -> Unit,
    onDismissEntryPreview: () -> Unit,
) {
    val visibleItems = remember(entries, currentDir) {
        ArchiveExplorer.listDirectoryChildren(entries, currentDir)
    }
    val crumbs = remember(currentDir) {
        ArchiveExplorer.breadcrumbs(currentDir)
    }

    Column(modifier = Modifier.fillMaxSize()) {
        if (isExtracting) {
            LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "${entries.count { !it.isDir }} tệp trong gói nén",
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            if (isOnline) {
                Button(
                    onClick = onExtractAllToDrive,
                    enabled = !isExtracting,
                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 6.dp),
                ) {
                    Text("Giải nén vào Drive")
                }
            }
        }

        LazyRow(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            itemsIndexed(crumbs) { idx, (label, path) ->
                FilterChip(
                    selected = idx == crumbs.lastIndex,
                    onClick = { onNavigateDir(path) },
                    label = { Text(label) },
                )
            }
        }

        HorizontalDivider()

        if (visibleItems.isEmpty()) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text("Thư mục trống", color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        } else {
            LazyColumn(modifier = Modifier.fillMaxSize()) {
                if (currentDir.isNotEmpty()) {
                    item {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onNavigateDir(ArchiveExplorer.parentDirectory(currentDir)) }
                                .padding(horizontal = 16.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Icon(
                                imageVector = RustDriveIcons.Folder,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.primary,
                            )
                            Text("..", style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.SemiBold)
                        }
                        HorizontalDivider()
                    }
                }

                items(visibleItems, key = { it.path }) { item ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable {
                                if (item.isDir) onNavigateDir(item.path) else onOpenEntry(item)
                            }
                            .padding(horizontal = 16.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Icon(
                            imageVector = if (item.isDir) RustDriveIcons.Folder else RustDriveIcons.File,
                            contentDescription = null,
                            tint = if (item.isDir) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = item.name,
                                style = MaterialTheme.typography.bodyMedium,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            if (!item.isDir) {
                                Text(
                                    text = formatFileSize(item.sizeBytes),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }
                        if (!item.isDir) {
                            IconButton(onClick = { onShareEntry(item) }) {
                                Icon(Icons.Default.Share, contentDescription = "Tải / Chia sẻ tệp")
                            }
                        }
                    }
                    HorizontalDivider()
                }
            }
        }
    }

    if (entryPreview != null) {
        AlertDialog(
            onDismissRequest = onDismissEntryPreview,
            title = {
                Text(
                    text = entryPreview.name,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            },
            text = {
                when {
                    entryPreview.isLoading -> Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(140.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        CircularProgressIndicator()
                    }
                    entryPreview.imageBytes != null -> {
                        val bmp = remember(entryPreview.imageBytes) {
                            BitmapFactory.decodeByteArray(
                                entryPreview.imageBytes,
                                0,
                                entryPreview.imageBytes.size,
                            )
                        }
                        if (bmp != null) {
                            Image(
                                bitmap = bmp.asImageBitmap(),
                                contentDescription = entryPreview.name,
                                contentScale = ContentScale.Fit,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(280.dp),
                            )
                        } else {
                            Text("Không giải mã được ảnh", color = MaterialTheme.colorScheme.error)
                        }
                    }
                    entryPreview.textContent != null -> {
                        SelectionContainer {
                            Text(
                                text = entryPreview.textContent,
                                fontFamily = FontFamily.Monospace,
                                style = MaterialTheme.typography.bodySmall,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(300.dp)
                                    .verticalScroll(rememberScrollState()),
                            )
                        }
                    }
                    else -> Text(entryPreview.error ?: "Không hỗ trợ xem trước tệp này")
                }
            },
            confirmButton = {
                TextButton(onClick = onDismissEntryPreview) { Text("Đóng") }
            },
        )
    }
}

data class ZipEntryPreviewData(
    val name: String,
    val path: String,
    val isLoading: Boolean = false,
    val textContent: String? = null,
    val imageBytes: ByteArray? = null,
    val error: String? = null,
)
