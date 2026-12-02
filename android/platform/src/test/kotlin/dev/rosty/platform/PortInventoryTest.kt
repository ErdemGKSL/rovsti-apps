package dev.rosty.platform

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * `docs/kotlin-ui/platform-port.md` is the source of truth for deleting the GPUI Kotlin (E8.6). Every file the bridge directory had
 * (`gpui-frozen/bridge-files.txt`, frozen from `crates/rosty_android/kotlin/dev/rosty/bridge/`) needs a row in its "Bridge files" table, and every row needs a
 * status the plan allows. A new bridge file without a row fails here.
 */
class PortInventoryTest {
    private val doc = File("../../docs/kotlin-ui/platform-port.md")
    private val bridgeFiles = File("src/test/resources/gpui-frozen/bridge-files.txt")

    /** The `*.kt` names the bridge directory had when it was deleted (frozen, see gpui-frozen/README.md). */
    private fun bridgeNames(): List<String> = bridgeFiles.readLines().filter { it.endsWith(".kt") }

    private fun bridgeRows(): List<List<String>> {
        val lines = doc.readLines()
        val start = lines.indexOfFirst { it.startsWith("## Bridge files") }
        assertTrue("no 'Bridge files' section", start >= 0)
        return lines
            .drop(start + 1)
            .takeWhile { !it.startsWith("## ") }
            .filter { it.startsWith("| `") }
            .map { row ->
                row
                    .trim()
                    .trim('|')
                    .split('|')
                    .map { it.trim() }
            }
    }

    @Test fun everyBridgeFileHasARow() {
        val files = bridgeNames().sorted()
        assertTrue("no bridge files found at ${bridgeFiles.absolutePath}", files.isNotEmpty())
        val rows = bridgeRows().map { it[0].trim('`') }
        assertEquals(emptyList<String>(), files - rows.toSet())
    }

    @Test fun noRowNamesAFileThatNeverExisted() {
        val files = bridgeNames().toSet()
        val rows = bridgeRows().map { it[0].trim('`') }
        assertEquals(emptyList<String>(), rows.filterNot { it in files })
        assertEquals("a file has two rows", rows.size, rows.toSet().size)
    }

    @Test fun everyRowHasAnAllowedStatus() {
        val allowed =
            listOf("ported", "dropped: ", "app module")
        val bad = bridgeRows().filter { row -> allowed.none { row[3].startsWith(it) } }.map { it[0] }
        assertEquals("status must start with one of $allowed", emptyList<String>(), bad)
    }

    /** E3 is done: no table row of the document waits for a round or a step. */
    @Test fun noRowIsTodoOrWaitsForRoundTwo() {
        val open =
            doc
                .readLines()
                .filter { it.startsWith("| `") }
                .filter { row -> Regex("""\bR2\b|\btodo\b""").containsMatchIn(row) }
        assertEquals(emptyList<String>(), open)
    }

    @Test fun theDroppedAndDeferredFilesAreWhereThePlanPutThem() {
        val status = bridgeRows().associate { it[0].trim('`') to it[3] }
        for (f in listOf("SpikeProbes.kt", "Epic17Probes.kt", "Mailbox.kt", "RostyBridge.kt")) {
            assertTrue("$f: ${status[f]}", status[f]!!.startsWith("dropped: "))
        }
        for (f in listOf("Documents.kt", "MediaShare.kt")) assertTrue(f, status[f]!!.startsWith("ported"))
    }
}
