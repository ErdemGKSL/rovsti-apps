package dev.rosty.messages

import android.content.Intent
import dev.rosty.core.model.wa.WaIds
import dev.rosty.design.chrome.TabItem
import dev.rosty.design.icons.RostyIcons
import dev.rosty.design.text.UiText
import dev.rosty.design.transition.ChromeSpec
import dev.rosty.design.transition.Tab
import dev.rosty.design.transition.TabBarMode
import dev.rosty.platform.system.Handoff
import kotlinx.collections.immutable.persistentListOf
import kotlinx.serialization.Serializable

/** Every destination of Rosty Messages (ARCH 5.4). The three tab roots come first, in the GPUI app's tab order. */
@Serializable
sealed interface MessagesRoute {
    /** The unified inbox: one row per person, SMS and WhatsApp merged (AD-MSG3). */
    @Serializable
    data object Chats : MessagesRoute

    /** The WhatsApp chats only, with the Status row. */
    @Serializable
    data object WhatsApp : MessagesRoute

    @Serializable
    data object Settings : MessagesRoute

    /** An SMS/MMS conversation. [threadId] 0 is a conversation not created yet, to [addresses]. */
    @Serializable
    data class SmsThread(
        val threadId: Long,
        val addresses: List<String> = emptyList(),
        val draft: String? = null,
        /** A message to scroll to and light up once loaded (a global search hit), and when it was sent. */
        val reveal: String? = null,
        val revealAtMs: Long? = null,
    ) : MessagesRoute

    /** A WhatsApp conversation. */
    @Serializable
    data class WaThread(
        val jid: String,
        val draft: String? = null,
        /** A message to scroll to and light up once loaded (a global search hit), and when it was sent. */
        val reveal: String? = null,
        val revealAtMs: Long? = null,
        /** A forwarded file (a content URI) to put above the composer (E6-WA R3). */
        val attach: String? = null,
        /** Files shared into the app (content URIs, one or several) for the send preview (E6-WA R3). */
        val share: List<String> = emptyList(),
    ) : MessagesRoute

    /** E6-WA R6: the info page of the WhatsApp group [jid] (members, settings, invite link). */
    @Serializable
    data class WaGroupInfo(
        val jid: String,
    ) : MessagesRoute

    /** E6-WA R7: the people I blocked on WhatsApp. */
    @Serializable
    data object WaBlocked : MessagesRoute

    /** E6-WA R7: my WhatsApp privacy settings. */
    @Serializable
    data object WaPrivacy : MessagesRoute

    /** E6-WA R7: my WhatsApp name, about and picture. */
    @Serializable
    data object WaProfile : MessagesRoute

    /** New conversation: a number or a contact, by SMS or WhatsApp. [share] carries a share-in to send. */
    @Serializable
    data class NewConversation(
        val share: SharePayload? = null,
    ) : MessagesRoute

    @Serializable
    data object WhatsAppSettings : MessagesRoute

    /** The Starred list (E6.13): WhatsApp stars (M10) and the local SMS/MMS stars (M23). */
    @Serializable
    data object Starred : MessagesRoute

    /** Settings, Spam filter: rules, allow list, blocked numbers, M47 (E6.11). */
    @Serializable
    data object SpamSettings : MessagesRoute

    /** Every scheduled message, by conversation (E6.10 overview, from the inbox). */
    @Serializable
    data object Scheduled : MessagesRoute

    /** Settings, Notifications: the switches and the muted conversations (E6.12). */
    @Serializable
    data object NotificationSettings : MessagesRoute

    /** Settings, Quick replies (M11, E6.12). */
    @Serializable
    data object QuickReplies : MessagesRoute

    /** Settings, Text size of the bubbles (M34, E6.12). */
    @Serializable
    data object TextSize : MessagesRoute

    /** Settings, Backup: encrypted export and restore (AD-MSG7, E6.12). */
    @Serializable
    data object Backup : MessagesRoute

    // The common settings pages (shell CommonSettingsPage + the licence detail).
    @Serializable
    data object Appearance : MessagesRoute

    @Serializable
    data object Haptics : MessagesRoute

    @Serializable
    data object About : MessagesRoute

    @Serializable
    data object Licences : MessagesRoute

    @Serializable
    data class LicenceDetail(
        val id: String,
    ) : MessagesRoute

    /** Developer mode's Logs page; [tag] preselects a tag. */
    @Serializable
    data class Logs(
        val tag: String? = null,
    ) : MessagesRoute
}

/** A text or files shared into the app (SEND, SEND_MULTIPLE), waiting for the person to pick a chat. */
@Serializable
data class SharePayload(
    val text: String? = null,
    val streamUri: String? = null,
    val mime: String? = null,
    /** Every file of a SEND_MULTIPLE (E6-WA R3); [streamUri] is the first. */
    val streamUris: List<String> = emptyList(),
) {
    /** The files to attach: all of a SEND_MULTIPLE, else the one of a SEND. */
    fun files(): List<String> = streamUris.ifEmpty { listOfNotNull(streamUri) }
}

