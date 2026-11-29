package dev.rosty.benchmark

import androidx.benchmark.macro.CompilationMode
import androidx.benchmark.macro.FrameTimingMetric
import androidx.benchmark.macro.StartupMode
import androidx.benchmark.macro.junit4.MacrobenchmarkRule
import org.junit.Rule
import org.junit.Test

/**
 * Panning the full-screen Stops map (run with `-Pbenchmark.target=:stops`): every drag moves the camera held outside
 * composition, so frames are the tile draw node alone. On the other apps it pans their first screen, which is a
 * harmless no-op journey.
 */
class MapPanBenchmark {
    @get:Rule val rule = MacrobenchmarkRule()

    @Test fun panNoCompilation() = pan(NoCompilation)

    @Test fun panBaselineProfile() = pan(WithProfile)

    private fun pan(compilation: CompilationMode) =
        rule.measureRepeated(
            packageName = targetPackage,
            metrics = listOf(FrameTimingMetric()),
            compilationMode = compilation,
            startupMode = StartupMode.WARM,
            iterations = ITERATIONS,
            setupBlock = { launchApp() },
        ) {
            val w = device.displayWidth
            val h = device.displayHeight
            repeat(4) {
                device.swipe(w * 3 / 4, h / 2, w / 4, h / 2, PAN_STEPS)
                device.swipe(w / 4, h / 2, w * 3 / 4, h / 2, PAN_STEPS)
            }
            // A pinch-free zoom: double tap, then back out through the same gesture.
            device.click(w / 2, h / 2)
            device.click(w / 2, h / 2)
            device.waitForIdle()
        }

    private companion object {
        const val PAN_STEPS = 40
    }
}
