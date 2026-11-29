/**
 * Parser for the R8 `mapping.txt` (ORIGINAL) and the pure checks that [CheckR8KeepsTask] runs on it.
 *
 * A mapping holds one block per program class: `original.Name -> obfuscated:` followed by indented member lines
 * (`type field -> obf` and `[a:b:]ret method(args)[:c:d] -> obf`). A class R8 removed is mapped to a
 * `R8$$REMOVED$$CLASS$$n` name. Members that R8 kept and that carry no line information (JNI `native` methods) are not
 * listed at all, so a missing native member cannot be told apart from a kept one here; `scripts/check-apk.sh` proves
 * those against the dex.
 */
class R8Mapping private constructor(
    private val classes: Map<String, ClassMapping>,
) {
    /** One block of the mapping. [members] holds only the class's own members (inlined frames are skipped). */
    data class ClassMapping(
        val original: String,
        val obfuscated: String,
        val members: List<Member>,
    ) {
        val isRemoved: Boolean get() = obfuscated.startsWith(REMOVED_PREFIX)
        val isRenamed: Boolean get() = obfuscated != original

        fun member(name: String): List<Member> = members.filter { it.original == name }
    }

    data class Member(
        val original: String,
        val obfuscated: String,
        val isMethod: Boolean,
        /** The parameter list as written in the mapping, `""` for fields. */
        val params: String,
    ) {
        val isRenamed: Boolean get() = obfuscated != original
    }

    operator fun get(className: String): ClassMapping? = classes[className]

    fun classNames(): Set<String> = classes.keys

    companion object {
        const val REMOVED_PREFIX = "R8\$\$REMOVED\$\$CLASS\$\$"

        fun parse(text: String): R8Mapping {
            val out = LinkedHashMap<String, ClassMapping>()
            var original: String? = null
            var obfuscated = ""
            var members = ArrayList<Member>()

            fun flush() {
                original?.let { out[it] = ClassMapping(it, obfuscated, members) }
            }
            for (line in text.lineSequence()) {
                if (line.isBlank() || line.startsWith("#")) continue
                if (!line[0].isWhitespace()) {
                    flush()
                    val arrow = line.indexOf(" -> ")
                    if (arrow < 0 || !line.endsWith(":")) {
                        original = null
                        continue
                    }
                    original = line.substring(0, arrow)
                    obfuscated = line.substring(arrow + 4, line.length - 1)
                    members = ArrayList()
                } else if (original != null && line.startsWith("    ") && line[4] != ' ' && line[4] != '#') {
                    parseMember(line.trim())?.let { members.add(it) }
                }
            }
            flush()
            return R8Mapping(out)
        }

        private fun parseMember(line: String): Member? {
            val arrow = line.lastIndexOf(" -> ")
            if (arrow < 0) return null
            val obf = line.substring(arrow + 4)
            // Drop the leading `a:b:` obfuscated line range and the trailing `:c:d` source line range.
            var left = line.substring(0, arrow)
            left = left.replace(Regex("""^\d+:\d+:"""), "")
            val paren = left.indexOf('(')
            if (paren < 0) {
                val name = left.substringAfterLast(' ')
                // A field: `type name`. A dotted name never happens for fields of the block's own class.
                return Member(name, obf, isMethod = false, params = "")
            }
            val head = left.substring(0, paren)
            val name = head.substringAfterLast(' ')
            // `void pkg.Other.<init>(...)` is a frame inlined from another class, not a member of this block.
            if (name.contains('.')) return null
            val close = left.indexOf(')', paren)
            return Member(name, obf, isMethod = true, params = left.substring(paren + 1, close))
        }
    }
}

/** What must survive R8 unrenamed: a class and the members that are reached by name from outside the dex. */
data class KeepRequirement(
    val className: String,
    /** Why it is required (the manifest tag, the keep rule), printed in the failure. */
    val reason: String,
    val methods: Set<String> = emptySet(),
)

/** The pure checks behind [CheckR8KeepsTask]; each returns human-readable problems, empty when fine. */
object R8Keeps {
    /**
     * A required class must be in the mapping, not removed and not renamed; a listed method that appears in the
     * mapping must keep its name. (A listed method that is absent is accepted only for classes with no line information,
     * which is how the `native` members of a kept class look; the dex check in `check-apk.sh` covers those.)
     */
    fun check(
        mapping: R8Mapping,
        requirements: Collection<KeepRequirement>,
    ): List<String> {
        val problems = ArrayList<String>()
        for (req in requirements) {
            val cls = mapping[req.className]
            when {
                cls == null -> {
                    problems += "${req.className} (${req.reason}) is absent from mapping.txt: stripped by R8"
                    continue
                }

                cls.isRemoved -> {
                    problems += "${req.className} (${req.reason}) was removed by R8"
                    continue
                }

                cls.isRenamed -> {
                    problems += "${req.className} (${req.reason}) was renamed to ${cls.obfuscated}: add a keep rule"
                    continue
                }
            }
            for (method in req.methods) {
                val found = cls.member(method).filter { it.isMethod }
                val renamed = found.firstOrNull { it.isRenamed }
                if (renamed != null) {
                    problems += "${req.className}.$method (${req.reason}) was renamed to ${renamed.obfuscated}"
                }
            }
        }
        return problems
    }

    /**
     * Every `@Serializable` model class under [packagePrefix] that has a `$$serializer` block in the mapping and is
     * itself still in the dex must keep that serializer class (not removed) and the reflective entry points
     * kotlinx.serialization looks up by name: the `Companion` field of the model and `serializer()` on its companion.
     */
    fun checkSerializers(
        mapping: R8Mapping,
        packagePrefix: String,
    ): List<String> {
        val problems = ArrayList<String>()
        val suffix = "\$\$serializer"
        for (name in mapping.classNames().sorted()) {
            if (!name.startsWith(packagePrefix) || !name.endsWith(suffix)) continue
            val model = name.removeSuffix(suffix)
            val modelCls = mapping[model] ?: continue
            if (modelCls.isRemoved) continue
            val ser = mapping[name]!!
            if (ser.isRemoved) {
                problems += "$model lost its \$serializer class (R8 removed $name)"
                continue
            }
            val companionField = modelCls.members.firstOrNull { !it.isMethod && it.original == "Companion" }
            if (companionField != null && companionField.isRenamed) {
                problems += "$model.Companion was renamed to ${companionField.obfuscated}"
            }
            val companion = mapping["$model\$Companion"]
            if (companion != null && !companion.isRemoved) {
                val s = companion.member("serializer").filter { it.isMethod && it.params.isEmpty() }
                if (s.any { it.isRenamed }) problems += "$model\$Companion.serializer() was renamed"
            }
        }
        return problems
    }
}
