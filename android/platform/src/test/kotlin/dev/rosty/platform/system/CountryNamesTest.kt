package dev.rosty.platform.system

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.util.Locale

class CountryNamesTest {
    private val tr = Locale.forLanguageTag("tr")
    private val en = Locale.ENGLISH

    @Test fun turkishPhoneNamesTurkeyTurkiye() {
        assertEquals("Türkiye", CountryNames.display("TR", tr))
        assertEquals("Almanya", CountryNames.display("DE", tr))
    }

    @Test fun englishStaysEnglish() {
        assertEquals("Germany", CountryNames.display("DE", en))
        assertEquals("France", CountryNames.display("FR", en))
    }

    @Test fun lowerCaseAndPaddedCodesWork() {
        assertEquals("Almanya", CountryNames.display(" de ", tr))
    }

    @Test fun unknownOrMissingCodesGiveNothing() {
        assertNull(CountryNames.display(null, tr))
        assertNull(CountryNames.display("", tr))
        assertNull(CountryNames.display("DEU", tr))
        assertNull(CountryNames.display("ZZ", en))
    }
}
