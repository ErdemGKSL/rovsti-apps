package dev.rosty.core.model.wa

import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.EncodeDefault.Mode.NEVER
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

// The account and history (E6-WA R7): status posts and viewers, the blocklist, privacy, my profile, expired media,
// older history, search (`rosty_wa_proto::account`), the pure ops of `rosty_core::wa_account` and the v9 store ops.

/** Who an update of mine goes to: [mode] `contacts`, `except` or `only`, with [jids] for the last two. */
@Serializable
data class Audience(
    val mode: String = CONTACTS,
    val jids: List<String> = emptyList(),
) {
    companion object {
        const val CONTACTS = "contacts"
        const val EXCEPT = "except"
        const val ONLY = "only"
    }
}

/** `wa.status_post`: a new update of mine; [kind] `text`, `image` or `video`. */
@Serializable
data class PostStatus(
    val kind: String,
    @EncodeDefault(NEVER) val text: String? = null,
    @SerialName("background_argb") @EncodeDefault(NEVER) val backgroundArgb: Long? = null,
    @EncodeDefault(NEVER) val font: Int? = null,
    @SerialName("media_b64") @EncodeDefault(NEVER) val mediaB64: String? = null,
    @EncodeDefault(NEVER) val mime: String? = null,
    @EncodeDefault(NEVER) val seconds: Int? = null,
    @SerialName("thumbnail_b64") @EncodeDefault(NEVER) val thumbnailB64: String? = null,
    val audience: Audience = Audience(),
)

@Serializable
data class StatusPosted(
    val id: String,
    @SerialName("timestamp_ms") val timestampMs: Long,
    val recipients: Int,
)

@Serializable
data class StatusViewer(
    val jid: String,
    @SerialName("jid_alt") @EncodeDefault(NEVER) val jidAlt: String? = null,
    @SerialName("viewed_ms") val viewedMs: Long,
)

@Serializable
data class StatusViewersAnswer(
    val viewers: List<StatusViewer> = emptyList(),
)

/** `wa.status_reply`: [text] to the author of update [id], in their chat. */
@Serializable
data class StatusReply(
    val id: String,
    val text: String,
)

@Serializable
data class BlockedContact(
    val jid: String,
    @SerialName("jid_alt") @EncodeDefault(NEVER) val jidAlt: String? = null,
    @SerialName("blocked_ms") @EncodeDefault(NEVER) val blockedMs: Long? = null,
)

@Serializable
data class BlocklistAnswer(
    val blocked: List<BlockedContact> = emptyList(),
)

@Serializable
data class SetBlocked(
    val jid: String,
    val block: Boolean,
)

/** One privacy setting in WhatsApp's words (`last`, `online`, `profile`, `status`, `groupadd`, `readreceipts`). */
@Serializable
data class PrivacyEntry(
    val category: String,
    val value: String,
)

@Serializable
data class PrivacySettings(
    val settings: List<PrivacyEntry> = emptyList(),
)

/** `wa.profile_set`: [type] `name` ([name]), `about` ([about]) or `picture` ([jpegB64]; none removes it). */
@Serializable
data class ProfileChange(
    val type: String,
    @EncodeDefault(NEVER) val name: String? = null,
    @EncodeDefault(NEVER) val about: String? = null,
    @SerialName("jpeg_b64") @EncodeDefault(NEVER) val jpegB64: String? = null,
)

@Serializable
data class ReuploadBody(
    val chat: String,
    @SerialName("message_id") val messageId: String,
)

/** What a re-upload came to: `ok`, `not_found`, `failed`, `timeout` (or a newer word). */
@Serializable
data class MediaReuploaded(
    val state: String,
)

@Serializable
data class HistoryAskBody(
    val jid: String,
    val count: Int = 50,
)

/** `asked` or `no_anchor`. */
@Serializable
data class HistoryAsked(
    val state: String,
)

/** A hit's text around its first match; [ranges] in UTF-16 units of [text]. */
@Serializable
data class Snippet(
    val text: String,
    val ranges: List<List<Int>> = emptyList(),
)

