package com.rustdrive.core.data.db

import androidx.room.Dao
import androidx.room.Database
import androidx.room.Entity
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.PrimaryKey
import androidx.room.Query
import androidx.room.RoomDatabase
import com.rustdrive.core.data.DriveNode
import com.rustdrive.core.network.dto.Node
import kotlinx.coroutines.flow.Flow

@Entity(tableName = "cached_nodes")
data class CachedNodeEntity(
    @PrimaryKey val id: Long,
    val ownerId: Long,
    val parentId: Long?,
    val name: String,
    val kind: String,
    val blobId: Long?,
    val sizeBytes: Long,
    val mime: String?,
    val starred: Boolean,
    val trashedAt: String?,
    val createdAt: String,
    val updatedAt: String,
    val hasThumbnail: Boolean,
    val cachedAtEpochMs: Long,
) {
    fun toDriveNode(): DriveNode = DriveNode(
        id = id,
        name = name,
        isFolder = kind == "folder",
        sizeBytes = sizeBytes,
        mimeType = mime,
        parentId = parentId,
        starred = starred,
        hasThumbnail = hasThumbnail,
        updatedAt = updatedAt,
        trashedAt = trashedAt,
    )

    companion object {
        fun fromDto(node: Node, nowMs: Long = System.currentTimeMillis()): CachedNodeEntity =
            CachedNodeEntity(
                id = node.id,
                ownerId = node.ownerId,
                parentId = node.parentId,
                name = node.name,
                kind = node.kind,
                blobId = node.blobId,
                sizeBytes = node.sizeBytes,
                mime = node.mime,
                starred = node.starred,
                trashedAt = node.trashedAt,
                createdAt = node.createdAt,
                updatedAt = node.updatedAt,
                hasThumbnail = node.hasThumbnail,
                cachedAtEpochMs = nowMs,
            )
    }
}

@Entity(tableName = "offline_files")
data class OfflineFileEntity(
    @PrimaryKey val nodeId: Long,
    val name: String,
    val mime: String?,
    val sizeBytes: Long,
    val localPath: String,
    val downloadedAtEpochMs: Long,
)

@Entity(tableName = "backup_records")
data class BackupRecordEntity(
    @PrimaryKey val mediaId: String,
    val sha256: String,
    val status: String, // BACKED_UP | UPLOADING | PENDING | FAILED
    val updatedAtEpochMs: Long,
)

@Entity(tableName = "pending_tus_uploads")
data class PendingUploadEntity(
    @PrimaryKey val localKey: String, // "$uriString|$parentId"
    val uploadId: String,
    val totalLength: Long,
    val lastOffset: Long,
    val updatedAtEpochMs: Long,
)

@Dao
interface NodeDao {
    @Query("SELECT * FROM cached_nodes WHERE trashedAt IS NULL AND ((:parentId IS NULL AND parentId IS NULL) OR parentId = :parentId) ORDER BY kind DESC, name ASC")
    suspend fun getChildren(parentId: Long?): List<CachedNodeEntity>

    @Query("SELECT * FROM cached_nodes WHERE trashedAt IS NULL AND starred = 1 ORDER BY updatedAt DESC")
    suspend fun getStarred(): List<CachedNodeEntity>

    @Query("SELECT * FROM cached_nodes WHERE trashedAt IS NOT NULL ORDER BY trashedAt DESC")
    suspend fun getTrashed(): List<CachedNodeEntity>

    @Query("SELECT * FROM cached_nodes WHERE trashedAt IS NULL AND name LIKE '%' || :query || '%' ORDER BY name ASC")
    suspend fun searchLocal(query: String): List<CachedNodeEntity>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertAll(items: List<CachedNodeEntity>)

    @Query("DELETE FROM cached_nodes WHERE id = :id")
    suspend fun deleteById(id: Long)

    @Query("DELETE FROM cached_nodes")
    suspend fun clearAll()
}

@Dao
interface OfflineFileDao {
    @Query("SELECT * FROM offline_files ORDER BY downloadedAtEpochMs DESC")
    fun observeAll(): Flow<List<OfflineFileEntity>>

    @Query("SELECT * FROM offline_files WHERE nodeId = :nodeId LIMIT 1")
    suspend fun getByNodeId(nodeId: Long): OfflineFileEntity?

    @Query("SELECT COALESCE(SUM(sizeBytes), 0) FROM offline_files")
    fun observeTotalBytes(): Flow<Long>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsert(entity: OfflineFileEntity)

    @Query("DELETE FROM offline_files WHERE nodeId = :nodeId")
    suspend fun deleteByNodeId(nodeId: Long)

    @Query("DELETE FROM offline_files")
    suspend fun clearAll()
}

@Dao
interface BackupRecordDao {
    @Query("SELECT * FROM backup_records")
    fun observeAll(): Flow<List<BackupRecordEntity>>

    @Query("SELECT * FROM backup_records")
    suspend fun getAll(): List<BackupRecordEntity>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertAll(records: List<BackupRecordEntity>)

    @Query("DELETE FROM backup_records")
    suspend fun clearAll()
}

@Dao
interface PendingUploadDao {
    @Query("SELECT * FROM pending_tus_uploads WHERE localKey = :localKey LIMIT 1")
    suspend fun getByKey(localKey: String): PendingUploadEntity?

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsert(entity: PendingUploadEntity)

    @Query("DELETE FROM pending_tus_uploads WHERE localKey = :localKey")
    suspend fun deleteByKey(localKey: String)
}

@Database(
    entities = [
        CachedNodeEntity::class,
        OfflineFileEntity::class,
        BackupRecordEntity::class,
        PendingUploadEntity::class,
    ],
    version = 1,
    exportSchema = false,
)
abstract class OfflineDatabase : RoomDatabase() {
    abstract fun nodeDao(): NodeDao
    abstract fun offlineFileDao(): OfflineFileDao
    abstract fun backupRecordDao(): BackupRecordDao
    abstract fun pendingUploadDao(): PendingUploadDao
}
