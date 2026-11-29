import org.gradle.api.DefaultTask
import org.gradle.api.GradleException
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.provider.ListProperty
import org.gradle.api.tasks.CacheableTask
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.OutputFile
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction

/**
 * Proves after R8 that everything reached by name still has that name (ORIGINAL; plan round-21 step 3, E8.2).
 *
 * Reads `mapping.txt` and the merged manifest and fails when
 *  - a class the manifest names (application, activity, service, receiver, provider, class-naming meta-data) is
 *    renamed, removed or absent;
 *  - a class a keep rule names explicitly (`-keep class X` in [rules]: WorkManager workers, the JNI classes) is
 *    renamed, removed or absent, or `RustEvents.onEvent` / a `RustNative` member that has a mapping entry is renamed;
 *  - a `@Serializable` model in [modelPackage] lost its `$serializer`, `Companion` or `Companion.serializer()`.
 */
@CacheableTask
abstract class CheckR8KeepsTask : DefaultTask() {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val mapping: RegularFileProperty

    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val manifest: RegularFileProperty

    /** The app's `proguard-rules.pro` and the libraries' consumer rules; explicit `-keep class X` names are read. */
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val rules: ConfigurableFileCollection

    /** Classes that must survive unrenamed whatever the rules say (the JNI surface Rust looks up). */
    @get:Input
    abstract val required: ListProperty<String>

    /** `Class#method` entries, for example `dev.rosty.core.RustEvents#onEvent`. */
    @get:Input
    abstract val requiredMethods: ListProperty<String>

    @get:Input
    abstract val modelPackage: org.gradle.api.provider.Property<String>

    /** A one-line summary, so the task has an output and can be cached. */
    @get:OutputFile
    abstract val report: RegularFileProperty

    @TaskAction
    fun check() {
        val map = R8Mapping.parse(mapping.get().asFile.readText())
        val reqs = LinkedHashMap<String, KeepRequirement>()
        val methodsByClass = requiredMethods.get().groupBy({ it.substringBefore('#') }, { it.substringAfter('#') })

        fun add(
            name: String,
            reason: String,
        ) {
            reqs.putIfAbsent(name, KeepRequirement(name, reason, methodsByClass[name].orEmpty().toSet()))
        }
        required.get().forEach { add(it, "JNI class") }
        val refs = ManifestClasses.parse(manifest.get().asFile.readText())
        for (ref in refs) {
            // A meta-data name is a class only when it is one of ours or the mapping knows it (others are plain keys).
            if (ref.tag == "meta-data" && map[ref.className] == null &&
                !ref.className.startsWith("dev.rosty.")
            ) {
                continue
            }
            add(ref.className, "manifest <${ref.tag}>")
        }
        for (file in rules.files.filter { it.isFile }) {
            for (line in file.readLines()) {
                val m = KEEP_CLASS.find(line) ?: continue
                // Rules for libraries that are not in the dex (Firebase in the plain flavor) are not ours to prove.
                if (!m.groupValues[1].startsWith("dev.rosty.")) continue
                add(m.groupValues[1], "-keep in ${file.name}")
            }
        }
        val problems =
            R8Keeps.check(map, reqs.values) + R8Keeps.checkSerializers(map, modelPackage.get() + ".")
        if (problems.isNotEmpty()) {
            throw GradleException(
                "R8 keep check failed for ${mapping.get().asFile}:\n  " + problems.joinToString("\n  ") +
                    "\nA class reached by name (JNI, manifest, WorkManager, reflection) needs a keep rule; see " +
                    "docs/kotlin-ui/toolchain.md (R8 keep proof).",
            )
        }
        val summary = "r8-keeps ok: ${reqs.size} classes, ${refs.size} manifest refs"
        report.get().asFile.writeText(summary + "\n")
        logger.lifecycle("$path: $summary")
    }

    private companion object {
        /** `-keep class a.b.C {` and `-keep class a.b.C` (explicit names only: no wildcards; `-keepclassmembers` does not keep the class name, so it is not read). */
        val KEEP_CLASS = Regex("""^-keep\s+class\s+([\w.$]+)""")
    }
}
