//! Routes for the account and its history (E6-WA R7): posting status updates, their viewers, deleting and replying
//! to them; the blocklist; privacy settings; my profile; re-uploading expired media; asking my phone for older
//! history; searching the gateway's store.

use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use rosty_core::wa_account::{privacy, profile, search, status};
use rosty_wa_proto::api::routes as r;
use rosty_wa_proto::{
    AskHistory, BlockedContact, HistoryAskState, HistoryAsked, MAX_SEARCH_HITS,
    MAX_SEARCH_QUERY_BYTES, MAX_STATUS_MEDIA_BYTES, MediaReuploaded, PostKind, PostStatus,
    PrivacyEntry, PrivacySettings, ProfileChange, SearchHits, SearchQuery, Sent, SetBlocked,
    StatusItem, StatusKind, StatusMedia, StatusPosted, StatusReply, StatusViewer, decode_b64,
};
use serde::Deserialize;

use crate::AppState;
use crate::auth::Authed;
use crate::driver::{ProfileEdit, ReuploadTarget, StatusPost, StatusReplyOut};
use crate::error::HttpError;
use crate::now_ms;
use crate::routes::check_jid;
use crate::store::{SEARCH_SCAN_ROWS, StoredStatus};

type ApiResult<T> = Result<T, HttpError>;

/// A post carries its file in base64 (a third larger) and a small preview.
const POST_BODY_LIMIT: usize = MAX_STATUS_MEDIA_BYTES / 3 * 4 + 512 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(r::STATUS_VIEWERS, get(viewers))
        .route(r::STATUS_REVOKE, post(revoke))
        .route(r::STATUS_REPLY, post(reply))
        .route(r::BLOCKLIST, get(blocklist).post(set_blocked))
        .route(r::PRIVACY, get(privacy_settings).post(set_privacy))
        .route(r::PROFILE, post(set_profile))
        .route(r::MEDIA_REUPLOAD, post(reupload))
        .route(r::CHAT_HISTORY, post(ask_history))
        .route(r::SEARCH, get(search_store))
}

/// The post route, on the status list's path (see `status_routes`).
pub fn post_route() -> axum::routing::MethodRouter<AppState> {
    post(post_status).layer(DefaultBodyLimit::max(POST_BODY_LIMIT))
}

fn bad(e: impl std::fmt::Display) -> HttpError {
    HttpError::bad_request(e.to_string())
}

fn media_of(b64: Option<&str>, max: usize) -> ApiResult<Option<Vec<u8>>> {
    let Some(text) = b64.filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    let bytes = decode_b64(text).ok_or_else(|| HttpError::bad_request("not base64"))?;
    if bytes.is_empty() || bytes.len() > max {
        return Err(HttpError::bad_request("the file is empty or too large"));
    }
    Ok(Some(bytes))
}

/// A checked post: the text, the media, and who it goes to.
async fn checked_post(state: &AppState, auth: &Authed, req: PostStatus) -> ApiResult<StatusPost> {
    let max = state.config().max_media_bytes.min(MAX_STATUS_MEDIA_BYTES);
    let media = media_of(req.media_b64.as_deref(), max)?;
    let thumbnail = media_of(
        req.thumbnail_b64.as_deref(),
        crate::store::MAX_THUMBNAIL_BYTES,
    )?;
    let text = match req.kind {
        PostKind::Text => {
            Some(status::check_text(req.text.as_deref().unwrap_or_default()).map_err(bad)?)
        }
        PostKind::Image | PostKind::Video => {
            if media.is_none() {
                return Err(HttpError::bad_request(
                    "a photo or video update needs its file",
                ));
            }
            let mime = req.mime.as_deref().unwrap_or_default();
            let prefix = if req.kind == PostKind::Image {
                "image/"
            } else {
                "video/"
            };
            if !mime.starts_with(prefix) {
                return Err(HttpError::bad_request(
                    "the mime type does not match the kind",
                ));
            }
            req.text
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_owned)
        }
    };
    let audience = req.audience.normalized().map_err(bad)?;
    let contacts = state.store().contact_jids(auth.instance.clone()).await?;
    // Listed LIDs are compared with the contacts (numbers) through the pairs the gateway learned.
    let mut pairs = Vec::new();
    for jid in audience.jids.iter().filter(|j| j.ends_with("@lid")) {
        if let Some(pn) = state
            .store()
            .pn_of_lid(auth.instance.clone(), jid.clone())
            .await?
        {
            pairs.push((jid.clone(), pn));
        }
    }
    let own = state.store().own_jid(auth.instance.clone()).await?;
    let own: Vec<&str> = own.iter().map(String::as_str).collect();
    let recipients = status::recipients(&contacts, &audience, &own, |a, b| {
        status::same_person(a, b, &pairs)
    })
    .map_err(bad)?;
    Ok(StatusPost {
        kind: req.kind,
        text,
        background_argb: req.background_argb,
        font: req.font,
        media,
        mime: req.mime,
        seconds: req.seconds,
        thumbnail,
        recipients,
    })
}

