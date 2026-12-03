package com.rustdrive.core.data

import android.content.Context
import android.net.Uri
import androidx.work.ExistingWorkPolicy
import androidx.work.WorkManager
import com.rustdrive.core.data.db.BackupRecordDao
import com.rustdrive.core.data.db.CachedNodeEntity
import com.rustdrive.core.data.db.NodeDao
import com.rustdrive.core.data.db.OfflineFileDao
import com.rustdrive.core.data.db.OfflineFileEntity
import com.rustdrive.core.network.ConnectionManager
import com.rustdrive.core.network.EndpointRoute
import com.rustdrive.core.network.RustDriveApi
import com.rustdrive.core.network.dto.CopyNodeRequest
import com.rustdrive.core.network.dto.CreateFolderRequest
import com.rustdrive.core.network.dto.CreateShareRequest
import com.rustdrive.core.network.dto.CursorPageNodes
import com.rustdrive.core.network.dto.Node
import com.rustdrive.core.network.dto.Share
import com.rustdrive.core.network.dto.StorageQuota
import com.rustdrive.core.network.dto.UpdateNodeRequest
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.withContext
import java.io.File
import javax.inject.Inject
import javax.inject.Singleton

data class NodesResult(
    val items: List<DriveNode>,
    val nextCursor: String? = null,
    val hasMore: Boolean = false,
    val fromCache: Boolean = false,
)

