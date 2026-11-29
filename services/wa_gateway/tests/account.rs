#![allow(clippy::unwrap_used)]

//! The account and its history end to end (E6-WA R7): a real server on loopback with the scripted driver, driven
//! by the real `rosty_wa_client`. Posting a status to an audience, its viewers, deleting and replying to an update;
//! the blocklist; privacy; my profile; an expired media link re-uploaded; asking my phone for older history; and
//! searching the gateway's store.

use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use rosty_wa_client::{ClientError, ClientEvent, EventStream, Gateway, subscribe};
use rosty_wa_proto::{
    AppId, Audience, AudienceMode, ConnectKey, CreateInstance, CreatedInstance, ErrorCode,
    GatewayEvent, GatewayUrl, HistoryAskState, LinkRequest, MediaKind, MessageBody, PostKind,
    PostStatus, PrivacyEntry, ProfileChange, REASON_MEDIA_EXPIRED, ReuploadState, SearchQuery,
    SetBlocked, StatusItem, StatusKind, StatusReply, WaMessage, encode_b64,
};
use wa_gateway::config::Config;
use wa_gateway::driver::{EventSink, FakeDriver};
use wa_gateway::store::{
    InstanceId, MessageExtras, ProfileChange as StoredProfile, Store, StoredStatus,
};
use wa_gateway::{AppState, now_ms, serve};

const ADA: &str = "100000000081@s.whatsapp.net";
const BEN: &str = "100000000082@s.whatsapp.net";
const CEM: &str = "100000000083@s.whatsapp.net";
const BEN_LID: &str = "777000000000082@lid";
const GROUP: &str = "120363000000000081@g.us";

struct Server {
    url: GatewayUrl,
    driver: Arc<FakeDriver>,
    _state: AppState,
    _dir: tempfile::TempDir,
}

async fn start() -> Server {
    let dir = tempfile::tempdir().unwrap();
    let mut config = Config::from_parts(None, &|_| None).unwrap();
    config.data_dir = dir.path().to_owned();
    let store = Store::open(&config.db_path()).unwrap();
    let driver = Arc::new(FakeDriver::new());
    let state = AppState::new(config, store, driver.clone());
    let served = state.clone();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        serve(listener, served).await.unwrap();
    });
    Server {
        url: GatewayUrl::parse(&format!("http://127.0.0.1:{port}")).unwrap(),
        driver,
        _state: state,
        _dir: dir,
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    tokio::task::spawn_blocking(f).await.unwrap()
}

async fn create(server: &Server) -> (Gateway, CreatedInstance) {
    let anonymous = Gateway::new(server.url.clone(), None);
    let (anonymous, created) = blocking(move || {
        anonymous
            .create_instance(&CreateInstance {
                link: LinkRequest::Qr,
                app: AppId::Messages,
            })
            .map(|c| (anonymous, c))
    })
    .await
    .unwrap();
    let key = ConnectKey::parse(&created.key).unwrap();
    (anonymous.with_key(key), created)
}

struct Events {
    _stream: EventStream,
    rx: UnboundedReceiver<ClientEvent>,
}

impl Events {
    async fn next_where<T>(&mut self, mut pick: impl FnMut(GatewayEvent) -> Option<T>) -> T {
        loop {
            let next = tokio::time::timeout(Duration::from_secs(10), self.rx.next())
                .await
                .expect("timed out waiting for an event")
                .expect("event stream ended");
            if let ClientEvent::Event(e) = next
                && let Some(found) = pick(e.event)
            {
                return found;
            }
        }
    }
}

async fn watch(server: &Server, created: &CreatedInstance) -> Events {
    let key = ConnectKey::parse(&created.key).unwrap();
    let (stream, rx) = subscribe(server.url.clone(), key, None).unwrap();
    let mut events = Events {
        _stream: stream,
        rx,
    };
    loop {
        let next = tokio::time::timeout(Duration::from_secs(10), events.rx.next())
            .await
            .unwrap()
            .unwrap();
        if next == ClientEvent::Connected {
            return events;
        }
    }
}

