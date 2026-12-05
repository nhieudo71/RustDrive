package com.rustdrive.feature.files

import android.util.Xml
import org.xmlpull.v1.XmlPullParser
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.InputStream
import java.io.StringReader
import java.util.zip.ZipInputStream

data class DocxRun(
    val text: String,
    val bold: Boolean = false,
    val italic: Boolean = false,
)

sealed interface DocxBlock {
    data class Heading(val level: Int, val runs: List<DocxRun>) : DocxBlock
    data class Paragraph(
        val runs: List<DocxRun>,
        val isListItem: Boolean = false,
        val listLevel: Int = 0,
    ) : DocxBlock
    data class Table(val rows: List<List<String>>) : DocxBlock
}

class DocxParseException(message: String, cause: Throwable? = null) : Exception(message, cause)

/**
 * Lightweight pure-Kotlin OOXML `.docx` parser using [ZipInputStream] + [XmlPullParser]
 * reading `word/document.xml` without heavy dependencies like Apache POI.
 */
object DocxParser {

    private const val MAX_DOCUMENT_XML_BYTES = 4 * 1024 * 1024
    private const val MAX_BLOCKS = 2_000

    fun parse(
        file: File,
        parserFactory: () -> XmlPullParser = { Xml.newPullParser() },
    ): Result<List<DocxBlock>> = runCatching {
        if (!file.exists() || !file.isFile) {
            throw DocxParseException("Không tìm thấy tệp DOCX")
        }
        file.inputStream().buffered().use { parseOrThrow(it, parserFactory) }
    }

    fun parse(
        inputStream: InputStream,
        parserFactory: () -> XmlPullParser = { Xml.newPullParser() },
    ): Result<List<DocxBlock>> = runCatching {
        parseOrThrow(inputStream, parserFactory)
    }

    private fun parseOrThrow(
        inputStream: InputStream,
        parserFactory: () -> XmlPullParser,
    ): List<DocxBlock> {
        var documentXml: String? = null
        var isEncrypted = false

        try {
            ZipInputStream(inputStream).use { zis ->
                var entry = zis.nextEntry
                while (entry != null) {
                    val name = entry.name.replace('\\', '/')
                    if (name.equals("EncryptedPackage", ignoreCase = true) ||
                        name.equals("EncryptionInfo", ignoreCase = true)
                    ) {
                        isEncrypted = true
                        break
                    }
                    if (name == "word/document.xml") {
                        val buffer = ByteArray(8192)
                        val out = ByteArrayOutputStream()
                        var total = 0
                        while (true) {
                            val read = zis.read(buffer)
                            if (read <= 0) break
                            val remaining = MAX_DOCUMENT_XML_BYTES - total
                            if (remaining <= 0) break
                            val toWrite = minOf(read, remaining)
                            out.write(buffer, 0, toWrite)
                            total += toWrite
                            if (toWrite < read) break
                        }
                        documentXml = out.toString(Charsets.UTF_8.name())
                        break
                    }
                    zis.closeEntry()
                    entry = zis.nextEntry
                }
            }
        } catch (e: Exception) {
            throw DocxParseException("Tệp DOCX bị lỗi hoặc không đúng định dạng ZIP", e)
        }

        if (isEncrypted) {
            throw DocxParseException("Tệp DOCX được mã hóa (có mật khẩu), không thể xem trước")
        }
        val xmlText = documentXml
            ?: throw DocxParseException("Không tìm thấy word/document.xml trong tệp DOCX")

        return try {
            parseDocumentXml(xmlText, parserFactory)
        } catch (e: DocxParseException) {
            throw e
        } catch (e: Exception) {
            throw DocxParseException("Không thể phân tích nội dung XML của tệp DOCX", e)
        }
    }

