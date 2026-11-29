package dev.rosty.benchmark

import androidx.benchmark.macro.CompilationMode
import androidx.benchmark.macro.FrameTimingMetric
import androidx.benchmark.macro.StartupMode
import androidx.benchmark.macro.junit4.MacrobenchmarkRule
import org.junit.Rule
import org.junit.Test

/**
 * Frame time while flinging the first list of the app (Phone Recents, the Contacts list, the Messages inbox): the
 * p50/p90/p99 against the 8.33 ms budget of 120 Hz (SKILL references/performance.md).
 */
class ListScrollBenchmark {
    @get:Rule val rule = MacrobenchmarkRule()

    @Test fun flingNoCompilation() = scroll(NoCompilation)

    @Test fun flingBaselineProfile() = scroll(WithProfile)

    private fun scroll(compilation: CompilationMode) =
        rule.measureRepeated(
            packageName = targetPackage,
            metrics = listOf(FrameTimingMetric()),
            compilationMode = compilation,
            startupMode = StartupMode.WARM,
            iterations = ITERATIONS,
            setupBlock = { launchApp() },
        ) {
            val list = scrollable() ?: return@measureRepeated
            // Keep clear of the gesture-navigation edges and the floating tab bar.
            list.setGestureMargin(device.displayWidth / 5)
            repeat(3) {
                list.fling(androidx.test.uiautomator.Direction.DOWN)
                device.waitForIdle()
            }
            repeat(2) {
                list.fling(androidx.test.uiautomator.Direction.UP)
                device.waitForIdle()
            }
        }
}
