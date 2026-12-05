package com.rustdrive.feature.files

import com.rustdrive.core.network.dto.ArchiveEntryDto
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ArchiveExplorerTest {

    @Test
    fun `sanitizeArchivePath blocks traversal and normalizes valid paths`() {
        assertNull(ArchiveExplorer.sanitizeArchivePath("../etc/passwd"))
        assertNull(ArchiveExplorer.sanitizeArchivePath("docs/../../secret.txt"))
        assertNull(ArchiveExplorer.sanitizeArchivePath("C:\\Windows\\System32\\cmd.exe"))
        assertNull(ArchiveExplorer.sanitizeArchivePath("bad\u0000path.txt"))
        assertNull(ArchiveExplorer.sanitizeArchivePath("/"))

        assertEquals("docs/readme.txt", ArchiveExplorer.sanitizeArchivePath("/docs\\readme.txt/"))
        assertEquals("notes.md", ArchiveExplorer.sanitizeArchivePath("notes.md"))
    }

    @Test
    fun `listDirectoryChildren synthesizes folders, filters unsafe paths, and sorts dirs first`() {
        val entries = listOf(
            ArchiveEntryDto(path = "z_root.txt", name = "z_root.txt", isDir = false, sizeBytes = 10),
            ArchiveEntryDto(path = "docs/sub/plan.md", name = "plan.md", isDir = false, sizeBytes = 200),
            ArchiveEntryDto(path = "docs/alpha.txt", name = "alpha.txt", isDir = false, sizeBytes = 50),
            ArchiveEntryDto(path = "../evil.sh", name = "evil.sh", isDir = false, sizeBytes = 99),
        )

        val rootItems = ArchiveExplorer.listDirectoryChildren(entries, "")
        assertEquals(2, rootItems.size)
        assertTrue(rootItems[0].isDir)
        assertEquals("docs", rootItems[0].name)
        assertFalse(rootItems[1].isDir)
        assertEquals("z_root.txt", rootItems[1].name)

        val docsItems = ArchiveExplorer.listDirectoryChildren(entries, "docs")
        assertEquals(2, docsItems.size)
        assertTrue(docsItems[0].isDir)
        assertEquals("sub", docsItems[0].name)
        assertEquals("docs/sub", docsItems[0].path)
        assertFalse(docsItems[1].isDir)
        assertEquals("alpha.txt", docsItems[1].name)

        assertEquals("docs", ArchiveExplorer.parentDirectory("docs/sub"))
        assertEquals("", ArchiveExplorer.parentDirectory("docs"))
        assertEquals(
            listOf("ZIP" to "", "docs" to "docs", "sub" to "docs/sub"),
            ArchiveExplorer.breadcrumbs("docs/sub"),
        )
    }

    @Test
    fun `spreadsheet csv parser handles quotes, commas, and pagination`() {
        val csv = listOf(
            "Name,Note,Score",
            "\"Alice, B.\",\"Says \"\"Hi\"\"\",95",
            "Bob,Plain,80",
            "Charlie,Third,70",
        ).joinToString("\n")

        val page = SpreadsheetParser.parseCsv(csv, sheetName = "grades.csv", offset = 0, limit = 2)
        assertEquals(listOf("grades.csv"), page.sheets)
        assertEquals(4, page.totalRows)
        assertEquals(3, page.totalCols)
        assertEquals(2, page.rows.size)
        assertEquals(listOf("Alice, B.", "Says \"Hi\"", "95"), page.rows[1])
    }
}
