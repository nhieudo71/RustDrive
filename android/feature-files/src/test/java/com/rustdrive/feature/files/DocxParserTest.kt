package com.rustdrive.feature.files

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.w3c.dom.Element
import org.w3c.dom.Node
import org.xml.sax.InputSource
import org.xmlpull.v1.XmlPullParser
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.io.Reader
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import javax.xml.parsers.DocumentBuilderFactory

class DocxParserTest {

    private fun jvmPullParser(): XmlPullParser = DomBackedXmlPullParser()

    private fun buildZipBytes(entries: Map<String, ByteArray>): ByteArray {
        val baos = ByteArrayOutputStream()
        ZipOutputStream(baos).use { zos ->
            entries.forEach { (name, bytes) ->
                zos.putNextEntry(ZipEntry(name))
                zos.write(bytes)
                zos.closeEntry()
            }
        }
        return baos.toByteArray()
    }

    @Test
    fun `parses headings paragraphs bold italic bullets and tables from docx`() {
        val xml = """
            <?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
              <w:body>
                <w:p>
                  <w:pPr><w:pStyle w:val="Heading1"/></w:pPr>
                  <w:r><w:t>Báo cáo quý 4</w:t></w:r>
                </w:p>
                <w:p>
                  <w:r><w:t>Xin chào </w:t></w:r>
                  <w:r><w:rPr><w:b/></w:rPr><w:t>RustDrive</w:t></w:r>
                  <w:r><w:rPr><w:i/></w:rPr><w:t> Android</w:t></w:r>
                </w:p>
                <w:p>
                  <w:pPr><w:numPr><w:ilvl w:val="1"/></w:numPr></w:pPr>
                  <w:r><w:t>Mục đầu tiên</w:t></w:r>
                </w:p>
                <w:tbl>
                  <w:tr>
                    <w:tc><w:p><w:r><w:t>Tên</w:t></w:r></w:p></w:tc>
                    <w:tc><w:p><w:r><w:t>Giá trị</w:t></w:r></w:p></w:tc>
                  </w:tr>
                  <w:tr>
                    <w:tc><w:p><w:r><w:t>CPU</w:t></w:r></w:p></w:tc>
                    <w:tc><w:p><w:r><w:t>45%</w:t></w:r></w:p></w:tc>
                  </w:tr>
                </w:tbl>
              </w:body>
            </w:document>
        """.trimIndent()

        val zipBytes = buildZipBytes(mapOf("word/document.xml" to xml.toByteArray(Charsets.UTF_8)))
        val result = DocxParser.parse(ByteArrayInputStream(zipBytes), parserFactory = ::jvmPullParser)
        assertTrue("Expected success but got ${result.exceptionOrNull()}", result.isSuccess)
        val blocks = result.getOrThrow()
        assertEquals(4, blocks.size)

        val heading = blocks[0] as DocxBlock.Heading
        assertEquals(1, heading.level)
        assertEquals("Báo cáo quý 4", heading.runs.joinToString("") { it.text })

        val para = blocks[1] as DocxBlock.Paragraph
        assertFalse(para.isListItem)
        assertEquals(3, para.runs.size)
        assertFalse(para.runs[0].bold)
        assertTrue(para.runs[1].bold)
        assertEquals("RustDrive", para.runs[1].text)
        assertTrue(para.runs[2].italic)

        val bullet = blocks[2] as DocxBlock.Paragraph
        assertTrue(bullet.isListItem)
        assertEquals(1, bullet.listLevel)
        assertEquals("Mục đầu tiên", bullet.runs.joinToString("") { it.text })

        val table = blocks[3] as DocxBlock.Table
        assertEquals(2, table.rows.size)
        assertEquals("Tên", table.rows[0][0])
        assertEquals("45%", table.rows[1][1])
    }

    @Test
    fun `returns failure for encrypted docx`() {
        val zipBytes = buildZipBytes(mapOf("EncryptedPackage" to byteArrayOf(1, 2, 3)))
        val result = DocxParser.parse(ByteArrayInputStream(zipBytes), parserFactory = ::jvmPullParser)
        assertTrue(result.isFailure)
        assertTrue(result.exceptionOrNull() is DocxParseException)
    }

    @Test
    fun `returns failure when document xml is missing`() {
        val zipBytes = buildZipBytes(mapOf("[Content_Types].xml" to "<Types/>".toByteArray()))
        val result = DocxParser.parse(ByteArrayInputStream(zipBytes), parserFactory = ::jvmPullParser)
        assertTrue(result.isFailure)
        assertTrue(result.exceptionOrNull() is DocxParseException)
    }