fn sink(server: &Server, created: &CreatedInstance) -> EventSink {
    server
        .driver
        .sink_of(&InstanceId::new(created.instance_id.clone()))
        .unwrap()
}

fn text(chat: &str, id: &str, ts: i64, body: &str) -> WaMessage {
    WaMessage {
        id: id.into(),
        chat: chat.into(),
        sender: Some(chat.into()),
        from_me: false,
        timestamp_ms: ts,
        body: MessageBody::Text(body.into()),
        reactions: Vec::new(),
        chat_alt: None,
        sender_alt: None,
    }
}

fn api_code(err: &ClientError) -> Option<ErrorCode> {
    match err {
        ClientError::Api(e) => Some(e.code),
        _ => None,
    }
}

#[tokio::test]
async fn a_status_goes_to_the_audience_and_counts_its_viewers() {
    let server = start().await;
    let (gateway, created) = create(&server).await;
    let mut events = watch(&server, &created).await;
    let sink = sink(&server, &created);
    for jid in [ADA, BEN, CEM] {
        sink.change_profile(jid, StoredProfile::ContactName(Some("Kişi".into())))
            .await;
    }
    sink.learn_pairs(vec![wa_gateway::store::NewPair {
        lid: BEN_LID.into(),
        pn: BEN.into(),
        source: rosty_wa_proto::IdentitySource::Receipt,
        learned_ms: 1,
    }])
    .await;
    // "My contacts except Ben" (named by his LID).
    let post = PostStatus {
        kind: PostKind::Text,
        text: Some("  Günaydın  ".into()),
        background_argb: Some(0xFF0B5394),
        audience: Audience {
            mode: AudienceMode::Except,
            jids: vec![BEN_LID.into()],
        },
        ..Default::default()
    };
    let g = gateway.clone();
    let posted = blocking(move || g.post_status(&post)).await.unwrap();
    assert_eq!(posted.recipients, 2);
    assert!(
        server
            .driver
            .ops()
            .contains(&format!("status-post Text {ADA},{CEM}"))
    );
    events
        .next_where(|e| matches!(e, GatewayEvent::StatusChanged { .. }).then_some(()))
        .await;
    // Listed as mine, deletable, nobody viewed it yet.
    let g = gateway.clone();
    let list = blocking(move || g.statuses()).await.unwrap();
    let mine = &list.mine[0];
    assert_eq!(mine.text.as_deref(), Some("Günaydın"));
    assert_eq!((mine.views, mine.revocable), (Some(0), true));
    // A view arrives (a status read receipt); a repeat counts once.
    sink.status_viewed(&posted.id, ADA, None, now_ms()).await;
    sink.status_viewed(&posted.id, ADA, None, now_ms()).await;
    let (g, id) = (gateway.clone(), posted.id.clone());
    let viewers = blocking(move || g.status_viewers(&id)).await.unwrap();
    assert_eq!(viewers.len(), 1);
    assert_eq!(viewers[0].jid, ADA);
    let g = gateway.clone();
    assert_eq!(
        blocking(move || g.statuses()).await.unwrap().mine[0].views,
        Some(1)
    );
    // Deleted for the same people it went to.
    let (g, id) = (gateway.clone(), posted.id.clone());
    blocking(move || g.revoke_status(&id)).await.unwrap();
    assert!(
        server
            .driver
            .ops()
            .contains(&format!("status-revoke {} {ADA},{CEM}", posted.id))
    );
    let g = gateway.clone();
    assert!(
        blocking(move || g.statuses())
            .await
            .unwrap()
            .mine
            .is_empty()
    );
}

