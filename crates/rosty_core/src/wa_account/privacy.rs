//! Privacy settings: the categories and values WhatsApp knows (`wacore` `iq/privacy.rs` `PrivacyCategory`,
//! `PrivacyValue`, `is_valid_value`), which of them Rosty offers, and the reciprocity rules (my last seen hidden: I
//! see nobody's).
//!
//! "My contacts except..." (`contact_blacklist`) is shown when WhatsApp reports it but never offered: the library
//! cannot read the list nor the hash a change needs.

use serde::{Deserialize, Serialize};

/// A privacy category, by its wire word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Category {
    /// Last seen (`last`).
    #[serde(rename = "last")]
    LastSeen,
    /// Online (`online`).
    #[serde(rename = "online")]
    Online,
    /// Profile photo (`profile`).
    #[serde(rename = "profile")]
    Photo,
    /// About (`status`: the about text, not status updates).
    #[serde(rename = "status")]
    About,
    /// Who can add me to groups (`groupadd`).
    #[serde(rename = "groupadd")]
    Groups,
    /// Read receipts (`readreceipts`).
    #[serde(rename = "readreceipts")]
    ReadReceipts,
    /// Who can call me (`calladd`): read, not offered.
    #[serde(rename = "calladd")]
    Calls,
    /// Who can message me (`messages`): read, not offered.
    #[serde(rename = "messages")]
    Messages,
    /// Defense mode (`defense`): read, not offered.
    #[serde(rename = "defense")]
    Defense,
}

/// A privacy value, by its wire word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    All,
    Contacts,
    ContactBlacklist,
    None,
    MatchLastSeen,
    Known,
    Off,
    OnStandard,
}

/// The categories the privacy page shows, in its order.
pub const OFFERED: [Category; 6] = [
    Category::LastSeen,
    Category::Online,
    Category::Photo,
    Category::About,
    Category::Groups,
    Category::ReadReceipts,
];

impl Category {
    /// The wire word.
    #[must_use]
    pub fn wire(self) -> &'static str {
        match self {
            Self::LastSeen => "last",
            Self::Online => "online",
            Self::Photo => "profile",
            Self::About => "status",
            Self::Groups => "groupadd",
            Self::ReadReceipts => "readreceipts",
            Self::Calls => "calladd",
            Self::Messages => "messages",
            Self::Defense => "defense",
        }
    }

    /// The category of a wire word; `None` for a word this build does not know.
    #[must_use]
    pub fn from_wire(word: &str) -> Option<Self> {
        [
            Self::LastSeen,
            Self::Online,
            Self::Photo,
            Self::About,
            Self::Groups,
            Self::ReadReceipts,
            Self::Calls,
            Self::Messages,
            Self::Defense,
        ]
        .into_iter()
        .find(|c| c.wire() == word)
    }

    /// Every value WhatsApp accepts for the category (the library's `is_valid_value`).
    #[must_use]
    pub fn valid(self) -> &'static [Value] {
        match self {
            Self::LastSeen | Self::Photo | Self::About | Self::Groups => &[
                Value::All,
                Value::Contacts,
                Value::ContactBlacklist,
                Value::None,
            ],
            Self::ReadReceipts => &[Value::All, Value::None],
            Self::Online => &[Value::All, Value::MatchLastSeen],
            Self::Calls => &[Value::All, Value::Known, Value::Contacts],
            Self::Messages => &[Value::All, Value::Contacts],
            Self::Defense => &[Value::Off, Value::OnStandard],
        }
    }

    /// The values Rosty offers: the valid ones without `contact_blacklist`; nothing for a category not on the page.
    #[must_use]
    pub fn choices(self) -> Vec<Value> {
        if !OFFERED.contains(&self) {
            return Vec::new();
        }
        self.valid()
            .iter()
            .copied()
            .filter(|v| *v != Value::ContactBlacklist)
            .collect()
    }
}

impl Value {
    /// The wire word.
    #[must_use]
    pub fn wire(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Contacts => "contacts",
            Self::ContactBlacklist => "contact_blacklist",
            Self::None => "none",
            Self::MatchLastSeen => "match_last_seen",
            Self::Known => "known",
            Self::Off => "off",
            Self::OnStandard => "on_standard",
        }
    }

    /// The value of a wire word; `None` for a word this build does not know.
    #[must_use]
    pub fn from_wire(word: &str) -> Option<Self> {
        [
            Self::All,
            Self::Contacts,
            Self::ContactBlacklist,
            Self::None,
            Self::MatchLastSeen,
            Self::Known,
            Self::Off,
            Self::OnStandard,
        ]
        .into_iter()
        .find(|v| v.wire() == word)
    }
}

/// Why a change is refused.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PrivacyError {
    #[error("unknown privacy category {word}")]
    UnknownCategory { word: String },
    #[error("unknown privacy value {word}")]
    UnknownValue { word: String },
    /// A pair WhatsApp refuses, or one Rosty does not offer (`contact_blacklist`, a category off the page).
    #[error("{category} cannot be set to {value}")]
    NotOffered { category: String, value: String },
}

/// Checks a change asked for by wire words: a category on the page and one of its [`Category::choices`].
pub fn check_change(category: &str, value: &str) -> Result<(Category, Value), PrivacyError> {
    let cat = Category::from_wire(category).ok_or_else(|| PrivacyError::UnknownCategory {
        word: category.to_owned(),
    })?;
    let val = Value::from_wire(value).ok_or_else(|| PrivacyError::UnknownValue {
        word: value.to_owned(),
    })?;
    if !cat.choices().contains(&val) {
        return Err(PrivacyError::NotOffered {
            category: category.to_owned(),
            value: value.to_owned(),
        });
    }
    Ok((cat, val))
}

