package dev.rosty.contacts.card

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performTouchInput
import dev.rosty.core.model.contacts.WaStatus
import dev.rosty.core.model.phone.DateOrder
import dev.rosty.core.model.phone.LocaleTime
import dev.rosty.core.model.phone.TimeFormat
import dev.rosty.design.text.UiText
import dev.rosty.design.text.resolve
import dev.rosty.testing.ShotTest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import java.util.Locale

/**
 * The owner's Turkish rule on the contact card: every word of the card's WhatsApp line, the country of a number and
 * the call-source sheet reads in the phone's language, with the real Rust core answering kinds (not English sentences).
 */
@Config(sdk = [35], qualifiers = "+tr")
class ContactCardTurkishTest : ShotTest() {
    private var rig: CardRig? = null

    @After fun stop() {
        rig
            ?.scope
            ?.coroutineContext
            ?.get(kotlinx.coroutines.Job)
            ?.cancel()
    }

    private fun card(): CardRig =
        CardRig(
            3,
            drafts = SampleCards.allTr,
            wa = FakeCardWa(linked = true, chatUsers = listOf("905337654321")),
            waCallReachable = true,
        ).also { rig = it }

    @Test fun theCardSaysWhatsAppTaAndNamesTheCountryInTurkish() {
        val r = card()
        val h = CardHarness(r.ready())
        composeFrame { HostedCard(h, live = r.model) }
        advance(400)
        compose.onNodeWithTag(CardTags.Presence).assertIsDisplayed()
        compose.onNodeWithText("WhatsApp'ta").assertIsDisplayed()
        compose.onNodeWithText("İş · Türkiye").assertIsDisplayed()
        compose.onNodeWithText("Cep · Türkiye").assertIsDisplayed()
    }

    @Test fun theCallSourceSheetRowsUseTheTurkishLabel() {
        val r = card()
        val h = CardHarness(r.ready())
        composeFrame { HostedCard(h, live = r.model) }
        advance(400)
        compose.onNodeWithTag(CardTags.capsule(CapsuleKind.Call)).performTouchInput { longClick() }
        repeat(60) {
            if (runCatching {
                    compose
                        .onNodeWithText(
                            "WhatsApp sesli arama",
                        ).assertIsDisplayed()
                }.isSuccess
            ) {
                return@repeat
            }
            advance(50)
            Thread.sleep(10)
        }
        advance(700)
        compose.onNodeWithText("İş · +90 212 555 00 11").assertIsDisplayed()
        compose.onNodeWithText("Cep · +90 533 765 43 21").assertIsDisplayed()
    }

    @Test fun everyStatusKindIsWordedInTurkish() {
        val context = RuntimeEnvironment.getApplication()
        val tr = Locale.forLanguageTag("tr")
        val time = LocaleTime(0, TimeFormat(hour12 = false, dateOrder = DateOrder.DayMonthYear))
        val now = 1_789_600_000_000L

        fun say(status: WaStatus) = waStatusText(status, now, time, tr).resolve(context)
        assertEquals("WhatsApp'ta", say(WaStatus(WaStatus.ON_WHATSAPP)))
        assertEquals("çevrimiçi", say(WaStatus(WaStatus.ONLINE)))
        assertEquals("Denetleniyor…", say(WaStatus(WaStatus.CHECKING)))
        assertEquals("WhatsApp'ta değil", say(WaStatus(WaStatus.NOT_ON_WHATSAPP)))
        assertEquals("WhatsApp şu an denetlenemiyor", say(WaStatus(WaStatus.CHECK_FAILED)))
        assertEquals(
            "WhatsApp'ı denetlemek için ülke kodunu ekleyin",
            say(WaStatus(WaStatus.NEEDS_COUNTRY_CODE)),
        )
    }

    @Test fun lastSeenSaysTodayYesterdayOrTheDate() {
        val context = RuntimeEnvironment.getApplication()
        val tr = Locale.forLanguageTag("tr")
        val time = LocaleTime(10_800, TimeFormat(hour12 = false, dateOrder = DateOrder.DayMonthYear))
        val now = 1_789_600_000_000L // 2026-09-16 23:06:40 UTC = 02:06:40 on the 17th at +03:00

        fun say(agoMs: Long) = waStatusText(WaStatus(WaStatus.LAST_SEEN, now - agoMs), now, time, tr).resolve(context)
        assertEquals("son görülme bugün 01:06", say(3_600_000L))
        assertEquals("son görülme dün 22:06", say(4 * 3_600_000L))
        assertEquals("son görülme 15 Eyl 2026 02:06", say(2 * 86_400_000L))
        assertEquals(
            UiText.Res(dev.rosty.contacts.R.string.contacts_wa_online),
            waStatusText(WaStatus(WaStatus.ONLINE), now, time, tr),
        )
    }
}
