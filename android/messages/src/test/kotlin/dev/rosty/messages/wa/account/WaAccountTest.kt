package dev.rosty.messages.wa.account

import dev.rosty.core.FakeRustCore
import dev.rosty.core.Outcome
import dev.rosty.core.RustError
import dev.rosty.core.model.wa.Audience
import dev.rosty.core.model.wa.BlockedContact
import dev.rosty.core.model.wa.PostStatus
import dev.rosty.core.model.wa.StatusAuthor
import dev.rosty.core.model.wa.StatusItem
import dev.rosty.core.model.wa.StatusList
import dev.rosty.core.model.wa.StatusPosted
import dev.rosty.core.ops.NativeWaOps
import dev.rosty.messages.wa.FakeWaRemote
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** E6-WA R7: the blocklist kept on the phone, the feed without blocked people, and posting to my audience. */
class WaAccountTest {
    private class MemoryStore : AccountStore {
        val list = mutableListOf<BlockedContact>()
        val settings = mutableMapOf<String, String>()

        override suspend fun blocked() = list.toList()

        override suspend fun keepBlocked(list: List<BlockedContact>) {
            this.list.clear()
            this.list += list
        }

        override suspend fun setBlocked(
            jid: String,
            alt: String?,
            block: Boolean,
            nowMs: Long,
        ) {
            list.removeAll { it.jid == jid }
            if (block) list += BlockedContact(jid, alt)
        }

        override suspend fun setting(key: String) = settings[key]

        override suspend fun keepSetting(
            key: String,
            value: String?,
        ) {
            if (value == null) settings.remove(key) else settings[key] = value
        }
    }

    private class Remote : FakeWaRemote() {
        var blockOk = true
        val posted = mutableListOf<PostStatus>()

        override suspend fun setBlocked(
            jid: String,
            block: Boolean,
        ): Outcome<Unit> = if (blockOk) Outcome.Ok(Unit) else Outcome.Err(RustError.Unsupported("offline"))

        override suspend fun postStatus(req: PostStatus): Outcome<StatusPosted> {
            posted += req
            return Outcome.Ok(StatusPosted("s1", 1, 2))
        }
    }

    private val store = MemoryStore()
    private val remote = Remote()
    private val core = FakeRustCore()
    private val account = WaAccount(remote, store, NativeWaOps(core)) { 5L }

    @Test fun aBlockIsKeptOnlyWhenWhatsAppTookIt() =
        runBlocking {
            assertTrue(account.setBlocked(BEN, null, block = true))
            assertTrue(account.isBlocked(BEN))
            remote.blockOk = false
            assertFalse(account.setBlocked(BEN, null, block = false))
            assertTrue(account.isBlocked(BEN))
        }

    @Test fun aLidOnlyPersonIsFoundThroughTheOtherId() =
        runBlocking {
            store.list += BlockedContact(BEN, CEM_LID)
            assertTrue(account.isBlocked(CEM_LID))
            assertTrue(account.isBlocked("100000000099@s.whatsapp.net", alt = BEN))
            assertFalse(account.isBlocked(ADA))
        }

    private fun item(
        id: String,
        author: String,
    ) = StatusItem(id, author, timestampMs = 1)

    @Test fun theFeedLeavesOutWhatRustSaysIsHidden() =
        runBlocking {
            store.list += BlockedContact(BEN)
            var asked: JsonElement? = null
            core.on("wa.status_visible") { req ->
                asked = req
                // Ada's two shown, Ben's hidden.
                Outcome.Ok(buildJsonObject { put("shown", JsonArray(listOf(true, true, false).map(::JsonPrimitive))) })
            }
            val list =
                StatusList(
                    authors =
                        listOf(
                            StatusAuthor(ADA, items = listOf(item("a1", ADA), item("a2", ADA))),
                            StatusAuthor(BEN, items = listOf(item("b1", BEN))),
                        ),
                )

            val shown = account.visible(list)

            assertEquals(listOf(ADA), shown.authors.map { it.author })
            assertEquals(
                listOf("a1", "a2"),
                shown.authors
                    .single()
                    .items
                    .map { it.id },
            )
            val blocked = asked?.jsonObject?.get("blocked")?.jsonArray
            assertEquals(
                BEN,
                blocked
                    ?.single()
                    ?.jsonObject
                    ?.get("jid")
                    ?.jsonPrimitive
                    ?.content,
            )
        }

    @Test fun nobodyBlockedAsksRustNothing() =
        runBlocking {
            val list = StatusList(authors = listOf(StatusAuthor(ADA, items = listOf(item("a1", ADA)))))
            assertEquals(list, account.visible(list))
        }

    @Test fun anUpdateGoesToTheAudienceLastChosen() =
        runBlocking {
            store.settings["status_audience"] =
                Json.encodeToString(Audience.serializer(), Audience("only", listOf(ADA)))
            assertEquals("s1", account.post(PostStatus("text", text = "Merhaba")))
            assertEquals(
                "only",
                remote.posted
                    .single()
                    .audience.mode,
            )
            assertEquals(
                listOf(ADA),
                remote.posted
                    .single()
                    .audience.jids,
            )
        }

    @Test fun withoutAStoredAudienceMyContactsSeeIt() =
        runBlocking {
            account.post(PostStatus("text", text = "Merhaba"))
            assertEquals(Audience(), remote.posted.single().audience)
            assertNull(store.settings["status_audience"])
        }

    private companion object {
        const val ADA = "100000000081@s.whatsapp.net"
        const val BEN = "100000000082@s.whatsapp.net"
        const val CEM_LID = "100000000083@lid"
    }
}
