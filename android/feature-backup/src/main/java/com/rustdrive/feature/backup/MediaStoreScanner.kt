package com.rustdrive.feature.backup

import android.content.ContentUris
import android.content.Context
import android.net.Uri
import android.provider.MediaStore
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.security.MessageDigest
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import javax.inject.Inject
import javax.inject.Singleton

data class LocalMediaItem(
    val mediaId: String,
    val contentUri: Uri,
    val displayName: String,
    val mimeType: String,
    val sizeBytes: Long,
    val dateAddedSec: Long,
    val bucketName: String,
    val isVideo: Boolean,
)

data class MediaAlbumSummary(
    val bucketName: String,
    val count: Int,
)

data class MediaTimelineGroup(
    val title: String,
    val items: List<LocalMediaItem>,
)

@Singleton
class MediaStoreScanner @Inject constructor(
    @ApplicationContext private val context: Context,
) {
    suspend fun scanMedia(limit: Int = 1000): List<LocalMediaItem> = withContext(Dispatchers.IO) {
        val items = mutableListOf<LocalMediaItem>()
        items += queryCollection(
            uri = MediaStore.Images.Media.EXTERNAL_CONTENT_URI,
            isVideo = false,
            limit = limit,
        )
        items += queryCollection(
            uri = MediaStore.Video.Media.EXTERNAL_CONTENT_URI,
            isVideo = true,
            limit = limit,
        )
        items.sortedByDescending { it.dateAddedSec }
    }

    private fun queryCollection(
        uri: Uri,
        isVideo: Boolean,
        limit: Int,
    ): List<LocalMediaItem> {
        val result = mutableListOf<LocalMediaItem>()
        val projection = arrayOf(
            MediaStore.MediaColumns._ID,
            MediaStore.MediaColumns.DISPLAY_NAME,
            MediaStore.MediaColumns.MIME_TYPE,
            MediaStore.MediaColumns.SIZE,
            MediaStore.MediaColumns.DATE_ADDED,
            MediaStore.MediaColumns.BUCKET_DISPLAY_NAME,
        )
        val sortOrder = "${MediaStore.MediaColumns.DATE_ADDED} DESC"
        runCatching {
            context.contentResolver.query(uri, projection, null, null, sortOrder)?.use { cursor ->
                val idCol = cursor.getColumnIndexOrThrow(MediaStore.MediaColumns._ID)
                val nameCol = cursor.getColumnIndexOrThrow(MediaStore.MediaColumns.DISPLAY_NAME)
                val mimeCol = cursor.getColumnIndexOrThrow(MediaStore.MediaColumns.MIME_TYPE)
                val sizeCol = cursor.getColumnIndexOrThrow(MediaStore.MediaColumns.SIZE)
                val dateCol = cursor.getColumnIndexOrThrow(MediaStore.MediaColumns.DATE_ADDED)
                val bucketCol = cursor.getColumnIndex(MediaStore.MediaColumns.BUCKET_DISPLAY_NAME)

                while (cursor.moveToNext() && result.size < limit) {
                    val rawId = cursor.getLong(idCol)
                    val contentUri = ContentUris.withAppendedId(uri, rawId)
                    val name = cursor.getString(nameCol) ?: "media_$rawId"
                    val mime = cursor.getString(mimeCol) ?: if (isVideo) "video/mp4" else "image/jpeg"
                    val size = cursor.getLong(sizeCol)
                    val dateSec = cursor.getLong(dateCol)
                    val bucket = if (bucketCol >= 0) cursor.getString(bucketCol) ?: "Khác" else "Khác"
                    val prefix = if (isVideo) "vid" else "img"
                    result += LocalMediaItem(
                        mediaId = "${prefix}_$rawId",
                        contentUri = contentUri,
                        displayName = name,
                        mimeType = mime,
                        sizeBytes = size,
                        dateAddedSec = dateSec,
                        bucketName = bucket,
                        isVideo = isVideo,
                    )
                }
            }
        }
        return result
    }

    fun computeAlbums(items: List<LocalMediaItem>): List<MediaAlbumSummary> =
        items.groupBy { it.bucketName }
            .map { (name, list) -> MediaAlbumSummary(bucketName = name, count = list.size) }
            .sortedByDescending { it.count }

    fun groupByDate(items: List<LocalMediaItem>): List<MediaTimelineGroup> {
        val calNow = Calendar.getInstance()
        val todayDay = dayKey(calNow)
        val calYesterday = Calendar.getInstance().apply { add(Calendar.DAY_OF_YEAR, -1) }
        val yesterdayDay = dayKey(calYesterday)
        val dateFmt = SimpleDateFormat("dd/MM/yyyy", Locale("vi", "VN"))

        return items.groupBy { item ->
            val cal = Calendar.getInstance().apply { timeInMillis = item.dateAddedSec * 1000L }
            when (dayKey(cal)) {
                todayDay -> "Hôm nay · ${dateFmt.format(Date(item.dateAddedSec * 1000L))}"
                yesterdayDay -> "Hôm qua · ${dateFmt.format(Date(item.dateAddedSec * 1000L))}"
                else -> dateFmt.format(Date(item.dateAddedSec * 1000L))
            }
        }.map { (title, list) -> MediaTimelineGroup(title = title, items = list) }
    }

    private fun dayKey(cal: Calendar): Long =
        cal.get(Calendar.YEAR) * 1000L + cal.get(Calendar.DAY_OF_YEAR)

    suspend fun computeSha256(uri: Uri): String? = withContext(Dispatchers.IO) {
        runCatching {
            val digest = MessageDigest.getInstance("SHA-256")
            context.contentResolver.openInputStream(uri)?.use { input ->
                val buf = ByteArray(64 * 1024)
                while (true) {
                    val read = input.read(buf)
                    if (read <= 0) break
                    digest.update(buf, 0, read)
                }
            } ?: return@withContext null
            digest.digest().joinToString("") { b -> "%02x".format(b) }
        }.getOrNull()
    }
}
