import org.w3c.dom.Element
import org.xml.sax.InputSource
import java.io.StringReader
import javax.xml.parsers.DocumentBuilderFactory

/** Class names a merged `AndroidManifest.xml` points at; the system creates them by name (ORIGINAL). */
object ManifestClasses {
    private const val ANDROID_NS = "http://schemas.android.com/apk/res/android"
    private val COMPONENTS = setOf("application", "activity", "service", "receiver", "provider")

    /** A class reference and the manifest tag it came from. */
    data class Ref(
        val className: String,
        val tag: String,
    )

    fun parse(xml: String): List<Ref> {
        val factory = DocumentBuilderFactory.newInstance().apply { isNamespaceAware = true }
        val doc = factory.newDocumentBuilder().parse(InputSource(StringReader(xml)))
        val root = doc.documentElement
        val pkg = root.getAttribute("package")
        val out = LinkedHashMap<String, Ref>()
        val all = doc.getElementsByTagName("*")
        for (i in 0 until all.length) {
            val el = all.item(i) as Element
            val tag = el.tagName
            val raw = el.getAttributeNS(ANDROID_NS, "name")
            if (tag == "activity-alias") {
                // The alias name is only a manifest label; the class that must survive is its target.
                val target = el.getAttributeNS(ANDROID_NS, "targetActivity")
                if (target.isNotEmpty()) {
                    val full = qualify(target, pkg)
                    out.putIfAbsent(full, Ref(full, "activity-alias target"))
                }
                continue
            }
            if (raw.isEmpty()) continue
            if (tag in COMPONENTS) {
                val full = qualify(raw, pkg)
                out.putIfAbsent(full, Ref(full, tag))
            } else if (tag == "meta-data" && looksLikeClass(raw)) {
                out.putIfAbsent(raw, Ref(raw, "meta-data"))
            }
        }
        return out.values.toList()
    }

    /** `.Foo` and `Foo` are relative to the package; a dotted name is already fully qualified. */
    private fun qualify(
        name: String,
        pkg: String,
    ): String =
        when {
            name.startsWith(".") -> pkg + name
            !name.contains('.') && pkg.isNotEmpty() -> "$pkg.$name"
            else -> name
        }

    /** `androidx.startup`-style meta-data names a class when its last segment starts with a capital letter. */
    private fun looksLikeClass(name: String): Boolean {
        val last = name.substringAfterLast('.')
        return name.contains('.') && last.firstOrNull()?.isUpperCase() == true
    }
}
