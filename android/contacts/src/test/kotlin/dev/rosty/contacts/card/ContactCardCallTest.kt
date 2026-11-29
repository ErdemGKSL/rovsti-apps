package dev.rosty.contacts.card

import android.content.Intent
import androidx.activity.compose.LocalActivityResultRegistryOwner
import androidx.activity.result.ActivityResultRegistry
import androidx.activity.result.ActivityResultRegistryOwner
import androidx.activity.result.contract.ActivityResultContract
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.width
import androidx.core.app.ActivityOptionsCompat
import dev.rosty.platform.system.Handoff
import dev.rosty.platform.telephony.CallStarter
import dev.rosty.testing.ShotTest
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.receiveAsFlow
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config

/** The Call capsule of the contact card: tap calls at once, a long press or the chevron asks where the call goes. */
@Config(sdk = [35])
class ContactCardCallTest : ShotTest() {
    private var rig: CardRig? = null

    @After fun stop() {
        rig
            ?.scope
            ?.coroutineContext
            ?.get(kotlinx.coroutines.Job)
            ?.cancel()
    }

    /** Answers the permission request at once with [grant] (and flips [CallWorld.granted] the way the system would). */
    private class FakeRegistry(
        private val world: CallWorld,
        private val grant: Boolean,
    ) : ActivityResultRegistry() {
        val requested = mutableListOf<String>()

        override fun <I, O> onLaunch(
            requestCode: Int,
            contract: ActivityResultContract<I, O>,
            input: I,
            options: ActivityOptionsCompat?,
        ) {
            requested += input as String
            world.granted = grant
            @Suppress("UNCHECKED_CAST")
            dispatchResult(requestCode, grant as O)
        }
    }

    private class CallWorld(
        var granted: Boolean,
    ) {
        val started = mutableListOf<Intent>()
        val starter = CallStarter(granted = { granted }, launch = { started += it })
    }

    private fun show(
        id: Long,
        world: CallWorld,
        registry: FakeRegistry,
        waReachable: Boolean = false,
        wa: FakeCardWa = FakeCardWa(linked = false),
        handoff: ((String, String, String, Boolean) -> Boolean)? = null,
        effects: kotlinx.coroutines.flow.Flow<ContactCardEffect>? = null,
    ): CardHarness {
        val r = CardRig(id, wa = wa, waCallReachable = waReachable).also { rig = it }
        val h = CardHarness(r.ready())
        val owner =
            object : ActivityResultRegistryOwner {
                override val activityResultRegistry: ActivityResultRegistry = registry
            }
        composeFrame {
            CompositionLocalProvider(LocalActivityResultRegistryOwner provides owner) {
                HostedCard(h, live = r.model, starter = world.starter, handoff = handoff, effects = effects)
            }
        }
        advance(400)
        return h
    }

    private fun settle(until: () -> Boolean) {
        repeat(60) {
            if (until()) return
            advance(50)
            Thread.sleep(10)
        }
    }

    private val ayseDefault = "+90 532 111 22 33"

    @Test fun tapCallsTheDefaultNumberWhenGranted() {
        val world = CallWorld(granted = true)
        val registry = FakeRegistry(world, grant = true)
        show(1, world, registry)
        compose.onNodeWithTag(CardTags.capsule(CapsuleKind.Call)).performClick()
        settle { world.started.isNotEmpty() }
        val intent = world.started.single()
        assertEquals(Intent.ACTION_CALL, intent.action)
        assertEquals(ayseDefault, intent.data?.schemeSpecificPart)
        assertTrue("no permission asked", registry.requested.isEmpty())
    }

    @Test fun withoutThePermissionTheFirstTapAsksThenCalls() {
        val world = CallWorld(granted = false)
        val registry = FakeRegistry(world, grant = true)
        show(1, world, registry)
        compose.onNodeWithTag(CardTags.capsule(CapsuleKind.Call)).performClick()
        settle { world.started.isNotEmpty() }
        assertEquals(listOf(CallStarter.PERMISSION), registry.requested)
        val intent = world.started.single()
        assertEquals(Intent.ACTION_CALL, intent.action)
        assertEquals(ayseDefault, intent.data?.schemeSpecificPart)
    }

    @Test fun aDeniedPermissionFallsBackToTheDialerWithAToast() {
        val world = CallWorld(granted = false)
        val registry = FakeRegistry(world, grant = false)
        show(1, world, registry)
        compose.onNodeWithTag(CardTags.capsule(CapsuleKind.Call)).performClick()
        settle { world.started.isNotEmpty() }
        val intent = world.started.single()
        assertEquals(Intent.ACTION_DIAL, intent.action)
        assertEquals(ayseDefault, intent.data?.schemeSpecificPart)
        settle { runCatching { compose.onNodeWithText(DIALER_TOAST).assertIsDisplayed() }.isSuccess }
        compose.onNodeWithText(DIALER_TOAST).assertIsDisplayed()
    }

