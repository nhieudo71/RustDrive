package com.rustdrive.feature.backup

import android.content.Context
import androidx.hilt.work.HiltWorker
import androidx.work.BackoffPolicy
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import androidx.work.workDataOf
import com.rustdrive.core.data.DriveRepository
import com.rustdrive.core.data.ServerProfileStore
import com.rustdrive.core.data.TusUploadWorker
import com.rustdrive.core.data.db.BackupRecordDao
import com.rustdrive.core.data.db.BackupRecordEntity
import com.rustdrive.core.network.RustDriveApi
import com.rustdrive.core.network.dto.BackupCheckItem
import com.rustdrive.core.network.dto.BackupCheckRequest
import dagger.assisted.Assisted
import dagger.assisted.AssistedInject
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.util.concurrent.TimeUnit

/**
 * Queries Android `MediaStore`, computes streaming SHA-256 digests, deduplicates in batches
 * of up to 500 items against `POST /api/v1/backup/check`, and enqueues [TusUploadWorker]
 * for missing items under the user's Wi-Fi/charging constraints.
 */
@HiltWorker
class PhotoBackupWorker @AssistedInject constructor(
    @Assisted appContext: Context,
    @Assisted workerParams: WorkerParameters,
    private val scanner: MediaStoreScanner,
    private val api: RustDriveApi,
    private val repository: DriveRepository,
    private val profileStore: ServerProfileStore,
    private val backupRecordDao: BackupRecordDao,
    private val workManager: WorkManager,
) : CoroutineWorker(appContext, workerParams) {

    override suspend fun doWork(): Result = withContext(Dispatchers.IO) {
        val profile = profileStore.current()
        val forceRun = inputData.getBoolean(KEY_FORCE_RUN, false)
        if (!profile.backupEnabled && !forceRun) {
            return@withContext Result.success()
        }

        val allMedia = scanner.scanMedia(limit = 1500)
        val filtered = if (profile.backupSelectedBuckets.isEmpty()) {
            allMedia
        } else {
            allMedia.filter { it.bucketName in profile.backupSelectedBuckets }
        }
        if (filtered.isEmpty()) {
            return@withContext Result.success(
                workDataOf(KEY_EXISTING_COUNT to 0, KEY_QUEUED_COUNT to 0),
            )
        }

        val existingRecords = backupRecordDao.getAll().associateBy { it.mediaId }
        val candidates = filtered.filter { existingRecords[it.mediaId]?.status != "BACKED_UP" }
        if (candidates.isEmpty()) {
            return@withContext Result.success(
                workDataOf(KEY_EXISTING_COUNT to filtered.size, KEY_QUEUED_COUNT to 0),
            )
        }

        val targetFolderId = runCatching { repository.ensureBackupFolder() }.getOrElse {
            return@withContext Result.retry()
        }

        var totalExisting = 0
        var totalQueued = 0

        for (batch in candidates.chunked(BATCH_LIMIT)) {
            val hashed = batch.mapNotNull { item ->
                val sha = existingRecords[item.mediaId]?.sha256
                    ?: scanner.computeSha256(item.contentUri)
                sha?.let { item to it }
            }
            if (hashed.isEmpty()) continue

            val checkReq = BackupCheckRequest(
                items = hashed.map { (item, sha) -> BackupCheckItem(item.mediaId, sha) },
            )
            val checkResp = runCatching { api.checkBackupItems(checkReq) }.getOrElse {
                return@withContext Result.retry()
            }
            totalExisting += checkResp.existingCount
            val missingSet = checkResp.missingMediaIds.toHashSet()
            val nowMs = System.currentTimeMillis()

            val recordsToSave = mutableListOf<BackupRecordEntity>()
            for ((item, sha) in hashed) {
                if (item.mediaId !in missingSet) {
                    recordsToSave += BackupRecordEntity(
                        mediaId = item.mediaId,
                        sha256 = sha,
                        status = "BACKED_UP",
                        updatedAtEpochMs = nowMs,
                    )
                    if (profile.backupDeleteOriginal) {
                        runCatching {
                            applicationContext.contentResolver.delete(item.contentUri, null, null)
                        }
                    }
                } else {
                    recordsToSave += BackupRecordEntity(
                        mediaId = item.mediaId,
                        sha256 = sha,
                        status = "UPLOADING",
                        updatedAtEpochMs = nowMs,
                    )
                    val uploadReq = TusUploadWorker.buildWorkRequest(
                        uri = item.contentUri,
                        parentId = targetFolderId,
                        filename = item.displayName,
                        mime = item.mimeType,
                        mediaId = item.mediaId,
                        sha256 = sha,
                        wifiOnly = profile.backupWifiOnly,
                        requiresCharging = profile.backupChargingOnly,
                    )
                    workManager.enqueueUniqueWork(
                        "backup_media_${item.mediaId}",
                        ExistingWorkPolicy.KEEP,
                        uploadReq,
                    )
                    totalQueued++
                }
            }
            backupRecordDao.upsertAll(recordsToSave)
        }

        Result.success(
            workDataOf(
                KEY_EXISTING_COUNT to totalExisting,
                KEY_QUEUED_COUNT to totalQueued,
            ),
        )
    }

    companion object {
        const val BATCH_LIMIT = 500
        const val KEY_FORCE_RUN = "force_run"
        const val KEY_EXISTING_COUNT = "existing_count"
        const val KEY_QUEUED_COUNT = "queued_count"
        private const val UNIQUE_PERIODIC_NAME = "rustdrive_periodic_backup"
        private const val UNIQUE_IMMEDIATE_NAME = "rustdrive_immediate_backup"

        fun schedulePeriodic(
            workManager: WorkManager,
            wifiOnly: Boolean,
            chargingOnly: Boolean,
        ) {
            val constraints = Constraints.Builder()
                .setRequiredNetworkType(if (wifiOnly) NetworkType.UNMETERED else NetworkType.CONNECTED)
                .setRequiresCharging(chargingOnly)
                .build()
            val req = PeriodicWorkRequestBuilder<PhotoBackupWorker>(6, TimeUnit.HOURS)
                .setConstraints(constraints)
                .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 30, TimeUnit.SECONDS)
                .build()
            workManager.enqueueUniquePeriodicWork(
                UNIQUE_PERIODIC_NAME,
                ExistingPeriodicWorkPolicy.UPDATE,
                req,
            )
        }

        fun cancelPeriodic(workManager: WorkManager) {
            workManager.cancelUniqueWork(UNIQUE_PERIODIC_NAME)
        }

        fun runNow(workManager: WorkManager, wifiOnly: Boolean, chargingOnly: Boolean) {
            val constraints = Constraints.Builder()
                .setRequiredNetworkType(if (wifiOnly) NetworkType.UNMETERED else NetworkType.CONNECTED)
                .setRequiresCharging(chargingOnly)
                .build()
            val req = OneTimeWorkRequestBuilder<PhotoBackupWorker>()
                .setConstraints(constraints)
                .setInputData(workDataOf(KEY_FORCE_RUN to true))
                .build()
            workManager.enqueueUniqueWork(
                UNIQUE_IMMEDIATE_NAME,
                ExistingWorkPolicy.REPLACE,
                req,
            )
        }
    }
}