    /**
     * Minimal JVM [XmlPullParser] backed by JDK [DocumentBuilderFactory] so [DocxParser]
     * can be unit-tested on the JVM without `android.jar` stub errors.
     */
    private class DomBackedXmlPullParser : XmlPullParser {
        private data class Event(
            val type: Int,
            val name: String? = null,
            val text: String? = null,
            val attrs: List<Pair<String, String>> = emptyList(),
        )

        private var events: List<Event> = listOf(Event(XmlPullParser.START_DOCUMENT))
        private var idx = 0

        private fun current(): Event = events[idx]

        override fun setFeature(name: String?, state: Boolean) {}
        override fun getFeature(name: String?): Boolean = false
        override fun setProperty(name: String?, value: Any?) {}
        override fun getProperty(name: String?): Any? = null

        override fun setInput(input: Reader?) {
            val doc = DocumentBuilderFactory.newInstance().apply {
                isNamespaceAware = false
            }.newDocumentBuilder().parse(InputSource(input))
            val list = mutableListOf(Event(XmlPullParser.START_DOCUMENT))
            walk(doc.documentElement, list)
            list.add(Event(XmlPullParser.END_DOCUMENT))
            events = list
            idx = 0
        }

        override fun setInput(inputStream: InputStream?, inputEncoding: String?) {
            setInput(inputStream!!.reader(charset(inputEncoding ?: "UTF-8")))
        }

        private fun walk(el: Element, out: MutableList<Event>) {
            val attrs = (0 until el.attributes.length).map { i ->
                val attr = el.attributes.item(i)
                attr.nodeName to attr.nodeValue
            }
            out.add(Event(XmlPullParser.START_TAG, name = el.tagName, attrs = attrs))
            val children = el.childNodes
            for (i in 0 until children.length) {
                val child = children.item(i)
                when (child.nodeType) {
                    Node.ELEMENT_NODE -> walk(child as Element, out)
                    Node.TEXT_NODE, Node.CDATA_SECTION_NODE -> {
                        val txt = child.nodeValue
                        if (!txt.isNullOrEmpty()) {
                            out.add(Event(XmlPullParser.TEXT, text = txt))
                        }
                    }
                }
            }
            out.add(Event(XmlPullParser.END_TAG, name = el.tagName))
        }

        override fun getEventType(): Int = current().type
        override fun next(): Int {
            if (idx < events.lastIndex) idx++
            return current().type
        }

        override fun nextText(): String {
            val sb = StringBuilder()
            while (next() == XmlPullParser.TEXT) {
                sb.append(current().text.orEmpty())
            }
            return sb.toString()
        }

        override fun getName(): String? = current().name
        override fun getAttributeCount(): Int = current().attrs.size
        override fun getAttributeName(index: Int): String = current().attrs[index].first
        override fun getAttributeValue(index: Int): String = current().attrs[index].second
        override fun getAttributeValue(namespace: String?, name: String?): String? =
            current().attrs.firstOrNull { it.first == name }?.second

        override fun getText(): String? = current().text
        override fun getInputEncoding(): String? = null
        override fun defineEntityReplacementText(entityName: String?, replacementText: String?) {}
        override fun getNamespaceCount(depth: Int): Int = 0
        override fun getNamespacePrefix(pos: Int): String? = null
        override fun getNamespaceUri(pos: Int): String? = null
        override fun getNamespace(prefix: String?): String? = null
        override fun getDepth(): Int = 0
        override fun getPositionDescription(): String = ""
        override fun getLineNumber(): Int = 0
        override fun getColumnNumber(): Int = 0
        override fun isWhitespace(): Boolean = current().text?.isBlank() == true
        override fun getTextCharacters(holderForStartAndLength: IntArray?): CharArray =
            current().text.orEmpty().toCharArray()
        override fun getNamespace(): String = ""
        override fun getPrefix(): String? = null
        override fun isEmptyElementTag(): Boolean = false
        override fun getAttributeNamespace(index: Int): String = ""
        override fun getAttributePrefix(index: Int): String? = null
        override fun getAttributeType(index: Int): String = "CDATA"
        override fun isAttributeDefault(index: Int): Boolean = false
        override fun nextToken(): Int = next()
        override fun require(type: Int, namespace: String?, name: String?) {}
        override fun nextTag(): Int = next()
    }
}
