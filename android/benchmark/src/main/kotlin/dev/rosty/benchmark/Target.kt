package dev.rosty.benchmark

import android.content.Intent
import androidx.benchmark.macro.BaselineProfileMode
import androidx.benchmark.macro.CompilationMode
import androidx.benchmark.macro.MacrobenchmarkScope
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until

/** The app under test: `dev.rosty.phone` unless `-Pbenchmark.target=:stops` (build.gradle.kts) says otherwise. */
internal val targetPackage: String =
    InstrumentationRegistry.getArguments().getString("rosty.target") ?: "dev.rosty.phone"

/** Without any AOT compilation: the worst case a freshly sideloaded app starts in. */
internal val NoCompilation: CompilationMode = CompilationMode.None()

/** With the merged baseline profile installed (fails the run when the APK carries none). */
internal val WithProfile: CompilationMode = CompilationMode.Partial(BaselineProfileMode.Require)

internal const val ITERATIONS = 5
internal const val WAIT_MS = 5_000L

/** Starts the launcher activity and waits for the first window of the app, the point every journey begins at. */
internal fun MacrobenchmarkScope.launchApp() {
    pressHome()
    startActivityAndWait(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER).setPackage(targetPackage))
    device.wait(Until.hasObject(By.pkg(targetPackage).depth(0)), WAIT_MS)
}

/** The first scrollable of the app, the list or the map's gesture surface; null when the screen has none. */
internal fun MacrobenchmarkScope.scrollable() = device.findObject(By.pkg(targetPackage).scrollable(true))

/** A long press at ([x], [y]): a swipe that never leaves the point (UiAutomator has no long-press call). */
internal fun UiDevice.longPress(
    x: Int,
    y: Int,
) {
    swipe(x, y, x, y, LONG_PRESS_STEPS)
}

private const val LONG_PRESS_STEPS = 120
