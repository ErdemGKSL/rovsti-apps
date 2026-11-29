package dev.rosty.phone.recents

import android.content.Context
import androidx.compose.ui.test.onRoot
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureRoboImage
import dev.rosty.core.model.phone.Direction
import dev.rosty.testing.ShotTest
import org.junit.Test
import org.robolectric.annotation.Config

/**
 * X.4.3a screenshots: Recents with an emergency number (112 with "Emergency" under it) and a short code (155, just the
 * number) among ordinary calls. The rows carry what the repository hands the screen when a contact is saved as 112:
 * no name, no photo.
 */
@Config(sdk = [35])
class X4EmergencyRecentsShotTest : ShotTest() {
    private val options =
        RoborazziOptions(compareOptions = RoborazziOptions.CompareOptions(changeThreshold = CHANGE_THRESHOLD))

    private val strings get() = RecentsStrings(ApplicationProvider.getApplicationContext<Context>().resources)

    private fun calls(): List<RecentsItem> =
        listOf(
            RecentsItem.Header("Today", 0),
            RecentsItem.Row(
                RecentsSample.row("1", "112", "Outgoing", "12:41", Direction.Outgoing, named = false).copy(
                    emergency = true,
                    country = null,
                ),
            ),
            RecentsItem.Row(RecentsSample.row("2", "Ayse Yilmaz", "mobile", "11:05", Direction.Incoming)),
            RecentsItem.Row(
                RecentsSample.row("3", "155", "Outgoing", "09:12", Direction.Outgoing, named = false),
            ),
            RecentsItem.Row(RecentsSample.row("4", "Mert Kaya", "mobile", "08:30", Direction.Outgoing)),
        )

    private fun snap(
        name: String,
        dark: Boolean,
        fontScale: Float = 1f,
    ) {
        val h = RecentsHarness(RecentsSample.ui(calls()))
        composeFrame(dark = dark, fontScale = fontScale) { HostedRecents(h, strings) }
        advance(1_900)
        compose.onRoot().captureRoboImage(
            filePath = "screenshots/$name.png",
            roborazziOptions = options,
        )
    }

    @Test fun emergencyLight() = snap("x4-emergency-recents-light", dark = false)

    @Test fun emergencyDark() = snap("x4-emergency-recents-dark", dark = true)

    @Test fun emergencyBigFont() = snap("x4-emergency-recents-fs2-light", dark = false, fontScale = 2f)

    @Test fun shortCodeLight() = snap("x4-short-code-recents-light", dark = false)
}
