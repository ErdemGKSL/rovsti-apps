package dev.rosty.messages.inbox

import androidx.compose.runtime.Immutable
import dev.rosty.core.getOrNull
import dev.rosty.core.model.chat.ChatRecency
import dev.rosty.core.model.chat.GlobalSearchRequest
import dev.rosty.core.model.chat.SearchCandidate
import dev.rosty.core.model.chat.SearchPrepareRequest
import dev.rosty.core.model.messages.SmsMessagesPayload
import dev.rosty.core.ops.ChatOps
import dev.rosty.messages.MessagesRoute
import dev.rosty.messages.wa.WaChats
import dev.rosty.platform.sms.SmsRepository
import kotlinx.collections.immutable.ImmutableList
import kotlinx.collections.immutable.toImmutableList

/** One message that matches the inbox search; a tap opens its conversation on it. */
@Immutable
data class SearchHitUi(
    val key: String,
    val title: String,
    val avatar: RowAvatar,
    val time: String,
    val snippet: String,
    /** The match inside [snippet], UTF-16 offsets. */
    val highlightStart: Int,
    val highlightEnd: Int,
    val route: MessagesRoute,
)

/** The Messages section under the matching chats (M7 global search). */
@Immutable
data class MessagesSectionUi(
    val hits: ImmutableList<SearchHitUi>,
    /** At least this many matched (Rust stops at 200). */
    val count: Int,
    /** Only the recent WhatsApp chats were read. */
    val partial: Boolean,
    /** SMS could not be read (no permission): the section says so. */
    val smsMissing: Boolean,
    /** E6-WA R7: "Search on the gateway" is offered (WhatsApp is linked and it was not asked yet). */
    val gatewayOffered: Boolean = false,
    /** E6-WA R7: the gateway is being searched. */
    val gatewayLoading: Boolean = false,
)

/**
 * The message search of the inbox (E6.2, M7): SMS bodies from the provider (`LIKE` pattern from
 * `global_search.prepare`), WhatsApp messages of the recent chats from [WaChats.searchCandidates], ranked and cut by
 * `global_search.search`. All words come from `strings.xml`; Rust's English summary is not shown.
 */
class GlobalSearch(
    private val chat: ChatOps,
    private val sms: SmsRepository,
    private val wa: WaChats,
    private val time: RowTime,
    private val now: () -> Long,
) {
    /** The section for [query] over the inbox [rows], or null while the query is too short to search. */
    suspend fun run(
        query: String,
        rows: List<InboxRowUi>,
        smsReadable: Boolean,
    ): MessagesSectionUi? {
        val q = query.trim()
        val chats = rows.mapNotNull { r -> r.waChat?.let { ChatRecency("wa:$it", r.atMs) } }
        val prepared = chat.searchPrepare(SearchPrepareRequest(q, chats)).getOrNull() ?: return null
        if (!prepared.searchable) return null
        val bySms = HashMap<Long, InboxRowUi>()
        val byWa = HashMap<String, InboxRowUi>()
        for (r in rows) {
            r.smsThread?.let { bySms[it] = r }
            r.waChat?.let { byWa[it] = r }
        }
        val candidates = ArrayList<SearchCandidate>()
        if (smsReadable) candidates += smsCandidates(sms.search(prepared.like), bySms)
        val waRecent = prepared.recent.filter { it.startsWith("wa:") }.map { it.removePrefix("wa:") }
        // E6-WA R7: the search index covers every chat; while older rows are indexed, the recent chats are scanned.
        val indexed = wa.searchIndexed(q)
        val waFound = indexed ?: wa.searchCandidates(waRecent)
        // A chat is called what its inbox row is called (the name-order rule, applied once).
        if (waFound != null) {
            candidates +=
                waFound.map { c -> byWa[c.chatKey.removePrefix("wa:")]?.let { c.copy(chatTitle = it.title) } ?: c }
        }
        val partial = indexed == null && waFound != null && chats.size > waRecent.size
        val hits = rank(q, partial, candidates, bySms, byWa) ?: return null
        return MessagesSectionUi(
            hits.toImmutableList(),
            hits.size,
            partial,
            smsMissing = !smsReadable,
            gatewayOffered = waFound != null,
        )
    }

    /**
     * E6-WA R7: [section] with the gateway's hits for [query] added (the ones this phone does not show already);
     * the section as it was, without the offer, when the gateway could not be searched.
     */
    suspend fun gateway(
        query: String,
        rows: List<InboxRowUi>,
        section: MessagesSectionUi,
    ): MessagesSectionUi {
        val q = query.trim()
        val byWa = HashMap<String, InboxRowUi>()
        for (r in rows) r.waChat?.let { byWa[it] = r }
        val found =
            wa.searchGateway(q)?.map { c -> byWa[c.chatKey.removePrefix("wa:")]?.let { c.copy(chatTitle = it.title) } ?: c }
        val extra = found?.let { rank(q, false, it, emptyMap(), byWa) }.orEmpty()
        val known = section.hits.mapTo(HashSet()) { it.key }
        val hits = section.hits + extra.filter { it.key !in known }
        return section.copy(
            hits = hits.toImmutableList(),
            count = hits.size,
            gatewayOffered = false,
            gatewayLoading = false,
        )
    }

    private suspend fun rank(
        q: String,
        partial: Boolean,
        candidates: List<SearchCandidate>,
        bySms: Map<Long, InboxRowUi>,
        byWa: Map<String, InboxRowUi>,
    ): List<SearchHitUi>? {
        val answer = chat.globalSearch(GlobalSearchRequest(q, partial, candidates)).getOrNull() ?: return null
        val at = now()
        return answer.hits.map { hit ->
                val row =
                    if (hit.chatKey.startsWith("wa:")) {
                        byWa[hit.chatKey.removePrefix("wa:")]
                    } else {
                        hit.chatKey
                            .removePrefix("sms:")
                            .toLongOrNull()
                            ?.let(bySms::get)
                    }
                SearchHitUi(
                    key = "${hit.chatKey}/${hit.messageId}",
                    title = hit.chatTitle,
                    avatar = row?.avatar ?: RowAvatar(colorKey = hit.chatKey),
                    time = time.label(hit.atMs, at),
                    snippet = hit.snippet,
                    highlightStart = hit.highlight.start,
                    highlightEnd = hit.highlight.end,
                    route = routeOf(hit.chatKey, hit.messageId, hit.atMs, row),
                )
            }
    }

    private fun smsCandidates(
        page: SmsMessagesPayload,
        bySms: Map<Long, InboxRowUi>,
    ): List<SearchCandidate> =
        page.sms.map { m ->
            SearchCandidate(
                chatKey = "sms:${m.threadId}",
                chatTitle = bySms[m.threadId]?.title ?: m.address,
                messageId = "sms:${m.id}",
                text = m.body,
                atMs = m.dateMs,
            )
        }

    companion object {
        /** The conversation of a hit, told to reveal [messageId] (sent at [atMs]) once it is loaded. */
        fun routeOf(
            chatKey: String,
            messageId: String,
            atMs: Long,
            row: InboxRowUi?,
        ): MessagesRoute =
            if (chatKey.startsWith("wa:")) {
                MessagesRoute.WaThread(chatKey.removePrefix("wa:"), reveal = messageId, revealAtMs = atMs)
            } else {
                MessagesRoute.SmsThread(
                    chatKey.removePrefix("sms:").toLong(),
                    listOfNotNull(row?.smsSender),
                    reveal = messageId,
                    revealAtMs = atMs,
                )
            }
    }
}