#[tokio::test]
async fn bad_posts_are_refused_before_whatsapp() {
    let server = start().await;
    let (gateway, created) = create(&server).await;
    let _events = watch(&server, &created).await;
    let cases = [
        PostStatus {
            kind: PostKind::Text,
            text: Some("  ".into()),
            ..Default::default()
        },
        PostStatus {
            kind: PostKind::Image,
            mime: Some("image/jpeg".into()),
            ..Default::default()
        },
        PostStatus {
            kind: PostKind::Video,
            media_b64: Some(encode_b64(&[1, 2, 3])),
            mime: Some("image/jpeg".into()),
            ..Default::default()
        },
        PostStatus {
            kind: PostKind::Text,
            text: Some("x".into()),
            audience: Audience {
                mode: AudienceMode::Only,
                jids: vec![],
            },
            ..Default::default()
        },
        // No contacts are known: nobody would receive it.
        PostStatus {
            kind: PostKind::Text,
            text: Some("x".into()),
            ..Default::default()
        },
    ];
    for post in cases {
        let g = gateway.clone();
        let err = blocking(move || g.post_status(&post)).await.unwrap_err();
        assert_eq!(api_code(&err), Some(ErrorCode::BadRequest), "{err}");
    }
    assert!(
        !server
            .driver
            .ops()
            .iter()
            .any(|o| o.starts_with("status-post"))
    );
}

#[tokio::test]
async fn a_reply_quotes_the_update_in_the_authors_chat() {
    let server = start().await;
    let (gateway, created) = create(&server).await;
    let _events = watch(&server, &created).await;
    let id = InstanceId::new(created.instance_id.clone());
    // An update from a LID-only author: the reply goes to the LID chat.
    server
        .driver
        .deliver_status(
            &id,
            StoredStatus {
                item: StatusItem {
                    id: "S9".into(),
                    author: BEN_LID.into(),
                    timestamp_ms: now_ms() - 1000,
                    kind: StatusKind::Text,
                    text: Some("Tatildeyim".into()),
                    ..Default::default()
                },
                participant: BEN_LID.into(),
                raw_proto: None,
                thumbnail: None,
            },
        )
        .await;
    let g = gateway.clone();
    blocking(move || {
        g.reply_status(&StatusReply {
            id: "S9".into(),
            text: "İyi tatiller".into(),
        })
    })
    .await
    .unwrap();
    assert!(server.driver.ops().contains(&format!(
        "status-reply {BEN_LID} S9 İyi tatiller quoted=Tatildeyim"
    )));
    let g = gateway.clone();
    let err = blocking(move || {
        g.reply_status(&StatusReply {
            id: "gone".into(),
            text: "x".into(),
        })
    })
    .await
    .unwrap_err();
    assert_eq!(api_code(&err), Some(ErrorCode::NotFound));
}

