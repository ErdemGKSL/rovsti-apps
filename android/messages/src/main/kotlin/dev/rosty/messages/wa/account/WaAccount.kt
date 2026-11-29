package dev.rosty.messages.wa.account

import dev.rosty.core.Outcome
import dev.rosty.core.getOrNull
import dev.rosty.core.model.wa.Audience
import dev.rosty.core.model.wa.AudienceCheckRequest
import dev.rosty.core.model.wa.BlockedContact
import dev.rosty.core.model.wa.PrivacyEntry
import dev.rosty.core.model.wa.PrivacyPage
import dev.rosty.core.model.wa.PrivacyPageRequest
import dev.rosty.core.model.wa.ProfileChange
import dev.rosty.core.model.wa.WaSettingKeys
import dev.rosty.core.ops.WaOps
import dev.rosty.core.ops.WaSyncStore
import dev.rosty.messages.wa.WaRemote
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/** What the account pages keep on the phone (`wa_sync` v9): the blocklist and small settings. */
interface AccountStore {
    suspend fun blocked(): List<BlockedContact>

    suspend fun keepBlocked(list: List<BlockedContact>)

    suspend fun setBlocked(
        jid: String,
        alt: String?,
        block: Boolean,
        nowMs: Long,
    )

    suspend fun setting(key: String): String?

    suspend fun keepSetting(
        key: String,
        value: String?,
    )
}

/** [AccountStore] over the open store; nothing while WhatsApp is locked or unlinked. */
class StoreAccount(
    private val store: () -> WaSyncStore?,
) : AccountStore {
    override suspend fun blocked() = store()?.blockedRead()?.getOrNull()?.blocked.orEmpty()

    override suspend fun keepBlocked(list: List<BlockedContact>) {
        store()?.blockedStore(list)
    }

    override suspend fun setBlocked(
        jid: String,
        alt: String?,
        block: Boolean,
        nowMs: Long,
    ) {
        store()?.blockedSet(jid, alt, block, nowMs)
    }

    override suspend fun setting(key: String) = store()?.setting(key)?.getOrNull()?.value

    override suspend fun keepSetting(
        key: String,
        value: String?,
    ) {
        store()?.setSetting(key, value)
    }
}

/**
 * The account (E6-WA R7): the blocklist, privacy settings, my profile and the status audience. WhatsApp answers
 * through [remote]; the phone keeps the last answers ([store]), so a thread knows at once whether its person is
 * blocked and the privacy page opens offline. The rules (valid privacy values, reciprocity, the audience) are Rust's
 * (`wa.privacy_page`, `wa.audience_check`).
 */
class WaAccount(
    private val remote: WaRemote,
    private val store: AccountStore,
    private val ops: WaOps,
    private val now: () -> Long,
) {
    private val json = Json { ignoreUnknownKeys = true }
    private val entries = ListSerializer(PrivacyEntry.serializer())

    /** The blocklist as last stored. */
    suspend fun storedBlocked(): List<BlockedContact> = store.blocked()

    /** The blocklist WhatsApp lists now, kept; the stored one when WhatsApp cannot be asked. */
    suspend fun refreshBlocked(): List<BlockedContact>? =
        when (val got = remote.blocklist()) {
            is Outcome.Ok -> {
                store.keepBlocked(got.value)
                got.value
            }

            is Outcome.Err -> {
                null
            }
        }

    /** Whether [jid] (or [alt]) is on the stored blocklist. */
    suspend fun isBlocked(
        jid: String,
        alt: String? = null,
    ): Boolean = store.blocked().any { it.matches(jid) || (alt != null && it.matches(alt)) }

    /** Blocks or unblocks; true when WhatsApp said yes (the stored list follows). */
    suspend fun setBlocked(
        jid: String,
        alt: String?,
        block: Boolean,
    ): Boolean {
        if (remote.setBlocked(jid, block) !is Outcome.Ok) return false
        store.setBlocked(jid, alt, block, now())
        return true
    }

    /** The privacy page from what was read last (offline), or null before the first read. */
    suspend fun storedPrivacy(): PrivacyPage? {
        val text = store.setting(WaSettingKeys.PRIVACY) ?: return null
        val settings = runCatching { json.decodeFromString(entries, text) }.getOrNull() ?: return null
        return ops.privacyPage(PrivacyPageRequest(settings)).getOrNull()
    }

    /** The privacy page as WhatsApp reports it now (kept), or null when it cannot be asked. */
    suspend fun refreshPrivacy(): PrivacyPage? {
        val got = remote.privacy().getOrNull() ?: return null
        store.keepSetting(WaSettingKeys.PRIVACY, json.encodeToString(entries, got))
        return ops.privacyPage(PrivacyPageRequest(got)).getOrNull()
    }

    /** Changes one setting; the new page, or null when WhatsApp refused. */
    suspend fun setPrivacy(
        category: String,
        value: String,
    ): PrivacyPage? {
        if (remote.setPrivacy(category, value) !is Outcome.Ok) return null
        val text = store.setting(WaSettingKeys.PRIVACY)
        val old = text?.let { runCatching { json.decodeFromString(entries, it) }.getOrNull() }.orEmpty()
        val next = old.filter { it.category != category } + PrivacyEntry(category, value)
        store.keepSetting(WaSettingKeys.PRIVACY, json.encodeToString(entries, next))
        return ops.privacyPage(PrivacyPageRequest(next)).getOrNull()
    }

    /** Whether I see other people's last seen (my own "Nobody" hides everyone's). */
    suspend fun seesLastSeen(): Boolean = storedPrivacy()?.seesLastSeen ?: true

    /** Changes my name, about or picture; true when WhatsApp said yes. */
    suspend fun setProfile(change: ProfileChange): Boolean = remote.setProfile(change) is Outcome.Ok

    /** The status audience last used (WhatsApp keeps the choice the same way). */
    suspend fun audience(): Audience =
        store.setting(WaSettingKeys.AUDIENCE)?.let {
            runCatching { json.decodeFromString(Audience.serializer(), it) }.getOrNull()
        } ?: Audience()

    /** Keeps [audience] cleaned (Rust's `wa.audience_check`); null and nothing kept when it cannot be posted to. */
    suspend fun keepAudience(audience: Audience): Audience? {
        val checked = ops.audienceCheck(AudienceCheckRequest(audience)).getOrNull()?.audience ?: return null
        store.keepSetting(WaSettingKeys.AUDIENCE, json.encodeToString(Audience.serializer(), checked))
        return checked
    }

    private fun BlockedContact.matches(id: String) = same(jid, id) || same(jidAlt, id)

    private fun same(
        a: String?,
        b: String,
    ) = a != null && dev.rosty.core.model.wa.WaIds
        .same(a, b)
}
