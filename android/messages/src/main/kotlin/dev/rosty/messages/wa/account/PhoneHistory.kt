package dev.rosty.messages.wa.account

import dev.rosty.core.Outcome
import dev.rosty.core.model.wa.HistoryCursor
import dev.rosty.core.model.wa.HistoryEvent
import dev.rosty.core.model.wa.HistoryStepAnswer
import dev.rosty.core.model.wa.HistoryStepRequest
import dev.rosty.core.model.wa.WaSyncHistoryRead
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * E6-WA R7: the top of one thread once the store and the gateway have no older message. My phone is asked (through
 * the gateway) for older history; Rust's cursor (`wa.history_step`) decides when to ask, when the phone counts as
 * silent and when the chat has reached its start. [row] is the row above the oldest message: `none`, `asking`,
 * `silent` or `start`.
 *
 * The phone answers through the event stream (`history_answered`), which the store keeps; [changed] reads it.
 */
class PhoneHistory(
    private val step: suspend (HistoryStepRequest) -> HistoryStepAnswer?,
    private val read: suspend () -> WaSyncHistoryRead?,
    private val noteAsked: suspend (Long) -> Unit,
    private val ask: suspend () -> Outcome<String>,
    private val now: () -> Long,
) {
    private val lock = Mutex()
    private var cursor = HistoryCursor(storeDone = true, gatewayDone = true)
    private val rowState = MutableStateFlow("none")

    /** The row to show above the oldest message. */
    val row: StateFlow<String> = rowState.asStateFlow()

    /** The row came into view: the store's progress is read, and the phone asked when nothing is known yet. */
    suspend fun reachedEnd() =
        lock.withLock {
            val stored = read()
            cursor =
                HistoryCursor(
                    storeDone = true,
                    gatewayDone = true,
                    phoneStart = stored?.phoneStart == true,
                    askedMs = stored?.askMs,
                    silent = cursor.silent,
                )
            drive(HistoryEvent("tick", nowMs = now()))
        }

    /** Time passed: an ask without an answer turns silent after Rust's timeout. */
    suspend fun tick() = lock.withLock { if (cursor.askedMs != null) drive(HistoryEvent("tick", nowMs = now())) }

    /** The person tapped Try Again after a silence. */
    suspend fun retry() = lock.withLock { drive(HistoryEvent("retry")) }

    /** The store changed: an answer of the phone (the ask cleared) moves the cursor. */
    suspend fun changed() =
        lock.withLock {
            if (cursor.askedMs == null) return@withLock
            val stored = read() ?: return@withLock
            if (stored.askMs != null) return@withLock
            // No older message: the start. Older ones: the thread pages them from the gateway (it shows them).
            drive(HistoryEvent("answered", older = if (stored.phoneStart) 0 else 1))
        }

    private suspend fun drive(first: HistoryEvent?) {
        var event = first
        repeat(MAX_STEPS) {
            val answer = step(HistoryStepRequest(cursor, event)) ?: return
            cursor = answer.cursor
            rowState.value = answer.row
            if (answer.next != "ask_phone") return
            event =
                when (val asked = ask()) {
                    is Outcome.Ok -> {
                        if (asked.value == "no_anchor") {
                            HistoryEvent("no_anchor")
                        } else {
                            val at = now()
                            noteAsked(at)
                            HistoryEvent("asked", nowMs = at)
                        }
                    }

                    is Outcome.Err -> {
                        // The gateway itself is out of reach: the same row as a phone that does not answer.
                        cursor = cursor.copy(silent = true)
                        rowState.value = "silent"
                        return
                    }
                }
        }
    }

    private companion object {
        const val MAX_STEPS = 4
    }
}
