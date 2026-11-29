package dev.rosty.messages.notify

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** X.4.3c: a fresh install, an unknown key and an unreadable value all give "name and preview". */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class WaPreviewDefaultTest {
    @Test
    fun theDefaultIsNameAndPreview() {
        val context: Context = ApplicationProvider.getApplicationContext()
        assertEquals(WaPreviewMode.NameAndPreview, WaPreviews.mode(context))
        assertEquals(WaPreviewMode.NameAndPreview, WaPreviewMode.of("garbage"))
        assertEquals(WaPreviewMode.NameAndPreview, WaPreviewMode.of(null))
    }
}
