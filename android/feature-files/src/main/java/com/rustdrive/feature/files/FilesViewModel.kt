package com.rustdrive.feature.files

import android.net.Uri
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.rustdrive.core.data.DriveNode
import com.rustdrive.core.data.DriveRepository
import com.rustdrive.core.network.ConnectionManager
import com.rustdrive.core.network.ConnectionState
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import javax.inject.Inject

enum class DriveSection(val label: String) {
    ALL("Drive của tôi"),
    STARRED("Gắn sao"),
    RECENT("Gần đây"),
    TRASH("Thùng rác"),
}

data class BreadcrumbEntry(
    val id: Long?,
    val name: String,
)

data class FilesUiState(
    val items: List<DriveNode> = emptyList(),
    val breadcrumbs: List<BreadcrumbEntry> = listOf(BreadcrumbEntry(null, "Drive của tôi")),
    val section: DriveSection = DriveSection.ALL,
    val searchQuery: String = "",
    val isGridView: Boolean = true,
    val sortField: String = "name",
    val sortOrder: String = "asc",
    val isRefreshing: Boolean = false,
    val isLoadingMore: Boolean = false,
    val nextCursor: String? = null,
    val hasMore: Boolean = false,
    val fromCache: Boolean = false,
    val selectedIds: Set<Long> = emptySet(),
    val message: String? = null,
    val createdShareUrl: String? = null,
) {
    val currentFolderId: Long? get() = breadcrumbs.lastOrNull()?.id
}