#[tokio::test]
async fn block_unblock_privacy_and_profile() {
    let server = start().await;
    let (gateway, created) = create(&server).await;
    let _events = watch(&server, &created).await;
    // A group member is blocked as a person; a group cannot be.
    let g = gateway.clone();
    blocking(move || {
        g.set_blocked(&SetBlocked {
            jid: BEN_LID.into(),
            block: true,
        })
    })
    .await
    .unwrap();
    let g = gateway.clone();
    let list = blocking(move || g.blocklist()).await.unwrap();
    assert_eq!(list[0].jid, BEN_LID);
    let g = gateway.clone();
    let err = blocking(move || {
        g.set_blocked(&SetBlocked {
            jid: GROUP.into(),
            block: true,
        })
    })
    .await
    .unwrap_err();
    assert_eq!(api_code(&err), Some(ErrorCode::BadRequest));
    // WhatsApp refuses a number with no known LID: a conflict.
    server.driver.fail_next(
        "block",
        wa_gateway::driver::DriverError::Refused("no LID pair".into()),
    );
    let g = gateway.clone();
    let err = blocking(move || {
        g.set_blocked(&SetBlocked {
            jid: CEM.into(),
            block: true,
        })
    })
    .await
    .unwrap_err();
    assert_eq!(api_code(&err), Some(ErrorCode::Conflict));
    let g = gateway.clone();
    blocking(move || {
        g.set_blocked(&SetBlocked {
            jid: BEN_LID.into(),
            block: false,
        })
    })
    .await
    .unwrap();
    let g = gateway.clone();
    assert!(blocking(move || g.blocklist()).await.unwrap().is_empty());

    // Privacy: offered pairs only.
    let g = gateway.clone();
    blocking(move || {
        g.set_privacy(&PrivacyEntry {
            category: "last".into(),
            value: "none".into(),
        })
    })
    .await
    .unwrap();
    let g = gateway.clone();
    let got = blocking(move || g.privacy()).await.unwrap();
    assert_eq!(got.pairs(), vec![("last".into(), "none".into())]);
    for (category, value) in [
        ("readreceipts", "contacts"),
        ("last", "contact_blacklist"),
        ("x", "all"),
    ] {
        let g = gateway.clone();
        let err = blocking(move || {
            g.set_privacy(&PrivacyEntry {
                category: category.into(),
                value: value.into(),
            })
        })
        .await
        .unwrap_err();
        assert_eq!(api_code(&err), Some(ErrorCode::BadRequest));
    }

    // Profile: name, about, picture set and removed; limits checked.
    for change in [
        ProfileChange::Name {
            name: " Ayşe  Yılmaz ".into(),
        },
        ProfileChange::About {
            about: "Müsaitim".into(),
        },
        ProfileChange::Picture {
            jpeg_b64: Some(encode_b64(&[0xFF, 0xD8, 0xFF])),
        },
        ProfileChange::Picture { jpeg_b64: None },
    ] {
        let g = gateway.clone();
        blocking(move || g.set_profile(&change)).await.unwrap();
    }
    let ops = server.driver.ops();
    assert!(ops.contains(&"profile name Ayşe Yılmaz".to_owned()));
    assert!(ops.contains(&"profile picture 3".to_owned()));
    assert!(ops.contains(&"profile picture removed".to_owned()));
    let g = gateway.clone();
    let err = blocking(move || {
        g.set_profile(&ProfileChange::Name {
            name: "x".repeat(26),
        })
    })
    .await
    .unwrap_err();
    assert_eq!(api_code(&err), Some(ErrorCode::BadRequest));
}

#[tokio::test]
async fn an_expired_link_is_reuploaded_and_downloads_again() {
    let server = start().await;
    let (gateway, created) = create(&server).await;
    let _events = watch(&server, &created).await;
    let id = InstanceId::new(created.instance_id.clone());
    let raw = vec![9u8; 64];
    let mut photo = text(ADA, "P1", now_ms(), "");
    photo.body = MessageBody::Media {
        kind: MediaKind::Image,
        caption: None,
        mime: "image/jpeg".into(),
        size: 64,
    };
    server
        .driver
        .deliver(
            &id,
            photo,
            MessageExtras {
                raw_proto: Some(raw.clone()),
                ..Default::default()
            },
        )
        .await;
    server.driver.expire_media(&raw);
    let g = gateway.clone();
    let err = blocking(move || g.media("P1")).await.unwrap_err();
    match err {
        ClientError::Api(e) => {
            assert_eq!(e.code, ErrorCode::NotFound);
            assert_eq!(e.reason.as_deref(), Some(REASON_MEDIA_EXPIRED));
        }
        other => panic!("{other}"),
    }
    let g = gateway.clone();
    let done = blocking(move || g.reupload_media(ADA, "P1")).await.unwrap();
    assert_eq!(done.state, ReuploadState::Ok);
    let g = gateway.clone();
    let bytes = blocking(move || g.media("P1")).await.unwrap();
    assert!(bytes.ends_with(b"+fresh"), "the new path was stored");
    // The phone never answers: a timeout, nothing stored.
    server.driver.set_reupload(ReuploadState::Timeout);
    let g = gateway.clone();
    let done = blocking(move || g.reupload_media(ADA, "P1")).await.unwrap();
    assert_eq!(done.state, ReuploadState::Timeout);
    let g = gateway.clone();
    let err = blocking(move || g.reupload_media(ADA, "nope"))
        .await
        .unwrap_err();
    assert_eq!(api_code(&err), Some(ErrorCode::NotFound));
}

