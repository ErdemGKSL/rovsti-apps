//! The account and history on the device (E6-WA R7): the search index kept by triggers (edits, deletes, rekeys),
//! the batched build of rows stored before v9, the v8 to v9 migration, Turkish folding, emoji, a 100k-row store, the
//! blocklist, account settings and the older-history cursor.

use std::time::Instant;

use rosty_core::wa_account::history::{Cursor, Next, Row};
use rosty_wa_proto::{BlockedContact, EventEnvelope, GatewayEvent};
use rusqlite::{Connection, params};

use super::identity_tests::{columns, temp_dir, text};
use super::*;

const ADA: &str = "100000000091@s.whatsapp.net";
const BEN: &str = "100000000092@s.whatsapp.net";
const BEN_LID: &str = "777000000000092@lid";

fn store() -> Store {
    Store::open_in_memory("inst1").unwrap()
}

fn env(seq: u64, event: GatewayEvent) -> EventEnvelope {
    EventEnvelope {
        seq,
        at_ms: 1_000_000 + seq as i64,
        event,
    }
}

fn put(store: &mut Store, seq: u64, chat: &str, id: &str, ts: i64, body: &str) {
    store
        .apply_events(&[env(seq, GatewayEvent::Message(text(chat, id, ts, body)))])
        .unwrap();
}

fn ids(page: &SearchPage) -> Vec<&str> {
    page.hits.iter().map(|h| h.id.as_str()).collect()
}

#[test]
fn turkish_words_find_each_other_newest_first() {
    let mut s = store();
    put(&mut s, 1, ADA, "A1", 1_000, "Işık yandı mı?");
    put(&mut s, 2, ADA, "A2", 2_000, "ışıkları kapat");
    put(&mut s, 3, BEN, "B1", 3_000, "İSTANBUL'a geldim, ISIK lazım");
    put(&mut s, 4, BEN, "B2", 4_000, "hayat güzel");
    for q in ["isik", "IŞIK", "ışık", "Isik"] {
        let page = s.search(q, None, None, 20).unwrap();
        assert_eq!(ids(&page), vec!["B1", "A2", "A1"], "{q}");
    }
    // A word matches at a word start, not inside one; every term is needed.
    assert!(s.search("yat", None, None, 20).unwrap().hits.is_empty());
    assert_eq!(
        ids(&s.search("istanbul isik", None, None, 20).unwrap()),
        vec!["B1"]
    );
    // One chat, by any of its ids; the snippet marks the hit in the original text.
    let one = s.search("isik", Some(BEN), None, 20).unwrap();
    assert_eq!(ids(&one), vec!["B1"]);
    let hit = &one.hits[0];
    let units: Vec<u16> = hit.snippet.text.encode_utf16().collect();
    let [a, b] = hit.snippet.ranges[0];
    assert_eq!(String::from_utf16(&units[a..b]).unwrap(), "ISIK");
    assert!(!one.indexing);
}

#[test]
fn pages_follow_the_cursor() {
    let mut s = store();
    for n in 0..7 {
        put(
            &mut s,
            n + 1,
            ADA,
            &format!("M{n}"),
            1_000 + n as i64,
            "çay saati",
        );
    }
    let first = s.search("cay", None, None, 3).unwrap();
    assert_eq!(ids(&first), vec!["M6", "M5", "M4"]);
    assert!(first.more);
    let last = first.hits.last().unwrap();
    let before = SearchBefore {
        ts: last.ts,
        id: last.id.clone(),
    };
    let next = s.search("cay", None, Some(&before), 10).unwrap();
    assert_eq!(ids(&next), vec!["M3", "M2", "M1", "M0"]);
    assert!(!next.more);
}

#[test]
fn emoji_and_mixed_scripts() {
    let mut s = store();
    put(&mut s, 1, ADA, "E1", 1_000, "Doğum günün kutlu olsun 🎂🎉");
    put(&mut s, 2, ADA, "E2", 2_000, "Привет из 東京");
    put(&mut s, 3, ADA, "E3", 3_000, "no party");
    assert_eq!(ids(&s.search("🎉", None, None, 10).unwrap()), vec!["E1"]);
    assert_eq!(
        ids(&s.search("dogum 🎂", None, None, 10).unwrap()),
        vec!["E1"]
    );
    assert_eq!(
        ids(&s.search("привет 東京", None, None, 10).unwrap()),
        vec!["E2"]
    );
    let hit = &s.search("🎉", None, None, 10).unwrap().hits[0];
    let units: Vec<u16> = hit.snippet.text.encode_utf16().collect();
    let [a, b] = hit.snippet.ranges[0];
    assert_eq!(String::from_utf16(&units[a..b]).unwrap(), "🎉");
}

