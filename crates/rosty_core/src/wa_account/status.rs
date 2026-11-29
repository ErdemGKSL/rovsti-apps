//! Status updates (stories): how long one lives, who an update of mine goes to, and which updates the feed shows.
//!
//! WhatsApp takes the recipient list of a status from the sender (`whatsapp-rust` `features/status.rs`
//! `send_text`/`send_image`/`send_video` take `recipients`; the privacy setting is only a stanza attribute). Rosty
//! keeps the audience itself: "my contacts" are the address-book contacts WhatsApp knows, narrowed or limited by the
//! lists here.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::wa_identity::{self, WaIdKind};

/// How long an update lives: 24 hours from its time.
pub const STATUS_LIFETIME_MS: i64 = 24 * 60 * 60 * 1000;

/// An update stamped this far in the future still counts (clocks differ).
pub const CLOCK_SKEW_MS: i64 = 5 * 60 * 1000;

/// The most recipients one update goes to (a sanity cap; WhatsApp states none).
pub const MAX_RECIPIENTS: usize = 10_000;

/// When an update posted at `ts_ms` disappears.
#[must_use]
pub fn expires_ms(ts_ms: i64) -> i64 {
    ts_ms.saturating_add(STATUS_LIFETIME_MS)
}

/// Whether an update posted at `ts_ms` is still shown at `now_ms`: younger than 24 hours, and not from the future
/// beyond the clock skew.
#[must_use]
pub fn is_live(ts_ms: i64, now_ms: i64) -> bool {
    now_ms < expires_ms(ts_ms) && ts_ms <= now_ms.saturating_add(CLOCK_SKEW_MS)
}

/// How long an update has left at `now_ms` (0 once expired).
#[must_use]
pub fn remaining_ms(ts_ms: i64, now_ms: i64) -> i64 {
    (expires_ms(ts_ms) - now_ms).max(0)
}

/// Who an update of mine goes to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudienceMode {
    /// Every contact.
    #[default]
    Contacts,
    /// Every contact except the people listed.
    Except,
    /// Only the people listed.
    Only,
}

/// An audience: the mode and its list (empty for [`AudienceMode::Contacts`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Audience {
    pub mode: AudienceMode,
    #[serde(default)]
    pub jids: Vec<String>,
}

/// Why an audience cannot be posted to.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AudienceError {
    /// "Only share with" names no one.
    #[error("choose at least one person to share with")]
    OnlyNeedsSomeone,
    /// The list names something that is not a person (a group, a broadcast, garbage).
    #[error("not a person: {jid}")]
    NotAPerson { jid: String },
    /// Nobody is left to receive the update.
    #[error("nobody would receive the update")]
    NoRecipients,
    /// More than [`MAX_RECIPIENTS`].
    #[error("too many recipients: {count}")]
    TooMany { count: usize },
}

/// The bare id of a person (`<digits>@s.whatsapp.net` or `<user>@lid`), or `None` for anything else.
fn person(jid: &str) -> Option<String> {
    let parsed = wa_identity::parse(jid)?;
    parsed.id.kind().is_person().then(|| parsed.id.bare())
}

impl Audience {
    /// An audience with its list cleaned: people only, bare, once each, in the order given. A non-person is an
    /// error; "only" with no one is an error; "contacts" drops its list.
    pub fn normalized(&self) -> Result<Audience, AudienceError> {
        if self.mode == AudienceMode::Contacts {
            return Ok(Audience::default());
        }
        let mut seen = BTreeSet::new();
        let mut jids = Vec::new();
        for jid in &self.jids {
            let bare = person(jid).ok_or_else(|| AudienceError::NotAPerson { jid: jid.clone() })?;
            if seen.insert(bare.clone()) {
                jids.push(bare);
            }
        }
        if self.mode == AudienceMode::Only && jids.is_empty() {
            return Err(AudienceError::OnlyNeedsSomeone);
        }
        Ok(Audience {
            mode: self.mode,
            jids,
        })
    }
}

/// The recipients of an update: `contacts` (the address-book contacts WhatsApp knows) for "my contacts", minus the
/// list for "except", the list itself for "only". `same` says whether two ids name one person (a number and its
/// LID); my own ids (`own`) never receive. Sorted, once each.
pub fn recipients(
    contacts: &[String],
    audience: &Audience,
    own: &[&str],
    same: impl Fn(&str, &str) -> bool,
) -> Result<Vec<String>, AudienceError> {
    let audience = audience.normalized()?;
    let is_listed = |jid: &str| audience.jids.iter().any(|l| same(l, jid));
    let is_own = |jid: &str| own.iter().any(|o| same(o, jid));
    let picked: BTreeSet<String> = match audience.mode {
        AudienceMode::Contacts => contacts.iter().filter_map(|c| person(c)).collect(),
        AudienceMode::Except => contacts
            .iter()
            .filter_map(|c| person(c))
            .filter(|c| !is_listed(c))
            .collect(),
        AudienceMode::Only => audience.jids.iter().cloned().collect(),
    };
    let out: Vec<String> = picked.into_iter().filter(|j| !is_own(j)).collect();
    if out.is_empty() {
        return Err(AudienceError::NoRecipients);
    }
    if out.len() > MAX_RECIPIENTS {
        return Err(AudienceError::TooMany { count: out.len() });
    }
    Ok(out)
}

