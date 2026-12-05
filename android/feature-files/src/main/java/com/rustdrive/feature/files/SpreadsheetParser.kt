package com.rustdrive.feature.files

import com.rustdrive.core.network.dto.SheetsPreviewResponse
import org.xmlpull.v1.XmlPullParser
import org.xmlpull.v1.XmlPullParserFactory
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.zip.ZipInputStream

/**
 * Lightweight local spreadsheet parser for `.csv` and offline `.xlsx` fallback.
 * Produces [SheetsPreviewResponse] matching the backend `/preview/sheets` contract.
 */
object SpreadsheetParser {

    private const val MAX_CSV_BYTES = 2 * 1024 * 1024 // 2 MB
    private const val MAX_XML_ENTRY_BYTES = 8L * 1024 * 1024 // 8 MB
    private const val MAX_OFFLINE_ROWS = 1000
    private const val MAX_OFFLINE_COLS = 256

    private fun newSafePullParser(): XmlPullParser =
        XmlPullParserFactory.newInstance().apply { isNamespaceAware = false }.newPullParser().apply {
            runCatching { setFeature(XmlPullParser.FEATURE_PROCESS_DOCDECL, false) }
            runCatching { setFeature("http://apache.org/xml/features/disallow-doctype-decl", true) }
            runCatching { setFeature("http://xml.org/sax/features/external-general-entities", false) }
            runCatching { setFeature("http://xml.org/sax/features/external-parameter-entities", false) }
        }

    fun parseCsv(text: String, sheetName: String = "CSV", offset: Int = 0, limit: Int = 200): SheetsPreviewResponse {
        val allRows = parseCsvRows(text)
        val totalRows = allRows.size
        val totalCols = allRows.maxOfOrNull { it.size } ?: 0
        val sliced = allRows.drop(offset).take(limit).map { row ->
            if (row.size < totalCols) row + List(totalCols - row.size) { "" } else row
        }
        return SheetsPreviewResponse(
            sheets = listOf(sheetName),
            activeSheet = 0,
            sheetName = sheetName,
            totalRows = totalRows,
            totalCols = totalCols,
            offset = offset,
            limit = limit,
            rows = sliced,
        )
    }

    fun parseCsvFile(file: File, offset: Int = 0, limit: Int = 200): SheetsPreviewResponse {
        val bytes = file.inputStream().use { input ->
            val buf = ByteArray(MAX_CSV_BYTES)
            val read = input.read(buf)
            if (read <= 0) ByteArray(0) else buf.copyOf(read)
        }
        val text = bytes.toString(Charsets.UTF_8)
        return parseCsv(text, sheetName = file.name, offset = offset, limit = limit)
    }

