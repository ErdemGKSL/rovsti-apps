package dev.rosty.platform.identity

import dev.rosty.core.model.phone.NumberKind
import dev.rosty.core.model.search.WantedNumber
import dev.rosty.core.model.search.WireContact
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** X.4.3a: a short code or an emergency number shows as dialled; no source is ever asked about it. */
class CallerIdsShortCodeTest {
    private class Book(
        val known: Map<String, WireContact>,
    ) : ContactBook {
        val asked = ArrayList<String>()
        override val revision = MutableStateFlow(1L)
        override val ready = true

        override suspend fun owners(
            numbers: List<WantedNumber>,
            homeCc: String?,
        ): List<WireContact?> {
            asked += numbers.map { it.raw }
            return numbers.map { known[it.raw] }
        }
    }

    private fun contact(
        id: Long,
        name: String,
    ) = WireContact(id, name, emptyList(), starred = false, lookupKey = "k$id", photoUri = null)

    private val book =
        Book(
            mapOf(
                "112" to contact(1, "Mum"),
                "155" to contact(2, "Police"),
                "4440123" to contact(3, "Service desk"),
            ),
        )

    /** The core's rule in miniature: 112 is an emergency, 3 to 5 digits a short code. */
    private val kinds =
        NumberKinds { n ->
            when {
                n == "112" -> NumberKind.Emergency
                n.length in 3..5 -> NumberKind.ShortCode
                else -> NumberKind.Normal
            }
        }
    private val ids = CallerIds(listOf(DeviceContactsSource(book, e164 = { null })), kinds)

    @Test fun aContactSavedAsAShortCodeIsNeverReturned() =
        runTest {
            assertNull(ids.resolve("112"))
            assertNull(ids.resolve("155"))
            assertTrue(ids.resolve(listOf("112", "155")).isEmpty())
            assertNull(ids.peek("112"))
        }

    @Test fun theBookIsNeverAskedAboutAShortCode() =
        runTest {
            ids.resolve(listOf("112", "155", "4440123"))
            assertEquals(listOf("4440123"), book.asked)
        }

    @Test fun aSevenDigitServiceNumberStillIsNamed() =
        runTest {
            assertEquals("Service desk", ids.resolve("4440123")?.name)
            assertEquals(NumberKind.Normal, ids.kindOf("4440123"))
        }

    @Test fun theKindIsAskedOnceAndCached() =
        runTest {
            var asks = 0
            val counting =
                CallerIds(listOf(DeviceContactsSource(book, e164 = { null })), {
                    asks++
                    kinds.kind(it)
                })
            assertEquals(NumberKind.Normal, counting.kindOf("112"))
            counting.resolve(listOf("112", "112"))
            counting.resolve("112")
            assertEquals(1, asks)
            assertEquals(NumberKind.Emergency, counting.kindOf("112"))
            assertFalse(counting.kindOf("155") == NumberKind.Emergency)
        }
}
