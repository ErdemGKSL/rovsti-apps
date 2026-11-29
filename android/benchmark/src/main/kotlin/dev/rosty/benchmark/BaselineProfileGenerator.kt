package dev.rosty.benchmark

import androidx.benchmark.macro.junit4.BaselineProfileRule
import androidx.test.uiautomator.Direction
import org.junit.Rule
import org.junit.Test

/**
 * Records the real baseline profile of the target app on a device (docs/kotlin-ui/toolchain.md, Performance):
 * start, fling the first list, open and close a context menu. The output (`*-baseline-prof.txt`) is pulled from the
 * device and merged by hand into the module's `src/main/baseline-prof.txt` over the hand-written rules.
 */
class BaselineProfileGenerator {
    @get:Rule val rule = BaselineProfileRule()

    @Test
    fun generate() =
        rule.collect(packageName = targetPackage, includeInStartupProfile = true) {
            launchApp()
            val list = scrollable()
            if (list != null) {
                list.setGestureMargin(device.displayWidth / 5)
                list.fling(Direction.DOWN)
                device.waitForIdle()
                list.fling(Direction.UP)
                device.waitForIdle()
                val row = list.visibleBounds
                device.longPress(row.centerX(), row.top + row.height() / 3)
                device.waitForIdle()
                device.pressBack()
                device.waitForIdle()
            }
        }
}
