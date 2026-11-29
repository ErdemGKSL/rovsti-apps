package dev.rosty.messages.conversation

import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performTouchInput
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureRoboImage
import dev.rosty.design.icons.RostyIcons
import dev.rosty.design.overlay.MenuItem
import dev.rosty.design.overlay.OverlayController
import dev.rosty.design.overlay.OverlayHost
import dev.rosty.messages.R
import dev.rosty.testing.ShotTest
import kotlinx.collections.immutable.persistentListOf
import org.junit.Test
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** E6-WA R7: the thread menus with "Switch to WhatsApp" (an SMS thread) and "Switch to SMS" (a WhatsApp chat). */
@Config(sdk = [35])
class SwitchMenuShotTest : ShotTest() {
    private val options =
        RoborazziOptions(compareOptions = RoborazziOptions.CompareOptions(changeThreshold = CHANGE_THRESHOLD))
    private val res get() = RuntimeEnvironment.getApplication().resources

    /** Files are drawn as they are on disk: the fake loader's hue follows the path, which changes run to run. */
    override val imageProducer: (Any, Int, Int) -> android.graphics.Bitmap? = { data, w, h ->
        if (data is java.io.File && data.exists()) {
            android.graphics.BitmapFactory.decodeFile(data.path)
        } else {
            dev.rosty.testing.gradientImage(data, w, h)
        }
    }
    private val picture by lazy { ConversationSample.picture(RuntimeEnvironment.getApplication().cacheDir) }

    @Composable
    private fun Thread(
        overlays: OverlayController,
        switchItem: MenuItem,
    ) {
        OverlayHost(overlays) {
            ConversationScreen(
                state = ConversationSample.state(picture),
                composer = rememberTextFieldState("Yarın görüşürüz"),
                listState = rememberLazyListState(),
                actions =
                    remember {
                        ConversationActions(
                            onBack = {},
                            onSend = {},
                            onLoadOlder = {},
                            menuFor = { persistentListOf() },
                            headerMenu =
                                persistentListOf(
                                    MenuItem.Action(res.getString(R.string.tools_find), RostyIcons.Search) {},
                                    MenuItem.Action(
                                        res.getString(R.string.tools_jump_date),
                                        RostyIcons.CalendarPlus,
                                    ) {},
                                    MenuItem.Separator,
                                    switchItem,
                                    MenuItem.Action(res.getString(R.string.tools_next_unread), RostyIcons.ArrowDown) {},
                                ),
                        )
                    },
                sendLabel = "Send",
                olderLabel = "Load Earlier",
                labels = rememberToolLabels(),
            )
        }
    }

    private fun snap(
        name: String,
        item: () -> MenuItem,
    ) {
        for (dark in listOf(false, true)) {
            val overlays = OverlayController()
            composeFrame(dark = dark) { Thread(overlays, item()) }
            advance(600)
            compose.onNodeWithTag(ConversationTags.Menu).performTouchInput {
                down(center)
                up()
            }
            advance(600)
            // The menu is open on its rows.
            compose.onNodeWithText(res.getString(R.string.tools_find)).assertExists()
            advance(1_200)
            compose.onRoot().captureRoboImage(
                filePath = "screenshots/$name-${if (dark) "dark" else "light"}.png",
                roborazziOptions = options,
            )
        }
    }

    @Test fun anSmsThreadOffersWhatsApp() =
        snap("wa-r7-switch-to-whatsapp") {
            MenuItem.Action(res.getString(R.string.thread_switch_whatsapp), RostyIcons.WhatsApp) {}
        }

    @Test fun aWhatsAppChatOffersSms() =
        snap("wa-r7-switch-to-sms") {
            MenuItem.Action(res.getString(R.string.thread_switch_sms), RostyIcons.Sms) {}
        }
}
