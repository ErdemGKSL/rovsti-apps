//! Expired media: when a download fails because the link expired on WhatsApp's servers, the sender's phone is asked
//! to upload the file again (a media retry receipt, `whatsapp-rust` `features/media_reupload.rs` `request`, which
//! waits 30 s for the answer). This is the state of one item on screen.

use serde::{Deserialize, Serialize};

/// How long the app waits for the gateway's answer before it gives up on its own (the library's 30 s plus the trip).
pub const ASK_TIMEOUT_MS: i64 = 45_000;

/// How many times one item is asked again before it stays failed (a second expiry after a re-upload is final).
pub const MAX_ASKS: u8 = 2;

/// What the gateway answered for a re-upload.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    /// The phone uploaded it again: download again.
    Ok,
    /// The phone no longer has the file.
    NotFound,
    /// The phone refused or the answer could not be read.
    Failed,
    /// The phone did not answer in time (offline, or the message is gone there).
    Timeout,
}

/// Where an item is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum Phase {
    /// Nothing happening (not downloaded, or downloaded and shown).
    #[default]
    Idle,
    /// A download is running.
    Downloading,
    /// "Asking the sender's phone..." since `since_ms`.
    Asking { since_ms: i64 },
    /// Downloaded.
    Ready,
    /// The sender's phone no longer has it.
    Gone,
    /// It could not be fetched (a refusal, a second expiry, another download failure).
    Failed,
    /// The phone did not answer: Try Again.
    TimedOut,
}

/// One item's machine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Retry {
    #[serde(flatten)]
    pub phase: Phase,
    /// Re-uploads asked so far.
    #[serde(default)]
    pub asks: u8,
}

/// What happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// A download started.
    Download,
    /// It finished.
    Downloaded,
    /// It failed; `expired` when the gateway said the link expired (`reason: media_expired`).
    DownloadFailed { expired: bool, now_ms: i64 },
    /// The gateway answered the re-upload.
    Answered { answer: Answer },
    /// Time passed.
    Tick { now_ms: i64 },
    /// The person tapped Try Again.
    Retry { now_ms: i64 },
}

/// What the app does after a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    None,
    /// Ask the gateway to have the file uploaded again.
    AskReupload,
    /// Download again.
    Download,
}

impl Retry {
    /// The machine after `event`, and what to do.
    #[must_use]
    pub fn step(self, event: Event) -> (Retry, Effect) {
        let ask = |now_ms: i64, asks: u8| {
            if asks >= MAX_ASKS {
                (
                    Retry {
                        phase: Phase::Failed,
                        asks,
                    },
                    Effect::None,
                )
            } else {
                (
                    Retry {
                        phase: Phase::Asking { since_ms: now_ms },
                        asks: asks + 1,
                    },
                    Effect::AskReupload,
                )
            }
        };
        let to = |phase: Phase| Retry {
            phase,
            asks: self.asks,
        };
        match (self.phase, event) {
            (_, Event::Download) => (to(Phase::Downloading), Effect::None),
            (_, Event::Downloaded) => (to(Phase::Ready), Effect::None),
            (
                _,
                Event::DownloadFailed {
                    expired: true,
                    now_ms,
                },
            ) => ask(now_ms, self.asks),
            (_, Event::DownloadFailed { expired: false, .. }) => (to(Phase::Failed), Effect::None),
            (Phase::Asking { .. }, Event::Answered { answer }) => match answer {
                Answer::Ok => (to(Phase::Downloading), Effect::Download),
                Answer::NotFound => (to(Phase::Gone), Effect::None),
                Answer::Failed => (to(Phase::Failed), Effect::None),
                Answer::Timeout => (to(Phase::TimedOut), Effect::None),
            },
            // A late answer after the app gave up: a success still fetches the file.
            (Phase::TimedOut, Event::Answered { answer: Answer::Ok }) => {
                (to(Phase::Downloading), Effect::Download)
            }
            (Phase::Asking { since_ms }, Event::Tick { now_ms })
                if now_ms - since_ms >= ASK_TIMEOUT_MS =>
            {
                (to(Phase::TimedOut), Effect::None)
            }
            // Try Again after a silence or a failure starts over with a fresh allowance.
            (Phase::TimedOut | Phase::Failed, Event::Retry { now_ms }) => ask(now_ms, 0),
            (phase, _) => (to(phase), Effect::None),
        }
    }

