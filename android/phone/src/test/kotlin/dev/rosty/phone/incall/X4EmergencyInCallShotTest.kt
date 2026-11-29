package dev.rosty.phone.incall

import androidx.compose.ui.test.onRoot
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureRoboImage
import dev.rosty.core.model.phone.NumberKind
import dev.rosty.phone.data.NumberDisplay
import dev.rosty.testing.ShotTest
import org.junit.Assert.assertEquals
import org.junit.Test
import org.robolectric.annotation.Config

/** X.4.3a screenshots: the In-Call page of a call to 112 (the number as the title, "Emergency" under it). */
@Config(sdk = [35])
class X4EmergencyInCallShotTest : ShotTest() {
    private val options =
        RoborazziOptions(compareOptions = RoborazziOptions.CompareOptions(changeThreshold = CHANGE_THRESHOLD))

    private fun snap(
        name: String,
        dark: Boolean,
    ) {
        // A contact saved as 112 is attached to the call by the system; the model drops it.
        val ui =
            InCallHarness(
                liveSnapshot(liveCall(name = "Mum", number = "112", contactId = 5)),
                display = NumberDisplay.AsIs,
                kindOf = { if (it == "112") NumberKind.Emergency else NumberKind.Normal },
            ).ui
        assertEquals("112", ui.call!!.title)
        assertEquals("Emergency", ui.call!!.subtitle)
        composeFrame(dark = dark) { HostedInCall(InCallShotHarness(ui)) }
        advance(1_900)
        compose.onRoot().captureRoboImage(filePath = "screenshots/$name.png", roborazziOptions = options)
    }

    @Test fun light() = snap("x4-emergency-incall-light", dark = false)

    @Test fun dark() = snap("x4-emergency-incall-dark", dark = true)
}