#[tokio::test]
async fn older_history_is_asked_from_the_oldest_message_and_answered() {
    let server = start().await;
    let (gateway, created) = create(&server).await;
    let mut events = watch(&server, &created).await;
    let id = InstanceId::new(created.instance_id.clone());
    let sink = sink(&server, &created);
    // No message of the chat: nothing to ask from.
    let g = gateway.clone();
    let asked = blocking(move || g.ask_history(ADA, 50)).await.unwrap();
    assert_eq!(asked.state, HistoryAskState::NoAnchor);
    server
        .driver
        .deliver(&id, text(ADA, "M5", 5_000, "beş"), MessageExtras::default())
        .await;
    server
        .driver
        .deliver(
            &id,
            text(ADA, "M6", 6_000, "altı"),
            MessageExtras::default(),
        )
        .await;
    let g = gateway.clone();
    let asked = blocking(move || g.ask_history(ADA, 50)).await.unwrap();
    assert_eq!(asked.state, HistoryAskState::Asked);
    assert!(
        server
            .driver
            .ops()
            .contains(&format!("history {ADA} M5 50"))
    );
    // The phone's answer stores two older messages; the apps hear how many and from when.
    server
        .driver
        .deliver(&id, text(ADA, "M1", 1_000, "bir"), MessageExtras::default())
        .await;
    server
        .driver
        .deliver(&id, text(ADA, "M2", 2_000, "iki"), MessageExtras::default())
        .await;
    sink.history_synced(
        rosty_wa_proto::HistorySyncType::OnDemand,
        Some(100),
        Default::default(),
    )
    .await;
    let (older, oldest) = events
        .next_where(|e| match e {
            GatewayEvent::HistoryAnswered {
                chat,
                older,
                oldest_ms,
            } if chat == ADA => Some((older, oldest_ms)),
            _ => None,
        })
        .await;
    assert_eq!((older, oldest), (2, Some(1_000)));
    // The next ask starts from M1; an empty answer is the start.
    let g = gateway.clone();
    blocking(move || g.ask_history(ADA, 50)).await.unwrap();
    sink.history_synced(
        rosty_wa_proto::HistorySyncType::OnDemand,
        None,
        Default::default(),
    )
    .await;
    let older = events
        .next_where(|e| match e {
            GatewayEvent::HistoryAnswered { older, .. } => Some(older),
            _ => None,
        })
        .await;
    assert_eq!(older, 0);
}

#[tokio::test]
async fn the_gateway_store_is_searched_with_the_phones_folding() {
    let server = start().await;
    let (gateway, created) = create(&server).await;
    let _events = watch(&server, &created).await;
    let id = InstanceId::new(created.instance_id.clone());
    let lines = [
        (ADA, "A1", 1_000, "Işık yandı mı?"),
        (ADA, "A2", 2_000, "ışıkları kapat 🎉"),
        (BEN, "B1", 3_000, "Kısa bir not"),
        (BEN, "B2", 4_000, "ISIK"),
    ];
    for (chat, mid, ts, body) in lines {
        server
            .driver
            .deliver(&id, text(chat, mid, ts, body), MessageExtras::default())
            .await;
    }
    let search = |q: &str, chat: Option<&str>, before: Option<i64>, limit: Option<u32>| {
        let g = gateway.clone();
        let query = SearchQuery {
            q: q.into(),
            chat: chat.map(str::to_owned),
            before_ms: before,
            limit,
        };
        blocking(move || g.search(&query))
    };
    let all = search("isik", None, None, None).await.unwrap();
    let ids: Vec<&str> = all.hits.iter().map(|h| h.id.as_str()).collect();
    assert_eq!(ids, vec!["B2", "A2", "A1"]);
    assert!(!all.more);
    let one = search("IŞIK", Some(ADA), None, Some(1)).await.unwrap();
    assert_eq!((one.hits[0].id.as_str(), one.more), ("A2", true));
    let older = search("isik", Some(ADA), Some(2_000), None).await.unwrap();
    assert_eq!(older.hits[0].id, "A1");
    let party = search("🎉", None, None, None).await.unwrap();
    assert_eq!(party.hits[0].id, "A2");
    let err = search(" ,. ", None, None, None).await.unwrap_err();
    assert_eq!(api_code(&err), Some(ErrorCode::BadRequest));
}
