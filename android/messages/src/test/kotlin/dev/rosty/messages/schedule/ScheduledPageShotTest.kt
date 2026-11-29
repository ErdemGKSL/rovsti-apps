package dev.rosty.messages.schedule

import dev.rosty.messages.TestMessagesApp
import dev.rosty.testing.ShotTest
import org.junit.Test
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** The Scheduled overview page: its large title sits below the bar row, not under the back button. */
@Config(sdk = [35], application = TestMessagesApp::class)
class ScheduledPageShotTest : ShotTest() {
    private val container get() = (RuntimeEnvironment.getApplication() as TestMessagesApp).container

    @Test fun theEmptyOverview() =
        shot("e6-scheduled-page-empty") {
            ScheduledPage(container, onBack = {})
        }
}
