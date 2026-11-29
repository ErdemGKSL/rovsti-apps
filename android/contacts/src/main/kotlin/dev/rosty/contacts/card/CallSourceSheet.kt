package dev.rosty.contacts.card

import dev.rosty.design.overlay.ActionSheetAction
import dev.rosty.design.overlay.ActionSheetEntry
import kotlinx.collections.immutable.ImmutableList
import kotlinx.collections.immutable.toImmutableList

/** The words of the call-source sheet, resolved by the caller so the sheet reads in the app's language. */
internal class CallSourceTexts(
    val title: String,
    val whatsAppVoice: String,
    val whatsAppVideo: String,
    val cancel: String,
)

/**
 * The sheet that asks where a call goes: one row per number ("Mobile · +90 532 ..."), then "WhatsApp voice call" and
 * "WhatsApp video call" when [waJid] is set (WhatsApp is reachable), then Cancel. Every row calls back and the overlay
 * closes itself.
 */
internal fun callSourceSheet(
    texts: CallSourceTexts,
    choices: ImmutableList<CallChoice>,
    waJid: String?,
    onNumber: (CallChoice) -> Unit,
    onWhatsApp: (video: Boolean) -> Unit,
): ActionSheetEntry =
    ActionSheetEntry(
        title = texts.title,
        actions =
            buildList {
                for (choice in choices) {
                    add(ActionSheetAction("${choice.label} · ${choice.display}") { onNumber(choice) })
                }
                if (waJid != null) {
                    add(ActionSheetAction(texts.whatsAppVoice) { onWhatsApp(false) })
                    add(ActionSheetAction(texts.whatsAppVideo) { onWhatsApp(true) })
                }
            }.toImmutableList(),
        cancelLabel = texts.cancel,
    )