@Singleton
class DriveRepository @Inject constructor(
    @ApplicationContext private val context: Context,
    private val api: RustDriveApi,
    private val nodeDao: NodeDao,
    private val offlineFileDao: OfflineFileDao,
    private val backupRecordDao: BackupRecordDao,
    private val connectionManager: ConnectionManager,
    private val profileStore: ServerProfileStore,
    private val tokenStore: SecureTokenStore,
    private val workManager: WorkManager,
) {
    fun observeOfflineFiles(): Flow<List<OfflineFileEntity>> = offlineFileDao.observeAll()

    fun observeOfflineBytes(): Flow<Long> = offlineFileDao.observeTotalBytes()

    suspend fun getOfflineFile(nodeId: Long): OfflineFileEntity? = offlineFileDao.getByNodeId(nodeId)

    suspend fun listChildren(
        parentId: Long?,
        cursor: String? = null,
        sort: String = "name",
        order: String = "asc",
    ): NodesResult = withContext(Dispatchers.IO) {
        val idParam = parentId?.toString() ?: "root"
        try {
            val page: CursorPageNodes = api.listNodeChildren(
                folderIdOrRoot = idParam,
                cursor = cursor,
                limit = 100,
                sort = sort,
                order = order,
            )
            nodeDao.upsertAll(page.items.map { CachedNodeEntity.fromDto(it) })
            NodesResult(
                items = page.items.map { it.toDriveNode() },
                nextCursor = page.nextCursor,
                hasMore = page.hasMore,
                fromCache = false,
            )
        } catch (_: Throwable) {
            if (cursor == null) {
                val cached = nodeDao.getChildren(parentId).map { it.toDriveNode() }
                NodesResult(items = cached, nextCursor = null, hasMore = false, fromCache = true)
            } else {
                NodesResult(items = emptyList(), nextCursor = null, hasMore = false, fromCache = true)
            }
        }
    }

    suspend fun listStarred(cursor: String? = null): NodesResult = withContext(Dispatchers.IO) {
        try {
            val page = api.listStarredNodes(cursor = cursor)
            nodeDao.upsertAll(page.items.map { CachedNodeEntity.fromDto(it) })
            NodesResult(page.items.map { it.toDriveNode() }, page.nextCursor, page.hasMore, false)
        } catch (_: Throwable) {
            NodesResult(nodeDao.getStarred().map { it.toDriveNode() }, null, false, true)
        }
    }

    suspend fun listRecent(cursor: String? = null): NodesResult = withContext(Dispatchers.IO) {
        try {
            val page = api.listRecentNodes(cursor = cursor)
            NodesResult(page.items.map { it.toDriveNode() }, page.nextCursor, page.hasMore, false)
        } catch (_: Throwable) {
            NodesResult(emptyList(), null, false, true)
        }
    }

    suspend fun listTrash(cursor: String? = null): NodesResult = withContext(Dispatchers.IO) {
        try {
            val page = api.listTrashedNodes(cursor = cursor)
            NodesResult(page.items.map { it.toDriveNode() }, page.nextCursor, page.hasMore, false)
        } catch (_: Throwable) {
            NodesResult(nodeDao.getTrashed().map { it.toDriveNode() }, null, false, true)
        }
    }

    suspend fun search(query: String, cursor: String? = null): NodesResult = withContext(Dispatchers.IO) {
        try {
            val page = api.searchNodes(query = query, cursor = cursor)
            NodesResult(page.items.map { it.toDriveNode() }, page.nextCursor, page.hasMore, false)
        } catch (_: Throwable) {
            NodesResult(nodeDao.searchLocal(query).map { it.toDriveNode() }, null, false, true)
        }
    }

    suspend fun createFolder(parentId: Long?, name: String): DriveNode = withContext(Dispatchers.IO) {
        val created = api.createFolder(CreateFolderRequest(parentId = parentId, name = name.trim()))
        nodeDao.upsertAll(listOf(CachedNodeEntity.fromDto(created)))
        created.toDriveNode()
    }

    suspend fun renameNode(nodeId: Long, newName: String): DriveNode = withContext(Dispatchers.IO) {
        val updated = api.updateNode(nodeId, UpdateNodeRequest(name = newName.trim()))
        nodeDao.upsertAll(listOf(CachedNodeEntity.fromDto(updated)))
        updated.toDriveNode()
    }

    suspend fun moveNode(nodeId: Long, targetParentId: Long?): DriveNode = withContext(Dispatchers.IO) {
        val req = if (targetParentId == null) {
            UpdateNodeRequest(moveToRoot = true)
        } else {
            UpdateNodeRequest(parentId = targetParentId)
        }
        val updated = api.updateNode(nodeId, req)
        nodeDao.upsertAll(listOf(CachedNodeEntity.fromDto(updated)))
        updated.toDriveNode()
    }

    suspend fun toggleStar(nodeId: Long, starred: Boolean): DriveNode = withContext(Dispatchers.IO) {
        val updated = api.updateNode(nodeId, UpdateNodeRequest(starred = starred))
        nodeDao.upsertAll(listOf(CachedNodeEntity.fromDto(updated)))
        updated.toDriveNode()
    }

    suspend fun copyNode(nodeId: Long, targetParentId: Long?, name: String? = null): DriveNode =
        withContext(Dispatchers.IO) {
            val copied = api.copyNode(nodeId, CopyNodeRequest(targetParentId = targetParentId, name = name))
            nodeDao.upsertAll(listOf(CachedNodeEntity.fromDto(copied)))
            copied.toDriveNode()
        }

    suspend fun deleteNode(nodeId: Long, permanent: Boolean = false) = withContext(Dispatchers.IO) {
        api.deleteNode(nodeId, permanent = permanent)
        nodeDao.deleteById(nodeId)
    }

    suspend fun restoreNode(nodeId: Long): DriveNode = withContext(Dispatchers.IO) {
        val restored = api.restoreNode(nodeId)
        nodeDao.upsertAll(listOf(CachedNodeEntity.fromDto(restored)))
        restored.toDriveNode()
    }

    suspend fun emptyTrash() = withContext(Dispatchers.IO) {
        api.emptyTrash()
    }

    suspend fun listShares(): List<Share> = withContext(Dispatchers.IO) { api.listShares() }

    suspend fun createShare(
        nodeId: Long,
        password: String? = null,
        expiresAt: String? = null,
    ): Share = withContext(Dispatchers.IO) {
        api.createShare(
            CreateShareRequest(
                nodeId = nodeId,
                password = password?.takeIf { it.isNotBlank() },
                allowDownload = true,
                expiresAt = expiresAt?.takeIf { it.isNotBlank() },
            ),
        )
    }

    suspend fun revokeShare(shareId: Long) = withContext(Dispatchers.IO) {
        api.deleteShare(shareId)
    }

    suspend fun getMyStorageQuota(): StorageQuota? = withContext(Dispatchers.IO) {
        runCatching { api.getMyStorageQuota() }.getOrNull()
    }

    fun enqueueUpload(
        uri: Uri,
        parentId: Long?,
        filename: String? = null,
        mime: String? = null,
    ) {
        val request = TusUploadWorker.buildWorkRequest(
            uri = uri,
            parentId = parentId,
            filename = filename,
            mime = mime,
        )
        workManager.enqueue(request)
    }

    fun enqueueOfflineDownload(node: DriveNode) {
        val request = FileDownloadWorker.buildWorkRequest(
            nodeId = node.id,
            name = node.name,
            mime = node.mimeType,
            sizeBytes = node.sizeBytes,
        )
        workManager.enqueueUniqueWork(
            "offline_dl_${node.id}",
            ExistingWorkPolicy.KEEP,
            request,
        )
    }

    suspend fun deleteOfflineFile(nodeId: Long) = withContext(Dispatchers.IO) {
        val entity = offlineFileDao.getByNodeId(nodeId)
        if (entity != null) {
            runCatching { File(entity.localPath).delete() }
            offlineFileDao.deleteByNodeId(nodeId)
        }
    }

    suspend fun clearAllCaches() = withContext(Dispatchers.IO) {
        val offlineDir = File(context.filesDir, "offline")
        if (offlineDir.exists()) {
            offlineDir.deleteRecursively()
        }
        val thumbCache = File(context.cacheDir, "image_cache")
        if (thumbCache.exists()) {
            thumbCache.deleteRecursively()
        }
        offlineFileDao.clearAll()
        nodeDao.clearAll()
    }

    suspend fun unpairAndSignOut() = withContext(Dispatchers.IO) {
        val profile = profileStore.current()
        if (profile.deviceId > 0L) {
            runCatching { api.revokeDevice(profile.deviceId) }
        }
        tokenStore.clearToken()
        profileStore.clearAll()
        clearAllCaches()
        backupRecordDao.clearAll()
        connectionManager.configureEndpoints(
            com.rustdrive.core.network.dto.WellKnownEndpoints(),
            autoProbe = false,
        )
    }

    suspend fun initializeConnectionFromProfile(): EndpointRoute = withContext(Dispatchers.IO) {
        val profile = profileStore.current()
        val state = connectionManager.configureEndpoints(
            endpoints = profile.endpoints,
            priorityOrder = profile.priorityOrder,
            autoProbe = true,
        )
        state.activeRoute
    }

    /**
     * Ensures `/Ảnh sao lưu` folder exists on NAS and returns its node ID.
     */
    suspend fun ensureBackupFolder(): Long = withContext(Dispatchers.IO) {
        val existingId = profileStore.current().backupTargetFolderId
        if (existingId != null) {
            val check = runCatching { api.getNode(existingId) }.getOrNull()
            if (check != null && check.trashedAt == null && check.isFolder) {
                return@withContext check.id
            }
        }
        val rootChildren = api.listNodeChildren("root", limit = 500)
        val found: Node? = rootChildren.items.firstOrNull {
            it.isFolder && it.name == "Ảnh sao lưu"
        }
        val folderId = found?.id ?: api.createFolder(
            CreateFolderRequest(parentId = null, name = "Ảnh sao lưu"),
        ).id
        profileStore.updateBackupSettings(targetFolderId = folderId)
        folderId
    }
}
