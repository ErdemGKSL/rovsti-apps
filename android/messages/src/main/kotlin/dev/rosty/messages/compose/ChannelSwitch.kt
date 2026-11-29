package dev.rosty.messages.compose

import dev.rosty.core.Outcome
import dev.rosty.core.model.wa.WaIds
import dev.rosty.core.model.wa.WaTarget
import dev.rosty.core.model.wa.WaTargetRequest
import dev.rosty.core.ops.WaOps
import dev.rosty.design.text.UiText
import dev.rosty.messages.MessagesRoute
import dev.rosty.messages.R
import dev.rosty.platform.sms.SmsRepository
import dev.rosty.wa.WaLinkState
import dev.rosty.wa.WaRepository
import kotlinx.coroutines.flow.first

/**
 * Where a number's SMS or WhatsApp chat is, in one place for New Conversation and the thread menus ("Switch to
 * WhatsApp", "Switch to SMS"). SMS opens the existing one-to-one thread of the number or a new draft thread. WhatsApp
 * asks the core where the person is (`wa.target`), then the gateway whether a bare number is on WhatsApp.
 */
class ChannelSwitch(
    private val sms: SmsRepository,
    private val wa: WaRepository,
    private val waOps: WaOps,
    private val e164: (String) -> String?,
) {
    /** What to do: open a route, or say why not. */
    sealed interface Result {
        data class Open(
            val route: MessagesRoute,
        ) : Result

        data class Toast(
            val text: UiText,
        ) : Result
    }

    /** The SMS thread of [number] (the existing one, else a new draft thread), with [draft] in the composer. */
    suspend fun toSms(
        number: String,
        draft: String?,
    ): MessagesRoute.SmsThread {
        val existing = NewConversationViewModel.threadFor(number, sms.threads().first())
        return MessagesRoute.SmsThread(existing ?: 0, listOf(number), draft?.takeIf { it.isNotBlank() })
    }

    /** The WhatsApp chat of [number] ([title] names it in a toast), with [draft] and shared [files]. */
    suspend fun toWhatsApp(
        number: String,
        title: String,
        draft: String?,
        files: List<String> = emptyList(),
    ): Result {
        val wanted = e164(number) ?: number
        val text = draft?.takeIf { it.isNotBlank() }
        val answer = (waOps.target(WaTargetRequest(listOf(wanted), emptyList())) as? Outcome.Ok)?.value
        return when (val target = answer?.target) {
            is WaTarget.Chat -> {
                Result.Open(MessagesRoute.WaThread(target.jid, text, share = files))
            }

            is WaTarget.Number -> {
                val users = wa.gateway()?.lookupUsers(listOf(target.jid))
                val user = (users as? Outcome.Ok)?.value?.firstOrNull()
                when {
                    users == null || users is Outcome.Err -> toast(R.string.new_wa_cant_check)
                    user?.onWhatsapp == true -> Result.Open(MessagesRoute.WaThread(user.jid, text, share = files))
                    else -> Result.Toast(UiText.Res(R.string.new_wa_not_on, listOf(title)))
                }
            }

            WaTarget.NeedsCountryCode -> {
                toast(R.string.new_wa_country_code)
            }

            else -> {
                toast(R.string.new_wa_cant_check)
            }
        }
    }

    private fun toast(id: Int) = Result.Toast(UiText.Res(id))

    companion object {
        /** A sender this short can be a short code that takes no replies. */
        const val MIN_PERSON_DIGITS = 7

        /** An address a person replies to: a number (letters mean a sender like "BANK"), not a short code. */
        fun isPersonAddress(address: String): Boolean =
            address.none(Char::isLetter) && address.count(Char::isDigit) >= MIN_PERSON_DIGITS

        /** "Switch to WhatsApp" in an SMS thread: WhatsApp is linked and the thread is one person who can reply. */
        fun offersWhatsApp(
            linked: WaLinkState,
            addresses: List<String>,
        ): Boolean = linked is WaLinkState.Connected && addresses.singleOrNull()?.let(::isPersonAddress) == true

        /**
         * "Switch to SMS" in a WhatsApp thread: a one-to-one chat whose phone number is known ([number]; a LID-only
         * person has none). Never a group, a broadcast list or the status feed.
         */
        fun offersSms(
            jid: String,
            number: String?,
        ): Boolean = WaIds.isPerson(jid) && WaIds.isConversation(jid) && !number.isNullOrBlank()
    }
}
