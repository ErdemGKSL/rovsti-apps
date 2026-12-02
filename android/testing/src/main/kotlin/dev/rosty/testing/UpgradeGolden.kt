package dev.rosty.testing

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue

/**
 * E8.4: what an in-place update from the GPUI build must keep. The golden file `upgrade/<app>.json` is generated once
 * and is now frozen: it was generated before E8.6 deleted the GPUI apps and `crates/rosty_android`, so it is never
 * regenerated (`scripts/gen-upgrade-golden.py` needs the deleted sources). Its inputs live on in
 * `platform/src/test/resources/gpui-frozen/`.
 *
 * Originally:
 * from the GPUI side by `scripts/gen-upgrade-golden.py` (gpuiforge.json application id, the ejected host manifest's
 * components, the SharedPreferences and notification channel names the GPUI host and bridge used) plus the hand-written
 * keys that name every deliberate change (`droppedPrefs`, `droppedChannels`, `renamed`, `droppedComponents`).
 *
 * The check is shared by the four `UpgradeIdentityTest`s: Android replaces an installed app only when the application
 * id (and the signer) match, and the update keeps user data, runtime permissions, roles, and per-channel notification
 * settings only when the names below survive.
 */
class UpgradeGolden private constructor(
    private val root: JsonObject,
) {
    val app: String get() = root.str("app")
    val applicationId: String get() = root.str("applicationId")
    val dataFiles: List<String> get() = root.strings("dataFiles")
    val roleComponents: List<String> get() = root.strings("roleComponents")
    val providers: List<String> get() = root.strings("providers")
    val prefs: List<String> get() = root.strings("prefs")
    val channels: Map<String, Int> get() =
        root.arr("channels").associate {
            it.jsonObject.str("id") to
                it.jsonObject
                    .getValue("importance")
                    .jsonPrimitive.int
        }

    /** One GPUI component: kind, fully qualified name, exported flag and authorities (providers). */
    data class Component(
        val kind: String,
        val name: String,
        val exported: Boolean,
        val authorities: String?,
    )

    val components: List<Component> by lazy {
        root.arr("components").map {
            val o = it.jsonObject
            Component(
                kind = o.str("kind"),
                name = o.str("name"),
                exported = o.getValue("exported").jsonPrimitive.boolean,
                authorities = o["authorities"]?.jsonPrimitive?.content,
            )
        }
    }

    /** GPUI name to its replacement, for a component moved on purpose; the value is a "<new name>: <why>" string. */
    val renamed: Map<String, String> get() = root.map("renamed")
    val droppedComponents: Map<String, String> get() = root.map("droppedComponents")
    val droppedPrefs: Map<String, String> get() = root.map("droppedPrefs")
    val droppedChannels: Map<String, String> get() = root.map("droppedChannels")

    /**
     * Asserts the new app keeps every identity the GPUI one had: [manifest] is the merged release manifest, [prefs] the
     * set of SharedPreferences names the platform layer opens, [channels] the channel id to importance table.
     */
    fun assertKept(
        manifest: MergedManifest,
        prefs: Set<String>,
        channels: Map<String, Int>,
    ) {
        assertEquals(
            "applicationId: Android updates in place only for the same id",
            applicationId,
            manifest.packageName,
        )
        for (gpui in components) {
            val target = renamed[gpui.name]?.substringBefore(':')?.trim() ?: gpui.name
            if (gpui.name in droppedComponents) {
                assertTrue(
                    "${gpui.name} is dropped on purpose: say why",
                    droppedComponents.getValue(gpui.name).isNotBlank(),
                )
                continue
            }
            val now = manifest.components.singleOrNull { it.name == target }
            assertTrue("${gpui.kind} ${gpui.name} of the GPUI build is gone (kept as $target?)", now != null)
            assertEquals("kind of $target", gpui.kind, now!!.kind)
            assertEquals("exported of $target", gpui.exported, now.exported ?: false)
            gpui.authorities?.let { assertEquals("authorities of $target", it, now.authorities) }
        }
        for (name in this.prefs) {
            assertTrue(
                "SharedPreferences '$name' of the GPUI build is neither kept nor dropped with a reason",
                name in prefs || droppedPrefs[name].orEmpty().isNotBlank(),
            )
        }
        for ((id, importance) in this.channels) {
            if (id in droppedChannels) continue
            assertEquals("importance of channel '$id' (a change loses the user's settings)", importance, channels[id])
        }
        for (authority in providers) {
            assertTrue(
                "provider authority $authority",
                manifest.components.any {
                    it.kind == "provider" &&
                        it.authorities == authority
                },
            )
        }
        for (name in roleComponents) {
            val c = manifest.components.singleOrNull { it.name == name }
            assertTrue("role component $name is missing", c != null)
            assertEquals("role component $name must stay exported", true, c!!.exported)
        }
    }

    private fun JsonObject.str(key: String) = getValue(key).jsonPrimitive.content

    private fun JsonObject.arr(key: String) = getValue(key).jsonArray

    private fun JsonObject.strings(key: String) = this[key]?.jsonArray?.map { it.jsonPrimitive.content }.orEmpty()

    private fun JsonObject.map(key: String): Map<String, String> =
        (this[key] as? JsonObject)?.mapValues { it.value.jsonPrimitive.content }.orEmpty()

    companion object {
        /** Loads `/upgrade/<app>.json` from the test resources. */
        fun load(
            owner: Class<*>,
            app: String,
        ): UpgradeGolden {
            val text =
                checkNotNull(owner.getResourceAsStream("/upgrade/$app.json")) {
                    "missing upgrade/$app.json"
                }.reader().readText()
            return UpgradeGolden(Json.parseToJsonElement(text).jsonObject)
        }
    }
}
