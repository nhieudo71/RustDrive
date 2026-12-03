package com.rustdrive.core.data

import com.rustdrive.core.network.NetworkConfig
import java.nio.charset.StandardCharsets
import java.util.Base64
import kotlin.math.min

data class TusChunkRange(
    val offset: Long,
    val length: Long,
) {
    val endExclusive: Long get() = offset + length
}

/**
 * Pure Kotlin planner for tus 1.0 resumable uploads with chunk size `<= 50 MiB`
 * (compatible with Cloudflare Quick Tunnel request size limits).
 */
object TusChunkPlanner {

    const val MAX_CHUNK_BYTES: Long = NetworkConfig.TUS_MAX_CHUNK_BYTES

    fun planNextChunk(
        totalLength: Long,
        currentOffset: Long,
        maxChunkBytes: Long = MAX_CHUNK_BYTES,
    ): TusChunkRange? {
        require(totalLength >= 0L) { "totalLength must be >= 0" }
        require(currentOffset >= 0L) { "currentOffset must be >= 0" }
        require(maxChunkBytes in 1L..MAX_CHUNK_BYTES) {
            "maxChunkBytes must be between 1 and $MAX_CHUNK_BYTES"
        }
        if (currentOffset >= totalLength) return null
        val remaining = totalLength - currentOffset
        val length = min(remaining, maxChunkBytes)
        return TusChunkRange(offset = currentOffset, length = length)
    }

    fun planAllChunks(
        totalLength: Long,
        startOffset: Long = 0L,
        maxChunkBytes: Long = MAX_CHUNK_BYTES,
    ): List<TusChunkRange> {
        if (totalLength <= 0L || startOffset >= totalLength) return emptyList()
        val chunks = mutableListOf<TusChunkRange>()
        var cursor = startOffset
        while (cursor < totalLength) {
            val next = planNextChunk(totalLength, cursor, maxChunkBytes) ?: break
            chunks.add(next)
            cursor = next.endExclusive
        }
        return chunks
    }

    /**
     * Encodes `Upload-Metadata` per tus 1.0 (`key base64value,key2 base64value2`).
     */
    fun encodeUploadMetadata(
        filename: String,
        mimeType: String? = null,
        parentId: Long? = null,
        sha256: String? = null,
    ): String {
        val encoder = Base64.getEncoder()
        val pairs = mutableListOf<String>()
        fun addPair(key: String, value: String) {
            val b64 = encoder.encodeToString(value.toByteArray(StandardCharsets.UTF_8))
            pairs.add("$key $b64")
        }
        addPair("filename", filename)
        mimeType?.takeIf { it.isNotBlank() }?.let { addPair("mime", it) }
        parentId?.let { addPair("parent_id", it.toString()) }
        sha256?.takeIf { it.isNotBlank() }?.let { addPair("sha256", it.lowercase()) }
        return pairs.joinToString(",")
    }

    fun progressPercent(uploadedBytes: Long, totalBytes: Long): Int {
        if (totalBytes <= 0L) return 100
        return ((uploadedBytes.coerceIn(0L, totalBytes) * 100L) / totalBytes).toInt()
    }
}
