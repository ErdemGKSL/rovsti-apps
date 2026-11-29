//! The account and history (E6-WA R7). Gateway ops: `wa.status_post`, `wa.status_viewers`, `wa.status_revoke`,
//! `wa.status_reply`, `wa.blocklist`, `wa.block`, `wa.privacy`, `wa.privacy_set`, `wa.profile_set`,
//! `wa.media_reupload`, `wa.history_ask` and `wa.search_gateway` (hits with their snippet). Pure ops of
//! `rosty_core::wa_account`: `wa.privacy_page`, `wa.status_visible`, `wa.history_step`, `wa.media_retry_step` and
//! `wa.audience_check`.

use super::fixture::{case, named};
use super::rest::IdRef;
use super::{Call, Empty, Nothing, done};
use crate::envelope::FfiError;
use crate::op;
use crate::ops::registry::{Case, OpSpec};
use rosty_core::wa_account::history::{self, Cursor, Next, Row};
use rosty_core::wa_account::media_retry::{self, Effect, Retry};
use rosty_core::wa_account::privacy;
use rosty_core::wa_account::search::{self, Snippet};
use rosty_core::wa_account::status::{self, Audience, BlockSet};
use rosty_wa_proto::{
    BlockedContact, HistoryAsked, MediaReuploaded, PostStatus, PrivacyEntry, PrivacySettings,
    ProfileChange, SearchQuery, Sent, SetBlocked, StatusPosted, StatusReply, StatusViewer,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

const ADA: &str = "100000000081@s.whatsapp.net";
const BEN: &str = "100000000082@s.whatsapp.net";
const BEN_LID: &str = "777000000000082@lid";

pub(super) const OPS: &[OpSpec] = &[
    wa_op!(
        "wa.status_post",
        Call<PostStatus>,
        StatusPosted,
        status_post,
        || vec![
            case(
                json!({"kind": "text", "text": "Günaydın", "background_argb": 4278932372u32,
                "audience": {"mode": "except", "jids": [BEN_LID]}})
            ),
            named(
                "nobody",
                json!({"kind": "text", "text": "x", "audience": {"mode": "contacts", "jids": []}})
            ),
        ]
    ),
    wa_op!(
        "wa.status_viewers",
        Call<IdRef>,
        ViewersAns,
        status_viewers,
        || vec![case(json!({"id": "ST1"}))]
    ),
    wa_op!(
        "wa.status_revoke",
        Call<IdRef>,
        Empty,
        status_revoke,
        || vec![case(json!({"id": "ST1"}))]
    ),
    wa_op!(
        "wa.status_reply",
        Call<StatusReply>,
        Sent,
        status_reply,
        || vec![case(json!({"id": "S9", "text": "İyi tatiller"}))]
    ),
    wa_op!(
        "wa.blocklist",
        Call<Nothing>,
        BlocklistAns,
        blocklist,
        || vec![case(json!({}))]
    ),
    wa_op!("wa.block", Call<SetBlocked>, Empty, block, || vec![
        case(json!({"jid": BEN_LID, "block": true})),
        named(
            "refused",
            json!({"jid": "100000000083@s.whatsapp.net", "block": true})
        ),
    ]),
    wa_op!(
        "wa.privacy",
        Call<Nothing>,
        PrivacySettings,
        privacy_get,
        || vec![case(json!({}))]
    ),
    wa_op!(
        "wa.privacy_set",
        Call<PrivacyEntry>,
        Empty,
        privacy_set,
        || vec![case(json!({"category": "last", "value": "none"}))]
    ),
    wa_op!(
        "wa.profile_set",
        Call<ProfileChange>,
        Empty,
        profile_set,
        || vec![
            case(json!({"type": "name", "name": "Ayşe"})),
            named("picture_removed", json!({"type": "picture"})),
        ]
    ),
    wa_op!(
        "wa.media_reupload",
        Call<ReuploadReq>,
        MediaReuploaded,
        media_reupload,
        || vec![
            case(json!({"chat": ADA, "message_id": "P1"})),
            named("timeout", json!({"chat": ADA, "message_id": "P2"})),
        ]
    ),
    wa_op!(
        "wa.history_ask",
        Call<HistoryAskReq>,
        HistoryAsked,
        history_ask,
        || vec![case(json!({"jid": ADA, "count": 50}))]
    ),
    wa_op!(
        "wa.search_gateway",
        Call<SearchQuery>,
        GatewayHits,
        search_gateway,
        || vec![case(json!({"q": "ışık", "limit": 20}))]
    ),
    op!(
        "wa.privacy_page",
        PrivacyPageReq,
        PrivacyPage,
        privacy_page,
        privacy_page_cases
    ),
    op!(
        "wa.status_visible",
        VisibleReq,
        VisibleAns,
        status_visible,
        visible_cases
    ),
    op!(
        "wa.history_step",
        HistoryStepReq,
        HistoryStepAns,
        history_step,
        history_step_cases
    ),
    op!(
        "wa.media_retry_step",
        RetryStepReq,
        RetryStepAns,
        media_retry_step,
        retry_step_cases
    ),
    op!(
        "wa.audience_check",
        AudienceReq,
        AudienceAns,
        audience_check,
        audience_cases
    ),
];

#[derive(Serialize)]
struct ViewersAns {
    viewers: Vec<StatusViewer>,
}

#[derive(Serialize)]
struct BlocklistAns {
    blocked: Vec<BlockedContact>,
}

#[derive(Deserialize)]
struct ReuploadReq {
    chat: String,
    message_id: String,
}

#[derive(Deserialize)]
struct HistoryAskReq {
    jid: String,
    #[serde(default = "default_count")]
    count: u32,
}

fn default_count() -> u32 {
    history::ASK_COUNT
}

/// One gateway hit with its snippet, as the phone's own hits come.
#[derive(Serialize)]
struct GatewayHit {
    chat: String,
    id: String,
    ts: i64,
    from_me: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    sender: Option<String>,
    snippet: Snippet,
}

#[derive(Serialize)]
struct GatewayHits {
    hits: Vec<GatewayHit>,
    more: bool,
}

gateway_fn!(status_post, PostStatus => StatusPosted, |g, b| g.post_status(&b));
gateway_fn!(status_viewers, IdRef => ViewersAns, |g, b| g
    .status_viewers(b.id())
    .map(|viewers| ViewersAns { viewers }));
gateway_fn!(status_revoke, IdRef => Empty, |g, b| done(g.revoke_status(b.id())));
gateway_fn!(status_reply, StatusReply => Sent, |g, b| g.reply_status(&b));
gateway_fn!(blocklist, Nothing => BlocklistAns, |g, _b| g
    .blocklist()
    .map(|blocked| BlocklistAns { blocked }));
gateway_fn!(block, SetBlocked => Empty, |g, b| done(g.set_blocked(&b)));
gateway_fn!(privacy_get, Nothing => PrivacySettings, |g, _b| g.privacy());
gateway_fn!(privacy_set, PrivacyEntry => Empty, |g, b| done(g.set_privacy(&b)));
gateway_fn!(profile_set, ProfileChange => Empty, |g, b| done(g.set_profile(&b)));
gateway_fn!(media_reupload, ReuploadReq => MediaReuploaded, |g, b| g
    .reupload_media(&b.chat, &b.message_id));
gateway_fn!(history_ask, HistoryAskReq => HistoryAsked, |g, b| g.ask_history(&b.jid, b.count));
gateway_fn!(search_gateway, SearchQuery => GatewayHits, |g, b| g.search(&b).map(|page| {
    let terms = search::terms(&b.q);
    GatewayHits {
        hits: page
            .hits
            .into_iter()
            .map(|h| GatewayHit {
                snippet: search::snippet(&h.text, &terms),
                chat: h.chat,
                id: h.id,
                ts: h.ts_ms,
                from_me: h.from_me,
                sender: h.sender,
            })
            .collect(),
        more: page.more,
    }
}));

// ---- wa.privacy_page

#[derive(Deserialize)]
struct PrivacyPageReq {
    /// What `wa.privacy` answered.
    #[serde(default)]
    settings: Vec<PrivacyEntry>,
}

#[derive(Serialize)]
struct PrivacyPage {
    rows: Vec<privacy::Row>,
    /// I see other people's last seen (not while mine is "nobody").
    sees_last_seen: bool,
    /// I see other people's online state.
    sees_online: bool,
}

fn privacy_page(req: PrivacyPageReq) -> Result<PrivacyPage, FfiError> {
    let pairs: Vec<(String, String)> = req
        .settings
        .into_iter()
        .map(|e| (e.category, e.value))
        .collect();
    let value = |cat: privacy::Category| {
        pairs
            .iter()
            .find(|(c, _)| c == cat.wire())
            .and_then(|(_, v)| privacy::Value::from_wire(v))
    };
    let last = value(privacy::Category::LastSeen);
    Ok(PrivacyPage {
        rows: privacy::page(&pairs),
        sees_last_seen: privacy::sees_others_last_seen(last),
        sees_online: privacy::sees_others_online(value(privacy::Category::Online), last),
    })
}

fn privacy_page_cases() -> Vec<Case> {
    vec![
        Case::new(json!({"settings": [
            {"category": "last", "value": "none"}, {"category": "online", "value": "match_last_seen"},
            {"category": "profile", "value": "contact_blacklist"}, {"category": "status", "value": "contacts"},
            {"category": "groupadd", "value": "all"}, {"category": "readreceipts", "value": "none"}]})),
        Case::named("empty", json!({"settings": []})),
    ]
}

// ---- wa.status_visible

#[derive(Deserialize)]
struct VisibleItem {
    author: String,
    #[serde(default)]
    author_alt: Option<String>,
    #[serde(default)]
    from_me: bool,
    timestamp_ms: i64,
}

#[derive(Deserialize)]
struct VisibleReq {
    items: Vec<VisibleItem>,
    /// The blocklist as stored (`wa_sync.blocked_read`).
    #[serde(default)]
    blocked: Vec<BlockedContact>,
    now_ms: i64,
}

#[derive(Serialize)]
struct VisibleAns {
    /// Per item, in order: shown in the feed.
    shown: Vec<bool>,
}

fn status_visible(req: VisibleReq) -> Result<VisibleAns, FfiError> {
    let blocked = BlockSet::new(
        req.blocked
            .iter()
            .map(|b| (b.jid.as_str(), b.jid_alt.as_deref())),
    );
    Ok(VisibleAns {
        shown: req
            .items
            .iter()
            .map(|i| {
                status::feed_shows(
                    &i.author,
                    i.author_alt.as_deref(),
                    i.from_me,
                    i.timestamp_ms,
                    req.now_ms,
                    &blocked,
                )
            })
            .collect(),
    })
}

fn visible_cases() -> Vec<Case> {
    let now = 1_790_000_000_000_i64;
    vec![Case::new(json!({"now_ms": now,
        "blocked": [{"jid": BEN_LID, "jid_alt": BEN}],
        "items": [
            {"author": ADA, "timestamp_ms": now - 1000},
            {"author": BEN, "timestamp_ms": now - 1000},
            {"author": ADA, "timestamp_ms": now - status::STATUS_LIFETIME_MS},
            {"author": "me@s.whatsapp.net", "from_me": true, "timestamp_ms": now - 5}]}))]
}

// ---- wa.history_step

#[derive(Deserialize)]
struct HistoryStepReq {
    #[serde(default)]
    cursor: Cursor,
    #[serde(default)]
    event: Option<history::Event>,
    /// A store or gateway page is out.
    #[serde(default)]
    loading: bool,
}

#[derive(Serialize)]
struct HistoryStepAns {
    cursor: Cursor,
    next: Next,
    row: Row,
}

fn history_step(req: HistoryStepReq) -> Result<HistoryStepAns, FfiError> {
    let cursor = match req.event {
        Some(event) => req.cursor.step(event),
        None => req.cursor,
    };
    Ok(HistoryStepAns {
        next: cursor.next(),
        row: cursor.row(req.loading),
        cursor,
    })
}

fn history_step_cases() -> Vec<Case> {
    vec![
        Case::new(
            json!({"cursor": {"store_done": true, "gateway_done": true, "phone_start": false,
            "silent": false}, "event": {"type": "asked", "now_ms": 1000}, "loading": false}),
        ),
        Case::named(
            "silent",
            json!({"cursor": {"store_done": true, "gateway_done": true, "phone_start": false,
            "asked_ms": 1000, "silent": false}, "event": {"type": "tick", "now_ms": 31000}, "loading": false}),
        ),
        Case::named(
            "start",
            json!({"cursor": {"store_done": true, "gateway_done": true, "phone_start": false,
            "asked_ms": 1000, "silent": false}, "event": {"type": "answered", "older": 0}, "loading": false}),
        ),
    ]
}

// ---- wa.media_retry_step

#[derive(Deserialize)]
struct RetryStepReq {
    #[serde(default)]
    retry: Retry,
    event: media_retry::Event,
}

#[derive(Serialize)]
struct RetryStepAns {
    retry: Retry,
    effect: Effect,
    busy: bool,
    can_retry: bool,
}

fn media_retry_step(req: RetryStepReq) -> Result<RetryStepAns, FfiError> {
    let (retry, effect) = req.retry.step(req.event);
    Ok(RetryStepAns {
        busy: retry.busy(),
        can_retry: retry.can_retry(),
        retry,
        effect,
    })
}

fn retry_step_cases() -> Vec<Case> {
    vec![
        Case::new(json!({"retry": {"phase": "idle", "asks": 0},
            "event": {"type": "download_failed", "expired": true, "now_ms": 1000}})),
        Case::named(
            "timeout",
            json!({"retry": {"phase": "asking", "since_ms": 1000, "asks": 1},
            "event": {"type": "tick", "now_ms": 46000}}),
        ),
        Case::named(
            "ok",
            json!({"retry": {"phase": "asking", "since_ms": 1000, "asks": 1},
            "event": {"type": "answered", "answer": "ok"}}),
        ),
    ]
}

// ---- wa.audience_check

#[derive(Deserialize)]
struct AudienceReq {
    audience: Audience,
}

#[derive(Serialize)]
struct AudienceAns {
    /// The cleaned audience, or `None` with `error` when it cannot be posted to.
    #[serde(skip_serializing_if = "Option::is_none")]
    audience: Option<Audience>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<status::AudienceError>,
}

fn audience_check(req: AudienceReq) -> Result<AudienceAns, FfiError> {
    Ok(match req.audience.normalized() {
        Ok(audience) => AudienceAns {
            audience: Some(audience),
            error: None,
        },
        Err(error) => AudienceAns {
            audience: None,
            error: Some(error),
        },
    })
}

fn audience_cases() -> Vec<Case> {
    vec![
        Case::new(
            json!({"audience": {"mode": "only", "jids": [ADA, ADA, "100000000082:3@s.whatsapp.net"]}}),
        ),
        Case::named("nobody", json!({"audience": {"mode": "only", "jids": []}})),
    ]
}
