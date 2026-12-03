package com.rustdrive.core.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.charset.StandardCharsets
import java.util.Base64

class TusChunkPlannerTest {

    @Test
    fun `empty file returns null next chunk and 100 percent progress`() {
        assertNull(TusChunkPlanner.planNextChunk(totalLength = 0L, currentOffset = 0L))
        assertTrue(TusChunkPlanner.planAllChunks(totalLength = 0L).isEmpty())
        assertEquals(100, TusChunkPlanner.progressPercent(0L, 0L))
    }

    @Test
    fun `chunks large file into 50 MiB slices and resumes mid-file`() {
        val fiftyMiB = 50L * 1024L * 1024L
        val total = 120L * 1024L * 1024L // 120 MiB = 50 + 50 + 20

        val chunks = TusChunkPlanner.planAllChunks(totalLength = total)
        assertEquals(3, chunks.size)
        assertEquals(TusChunkRange(0L, fiftyMiB), chunks[0])
        assertEquals(TusChunkRange(fiftyMiB, fiftyMiB), chunks[1])
        assertEquals(TusChunkRange(2L * fiftyMiB, 20L * 1024L * 1024L), chunks[2])

        // Resume after network switch at 75 MiB
        val resumeOffset = 75L * 1024L * 1024L
        val resumed = TusChunkPlanner.planAllChunks(totalLength = total, startOffset = resumeOffset)
        assertEquals(1, resumed.size)
        assertEquals(TusChunkRange(resumeOffset, 45L * 1024L * 1024L), resumed[0])
    }

    @Test
    fun `encodeUploadMetadata base64 encodes utf8 filename, mime, parent_id, sha256`() {
        val header = TusChunkPlanner.encodeUploadMetadata(
            filename = "Báo cáo 2026.pdf",
            mimeType = "application/pdf",
            parentId = 42L,
            sha256 = "AB" + "0".repeat(62),
        )
        val map = header.split(",").associate { pair ->
            val parts = pair.trim().split(" ", limit = 2)
            parts[0] to String(Base64.getDecoder().decode(parts[1]), StandardCharsets.UTF_8)
        }
        assertEquals("Báo cáo 2026.pdf", map["filename"])
        assertEquals("application/pdf", map["mime"])
        assertEquals("42", map["parent_id"])
        assertEquals("ab" + "0".repeat(62), map["sha256"])
    }
}
