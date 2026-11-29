//! The older-history cursor of one thread: where the next older messages come from when the person scrolls past
//! the oldest one on screen, and what row the end of the list shows.
//!
//! Order: the device store, then the gateway's store (pages of `before=`), then my phone (an on-demand history
//! request through the gateway, `whatsapp-rust` `pdo.rs` `fetch_message_history`). The phone answers later, as a
//! history chunk; an answer with nothing older than the anchor is the start of the chat. Nothing reports an
//! offline phone, so a request that goes unanswered times out into a row with a retry.

use serde::{Deserialize, Serialize};

/// How long the app waits for the phone's answer (the gateway's own ask answers at once).
pub const ASK_TIMEOUT_MS: i64 = 30_000;

/// How many older messages one phone request asks for (WhatsApp Web's on-demand count, as remembered).
pub const ASK_COUNT: u32 = 50;

/// What is known about a chat's older history.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    /// The device store has nothing older than what is shown.
    #[serde(default)]
    pub store_done: bool,
    /// The gateway answered a page short: it has nothing older either (`chat_sync.reached_start`).
    #[serde(default)]
    pub gateway_done: bool,
    /// My phone answered with nothing older: this is the start of the chat.
    #[serde(default)]
    pub phone_start: bool,
    /// When the phone was asked, while its answer is awaited.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_ms: Option<i64>,
    /// The last request went unanswered (timed out), until the next one.
    #[serde(default)]
    pub silent: bool,
}

/// What to do when the list reaches its oldest row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Next {
    /// Read an older page from the device store.
    Store,
    /// Fetch an older page from the gateway.
    Gateway,
    /// Ask the phone (through the gateway).
    AskPhone,
    /// A request is out: wait for it.
    Wait,
    /// Nothing more (the start, or a silent phone until the person retries).
    Nothing,
}

/// The row at the top of the thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Row {
    /// No row.
    None,
    /// A spinner: a store or gateway page is loading.
    Loading,
    /// "Asking your phone for older messages..."
    Asking,
    /// "Your phone didn't answer" with Try Again.
    Silent,
    /// "This is the start of the chat."
    Start,
}

/// What happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// A store page of `count` messages came back for a request of `limit`.
    StorePage { count: u32, limit: u32 },
    /// A gateway page came back.
    GatewayPage { count: u32, limit: u32 },
    /// The phone was asked at `now_ms`.
    Asked { now_ms: i64 },
    /// The gateway has no anchor for the chat (it stores no message of it): nothing to ask from.
    NoAnchor,
    /// The phone's answer arrived with `older` messages older than the anchor.
    Answered { older: u32 },
    /// Time passed.
    Tick { now_ms: i64 },
    /// The person asked again after a silence.
    Retry,
    /// A new message arrived below (does not change the top).
    Newer,
}

impl Cursor {
    /// The cursor after `event`.
    #[must_use]
    pub fn step(self, event: Event) -> Cursor {
        let mut c = self;
        match event {
            Event::StorePage { count, limit } => c.store_done = count < limit,
            Event::GatewayPage { count, limit } => c.gateway_done = count < limit,
            Event::Asked { now_ms } => {
                c.asked_ms = Some(now_ms);
                c.silent = false;
            }
            Event::NoAnchor => {
                c.asked_ms = None;
                c.phone_start = true;
            }
            Event::Answered { older } => {
                c.asked_ms = None;
                c.silent = false;
                if older == 0 {
                    c.phone_start = true;
                } else {
                    // The gateway stored the older messages: page them from it (and through the store).
                    c.gateway_done = false;
                    c.store_done = false;
                }
            }
            Event::Tick { now_ms } => {
                if c.asked_ms.is_some_and(|at| now_ms - at >= ASK_TIMEOUT_MS) {
                    c.asked_ms = None;
                    c.silent = true;
                }
            }
            Event::Retry => c.silent = false,
            Event::Newer => {}
        }
        c
    }

