package dev.rosty.benchmark

import androidx.benchmark.macro.CompilationMode
import androidx.benchmark.macro.StartupMode
import androidx.benchmark.macro.StartupTimingMetric
import androidx.benchmark.macro.junit4.MacrobenchmarkRule
import org.junit.Rule
import org.junit.Test

/** Cold and warm start to the first frame, with and without the baseline profile (the gap is what E8.3 buys). */
class StartupBenchmark {
    @get:Rule val rule = MacrobenchmarkRule()

    @Test fun coldNoCompilation() = start(StartupMode.COLD, NoCompilation)

    @Test fun coldBaselineProfile() = start(StartupMode.COLD, WithProfile)

    @Test fun warmBaselineProfile() = start(StartupMode.WARM, WithProfile)

    private fun start(
        mode: StartupMode,
        compilation: CompilationMode,
    ) = rule.measureRepeated(
        packageName = targetPackage,
        metrics = listOf(StartupTimingMetric()),
        compilationMode = compilation,
        startupMode = mode,
        iterations = ITERATIONS,
    ) {
        launchApp()
    }
}
