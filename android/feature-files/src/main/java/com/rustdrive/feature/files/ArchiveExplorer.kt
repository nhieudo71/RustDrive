package com.rustdrive.feature.files

import com.rustdrive.core.network.dto.ArchiveEntryDto
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.zip.ZipFile

data class ArchiveNodeItem(
    val name: String,
    val path: String,
    val isDir: Boolean,
    val sizeBytes: Long,
    val compressedBytes: Long,
    val modifiedAt: String? = null,
)

/**
 * Pure-Kotlin helper for ZIP archive path sanitization, virtual folder navigation,
 * and offline [ZipFile] inspection.
 */
object ArchiveExplorer {

    private const val DEFAULT_MAX_PREVIEW_BYTES = 2L * 1024 * 1024 // 2 MB

    /**
     * Normalizes an archive entry path and rejects any path-traversal (`..`),
     * null-byte, or drive-letter attempts. Returns `null` if unsafe or empty.
     */
    fun sanitizeArchivePath(rawPath: String): String? {
        if (rawPath.contains('\u0000')) return null
        val normalized = rawPath
            .replace('\\', '/')
            .trim()
            .trimStart('/')
            .trimEnd('/')
        if (normalized.isEmpty()) return null
        // Reject Windows drive letters like "C:/..."
        if (normalized.length >= 2 && normalized[1] == ':' && normalized[0].isLetter()) return null
        val segments = normalized.split('/')
        if (segments.any { it.isEmpty() || it == "." || it == ".." }) return null
        return segments.joinToString("/")
    }

    /**
     * Lists immediate children (folders first, then files, sorted case-insensitively)
     * inside [currentDir] ("" for root, or `"folder/sub"`).
     */
    fun listDirectoryChildren(
        entries: List<ArchiveEntryDto>,
        currentDir: String,
    ): List<ArchiveNodeItem> {
        val cleanDir = if (currentDir.isBlank()) "" else sanitizeArchivePath(currentDir).orEmpty()
        val prefix = if (cleanDir.isEmpty()) "" else "$cleanDir/"

        val itemsByName = linkedMapOf<String, ArchiveNodeItem>()

        for (entry in entries) {
            val safePath = sanitizeArchivePath(entry.path) ?: continue
            if (prefix.isNotEmpty() && !safePath.startsWith(prefix)) continue
            val remainder = safePath.removePrefix(prefix)
            if (remainder.isEmpty()) continue

            val slashIdx = remainder.indexOf('/')
            if (slashIdx >= 0) {
                // Virtual or nested folder
                val folderName = remainder.substring(0, slashIdx)
                val folderPath = if (prefix.isEmpty()) folderName else "$prefix$folderName"
                if (folderName !in itemsByName) {
                    itemsByName[folderName] = ArchiveNodeItem(
                        name = folderName,
                        path = folderPath,
                        isDir = true,
                        sizeBytes = 0L,
                        compressedBytes = 0L,
                    )
                }
            } else {
                // Immediate child (explicit dir or file)
                val existing = itemsByName[remainder]
                if (existing == null || (!existing.isDir && entry.isDir)) {
                    itemsByName[remainder] = ArchiveNodeItem(
                        name = remainder,
                        path = safePath,
                        isDir = entry.isDir,
                        sizeBytes = entry.sizeBytes,
                        compressedBytes = entry.compressedBytes,
                        modifiedAt = entry.modifiedAt,
                    )
                }
            }
        }

        return itemsByName.values.sortedWith(
            compareByDescending<ArchiveNodeItem> { it.isDir }
                .thenBy { it.name.lowercase() },
        )
    }

    fun parentDirectory(currentDir: String): String {
        val clean = sanitizeArchivePath(currentDir) ?: return ""
        val idx = clean.lastIndexOf('/')
        return if (idx < 0) "" else clean.substring(0, idx)
    }

    fun breadcrumbs(currentDir: String): List<Pair<String, String>> {
        val result = mutableListOf("ZIP" to "")
        val clean = sanitizeArchivePath(currentDir) ?: return result
        val parts = clean.split('/')
        var acc = ""
        for (part in parts) {
            acc = if (acc.isEmpty()) part else "$acc/$part"
            result.add(part to acc)
        }
        return result
    }

    fun readOfflineZipEntries(zipFile: File, maxEntries: Int = 5000): List<ArchiveEntryDto> {
        val entries = mutableListOf<ArchiveEntryDto>()
        ZipFile(zipFile).use { zf ->
            val enumEntries = zf.entries()
            while (enumEntries.hasMoreElements() && entries.size < maxEntries) {
                val e = enumEntries.nextElement()
                val safePath = sanitizeArchivePath(e.name) ?: continue
                val name = safePath.substringAfterLast('/')
                entries.add(
                    ArchiveEntryDto(
                        path = safePath,
                        name = name,
                        isDir = e.isDirectory,
                        sizeBytes = e.size.coerceAtLeast(0L),
                        compressedBytes = e.compressedSize.coerceAtLeast(0L),
                    ),
                )
            }
        }
        return entries
    }

    fun readOfflineZipEntryBytes(
        zipFile: File,
        entryPath: String,
        maxBytes: Long = DEFAULT_MAX_PREVIEW_BYTES,
    ): ByteArray? {
        val safeTarget = sanitizeArchivePath(entryPath) ?: return null
        return runCatching {
            ZipFile(zipFile).use { zf ->
                val enumEntries = zf.entries()
                while (enumEntries.hasMoreElements()) {
                    val e = enumEntries.nextElement()
                    if (!e.isDirectory && sanitizeArchivePath(e.name) == safeTarget) {
                        zf.getInputStream(e).use { input ->
                            val out = ByteArrayOutputStream()
                            val buf = ByteArray(8192)
                            var total = 0L
                            while (total < maxBytes) {
                                val toRead = minOf(buf.size.toLong(), maxBytes - total).toInt()
                                val read = input.read(buf, 0, toRead)
                                if (read <= 0) break
                                out.write(buf, 0, read)
                                total += read
                            }
                            return@use out.toByteArray()
                        }
                    }
                }
                null
            }
        }.getOrNull()
    }

    fun extractOfflineZipEntryToFile(
        zipFile: File,
        entryPath: String,
        destFile: File,
        maxBytes: Long = 50L * 1024 * 1024,
    ): File? {
        val safeTarget = sanitizeArchivePath(entryPath) ?: return null
        return runCatching {
            ZipFile(zipFile).use { zf ->
                val enumEntries = zf.entries()
                while (enumEntries.hasMoreElements()) {
                    val e = enumEntries.nextElement()
                    if (!e.isDirectory && sanitizeArchivePath(e.name) == safeTarget) {
                        destFile.parentFile?.mkdirs()
                        zf.getInputStream(e).use { input ->
                            destFile.outputStream().use { output ->
                                val buf = ByteArray(8192)
                                var total = 0L
                                while (true) {
                                    val read = input.read(buf)
                                    if (read <= 0) break
                                    total += read
                                    require(total <= maxBytes) { "Entry exceeds 50 MB offline extract cap" }
                                    output.write(buf, 0, read)
                                }
                            }
                        }
                        return@use destFile
                    }
                }
                null
            }
        }.getOrNull()
    }
}
