package dev.rosty.messages.compose

import dev.rosty.core.FakeRustCore
import dev.rosty.core.Outcome
import dev.rosty.core.model.messages.DeliveryState
import dev.rosty.core.model.messages.SmsRow
import dev.rosty.core.model.wa.InstanceState
import dev.rosty.core.model.wa.InstanceStatus
import dev.rosty.core.ops.NativeWaOps
import dev.rosty.design.text.UiText
import dev.rosty.messages.MessagesRoute
import dev.rosty.messages.R
import dev.rosty.platform.sms.FakeSmsRepository
import dev.rosty.wa.FakeWaRepository
import dev.rosty.wa.WaLinkState
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** E6-WA R7: "Switch to WhatsApp" and "Switch to SMS" (when each is offered, and the draft that goes along). */
class ChannelSwitchTest {
    private val linked = WaLinkState.Connected(InstanceStatus("i", InstanceState.Connected))
    private val number = "+100000000081"
    private val pn = "100000000081@s.whatsapp.net"

    @Test fun switchToWhatsAppIsOfferedForOnePersonOnALinkedPhone() {
        assertTrue(ChannelSwitch.offersWhatsApp(linked, listOf(number)))
        assertFalse(ChannelSwitch.offersWhatsApp(WaLinkState.None, listOf(number)))
        // A group MMS, a sender like "BANK" and a short code take no WhatsApp chat.
        assertFalse(ChannelSwitch.offersWhatsApp(linked, listOf(number, "+100000000082")))
        assertFalse(ChannelSwitch.offersWhatsApp(linked, listOf("BANK")))
        assertFalse(ChannelSwitch.offersWhatsApp(linked, listOf("12345")))
        assertFalse(ChannelSwitch.offersWhatsApp(linked, emptyList()))
    }

    @Test fun switchToSmsIsOfferedForAOneToOneChatWithANumber() {
        assertTrue(ChannelSwitch.offersSms(pn, number))
        // A LID with its number known is the same person.
        assertTrue(ChannelSwitch.offersSms("777000000000081@lid", number))
        // LID-only, a group, a broadcast list and the status feed: no.
        assertFalse(ChannelSwitch.offersSms("777000000000081@lid", null))
        assertFalse(ChannelSwitch.offersSms("120363000000000081@g.us", "+100000000081"))
        assertFalse(ChannelSwitch.offersSms("123@broadcast", number))
        assertFalse(ChannelSwitch.offersSms("status@broadcast", number))
    }

    private fun switch(
        sms: FakeSmsRepository = FakeSmsRepository(),
        target: String? = null,
    ): ChannelSwitch {
        val core = FakeRustCore()
        if (target != null) core.on("wa.target") { Outcome.Ok(Json.parseToJsonElement(target) as JsonElement) }
        return ChannelSwitch(sms, FakeWaRepository(), NativeWaOps(core)) { it }
    }

    @Test fun switchingToSmsCarriesTheDraftToTheExistingThread() =
        runBlocking {
            val sms =
                FakeSmsRepository(
                    listOf(SmsRow(1, 42, number, "selam", 1_000, 1, true, null, DeliveryState.None)),
                )
            assertEquals(
                MessagesRoute.SmsThread(42, listOf(number), "yarın görüşürüz"),
                switch(sms).toSms(number, "yarın görüşürüz"),
            )
            // No thread yet: a new draft thread; a blank draft is no draft.
            assertEquals(
                MessagesRoute.SmsThread(0, listOf("+100000000082"), null),
                switch(sms).toSms("+100000000082", "  "),
            )
        }

    @Test fun switchingToWhatsAppCarriesTheDraftOrSaysWhyNot() =
        runBlocking {
            val chat = switch(target = """{"target":{"kind":"chat","jid":"$pn"},"lookup_jids":[]}""")
            assertEquals(
                ChannelSwitch.Result.Open(MessagesRoute.WaThread(pn, "yarın görüşürüz")),
                chat.toWhatsApp(number, "Ada", "yarın görüşürüz"),
            )
            // A bare number and no gateway to ask: the toast, never a chat with a stranger.
            val bare = switch(target = """{"target":{"kind":"number","jid":"$pn"},"lookup_jids":["$pn"]}""")
            assertEquals(
                ChannelSwitch.Result.Toast(UiText.Res(R.string.new_wa_cant_check)),
                bare.toWhatsApp(number, "Ada", "x"),
            )
        }
}