@HiltViewModel
class FilesViewModel @Inject constructor(
    private val repository: DriveRepository,
    val connectionManager: ConnectionManager,
) : ViewModel() {

    private val _uiState = MutableStateFlow(FilesUiState())
    val uiState: StateFlow<FilesUiState> = _uiState.asStateFlow()

    val connectionState: StateFlow<ConnectionState> = connectionManager.state

    private var searchJob: Job? = null

    init {
        refresh()
    }

    fun refresh() {
        viewModelScope.launch {
            _uiState.update { it.copy(isRefreshing = true) }
            val st = _uiState.value
            val result = fetchPage(st, cursor = null)
            _uiState.update {
                it.copy(
                    items = result.items,
                    nextCursor = result.nextCursor,
                    hasMore = result.hasMore,
                    fromCache = result.fromCache,
                    isRefreshing = false,
                    selectedIds = emptySet(),
                )
            }
        }
    }

    fun loadMore() {
        val st = _uiState.value
        if (st.isLoadingMore || !st.hasMore || st.nextCursor == null) return
        viewModelScope.launch {
            _uiState.update { it.copy(isLoadingMore = true) }
            val result = fetchPage(st, cursor = st.nextCursor)
            _uiState.update {
                it.copy(
                    items = (it.items + result.items).distinctBy { node -> node.id },
                    nextCursor = result.nextCursor,
                    hasMore = result.hasMore,
                    fromCache = result.fromCache,
                    isLoadingMore = false,
                )
            }
        }
    }

    private suspend fun fetchPage(st: FilesUiState, cursor: String?) = when {
        st.searchQuery.isNotBlank() -> repository.search(st.searchQuery.trim(), cursor)
        st.section == DriveSection.STARRED -> repository.listStarred(cursor)
        st.section == DriveSection.RECENT -> repository.listRecent(cursor)
        st.section == DriveSection.TRASH -> repository.listTrash(cursor)
        else -> repository.listChildren(
            parentId = st.currentFolderId,
            cursor = cursor,
            sort = st.sortField,
            order = st.sortOrder,
        )
    }

    fun onSearchQueryChange(query: String) {
        _uiState.update { it.copy(searchQuery = query) }
        searchJob?.cancel()
        searchJob = viewModelScope.launch {
            delay(300L)
            refresh()
        }
    }

    fun selectSection(section: DriveSection) {
        _uiState.update {
            it.copy(
                section = section,
                searchQuery = "",
                breadcrumbs = listOf(BreadcrumbEntry(null, section.label)),
                selectedIds = emptySet(),
            )
        }
        refresh()
    }

    fun openFolder(folder: DriveNode) {
        if (!folder.isFolder) return
        _uiState.update {
            it.copy(
                section = DriveSection.ALL,
                searchQuery = "",
                breadcrumbs = it.breadcrumbs + BreadcrumbEntry(folder.id, folder.name),
                selectedIds = emptySet(),
            )
        }
        refresh()
    }

    fun navigateToBreadcrumb(index: Int) {
        val crumbs = _uiState.value.breadcrumbs
        if (index !in crumbs.indices) return
        _uiState.update {
            it.copy(
                breadcrumbs = crumbs.take(index + 1),
                selectedIds = emptySet(),
            )
        }
        refresh()
    }

    fun navigateUp(): Boolean {
        val crumbs = _uiState.value.breadcrumbs
        if (crumbs.size <= 1) return false
        navigateToBreadcrumb(crumbs.lastIndex - 1)
        return true
    }

    fun toggleViewMode() {
        _uiState.update { it.copy(isGridView = !it.isGridView) }
    }

    fun changeSort(field: String) {
        _uiState.update { st ->
            val nextOrder = if (st.sortField == field && st.sortOrder == "asc") "desc" else "asc"
            st.copy(sortField = field, sortOrder = nextOrder)
        }
        refresh()
    }

    fun toggleSelection(nodeId: Long) {
        _uiState.update { st ->
            val next = if (nodeId in st.selectedIds) st.selectedIds - nodeId else st.selectedIds + nodeId
            st.copy(selectedIds = next)
        }
    }

    fun clearSelection() {
        _uiState.update { it.copy(selectedIds = emptySet()) }
    }

    fun createFolder(name: String) {
        viewModelScope.launch {
            runCatching { repository.createFolder(_uiState.value.currentFolderId, name) }
                .onSuccess { refresh() }
                .onFailure { err -> _uiState.update { it.copy(message = err.message ?: "Không tạo được thư mục") } }
        }
    }

    fun renameNode(nodeId: Long, newName: String) {
        viewModelScope.launch {
            runCatching { repository.renameNode(nodeId, newName) }
                .onSuccess { refresh() }
                .onFailure { err -> _uiState.update { it.copy(message = err.message ?: "Đổi tên thất bại") } }
        }
    }

    fun moveNodeToRootOrParent(nodeId: Long, targetParentId: Long?) {
        viewModelScope.launch {
            runCatching { repository.moveNode(nodeId, targetParentId) }
                .onSuccess { refresh() }
                .onFailure { err -> _uiState.update { it.copy(message = err.message ?: "Di chuyển thất bại") } }
        }
    }

    fun toggleStar(node: DriveNode) {
        viewModelScope.launch {
            runCatching { repository.toggleStar(node.id, !node.starred) }
                .onSuccess { refresh() }
                .onFailure { err -> _uiState.update { it.copy(message = err.message) } }
        }
    }

    fun starSelected() {
        val selected = _uiState.value.items.filter { it.id in _uiState.value.selectedIds }
        viewModelScope.launch {
            selected.forEach { runCatching { repository.toggleStar(it.id, !it.starred) } }
            refresh()
        }
    }

    fun trashOrDeleteNode(node: DriveNode, permanent: Boolean = false) {
        viewModelScope.launch {
            runCatching { repository.deleteNode(node.id, permanent = permanent) }
                .onSuccess {
                    _uiState.update {
                        it.copy(message = if (permanent) "Đã xóa vĩnh viễn ${node.name}" else "Đã chuyển vào thùng rác")
                    }
                    refresh()
                }
                .onFailure { err -> _uiState.update { it.copy(message = err.message) } }
        }
    }

    fun trashSelected() {
        val ids = _uiState.value.selectedIds.toList()
        val permanent = _uiState.value.section == DriveSection.TRASH
        viewModelScope.launch {
            ids.forEach { id -> runCatching { repository.deleteNode(id, permanent = permanent) } }
            refresh()
        }
    }

    fun restoreNode(node: DriveNode) {
        viewModelScope.launch {
            runCatching { repository.restoreNode(node.id) }
                .onSuccess { refresh() }
                .onFailure { err -> _uiState.update { it.copy(message = err.message) } }
        }
    }

    fun emptyTrash() {
        viewModelScope.launch {
            runCatching { repository.emptyTrash() }
                .onSuccess { res ->
                    _uiState.update { it.copy(message = "Đã dọn ${res.deletedNodes} mục (${formatFileSize(res.reclaimedBytes)})") }
                    refresh()
                }
                .onFailure { err -> _uiState.update { it.copy(message = err.message) } }
        }
    }

    fun saveOffline(node: DriveNode) {
        if (node.isFolder) return
        repository.enqueueOfflineDownload(node)
        _uiState.update { it.copy(message = "Đang tải ${node.name} để xem ngoại tuyến...") }
    }

    fun saveSelectedOffline() {
        val files = _uiState.value.items.filter { it.id in _uiState.value.selectedIds && !it.isFolder }
        files.forEach { repository.enqueueOfflineDownload(it) }
        _uiState.update {
            it.copy(
                selectedIds = emptySet(),
                message = "Đã xếp hàng lưu ngoại tuyến ${files.size} tệp",
            )
        }
    }

    fun createShare(nodeId: Long, password: String?, expiresAt: String?) {
        viewModelScope.launch {
            runCatching { repository.createShare(nodeId, password, expiresAt) }
                .onSuccess { share ->
                    val base = connectionManager.activeBaseUrlOrNull()?.trimEnd('/') ?: ""
                    val fullUrl = if (share.shareUrl.startsWith("http")) share.shareUrl else "$base${share.shareUrl}"
                    _uiState.update {
                        it.copy(
                            createdShareUrl = fullUrl,
                            message = "Đã tạo liên kết chia sẻ",
                        )
                    }
                }
                .onFailure { err -> _uiState.update { it.copy(message = err.message ?: "Tạo liên kết thất bại") } }
        }
    }

    fun enqueueUpload(uri: Uri, filename: String? = null, mime: String? = null) {
        repository.enqueueUpload(
            uri = uri,
            parentId = _uiState.value.currentFolderId,
            filename = filename,
            mime = mime,
        )
        _uiState.update { it.copy(message = "Đang tải lên qua tus (tự nối lại khi đổi mạng)...") }
    }

    fun clearMessage() {
        _uiState.update { it.copy(message = null) }
    }

    fun clearCreatedShareUrl() {
        _uiState.update { it.copy(createdShareUrl = null) }
    }
}