/// Ids compared by person: equal bare ids, or a number and a LID the caller pairs (`pairs`: LID with its number).
#[must_use]
pub fn same_person(a: &str, b: &str, pairs: &[(String, String)]) -> bool {
    let (Some(a), Some(b)) = (person(a), person(b)) else {
        return false;
    };
    if a == b {
        return true;
    }
    pairs.iter().any(|(lid, pn)| {
        let (lid, pn) = (person(lid), person(pn));
        (lid.as_deref() == Some(&a) && pn.as_deref() == Some(&b))
            || (lid.as_deref() == Some(&b) && pn.as_deref() == Some(&a))
    })
}

/// The people I blocked, by either of their ids: the feed hides their updates and a thread shows no composer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlockSet {
    ids: BTreeSet<String>,
}

impl BlockSet {
    /// From blocklist entries: an id and its other id when known.
    #[must_use]
    pub fn new<'a>(entries: impl IntoIterator<Item = (&'a str, Option<&'a str>)>) -> Self {
        let mut ids = BTreeSet::new();
        for (jid, alt) in entries {
            ids.extend(person(jid));
            ids.extend(alt.and_then(person));
        }
        Self { ids }
    }

    /// Whether `jid` (or `alt`, its other id) is blocked.
    #[must_use]
    pub fn contains(&self, jid: &str, alt: Option<&str>) -> bool {
        person(jid).is_some_and(|j| self.ids.contains(&j))
            || alt.and_then(person).is_some_and(|j| self.ids.contains(&j))
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }
}

/// Whether the feed shows an update by `author` (`author_alt` its other id) posted at `ts_ms`: live, and not by
/// someone I blocked. My own are always shown while live.
#[must_use]
pub fn feed_shows(
    author: &str,
    author_alt: Option<&str>,
    from_me: bool,
    ts_ms: i64,
    now_ms: i64,
    blocked: &BlockSet,
) -> bool {
    is_live(ts_ms, now_ms) && (from_me || !blocked.contains(author, author_alt))
}

/// The chat a reply to an update by `author` goes to: the author's 1:1 chat, under the id the update came with (a
/// LID-only author's LID chat). `None` for an author that is not a person.
#[must_use]
pub fn reply_chat(author: &str) -> Option<String> {
    let parsed = wa_identity::parse(author)?;
    matches!(parsed.id.kind(), WaIdKind::Pn | WaIdKind::Lid).then(|| parsed.id.bare())
}

/// The ARGB background colours offered for a text update (WhatsApp's palette as remembered; any colour is valid
/// on the wire).
pub const TEXT_BACKGROUNDS: [u32; 8] = [
    0xFF1E6E4F, 0xFF0B5394, 0xFF7B1FA2, 0xFFC2185B, 0xFFE65100, 0xFF5D4037, 0xFF37474F, 0xFF00838F,
];

/// The longest text update (characters; WhatsApp's own limit as remembered).
pub const MAX_TEXT_CHARS: usize = 700;

/// Why a text update cannot be posted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextError {
    #[error("the text is empty")]
    Empty,
    #[error("the text is too long")]
    TooLong,
}

