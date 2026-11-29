package dev.rosty.contacts.card

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performTouchInput
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureRoboImage
import dev.rosty.testing.ShotTest
import org.junit.After
import org.junit.Test
import org.robolectric.annotation.Config

/** X.4 screenshots: the Call capsule with its chevron, and the call-source sheet (English and Turkish). */
@Config(sdk = [35])
class X4CallShotTest : ShotTest() {
    private var rig: CardRig? = null

    @After fun stop() {
        rig
            ?.scope
            ?.coroutineContext
            ?.get(kotlinx.coroutines.Job)
            ?.cancel()
    }

    private val options =
        RoborazziOptions(compareOptions = RoborazziOptions.CompareOptions(changeThreshold = CHANGE_THRESHOLD))

    private fun snap(
        name: String,
        id: Long,
        themes: List<Boolean>,
        fontScale: Float = 1f,
        sheetRow: String? = null,
        drafts: List<dev.rosty.core.model.contacts.ContactDraft> = SampleCards.all,
    ) {
        for (dark in themes) {
            val r =
                CardRig(
                    id,
                    drafts = drafts,
                    wa = FakeCardWa(linked = true, chatUsers = listOf("905337654321")),
                    waCallReachable = true,
                ).also { rig = it }
            val h = CardHarness(r.ready())
            composeFrame(dark = dark, fontScale = fontScale) { HostedCard(h, live = r.model) }
            advance(400)
            if (sheetRow != null) {
                compose.onNodeWithTag(CardTags.capsule(CapsuleKind.Call)).performTouchInput { longClick() }
                repeat(60) {
                    if (runCatching { compose.onNodeWithText(sheetRow).assertIsDisplayed() }.isSuccess) return@repeat
                    advance(50)
                    Thread.sleep(10)
                }
                advance(700)
            }
            compose.onRoot().captureRoboImage(
                filePath = "screenshots/$name-${if (dark) "dark" else "light"}.png",
                roborazziOptions = options,
            )
            rig
                ?.scope
                ?.coroutineContext
                ?.get(kotlinx.coroutines.Job)
                ?.cancel()
        }
    }

    @Test fun capsuleChevron() = snap("x4-call-capsule-chevron", 3, listOf(false, true))

    @Test fun capsuleChevronFs2() = snap("x4-call-capsule-chevron-fs2", 3, listOf(false), fontScale = 2f)

    @Test fun sheet() = snap("x4-call-source-sheet", 3, listOf(false, true), sheetRow = "WhatsApp voice call")

    @Config(qualifiers = "+tr")
    @Test
    fun sheetTurkish() =
        snap("x4-call-source-sheet-tr", 3, listOf(false), sheetRow = "WhatsApp sesli arama", drafts = SampleCards.allTr)

    /** The card of a Turkish phone: "WhatsApp'ta" under the name, "İş · Türkiye" on the number row. */
    @Config(qualifiers = "+tr")
    @Test
    fun cardTurkish() = snap("x4-card-tr", 3, listOf(false, true), drafts = SampleCards.allTr)
}
