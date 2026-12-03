package com.rustdrive.core.data

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.content.pm.ServiceInfo
import android.net.Uri
import android.os.Build
import android.provider.OpenableColumns
import androidx.core.app.NotificationCompat
import androidx.hilt.work.HiltWorker
import androidx.work.BackoffPolicy
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.Data
import androidx.work.ForegroundInfo
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequest
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import androidx.work.workDataOf
import com.rustdrive.core.data.db.BackupRecordDao
import com.rustdrive.core.data.db.BackupRecordEntity
import com.rustdrive.core.data.db.PendingUploadDao
import com.rustdrive.core.data.db.PendingUploadEntity
import com.rustdrive.core.network.ConnectionManager
import com.rustdrive.core.network.EndpointRoute
import com.rustdrive.core.network.RustDriveApi
import dagger.assisted.Assisted
import dagger.assisted.AssistedInject
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.RequestBody
import okio.BufferedSink
import java.io.IOException
import java.io.InputStream
import java.util.concurrent.TimeUnit
import kotlin.math.min

/**
 * Resumable tus 1.0 upload worker (`chunk <= 50 MiB`) running as a foreground WorkManager job.
 * Persists `uploadId` in Room so Wi-Fi <-> 4G network switches or Doze resume cleanly from
 * the server's `HEAD /api/v1/uploads/{id}` offset without restarting from 0.
 */