/// The text of a text update, trimmed.
pub fn check_text(text: &str) -> Result<String, TextError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(TextError::Empty);
    }
    if text.chars().count() > MAX_TEXT_CHARS {
        return Err(TextError::TooLong);
    }
    Ok(text.to_owned())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::wa_identity::{NameInputs, NameTier, display_name};

    const A: &str = "100000000001@s.whatsapp.net";
    const B: &str = "100000000002@s.whatsapp.net";
    const C: &str = "100000000003@s.whatsapp.net";
    const ME: &str = "100000000099@s.whatsapp.net";
    const B_LID: &str = "77700000000002@lid";

    fn plain(a: &str, b: &str) -> bool {
        same_person(a, b, &[])
    }

    #[test]
    fn an_update_lives_24_hours() {
        let ts = 1_000_000;
        assert!(is_live(ts, ts));
        assert!(is_live(ts, ts + STATUS_LIFETIME_MS - 1));
        assert!(!is_live(ts, ts + STATUS_LIFETIME_MS));
        assert_eq!(remaining_ms(ts, ts + 1000), STATUS_LIFETIME_MS - 1000);
        assert_eq!(remaining_ms(ts, ts + STATUS_LIFETIME_MS * 2), 0);
        // A little in the future is a clock difference; far in the future is not shown.
        assert!(is_live(ts + CLOCK_SKEW_MS, ts));
        assert!(!is_live(ts + CLOCK_SKEW_MS + 1, ts));
    }

    #[test]
    fn my_contacts_and_except_and_only() {
        let contacts = vec![A.to_owned(), B.to_owned(), C.to_owned(), ME.to_owned()];
        let all = recipients(&contacts, &Audience::default(), &[ME], plain).unwrap();
        assert_eq!(all, vec![A, B, C]);
        let except = Audience {
            mode: AudienceMode::Except,
            jids: vec![B.into()],
        };
        assert_eq!(
            recipients(&contacts, &except, &[ME], plain).unwrap(),
            vec![A, C]
        );
        let only = Audience {
            mode: AudienceMode::Only,
            jids: vec![C.into(), A.into(), C.into()],
        };
        assert_eq!(
            recipients(&contacts, &only, &[ME], plain).unwrap(),
            vec![A, C]
        );
    }

    #[test]
    fn only_may_name_someone_outside_the_contacts() {
        let only = Audience {
            mode: AudienceMode::Only,
            jids: vec![B_LID.into()],
        };
        assert_eq!(recipients(&[], &only, &[ME], plain).unwrap(), vec![B_LID]);
    }

    #[test]
    fn except_matches_a_lid_through_its_number() {
        let pairs = vec![(B_LID.to_owned(), B.to_owned())];
        let except = Audience {
            mode: AudienceMode::Except,
            jids: vec![B_LID.into()],
        };
        let got = recipients(&[A.into(), B.into()], &except, &[], |a, b| {
            same_person(a, b, &pairs)
        })
        .unwrap();
        assert_eq!(got, vec![A]);
    }

    #[test]
    fn bad_audiences_are_refused() {
        let only = Audience {
            mode: AudienceMode::Only,
            jids: vec![],
        };
        assert_eq!(only.normalized(), Err(AudienceError::OnlyNeedsSomeone));
        let group = Audience {
            mode: AudienceMode::Except,
            jids: vec!["123-456@g.us".into()],
        };
        assert!(matches!(
            group.normalized(),
            Err(AudienceError::NotAPerson { .. })
        ));
        let everyone_out = Audience {
            mode: AudienceMode::Except,
            jids: vec![A.into()],
        };
        assert_eq!(
            recipients(&[A.into()], &everyone_out, &[], plain),
            Err(AudienceError::NoRecipients)
        );
        assert_eq!(
            recipients(&[ME.into()], &Audience::default(), &[ME], plain),
            Err(AudienceError::NoRecipients)
        );
        // "contacts" ignores a stale list.
        let stale = Audience {
            mode: AudienceMode::Contacts,
            jids: vec!["garbage".into()],
        };
        assert_eq!(stale.normalized(), Ok(Audience::default()));
    }

    #[test]
    fn a_blocked_contacts_updates_are_hidden_by_either_id() {
        let now = 5_000_000;
        let blocked = BlockSet::new([(B_LID, Some(B))]);
        assert!(!feed_shows(B, None, false, now, now, &blocked));
        assert!(!feed_shows("x@lid", Some(B_LID), false, now, now, &blocked));
        assert!(feed_shows(A, None, false, now, now, &blocked));
        // Mine stay; expired ones go whoever posted them.
        assert!(feed_shows(B, None, true, now, now, &blocked));
        assert!(!feed_shows(
            A,
            None,
            false,
            now - STATUS_LIFETIME_MS,
            now,
            &blocked
        ));
    }

    #[test]
    fn a_lid_only_author_gets_a_name_and_a_reply_chat() {
        // Named by push name, else the "WhatsApp user" label: never digits.
        let pushed = display_name(
            &NameInputs {
                push: Some("Deniz"),
                ..Default::default()
            },
            "WhatsApp user",
        );
        assert_eq!(
            (pushed.text.as_str(), pushed.tier),
            ("Deniz", NameTier::Push)
        );
        let nothing = display_name(&NameInputs::default(), "WhatsApp user");
        assert_eq!(nothing.text, "WhatsApp user");
        assert_eq!(reply_chat("77700000000002:3@lid").as_deref(), Some(B_LID));
        assert_eq!(
            reply_chat("100000000001:12@s.whatsapp.net").as_deref(),
            Some(A)
        );
        assert_eq!(reply_chat("status@broadcast"), None);
        assert_eq!(reply_chat("123-456@g.us"), None);
    }

    #[test]
    fn text_updates_are_trimmed_and_bounded() {
        assert_eq!(check_text("  hi  ").as_deref(), Ok("hi"));
        assert_eq!(check_text(" \n"), Err(TextError::Empty));
        assert_eq!(
            check_text(&"ş".repeat(MAX_TEXT_CHARS)).map(|t| t.chars().count()),
            Ok(700)
        );
        assert_eq!(
            check_text(&"ş".repeat(MAX_TEXT_CHARS + 1)),
            Err(TextError::TooLong)
        );
    }

    #[test]
    fn the_audience_wire_shape() {
        let text = serde_json::to_string(&Audience {
            mode: AudienceMode::Except,
            jids: vec![A.into()],
        })
        .unwrap();
        assert_eq!(text, format!(r#"{{"mode":"except","jids":["{A}"]}}"#));
        let back: Audience = serde_json::from_str(r#"{"mode":"contacts"}"#).unwrap();
        assert_eq!(back, Audience::default());
    }
}