    @Test fun aWhatsAppOnlyContactHandsTheCallToPhone() {
        val world = CallWorld(granted = true)
        val registry = FakeRegistry(world, grant = true)
        val handed = mutableListOf<List<Any>>()
        val effects = Channel<ContactCardEffect>(Channel.UNLIMITED)
        show(
            4,
            world,
            registry,
            handoff = { action, jid, name, video ->
                handed += listOf(action, jid, name, video)
                true
            },
            effects = effects.receiveAsFlow(),
        )
        // The effect the model sends for CallPlan.WhatsApp (the plan itself is CallPlanTest's).
        effects.trySend(ContactCardEffect.WaCall("905551112233@s.whatsapp.net", "Mehmet Öz", video = false))
        settle { handed.isNotEmpty() }
        assertEquals(listOf(listOf(Handoff.ACTION_WA_CALL, "905551112233@s.whatsapp.net", "Mehmet Öz", false)), handed)
        assertTrue("no cellular call", world.started.isEmpty())
    }

    @Test fun aLongPressOpensTheCallSourceSheet() {
        val world = CallWorld(granted = true)
        show(1, world, FakeRegistry(world, grant = true))
        compose.onNodeWithTag(CardTags.capsule(CapsuleKind.Call)).performTouchInput { longClick() }
        settle { runCatching { compose.onNodeWithText("Work · +49 30 1234567").assertIsDisplayed() }.isSuccess }
        compose.onNodeWithText("Work · +49 30 1234567").assertIsDisplayed()
        compose.onNodeWithText("Mobile · $ayseDefault").assertIsDisplayed()
        assertTrue("a long press does not call", world.started.isEmpty())
    }

    @Test fun theChevronOpensTheSheetAndHasItsOwnHitZone() {
        val world = CallWorld(granted = true)
        show(1, world, FakeRegistry(world, grant = true))
        val zone = compose.onNodeWithTag(CardTags.CallChevron).getBoundsInRoot()
        assertTrue("chevron zone at least 32 dp wide, was ${zone.width}", zone.width.value >= 32f)
        assertTrue("chevron zone at least 48 dp tall, was ${zone.height}", zone.height.value >= 48f)
        compose.onNodeWithTag(CardTags.CallChevron).performClick()
        settle { runCatching { compose.onNodeWithText("Work · +49 30 1234567").assertIsDisplayed() }.isSuccess }
        compose.onNodeWithText("Work · +49 30 1234567").assertIsDisplayed()
        assertTrue("the chevron does not call", world.started.isEmpty())
    }

    @Test fun theCapsuleOffersCallOptionsToAccessibility() {
        val world = CallWorld(granted = true)
        show(1, world, FakeRegistry(world, grant = true))
        val actions =
            compose
                .onNodeWithTag(CardTags.capsule(CapsuleKind.Call))
                .fetchSemanticsNode()
                .config[SemanticsActions.CustomActions]
        assertEquals(listOf("Call options"), actions.map { it.label })
    }

    @Test fun aSheetRowCallsThatNumber() {
        val world = CallWorld(granted = true)
        show(1, world, FakeRegistry(world, grant = true))
        compose.onNodeWithTag(CardTags.CallChevron).performClick()
        settle { runCatching { compose.onNodeWithText("Work · +49 30 1234567").assertIsDisplayed() }.isSuccess }
        compose.onNodeWithText("Work · +49 30 1234567").performClick()
        settle { world.started.isNotEmpty() }
        val intent = world.started.single()
        assertEquals(Intent.ACTION_CALL, intent.action)
        assertEquals("+49 30 1234567", intent.data?.schemeSpecificPart)
    }

    @Test fun severalNumbersAndNoDefaultOpenTheSheetOnATap() {
        val world = CallWorld(granted = true)
        show(5, world, FakeRegistry(world, grant = true))
        compose.onNodeWithTag(CardTags.capsule(CapsuleKind.Call)).performClick()
        settle { runCatching { compose.onNodeWithText("Work · +1 415 555 0199").assertIsDisplayed() }.isSuccess }
        compose.onNodeWithText("Work · +1 415 555 0199").assertIsDisplayed()
        assertTrue(world.started.isEmpty())
    }

    @Test fun aSingleNumberHasNoChevron() {
        val world = CallWorld(granted = true)
        show(2, world, FakeRegistry(world, grant = true))
        compose.onNodeWithTag(CardTags.CallChevron).assertDoesNotExist()
        val config = compose.onNodeWithTag(CardTags.capsule(CapsuleKind.Call)).fetchSemanticsNode().config
        assertTrue(SemanticsActions.CustomActions !in config)
    }

    private companion object {
        const val DIALER_TOAST = "Could not call directly. The dialer is open."
    }
}
