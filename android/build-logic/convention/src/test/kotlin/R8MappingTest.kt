import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class R8MappingTest {
    private val sample =
        """
        # compiler: R8
        dev.rosty.core.RustNative -> dev.rosty.core.RustNative:
        # {"id":"sourceFile","fileName":"RustNative.kt"}
            0:3:void <init>():10:10 -> <init>
            1:6:void load():17:17 -> load
        dev.rosty.core.RustEvents -> dev.rosty.core.RustEvents:
            kotlinx.coroutines.flow.MutableSharedFlow flow -> f
              # {"id":"com.android.tools.r8.residualsignature","signature":"Ley4;"}
            7:10:void onEvent(java.lang.String,byte[]):39:39 -> onEvent
            30:32:void dev.rosty.core.RustEvent${'$'}Message.<init>(java.lang.String,byte[]):11:11 -> onEvent
        dev.rosty.core.RustHandle -> zj4:
            long id -> f
        dev.rosty.core.model.A -> j2:
            dev.rosty.core.model.A${'$'}Companion Companion -> Companion
            java.lang.String key -> a
        dev.rosty.core.model.A${'$'}${'$'}serializer -> h2:
            0:61:dev.rosty.core.model.A deserialize(kotlinx.serialization.encoding.Decoder):150:150 -> b
        dev.rosty.core.model.A${'$'}Companion -> i2:
            0:2:kotlinx.serialization.KSerializer serializer():150:150 -> serializer
        dev.rosty.core.Gone -> R8${'$'}${'$'}REMOVED${'$'}${'$'}CLASS${'$'}${'$'}7:
        """.trimIndent()

    private val mapping = R8Mapping.parse(sample)

    @Test
    fun keptClassIsNotRenamed() {
        val c = mapping["dev.rosty.core.RustNative"]!!
        assertFalse(c.isRenamed)
        assertEquals(listOf("<init>", "load"), c.members.map { it.original })
    }

    @Test
    fun renamedAndRemovedClasses() {
        assertTrue(mapping["dev.rosty.core.RustHandle"]!!.isRenamed)
        assertTrue(mapping["dev.rosty.core.Gone"]!!.isRemoved)
    }

    @Test
    fun inlinedFramesAndSignatureCommentsAreNotMembers() {
        val c = mapping["dev.rosty.core.RustEvents"]!!
        assertEquals(listOf("flow", "onEvent"), c.members.map { it.original })
    }

    @Test
    fun innerClassDollarNamesParse() {
        assertNotNull(mapping["dev.rosty.core.model.A\$\$serializer"])
        assertEquals("i2", mapping["dev.rosty.core.model.A\$Companion"]!!.obfuscated)
    }

    @Test
    fun keptClassesPass() {
        val reqs =
            listOf(
                KeepRequirement("dev.rosty.core.RustNative", "jni"),
                KeepRequirement("dev.rosty.core.RustEvents", "jni", setOf("onEvent")),
            )
        assertEquals(emptyList<String>(), R8Keeps.check(mapping, reqs))
    }

    @Test
    fun renamedClassNamesTheClass() {
        val p = R8Keeps.check(mapping, listOf(KeepRequirement("dev.rosty.core.RustHandle", "worker")))
        assertEquals(1, p.size)
        assertTrue(p[0], "dev.rosty.core.RustHandle" in p[0] && "zj4" in p[0])
    }

    @Test
    fun removedAndAbsentClassesFail() {
        val p =
            R8Keeps.check(
                mapping,
                listOf(KeepRequirement("dev.rosty.core.Gone", "x"), KeepRequirement("dev.rosty.Missing", "y")),
            )
        assertEquals(2, p.size)
        assertTrue("removed" in p[0])
        assertTrue("absent" in p[1])
    }

    @Test
    fun renamedMemberFails() {
        val text =
            """
            dev.rosty.core.RustEvents -> dev.rosty.core.RustEvents:
                7:10:void onEvent(java.lang.String,byte[]):39:39 -> a
            """.trimIndent()
        val p =
            R8Keeps.check(
                R8Mapping.parse(text),
                listOf(KeepRequirement("dev.rosty.core.RustEvents", "jni", setOf("onEvent"))),
            )
        assertEquals(1, p.size)
        assertTrue("onEvent" in p[0] && "renamed to a" in p[0])
    }

    @Test
    fun serializersPassWhenIntact() {
        assertEquals(emptyList<String>(), R8Keeps.checkSerializers(mapping, "dev.rosty.core.model."))
    }

    @Test
    fun lostSerializerAndCompanionFail() {
        val text =
            """
            dev.rosty.core.model.B -> j2:
                dev.rosty.core.model.B${'$'}Companion Companion -> a
            dev.rosty.core.model.B${'$'}${'$'}serializer -> h2:
            dev.rosty.core.model.B${'$'}Companion -> i2:
                0:2:kotlinx.serialization.KSerializer serializer():150:150 -> a
            dev.rosty.core.model.C -> k2:
            dev.rosty.core.model.C${'$'}${'$'}serializer -> R8${'$'}${'$'}REMOVED${'$'}${'$'}CLASS${'$'}${'$'}1:
            dev.rosty.core.model.D -> R8${'$'}${'$'}REMOVED${'$'}${'$'}CLASS${'$'}${'$'}2:
            dev.rosty.core.model.D${'$'}${'$'}serializer -> R8${'$'}${'$'}REMOVED${'$'}${'$'}CLASS${'$'}${'$'}3:
            """.trimIndent()
        val p = R8Keeps.checkSerializers(R8Mapping.parse(text), "dev.rosty.core.model.")
        assertEquals(3, p.size)
        assertTrue(p.any { "B.Companion was renamed" in it })
        assertTrue(p.any { "serializer() was renamed" in it })
        assertTrue(p.any { "C lost" in it })
    }
}
