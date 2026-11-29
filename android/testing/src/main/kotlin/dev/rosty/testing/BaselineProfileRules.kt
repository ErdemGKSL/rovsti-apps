package dev.rosty.testing

import java.io.File

/**
 * Reads a hand-written `baseline-prof.txt` (E8.3) and finds the rules whose class no longer exists, so a renamed or
 * deleted class cannot leave a dead rule behind. A unit test runs in the module's own directory, so the default path
 * is that module's `src/main/baseline-prof.txt`; the class loader is the module's release unit-test classpath, which
 * holds its own classes and every module it depends on.
 */
object BaselineProfileRules {
    /** One rule: `[HSP]*Lpkg/Name;` optionally followed by `->member`. */
    private val rule = Regex("""^([HSP]*)L([\w/$]+);(->.+)?$""")

    /** Internal class names (`dev/rosty/Foo`) named by the rules of [text]; comments and blank lines are skipped. */
    fun classNames(text: String): List<String> =
        text
            .lineSequence()
            .map { it.trim() }
            .filter { it.isNotEmpty() && !it.startsWith("#") }
            .map { line ->
                val match = rule.matchEntire(line) ?: error("Not a baseline profile rule: $line")
                match.groupValues[2]
            }.distinct()
            .toList()

    /** The rule classes of [text] that [loader] cannot find (loaded without initialising them). */
    fun missing(
        text: String,
        loader: ClassLoader = BaselineProfileRules::class.java.classLoader!!,
    ): List<String> =
        classNames(text).filter { name ->
            try {
                Class.forName(name.replace('/', '.'), false, loader)
                false
            } catch (_: ClassNotFoundException) {
                true
            } catch (_: LinkageError) {
                // Present but not loadable on the host JVM (Android-only supertypes): the name still exists.
                false
            }
        }

    /** Fails with every missing class when a rule of the module's profile names a class that does not exist. */
    fun assertAllClassesExist(
        file: File = File("src/main/baseline-prof.txt"),
        loader: ClassLoader = BaselineProfileRules::class.java.classLoader!!,
    ) {
        check(file.isFile) { "No baseline profile at ${file.absolutePath}" }
        val text = file.readText()
        check(classNames(text).isNotEmpty()) { "${file.path} has no rules" }
        val missing = missing(text, loader)
        check(missing.isEmpty()) { "${file.path} names classes that do not exist: ${missing.joinToString()}" }
    }
}
