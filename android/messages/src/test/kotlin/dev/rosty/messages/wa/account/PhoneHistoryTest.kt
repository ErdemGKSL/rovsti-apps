package dev.rosty.messages.wa.account

import dev.rosty.core.Outcome
import dev.rosty.core.RustError
import dev.rosty.core.model.wa.HistoryStepAnswer
import dev.rosty.core.model.wa.HistoryStepRequest
import dev.rosty.core.model.wa.WaSyncHistoryRead
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Test

/** E6-WA R7: the row above the oldest message while my phone is asked for older history. */
class PhoneHistoryTest {
    private var now = 1_000_000L
    private var stored = WaSyncHistoryRead(HANDLE)
    private val asks = mutableListOf<Long>()
    private var answer: Outcome<String> = Outcome.Ok("asked")

    /** `rosty_core::wa_account::history::Cursor` as far as these tests go (its own tests are Rust's). */
    private fun step(req: HistoryStepRequest): HistoryStepAnswer {
        var c = req.cursor
        val e = req.event
        c =
            when (e?.type) {
                "asked" -> {
                    c.copy(askedMs = e.nowMs, silent = false)
                }

                "no_anchor" -> {
                    c.copy(askedMs = null, phoneStart = true)
                }

                "answered" -> {
                    if (e.older ==
                        0
                    ) {
                        c.copy(askedMs = null, phoneStart = true)
                    } else {
                        c.copy(askedMs = null, storeDone = false)
                    }
                }

                "tick" -> {
                    if (c.askedMs != null &&
                        (e.nowMs ?: 0) - (c.askedMs ?: 0) >= TIMEOUT
                    ) {
                        c.copy(askedMs = null, silent = true)
                    } else {
                        c
                    }
                }

                "retry" -> {
                    c.copy(silent = false)
                }

                else -> {
                    c
                }
            }
        val next =
            when {
                !c.storeDone -> "store"
                c.askedMs != null -> "wait"
                c.phoneStart || c.silent -> "nothing"
                else -> "ask_phone"
            }
        val row =
            when {
                c.askedMs != null -> "asking"
                c.storeDone && c.gatewayDone && c.phoneStart -> "start"
                c.silent -> "silent"
                else -> "none"
            }
        return HistoryStepAnswer(c, next, row)
    }

    private fun history() =
        PhoneHistory(
            step = { step(it) },
            read = { stored },
            noteAsked = { at ->
                asks += at
                stored = stored.copy(askMs = at)
            },
            ask = { answer },
            now = { now },
        )

    @Test fun theRowAsksMyPhoneOnceAndShowsItAsks() =
        runTest {
            val history = history()
            history.reachedEnd()
            assertEquals("asking", history.row.value)
            assertEquals(listOf(now), asks)
            // Seen again (scrolled away and back): no second ask while one is out.
            history.reachedEnd()
            assertEquals(1, asks.size)
        }

    @Test fun aPhoneThatIsOfflineTurnsSilentAndTryAgainAsksAgain() =
        runTest {
            val history = history()
            history.reachedEnd()
            now += TIMEOUT
            history.tick()
            assertEquals("silent", history.row.value)
            history.retry()
            assertEquals("asking", history.row.value)
            assertEquals(2, asks.size)
        }

    @Test fun noOlderMessagesIsTheStartOfTheChat() =
        runTest {
            val history = history()
            history.reachedEnd()
            stored = stored.copy(askMs = null, phoneStart = true)
            history.changed()
            assertEquals("start", history.row.value)
        }

    @Test fun olderMessagesHideTheRowSoTheThreadPagesThem() =
        runTest {
            val history = history()
            history.reachedEnd()
            stored = stored.copy(askMs = null)
            history.changed()
            assertEquals("none", history.row.value)
        }

    @Test fun aChatTheGatewayStoresNothingOfStartsThere() =
        runTest {
            answer = Outcome.Ok("no_anchor")
            val history = history()
            history.reachedEnd()
            assertEquals("start", history.row.value)
            assertEquals(0, asks.size)
        }

    @Test fun anUnreachableGatewayIsSilentToo() =
        runTest {
            answer = Outcome.Err(RustError.Unsupported("offline"))
            val history = history()
            history.reachedEnd()
            assertEquals("silent", history.row.value)
        }

    @Test fun aStartTheStoreKnowsShowsAtOnce() =
        runTest {
            stored = stored.copy(phoneStart = true)
            val history = history()
            history.reachedEnd()
            assertEquals("start", history.row.value)
            assertEquals(0, asks.size)
        }

    private companion object {
        const val HANDLE = 1L
        const val TIMEOUT = 30_000L
    }
}
