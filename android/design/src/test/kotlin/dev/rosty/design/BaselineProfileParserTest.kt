package dev.rosty.design

import dev.rosty.testing.BaselineProfileRules
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

/** The checker itself: it must flag a stale rule, or the module tests prove nothing. */
class BaselineProfileParserTest {
    @Test
    fun readsClassesFromMethodAndClassRules() {
        val text = "# c\n\nHSPLdev/rosty/A;->**(**)**\nLdev/rosty/A;\nPLdev/rosty/B\$C;->f()V\n"
        assertEquals(listOf("dev/rosty/A", "dev/rosty/B\$C"), BaselineProfileRules.classNames(text))
    }

    @Test
    fun reportsAClassThatDoesNotExist() {
        val text = "HSPLdev/rosty/design/glass/GlassEffectKt;->**(**)**\nLdev/rosty/design/NoSuchThing;\n"
        assertEquals(listOf("dev/rosty/design/NoSuchThing"), BaselineProfileRules.missing(text))
    }

    @Test
    fun rejectsAMalformedRule() {
        assertThrows(IllegalStateException::class.java) { BaselineProfileRules.classNames("HSPnot a rule") }
    }
}