    /// Whether the item shows a spinner.
    #[must_use]
    pub fn busy(self) -> bool {
        matches!(self.phase, Phase::Downloading | Phase::Asking { .. })
    }

    /// Whether Try Again is offered.
    #[must_use]
    pub fn can_retry(self) -> bool {
        matches!(self.phase, Phase::TimedOut | Phase::Failed)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn asking(since_ms: i64) -> Phase {
        Phase::Asking { since_ms }
    }

    #[test]
    fn an_expired_link_asks_the_phone_and_downloads_again() {
        let r = Retry::default().step(Event::Download).0;
        assert!(r.busy());
        let (r, e) = r.step(Event::DownloadFailed {
            expired: true,
            now_ms: 10,
        });
        assert_eq!((r.phase, r.asks, e), (asking(10), 1, Effect::AskReupload));
        let (r, e) = r.step(Event::Answered { answer: Answer::Ok });
        assert_eq!((r.phase, e), (Phase::Downloading, Effect::Download));
        assert_eq!(r.step(Event::Downloaded).0.phase, Phase::Ready);
    }

    #[test]
    fn the_phone_no_longer_has_it_or_refuses() {
        let r = Retry::default()
            .step(Event::DownloadFailed {
                expired: true,
                now_ms: 0,
            })
            .0;
        assert_eq!(
            r.step(Event::Answered {
                answer: Answer::NotFound
            })
            .0
            .phase,
            Phase::Gone
        );
        let failed = r
            .step(Event::Answered {
                answer: Answer::Failed,
            })
            .0;
        assert_eq!(failed.phase, Phase::Failed);
        assert!(failed.can_retry());
        // Another failure than an expiry is not asked again.
        let other = Retry::default().step(Event::DownloadFailed {
            expired: false,
            now_ms: 0,
        });
        assert_eq!(
            other,
            (
                Retry {
                    phase: Phase::Failed,
                    asks: 0
                },
                Effect::None
            )
        );
    }

    #[test]
    fn a_phone_that_never_answers_times_out() {
        let r = Retry::default()
            .step(Event::DownloadFailed {
                expired: true,
                now_ms: 1000,
            })
            .0;
        assert_eq!(
            r.step(Event::Tick {
                now_ms: 1000 + ASK_TIMEOUT_MS - 1
            })
            .0
            .phase,
            asking(1000)
        );
        let timed = r
            .step(Event::Tick {
                now_ms: 1000 + ASK_TIMEOUT_MS,
            })
            .0;
        assert_eq!(timed.phase, Phase::TimedOut);
        // The gateway's own timeout says the same.
        assert_eq!(
            r.step(Event::Answered {
                answer: Answer::Timeout
            })
            .0
            .phase,
            Phase::TimedOut
        );
        // A late success still fetches it; Try Again asks again.
        assert_eq!(
            timed.step(Event::Answered { answer: Answer::Ok }).1,
            Effect::Download
        );
        let (again, e) = timed.step(Event::Retry { now_ms: 99_000 });
        assert_eq!((again.phase, e), (asking(99_000), Effect::AskReupload));
    }

    #[test]
    fn a_second_expiry_after_a_reupload_is_final() {
        let mut r = Retry::default();
        for n in 0..MAX_ASKS {
            let (next, e) = r.step(Event::DownloadFailed {
                expired: true,
                now_ms: i64::from(n),
            });
            assert_eq!(e, Effect::AskReupload);
            r = next.step(Event::Answered { answer: Answer::Ok }).0;
        }
        let (r, e) = r.step(Event::DownloadFailed {
            expired: true,
            now_ms: 9,
        });
        assert_eq!((r.phase, e), (Phase::Failed, Effect::None));
    }

    #[test]
    fn the_wire_shape() {
        let r = Retry {
            phase: asking(5),
            asks: 1,
        };
        let text = serde_json::to_string(&r).unwrap();
        assert_eq!(text, r#"{"phase":"asking","since_ms":5,"asks":1}"#);
        assert_eq!(serde_json::from_str::<Retry>(&text).unwrap(), r);
        let e: Event = serde_json::from_str(r#"{"type":"answered","answer":"not_found"}"#).unwrap();
        assert_eq!(
            e,
            Event::Answered {
                answer: Answer::NotFound
            }
        );
    }
}
