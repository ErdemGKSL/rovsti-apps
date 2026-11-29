package dev.rosty.phone.details

import androidx.compose.ui.test.onRoot
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureRoboImage
import dev.rosty.design.overlay.Detent
import dev.rosty.phone.recents.HostedRecents
import dev.rosty.phone.recents.RecentsHarness
import dev.rosty.phone.recents.RecentsStrings
import dev.rosty.testing.ShotTest
import org.junit.Test
import org.robolectric.annotation.Config

/** X.4.3a screenshots: the Call details sheet of 112 (number as the title, "Emergency" under it, no contact). */
@Config(sdk = [35])
class X4EmergencyDetailsShotTest : ShotTest() {
    private val options =
        RoborazziOptions(compareOptions = RoborazziOptions.CompareOptions(changeThreshold = CHANGE_THRESHOLD))

    private fun snap(
        name: String,
        dark: Boolean,
    ) {
        val h = RecentsHarness()
        composeFrame(dark = dark) { HostedRecents(h, RecentsStrings(compose.activity.resources)) }
        advance(500)
        val call =
            CallHarness(
                DetailsSample.call().copy(title = "112", number = "112", channel = "Turkcell", emergency = true),
            )
        compose.runOnUiThread { h.overlays.presentCall(call, Detent.Large, who = null) }
        advance(1_600)
        compose.onRoot().captureRoboImage(filePath = "screenshots/$name.png", roborazziOptions = options)
    }

    @Test fun light() = snap("x4-emergency-details-light", dark = false)

    @Test fun dark() = snap("x4-emergency-details-dark", dark = true)
}
