package dev.rosty.contacts.card

/** What the Call capsule does on a plain tap. */
sealed interface CallPlan {
    /** Calls [number] at once. */
    data class Cellular(
        val number: String,
    ) : CallPlan

    /** Several numbers and no default: the user has to choose, so the call-source sheet opens. */
    data object Sheet : CallPlan

    /** A contact with no number that is on a linked WhatsApp: a WhatsApp voice call to [jid]. */
    data class WhatsApp(
        val jid: String,
    ) : CallPlan

    /** Nothing to call: the capsule is disabled. */
    data object Nothing : CallPlan
}

/**
 * The rule behind the Call capsule's tap (pure).
 *
 * A [default] number (one of [numbers], or any number the caller trusts) or a single number is called at once. Several
 * numbers and no default open the sheet. A contact with no number is called on WhatsApp only when [waReachable] (a
 * sibling app can take `ACTION_WA_CALL`) and a linked [waJid] is known. Otherwise there is nothing to do.
 */
fun callPlan(
    numbers: List<String>,
    default: String?,
    waReachable: Boolean,
    waJid: String? = null,
): CallPlan =
    when {
        default != null -> CallPlan.Cellular(default)
        numbers.size == 1 -> CallPlan.Cellular(numbers.first())
        numbers.size > 1 -> CallPlan.Sheet
        waReachable && !waJid.isNullOrBlank() -> CallPlan.WhatsApp(waJid)
        else -> CallPlan.Nothing
    }

/**
 * How many things the call-source sheet would offer: one row per number, plus WhatsApp voice and video when a sibling
 * app can take the call and [waJid] is linked. The capsule shows its chevron when this is above one.
 */
fun callChoiceCount(
    numbers: List<String>,
    waReachable: Boolean,
    waJid: String?,
): Int = numbers.size + if (waReachable && !waJid.isNullOrBlank()) 2 else 0
