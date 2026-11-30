plugins {
    alias(libs.plugins.android.test)
}

// E8.3: Macrobenchmark and baseline profile generation for the apps. It is compiled by the gate and run by hand on a
// device (docs/kotlin-ui/toolchain.md, Performance); no device exists on the agent machine. The target app defaults
// to Phone: `-Pbenchmark.target=:stops` (or :contacts, :messages) points the module at another app.
val targetPath = providers.gradleProperty("benchmark.target").getOrElse(":phone")

android {
    namespace = "dev.rosty.benchmark"
    compileSdk = 37

    defaultConfig {
        minSdk = 34
        targetSdk = 37 // keep equal to RostySdk.TARGET
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        // The tests read the package under test from here (Target.kt).
        testInstrumentationRunnerArguments["rosty.target"] = "dev.rosty." + targetPath.removePrefix(":")
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    targetProjectPath = targetPath

    // Phone and Messages have the push flavor dimension; the benchmark measures the plain one (no Firebase).
    flavorDimensions += "push"
    productFlavors {
        create("plain") { dimension = "push" }
    }

    buildTypes {
        // Same code generation as the shipped build (R8, not debuggable), so the numbers mean something. The target
        // app has no `benchmark` build type: its release variant is measured, so the app must be installed signed
        // (-Prosty.devSign=true or the release key); this module's own APK is signed with the SDK debug key.
        create("benchmark") {
            // A test module has no release type of its own to initWith: not debuggable, nothing to shrink, and
            // it falls back to the target's release variant, which is the shipped code.
            isDebuggable = false
            signingConfig = signingConfigs.getByName("debug")
            matchingFallbacks += listOf("release")
        }
    }
    // Only the benchmark variant is built; there is no debug build (CLAUDE.md).
    androidComponents {
        beforeVariants(selector().all()) { it.enable = it.buildType == "benchmark" }
    }
}

dependencies {
    implementation(libs.androidx.benchmark.macro.junit4)
    implementation(libs.androidx.test.uiautomator)
    implementation(libs.androidx.test.ext.junit)
    implementation(libs.junit)
}
