//! The account and its history on the wire (E6-WA R7): posting status updates and their viewers, the blocklist,
//! privacy settings, my profile, re-uploading expired media, asking my phone for older history, and searching the
//! gateway's store. Every type here is new; older apps never send them and older gateways answer 404.

pub use rosty_core::wa_account::status::{Audience, AudienceMode};

fn is_false(b: &bool) -> bool {
    !*b
}

/// Media one update may carry once decoded (the gateway's own media limit applies too).
pub const MAX_STATUS_MEDIA_BYTES: usize = 16 * 1024 * 1024;

/// Most hits one gateway search page answers.
pub const MAX_SEARCH_HITS: u32 = 50;

/// The longest gateway search query, in bytes.
pub const MAX_SEARCH_QUERY_BYTES: usize = 256;

/// What kind of update to post.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PostKind {
    #[default]
    Text,
    Image,
    Video,
}

/// `POST /v1/statuses`: a new update of mine.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PostStatus {
    pub kind: PostKind,
    /// The text of a text update, or the caption of a photo or video.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Background of a text update, `0xAARRGGBB`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_argb: Option<u32>,
    /// WhatsApp's font number of a text update.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<u32>,
    /// The photo or video, base64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_b64: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime: Option<String>,
    /// Length of a video, in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u32>,
    /// A small JPEG preview, base64 (made on the phone).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_b64: Option<String>,
    #[serde(default)]
    pub audience: Audience,
}

/// What a post answers.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StatusPosted {
    pub id: String,
    pub timestamp_ms: i64,
    /// How many people it went to.
    pub recipients: u32,
}

/// `POST /v1/statuses/reply`: a reply to someone's update, in their 1:1 chat with the update quoted.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StatusReply {
    pub id: String,
    pub text: String,
}

/// One person who viewed an update of mine (`GET /v1/statuses/{id}/viewers`).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StatusViewer {
    pub jid: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jid_alt: Option<String>,
    pub viewed_ms: i64,
}

/// One blocked person (`GET /v1/blocklist`).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BlockedContact {
    /// As WhatsApp lists it (a LID today).
    pub jid: String,
    /// The other id, when the gateway knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jid_alt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_ms: Option<i64>,
}

/// `POST /v1/blocklist`: block or unblock a person.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SetBlocked {
    pub jid: String,
    pub block: bool,
}

/// One privacy setting, by WhatsApp's wire words (`last`, `contacts`, ...); words this build does not know are
/// passed through.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PrivacyEntry {
    pub category: String,
    pub value: String,
}

/// `GET /v1/privacy`.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PrivacySettings {
    #[serde(default)]
    pub settings: Vec<PrivacyEntry>,
}

impl PrivacySettings {
    /// The settings as `(category, value)` pairs.
    pub fn pairs(&self) -> Vec<(String, String)> {
        self.settings
            .iter()
            .map(|e| (e.category.clone(), e.value.clone()))
            .collect()
    }
}

/// `POST /v1/profile`: a change to my own profile.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProfileChange {
    /// My name (push name).
    Name { name: String },
    /// My about text (empty clears it).
    About { about: String },
    /// My picture: a JPEG, base64; none removes it.
    Picture {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        jpeg_b64: Option<String>,
    },
}

/// What a re-upload of expired media came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReuploadState {
    /// The sender's phone uploaded it again: download it.
    Ok,
    /// The phone no longer has the file.
    NotFound,
    /// The phone refused, or the answer could not be read.
    Failed,
    /// No answer in time.
    Timeout,
    /// A state a newer gateway reports.
    #[serde(other)]
    Other,
}

/// `POST /v1/messages/{message_id}/media/reupload?chat=`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MediaReuploaded {
    pub state: ReuploadState,
}

/// The `reason` of a media download whose link expired on WhatsApp's servers.
pub const REASON_MEDIA_EXPIRED: &str = "media_expired";

/// `POST /v1/chats/{jid}/history`: ask my phone for older messages of a chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AskHistory {
    pub count: u32,
}

/// What asking for older history did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryAskState {
    /// The request went to the phone; the answer comes as `HistorySynced {sync_type: on_demand, chat}`.
    Asked,
    /// The gateway stores no message of the chat to ask from.
    NoAnchor,
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HistoryAsked {
    pub state: HistoryAskState,
}

/// One message the gateway's search found.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SearchHit {
    pub chat: String,
    pub id: String,
    pub ts_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sender: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub from_me: bool,
    pub text: String,
}

/// `GET /v1/search?q=&chat=&before_ms=&limit=`: newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SearchHits {
    #[serde(default)]
    pub hits: Vec<SearchHit>,
    /// More hits are older than the last one (ask again with its `ts_ms` as `before_ms`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub more: bool,
}

/// The query string of a gateway search.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SearchQuery {
    pub q: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_post_reads_its_minimal_form() {
        let post: PostStatus = serde_json::from_str(r#"{"kind":"text","text":"Merhaba"}"#).unwrap();
        assert_eq!(post.audience.mode, AudienceMode::Contacts);
        let back = serde_json::to_string(&post).unwrap();
        assert_eq!(
            back,
            r#"{"kind":"text","text":"Merhaba","audience":{"mode":"contacts","jids":[]}}"#
        );
    }

    #[test]
    fn profile_changes_are_tagged() {
        let name = ProfileChange::Name { name: "Ada".into() };
        assert_eq!(
            serde_json::to_string(&name).unwrap(),
            r#"{"type":"name","name":"Ada"}"#
        );
        let remove: ProfileChange = serde_json::from_str(r#"{"type":"picture"}"#).unwrap();
        assert_eq!(remove, ProfileChange::Picture { jpeg_b64: None });
    }

    #[test]
    fn unknown_states_from_a_newer_gateway_are_read() {
        let r: MediaReuploaded = serde_json::from_str(r#"{"state":"queued"}"#).unwrap();
        assert_eq!(r.state, ReuploadState::Other);
        let h: HistoryAsked = serde_json::from_str(r#"{"state":"asked"}"#).unwrap();
        assert_eq!(h.state, HistoryAskState::Asked);
        let hits: SearchHits = serde_json::from_str(r#"{}"#).unwrap();
        assert!(hits.hits.is_empty() && !hits.more);
    }
}
