package dev.rosty.contacts.card

import org.junit.Assert.assertEquals
import org.junit.Test

class CallPlanTest {
    private val one = listOf("+90 532 111 22 33")
    private val two = listOf("+90 532 111 22 33", "+49 30 1234567")

    @Test fun aDefaultNumberIsCalledAtOnce() {
        assertEquals(CallPlan.Cellular("+49 30 1234567"), callPlan(two, "+49 30 1234567", waReachable = false))
        assertEquals(
            CallPlan.Cellular("+49 30 1234567"),
            callPlan(two, "+49 30 1234567", waReachable = true, waJid = "j"),
        )
    }

    @Test fun oneNumberIsCalledAtOnce() {
        assertEquals(CallPlan.Cellular(one[0]), callPlan(one, null, waReachable = false))
        assertEquals(CallPlan.Cellular(one[0]), callPlan(one, null, waReachable = true, waJid = "j@s.whatsapp.net"))
    }

    @Test fun severalNumbersAndNoDefaultAskWhere() {
        assertEquals(CallPlan.Sheet, callPlan(two, null, waReachable = false))
        assertEquals(CallPlan.Sheet, callPlan(two, null, waReachable = true, waJid = "j"))
    }

    @Test fun whatsAppOnlyWhenThereIsNoNumberAndItIsReachable() {
        assertEquals(CallPlan.WhatsApp("j@s.whatsapp.net"), callPlan(emptyList(), null, true, "j@s.whatsapp.net"))
        assertEquals(CallPlan.Nothing, callPlan(emptyList(), null, waReachable = false, waJid = "j@s.whatsapp.net"))
        assertEquals(CallPlan.Nothing, callPlan(emptyList(), null, waReachable = true, waJid = null))
        assertEquals(CallPlan.Nothing, callPlan(emptyList(), null, waReachable = true, waJid = " "))
    }

    @Test fun nothingToCallDisablesTheCapsule() {
        assertEquals(CallPlan.Nothing, callPlan(emptyList(), null, waReachable = false))
    }

    @Test fun theChevronShowsOnlyForMoreThanOneChoice() {
        assertEquals(1, callChoiceCount(one, waReachable = false, waJid = "j"))
        assertEquals(2, callChoiceCount(two, waReachable = false, waJid = null))
        assertEquals(3, callChoiceCount(one, waReachable = true, waJid = "j"))
        assertEquals(1, callChoiceCount(one, waReachable = true, waJid = null))
        assertEquals(2, callChoiceCount(emptyList(), waReachable = true, waJid = "j"))
    }
}
