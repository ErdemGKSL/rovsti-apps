package dev.rosty.benchmark

import androidx.benchmark.macro.CompilationMode
import androidx.benchmark.macro.FrameTimingMetric
import androidx.benchmark.macro.StartupMode
import androidx.benchmark.macro.junit4.MacrobenchmarkRule
import org.junit.Rule
import org.junit.Test

/**
 * Opening the context menu of the first row (long press) and closing it again: the OverlayHost morph and the glass
 * backdrop sampling are the heaviest frames of the apps, so they get their own journey.
 */
class MenuOpenBenchmark {
    @get:Rule val rule = MacrobenchmarkRule()

    @Test fun openNoCompilation() = open(NoCompilation)

    @Test fun openBaselineProfile() = open(WithProfile)

    private fun open(compilation: CompilationMode) =
        rule.measureRepeated(
            packageName = targetPackage,
            metrics = listOf(FrameTimingMetric()),
            compilationMode = compilation,
            startupMode = StartupMode.WARM,
            iterations = ITERATIONS,
            setupBlock = { launchApp() },
        ) {
            val list = scrollable() ?: return@measureRepeated
            val row = list.visibleBounds
            // A third down the list: below the large title and the search field, above the tab bar.
            device.longPress(row.centerX(), row.top + row.height() / 3)
            device.waitForIdle()
            device.pressBack()
            device.waitForIdle()
        }
}
