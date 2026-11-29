package dev.rosty.phone.incoming

import dev.rosty.core.model.phone.NumberKind
import dev.rosty.phone.data.NumberDisplay
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * X.4.3a: an emergency call shows the number as the title with "Emergency" under it, never the name or contact the
 * system or a source attached; a short code shows just the number; an ordinary call is unchanged.
 */
class IncomingEmergencyCaptionTest {
    private fun kinds(raw: String) =
        when (raw) {
            "112" -> NumberKind.Emergency
            "155" -> NumberKind.ShortCode
            else -> NumberKind.Normal
        }

    private fun harness(
        number: String,
        name: String? = "Mum",
        contactId: Long? = 5,
    ) = IncomingHarness(
        ringingSnapshot(ringing(name = name, number = number, contactId = contactId)),
        display = NumberDisplay.AsIs,
        kindOf = ::kinds,
    )

    @Test fun anEmergencyCallIsTheNumberWithEmergencyUnderItAndNoContact() {
        val caller =
            harness("112")
                .model.state.value.caller!!
        assertEquals("112", caller.title)
        assertEquals("Emergency", caller.subtitle)
        assertEquals("112", caller.avatarKey)
    }

    @Test fun aShortCodeIsJustTheNumber() {
        val caller =
            harness("155")
                .model.state.value.caller!!
        assertEquals("155", caller.title)
        assertNull(caller.subtitle)
    }

    @Test fun anOrdinaryCallKeepsItsNameAndNumber() {
        val caller =
            harness("+905551112233")
                .model.state.value.caller!!
        assertEquals("Mum", caller.title)
        assertEquals("+905551112233", caller.subtitle)
        assertEquals("5", caller.avatarKey)
    }

    @Test fun theInCallScreenSaysTheSameThing() {
        val kinds = ::kinds
        val ui =
            dev.rosty.phone.incall
                .InCallHarness(
                    dev.rosty.phone.incall
                        .liveSnapshot(
                            dev.rosty.phone.incall
                                .liveCall(name = "Mum", number = "112", contactId = 5),
                        ),
                    display = NumberDisplay.AsIs,
                    kindOf = kinds,
                ).ui
        val call = ui.call!!
        assertEquals("112", call.title)
        assertEquals("Emergency", call.subtitle)
        assertNull(call.contactId)
    }
}
