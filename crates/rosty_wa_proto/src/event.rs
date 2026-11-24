//! Events the gateway pushes over `GET /v1/events`.

use crate::api::{
    HistorySyncType, InstanceStatus, MessageBody, Reaction, ScheduledText, TypingState, WaMessage,
};
use crate::call::{CallDirection, CallPhase};
use crate::meta::{ChatMeta, MessageMeta, WaProfile};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EventEnvelope {
    pub seq: u64,
    pub at_ms: i64,
    pub event: GatewayEvent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiptKind {
    Delivered,
    Read,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CallUpdate {
    pub call_id: String,
    pub peer: String,
    pub peer_name: Option<String>,
    pub direction: CallDirection,
    pub phase: CallPhase,
    pub is_video: bool,
    /// The other form of `peer` (its LID next to a phone-number JID, or the
    /// reverse), when the gateway knows it. Older gateways omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peer_alt: Option<String>,
}

/// One call as `GET /v1/calls` reports it: the latest [`CallUpdate`] plus the
/// gateway's wall-clock timestamps.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CallSummary {
    #[serde(flatten)]
    pub update: CallUpdate,
    /// Wall clock when the gateway first saw the call.
    pub started_ms: i64,
    /// Wall clock when the call ended; `None` while it is live.
    #[serde(default)]
    pub ended_ms: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GatewayEvent {
    Qr {
        payload: String,
        valid_for_ms: u64,
    },
    PairCode {
        code: String,
        valid_for_ms: u64,
    },
    State(InstanceStatus),
    Message(WaMessage),
    MessageUpdate {
        chat: String,
        id: String,
        reactions: Vec<Reaction>,
        read: bool,
    },
    Receipt {
        chat: String,
        ids: Vec<String>,
        kind: ReceiptKind,
    },
    Presence {
        jid: String,
        available: bool,
        last_seen_ms: Option<i64>,
        /// The other form of `jid`, when the gateway knows it. Older
        /// gateways omit it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        jid_alt: Option<String>,
    },
    Typing {
        chat: String,
        jid: String,
        state: TypingState,
        /// The other form of `jid` (who is typing), when the gateway knows
        /// it. Older gateways omit it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        jid_alt: Option<String>,
    },
    /// One chunk of WhatsApp's history sync was stored. `chats` is how many
    /// chats the chunk wrote and `progress` what WhatsApp said for the chunk
    /// (0 to 100 within its `sync_type`).
    HistorySynced {
        chats: u32,
        progress: Option<u32>,
        /// The kind of chunk. Older gateways omit it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sync_type: Option<HistorySyncType>,
        /// Messages of the chunk that were not stored before. Older gateways
        /// omit it (0).
        #[serde(default)]
        messages: u32,
        /// Time of the oldest message in the chunk (unix ms). Older gateways
        /// omit it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        oldest_ms: Option<i64>,
    },
    GroupChanged {
        jid: String,
    },
    /// E6-WA R7: my phone answered a request for older messages of `chat` (`POST /v1/chats/{jid}/history`);
    /// `older` of its messages are older than what the gateway had (0: the start of the chat). Older apps skip it.
    HistoryAnswered {
        chat: String,
        older: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        oldest_ms: Option<i64>,
    },
    Call(CallUpdate),
    /// A scheduled text was added, sent or failed. Older clients skip it.
    Scheduled(ScheduledText),
    /// The meta of a message is new or changed: a reply, ticks, an edit
    /// (`body` holds the new body, `meta.edit_history` the earlier texts), a
    /// delete for everyone (`meta.revoked`, `body` is `unsupported`; a gateway
    /// that keeps deleted messages adds `meta.deleted`, `deleted_at`,
    /// `deleted_by` and the kept content in `meta.original`), a star. Follows the `message` event of a new
    /// message whose meta is not empty. Older clients skip it.
    MessageMeta {
        chat: String,
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        body: Option<MessageBody>,
        meta: Box<MessageMeta>,
    },
    /// A message was deleted on my devices only. Older clients drop it; a
    /// gateway that keeps deleted messages still lists it, marked
    /// [`MessageMeta::deleted`], and says when and by whom here.
    MessageDeleted {
        chat: String,
        id: String,
        /// When it was deleted (unix ms). Older gateways leave it out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        deleted_at: Option<i64>,
        /// Who deleted it ([`crate::DELETED_BY_ME`]). Older gateways leave it out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        deleted_by: Option<String>,
    },
    /// Archive, pin, mute, unread mark or picture of a chat changed.
    ChatMeta {
        jid: String,
        meta: ChatMeta,
    },
    /// A chat was deleted on another device: drop it and its messages.
    ChatDeleted {
        jid: String,
    },
    /// A chat was cleared on another device: drop its messages, keep it.
    ChatCleared {
        jid: String,
    },
    /// A person's or group's push name, about text or picture changed. A new
    /// `picture_id` means cached picture bytes are stale.
    Profile(WaProfile),
    /// Status updates (stories) changed: one was posted, deleted, seen or
    /// expired. `author` is set when only that person's changed. Refetch
    /// `GET /v1/statuses`. Older clients skip it.
    StatusChanged {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        author: Option<String>,
    },
    /// A chat stored under a LID was merged into the phone-number chat of the
    /// same person: move local state (drafts, pins, mutes) from `from` to
    /// `into`, and refetch chats. Older clients skip it.
    ChatMerged {
        from: String,
        into: String,
    },
    /// The gateway learned that `lid` and `pn` are one person, or the pair
    /// changed (the LID now belongs to another number). The fields are those
    /// of [`crate::IdentityMapping`]; `GET /v1/identity/mappings` lists every
    /// pair for an app that was not listening. Older clients skip it.
    IdentityMapped {
        lid: String,
        pn: String,
        /// A [`crate::IdentitySource`] name.
        source: String,
        learned_ms: i64,
    },
    /// A contact moved from the number `old_pn` to `new_pn` (bare
    /// phone-number JIDs). The LIDs are there when WhatsApp sent them; they
    /// are usually the same one. Older clients skip it.
    IdentityNumberChanged {
        old_pn: String,
        new_pn: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        old_lid: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        new_lid: Option<String>,
    },
    /// Another WhatsApp account (own number) was linked to the instance. The
    /// gateway cleared everything it held for the account before (chats,
    /// messages, profiles, statuses, scheduled texts, identity pairs, cached
    /// media) and raised `InstanceStatus.account_epoch` before it sent this:
    /// drop the local copy too. The ids are bare phone-number JIDs. Older
    /// clients skip it.
    AccountChanged {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        old_pn: Option<String>,
        new_pn: String,
    },
    /// The first frame of every event socket: the id of this gateway process
    /// (`InstanceStatus.epoch`). Its `seq` is the point the socket starts
    /// from (the `after` it resumes, or the newest event), so it never moves
    /// a resume point forward past an event that was not sent. Older gateways
    /// do not send it; older clients skip it.
    Hello {
        epoch: String,
    },
    /// The client missed events; refetch chats. `epoch` is the id of this
    /// gateway process; older gateways omit it.
    Resync {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        epoch: Option<String>,
    },
    /// The key used for this socket was revoked.
    KeyRevoked,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::InstanceState;

    fn json(e: &GatewayEvent) -> String {
        serde_json::to_string(e).unwrap()
    }

    #[test]
    fn call_summary_flattens_update() {
        let s = CallSummary {
            update: CallUpdate {
                call_id: "c".into(),
                peer: "1@s.whatsapp.net".into(),
                peer_name: None,
                direction: CallDirection::In,
                phase: CallPhase::Ringing,
                is_video: false,
                peer_alt: None,
            },
            started_ms: 5,
            ended_ms: None,
        };
        let text = serde_json::to_string(&s).unwrap();
        assert!(text.contains(r#""call_id":"c""#) && text.contains(r#""started_ms":5"#));
        assert!(!text.contains("update"));
        assert_eq!(serde_json::from_str::<CallSummary>(&text).unwrap(), s);
        let no_end: CallSummary = serde_json::from_str(
            r#"{"call_id":"c","peer":"p","peer_name":null,"direction":"in","phase":"ringing","is_video":false,"started_ms":5}"#,
        )
        .unwrap();
        assert_eq!(no_end.ended_ms, None);
    }

    #[test]
    fn events_are_pinned() {
        let cases: Vec<(GatewayEvent, &str)> = vec![
            (
                GatewayEvent::Qr {
                    payload: "p".into(),
                    valid_for_ms: 20000,
                },
                r#"{"type":"qr","payload":"p","valid_for_ms":20000}"#,
            ),
            (
                GatewayEvent::PairCode {
                    code: "ABCD-1234".into(),
                    valid_for_ms: 1,
                },
                r#"{"type":"pair_code","code":"ABCD-1234","valid_for_ms":1}"#,
            ),
            (
                GatewayEvent::State(InstanceStatus {
                    instance_id: "i".into(),
                    state: InstanceState::LoggedOut,
                    own_jid: None,
                    push_name: None,
                    own_lid: None,
                    epoch: None,
                    account_epoch: None,
                    history: None,
                }),
                r#"{"type":"state","instance_id":"i","state":"logged_out","own_jid":null,"push_name":null}"#,
            ),
            (
                GatewayEvent::MessageUpdate {
                    chat: "c".into(),
                    id: "m".into(),
                    reactions: vec![],
                    read: true,
                },
                r#"{"type":"message_update","chat":"c","id":"m","reactions":[],"read":true}"#,
            ),
            (
                GatewayEvent::Receipt {
                    chat: "c".into(),
                    ids: vec!["a".into()],
                    kind: ReceiptKind::Read,
                },
                r#"{"type":"receipt","chat":"c","ids":["a"],"kind":"read"}"#,
            ),
            (
                GatewayEvent::Presence {
                    jid: "j".into(),
                    available: true,
                    last_seen_ms: Some(5),
                    jid_alt: None,
                },
                r#"{"type":"presence","jid":"j","available":true,"last_seen_ms":5}"#,
            ),
            (
                GatewayEvent::Typing {
                    chat: "c".into(),
                    jid: "j".into(),
                    state: TypingState::Recording,
                    jid_alt: None,
                },
                r#"{"type":"typing","chat":"c","jid":"j","state":"recording"}"#,
            ),
            (
                GatewayEvent::HistorySynced {
                    chats: 3,
                    progress: None,
                    sync_type: None,
                    messages: 0,
                    oldest_ms: None,
                },
                r#"{"type":"history_synced","chats":3,"progress":null,"messages":0}"#,
            ),
            (
                GatewayEvent::GroupChanged { jid: "g".into() },
                r#"{"type":"group_changed","jid":"g"}"#,
            ),
            (
                GatewayEvent::Call(CallUpdate {
                    call_id: "k".into(),
                    peer: "p".into(),
                    peer_name: None,
                    direction: CallDirection::In,
                    phase: CallPhase::Ringing,
                    is_video: false,
                    peer_alt: None,
                }),
                r#"{"type":"call","call_id":"k","peer":"p","peer_name":null,"direction":"in","phase":"ringing","is_video":false}"#,
            ),
            (
                GatewayEvent::Scheduled(ScheduledText {
                    id: "s".into(),
                    chat: "c".into(),
                    text: "t".into(),
                    send_at_ms: 9,
                    created_ms: 1,
                    state: crate::api::ScheduledState::Pending,
                }),
                r#"{"type":"scheduled","id":"s","chat":"c","text":"t","send_at_ms":9,"created_ms":1,"state":{"status":"pending"}}"#,
            ),
            (
                GatewayEvent::MessageMeta {
                    chat: "c".into(),
                    id: "m".into(),
                    body: None,
                    meta: Box::new(MessageMeta {
                        revoked: true,
                        ..Default::default()
                    }),
                },
                r#"{"type":"message_meta","chat":"c","id":"m","meta":{"revoked":true}}"#,
            ),
            (
                GatewayEvent::MessageMeta {
                    chat: "c".into(),
                    id: "m".into(),
                    body: Some(MessageBody::Text("new".into())),
                    meta: Box::new(MessageMeta {
                        edited_ms: Some(3),
                        ..Default::default()
                    }),
                },
                r#"{"type":"message_meta","chat":"c","id":"m","body":{"text":"new"},"meta":{"edited_ms":3}}"#,
            ),
            (
                GatewayEvent::MessageDeleted {
                    chat: "c".into(),
                    id: "m".into(),
                    deleted_at: None,
                    deleted_by: None,
                },
                r#"{"type":"message_deleted","chat":"c","id":"m"}"#,
            ),
            (
                GatewayEvent::MessageDeleted {
                    chat: "c".into(),
                    id: "m".into(),
                    deleted_at: Some(7),
                    deleted_by: Some("me".into()),
                },
                r#"{"type":"message_deleted","chat":"c","id":"m","deleted_at":7,"deleted_by":"me"}"#,
            ),
            (
                GatewayEvent::ChatMeta {
                    jid: "j".into(),
                    meta: ChatMeta {
                        archived: true,
                        ..Default::default()
                    },
                },
                r#"{"type":"chat_meta","jid":"j","meta":{"archived":true}}"#,
            ),
            (
                GatewayEvent::ChatDeleted { jid: "j".into() },
                r#"{"type":"chat_deleted","jid":"j"}"#,
            ),
            (
                GatewayEvent::ChatCleared { jid: "j".into() },
                r#"{"type":"chat_cleared","jid":"j"}"#,
            ),
            (
                GatewayEvent::Profile(WaProfile {
                    jid: "j".into(),
                    picture_id: Some("7".into()),
                    ..Default::default()
                }),
                r#"{"type":"profile","jid":"j","push_name":null,"contact_name":null,"about":null,"picture_id":"7","business":false,"verified_name":null,"fetched_ms":0}"#,
            ),
            (
                GatewayEvent::StatusChanged {
                    author: Some("a".into()),
                },
                r#"{"type":"status_changed","author":"a"}"#,
            ),
            (
                GatewayEvent::StatusChanged { author: None },
                r#"{"type":"status_changed"}"#,
            ),
            (
                GatewayEvent::ChatMerged {
                    from: "1@lid".into(),
                    into: "2@s.whatsapp.net".into(),
                },
                r#"{"type":"chat_merged","from":"1@lid","into":"2@s.whatsapp.net"}"#,
            ),
            (
                GatewayEvent::IdentityMapped {
                    lid: "1@lid".into(),
                    pn: "905550000001@s.whatsapp.net".into(),
                    source: "peer_message".into(),
                    learned_ms: 7,
                },
                r#"{"type":"identity_mapped","lid":"1@lid","pn":"905550000001@s.whatsapp.net","source":"peer_message","learned_ms":7}"#,
            ),
            (
                GatewayEvent::IdentityNumberChanged {
                    old_pn: "905550000001@s.whatsapp.net".into(),
                    new_pn: "905550000002@s.whatsapp.net".into(),
                    old_lid: None,
                    new_lid: None,
                },
                r#"{"type":"identity_number_changed","old_pn":"905550000001@s.whatsapp.net","new_pn":"905550000002@s.whatsapp.net"}"#,
            ),
            (
                GatewayEvent::IdentityNumberChanged {
                    old_pn: "905550000001@s.whatsapp.net".into(),
                    new_pn: "905550000002@s.whatsapp.net".into(),
                    old_lid: Some("1@lid".into()),
                    new_lid: Some("1@lid".into()),
                },
                r#"{"type":"identity_number_changed","old_pn":"905550000001@s.whatsapp.net","new_pn":"905550000002@s.whatsapp.net","old_lid":"1@lid","new_lid":"1@lid"}"#,
            ),
            (
                GatewayEvent::Presence {
                    jid: "905550000001@s.whatsapp.net".into(),
                    available: false,
                    last_seen_ms: None,
                    jid_alt: Some("1@lid".into()),
                },
                r#"{"type":"presence","jid":"905550000001@s.whatsapp.net","available":false,"last_seen_ms":null,"jid_alt":"1@lid"}"#,
            ),
            (
                GatewayEvent::Typing {
                    chat: "g@g.us".into(),
                    jid: "1@lid".into(),
                    state: TypingState::Typing,
                    jid_alt: Some("905550000001@s.whatsapp.net".into()),
                },
                r#"{"type":"typing","chat":"g@g.us","jid":"1@lid","state":"typing","jid_alt":"905550000001@s.whatsapp.net"}"#,
            ),
            (
                GatewayEvent::Call(CallUpdate {
                    call_id: "k".into(),
                    peer: "905550000001@s.whatsapp.net".into(),
                    peer_name: None,
                    direction: CallDirection::In,
                    phase: CallPhase::Ringing,
                    is_video: false,
                    peer_alt: Some("1@lid".into()),
                }),
                r#"{"type":"call","call_id":"k","peer":"905550000001@s.whatsapp.net","peer_name":null,"direction":"in","phase":"ringing","is_video":false,"peer_alt":"1@lid"}"#,
            ),
            (
                GatewayEvent::State(InstanceStatus {
                    instance_id: "i".into(),
                    state: InstanceState::Connected,
                    own_jid: Some("905550000009@s.whatsapp.net".into()),
                    push_name: None,
                    own_lid: Some("9@lid".into()),
                    epoch: None,
                    account_epoch: None,
                    history: None,
                }),
                r#"{"type":"state","instance_id":"i","state":"connected","own_jid":"905550000009@s.whatsapp.net","push_name":null,"own_lid":"9@lid"}"#,
            ),
            (
                GatewayEvent::Profile(WaProfile {
                    jid: "905550000001@s.whatsapp.net".into(),
                    lid: Some("1@lid".into()),
                    ..Default::default()
                }),
                r#"{"type":"profile","jid":"905550000001@s.whatsapp.net","push_name":null,"contact_name":null,"about":null,"picture_id":null,"business":false,"verified_name":null,"fetched_ms":0,"lid":"1@lid"}"#,
            ),
            (GatewayEvent::Resync { epoch: None }, r#"{"type":"resync"}"#),
            (GatewayEvent::KeyRevoked, r#"{"type":"key_revoked"}"#),
        ];
        for (event, text) in cases {
            assert_eq!(json(&event), text);
            assert_eq!(serde_json::from_str::<GatewayEvent>(text).unwrap(), event);
        }
    }

    /// The additions of the epoch, account and history round, as the gateway
    /// sends them.
    #[test]
    fn epoch_account_and_history_events_are_pinned() {
        use crate::api::{HistoryState, HistoryStatus};

        let cases: Vec<(GatewayEvent, &str)> = vec![
            (
                GatewayEvent::HistoryAnswered {
                    chat: "100000000001@s.whatsapp.net".into(),
                    older: 0,
                    oldest_ms: None,
                },
                r#"{"type":"history_answered","chat":"100000000001@s.whatsapp.net","older":0}"#,
            ),
            (
                GatewayEvent::Hello {
                    epoch: "9f2c41d07ab35e68".into(),
                },
                r#"{"type":"hello","epoch":"9f2c41d07ab35e68"}"#,
            ),
            (
                GatewayEvent::Resync {
                    epoch: Some("9f2c41d07ab35e68".into()),
                },
                r#"{"type":"resync","epoch":"9f2c41d07ab35e68"}"#,
            ),
            (
                GatewayEvent::AccountChanged {
                    old_pn: Some("100000000001@s.whatsapp.net".into()),
                    new_pn: "100000000002@s.whatsapp.net".into(),
                },
                r#"{"type":"account_changed","old_pn":"100000000001@s.whatsapp.net","new_pn":"100000000002@s.whatsapp.net"}"#,
            ),
            (
                GatewayEvent::AccountChanged {
                    old_pn: None,
                    new_pn: "100000000002@s.whatsapp.net".into(),
                },
                r#"{"type":"account_changed","new_pn":"100000000002@s.whatsapp.net"}"#,
            ),
            (
                GatewayEvent::HistorySynced {
                    chats: 12,
                    progress: Some(40),
                    sync_type: Some(HistorySyncType::Full),
                    messages: 3500,
                    oldest_ms: Some(1_500_000_000_000),
                },
                r#"{"type":"history_synced","chats":12,"progress":40,"sync_type":"full","messages":3500,"oldest_ms":1500000000000}"#,
            ),
            (
                GatewayEvent::HistorySynced {
                    chats: 0,
                    progress: None,
                    sync_type: Some(HistorySyncType::OnDemand),
                    messages: 0,
                    oldest_ms: None,
                },
                r#"{"type":"history_synced","chats":0,"progress":null,"sync_type":"on_demand","messages":0}"#,
            ),
            (
                GatewayEvent::State(InstanceStatus {
                    instance_id: "i".into(),
                    state: InstanceState::Connected,
                    own_jid: Some("100000000001@s.whatsapp.net".into()),
                    push_name: None,
                    own_lid: None,
                    epoch: Some("9f2c41d07ab35e68".into()),
                    account_epoch: Some(2),
                    history: Some(HistoryStatus {
                        state: HistoryState::Syncing,
                        progress: Some(55),
                        chats: 120,
                        messages: 48_000,
                        oldest_ms: Some(1_500_000_000_000),
                    }),
                }),
                r#"{"type":"state","instance_id":"i","state":"connected","own_jid":"100000000001@s.whatsapp.net","push_name":null,"epoch":"9f2c41d07ab35e68","account_epoch":2,"history":{"state":"syncing","progress":55,"chats":120,"messages":48000,"oldest_ms":1500000000000}}"#,
            ),
        ];
        for (event, text) in cases {
            assert_eq!(json(&event), text);
            assert_eq!(serde_json::from_str::<GatewayEvent>(text).unwrap(), event);
        }
    }

    /// What a gateway from before this round sends still parses, and a sync
    /// kind from a newer one reads as `other`.
    #[test]
    fn older_and_newer_gateways_parse() {
        assert_eq!(
            serde_json::from_str::<GatewayEvent>(r#"{"type":"resync"}"#).unwrap(),
            GatewayEvent::Resync { epoch: None }
        );
        assert_eq!(
            serde_json::from_str::<GatewayEvent>(
                r#"{"type":"history_synced","chats":3,"progress":null}"#
            )
            .unwrap(),
            GatewayEvent::HistorySynced {
                chats: 3,
                progress: None,
                sync_type: None,
                messages: 0,
                oldest_ms: None,
            }
        );
        assert_eq!(
            serde_json::from_str::<GatewayEvent>(
                r#"{"type":"history_synced","chats":1,"progress":7,"sync_type":"from_the_future","messages":2}"#
            )
            .unwrap(),
            GatewayEvent::HistorySynced {
                chats: 1,
                progress: Some(7),
                sync_type: Some(HistorySyncType::Other),
                messages: 2,
                oldest_ms: None,
            }
        );
    }

    /// The events as a client built before this round declares them: the new
    /// frames must still parse there, and `hello` and `account_changed` must
    /// fail to parse (such a client skips a frame it cannot read).
    #[test]
    fn a_client_from_before_the_epoch_reads_the_new_frames() {
        #[derive(Debug, PartialEq, serde::Deserialize)]
        struct OldStatus {
            instance_id: String,
            state: InstanceState,
            own_jid: Option<String>,
            push_name: Option<String>,
            #[serde(default)]
            own_lid: Option<String>,
        }
        #[derive(Debug, PartialEq, serde::Deserialize)]
        #[serde(tag = "type", rename_all = "snake_case")]
        enum OldEvent {
            State(OldStatus),
            HistorySynced { chats: u32, progress: Option<u32> },
            Resync,
            KeyRevoked,
        }
        #[derive(Debug, PartialEq, serde::Deserialize)]
        struct OldEnvelope {
            seq: u64,
            at_ms: i64,
            event: OldEvent,
        }
        let old = |event: &GatewayEvent| {
            let text = serde_json::to_string(&EventEnvelope {
                seq: 3,
                at_ms: 4,
                event: event.clone(),
            })
            .unwrap();
            serde_json::from_str::<OldEnvelope>(&text).map(|e| (e.seq, e.at_ms, e.event))
        };

        assert_eq!(
            old(&GatewayEvent::Resync {
                epoch: Some("e".into())
            })
            .unwrap(),
            (3, 4, OldEvent::Resync)
        );
        assert_eq!(
            old(&GatewayEvent::KeyRevoked).unwrap().2,
            OldEvent::KeyRevoked
        );
        assert_eq!(
            old(&GatewayEvent::HistorySynced {
                chats: 2,
                progress: Some(9),
                sync_type: Some(HistorySyncType::Recent),
                messages: 5,
                oldest_ms: Some(1),
            })
            .unwrap()
            .2,
            OldEvent::HistorySynced {
                chats: 2,
                progress: Some(9)
            }
        );
        let state = old(&GatewayEvent::State(InstanceStatus {
            instance_id: "i".into(),
            state: InstanceState::Connected,
            own_jid: None,
            push_name: None,
            own_lid: None,
            epoch: Some("e".into()),
            account_epoch: Some(1),
            history: Some(crate::api::HistoryStatus::default()),
        }))
        .unwrap()
        .2;
        assert_eq!(
            state,
            OldEvent::State(OldStatus {
                instance_id: "i".into(),
                state: InstanceState::Connected,
                own_jid: None,
                push_name: None,
                own_lid: None,
            })
        );
        assert!(old(&GatewayEvent::Hello { epoch: "e".into() }).is_err());
        assert!(
            old(&GatewayEvent::AccountChanged {
                old_pn: None,
                new_pn: "100000000002@s.whatsapp.net".into(),
            })
            .is_err()
        );
    }

    #[test]
    fn message_event_and_envelope() {
        let msg = WaMessage {
            id: "m1".into(),
            chat: "c@s.whatsapp.net".into(),
            sender: None,
            from_me: true,
            timestamp_ms: 9,
            body: crate::api::MessageBody::Text("hi".into()),
            reactions: vec![],
            chat_alt: None,
            sender_alt: None,
        };
        let env = EventEnvelope {
            seq: 4,
            at_ms: 10,
            event: GatewayEvent::Message(msg),
        };
        let text = serde_json::to_string(&env).unwrap();
        assert_eq!(
            text,
            r#"{"seq":4,"at_ms":10,"event":{"type":"message","id":"m1","chat":"c@s.whatsapp.net","sender":null,"from_me":true,"timestamp_ms":9,"body":{"text":"hi"},"reactions":[]}}"#
        );
        assert_eq!(serde_json::from_str::<EventEnvelope>(&text).unwrap(), env);
    }

    /// The events as a client built before deleted messages were kept
    /// knew them.
    #[derive(Debug, PartialEq, serde::Deserialize)]
    #[serde(tag = "type", rename_all = "snake_case")]
    enum OldEvent {
        MessageMeta {
            chat: String,
            id: String,
            #[serde(default)]
            body: Option<MessageBody>,
            meta: OldMeta,
        },
        MessageDeleted {
            chat: String,
            id: String,
        },
    }

    #[derive(Debug, PartialEq, serde::Deserialize)]
    struct OldMeta {
        #[serde(default)]
        revoked: bool,
        #[serde(default)]
        edited_ms: Option<i64>,
    }

    #[test]
    fn old_clients_read_the_kept_delete_and_edit_fields() {
        let deleted = GatewayEvent::MessageDeleted {
            chat: "c".into(),
            id: "m".into(),
            deleted_at: Some(7),
            deleted_by: Some(crate::DELETED_BY_ME.into()),
        };
        assert_eq!(
            serde_json::from_str::<OldEvent>(&json(&deleted)).unwrap(),
            OldEvent::MessageDeleted {
                chat: "c".into(),
                id: "m".into(),
            }
        );
        let revoked = GatewayEvent::MessageMeta {
            chat: "c".into(),
            id: "m".into(),
            body: Some(MessageBody::Unsupported),
            meta: Box::new(MessageMeta {
                revoked: true,
                deleted: true,
                deleted_at: Some(7),
                deleted_by: Some("s@s.whatsapp.net".into()),
                original: Some(Box::new(crate::KeptContent {
                    body: MessageBody::Text("secret".into()),
                    meta: MessageMeta {
                        edited_ms: Some(5),
                        edit_history: vec![crate::EditRecord {
                            text: "first".into(),
                            edited_at: 5,
                        }],
                        ..Default::default()
                    },
                })),
                ..Default::default()
            }),
        };
        let text = json(&revoked);
        assert_eq!(
            serde_json::from_str::<GatewayEvent>(&text).unwrap(),
            revoked
        );
        assert_eq!(
            serde_json::from_str::<OldEvent>(&text).unwrap(),
            OldEvent::MessageMeta {
                chat: "c".into(),
                id: "m".into(),
                body: Some(MessageBody::Unsupported),
                meta: OldMeta {
                    revoked: true,
                    edited_ms: None,
                },
            }
        );
    }

    /// A payload from a gateway built before the identity fields: nothing
    /// is missing for the parser, the new fields read as `None`.
    #[test]
    fn old_gateway_payloads_still_parse() {
        let cases = [
            (
                r#"{"type":"presence","jid":"j","available":true,"last_seen_ms":5}"#,
                GatewayEvent::Presence {
                    jid: "j".into(),
                    available: true,
                    last_seen_ms: Some(5),
                    jid_alt: None,
                },
            ),
            (
                r#"{"type":"typing","chat":"c","jid":"j","state":"paused"}"#,
                GatewayEvent::Typing {
                    chat: "c".into(),
                    jid: "j".into(),
                    state: TypingState::Paused,
                    jid_alt: None,
                },
            ),
            (
                r#"{"type":"state","instance_id":"i","state":"connected","own_jid":"1@s.whatsapp.net","push_name":"Ada"}"#,
                GatewayEvent::State(InstanceStatus {
                    instance_id: "i".into(),
                    state: InstanceState::Connected,
                    own_jid: Some("1@s.whatsapp.net".into()),
                    push_name: Some("Ada".into()),
                    own_lid: None,
                    epoch: None,
                    account_epoch: None,
                    history: None,
                }),
            ),
            (
                r#"{"type":"call","call_id":"k","peer":"p","peer_name":null,"direction":"out","phase":"ringing","is_video":true}"#,
                GatewayEvent::Call(CallUpdate {
                    call_id: "k".into(),
                    peer: "p".into(),
                    peer_name: None,
                    direction: CallDirection::Out,
                    phase: CallPhase::Ringing,
                    is_video: true,
                    peer_alt: None,
                }),
            ),
            (
                r#"{"type":"message","id":"m","chat":"c","sender":"s","from_me":false,"timestamp_ms":1,"body":"unsupported","reactions":[{"sender":"r","from_me":false,"emoji":"x"}]}"#,
                GatewayEvent::Message(WaMessage {
                    id: "m".into(),
                    chat: "c".into(),
                    sender: Some("s".into()),
                    from_me: false,
                    timestamp_ms: 1,
                    body: MessageBody::Unsupported,
                    reactions: vec![Reaction {
                        sender: Some("r".into()),
                        from_me: false,
                        emoji: "x".into(),
                        sender_alt: None,
                    }],
                    chat_alt: None,
                    sender_alt: None,
                }),
            ),
        ];
        for (text, event) in cases {
            assert_eq!(serde_json::from_str::<GatewayEvent>(text).unwrap(), event);
            // And it goes back out exactly as the old gateway wrote it.
            assert_eq!(json(&event), text);
        }
    }

    #[test]
    fn a_message_with_alt_ids_round_trips() {
        let message = WaMessage {
            id: "m".into(),
            chat: "905550000001@s.whatsapp.net".into(),
            sender: None,
            from_me: false,
            timestamp_ms: 1,
            body: MessageBody::Text("hi".into()),
            reactions: vec![Reaction {
                sender: Some("905550000001@s.whatsapp.net".into()),
                from_me: false,
                emoji: "x".into(),
                sender_alt: Some("1@lid".into()),
            }],
            chat_alt: Some("1@lid".into()),
            sender_alt: None,
        };
        let text = r#"{"type":"message","id":"m","chat":"905550000001@s.whatsapp.net","sender":null,"from_me":false,"timestamp_ms":1,"body":{"text":"hi"},"reactions":[{"sender":"905550000001@s.whatsapp.net","from_me":false,"emoji":"x","sender_alt":"1@lid"}],"chat_alt":"1@lid"}"#;
        let event = GatewayEvent::Message(message);
        assert_eq!(json(&event), text);
        assert_eq!(serde_json::from_str::<GatewayEvent>(text).unwrap(), event);
    }

    /// The events as a client built before the identity round knew them.
    #[derive(Debug, PartialEq, serde::Deserialize)]
    #[serde(tag = "type", rename_all = "snake_case")]
    enum PreIdentityEvent {
        Presence {
            jid: String,
            available: bool,
            last_seen_ms: Option<i64>,
        },
        Typing {
            chat: String,
            jid: String,
            state: TypingState,
        },
        ChatMerged {
            from: String,
            into: String,
        },
    }

    #[test]
    fn old_clients_skip_the_alt_ids_and_the_identity_events() {
        let presence = GatewayEvent::Presence {
            jid: "j".into(),
            available: true,
            last_seen_ms: None,
            jid_alt: Some("1@lid".into()),
        };
        assert_eq!(
            serde_json::from_str::<PreIdentityEvent>(&json(&presence)).unwrap(),
            PreIdentityEvent::Presence {
                jid: "j".into(),
                available: true,
                last_seen_ms: None,
            }
        );
        let typing = GatewayEvent::Typing {
            chat: "c".into(),
            jid: "j".into(),
            state: TypingState::Typing,
            jid_alt: Some("1@lid".into()),
        };
        assert_eq!(
            serde_json::from_str::<PreIdentityEvent>(&json(&typing)).unwrap(),
            PreIdentityEvent::Typing {
                chat: "c".into(),
                jid: "j".into(),
                state: TypingState::Typing,
            }
        );
        // `chat_merged` is unchanged for them.
        let merged = GatewayEvent::ChatMerged {
            from: "1@lid".into(),
            into: "2@s.whatsapp.net".into(),
        };
        assert_eq!(
            serde_json::from_str::<PreIdentityEvent>(&json(&merged)).unwrap(),
            PreIdentityEvent::ChatMerged {
                from: "1@lid".into(),
                into: "2@s.whatsapp.net".into(),
            }
        );
        // An event kind they never heard of does not decode; the event
        // stream logs it and goes on with the next one.
        let mapped = GatewayEvent::IdentityMapped {
            lid: "1@lid".into(),
            pn: "2@s.whatsapp.net".into(),
            source: "usync".into(),
            learned_ms: 1,
        };
        assert!(serde_json::from_str::<PreIdentityEvent>(&json(&mapped)).is_err());
    }

    /// The same rule for this build: a kind from a newer gateway is an
    /// error to skip, in an event and in its envelope.
    #[test]
    fn unknown_event_kinds_do_not_decode() {
        assert!(
            serde_json::from_str::<GatewayEvent>(r#"{"type":"from_the_future","x":1}"#).is_err()
        );
        assert!(
            serde_json::from_str::<EventEnvelope>(
                r#"{"seq":4,"at_ms":10,"event":{"type":"from_the_future"}}"#
            )
            .is_err()
        );
    }

    #[test]
    fn receipt_kind_pinned() {
        assert_eq!(
            serde_json::to_string(&ReceiptKind::Delivered).unwrap(),
            "\"delivered\""
        );
    }
}