@Serializable
data class GatewaySearchBody(
    val q: String,
    @EncodeDefault(NEVER) val chat: String? = null,
    @SerialName("before_ms") @EncodeDefault(NEVER) val beforeMs: Long? = null,
    @EncodeDefault(NEVER) val limit: Int? = null,
)

@Serializable
data class GatewayHit(
    val chat: String,
    val id: String,
    val ts: Long,
    @SerialName("from_me") val fromMe: Boolean = false,
    @EncodeDefault(NEVER) val sender: String? = null,
    val snippet: Snippet,
)

@Serializable
data class GatewayHits(
    val hits: List<GatewayHit> = emptyList(),
    val more: Boolean = false,
)

// ---- pure ops

@Serializable
data class PrivacyPageRequest(
    val settings: List<PrivacyEntry> = emptyList(),
)

/** One row of the privacy page: [value] null when unknown; [locked] cannot be changed from here. */
@Serializable
data class PrivacyRow(
    val category: String,
    @EncodeDefault(NEVER) val value: String? = null,
    val choices: List<String> = emptyList(),
    val locked: Boolean = false,
)

@Serializable
data class PrivacyPage(
    val rows: List<PrivacyRow> = emptyList(),
    @SerialName("sees_last_seen") val seesLastSeen: Boolean = true,
    @SerialName("sees_online") val seesOnline: Boolean = true,
)

@Serializable
data class VisibleItem(
    val author: String,
    @SerialName("author_alt") @EncodeDefault(NEVER) val authorAlt: String? = null,
    @SerialName("from_me") @EncodeDefault(NEVER) val fromMe: Boolean = false,
    @SerialName("timestamp_ms") val timestampMs: Long,
)

@Serializable
data class StatusVisibleRequest(
    val items: List<VisibleItem>,
    val blocked: List<BlockedContact> = emptyList(),
    @SerialName("now_ms") val nowMs: Long,
)

@Serializable
data class StatusVisibleAnswer(
    val shown: List<Boolean> = emptyList(),
)

/** The older-history cursor (`rosty_core::wa_account::history::Cursor`). */
@Serializable
data class HistoryCursor(
    @SerialName("store_done") val storeDone: Boolean = false,
    @SerialName("gateway_done") val gatewayDone: Boolean = false,
    @SerialName("phone_start") val phoneStart: Boolean = false,
    @SerialName("asked_ms") @EncodeDefault(NEVER) val askedMs: Long? = null,
    val silent: Boolean = false,
)

/**
 * An event of the cursor, tagged by [type]: `store_page`/`gateway_page` ([count], [limit]), `asked`/`tick`
 * ([nowMs]), `no_anchor`, `answered` ([older]), `retry`, `newer`.
 */
@Serializable
data class HistoryEvent(
    val type: String,
    @EncodeDefault(NEVER) val count: Int? = null,
    @EncodeDefault(NEVER) val limit: Int? = null,
    @SerialName("now_ms") @EncodeDefault(NEVER) val nowMs: Long? = null,
    @EncodeDefault(NEVER) val older: Int? = null,
)

@Serializable
data class HistoryStepRequest(
    val cursor: HistoryCursor = HistoryCursor(),
    @EncodeDefault(NEVER) val event: HistoryEvent? = null,
    val loading: Boolean = false,
)

/** [next] `store`, `gateway`, `ask_phone`, `wait` or `nothing`; [row] `none`, `loading`, `asking`, `silent`, `start`. */
@Serializable
data class HistoryStepAnswer(
    val cursor: HistoryCursor,
    val next: String,
    val row: String,
)

/** The re-upload machine of one item: [phase] `idle`, `downloading`, `asking`, `ready`, `gone`, `failed`, `timed_out`. */
@Serializable
data class MediaRetry(
    val phase: String = "idle",
    @SerialName("since_ms") @EncodeDefault(NEVER) val sinceMs: Long? = null,
    val asks: Int = 0,
)

/**
 * An event of the machine, tagged by [type]: `download`, `downloaded`, `download_failed` ([expired], [nowMs]),
 * `answered` ([answer] `ok`, `not_found`, `failed`, `timeout`), `tick` and `retry` ([nowMs]).
 */
