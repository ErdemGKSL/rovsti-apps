package dev.rosty.phone.notify

import android.app.Notification
import android.app.NotificationManager
import android.content.Context
import dev.rosty.phone.CallActionReceiver
import dev.rosty.phone.MainActivity
import dev.rosty.platform.PlatformComponents
import dev.rosty.platform.identity.CallerIdentity
import dev.rosty.platform.identity.CallerLookup
import dev.rosty.platform.telephony.MissedCallNotifications
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/**
 * X.4.3a: a missed call from an emergency number is titled with the number and says "Emergency", even when a contact
 * is saved under that number; a short code is just its number.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class MissedCallNotificationEmergencyTest {
    private val context: Context = RuntimeEnvironment.getApplication()
    private val manager get() = shadowOf(context.getSystemService(NotificationManager::class.java))

    @Before fun install() {
        PlatformComponents.install(
            PlatformComponents(mainActivity = MainActivity::class.java, callAction = CallActionReceiver::class.java),
        )
        // A lookup that would name 112 and 155 (a contact saved under them), with the platform's default kind rule.
        CallerLookup.install { number ->
            if (number == "112" || number == "155") CallerIdentity(contactId = 5, name = "Mum") else null
        }
    }

    @After fun uninstall() = CallerLookup.install(null)

    private fun single(number: String): Notification =
        manager.getNotification(MissedCallNotifications.TAG, MissedCallNotifications.notificationId(number))!!

    private fun title(n: Notification) = n.extras.getCharSequence(Notification.EXTRA_TITLE).toString()

    private fun text(n: Notification) = n.extras.getCharSequence(Notification.EXTRA_TEXT).toString()

    @Test fun anEmergencyMissedCallIsTheNumberWithEmergencyAsItsText() {
        MissedCallNotifications.post(context, "112", 1_000L)
        val n = single("112")
        assertEquals("112", title(n))
        assertTrue(text(n), text(n).startsWith("Emergency"))
        assertEquals(null, MissedCallNotifications.unseen(context).single().name)
    }

    @Test fun aShortCodeIsJustItsNumber() {
        MissedCallNotifications.post(context, "155", 1_000L)
        val n = single("155")
        assertEquals("155", title(n))
        assertTrue(text(n), text(n).startsWith("Missed call"))
    }
}