    internal fun parseDocumentXml(
        xmlText: String,
        parserFactory: () -> XmlPullParser = { Xml.newPullParser() },
    ): List<DocxBlock> {
        val parser = parserFactory().apply {
            setFeature(XmlPullParser.FEATURE_PROCESS_NAMESPACES, false)
            runCatching { setFeature(XmlPullParser.FEATURE_PROCESS_DOCDECL, false) }
            runCatching { setFeature("http://apache.org/xml/features/disallow-doctype-decl", true) }
            runCatching { setFeature("http://xml.org/sax/features/external-general-entities", false) }
            runCatching { setFeature("http://xml.org/sax/features/external-parameter-entities", false) }
            setInput(StringReader(xmlText))
        }

        val blocks = mutableListOf<DocxBlock>()

        var inBody = false
        var inTable = false
        var inRow = false
        var inCell = false
        val tableRows = mutableListOf<List<String>>()
        var currentRow = mutableListOf<String>()
        val currentCellText = StringBuilder()

        var inParagraph = false
        var inParagraphProps = false
        var headingLevel = 0
        var isListItem = false
        var listLevel = 0
        val paragraphRuns = mutableListOf<DocxRun>()

        var inRun = false
        var inRunProps = false
        var runBold = false
        var runItalic = false
        val runText = StringBuilder()

        var eventType = parser.eventType
        while (eventType != XmlPullParser.END_DOCUMENT) {
            when (eventType) {
                XmlPullParser.START_TAG -> {
                    when (localName(parser.name)) {
                        "body" -> inBody = true
                        "tbl" -> if (inBody && !inTable) {
                            inTable = true
                            tableRows.clear()
                        }
                        "tr" -> if (inTable && !inRow) {
                            inRow = true
                            currentRow = mutableListOf()
                        }
                        "tc" -> if (inRow && !inCell) {
                            inCell = true
                            currentCellText.clear()
                        }
                        "p" -> if (inBody) {
                            inParagraph = true
                            headingLevel = 0
                            isListItem = false
                            listLevel = 0
                            paragraphRuns.clear()
                        }
                        "pPr" -> if (inParagraph) inParagraphProps = true
                        "pStyle" -> if (inParagraphProps) {
                            val styleVal = attrVal(parser, "val").orEmpty()
                            headingLevel = parseHeadingLevel(styleVal)
                            if (styleVal.contains("List", ignoreCase = true)) {
                                isListItem = true
                            }
                        }
                        "numPr" -> if (inParagraphProps) {
                            isListItem = true
                        }
                        "ilvl" -> if (inParagraphProps && isListItem) {
                            listLevel = attrVal(parser, "val")?.toIntOrNull()?.coerceIn(0, 6) ?: 0
                        }
                        "r" -> if (inParagraph) {
                            inRun = true
                            runBold = false
                            runItalic = false
                            runText.clear()
                        }
                        "rPr" -> if (inRun) inRunProps = true
                        "b" -> if (inRunProps) {
                            val v = attrVal(parser, "val")
                            runBold = v == null || (!v.equals("0", true) && !v.equals("false", true))
                        }
                        "i" -> if (inRunProps) {
                            val v = attrVal(parser, "val")
                            runItalic = v == null || (!v.equals("0", true) && !v.equals("false", true))
                        }
                        "t" -> if (inRun) {
                            val text = parser.nextText()
                            if (text.isNotEmpty()) runText.append(text)
                        }
                        "tab" -> if (inRun) runText.append("    ")
                        "br" -> if (inRun) runText.append('\n')
                    }
                }

                XmlPullParser.END_TAG -> {
                    when (localName(parser.name)) {
                        "body" -> inBody = false
                        "rPr" -> inRunProps = false
                        "r" -> if (inRun) {
                            if (runText.isNotEmpty()) {
                                paragraphRuns.add(
                                    DocxRun(
                                        text = runText.toString(),
                                        bold = runBold,
                                        italic = runItalic,
                                    ),
                                )
                            }
                            inRun = false
                        }
                        "pPr" -> inParagraphProps = false
                        "p" -> if (inParagraph) {
                            val nonEmpty = paragraphRuns.any { it.text.isNotBlank() }
                            if (inCell) {
                                if (nonEmpty) {
                                    if (currentCellText.isNotEmpty()) {
                                        currentCellText.append('\n')
                                    }
                                    paragraphRuns.forEach { currentCellText.append(it.text) }
                                }
                            } else if (nonEmpty) {
                                val runsCopy = paragraphRuns.toList()
                                val block = when {
                                    headingLevel > 0 -> DocxBlock.Heading(headingLevel, runsCopy)
                                    else -> DocxBlock.Paragraph(
                                        runs = runsCopy,
                                        isListItem = isListItem,
                                        listLevel = listLevel,
                                    )
                                }
                                blocks.add(block)
                                if (blocks.size >= MAX_BLOCKS) {
                                    break
                                }
                            }
                            inParagraph = false
                        }
                        "tc" -> if (inCell) {
                            currentRow.add(currentCellText.toString())
                            inCell = false
                        }
                        "tr" -> if (inRow) {
                            if (currentRow.isNotEmpty()) {
                                tableRows.add(currentRow.toList())
                            }
                            inRow = false
                        }
                        "tbl" -> if (inTable) {
                            if (tableRows.isNotEmpty()) {
                                blocks.add(DocxBlock.Table(tableRows.toList()))
                                if (blocks.size >= MAX_BLOCKS) {
                                    break
                                }
                            }
                            inTable = false
                        }
                    }
                }
            }
            eventType = parser.next()
        }

        return blocks
    }

    private fun localName(raw: String?): String {
        val name = raw.orEmpty()
        val idx = name.indexOf(':')
        return if (idx >= 0) name.substring(idx + 1) else name
    }

    private fun attrVal(parser: XmlPullParser, localAttr: String): String? {
        for (i in 0 until parser.attributeCount) {
            if (localName(parser.getAttributeName(i)) == localAttr) {
                return parser.getAttributeValue(i)
            }
        }
        return null
    }

    private fun parseHeadingLevel(styleVal: String): Int {
        if (styleVal.equals("Title", ignoreCase = true)) return 1
        if (styleVal.equals("Subtitle", ignoreCase = true)) return 2
        val match = Regex("Heading(\\d+)", RegexOption.IGNORE_CASE).find(styleVal)
        return match?.groupValues?.getOrNull(1)?.toIntOrNull()?.coerceIn(1, 6) ?: 0
    }
}