#[test]
fn an_edited_or_deleted_hit_follows_its_message() {
    let mut s = store();
    put(&mut s, 1, ADA, "M1", 1_000, "toplantı yarın");
    put(&mut s, 2, ADA, "M2", 2_000, "toplantı iptal");
    assert_eq!(s.search("toplanti", None, None, 10).unwrap().hits.len(), 2);
    // Edited: the old words no longer find it, the new ones do.
    s.conn
        .execute(
            "UPDATE messages SET text = 'buluşma yarın' WHERE id = 'M1'",
            [],
        )
        .unwrap();
    assert_eq!(
        ids(&s.search("toplanti", None, None, 10).unwrap()),
        vec!["M2"]
    );
    assert_eq!(
        ids(&s.search("bulusma", None, None, 10).unwrap()),
        vec!["M1"]
    );
    // Deleted for everyone (the text is kept, the hit is not), and for me.
    s.conn
        .execute("UPDATE messages SET deleted = 1 WHERE id = 'M2'", [])
        .unwrap();
    assert!(
        s.search("toplanti", None, None, 10)
            .unwrap()
            .hits
            .is_empty()
    );
    s.conn
        .execute("UPDATE messages SET hidden_ms = 5 WHERE id = 'M1'", [])
        .unwrap();
    assert!(s.search("bulusma", None, None, 10).unwrap().hits.is_empty());
    // A rekeyed chat keeps its index; a removed message leaves none.
    s.conn
        .execute(
            "UPDATE messages SET chat = ?1, hidden_ms = NULL WHERE id = 'M1'",
            [BEN],
        )
        .unwrap();
    assert_eq!(
        s.search("bulusma", None, None, 10).unwrap().hits[0].chat,
        BEN
    );
    s.conn.execute("DELETE FROM messages", []).unwrap();
    let left: i64 = s
        .conn
        .query_row("SELECT COUNT(*) FROM message_fts_rows", [], |r| r.get(0))
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn a_version_eight_file_is_indexed_in_batches() {
    let dir = temp_dir("search-v8");
    let path = dir.join(file_name("inst1"));
    {
        let mut conn = Connection::open(&path).unwrap();
        schema::migrate_to(&mut conn, 8).unwrap();
        conn.execute(
            "INSERT INTO sync_state (id, instance_id, last_seq, needs_resync, identity_backfill)
             VALUES (1, 'inst1', 7, 0, 'done')",
            [],
        )
        .unwrap();
        for n in 0..25 {
            conn.execute(
                "INSERT INTO messages (chat, id, sender, from_me, ts, kind, text)
                 VALUES (?1, ?2, ?1, 0, ?3, 'text', ?4)",
                params![
                    ADA,
                    format!("O{n:02}"),
                    1_000 + n,
                    format!("eski mesaj {n}")
                ],
            )
            .unwrap();
        }
    }
    let mut s = Store::open(&dir, "inst1").unwrap();
    assert_eq!(s.opened().unwrap().schema_version, 9);
    assert!(columns(&s.conn, "chat_sync").contains(&"phone_start".to_owned()));
    // Before the build: old rows are not found yet, and the answer says so; new rows are found at once.
    put(&mut s, 8, ADA, "N1", 9_000, "eski ama yeni");
    let early = s.search("eski", None, None, 50).unwrap();
    assert_eq!(ids(&early), vec!["N1"]);
    assert!(early.indexing);
    // N1 sorts first and was indexed by the trigger already: 25 old rows over three steps.
    let mut steps = 0;
    let mut indexed = 0;
    loop {
        let step = s.search_index_step(10).unwrap();
        steps += 1;
        indexed += step.indexed;
        if step.done {
            break;
        }
    }
    assert_eq!((steps, indexed), (3, 25));
    let all = s.search("eski", None, None, 50).unwrap();
    assert_eq!(all.hits.len(), 26);
    assert!(!all.indexing);
    // Done is remembered; the next step costs nothing.
    assert_eq!(
        s.search_index_step(10).unwrap(),
        IndexStep {
            indexed: 0,
            done: true
        }
    );
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 100 000 stored messages: a word search and an emoji search each answer well under 100 ms.
#[test]
fn a_large_store_answers_quickly() {
    let mut s = store();
    {
        let tx = s.conn.transaction().unwrap();
        {
            let mut insert = tx
                .prepare(
                    "INSERT INTO messages (chat, id, sender, from_me, ts, kind, text)
                     VALUES (?1, ?2, ?1, 0, ?3, 'text', ?4)",
                )
                .unwrap();
            let words = [
                "merhaba",
                "yarın",
                "toplantı",
                "çay",
                "ışık",
                "akşam",
                "görüşürüz",
                "tamam",
            ];
            for n in 0..100_000_i64 {
                let chat = format!("1000000000{:02}@s.whatsapp.net", n % 50);
                let a = words[(n % 8) as usize];
                let b = words[((n / 8) % 8) as usize];
                let tail = if n % 997 == 0 { " 🎉 nadir" } else { "" };
                insert
                    .execute(params![
                        chat,
                        format!("M{n}"),
                        n,
                        format!("{a} {b} {n}{tail}")
                    ])
                    .unwrap();
            }
        }
        tx.commit().unwrap();
    }
    let started = Instant::now();
    let rare = s.search("nadir", None, None, 50).unwrap();
    let word_ms = started.elapsed().as_millis();
    assert_eq!(rare.hits.len(), 50);
    let started = Instant::now();
    let common = s.search("toplanti isik", None, None, 50).unwrap();
    let common_ms = started.elapsed().as_millis();
    assert_eq!(common.hits.len(), 50);
    assert!(common.more);
    let started = Instant::now();
    let party = s.search("🎉", None, None, 20).unwrap();
    let emoji_ms = started.elapsed().as_millis();
    assert_eq!(party.hits.len(), 20);
    assert!(word_ms < 100, "rare word {word_ms} ms");
    assert!(common_ms < 100, "common words {common_ms} ms");
    assert!(emoji_ms < 100, "emoji {emoji_ms} ms");
}

#[test]
fn the_blocklist_is_kept_and_matched_by_either_id() {
    let mut s = store();
    s.blocked_store(&[BlockedContact {
        jid: BEN_LID.into(),
        jid_alt: Some(BEN.into()),
        blocked_ms: Some(5),
    }])
    .unwrap();
    assert!(s.is_blocked(BEN).unwrap());
    assert!(s.is_blocked(BEN_LID).unwrap());
    assert!(!s.is_blocked(ADA).unwrap());
    s.blocked_set(ADA, None, true, 9).unwrap();
    assert_eq!(s.blocked_read().unwrap()[0].jid, ADA);
    s.blocked_set(BEN, Some(BEN_LID), false, 10).unwrap();
    assert_eq!(s.blocked_read().unwrap().len(), 1);
    assert!(!s.is_blocked(BEN).unwrap());
}

#[test]
fn settings_are_kept_and_forgotten() {
    let mut s = store();
    assert_eq!(s.setting(SETTING_AUDIENCE).unwrap(), None);
    s.set_setting(SETTING_AUDIENCE, Some(r#"{"mode":"except","jids":["x"]}"#))
        .unwrap();
    s.set_setting(SETTING_AUDIENCE, Some(r#"{"mode":"contacts"}"#))
        .unwrap();
    assert_eq!(
        s.setting(SETTING_AUDIENCE).unwrap().as_deref(),
        Some(r#"{"mode":"contacts"}"#)
    );
    s.set_setting(SETTING_AUDIENCE, None).unwrap();
    assert_eq!(s.setting(SETTING_AUDIENCE).unwrap(), None);
}

#[test]
fn the_phones_answer_moves_the_history_cursor() {
    let mut s = store();
    put(&mut s, 1, ADA, "M1", 1_000, "ilk");
    s.history_asked(ADA, 50_000).unwrap();
    let read = s.history_read(ADA).unwrap();
    assert_eq!(read.ask_ms, Some(50_000));
    let asking = read.cursor(true, 50_001);
    assert_eq!(asking.row(false), Row::Asking);
    assert_eq!(
        Cursor {
            gateway_done: true,
            ..asking
        }
        .next(),
        Next::Wait
    );
    // Older messages arrived: the gateway has more.
    s.apply_events(&[env(
        2,
        GatewayEvent::HistoryAnswered {
            chat: ADA.into(),
            older: 12,
            oldest_ms: Some(10),
        },
    )])
    .unwrap();
    let read = s.history_read(ADA).unwrap();
    assert_eq!(
        (read.ask_ms, read.gateway_done, read.phone_start),
        (None, false, false)
    );
    // Then nothing older: the start of the chat.
    s.history_asked(ADA, 60_000).unwrap();
    s.apply_events(&[env(
        3,
        GatewayEvent::HistoryAnswered {
            chat: ADA.into(),
            older: 0,
            oldest_ms: None,
        },
    )])
    .unwrap();
    let read = s.history_read(ADA).unwrap();
    assert!(read.phone_start);
    // A request nobody answers times out in the cursor.
    let mut t = store();
    t.history_asked(BEN, 1_000).unwrap();
    let silent = t.history_read(BEN).unwrap().cursor(true, 1_000 + 30_000);
    assert!(silent.silent);
}

#[test]
fn a_wipe_empties_the_index_blocklist_and_settings() {
    let mut s = store();
    put(&mut s, 1, ADA, "M1", 1_000, "gizli");
    s.blocked_set(ADA, None, true, 1).unwrap();
    s.set_setting(SETTING_PRIVACY, Some("[]")).unwrap();
    s.account_wipe(link_state::Wipe {
        keep_outbox: false,
        account_epoch: None,
        sweep: false,
    })
    .unwrap();
    assert!(s.search("gizli", None, None, 10).unwrap().hits.is_empty());
    assert!(s.blocked_read().unwrap().is_empty());
    assert_eq!(s.setting(SETTING_PRIVACY).unwrap(), None);
    let rows: i64 = s
        .conn
        .query_row("SELECT COUNT(*) FROM message_fts_rows", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 0);
}
