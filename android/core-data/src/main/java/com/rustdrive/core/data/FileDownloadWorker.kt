package com.rustdrive.core.data

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.content.pm.ServiceInfo
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.hilt.work.HiltWorker
import androidx.work.BackoffPolicy
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ForegroundInfo
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequest
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkerParameters
import androidx.work.workDataOf
import com.rustdrive.core.data.db.OfflineFileDao
import com.rustdrive.core.data.db.OfflineFileEntity
import com.rustdrive.core.network.RustDriveApi
import dagger.assisted.Assisted
import dagger.assisted.AssistedInject
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.util.concurrent.TimeUnit

/**
 * Downloads a RustDrive file node into internal offline storage with HTTP `Range` resume
 * and registers it in Room [OfflineFileDao] for instant offline playback/viewing.
 */
@HiltWorker
class FileDownloadWorker @AssistedInject constructor(
    @Assisted appContext: Context,
    @Assisted workerParams: WorkerParameters,
    private val api: RustDriveApi,
    private val offlineFileDao: OfflineFileDao,
) : CoroutineWorker(appContext, workerParams) {

    override suspend fun doWork(): Result = withContext(Dispatchers.IO) {
        val nodeId = inputData.getLong(KEY_NODE_ID, -1L)
        val name = inputData.getString(KEY_NAME) ?: "file_$nodeId"
        val mime = inputData.getString(KEY_MIME)
        val expectedSize = inputData.getLong(KEY_SIZE_BYTES, -1L)
        if (nodeId <= 0L) return@withContext Result.failure()

        ensureChannel()
        val notifId = (nodeId.toInt() and 0x7FFF) + 5000
        setForeground(createForegroundInfo(notifId, name, 0))

        val offlineDir = File(applicationContext.filesDir, "offline").apply { mkdirs() }
        val safeName = name.replace(Regex("[^a-zA-Z0-9._-]"), "_")
        val partFile = File(offlineDir, "${nodeId}_$safeName.part")
        val finalFile = File(offlineDir, "${nodeId}_$safeName")

        try {
            val existingBytes = if (partFile.exists()) partFile.length() else 0L
            val rangeHeader = if (existingBytes > 0L) "bytes=$existingBytes-" else null

            val response = api.downloadNodeContent(
                id = nodeId,
                range = rangeHeader,
                download = true,
            )
            if (!response.isSuccessful) {
                return@withContext if (response.code() in 500..599) Result.retry() else Result.failure()
            }

            val body = response.body() ?: return@withContext Result.failure()
            val append = response.code() == 206 && existingBytes > 0L
            val totalBytes = if (expectedSize > 0L) expectedSize else (existingBytes + body.contentLength().coerceAtLeast(0L))

            body.byteStream().use { input ->
                FileOutputStream(partFile, append).use { output ->
                    val buf = ByteArray(64 * 1024)
                    var downloaded = if (append) existingBytes else 0L
                    var lastReport = downloaded
                    while (true) {
                        if (isStopped) return@withContext Result.retry()
                        val read = input.read(buf)
                        if (read <= 0) break
                        output.write(buf, 0, read)
                        downloaded += read
                        if (downloaded - lastReport >= 256 * 1024L || downloaded >= totalBytes) {
                            lastReport = downloaded
                            val pct = TusChunkPlanner.progressPercent(downloaded, totalBytes)
                            setForeground(createForegroundInfo(notifId, name, pct))
                        }
                    }
                    output.fd.sync()
                }
            }

            if (finalFile.exists()) finalFile.delete()
            if (!partFile.renameTo(finalFile)) {
                partFile.copyTo(finalFile, overwrite = true)
                partFile.delete()
            }

            offlineFileDao.upsert(
                OfflineFileEntity(
                    nodeId = nodeId,
                    name = name,
                    mime = mime,
                    sizeBytes = finalFile.length(),
                    localPath = finalFile.absolutePath,
                    downloadedAtEpochMs = System.currentTimeMillis(),
                ),
            )

            Result.success(workDataOf(KEY_LOCAL_PATH to finalFile.absolutePath))
        } catch (io: IOException) {
            Result.retry()
        } catch (t: Throwable) {
            Result.failure(workDataOf(KEY_ERROR to (t.message ?: "Download failed")))
        }
    }

    private fun ensureChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val nm = applicationContext.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            if (nm.getNotificationChannel(TusUploadWorker.CHANNEL_ID) == null) {
                nm.createNotificationChannel(
                    NotificationChannel(
                        TusUploadWorker.CHANNEL_ID,
                        "Tải lên & Tải xuống RustDrive",
                        NotificationManager.IMPORTANCE_LOW,
                    ),
                )
            }
        }
    }

    private fun createForegroundInfo(notifId: Int, filename: String, pct: Int): ForegroundInfo {
        val notification = NotificationCompat.Builder(applicationContext, TusUploadWorker.CHANNEL_ID)
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setContentTitle("Đang lưu Offline ($pct%)")
            .setContentText(filename)
            .setOngoing(true)
            .setProgress(100, pct, pct == 0)
            .build()

        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            ForegroundInfo(notifId, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
        } else {
            ForegroundInfo(notifId, notification)
        }
    }

    companion object {
        const val KEY_NODE_ID = "node_id"
        const val KEY_NAME = "name"
        const val KEY_MIME = "mime"
        const val KEY_SIZE_BYTES = "size_bytes"
        const val KEY_LOCAL_PATH = "local_path"
        const val KEY_ERROR = "error"

        fun buildWorkRequest(
            nodeId: Long,
            name: String,
            mime: String?,
            sizeBytes: Long,
        ): OneTimeWorkRequest {
            val constraints = Constraints.Builder()
                .setRequiredNetworkType(NetworkType.CONNECTED)
                .build()
            return OneTimeWorkRequestBuilder<FileDownloadWorker>()
                .setConstraints(constraints)
                .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 10, TimeUnit.SECONDS)
                .setInputData(
                    workDataOf(
                        KEY_NODE_ID to nodeId,
                        KEY_NAME to name,
                        KEY_MIME to mime,
                        KEY_SIZE_BYTES to sizeBytes,
                    ),
                )
                .addTag("rustdrive_download_$nodeId")
                .build()
        }
    }
}
