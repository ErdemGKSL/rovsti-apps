import com.android.build.api.artifact.SingleArtifact
import com.android.build.api.dsl.ApplicationExtension
import com.android.build.api.variant.ApplicationAndroidComponentsExtension
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.api.artifacts.VersionCatalogsExtension
import org.gradle.kotlin.dsl.configure
import org.gradle.kotlin.dsl.dependencies

/**
 * Common config for the app modules plus release signing from the environment (docs/kotlin-ui/toolchain.md):
 * `ROSTY_KEYSTORE` (path), `ANDROID_STORE_PASSWORD`, `ANDROID_KEY_PASSWORD` and `ROSTY_KEY_ALIAS` (default `rovsti`,
 * the alias inside the existing key), the same names the GPUI apps' `gpuiforge.json` use. The pre-rename
 * `ROVSTI_KEYSTORE` and `ROVSTI_KEY_ALIAS` are read when the new name is unset (old signing.env files). When any of
 * them is missing the release build type stays unsigned and the build still succeeds: CI and the agent machine have
 * no keystore. `-Prosty.devSign=true` signs with the SDK debug keystore instead when there is no release key.
 */
class AndroidAppConventionPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        with(target) {
            pluginManager.apply("com.android.application")
            registerR8KeepChecks()
            // E8.3: ProfileInstaller installs the merged baseline profile (src/main/baseline-prof.txt of the app and of
            // :design, :map) on first launch of a sideloaded APK and makes AGP package assets/dexopt/baseline.prof.
            val catalog = extensions.getByType(VersionCatalogsExtension::class.java).named("libs")
            dependencies { add("implementation", catalog.findLibrary("androidx-profileinstaller").get()) }
            extensions.configure<ApplicationExtension> {
                configureCommon()
                // Unit tests exist only for testBuildType (debug by default); the checks run release only.
                testBuildType = "release"
                defaultConfig.targetSdk = RostySdk.TARGET

                // Release: R8 shrinks, optimises and obfuscates the dex (43 MB APK without it, mostly unused library
                // code), drops unused resources, and ships arm64-v8a only (every target phone is arm64; the debug
                // build keeps x86_64 for emulators). Keep rules: each module's `proguard-rules.pro` plus the library
                // consumer rules (`:core-bridge` keeps the JNI surface).
                buildTypes.getByName("release") {
                    isMinifyEnabled = true
                    isShrinkResources = true
                    proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
                    ndk.abiFilters += RELEASE_ABI
                }

                val keystore = env("ROSTY_KEYSTORE", LEGACY_KEYSTORE)
                val keyAlias = env("ROSTY_KEY_ALIAS", LEGACY_KEY_ALIAS) ?: RELEASE_KEY_ALIAS
                val storePassword = providers.environmentVariable("ANDROID_STORE_PASSWORD").orNull
                val keyPassword = providers.environmentVariable("ANDROID_KEY_PASSWORD").orNull
                if (!keystore.isNullOrBlank() && !storePassword.isNullOrEmpty() && !keyPassword.isNullOrEmpty()) {
                    val release =
                        signingConfigs.create("release") {
                            storeFile = file(keystore)
                            this.storePassword = storePassword
                            this.keyAlias = keyAlias
                            this.keyPassword = keyPassword
                        }
                    buildTypes.getByName("release").signingConfig = release
                } else if (providers.gradleProperty("rosty.devSign").orNull == "true") {
                    // -Prosty.devSign=true: no release key, so sign the (still release, R8, arm64) build with the SDK
                    // debug keystore that AGP creates. Installable on a test device, never a distributable build.
                    val debugKey = file("${System.getProperty("user.home")}/.android/debug.keystore")
                    if (debugKey.exists()) {
                        buildTypes.getByName("release").signingConfig =
                            signingConfigs.create("releaseDevSign") {
                                storeFile = debugKey
                                this.storePassword = "android"
                                this.keyAlias = "androiddebugkey"
                                this.keyPassword = "android"
                            }
                    }
                }
            }
        }
    }

    /**
     * E8.2: `check<Variant>R8Keeps` for every release variant, run by `assemble<Variant>` after R8, so a build whose
     * JNI classes, manifest components or workers were renamed or stripped never produces an APK.
     */
    private fun Project.registerR8KeepChecks() {
        extensions.configure<ApplicationAndroidComponentsExtension> {
            onVariants(selector().withBuildType("release")) { variant ->
                // No R8 run (the catalog demo app is not minified) means no mapping to prove anything on.
                if (!variant.isMinifyEnabled) return@onVariants
                val cap = variant.name.replaceFirstChar { it.uppercase() }
                val check =
                    tasks.register("check${cap}R8Keeps", CheckR8KeepsTask::class.java) {
                        group = "verification"
                        description = "Fails when R8 renamed or stripped a class reached by name (${variant.name})."
                        mapping.set(variant.artifacts.get(SingleArtifact.OBFUSCATION_MAPPING_FILE))
                        manifest.set(variant.artifacts.get(SingleArtifact.MERGED_MANIFEST))
                        rules.from(layout.projectDirectory.file("proguard-rules.pro"))
                        required.set(listOf("dev.rosty.core.RustNative", "dev.rosty.core.RustEvents"))
                        requiredMethods.set(listOf("dev.rosty.core.RustEvents#onEvent"))
                        modelPackage.set("dev.rosty.core.model")
                        report.set(layout.buildDirectory.file("outputs/r8-keeps/${variant.name}.txt"))
                    }
                tasks.matching { it.name == "assemble$cap" }.configureEach { dependsOn(check) }
            }
        }
    }

    /** The variable [name], else its pre-rename spelling [legacy]; blank counts as unset. */
    private fun Project.env(
        name: String,
        legacy: String,
    ): String? =
        providers.environmentVariable(name).orNull?.takeIf { it.isNotBlank() }
            ?: providers.environmentVariable(legacy).orNull?.takeIf { it.isNotBlank() }

    private companion object {
        /** The alias inside the existing release keystore (made before the rename, so it keeps the old name). */
        const val RELEASE_KEY_ALIAS = "rovsti"
        const val LEGACY_KEYSTORE = "ROVSTI_KEYSTORE"
        const val LEGACY_KEY_ALIAS = "ROVSTI_KEY_ALIAS"
        const val RELEASE_ABI = "arm64-v8a"
    }
}