@Serializable
data class MediaRetryEvent(
    val type: String,
    @EncodeDefault(NEVER) val expired: Boolean? = null,
    @SerialName("now_ms") @EncodeDefault(NEVER) val nowMs: Long? = null,
    @EncodeDefault(NEVER) val answer: String? = null,
)

@Serializable
data class MediaRetryStepRequest(
    val retry: MediaRetry = MediaRetry(),
    val event: MediaRetryEvent,
)

/** [effect] `none`, `ask_reupload` or `download`. */
@Serializable
data class MediaRetryStepAnswer(
    val retry: MediaRetry,
    val effect: String,
    val busy: Boolean,
    @SerialName("can_retry") val canRetry: Boolean,
)

@Serializable
data class AudienceCheckRequest(
    val audience: Audience,
)

@Serializable
data class AudienceError(
    val type: String,
    @EncodeDefault(NEVER) val jid: String? = null,
    @EncodeDefault(NEVER) val count: Int? = null,
)

@Serializable
data class AudienceCheckAnswer(
    @EncodeDefault(NEVER) val audience: Audience? = null,
    @EncodeDefault(NEVER) val error: AudienceError? = null,
)

// ---- the store (schema v9)

@Serializable
data class SearchBefore(
    val ts: Long,
    val id: String,
)

@Serializable
data class WaSyncSearchRequest(
    val handle: Long,
    val query: String,
    @EncodeDefault(NEVER) val chat: String? = null,
    @EncodeDefault(NEVER) val before: SearchBefore? = null,
    val limit: Int = 50,
)

@Serializable
data class StoreSearchHit(
    val chat: String,
    val id: String,
    val ts: Long,
    @SerialName("from_me") val fromMe: Boolean = false,
    @EncodeDefault(NEVER) val sender: String? = null,
    @SerialName("sender_name") @EncodeDefault(NEVER) val senderName: String? = null,
    val snippet: Snippet,
)

@Serializable
data class WaSyncSearchPage(
    val handle: Long,
    val hits: List<StoreSearchHit> = emptyList(),
    val more: Boolean = false,
    val indexing: Boolean = false,
)

@Serializable
data class WaSyncIndexStepRequest(
    val handle: Long,
    val batch: Int = 2000,
)

@Serializable
data class WaSyncIndexStep(
    val handle: Long,
    val indexed: Int = 0,
    val done: Boolean = false,
)

@Serializable
data class WaSyncBlockedStoreRequest(
    val handle: Long,
    val blocked: List<BlockedContact>,
)

@Serializable
data class WaSyncBlockedSetRequest(
    val handle: Long,
    val jid: String,
    @EncodeDefault(NEVER) val alt: String? = null,
    val block: Boolean,
    @SerialName("now_ms") val nowMs: Long,
)

@Serializable
data class WaSyncBlockedReadRequest(
    val handle: Long,
)

@Serializable
data class WaSyncBlocked(
    val handle: Long,
    val blocked: List<BlockedContact> = emptyList(),
)

@Serializable
data class WaSyncSettingGetRequest(
    val handle: Long,
    val key: String,
)

@Serializable
data class WaSyncSettingSetRequest(
    val handle: Long,
    val key: String,
    @EncodeDefault(NEVER) val value: String? = null,
)

@Serializable
data class WaSyncSetting(
    val handle: Long,
    val key: String,
    @EncodeDefault(NEVER) val value: String? = null,
)

@Serializable
data class WaSyncHistoryReadRequest(
    val handle: Long,
    val chat: String,
)

@Serializable
data class WaSyncHistoryAskedRequest(
    val handle: Long,
    val chat: String,
    @SerialName("now_ms") val nowMs: Long,
)

@Serializable
data class WaSyncHistoryRead(
    val handle: Long,
    @SerialName("gateway_done") val gatewayDone: Boolean = false,
    @SerialName("phone_start") val phoneStart: Boolean = false,
    @SerialName("ask_ms") @EncodeDefault(NEVER) val askMs: Long? = null,
)

/** The keys `wa_sync.setting_*` keep. */
object WaSettingKeys {
    const val AUDIENCE = "status_audience"
    const val PRIVACY = "privacy"
}