    fun parseXlsxFile(file: File, sheetIndex: Int = 0, offset: Int = 0, limit: Int = 200): Result<SheetsPreviewResponse> =
        runCatching {
            val entries = mutableMapOf<String, ByteArray>()
            file.inputStream().use { fis ->
                ZipInputStream(fis).use { zis ->
                    var entry = zis.nextEntry
                    while (entry != null) {
                        val name = entry.name.replace('\\', '/')
                        if (!entry.isDirectory && (
                                name == "xl/sharedStrings.xml" ||
                                    name == "xl/workbook.xml" ||
                                    (name.startsWith("xl/worksheets/sheet") && name.endsWith(".xml"))
                                )
                        ) {
                            entries[name] = readBounded(zis)
                        }
                        zis.closeEntry()
                        entry = zis.nextEntry
                    }
                }
            }

            val sharedStrings = entries["xl/sharedStrings.xml"]
                ?.let { parseSharedStrings(ByteArrayInputStream(it)) }
                ?: emptyList()

            val sheetNames = entries["xl/workbook.xml"]
                ?.let { parseWorkbookSheetNames(ByteArrayInputStream(it)) }
                ?.takeIf { it.isNotEmpty() }
                ?: listOf("Sheet1")

            val worksheetKeys = entries.keys
                .filter { it.startsWith("xl/worksheets/sheet") && it.endsWith(".xml") }
                .sortedBy { key ->
                    key.removePrefix("xl/worksheets/sheet").removeSuffix(".xml").toIntOrNull() ?: Int.MAX_VALUE
                }

            val safeIndex = sheetIndex.coerceIn(0, maxOf(0, worksheetKeys.size - 1))
            val targetXml = worksheetKeys.getOrNull(safeIndex)?.let { entries[it] }
                ?: error("Không tìm thấy dữ liệu worksheet trong tệp XLSX")

            val allRows = parseWorksheet(ByteArrayInputStream(targetXml), sharedStrings)
            val totalRows = allRows.size
            val totalCols = allRows.maxOfOrNull { it.size } ?: 0
            val sliced = allRows.drop(offset).take(limit).map { row ->
                if (row.size < totalCols) row + List(totalCols - row.size) { "" } else row
            }

            SheetsPreviewResponse(
                sheets = sheetNames,
                activeSheet = safeIndex,
                sheetName = sheetNames.getOrElse(safeIndex) { "Sheet${safeIndex + 1}" },
                totalRows = totalRows,
                totalCols = totalCols,
                offset = offset,
                limit = limit,
                rows = sliced,
            )
        }

    internal fun parseCsvRows(text: String): List<List<String>> {
        if (text.isEmpty()) return emptyList()
        val rows = mutableListOf<List<String>>()
        var currentRow = mutableListOf<String>()
        val field = StringBuilder()
        var inQuotes = false
        var i = 0
        while (i < text.length) {
            val c = text[i]
            if (inQuotes) {
                if (c == '"') {
                    if (i + 1 < text.length && text[i + 1] == '"') {
                        field.append('"')
                        i++
                    } else {
                        inQuotes = false
                    }
                } else {
                    field.append(c)
                }
            } else {
                when (c) {
                    '"' -> inQuotes = true
                    ',' -> {
                        currentRow.add(field.toString())
                        field.clear()
                    }
                    '\r' -> {
                        if (i + 1 < text.length && text[i + 1] == '\n') i++
                        currentRow.add(field.toString())
                        field.clear()
                        rows.add(currentRow)
                        currentRow = mutableListOf()
                        if (rows.size >= MAX_OFFLINE_ROWS) return rows
                    }
                    '\n' -> {
                        currentRow.add(field.toString())
                        field.clear()
                        rows.add(currentRow)
                        currentRow = mutableListOf()
                        if (rows.size >= MAX_OFFLINE_ROWS) return rows
                    }
                    else -> field.append(c)
                }
            }
            i++
        }
        if (field.isNotEmpty() || currentRow.isNotEmpty()) {
            currentRow.add(field.toString())
            rows.add(currentRow)
        }
        return rows
    }

    private fun readBounded(zis: ZipInputStream): ByteArray {
        val out = ByteArrayOutputStream()
        val buf = ByteArray(8192)
        var total = 0L
        while (true) {
            val read = zis.read(buf)
            if (read <= 0) break
            total += read
            require(total <= MAX_XML_ENTRY_BYTES) { "XML entry exceeds 8 MB safety limit" }
            out.write(buf, 0, read)
        }
        return out.toByteArray()
    }

    private fun parseSharedStrings(stream: ByteArrayInputStream): List<String> {
        val parser = newSafePullParser()
        parser.setInput(stream, "UTF-8")
        val list = mutableListOf<String>()
        var inSi = false
        var inT = false
        var sb = StringBuilder()
        var event = parser.eventType
        while (event != XmlPullParser.END_DOCUMENT) {
            when (event) {
                XmlPullParser.START_TAG -> when (localName(parser.name)) {
                    "si" -> {
                        inSi = true
                        sb = StringBuilder()
                    }
                    "t" -> if (inSi) inT = true
                }
                XmlPullParser.TEXT -> if (inT) sb.append(parser.text.orEmpty())
                XmlPullParser.END_TAG -> when (localName(parser.name)) {
                    "t" -> inT = false
                    "si" -> {
                        list.add(sb.toString())
                        inSi = false
                    }
                }
            }
            event = parser.next()
        }
        return list
    }