    /// What to do at the top of the list.
    #[must_use]
    pub fn next(self) -> Next {
        if !self.store_done {
            Next::Store
        } else if !self.gateway_done {
            Next::Gateway
        } else if self.asked_ms.is_some() {
            Next::Wait
        } else if self.phone_start || self.silent {
            Next::Nothing
        } else {
            Next::AskPhone
        }
    }

    /// The row to show at the top while `loading` (a store or gateway page is out).
    #[must_use]
    pub fn row(self, loading: bool) -> Row {
        if self.asked_ms.is_some() {
            Row::Asking
        } else if loading {
            Row::Loading
        } else if self.store_done && self.gateway_done && self.phone_start {
            Row::Start
        } else if self.silent {
            Row::Silent
        } else {
            Row::None
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn exhausted() -> Cursor {
        Cursor::default()
            .step(Event::StorePage {
                count: 3,
                limit: 50,
            })
            .step(Event::GatewayPage {
                count: 0,
                limit: 50,
            })
    }

    #[test]
    fn the_store_then_the_gateway_then_the_phone() {
        let c = Cursor::default();
        assert_eq!(c.next(), Next::Store);
        let c = c.step(Event::StorePage {
            count: 50,
            limit: 50,
        });
        assert_eq!(c.next(), Next::Store);
        let c = c.step(Event::StorePage {
            count: 10,
            limit: 50,
        });
        assert_eq!(c.next(), Next::Gateway);
        assert_eq!(c.row(true), Row::Loading);
        let c = c.step(Event::GatewayPage {
            count: 0,
            limit: 50,
        });
        assert_eq!(c.next(), Next::AskPhone);
        assert_eq!(c.row(false), Row::None);
    }

    #[test]
    fn an_answer_with_older_messages_pages_again() {
        let c = exhausted().step(Event::Asked { now_ms: 1000 });
        assert_eq!((c.next(), c.row(false)), (Next::Wait, Row::Asking));
        let c = c.step(Event::Answered { older: 40 });
        assert_eq!(c.next(), Next::Store);
        assert!(!c.phone_start);
    }

    #[test]
    fn an_empty_answer_is_the_start() {
        let c = exhausted()
            .step(Event::Asked { now_ms: 1000 })
            .step(Event::Answered { older: 0 });
        assert_eq!((c.next(), c.row(false)), (Next::Nothing, Row::Start));
        let c = exhausted().step(Event::NoAnchor);
        assert_eq!(c.row(false), Row::Start);
    }

    #[test]
    fn an_offline_phone_times_out_and_a_late_answer_still_lands() {
        let c = exhausted().step(Event::Asked { now_ms: 1000 });
        let c = c.step(Event::Tick {
            now_ms: 1000 + ASK_TIMEOUT_MS - 1,
        });
        assert_eq!(c.row(false), Row::Asking);
        let c = c.step(Event::Tick {
            now_ms: 1000 + ASK_TIMEOUT_MS,
        });
        assert_eq!((c.next(), c.row(false)), (Next::Nothing, Row::Silent));
        // Try Again asks once more.
        assert_eq!(c.step(Event::Retry).next(), Next::AskPhone);
        // The phone comes online and answers the old request: the messages page.
        let late = c.step(Event::Answered { older: 12 });
        assert_eq!((late.next(), late.row(false)), (Next::Store, Row::None));
        // New messages below change nothing at the top.
        assert_eq!(late.step(Event::Newer), late);
    }

    #[test]
    fn the_cursor_reads_its_stored_form() {
        let c: Cursor = serde_json::from_str(r#"{"store_done":true}"#).unwrap();
        assert_eq!(c.next(), Next::Gateway);
        let e: Event = serde_json::from_str(r#"{"type":"answered","older":0}"#).unwrap();
        assert_eq!(e, Event::Answered { older: 0 });
    }
}