@HiltWorker
class TusUploadWorker @AssistedInject constructor(
    @Assisted appContext: Context,
    @Assisted workerParams: WorkerParameters,
    private val api: RustDriveApi,
    private val connectionManager: ConnectionManager,
    private val pendingUploadDao: PendingUploadDao,
    private val backupRecordDao: BackupRecordDao,
) : CoroutineWorker(appContext, workerParams) {

    override suspend fun doWork(): Result = withContext(Dispatchers.IO) {
        val uriString = inputData.getString(KEY_URI) ?: return@withContext Result.failure()
        val uri = Uri.parse(uriString)
        val parentId = inputData.getLong(KEY_PARENT_ID, -1L).takeIf { it > 0L }
        val providedName = inputData.getString(KEY_FILENAME)
        val providedMime = inputData.getString(KEY_MIME)
        val mediaId = inputData.getString(KEY_MEDIA_ID)
        val sha256 = inputData.getString(KEY_SHA256)

        ensureNotificationChannel()

        val resolver = applicationContext.contentResolver
        val meta = resolveUriMetadata(uri, providedName, providedMime)
            ?: return@withContext Result.failure()

        val filename = meta.first
        val mime = meta.second
        val totalLength = meta.third
        val localKey = "$uriString|${parentId ?: 0L}"
        val notifId = (localKey.hashCode() and 0x7FFFFFFF).coerceAtLeast(2000)

        setForeground(createForegroundInfo(notifId, filename, 0, totalLength, false))

        // Ensure an active route exists; if not, probe once before retrying
        if (connectionManager.state.value.activeRoute == EndpointRoute.OFFLINE) {
            val probed = connectionManager.probeAll()
            if (probed.activeRoute == EndpointRoute.OFFLINE) {
                setForeground(createForegroundInfo(notifId, filename, 0, totalLength, waiting = true))
                return@withContext Result.retry()
            }
        }

        try {
            var pending = pendingUploadDao.getByKey(localKey)
            var uploadId: String
            var offset: Long

            if (pending != null) {
                val headResp = api.getUploadOffset(pending.uploadId)
                if (headResp.isSuccessful) {
                    uploadId = pending.uploadId
                    offset = headResp.headers()["Upload-Offset"]?.toLongOrNull() ?: pending.lastOffset
                } else if (headResp.code() == 404) {
                    pendingUploadDao.deleteByKey(localKey)
                    pending = null
                    uploadId = ""
                    offset = 0L
                } else {
                    return@withContext Result.retry()
                }
            } else {
                uploadId = ""
                offset = 0L
            }

            if (pending == null) {
                val uploadMetadata = TusChunkPlanner.encodeUploadMetadata(
                    filename = filename,
                    mimeType = mime,
                    parentId = parentId,
                    sha256 = sha256,
                )
                val createResp = api.createUpload(
                    uploadLength = totalLength,
                    uploadMetadata = uploadMetadata,
                )
                if (!createResp.isSuccessful) {
                    return@withContext if (createResp.code() in 500..599 || createResp.code() == 429) {
                        Result.retry()
                    } else {
                        Result.failure(workDataOf(KEY_ERROR to "HTTP ${createResp.code()}"))
                    }
                }
                val location = createResp.headers()["Location"].orEmpty()
                uploadId = location.substringAfterLast('/').trim()
                if (uploadId.isEmpty()) {
                    return@withContext Result.failure(workDataOf(KEY_ERROR to "Missing upload Location"))
                }
                offset = createResp.headers()["Upload-Offset"]?.toLongOrNull() ?: 0L
                pendingUploadDao.upsert(
                    PendingUploadEntity(
                        localKey = localKey,
                        uploadId = uploadId,
                        totalLength = totalLength,
                        lastOffset = offset,
                        updatedAtEpochMs = System.currentTimeMillis(),
                    ),
                )
            }

            var createdNodeId: Long? = null

            // Handle 0-byte file edge case
            if (totalLength == 0L && offset == 0L) {
                val emptyBody = object : RequestBody() {
                    override fun contentType() = "application/offset+octet-stream".toMediaType()
                    override fun contentLength(): Long = 0L
                    override fun writeTo(sink: BufferedSink) = Unit
                }
                val patchResp = api.patchUploadChunk(
                    uploadId = uploadId,
                    uploadOffset = 0L,
                    chunk = emptyBody,
                )
                if (!patchResp.isSuccessful) {
                    return@withContext Result.retry()
                }
                createdNodeId = patchResp.headers()["X-Node-Id"]?.toLongOrNull()
            }

            while (offset < totalLength) {
                if (isStopped) {
                    return@withContext Result.retry()
                }
                val chunk = TusChunkPlanner.planNextChunk(totalLength, offset) ?: break
                val body = UriSliceRequestBody(
                    openStream = { resolver.openInputStream(uri) },
                    offset = chunk.offset,
                    length = chunk.length,
                    onBytesWritten = { sentInChunk ->
                        val totalSent = offset + sentInChunk
                        val pct = TusChunkPlanner.progressPercent(totalSent, totalLength)
                        setProgressAsync(
                            workDataOf(
                                KEY_PROGRESS_PCT to pct,
                                KEY_UPLOADED_BYTES to totalSent,
                                KEY_TOTAL_BYTES to totalLength,
                            ),
                        )
                    },
                )
                val patchResp = api.patchUploadChunk(
                    uploadId = uploadId,
                    uploadOffset = chunk.offset,
                    chunk = body,
                )
                when {
                    patchResp.isSuccessful -> {
                        offset = patchResp.headers()["Upload-Offset"]?.toLongOrNull()
                            ?: chunk.endExclusive
                        createdNodeId = patchResp.headers()["X-Node-Id"]?.toLongOrNull() ?: createdNodeId
                        pendingUploadDao.upsert(
                            PendingUploadEntity(
                                localKey = localKey,
                                uploadId = uploadId,
                                totalLength = totalLength,
                                lastOffset = offset,
                                updatedAtEpochMs = System.currentTimeMillis(),
                            ),
                        )
                        setForeground(createForegroundInfo(notifId, filename, offset, totalLength, false))
                    }
                    patchResp.code() == 409 -> {
                        // Offset mismatch: re-query HEAD offset on next loop iteration
                        val headResp = api.getUploadOffset(uploadId)
                        if (headResp.isSuccessful) {
                            offset = headResp.headers()["Upload-Offset"]?.toLongOrNull() ?: offset
                        } else {
                            return@withContext Result.retry()
                        }
                    }
                    patchResp.code() in 500..599 || patchResp.code() == 429 -> {
                        setForeground(createForegroundInfo(notifId, filename, offset, totalLength, waiting = true))
                        return@withContext Result.retry()
                    }
                    else -> {
                        pendingUploadDao.deleteByKey(localKey)
                        return@withContext Result.failure(workDataOf(KEY_ERROR to "HTTP ${patchResp.code()}"))
                    }
                }
            }

            pendingUploadDao.deleteByKey(localKey)
            if (!mediaId.isNullOrBlank() && !sha256.isNullOrBlank()) {
                backupRecordDao.upsertAll(
                    listOf(
                        BackupRecordEntity(
                            mediaId = mediaId,
                            sha256 = sha256,
                            status = "BACKED_UP",
                            updatedAtEpochMs = System.currentTimeMillis(),
                        ),
                    ),
                )
            }
            Result.success(
                workDataOf(
                    KEY_NODE_ID to (createdNodeId ?: -1L),
                    KEY_PROGRESS_PCT to 100,
                    KEY_MEDIA_ID to (mediaId ?: ""),
                ),
            )
        } catch (io: IOException) {
            setForeground(createForegroundInfo(notifId, filename, 0L, totalLength, waiting = true))
            Result.retry()
        } catch (t: Throwable) {
            Result.failure(workDataOf(KEY_ERROR to (t.message ?: "Upload failed")))
        }
    }

    private fun resolveUriMetadata(
        uri: Uri,
        fallbackName: String?,
        fallbackMime: String?,
    ): Triple<String, String, Long>? {
        val resolver = applicationContext.contentResolver
        var name = fallbackName
        var size = -1L
        resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)
            ?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val nameIdx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    val sizeIdx = cursor.getColumnIndex(OpenableColumns.SIZE)
                    if (nameIdx >= 0 && name.isNullOrBlank()) {
                        name = cursor.getString(nameIdx)
                    }
                    if (sizeIdx >= 0 && !cursor.isNull(sizeIdx)) {
                        size = cursor.getLong(sizeIdx)
                    }
                }
            }
        if (size < 0L) {
            size = resolver.openAssetFileDescriptor(uri, "r")?.use { it.length } ?: -1L
        }
        if (size < 0L) return null
        val resolvedName = name?.takeIf { it.isNotBlank() } ?: "upload_${System.currentTimeMillis()}.bin"
        val resolvedMime = fallbackMime ?: resolver.getType(uri) ?: "application/octet-stream"
        return Triple(resolvedName, resolvedMime, size)
    }

    private fun ensureNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val nm = applicationContext.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            if (nm.getNotificationChannel(CHANNEL_ID) == null) {
                nm.createNotificationChannel(
                    NotificationChannel(
                        CHANNEL_ID,
                        "Tải lên & Tải xuống RustDrive",
                        NotificationManager.IMPORTANCE_LOW,
                    ),
                )
            }
        }
    }

    private fun createForegroundInfo(
        notifId: Int,
        filename: String,
        uploaded: Long,
        total: Long,
        waiting: Boolean,
    ): ForegroundInfo {
        val routeLabel = connectionManager.state.value.activeRoute.displayLabel
        val pct = TusChunkPlanner.progressPercent(uploaded, total)
        val cancelIntent = WorkManager.getInstance(applicationContext).createCancelPendingIntent(id)

        val title = if (waiting) {
            "RustDrive · Đang chờ nối lại"
        } else {
            "RustDrive · Đang tải lên ($pct%)"
        }
        val text = if (waiting) {
            "$filename · Tự tiếp tục từ $pct% khi có mạng (tus 50 MB)"
        } else {
            "$filename · Qua $routeLabel"
        }

        val notification = NotificationCompat.Builder(applicationContext, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.stat_sys_upload)
            .setContentTitle(title)
            .setContentText(text)
            .setOngoing(true)
            .setProgress(100, pct, waiting)
            .addAction(android.R.drawable.ic_menu_close_clear_cancel, "Hủy bỏ", cancelIntent)
            .build()

        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            ForegroundInfo(
                notifId,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC,
            )
        } else {
            ForegroundInfo(notifId, notification)
        }
    }

    private class UriSliceRequestBody(
        private val openStream: () -> InputStream?,
        private val offset: Long,
        private val length: Long,
        private val onBytesWritten: (Long) -> Unit,
    ) : RequestBody() {
        override fun contentType() = "application/offset+octet-stream".toMediaType()
        override fun contentLength(): Long = length
        override fun isOneShot(): Boolean = true

        override fun writeTo(sink: BufferedSink) {
            val stream = openStream() ?: throw IOException("Unable to open upload URI stream")
            stream.use { input ->
                skipFully(input, offset)
                val buffer = ByteArray(128 * 1024)
                var remaining = length
                var written = 0L
                var lastReported = 0L
                while (remaining > 0L) {
                    val toRead = min(remaining, buffer.size.toLong()).toInt()
                    val read = input.read(buffer, 0, toRead)
                    if (read <= 0) break
                    sink.write(buffer, 0, read)
                    remaining -= read
                    written += read
                    if (written - lastReported >= 512 * 1024L || remaining == 0L) {
                        lastReported = written
                        onBytesWritten(written)
                    }
                }
            }
        }

        private fun skipFully(input: InputStream, bytesToSkip: Long) {
            var remaining = bytesToSkip
            val skipBuf = ByteArray(8192)
            while (remaining > 0L) {
                val skipped = input.skip(remaining)
                if (skipped > 0L) {
                    remaining -= skipped
                } else {
                    val read = input.read(skipBuf, 0, min(remaining, skipBuf.size.toLong()).toInt())
                    if (read < 0) throw IOException("Unexpected EOF while seeking upload offset")
                    remaining -= read
                }
            }
        }
    }

    companion object {
        const val CHANNEL_ID = "rustdrive_transfers"
        const val KEY_URI = "uri"
        const val KEY_PARENT_ID = "parent_id"
        const val KEY_FILENAME = "filename"
        const val KEY_MIME = "mime"
        const val KEY_MEDIA_ID = "media_id"
        const val KEY_SHA256 = "sha256"
        const val KEY_PROGRESS_PCT = "progress_pct"
        const val KEY_UPLOADED_BYTES = "uploaded_bytes"
        const val KEY_TOTAL_BYTES = "total_bytes"
        const val KEY_NODE_ID = "node_id"
        const val KEY_ERROR = "error"

        fun buildWorkRequest(
            uri: Uri,
            parentId: Long? = null,
            filename: String? = null,
            mime: String? = null,
            mediaId: String? = null,
            sha256: String? = null,
            wifiOnly: Boolean = false,
            requiresCharging: Boolean = false,
        ): OneTimeWorkRequest {
            val constraints = Constraints.Builder()
                .setRequiredNetworkType(if (wifiOnly) NetworkType.UNMETERED else NetworkType.CONNECTED)
                .setRequiresCharging(requiresCharging)
                .build()

            val data: Data = workDataOf(
                KEY_URI to uri.toString(),
                KEY_PARENT_ID to (parentId ?: -1L),
                KEY_FILENAME to filename,
                KEY_MIME to mime,
                KEY_MEDIA_ID to mediaId,
                KEY_SHA256 to sha256,
            )

            return OneTimeWorkRequestBuilder<TusUploadWorker>()
                .setConstraints(constraints)
                .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 10, TimeUnit.SECONDS)
                .setInputData(data)
                .addTag("rustdrive_upload")
                .build()
        }
    }
}