async fn post_status(
    State(state): State<AppState>,
    auth: Authed,
    Json(req): Json<PostStatus>,
) -> ApiResult<Json<StatusPosted>> {
    let post = checked_post(&state, &auth, req).await?;
    let sent = state
        .driver()
        .post_status(&auth.instance, post.clone())
        .await?;
    let own = state
        .store()
        .own_jid(auth.instance.clone())
        .await?
        .into_iter()
        .next()
        .unwrap_or_default();
    let kind = match post.kind {
        PostKind::Text => StatusKind::Text,
        PostKind::Image => StatusKind::Image,
        PostKind::Video => StatusKind::Video,
    };
    let media = post.media.as_ref().map(|m| StatusMedia {
        mime: post.mime.clone().unwrap_or_default(),
        size: m.len() as u64,
        seconds: post.seconds,
        thumbnail: post.thumbnail.is_some(),
        ..Default::default()
    });
    let item = StatusItem {
        id: sent.id.clone(),
        author: own.clone(),
        from_me: true,
        timestamp_ms: sent.timestamp_ms,
        kind,
        text: post.text.clone(),
        background_argb: post.background_argb,
        font: post.font,
        media,
        viewed: true,
        ..Default::default()
    };
    let count = post.recipients.len() as u32;
    state
        .sink(&auth.instance)
        .emit_status(StoredStatus {
            item,
            participant: own,
            raw_proto: sent.raw_proto,
            thumbnail: post.thumbnail,
        })
        .await;
    state
        .store()
        .set_status_recipients(auth.instance.clone(), sent.id.clone(), post.recipients)
        .await?;
    Ok(Json(StatusPosted {
        id: sent.id,
        timestamp_ms: sent.timestamp_ms,
        recipients: count,
    }))
}

async fn viewers(
    State(state): State<AppState>,
    auth: Authed,
    Path(id): Path<String>,
) -> ApiResult<Json<Vec<StatusViewer>>> {
    state
        .store()
        .status_viewers(auth.instance, id, now_ms())
        .await?
        .map(Json)
        .ok_or_else(|| HttpError::not_found("no such update of mine"))
}