/// One row of the privacy page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Row {
    pub category: Category,
    /// The value WhatsApp reported; `None` when it reported none or a word this build does not know.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    /// What the row may be set to.
    pub choices: Vec<Value>,
    /// The value cannot be changed from here: "My contacts except..." set on the phone (changing it would lose the
    /// list), or "online" while last seen is "nobody" (WhatsApp then hides online too).
    pub locked: bool,
}

/// The privacy page from what WhatsApp reported (wire words; unknown ones ignored).
#[must_use]
pub fn page(reported: &[(String, String)]) -> Vec<Row> {
    let value_of = |cat: Category| {
        reported
            .iter()
            .find(|(c, _)| c == cat.wire())
            .and_then(|(_, v)| Value::from_wire(v))
    };
    let last = value_of(Category::LastSeen);
    OFFERED
        .into_iter()
        .map(|category| {
            let value = value_of(category);
            let locked = value == Some(Value::ContactBlacklist)
                || (category == Category::Online && last == Some(Value::None));
            Row {
                category,
                value,
                choices: category.choices(),
                locked,
            }
        })
        .collect()
}

/// Whether I see other people's last seen: not while mine is "nobody" (WhatsApp's reciprocity). Unknown counts as
/// seen.
#[must_use]
pub fn sees_others_last_seen(my_last_seen: Option<Value>) -> bool {
    my_last_seen != Some(Value::None)
}

/// Whether I see other people's online state: not while my online is "same as last seen" and my last seen is
/// "nobody".
#[must_use]
pub fn sees_others_online(my_online: Option<Value>, my_last_seen: Option<Value>) -> bool {
    !(my_online == Some(Value::MatchLastSeen) && my_last_seen == Some(Value::None))
}

/// Whether I see other people's read ticks in 1:1 chats: not while my read receipts are off (groups keep them).
#[must_use]
pub fn sees_others_read_receipts(my_receipts: Option<Value>, group: bool) -> bool {
    group || my_receipts != Some(Value::None)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect()
    }

    #[test]
    fn wire_words_round_trip() {
        for cat in
            OFFERED
                .into_iter()
                .chain([Category::Calls, Category::Messages, Category::Defense])
        {
            assert_eq!(Category::from_wire(cat.wire()), Some(cat));
            assert_eq!(
                serde_json::to_string(&cat).unwrap(),
                format!("\"{}\"", cat.wire())
            );
            for v in cat.valid() {
                assert_eq!(Value::from_wire(v.wire()), Some(*v));
                assert_eq!(
                    serde_json::to_string(v).unwrap(),
                    format!("\"{}\"", v.wire())
                );
            }
        }
        assert_eq!(Category::from_wire("nope"), None);
        assert_eq!(Value::from_wire("nope"), None);
    }

    #[test]
    fn the_offered_choices_mirror_the_library_without_the_blacklist() {
        use Value::*;
        assert_eq!(Category::LastSeen.choices(), vec![All, Contacts, None]);
        assert_eq!(Category::Online.choices(), vec![All, MatchLastSeen]);
        assert_eq!(Category::ReadReceipts.choices(), vec![All, None]);
        assert_eq!(Category::Groups.choices(), vec![All, Contacts, None]);
        assert!(Category::Calls.choices().is_empty());
        assert!(Category::LastSeen.valid().contains(&ContactBlacklist));
    }

    #[test]
    fn changes_are_checked() {
        assert_eq!(
            check_change("last", "none"),
            Ok((Category::LastSeen, Value::None))
        );
        assert_eq!(
            check_change("readreceipts", "all"),
            Ok((Category::ReadReceipts, Value::All))
        );
        assert!(matches!(
            check_change("readreceipts", "contacts"),
            Err(PrivacyError::NotOffered { .. })
        ));
        assert!(matches!(
            check_change("last", "contact_blacklist"),
            Err(PrivacyError::NotOffered { .. })
        ));
        assert!(matches!(
            check_change("calladd", "all"),
            Err(PrivacyError::NotOffered { .. })
        ));
        assert!(matches!(
            check_change("x", "all"),
            Err(PrivacyError::UnknownCategory { .. })
        ));
        assert!(matches!(
            check_change("last", "x"),
            Err(PrivacyError::UnknownValue { .. })
        ));
    }

    #[test]
    fn the_page_reads_what_whatsapp_reported() {
        let rows = page(&pairs(&[
            ("last", "none"),
            ("online", "match_last_seen"),
            ("profile", "contact_blacklist"),
            ("status", "contacts"),
            ("groupadd", "brand_new_word"),
            ("calladd", "known"),
        ]));
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0].value, Some(Value::None));
        assert!(!rows[0].locked);
        // Online follows a hidden last seen; a phone-made exception list is shown, not changed.
        assert!(rows[1].locked);
        assert!(rows[2].locked);
        assert_eq!(rows[2].value, Some(Value::ContactBlacklist));
        assert_eq!(rows[3].value, Some(Value::Contacts));
        assert_eq!(rows[4].value, None);
        assert_eq!(rows[5].value, None);
        assert_eq!(rows[5].category, Category::ReadReceipts);
    }

    #[test]
    fn nobody_for_my_last_seen_hides_everyones() {
        assert!(!sees_others_last_seen(Some(Value::None)));
        assert!(sees_others_last_seen(Some(Value::Contacts)));
        assert!(sees_others_last_seen(None));
        assert!(!sees_others_online(
            Some(Value::MatchLastSeen),
            Some(Value::None)
        ));
        assert!(sees_others_online(Some(Value::All), Some(Value::None)));
        assert!(!sees_others_read_receipts(Some(Value::None), false));
        assert!(sees_others_read_receipts(Some(Value::None), true));
    }
}