internal val ChatsTab = Tab("chats")
internal val WhatsAppTab = Tab("whatsapp")
internal val SettingsTab = Tab("settings")
internal val MessagesTabs = listOf(ChatsTab, WhatsAppTab, SettingsTab)

internal val MessagesRoots: Map<Tab, MessagesRoute> =
    mapOf(
        ChatsTab to MessagesRoute.Chats,
        WhatsAppTab to MessagesRoute.WhatsApp,
        SettingsTab to MessagesRoute.Settings,
    )

/** The tab bar items; the titles are the GPUI app's `TABS` (apps/messages/src/main.rs). */
internal fun messagesTabItems(
    chats: String,
    whatsApp: String,
    settings: String,
) = persistentListOf(
    TabItem(ChatsTab.id, chats, RostyIcons.Message),
    TabItem(WhatsAppTab.id, whatsApp, RostyIcons.WhatsApp),
    TabItem(SettingsTab.id, settings, RostyIcons.Gear),
)

/**
 * The chrome of each route (pure, tested on the JVM by `MessagesRoutesTest`): the tab roots keep the bar and a large
 * title; a conversation and New Conversation take the whole screen (the composer docks to the keyboard); the settings
 * sub-pages keep the full bar.
 */
fun chromeFor(
    route: MessagesRoute,
    text: (UiText) -> String,
): ChromeSpec =
    when (route) {
        MessagesRoute.Chats -> {
            ChromeSpec(TabBarMode.Visible, largeTitle = text(UiText.Res(R.string.tab_chats)))
        }

        MessagesRoute.WhatsApp -> {
            ChromeSpec(TabBarMode.Visible, largeTitle = text(UiText.Res(R.string.tab_whatsapp)))
        }

        MessagesRoute.Settings -> {
            ChromeSpec(TabBarMode.Visible, largeTitle = text(UiText.Res(R.string.tab_settings)))
        }

        is MessagesRoute.SmsThread, is MessagesRoute.WaThread, is MessagesRoute.NewConversation,
        is MessagesRoute.WaGroupInfo, MessagesRoute.WaBlocked, MessagesRoute.WaPrivacy, MessagesRoute.WaProfile,
        -> {
            ChromeSpec(TabBarMode.Hidden)
        }

        MessagesRoute.WhatsAppSettings -> {
            ChromeSpec(TabBarMode.Visible, largeTitle = "WhatsApp")
        }

        MessagesRoute.Scheduled -> {
            ChromeSpec(TabBarMode.Visible)
        }

        MessagesRoute.Starred -> {
            ChromeSpec(TabBarMode.Visible, largeTitle = text(UiText.Res(R.string.starred_title)))
        }

        MessagesRoute.SpamSettings -> {
            ChromeSpec(TabBarMode.Visible, largeTitle = text(UiText.Res(R.string.settings_spam_row)))
        }

        MessagesRoute.NotificationSettings -> {
            ChromeSpec(TabBarMode.Visible, largeTitle = text(UiText.Res(R.string.notify_settings_title)))
        }

        MessagesRoute.QuickReplies -> {
            ChromeSpec(TabBarMode.Visible, largeTitle = text(UiText.Res(R.string.quick_replies_title)))
        }

        MessagesRoute.TextSize -> {
            ChromeSpec(TabBarMode.Visible, largeTitle = text(UiText.Res(R.string.text_size_title)))
        }

        MessagesRoute.Backup -> {
            ChromeSpec(TabBarMode.Visible, largeTitle = text(UiText.Res(R.string.backup_title)))
        }

        MessagesRoute.Appearance -> {
            ChromeSpec(TabBarMode.Visible, largeTitle = text(UiText.Res(R.string.settings_appearance_title)))
        }

        MessagesRoute.Haptics -> {
            ChromeSpec(TabBarMode.Visible, largeTitle = text(UiText.Res(R.string.settings_haptics_title)))
        }

        MessagesRoute.About -> {
            ChromeSpec(TabBarMode.Visible, largeTitle = text(UiText.Res(R.string.settings_about_title)))
        }

        MessagesRoute.Licences -> {
            ChromeSpec(TabBarMode.Visible, largeTitle = text(UiText.Res(R.string.settings_licences_title)))
        }

        is MessagesRoute.LicenceDetail -> {
            ChromeSpec(TabBarMode.Visible)
        }

        is MessagesRoute.Logs -> {
            ChromeSpec(TabBarMode.Visible, largeTitle = text(UiText.Res(R.string.settings_logs_title)))
        }
    }

/** The action of a sibling app's WhatsApp hand-off (AD-CT5, `Handoff.start`) and its extras. */
const val ACTION_WA_CHAT = Handoff.ACTION_WA_CHAT
const val EXTRA_WA_JID = Handoff.EXTRA_JID