    private fun parseWorkbookSheetNames(stream: ByteArrayInputStream): List<String> {
        val parser = newSafePullParser()
        parser.setInput(stream, "UTF-8")
        val names = mutableListOf<String>()
        var event = parser.eventType
        while (event != XmlPullParser.END_DOCUMENT) {
            if (event == XmlPullParser.START_TAG && localName(parser.name) == "sheet") {
                val name = parser.getAttributeValue(null, "name")
                if (!name.isNullOrBlank()) names.add(name)
            }
            event = parser.next()
        }
        return names
    }

    private fun parseWorksheet(stream: ByteArrayInputStream, sharedStrings: List<String>): List<List<String>> {
        val parser = newSafePullParser()
        parser.setInput(stream, "UTF-8")
        val rows = mutableListOf<List<String>>()
        var currentRow = mutableListOf<String>()
        var inRow = false
        var cellType: String? = null
        var cellColIdx = -1
        var inV = false
        var inIsT = false
        var cellVal = StringBuilder()

        var event = parser.eventType
        while (event != XmlPullParser.END_DOCUMENT) {
            when (event) {
                XmlPullParser.START_TAG -> when (localName(parser.name)) {
                    "row" -> {
                        inRow = true
                        currentRow = mutableListOf()
                    }
                    "c" -> if (inRow) {
                        cellType = parser.getAttributeValue(null, "t")
                        val ref = parser.getAttributeValue(null, "r")
                        cellColIdx = ref?.let { columnIndexFromRef(it) } ?: currentRow.size
                        cellVal = StringBuilder()
                    }
                    "v" -> if (inRow) inV = true
                    "t" -> if (inRow && cellType == "inlineStr") inIsT = true
                }
                XmlPullParser.TEXT -> if (inV || inIsT) cellVal.append(parser.text.orEmpty())
                XmlPullParser.END_TAG -> when (localName(parser.name)) {
                    "v" -> inV = false
                    "t" -> inIsT = false
                    "c" -> if (inRow) {
                        if (cellColIdx in 0 until MAX_OFFLINE_COLS) {
                            val raw = cellVal.toString()
                            val resolved = when (cellType) {
                                "s" -> raw.toIntOrNull()?.let { sharedStrings.getOrNull(it) }.orEmpty()
                                "b" -> if (raw == "1") "TRUE" else "FALSE"
                                else -> raw
                            }
                            while (currentRow.size < cellColIdx) {
                                currentRow.add("")
                            }
                            if (cellColIdx == currentRow.size) {
                                currentRow.add(resolved)
                            } else if (cellColIdx in currentRow.indices) {
                                currentRow[cellColIdx] = resolved
                            }
                        }
                    }
                    "row" -> if (inRow) {
                        rows.add(currentRow)
                        inRow = false
                        if (rows.size >= MAX_OFFLINE_ROWS) return rows
                    }
                }
            }
            event = parser.next()
        }
        return rows
    }

    private fun columnIndexFromRef(ref: String): Int {
        var col = 0
        for (ch in ref) {
            val digit = when (ch) {
                in 'A'..'Z' -> ch - 'A' + 1
                in 'a'..'z' -> ch - 'a' + 1
                else -> break
            }
            if (col > MAX_OFFLINE_COLS) return MAX_OFFLINE_COLS
            col = col * 26 + digit
        }
        return (col - 1).coerceAtLeast(0)
    }

    private fun localName(rawName: String?): String {
        if (rawName == null) return ""
        val idx = rawName.indexOf(':')
        return if (idx >= 0) rawName.substring(idx + 1) else rawName
    }
}
