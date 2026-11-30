package dev.rosty.contacts

import dev.rosty.platform.PlatformPrefs
import dev.rosty.platform.notify.PlatformChannels
import dev.rosty.testing.MergedManifest
import dev.rosty.testing.UpgradeGolden
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * E8.4: an update over the GPUI build keeps the application id, every component of the GPUI manifest (or lists its
 * rename or removal with a reason), the SharedPreferences files and the notification channels. The golden
 * `upgrade/contacts.json` is generated once from the GPUI side (header of `UpgradeGolden`, `scripts/gen-upgrade-golden.py`).
 */
class UpgradeIdentityTest {
    private val golden = UpgradeGolden.load(javaClass, "contacts")
    private val manifest = MergedManifest.parse(File(System.getProperty("rosty.mergedManifest")!!))
    private val channels = PlatformChannels.all.associate { it.id to it.importance }

    @Test fun theGpuiIdentityIsKept() {
        assertEquals("dev.rosty.contacts", golden.applicationId)
        golden.assertKept(manifest, PlatformPrefs.ALL, channels)
    }

    @Test fun everyDeliberateChangeNamesItsReason() {
        val all = golden.renamed + golden.droppedComponents + golden.droppedPrefs + golden.droppedChannels
        assertTrue("a rename or drop without a reason: $all", all.values.all { it.isNotBlank() })
    }
}