/** A number instead of a JID (an older sender); turned into the JID here. */
const val EXTRA_WA_NUMBER = "dev.rosty.extra.NUMBER"

/** The extra of a message notification's tap (`sms:<thread>` or `wa:<jid>`), `MessageNotifications.EXTRA_TAG`. */
const val EXTRA_THREAD_TAG = "open_thread_tag"

/** The extras of a message reminder's tap (M33): the message to open the conversation on, and when it was sent. */
const val EXTRA_MESSAGE_ID = "open_message_id"
const val EXTRA_MESSAGE_AT = "open_message_at"

/**
 * The parts of an intent [messagesRouteFor] reads; built from a real intent in `MainActivity`, by hand in tests.
 * [compose] is what [ComposeRequest] made of a SENDTO, VIEW or SEND.
 */
data class IntentFacts(
    val action: String? = null,
    val threadTag: String? = null,
    val waJid: String? = null,
    val waNumber: String? = null,
    val compose: ComposeRequest? = null,
    /** E6.13: with [threadTag], the message the conversation opens on and lights up (a reminder's tap). */
    val messageId: String? = null,
    val messageAtMs: Long? = null,
) {
    companion object
}

/**
 * The deep link an intent carries, as a pure function: a notification's thread tag opens that conversation; a WhatsApp
 * hand-off opens the chat (a JID, or a number turned into its JID); `sms:`/`smsto:` opens a conversation to the
 * recipients with the body as a draft; a share opens New Conversation with the payload. Anything else leaves the stacks
 * alone.
 */
fun messagesRouteFor(facts: IntentFacts): Pair<Tab, List<MessagesRoute>>? {
    facts.threadTag?.let { tag ->
        val reveal = facts.messageId?.takeIf { it.isNotBlank() }
        val revealAt = facts.messageAtMs?.takeIf { reveal != null && it > 0 }
        smsThreadOf(tag)?.let {
            return ChatsTab to listOf(MessagesRoute.SmsThread(it, reveal = reveal, revealAtMs = revealAt))
        }
        waChatOf(tag)?.let {
            return ChatsTab to listOf(MessagesRoute.WaThread(it, reveal = reveal, revealAtMs = revealAt))
        }
    }
    if (facts.action == ACTION_WA_CHAT) {
        val jid = WaIds.bare(facts.waJid) ?: facts.waNumber?.let(WaIds::pnJid)
        return jid?.let { ChatsTab to listOf(MessagesRoute.WaThread(it)) }
    }
    return when (val compose = facts.compose) {
        is ComposeRequest.New -> {
            ChatsTab to listOf(MessagesRoute.SmsThread(0, compose.to, compose.body))
        }

        is ComposeRequest.Share -> {
            ChatsTab to
                listOf(
                    MessagesRoute.NewConversation(
                        SharePayload(compose.text, compose.streamUri, compose.mime, compose.streamUris),
                    ),
                )
        }

        // The join preview is a sheet over the chat list (see [inviteLinkOf]).
        is ComposeRequest.JoinInvite -> {
            ChatsTab to emptyList()
        }

        null -> {
            null
        }
    }
}

/** E6-WA R7: the `chat.whatsapp.com` link an intent hands over, for the join preview sheet. */
fun inviteLinkOf(facts: IntentFacts): String? = (facts.compose as? ComposeRequest.JoinInvite)?.link

/** Reads the [IntentFacts] of [intent]. */
fun IntentFacts.Companion.of(intent: Intent): IntentFacts =
    IntentFacts(
        action = intent.action,
        threadTag = intent.getStringExtra(EXTRA_THREAD_TAG),
        messageId = intent.getStringExtra(EXTRA_MESSAGE_ID),
        messageAtMs = intent.getLongExtra(EXTRA_MESSAGE_AT, 0L).takeIf { it > 0 },
        waJid = intent.getStringExtra(EXTRA_WA_JID),
        waNumber = intent.getStringExtra(EXTRA_WA_NUMBER),
        compose = ComposeRequest.fromIntent(intent),
    )

/** `sms:<id>` with a positive id. */
internal fun smsThreadOf(tag: String): Long? =
    tag
        .removePrefix("sms:")
        .takeIf { tag.startsWith("sms:") }
        ?.toLongOrNull()
        ?.takeIf { it > 0 }

/**
 * `wa:<jid>` with a JID, without its device. The id is what the tag or the hand-off named: the thread resolves it to
 * the key its chat is stored under before it reads anything (`WaThreadViewModel`), so a tag from before a merge, or
 * a LID handed over by Phone, opens the one chat of the person.
 */
internal fun waChatOf(tag: String): String? =
    tag.takeIf { it.startsWith("wa:") }?.let { WaIds.bare(it.removePrefix("wa:")) }
