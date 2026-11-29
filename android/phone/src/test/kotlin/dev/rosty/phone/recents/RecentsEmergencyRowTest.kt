package dev.rosty.phone.recents

import dev.rosty.core.model.phone.CallLogKind
import dev.rosty.core.model.phone.NumberKind
import dev.rosty.core.model.search.WantedNumber
import dev.rosty.core.model.search.WireContact
import dev.rosty.core.ops.NativePhoneOps
import dev.rosty.phone.HostRust
import dev.rosty.phone.data.logEntry
import dev.rosty.platform.identity.CallerIds
import dev.rosty.platform.identity.ContactBook
import dev.rosty.platform.identity.DeviceContactsSource
import dev.rosty.platform.identity.NumberKinds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

/**
 * X.4.3a on the REAL Rust core: a contact saved as 112 or 155 never names those numbers in Recents. 112 reads "112" with
 * "Emergency" under it (the row says so, the screen words it), 155 is a short code and reads just "155".
 */
@OptIn(ExperimentalCoroutinesApi::class)
class RecentsEmergencyRowTest {
    private val host by lazy { HostRust("rosty-recents-emergency") }
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @Before fun mainDispatcher() =
        dev.rosty.phone.UnconfinedMain
            .install()

    @After fun stop() = scope.cancel()

    /** The phone's contacts: Mum is saved as "112", Police as "155", Ayse by her mobile. */
    private class Book : ContactBook {
        private val known =
            mapOf(
                "112" to WireContact(5, "Mum", emptyList(), false, "k5", null),
                "155" to WireContact(6, "Police", emptyList(), false, "k6", null),
                "+905551112233" to WireContact(1, "Ayse Yilmaz", emptyList(), false, "k1", null),
            )
        override val revision = MutableStateFlow(1L)
        override val ready = true

        override suspend fun owners(
            numbers: List<WantedNumber>,
            homeCc: String?,
        ): List<WireContact?> = numbers.map { known[it.raw] }
    }

    private fun RecentsViewModel.watch() = state.onEach { }.launchIn(scope)

    @Test fun aContactSavedAs112NeverNamesTheEmergencyRow() =
        runBlocking {
            val ids =
                CallerIds(
                    listOf(DeviceContactsSource(Book(), e164 = { null })),
                    NumberKinds.of(NativePhoneOps(host.core)),
                )
            val log =
                listOf(
                    logEntry(1, "+905551112233", CallLogKind.Incoming, ago = 5, name = "Ayse Yilmaz", contactId = 1),
                    logEntry(2, "112", CallLogKind.Outgoing, ago = 20, name = "Mum", contactId = 5),
                    logEntry(3, "155", CallLogKind.Outgoing, ago = 40, name = "Police", contactId = 6),
                )
            val rig = RecentsRig(host, scope, log, ids = ids).also { it.ready() }
            val ui = rig.model().also { it.watch() }.loaded { it.rowCount == 3 }
            val ayse = ui.rows.first { it.number.endsWith("1112233") || it.title == "Ayse Yilmaz" }
            assertEquals("Ayse Yilmaz", ayse.title)
            assertFalse(ayse.emergency)

            val emergency = ui.rows.first { it.title == "112" }
            assertFalse("no contact name for 112", emergency.named)
            assertTrue("112 is an emergency row", emergency.emergency)
            assertNull("no country line", emergency.country)
            assertTrue(emergency.aria, emergency.aria.contains("emergency number"))

            val short = ui.rows.first { it.title == "155" }
            assertFalse(short.named)
            assertFalse("a short code is not an emergency", short.emergency)
            assertEquals(NumberKind.ShortCode, ids.kindOf("155"))
            assertEquals(NumberKind.Emergency, ids.kindOf("112"))
            assertEquals(NumberKind.Normal, ids.kindOf("+905551112233"))
        }
}
