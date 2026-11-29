package dev.rosty.contacts

import dev.rosty.testing.BaselineProfileRules
import org.junit.Assert.assertTrue
import org.junit.Test

/** E8.3: every class the module's hand-written baseline profile names must exist (catches renames). */
class BaselineProfileRulesTest {
    @Test
    fun everyRuleNamesAnExistingClass() {
        BaselineProfileRules.assertAllClassesExist()
    }

    @Test
    fun profileCoversTheModuleItself() {
        val classes = BaselineProfileRules.classNames(java.io.File("src/main/baseline-prof.txt").readText())
        assertTrue(classes.any { it.startsWith("dev/rosty/contacts/") })
    }
}
