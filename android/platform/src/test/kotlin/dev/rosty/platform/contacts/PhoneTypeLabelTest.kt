package dev.rosty.platform.contacts

import android.content.Context
import android.provider.ContactsContract.CommonDataKinds.Phone
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class PhoneTypeLabelTest {
    private val context: Context get() = RuntimeEnvironment.getApplication()

    @Test fun englishWords() {
        assertEquals("Mobile", PhoneTypeLabel.of(context, Phone.TYPE_MOBILE, null))
        assertEquals("Work", PhoneTypeLabel.of(context, Phone.TYPE_WORK, null))
        assertEquals("Home", PhoneTypeLabel.of(context, Phone.TYPE_HOME, ""))
        assertEquals("Work mobile", PhoneTypeLabel.of(context, Phone.TYPE_WORK_MOBILE, null))
    }

    @Test
    @Config(qualifiers = "tr")
    fun turkishWords() {
        assertEquals("Cep", PhoneTypeLabel.of(context, Phone.TYPE_MOBILE, null))
        assertEquals("İş", PhoneTypeLabel.of(context, Phone.TYPE_WORK, null))
        assertEquals("Ev", PhoneTypeLabel.of(context, Phone.TYPE_HOME, null))
        assertEquals("Diğer", PhoneTypeLabel.of(context, Phone.TYPE_OTHER, null))
        assertEquals("Diğer", PhoneTypeLabel.of(context, 0x7fff, null))
    }

    @Test
    @Config(qualifiers = "tr")
    fun aCustomLabelIsShownAsTyped() {
        assertEquals("Annem", PhoneTypeLabel.of(context, Phone.TYPE_CUSTOM, " Annem "))
        // A custom type with no text has no word of its own.
        assertNull(PhoneTypeLabel.of(context, Phone.TYPE_CUSTOM, ""))
        // A label on a non-custom type is not shown: the type's word wins.
        assertEquals("Cep", PhoneTypeLabel.of(context, Phone.TYPE_MOBILE, "Mobile"))
    }

    @Test fun everyProviderTypeHasAString() {
        for (type in 1..20) assertNotNull("type $type", PhoneTypeLabel.resOf(type))
    }
}