async fn revoke(
    State(state): State<AppState>,
    auth: Authed,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    let recipients = state
        .store()
        .status_recipients(auth.instance.clone(), id.clone())
        .await?
        .ok_or_else(|| HttpError::not_found("no update of mine posted through this gateway"))?;
    state
        .driver()
        .revoke_status(&auth.instance, id.clone(), recipients)
        .await?;
    state.sink(&auth.instance).revoke_status(&id).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn reply(
    State(state): State<AppState>,
    auth: Authed,
    Json(req): Json<StatusReply>,
) -> ApiResult<Json<Sent>> {
    let text = req.text.trim();
    if text.is_empty() || text.len() > 65_536 {
        return Err(HttpError::bad_request("the reply is empty or too long"));
    }
    let (item, raw) = state
        .store()
        .status_source(auth.instance.clone(), req.id.clone(), now_ms())
        .await?
        .ok_or_else(|| HttpError::not_found("no such status update"))?;
    if item.from_me {
        return Err(HttpError::bad_request(
            "a reply goes to someone else's update",
        ));
    }
    let chat = status::reply_chat(&item.author)
        .ok_or_else(|| HttpError::bad_request("the author is not a person"))?;
    let targets = state
        .store()
        .status_targets(auth.instance.clone(), vec![req.id.clone()], now_ms())
        .await?;
    let participant = targets
        .first()
        .map_or_else(|| item.author.clone(), |t| t.participant.clone());
    let sent = state
        .driver()
        .reply_status(
            &auth.instance,
            StatusReplyOut {
                chat,
                participant,
                status_id: req.id,
                text: text.to_owned(),
                quoted_text: if raw.is_some() {
                    None
                } else {
                    item.text.clone()
                },
                quoted_raw: raw,
            },
        )
        .await?;
    Ok(Json(sent))
}

async fn blocklist(
    State(state): State<AppState>,
    auth: Authed,
) -> ApiResult<Json<Vec<BlockedContact>>> {
    let mut list = state.driver().blocklist(&auth.instance).await?;
    for entry in &mut list {
        if entry.jid_alt.is_none() && entry.jid.ends_with("@lid") {
            entry.jid_alt = state
                .store()
                .pn_of_lid(auth.instance.clone(), entry.jid.clone())
                .await?;
        }
    }
    Ok(Json(list))
}

async fn set_blocked(
    State(state): State<AppState>,
    auth: Authed,
    Json(req): Json<SetBlocked>,
) -> ApiResult<StatusCode> {
    check_jid(&req.jid)?;
    if status::reply_chat(&req.jid).is_none() {
        return Err(HttpError::bad_request("only a person can be blocked"));
    }
    state
        .driver()
        .set_blocked(&auth.instance, req.jid, req.block)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn privacy_settings(
    State(state): State<AppState>,
    auth: Authed,
) -> ApiResult<Json<PrivacySettings>> {
    let settings = state.driver().privacy(&auth.instance).await?;
    Ok(Json(PrivacySettings { settings }))
}

async fn set_privacy(
    State(state): State<AppState>,
    auth: Authed,
    Json(req): Json<PrivacyEntry>,
) -> ApiResult<StatusCode> {
    privacy::check_change(&req.category, &req.value).map_err(bad)?;
    state.driver().set_privacy(&auth.instance, req).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn set_profile(
    State(state): State<AppState>,
    auth: Authed,
    Json(req): Json<ProfileChange>,
) -> ApiResult<StatusCode> {
    let edit = match req {
        ProfileChange::Name { name } => ProfileEdit::Name(profile::check_name(&name).map_err(bad)?),
        ProfileChange::About { about } => {
            ProfileEdit::About(profile::check_about(&about).map_err(bad)?)
        }
        ProfileChange::Picture { jpeg_b64 } => {
            let jpeg = jpeg_b64
                .as_deref()
                .filter(|t| !t.is_empty())
                .map(|t| decode_b64(t).ok_or_else(|| HttpError::bad_request("not base64")))
                .transpose()?;
            if let Some(jpeg) = &jpeg {
                profile::check_picture(jpeg.len()).map_err(bad)?;
            }
            ProfileEdit::Picture(jpeg)
        }
    };
    let name = match &edit {
        ProfileEdit::Name(name) => Some(name.clone()),
        _ => None,
    };
    state.driver().set_profile(&auth.instance, edit).await?;
    if let Some(name) = name {
        state
            .store()
            .set_push_name(auth.instance.clone(), name)
            .await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct ChatQuery {
    chat: String,
}

async fn reupload(
    State(state): State<AppState>,
    auth: Authed,
    Path(message_id): Path<String>,
    Query(query): Query<ChatQuery>,
) -> ApiResult<Json<MediaReuploaded>> {
    check_jid(&query.chat)?;
    let (raw, from_me, sender) = state
        .store()
        .raw_message(
            auth.instance.clone(),
            query.chat.clone(),
            message_id.clone(),
        )
        .await?
        .ok_or_else(|| HttpError::not_found("no such message"))?;
    let raw = raw.ok_or_else(|| HttpError::not_found("the media of this message is not kept"))?;
    let (reupload_state, fresh) = state
        .driver()
        .reupload_media(
            &auth.instance,
            ReuploadTarget {
                chat: query.chat.clone(),
                id: message_id.clone(),
                from_me,
                participant: sender.filter(|_| query.chat.ends_with("@g.us")),
                raw_proto: raw,
            },
        )
        .await?;
    if let Some(fresh) = fresh {
        state
            .store()
            .replace_raw_proto(auth.instance, query.chat, message_id, fresh)
            .await?;
    }
    Ok(Json(MediaReuploaded {
        state: reupload_state,
    }))
}

async fn ask_history(
    State(state): State<AppState>,
    auth: Authed,
    Path(jid): Path<String>,
    Json(req): Json<AskHistory>,
) -> ApiResult<Json<HistoryAsked>> {
    check_jid(&jid)?;
    let count = req.count.clamp(1, 200);
    let Some(anchor) = state
        .store()
        .history_anchor(auth.instance.clone(), jid.clone())
        .await?
    else {
        return Ok(Json(HistoryAsked {
            state: HistoryAskState::NoAnchor,
        }));
    };
    let anchor_ms = anchor.ts_ms;
    state
        .driver()
        .ask_history(&auth.instance, jid.clone(), anchor, count)
        .await?;
    state.sink(&auth.instance).note_history_ask(&jid, anchor_ms);
    Ok(Json(HistoryAsked {
        state: HistoryAskState::Asked,
    }))
}

async fn search_store(
    State(state): State<AppState>,
    auth: Authed,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Json<SearchHits>> {
    if query.q.len() > MAX_SEARCH_QUERY_BYTES {
        return Err(HttpError::bad_request("the query is too long"));
    }
    let terms = search::terms(&query.q);
    if terms.is_empty() {
        return Err(HttpError::bad_request("the query has no words"));
    }
    if let Some(chat) = &query.chat {
        check_jid(chat)?;
    }
    let limit = query
        .limit
        .unwrap_or(MAX_SEARCH_HITS)
        .clamp(1, MAX_SEARCH_HITS) as usize;
    let page = state
        .store()
        .search_messages(
            auth.instance,
            terms,
            query.chat,
            query.before_ms,
            limit,
            SEARCH_SCAN_ROWS,
        )
        .await?;
    Ok(Json(SearchHits {
        hits: page.hits,
        more: page.more,
    }))
}

const _: () = assert!(POST_BODY_LIMIT > MAX_STATUS_MEDIA_BYTES / 3 * 4);
