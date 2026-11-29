//! SQLite persistence: instances, hashed connect keys, push tokens and chat
//! history. One connection behind a mutex; every call runs on the blocking
//! pool so the async runtime never waits on disk.

use std::collections::HashMap;
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use rosty_wa_proto::{
    AppId, ChatSummary, InstanceState, InstanceStatus, KeyHash, KeyId, KeyInfo, Reaction,
    RichMessage, ScheduledState, ScheduledText, WaMessage, is_status_chat,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

mod account;
mod expiry;
mod identity;
mod merge;
mod own;
mod people;
mod polls;
mod rich;
mod status;
pub use account::{
    ACCOUNT_TABLES, AccountChange, AccountCheck, HISTORY_STALE_MS, HistoryMark, account_check,
    advance, history_view, is_history_chunk,
};
pub use expiry::{ExpiredMessage, PURGE_BATCH};
pub use identity::{IdentityPage, LearnedPair, MAX_IDENTITY_PAGE, NewPair};
pub use merge::MergeReport;
pub use own::{HistoryAnchor, SEARCH_SCAN_ROWS, SearchPage};
pub use people::{
    BeginOutcome, CancelOutcome, JobChange, JobRow, LookupRow, NewJob, NumberMarks, NumberRow,
    PICTURED_FAILED, PICTURED_OK, PICTURED_TODO,
};
pub use polls::{NewVote, PollSource, StoredVote};
pub use rich::{
    ChatChange, ChatSettings, FetchedProfile, GroupReceipt, MAX_THUMBNAIL_BYTES, MessageChange,
    MessageExtras, ProfileChange, ReceiptCounts, WireIds, apply_change, group_status, merge_edit,
    present,
};
pub use status::{StatusTarget, StoredStatus};

/// Active (not revoked) keys one instance may hold.
pub const MAX_KEYS_PER_INSTANCE: u32 = 32;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("stored json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("limit reached")]
    LimitReached,
    #[error("not found")]
    NotFound,
    #[error("database task failed: {0}")]
    Task(String),
    #[error("{0}")]
    Corrupt(String),
}

/// Opaque id of a linked WhatsApp account on this gateway.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InstanceId(String);

impl InstanceId {
    pub fn from_bytes(bytes: &[u8; 12]) -> Self {
        let mut s = String::with_capacity(24);
        for b in bytes {
            s.push_str(&format!("{b:02x}"));
        }
        Self(s)
    }

    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for InstanceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A key to store: only its hash, never the key itself.
#[derive(Clone, Debug)]
pub struct NewKey {
    pub key_id: KeyId,
    pub hash: KeyHash,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredInstance {
    pub id: InstanceId,
    pub state: InstanceState,
}

/// A key id read back from the database or the wire.
pub fn parse_key_id(s: &str) -> Option<KeyId> {
    serde_json::from_value(serde_json::Value::String(s.to_owned())).ok()
}

/// A chat as a history sync describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct HistoryChat {
    pub jid: String,
    pub name: Option<String>,
    pub is_group: bool,
    pub unread: u32,
    pub last_ms: i64,
    pub messages: Vec<HistoryMessage>,
    /// Archive, pin, mute and unread mark at sync time.
    pub settings: ChatSettings,
}

/// What storing one chunk of a history sync did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HistoryImport {
    /// Chats the chunk wrote.
    pub chats: u32,
    /// Messages that were not stored before.
    pub messages: u32,
    /// Time of the oldest message in the chunk (unix ms).
    pub oldest_ms: Option<i64>,
}

impl HistoryImport {
    /// Adds what another piece of the same chunk did.
    pub fn absorb(&mut self, other: Self) {
        self.chats = self.chats.saturating_add(other.chats);
        self.messages = self.messages.saturating_add(other.messages);
        self.oldest_ms = match (self.oldest_ms, other.oldest_ms) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
    }
}

/// Message rows one transaction of a history import writes at most. A full
/// history is hundreds of thousands of rows: in pieces of this size the
/// database is free for the apps' requests between two of them.
pub const HISTORY_ROWS_PER_TX: usize = 2000;

/// Cuts `chats` into pieces of at most `max_rows` messages each, in order. A
/// chat with more messages than that goes into several pieces, each carrying
/// the chat's own fields again (writing them twice changes nothing).
pub fn history_batches(chats: Vec<HistoryChat>, max_rows: usize) -> Vec<Vec<HistoryChat>> {
    let max_rows = max_rows.max(1);
    let mut batches = Vec::new();
    let mut batch: Vec<HistoryChat> = Vec::new();
    let mut rows = 0;
    for mut chat in chats {
        loop {
            let room = max_rows - rows;
            if chat.messages.len() <= room {
                rows += chat.messages.len();
                batch.push(chat);
                break;
            }
            let rest = chat.messages.split_off(room);
            let tail = HistoryChat {
                messages: rest,
                ..chat.clone_without_messages()
            };
            batch.push(chat);
            batches.push(std::mem::take(&mut batch));
            rows = 0;
            chat = tail;
        }
        if rows >= max_rows {
            batches.push(std::mem::take(&mut batch));
            rows = 0;
        }
    }
    if !batch.is_empty() {
        batches.push(batch);
    }
    batches
}

impl HistoryChat {
    /// The chat's own fields, for the next piece of its messages.
    fn clone_without_messages(&self) -> Self {
        Self {
            jid: self.jid.clone(),
            name: self.name.clone(),
            is_group: self.is_group,
            unread: self.unread,
            last_ms: self.last_ms,
            messages: Vec::new(),
            settings: self.settings,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct HistoryMessage {
    pub message: WaMessage,
    pub extras: MessageExtras,
    /// Reactions the sync carries with the message.
    pub reactions: Vec<Reaction>,
}

/// The 32 raw bytes of a hash (stored as a BLOB).
fn hash_bytes(hash: &KeyHash) -> Vec<u8> {
    let hex = hash.to_hex();
    hex.as_bytes()
        .chunks(2)
        .filter_map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok())
        .collect()
}

fn hash_from_bytes(bytes: &[u8]) -> Option<KeyHash> {
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    KeyHash::from_hex(&hex).ok()
}

fn to_tag<T: serde::Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(s)) => s,
        _ => String::new(),
    }
}

fn from_tag<T: serde::de::DeserializeOwned>(tag: &str) -> Result<T, StoreError> {
    Ok(serde_json::from_value(serde_json::Value::String(
        tag.to_owned(),
    ))?)
}

const MIGRATIONS: &[&str] = &[
    // v1
    "
    CREATE TABLE instances (
        id TEXT PRIMARY KEY,
        created_ms INTEGER NOT NULL,
        state TEXT NOT NULL,
        own_jid TEXT,
        push_name TEXT
    );
    CREATE TABLE keys (
        key_id TEXT PRIMARY KEY,
        instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
        hash BLOB NOT NULL UNIQUE,
        label TEXT NOT NULL,
        created_ms INTEGER NOT NULL,
        last_used_ms INTEGER,
        revoked INTEGER NOT NULL DEFAULT 0
    );
    CREATE INDEX keys_by_instance ON keys(instance_id);
    CREATE TABLE push_tokens (
        instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
        app TEXT NOT NULL,
        token TEXT NOT NULL,
        PRIMARY KEY (instance_id, app)
    );
    CREATE TABLE chats (
        instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
        jid TEXT NOT NULL,
        name TEXT,
        is_group INTEGER NOT NULL DEFAULT 0,
        unread INTEGER NOT NULL DEFAULT 0,
        last_ms INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (instance_id, jid)
    );
    CREATE TABLE messages (
        instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
        chat TEXT NOT NULL,
        id TEXT NOT NULL,
        sender TEXT,
        from_me INTEGER NOT NULL,
        ts_ms INTEGER NOT NULL,
        body_json TEXT NOT NULL,
        raw_proto BLOB,
        PRIMARY KEY (instance_id, chat, id)
    );
    CREATE INDEX messages_by_time ON messages(instance_id, chat, ts_ms);
    CREATE TABLE reactions (
        instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
        chat TEXT NOT NULL,
        id TEXT NOT NULL,
        sender TEXT NOT NULL,
        from_me INTEGER NOT NULL DEFAULT 0,
        emoji TEXT NOT NULL,
        PRIMARY KEY (instance_id, chat, id, sender)
    );
    ",
    // v2
    "
    CREATE TABLE scheduled (
        id TEXT PRIMARY KEY,
        instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
        chat TEXT NOT NULL,
        text TEXT NOT NULL,
        send_at_ms INTEGER NOT NULL,
        created_ms INTEGER NOT NULL,
        state_json TEXT NOT NULL
    );
    CREATE INDEX scheduled_due ON scheduled(state_json, send_at_ms);
    CREATE INDEX scheduled_by_instance ON scheduled(instance_id, send_at_ms);
    ",
    // v3
    "
    ALTER TABLE messages ADD COLUMN meta_json TEXT;
    ALTER TABLE messages ADD COLUMN secret BLOB;
    ALTER TABLE messages ADD COLUMN thumb BLOB;
    CREATE INDEX messages_by_id ON messages(instance_id, id);
    CREATE TABLE chat_settings (
        instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
        jid TEXT NOT NULL,
        archived INTEGER NOT NULL DEFAULT 0,
        pinned INTEGER NOT NULL DEFAULT 0,
        muted_until_ms INTEGER,
        marked_unread INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (instance_id, jid)
    );
    CREATE TABLE profiles (
        instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
        jid TEXT NOT NULL,
        push_name TEXT,
        contact_name TEXT,
        about TEXT,
        picture_id TEXT,
        picture_checked_ms INTEGER NOT NULL DEFAULT 0,
        business INTEGER NOT NULL DEFAULT 0,
        verified_name TEXT,
        fetched_ms INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (instance_id, jid)
    );
    ",
    // v4: how far each group member got with my group messages
    // (1 delivered, 2 read, 3 played), for group-wide ticks.
    "
    CREATE TABLE receipts (
        instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
        chat TEXT NOT NULL,
        id TEXT NOT NULL,
        participant TEXT NOT NULL,
        status INTEGER NOT NULL,
        PRIMARY KEY (instance_id, chat, id, participant)
    );
    ",
    // v5: status updates (stories) live apart from the chats. Older
    // gateways stored them as a `status@broadcast` chat: drop that.
    "
    CREATE TABLE statuses (
        instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
        id TEXT NOT NULL,
        author TEXT NOT NULL,
        participant TEXT NOT NULL,
        from_me INTEGER NOT NULL DEFAULT 0,
        ts_ms INTEGER NOT NULL,
        expires_ms INTEGER NOT NULL,
        item_json TEXT NOT NULL,
        raw_proto BLOB,
        thumb BLOB,
        viewed INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (instance_id, id)
    );
    CREATE INDEX statuses_by_expiry ON statuses(expires_ms);
    DELETE FROM reactions WHERE chat = 'status@broadcast';
    DELETE FROM receipts WHERE chat = 'status@broadcast';
    DELETE FROM messages WHERE chat = 'status@broadcast';
    DELETE FROM chat_settings WHERE jid = 'status@broadcast';
    DELETE FROM chats WHERE jid = 'status@broadcast';
    ",
    // v6: deleted messages are kept, marked: when and by whom ('me' or the
    // JID that deleted it for everyone). Edits keep the text they replaced.
    // Rows an older gateway revoked keep `meta_json.revoked`; their content
    // is already gone and their deletion time unknown.
    "
    ALTER TABLE messages ADD COLUMN deleted_at INTEGER;
    ALTER TABLE messages ADD COLUMN deleted_by TEXT;
    CREATE TABLE message_edits (
        instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
        chat TEXT NOT NULL,
        id TEXT NOT NULL,
        edited_at INTEGER NOT NULL,
        previous_text TEXT NOT NULL,
        PRIMARY KEY (instance_id, chat, id, edited_at)
    );
    ",
    // v7: identity. The LID and phone-number pairs the gateway learned, one
    // row per LID; a new or changed pair gets a fresh, larger `cursor`
    // (AUTOINCREMENT never reuses one), which pages
    // `GET /v1/identity/mappings`. Each message keeps the chat and author ids
    // it arrived under, for the keys and receipts sent back to WhatsApp; rows
    // from before this version have none. The account's own LID sits next to
    // its phone-number JID.
    "
    CREATE TABLE identity_pairs (
        cursor INTEGER PRIMARY KEY AUTOINCREMENT,
        instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
        lid TEXT NOT NULL,
        pn TEXT NOT NULL,
        source TEXT NOT NULL,
        learned_ms INTEGER NOT NULL,
        UNIQUE (instance_id, lid)
    );
    CREATE INDEX identity_pairs_by_pn ON identity_pairs(instance_id, pn);
    ALTER TABLE messages ADD COLUMN wire_chat TEXT;
    ALTER TABLE messages ADD COLUMN wire_sender TEXT;
    ALTER TABLE instances ADD COLUMN own_lid TEXT;
    ",
    // v8: the account and its history sync. `account_epoch` goes up each
    // time another WhatsApp account (own number) is linked to the instance;
    // the rows of the account before are cleared then. `full_history` says
    // the device was paired asking for the full history. The `history_*`
    // columns hold the last chunk of chat history that arrived (its kind,
    // WhatsApp's progress for it, the progress over the whole sync and when),
    // so the sync state survives a restart; NULL until a chunk arrives.
    "
    ALTER TABLE instances ADD COLUMN account_epoch INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE instances ADD COLUMN full_history INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE instances ADD COLUMN history_type TEXT;
    ALTER TABLE instances ADD COLUMN history_progress INTEGER;
    ALTER TABLE instances ADD COLUMN history_overall INTEGER;
    ALTER TABLE instances ADD COLUMN history_ms INTEGER;
    ",
    // v9: people sync v3 (`store/people.rs`). One people job per instance
    // (the primary key), its numbers in the device's order with what is
    // done for each, and the lookup answers WhatsApp gave (until now kept in
    // memory only), so a restart, a cancel or the next job never asks twice
    // for a fresh answer. Only new tables: no existing row is touched.
    "
    CREATE TABLE people_jobs (
        instance_id TEXT PRIMARY KEY REFERENCES instances(id) ON DELETE CASCADE,
        job_id TEXT NOT NULL,
        digest TEXT NOT NULL,
        mode TEXT NOT NULL,
        state TEXT NOT NULL,
        phase TEXT NOT NULL,
        rev INTEGER NOT NULL DEFAULT 0,
        done INTEGER NOT NULL DEFAULT 0,
        total INTEGER NOT NULL DEFAULT 0,
        numbers INTEGER NOT NULL DEFAULT 0,
        eta_ms INTEGER,
        wait_until_ms INTEGER,
        wait_source TEXT,
        error_code TEXT,
        error_message TEXT,
        result_records INTEGER,
        result_pictures INTEGER,
        result_bytes INTEGER,
        account_epoch INTEGER NOT NULL DEFAULT 0,
        created_ms INTEGER NOT NULL,
        updated_ms INTEGER NOT NULL,
        finished_ms INTEGER
    );
    CREATE TABLE people_job_numbers (
        instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
        seq INTEGER NOT NULL,
        jid TEXT NOT NULL,
        have_hash TEXT,
        have_picture TEXT,
        looked INTEGER NOT NULL DEFAULT 0,
        profiled INTEGER NOT NULL DEFAULT 0,
        pictured INTEGER NOT NULL DEFAULT 0,
        spooled_id TEXT,
        PRIMARY KEY (instance_id, seq)
    );
    CREATE TABLE people_lookups (
        instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
        jid TEXT NOT NULL,
        on_whatsapp INTEGER NOT NULL,
        business INTEGER NOT NULL DEFAULT 0,
        verified_name TEXT,
        checked_ms INTEGER NOT NULL,
        PRIMARY KEY (instance_id, jid)
    );
    ",
    // v10: sealed push previews (round 7b). The public half of each app
    // install's push key next to its token: `key_id` names it on the phone,
    // `key_version` is the sealing scheme, `public_key` the raw P-256 point
    // (65 bytes). NULL for a token registered without a key, which keeps the
    // content-free push. Only new nullable columns: every row stays.
    "
    ALTER TABLE push_tokens ADD COLUMN key_id TEXT;
    ALTER TABLE push_tokens ADD COLUMN key_version INTEGER;
    ALTER TABLE push_tokens ADD COLUMN public_key BLOB;
    ",
    // v11: message actions (E6-WA R4). When each member's receipt of my
    // message arrived (`receipts.*_ms`, NULL for receipts stored before; a
    // one-to-one chat now keeps its one person's row too, the chat as
    // participant); the chat's disappearing timer and when it was set
    // (`chat_settings.ephemeral_*`, NULL: off or unknown); when a message
    // disappears (`messages.expires_ms`, from its timer); and the edits and
    // deletes for everyone that arrived before their message
    // (`pending_changes`, applied when it is stored). Only new nullable
    // columns, an index and a new table: every row stays.
    "
    ALTER TABLE receipts ADD COLUMN delivered_ms INTEGER;
    ALTER TABLE receipts ADD COLUMN read_ms INTEGER;
    ALTER TABLE receipts ADD COLUMN played_ms INTEGER;
    ALTER TABLE chat_settings ADD COLUMN ephemeral_s INTEGER;
    ALTER TABLE chat_settings ADD COLUMN ephemeral_ms INTEGER;
    ALTER TABLE messages ADD COLUMN expires_ms INTEGER;
    CREATE INDEX messages_by_expiry ON messages(expires_ms) WHERE expires_ms IS NOT NULL;
    CREATE TABLE pending_changes (
        instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
        chat TEXT NOT NULL,
        id TEXT NOT NULL,
        kind TEXT NOT NULL,
        change_json TEXT NOT NULL,
        at_ms INTEGER NOT NULL,
        PRIMARY KEY (instance_id, chat, id, kind)
    );
    ",
    // v12: polls (E6-WA R5). One row per poll (`id`, the poll's message id)
    // and voter: their newest vote. `voter` names them as chats and authors
    // do (the number first), `voter_alt` their other id; `enc_payload` and
    // `enc_iv` hold a vote that could not be opened yet (it came before its
    // poll), `options_json` the picked option names once it is open (NULL
    // while encrypted; `[]` is a vote taken back). Only a new table: every
    // row stays.
    "
    CREATE TABLE poll_votes (
        instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
        chat TEXT NOT NULL,
        id TEXT NOT NULL,
        voter TEXT NOT NULL,
        voter_alt TEXT,
        ts_ms INTEGER NOT NULL,
        enc_payload BLOB,
        enc_iv BLOB,
        options_json TEXT,
        PRIMARY KEY (instance_id, chat, id, voter)
    );
    ",
    // v13: groups (E6-WA R6). When I left a group or was removed from it
    // (`chat_settings.left_ms`, NULL while I am a member): the chat stays
    // readable and `ChatMeta.left` tells the apps; a join or an add clears
    // it. Only a new nullable column: every row stays.
    "
    ALTER TABLE chat_settings ADD COLUMN left_ms INTEGER;
    ",
    // v14: the account and its history (E6-WA R7). Who viewed my status
    // updates (`status_views`, gone with the update) and who an update posted
    // through this gateway went to (`statuses.recipients_json`, so it can be
    // deleted for the same people; NULL for updates posted elsewhere). Only a
    // new table and a new nullable column: every row stays.
    "
    CREATE TABLE status_views (
        instance_id TEXT NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
        status_id TEXT NOT NULL,
        viewer TEXT NOT NULL,
        viewer_alt TEXT,
        viewed_ms INTEGER NOT NULL,
        PRIMARY KEY (instance_id, status_id, viewer)
    );
    ALTER TABLE statuses ADD COLUMN recipients_json TEXT;
    ",
];

/// The public half of an app install's push key, as stored (round 7b).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DevicePushKey {
    pub key_id: String,
    pub version: u32,
    /// The uncompressed P-256 point (`0x04 | x | y`).
    pub point: [u8; 65],
}

/// Where a push goes: an app's FCM token and, when it registered one, its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PushTarget {
    pub app: AppId,
    pub token: String,
    pub key: Option<DevicePushKey>,
}

/// Brings `conn` to the latest schema using `PRAGMA user_version`.
pub fn migrate(conn: &mut Connection) -> Result<(), StoreError> {
    let current: u32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let latest = MIGRATIONS.len() as u32;
    if current > latest {
        return Err(StoreError::Corrupt(format!(
            "database schema v{current} is newer than this gateway (v{latest})"
        )));
    }
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute_batch(&format!("PRAGMA user_version = {}", index + 1))?;
        tx.commit()?;
    }
    Ok(())
}

#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
}

impl fmt::Debug for Store {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Store")
    }
}

fn lock(conn: &Mutex<Connection>) -> MutexGuard<'_, Connection> {
    // A panic mid-query leaves the connection usable; keep serving.
    conn.lock().unwrap_or_else(|e| e.into_inner())
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        Self::from_connection(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(mut conn: Connection) -> Result<Self, StoreError> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        migrate(&mut conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    async fn run<T, F>(&self, f: F) -> Result<T, StoreError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T, StoreError> + Send + 'static,
    {
        let conn = Arc::clone(&self.conn);
        tokio::task::spawn_blocking(move || f(&mut lock(&conn)))
            .await
            .map_err(|e| StoreError::Task(e.to_string()))?
    }

    /// Creates an instance with its first key. Fails with `LimitReached` when
    /// `max_instances` exist already; the check and the insert share one
    /// transaction so concurrent creates cannot overshoot.
    pub async fn create_instance(
        &self,
        id: InstanceId,
        first_key: NewKey,
        now_ms: i64,
        max_instances: u32,
    ) -> Result<(), StoreError> {
        self.run(move |conn| {
            let tx = conn.transaction()?;
            let count: u32 = tx.query_row("SELECT COUNT(*) FROM instances", [], |r| r.get(0))?;
            if count >= max_instances {
                return Err(StoreError::LimitReached);
            }
            tx.execute(
                "INSERT INTO instances (id, created_ms, state) VALUES (?1, ?2, ?3)",
                params![id.as_str(), now_ms, to_tag(&InstanceState::Linking)],
            )?;
            insert_key(&tx, &id, &first_key, now_ms)?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    /// Stores a pending scheduled text. Fails with `LimitReached` when the
    /// instance already holds `max_pending` pending ones.
    pub async fn add_scheduled(
        &self,
        instance: InstanceId,
        item: ScheduledText,
        max_pending: u32,
    ) -> Result<(), StoreError> {
        let state = pending_json()?;
        self.run(move |conn| {
            let tx = conn.transaction()?;
            let count: u32 = tx.query_row(
                "SELECT COUNT(*) FROM scheduled WHERE instance_id = ?1 AND state_json = ?2",
                params![instance.as_str(), state],
                |r| r.get(0),
            )?;
            if count >= max_pending {
                return Err(StoreError::LimitReached);
            }
            tx.execute(
                "INSERT INTO scheduled
                 (id, instance_id, chat, text, send_at_ms, created_ms, state_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    item.id,
                    instance.as_str(),
                    item.chat,
                    item.text,
                    item.send_at_ms,
                    item.created_ms,
                    serde_json::to_string(&item.state)?
                ],
            )?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    /// Every pending item, plus finished ones that were due at or after
    /// `finished_since_ms`, soonest first.
    pub async fn list_scheduled(
        &self,
        instance: InstanceId,
        finished_since_ms: i64,
    ) -> Result<Vec<ScheduledText>, StoreError> {
        let pending = pending_json()?;
        self.run(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT id, chat, text, send_at_ms, created_ms, state_json FROM scheduled
                 WHERE instance_id = ?1 AND (state_json = ?2 OR send_at_ms >= ?3)
                 ORDER BY send_at_ms, id",
            )?;
            let rows = stmt.query_map(
                params![instance.as_str(), pending, finished_since_ms],
                scheduled_row,
            )?;
            rows.map(|row| row?.into_item()).collect()
        })
        .await
    }

    /// Removes a pending item. False when there is none (unknown id, or it
    /// was sent or failed already).
    pub async fn cancel_scheduled(
        &self,
        instance: InstanceId,
        id: String,
    ) -> Result<bool, StoreError> {
        let pending = pending_json()?;
        self.run(move |conn| {
            let n = conn.execute(
                "DELETE FROM scheduled WHERE id = ?1 AND instance_id = ?2 AND state_json = ?3",
                params![id, instance.as_str(), pending],
            )?;
            Ok(n > 0)
        })
        .await
    }

    /// Pending items of every instance whose time has come, oldest first.
    pub async fn due_scheduled(
        &self,
        now_ms: i64,
        limit: u32,
    ) -> Result<Vec<(InstanceId, ScheduledText)>, StoreError> {
        let pending = pending_json()?;
        self.run(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT id, chat, text, send_at_ms, created_ms, state_json, instance_id
                 FROM scheduled WHERE state_json = ?1 AND send_at_ms <= ?2
                 ORDER BY send_at_ms, id LIMIT ?3",
            )?;
            let rows = stmt.query_map(params![pending, now_ms, limit], |r| {
                Ok((scheduled_row(r)?, r.get::<_, String>(6)?))
            })?;
            let mut out = Vec::new();
            for row in rows {
                let (row, instance) = row?;
                out.push((InstanceId::new(instance), row.into_item()?));
            }
            Ok(out)
        })
        .await
    }

    /// Records the outcome of a pending item. False when it is no longer
    /// pending (cancelled meanwhile).
    pub async fn finish_scheduled(
        &self,
        id: String,
        state: ScheduledState,
    ) -> Result<bool, StoreError> {
        let pending = pending_json()?;
        let state = serde_json::to_string(&state)?;
        self.run(move |conn| {
            let n = conn.execute(
                "UPDATE scheduled SET state_json = ?1 WHERE id = ?2 AND state_json = ?3",
                params![state, id, pending],
            )?;
            Ok(n > 0)
        })
        .await
    }

    /// Deletes finished items that were due before `before_ms`.
    pub async fn prune_scheduled(&self, before_ms: i64) -> Result<usize, StoreError> {
        let pending = pending_json()?;
        self.run(move |conn| {
            Ok(conn.execute(
                "DELETE FROM scheduled WHERE state_json != ?1 AND send_at_ms < ?2",
                params![pending, before_ms],
            )?)
        })
        .await
    }

    pub async fn count_instances(&self) -> Result<u32, StoreError> {
        self.run(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM instances", [], |r| r.get(0))?))
            .await
    }

    pub async fn list_instances(&self) -> Result<Vec<StoredInstance>, StoreError> {
        self.run(|conn| {
            let mut stmt =
                conn.prepare("SELECT id, state FROM instances ORDER BY created_ms, id")?;
            let rows =
                stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
            let mut out = Vec::new();
            for row in rows {
                let (id, state) = row?;
                out.push(StoredInstance {
                    id: InstanceId::new(id),
                    state: from_tag(&state)?,
                });
            }
            Ok(out)
        })
        .await
    }

    pub async fn delete_instance(&self, id: InstanceId) -> Result<bool, StoreError> {
        self.run(move |conn| {
            let n = conn.execute("DELETE FROM instances WHERE id = ?1", [id.as_str()])?;
            Ok(n > 0)
        })
        .await
    }

    /// The stored status of an instance, with its account epoch and history
    /// sync. `epoch` is the process's and is added by whoever sends it.
    pub async fn instance_status(
        &self,
        id: InstanceId,
    ) -> Result<Option<InstanceStatus>, StoreError> {
        let now_ms = crate::now_ms();
        self.run(move |conn| {
            let row = conn
                .query_row(
                    "SELECT state, own_jid, push_name, own_lid, account_epoch, full_history,
                     history_type, history_progress, history_overall, history_ms
                     FROM instances WHERE id = ?1",
                    [id.as_str()],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, Option<String>>(1)?,
                            r.get::<_, Option<String>>(2)?,
                            r.get::<_, Option<String>>(3)?,
                            account::account_row(r, 4),
                        ))
                    },
                )
                .optional()?;
            row.map(|(state, own_jid, push_name, own_lid, account)| {
                let account = account?;
                Ok(InstanceStatus {
                    instance_id: id.to_string(),
                    state: from_tag(&state)?,
                    own_jid,
                    push_name,
                    own_lid,
                    epoch: None,
                    account_epoch: Some(account.account_epoch),
                    history: Some(account::history_status(conn, &id, &account, now_ms)?),
                })
            })
            .transpose()
        })
        .await
    }

    pub async fn set_state(
        &self,
        id: InstanceId,
        state: InstanceState,
        own_jid: Option<String>,
        push_name: Option<String>,
    ) -> Result<(), StoreError> {
        self.set_state_with_lid(id, state, own_jid, push_name, None)
            .await
    }

    /// [`Self::set_state`] with the account's own LID.
    pub async fn set_state_with_lid(
        &self,
        id: InstanceId,
        state: InstanceState,
        own_jid: Option<String>,
        push_name: Option<String>,
        own_lid: Option<String>,
    ) -> Result<(), StoreError> {
        self.run(move |conn| {
            // Keep what we know when a later event does not repeat it.
            conn.execute(
                "UPDATE instances SET state = ?2, own_jid = COALESCE(?3, own_jid),
                 push_name = COALESCE(?4, push_name), own_lid = COALESCE(?5, own_lid)
                 WHERE id = ?1",
                params![id.as_str(), to_tag(&state), own_jid, push_name, own_lid],
            )?;
            Ok(())
        })
        .await
    }

    /// Looks a key up by its hash. A revoked key finds nothing. Bumps
    /// `last_used_ms` on a hit.
    pub async fn instance_for_key(
        &self,
        hash: KeyHash,
        now_ms: i64,
    ) -> Result<Option<(InstanceId, KeyId)>, StoreError> {
        self.run(move |conn| {
            let row = conn
                .query_row(
                    "SELECT instance_id, key_id, hash FROM keys WHERE hash = ?1 AND revoked = 0",
                    [hash_bytes(&hash)],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, Vec<u8>>(2)?,
                        ))
                    },
                )
                .optional()?;
            let Some((instance, key_id, stored)) = row else {
                return Ok(None);
            };
            let stored = hash_from_bytes(&stored);
            if !stored.is_some_and(|s| s.ct_eq(&hash)) {
                return Ok(None);
            }
            let key_id = parse_key_id(&key_id)
                .ok_or_else(|| StoreError::Corrupt("bad key id in database".into()))?;
            conn.execute(
                "UPDATE keys SET last_used_ms = ?2 WHERE key_id = ?1",
                params![key_id.as_str(), now_ms],
            )?;
            Ok(Some((InstanceId::new(instance), key_id)))
        })
        .await
    }

    /// True while the key exists and is not revoked.
    pub async fn key_active(&self, key_id: KeyId) -> Result<bool, StoreError> {
        self.run(move |conn| {
            let n: u32 = conn.query_row(
                "SELECT COUNT(*) FROM keys WHERE key_id = ?1 AND revoked = 0",
                [key_id.as_str()],
                |r| r.get(0),
            )?;
            Ok(n > 0)
        })
        .await
    }

    pub async fn mint_key(
        &self,
        instance: InstanceId,
        key: NewKey,
        now_ms: i64,
    ) -> Result<(), StoreError> {
        self.run(move |conn| {
            let tx = conn.transaction()?;
            let exists: u32 = tx.query_row(
                "SELECT COUNT(*) FROM instances WHERE id = ?1",
                [instance.as_str()],
                |r| r.get(0),
            )?;
            if exists == 0 {
                return Err(StoreError::NotFound);
            }
            let active: u32 = tx.query_row(
                "SELECT COUNT(*) FROM keys WHERE instance_id = ?1 AND revoked = 0",
                [instance.as_str()],
                |r| r.get(0),
            )?;
            if active >= MAX_KEYS_PER_INSTANCE {
                return Err(StoreError::LimitReached);
            }
            insert_key(&tx, &instance, &key, now_ms)?;
            tx.commit()?;
            Ok(())
        })
        .await
    }

    pub async fn list_keys(&self, instance: InstanceId) -> Result<Vec<KeyInfo>, StoreError> {
        self.run(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT key_id, label, created_ms, last_used_ms FROM keys
                 WHERE instance_id = ?1 AND revoked = 0 ORDER BY created_ms, key_id",
            )?;
            let rows = stmt.query_map([instance.as_str()], |r| {
                Ok(KeyInfo {
                    key_id: r.get(0)?,
                    label: r.get(1)?,
                    created_ms: r.get(2)?,
                    last_used_ms: r.get(3)?,
                    current: false,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
        .await
    }

    /// Revokes a key of `instance`. False when there is no such live key.
    pub async fn revoke_key(
        &self,
        instance: InstanceId,
        key_id: String,
    ) -> Result<bool, StoreError> {
        self.run(move |conn| {
            let n = conn.execute(
                "UPDATE keys SET revoked = 1 WHERE instance_id = ?1 AND key_id = ?2 AND revoked = 0",
                params![instance.as_str(), key_id],
            )?;
            Ok(n > 0)
        })
        .await
    }

    /// Registers `token` for `app` without a push key: the app gets
    /// content-free pushes, and a key it registered before is forgotten.
    pub async fn set_push_token(
        &self,
        instance: InstanceId,
        app: AppId,
        token: String,
    ) -> Result<(), StoreError> {
        self.set_push_target(instance, app, token, None).await
    }

    /// Registers `token` for `app` with its push key (or none). One row per
    /// instance and app; a new registration replaces token and key together.
    pub async fn set_push_target(
        &self,
        instance: InstanceId,
        app: AppId,
        token: String,
        key: Option<DevicePushKey>,
    ) -> Result<(), StoreError> {
        self.run(move |conn| {
            let (key_id, version, point) = match key {
                Some(k) => (Some(k.key_id), Some(k.version), Some(k.point.to_vec())),
                None => (None, None, None),
            };
            conn.execute(
                "INSERT INTO push_tokens (instance_id, app, token, key_id, key_version, public_key)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(instance_id, app) DO UPDATE SET token = excluded.token,
                    key_id = excluded.key_id, key_version = excluded.key_version,
                    public_key = excluded.public_key",
                params![
                    instance.as_str(),
                    to_tag(&app),
                    token,
                    key_id,
                    version,
                    point
                ],
            )?;
            Ok(())
        })
        .await
    }

    /// Every token of the instance with its push key, if the app gave one. A
    /// key that does not read back as a P-256 point counts as no key.
    pub async fn push_targets(&self, instance: InstanceId) -> Result<Vec<PushTarget>, StoreError> {
        self.run(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT app, token, key_id, key_version, public_key FROM push_tokens
                 WHERE instance_id = ?1 ORDER BY app",
            )?;
            let rows = stmt.query_map([instance.as_str()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<u32>>(3)?,
                    r.get::<_, Option<Vec<u8>>>(4)?,
                ))
            })?;
            let mut out = Vec::new();
            for row in rows {
                let (app, token, key_id, version, point) = row?;
                let key = match (key_id, version, point) {
                    (Some(key_id), Some(version), Some(point)) => {
                        <[u8; 65]>::try_from(point).ok().map(|point| DevicePushKey {
                            key_id,
                            version,
                            point,
                        })
                    }
                    _ => None,
                };
                out.push(PushTarget {
                    app: from_tag(&app)?,
                    token,
                    key,
                });
            }
            Ok(out)
        })
        .await
    }

    /// The stored name of a chat (`None` when it has none or is unknown).
    pub async fn chat_name(
        &self,
        instance: InstanceId,
        jid: String,
    ) -> Result<Option<String>, StoreError> {
        self.run(move |conn| {
            let name = conn
                .query_row(
                    "SELECT name FROM chats WHERE instance_id = ?1 AND jid = ?2",
                    params![instance.as_str(), jid],
                    |r| r.get::<_, Option<String>>(0),
                )
                .optional()?
                .flatten();
            Ok(name)
        })
        .await
    }

    /// Forgets a device token (FCM said it is dead).
    pub async fn delete_push_token(
        &self,
        instance: InstanceId,
        token: String,
    ) -> Result<(), StoreError> {
        self.run(move |conn| {
            conn.execute(
                "DELETE FROM push_tokens WHERE instance_id = ?1 AND token = ?2",
                params![instance.as_str(), token],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn push_tokens(
        &self,
        instance: InstanceId,
    ) -> Result<Vec<(AppId, String)>, StoreError> {
        self.run(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT app, token FROM push_tokens WHERE instance_id = ?1 ORDER BY app",
            )?;
            let rows = stmt.query_map([instance.as_str()], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?;
            let mut out = Vec::new();
            for row in rows {
                let (app, token) = row?;
                out.push((from_tag(&app)?, token));
            }
            Ok(out)
        })
        .await
    }

    /// Creates the chat or refreshes it. A `None` name keeps the stored one;
    /// `last_ms` only moves forward; `unread_delta` is added to the counter.
    pub async fn upsert_chat(
        &self,
        instance: InstanceId,
        jid: String,
        name: Option<String>,
        is_group: bool,
        last_ms: i64,
        unread_delta: u32,
    ) -> Result<(), StoreError> {
        self.run(move |conn| {
            upsert_chat(
                conn,
                &instance,
                &jid,
                name.as_deref(),
                is_group,
                last_ms,
                unread_delta,
            )
        })
        .await
    }

    /// Stores a message and bumps its chat in one transaction. False when the
    /// message was already there (history sync and live delivery can overlap).
    pub async fn insert_message(
        &self,
        instance: InstanceId,
        message: WaMessage,
        raw_proto: Option<Vec<u8>>,
    ) -> Result<bool, StoreError> {
        let extras = MessageExtras {
            raw_proto,
            ..Default::default()
        };
        self.insert_message_full(instance, message, extras).await
    }

    pub async fn set_reaction(
        &self,
        instance: InstanceId,
        chat: String,
        id: String,
        reaction: Reaction,
    ) -> Result<(), StoreError> {
        self.run(move |conn| {
            let sender = reaction_key(reaction.sender, reaction.from_me);
            if reaction.emoji.is_empty() {
                conn.execute(
                    "DELETE FROM reactions WHERE instance_id = ?1 AND chat = ?2 AND id = ?3 AND sender = ?4",
                    params![instance.as_str(), chat, id, sender],
                )?;
            } else {
                conn.execute(
                    "INSERT INTO reactions (instance_id, chat, id, sender, from_me, emoji)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT(instance_id, chat, id, sender)
                     DO UPDATE SET emoji = excluded.emoji, from_me = excluded.from_me",
                    params![instance.as_str(), chat, id, sender, reaction.from_me, reaction.emoji],
                )?;
            }
            Ok(())
        })
        .await
    }

    /// Sets the display name of a chat that already exists (a group whose
    /// subject is known). Does nothing for an unknown chat, so listing groups
    /// does not fill the inbox with chats nobody wrote in.
    pub async fn rename_chat(
        &self,
        instance: InstanceId,
        jid: String,
        name: String,
    ) -> Result<(), StoreError> {
        self.run(move |conn| {
            conn.execute(
                "UPDATE chats SET name = ?3 WHERE instance_id = ?1 AND jid = ?2",
                params![instance.as_str(), jid, name],
            )?;
            Ok(())
        })
        .await
    }

    /// The media message `id` and its encoded WhatsApp message, if stored
    /// (the newest one when several chats reuse the id).
    pub async fn media_source(
        &self,
        instance: InstanceId,
        id: String,
    ) -> Result<Option<(WaMessage, Option<Vec<u8>>)>, StoreError> {
        self.run(move |conn| {
            let row = conn
                .query_row(
                    "SELECT chat, sender, from_me, ts_ms, body_json, raw_proto FROM messages
                     WHERE instance_id = ?1 AND id = ?2 ORDER BY ts_ms DESC LIMIT 1",
                    params![instance.as_str(), id],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, Option<String>>(1)?,
                            r.get::<_, bool>(2)?,
                            r.get::<_, i64>(3)?,
                            r.get::<_, String>(4)?,
                            r.get::<_, Option<Vec<u8>>>(5)?,
                        ))
                    },
                )
                .optional()?;
            let Some((chat, sender, from_me, timestamp_ms, body, raw)) = row else {
                return Ok(None);
            };
            Ok(Some((
                WaMessage {
                    id,
                    chat,
                    sender,
                    from_me,
                    timestamp_ms,
                    body: serde_json::from_str(&body)?,
                    reactions: Vec::new(),
                    chat_alt: None,
                    sender_alt: None,
                },
                raw,
            )))
        })
        .await
    }

    pub async fn clear_unread(&self, instance: InstanceId, chat: String) -> Result<(), StoreError> {
        self.run(move |conn| {
            conn.execute(
                "UPDATE chats SET unread = 0 WHERE instance_id = ?1 AND jid = ?2",
                params![instance.as_str(), chat],
            )?;
            Ok(())
        })
        .await
    }

    /// One message of a chat, with its reactions. A deleted message reads as
    /// `unsupported`, so it is neither quoted nor edited.
    pub async fn message(
        &self,
        instance: InstanceId,
        chat: String,
        id: String,
    ) -> Result<Option<WaMessage>, StoreError> {
        self.run(move |conn| {
            Ok(rich::message_row(conn, &instance, &chat, &id)?.map(|rich| rich.message))
        })
        .await
    }

    /// Chats and messages from a history sync, written in transactions of at
    /// most [`HISTORY_ROWS_PER_TX`] messages. Messages already stored are
    /// kept as they are, so a sync that stopped half way (a crash, a failed
    /// transaction) is simply imported again.
    pub async fn import_history(
        &self,
        instance: InstanceId,
        chats: Vec<HistoryChat>,
    ) -> Result<HistoryImport, StoreError> {
        // Status updates are stored apart, never as a chat.
        let chats: Vec<HistoryChat> = chats
            .into_iter()
            .filter(|c| !is_status_chat(&c.jid))
            .collect();
        let mut report = HistoryImport {
            chats: u32::try_from(chats.len()).unwrap_or(u32::MAX),
            messages: 0,
            oldest_ms: chats
                .iter()
                .flat_map(|c| &c.messages)
                .map(|m| m.message.timestamp_ms)
                .filter(|&ts| ts > 0)
                .min(),
        };
        for batch in history_batches(chats, HISTORY_ROWS_PER_TX) {
            let fresh = self.import_history_batch(instance.clone(), batch).await?;
            report.messages = report.messages.saturating_add(fresh);
        }
        Ok(report)
    }

    /// One transaction of [`Self::import_history`]. Returns how many of the
    /// messages were new.
    async fn import_history_batch(
        &self,
        instance: InstanceId,
        chats: Vec<HistoryChat>,
    ) -> Result<u32, StoreError> {
        self.run(move |conn| {
            let tx = conn.transaction()?;
            let mut written = 0u32;
            for chat in &chats {
                tx.execute(
                    "INSERT INTO chats (instance_id, jid, name, is_group, unread, last_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT(instance_id, jid) DO UPDATE SET
                        name = COALESCE(excluded.name, name),
                        is_group = excluded.is_group,
                        unread = MAX(unread, excluded.unread),
                        last_ms = MAX(last_ms, excluded.last_ms)",
                    params![
                        instance.as_str(),
                        chat.jid,
                        chat.name,
                        chat.is_group,
                        chat.unread,
                        chat.last_ms
                    ],
                )?;
                rich::write_settings(&tx, &instance, &chat.jid, &chat.settings)?;
                for row in &chat.messages {
                    let fresh = rich::insert_row(&tx, &instance, &chat.jid, &row.message, &row.extras)?;
                    if !fresh {
                        continue;
                    }
                    for reaction in row.reactions.iter().filter(|r| !r.emoji.is_empty()) {
                        tx.execute(
                            "INSERT OR IGNORE INTO reactions (instance_id, chat, id, sender, from_me, emoji)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                            params![
                                instance.as_str(),
                                chat.jid,
                                row.message.id,
                                reaction_key(reaction.sender.clone(), reaction.from_me),
                                reaction.from_me,
                                reaction.emoji
                            ],
                        )?;
                    }
                    written += 1;
                }
            }
            tx.commit()?;
            Ok(written)
        })
        .await
    }

    /// Messages of `chat`, newest first, older than `before_ms` when given.
    pub async fn messages(
        &self,
        instance: InstanceId,
        chat: String,
        before_ms: Option<i64>,
        limit: u32,
    ) -> Result<Vec<WaMessage>, StoreError> {
        Ok(self
            .messages_rich(instance, chat, before_ms, limit)
            .await?
            .into_iter()
            .map(|rich| rich.message)
            .collect())
    }

    /// Chats, most recently active first, each with its newest message.
    pub async fn chats(&self, instance: InstanceId) -> Result<Vec<ChatSummary>, StoreError> {
        self.run(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT jid, name, is_group, unread FROM chats
                 WHERE instance_id = ?1 AND jid != 'status@broadcast'
                 ORDER BY last_ms DESC, jid",
            )?;
            let rows = stmt.query_map([instance.as_str()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, bool>(2)?,
                    r.get::<_, u32>(3)?,
                ))
            })?;
            let mut alts = identity::Alts::new(conn, &instance);
            let mut out = Vec::new();
            for row in rows {
                let (jid, name, is_group, unread) = row?;
                let last = last_message(conn, &instance, &jid)?;
                out.push(ChatSummary {
                    alt: alts.of(&jid, None)?,
                    jid,
                    name,
                    last,
                    unread,
                    is_group,
                });
            }
            Ok(out)
        })
        .await
    }
}

fn pending_json() -> Result<String, StoreError> {
    Ok(serde_json::to_string(&ScheduledState::Pending)?)
}

struct ScheduledRow {
    id: String,
    chat: String,
    text: String,
    send_at_ms: i64,
    created_ms: i64,
    state_json: String,
}

fn scheduled_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<ScheduledRow> {
    Ok(ScheduledRow {
        id: r.get(0)?,
        chat: r.get(1)?,
        text: r.get(2)?,
        send_at_ms: r.get(3)?,
        created_ms: r.get(4)?,
        state_json: r.get(5)?,
    })
}

impl ScheduledRow {
    fn into_item(self) -> Result<ScheduledText, StoreError> {
        Ok(ScheduledText {
            state: serde_json::from_str(&self.state_json)?,
            id: self.id,
            chat: self.chat,
            text: self.text,
            send_at_ms: self.send_at_ms,
            created_ms: self.created_ms,
        })
    }
}

fn insert_key(
    tx: &Transaction<'_>,
    instance: &InstanceId,
    key: &NewKey,
    now_ms: i64,
) -> Result<(), StoreError> {
    tx.execute(
        "INSERT INTO keys (key_id, instance_id, hash, label, created_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            key.key_id.as_str(),
            instance.as_str(),
            hash_bytes(&key.hash),
            key.label,
            now_ms
        ],
    )?;
    Ok(())
}

fn upsert_chat(
    conn: &Connection,
    instance: &InstanceId,
    jid: &str,
    name: Option<&str>,
    is_group: bool,
    last_ms: i64,
    unread_delta: u32,
) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO chats (instance_id, jid, name, is_group, unread, last_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(instance_id, jid) DO UPDATE SET
            name = COALESCE(excluded.name, name),
            is_group = excluded.is_group,
            unread = unread + excluded.unread,
            last_ms = MAX(last_ms, excluded.last_ms)",
        params![
            instance.as_str(),
            jid,
            name,
            is_group,
            unread_delta,
            last_ms
        ],
    )?;
    Ok(())
}

/// Stands in for the reactor's JID in the `reactions` key when the message
/// does not name one (one-to-one chats), so that my reaction and theirs to the
/// same message do not overwrite each other. Not a valid JID.
const OWN_REACTION_KEY: &str = "@me";

fn reaction_key(sender: Option<String>, from_me: bool) -> String {
    sender.unwrap_or_else(|| if from_me { OWN_REACTION_KEY } else { "" }.to_owned())
}

fn reactions_of(
    conn: &Connection,
    instance: &InstanceId,
    chat: &str,
    alts: &mut identity::Alts<'_>,
) -> Result<HashMap<String, Vec<Reaction>>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, sender, from_me, emoji FROM reactions
         WHERE instance_id = ?1 AND chat = ?2 ORDER BY id, sender",
    )?;
    let rows = stmt.query_map(params![instance.as_str(), chat], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, bool>(2)?,
            r.get::<_, String>(3)?,
        ))
    })?;
    let mut map: HashMap<String, Vec<Reaction>> = HashMap::new();
    for row in rows {
        let (id, sender, from_me, emoji) = row?;
        let sender = (!sender.is_empty() && sender != OWN_REACTION_KEY).then_some(sender);
        map.entry(id).or_default().push(Reaction {
            sender_alt: match sender.as_deref() {
                Some(sender) => alts.of(sender, None)?,
                None => None,
            },
            sender,
            from_me,
            emoji,
        });
    }
    Ok(map)
}

fn last_message(
    conn: &Connection,
    instance: &InstanceId,
    chat: &str,
) -> Result<Option<WaMessage>, StoreError> {
    Ok(last_message_row(conn, instance, chat)?.map(|rich| rich.message))
}

/// The newest message of `chat` with its meta, as apps see it (without its
/// edit history: a chat list does not show it).
fn last_message_row(
    conn: &Connection,
    instance: &InstanceId,
    chat: &str,
) -> Result<Option<RichMessage>, StoreError> {
    let row = conn
        .query_row(
            &format!(
                "SELECT {} FROM messages
                 WHERE instance_id = ?1 AND chat = ?2 ORDER BY ts_ms DESC, id DESC LIMIT 1",
                rich::ROW_COLUMNS
            ),
            params![instance.as_str(), chat],
            rich::StoredRow::read,
        )
        .optional()?;
    let Some(row) = row else {
        return Ok(None);
    };
    let mut alts = identity::Alts::new(conn, instance);
    let mut reactions = reactions_of(conn, instance, chat, &mut alts)?;
    let mut edits = HashMap::new();
    row.into_rich(chat, &mut reactions, &mut edits, &mut alts)
        .map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosty_wa_proto::{ConnectKey, MessageBody};

    fn new_key(seed: u8, label: &str) -> (ConnectKey, NewKey) {
        let key = ConnectKey::from_bytes(&[seed; 32]);
        let new = NewKey {
            key_id: KeyId::from_bytes(&[seed; 8]),
            hash: key.hash(),
            label: label.to_owned(),
        };
        (key, new)
    }

    fn id(n: u8) -> InstanceId {
        InstanceId::from_bytes(&[n; 12])
    }

    fn text(chat: &str, id: &str, ts: i64, from_me: bool) -> WaMessage {
        WaMessage {
            id: id.into(),
            chat: chat.into(),
            sender: None,
            from_me,
            timestamp_ms: ts,
            body: MessageBody::Text(format!("hello {id}")),
            reactions: vec![],
            chat_alt: None,
            sender_alt: None,
        }
    }

    #[tokio::test]
    async fn migration_sets_user_version_and_is_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gateway.db");
        drop(Store::open(&path).unwrap());
        // Re-opening runs no migration again and must keep the data.
        let store = Store::open(&path).unwrap();
        store
            .create_instance(id(1), new_key(1, "a").1, 10, 4)
            .await
            .unwrap();
        drop(store);
        let store = Store::open(&path).unwrap();
        assert_eq!(store.count_instances().await.unwrap(), 1);

        let conn = Connection::open(&path).unwrap();
        let version: u32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, MIGRATIONS.len() as u32);
        let tables: Vec<String> = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        for t in [
            "chats",
            "instances",
            "keys",
            "messages",
            "push_tokens",
            "reactions",
            "scheduled",
            "chat_settings",
            "profiles",
            "receipts",
            "statuses",
            "message_edits",
            "people_jobs",
            "people_job_numbers",
            "people_lookups",
            "status_views",
        ] {
            assert!(tables.iter().any(|n| n == t), "missing {t}: {tables:?}");
        }
    }

    #[tokio::test]
    async fn v1_database_upgrades_to_the_latest_and_keeps_its_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gateway.db");
        {
            let mut conn = Connection::open(&path).unwrap();
            conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
            let tx = conn.transaction().unwrap();
            tx.execute_batch(MIGRATIONS[0]).unwrap();
            tx.execute_batch("PRAGMA user_version = 1").unwrap();
            tx.execute(
                "INSERT INTO instances (id, created_ms, state) VALUES ('old', 1, 'connected')",
                [],
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let store = Store::open(&path).unwrap();
        assert_eq!(store.count_instances().await.unwrap(), 1);
        let item = sched("s1", 100);
        store
            .add_scheduled(InstanceId::new("old"), item.clone(), 5)
            .await
            .unwrap();
        drop(store);
        // A second open must not migrate again or lose anything.
        let store = Store::open(&path).unwrap();
        assert_eq!(store.count_instances().await.unwrap(), 1);
        assert_eq!(
            store
                .list_scheduled(InstanceId::new("old"), 0)
                .await
                .unwrap(),
            vec![item]
        );
        let conn = Connection::open(&path).unwrap();
        let version: u32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, MIGRATIONS.len() as u32);
    }

    /// A v7 database (the release before the account epoch) upgrades in
    /// place: its rows stay, the new columns start at their defaults.
    #[tokio::test]
    async fn v7_database_upgrades_to_the_account_epoch_and_keeps_its_rows() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gateway.db");
        {
            let mut conn = Connection::open(&path).unwrap();
            conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
            let tx = conn.transaction().unwrap();
            for sql in &MIGRATIONS[..7] {
                tx.execute_batch(sql).unwrap();
            }
            tx.execute_batch("PRAGMA user_version = 7").unwrap();
            tx.execute(
                "INSERT INTO instances (id, created_ms, state, own_jid, push_name, own_lid)
                 VALUES ('old', 1, 'connected', '100000000001@s.whatsapp.net', 'Ada', '9@lid')",
                [],
            )
            .unwrap();
            tx.execute(
                "INSERT INTO chats (instance_id, jid, last_ms)
                 VALUES ('old', '100000000002@s.whatsapp.net', 7)",
                [],
            )
            .unwrap();
            tx.execute(
                "INSERT INTO messages (instance_id, chat, id, from_me, ts_ms, body_json)
                 VALUES ('old', '100000000002@s.whatsapp.net', 'M', 0, 7, '{\"text\":\"hi\"}')",
                [],
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let store = Store::open(&path).unwrap();
        let status = store
            .instance_status(InstanceId::new("old"))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            status,
            InstanceStatus {
                instance_id: "old".into(),
                state: InstanceState::Connected,
                own_jid: Some("100000000001@s.whatsapp.net".into()),
                push_name: Some("Ada".into()),
                own_lid: Some("9@lid".into()),
                epoch: None,
                account_epoch: Some(0),
                history: Some(rosty_wa_proto::HistoryStatus {
                    state: rosty_wa_proto::HistoryState::Idle,
                    progress: None,
                    chats: 1,
                    messages: 1,
                    oldest_ms: Some(7),
                }),
            }
        );
        // The same account connecting after the upgrade clears nothing.
        assert_eq!(
            store
                .link_account(
                    InstanceId::new("old"),
                    Some("100000000001@s.whatsapp.net".into()),
                    None
                )
                .await
                .unwrap(),
            None
        );
        assert_eq!(store.chats(InstanceId::new("old")).await.unwrap().len(), 1);
        let conn = Connection::open(&path).unwrap();
        let version: u32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, MIGRATIONS.len() as u32);
    }

    /// A v8 database (the release before people sync v3) upgrades in place: v9 only adds the three people
    /// tables, every row stays, and opening again migrates nothing.
    #[tokio::test]
    async fn v8_database_upgrades_to_the_people_tables_and_keeps_its_rows() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gateway.db");
        {
            let mut conn = Connection::open(&path).unwrap();
            conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
            let tx = conn.transaction().unwrap();
            for sql in &MIGRATIONS[..8] {
                tx.execute_batch(sql).unwrap();
            }
            tx.execute_batch("PRAGMA user_version = 8").unwrap();
            tx.execute(
                "INSERT INTO instances (id, created_ms, state, own_jid, account_epoch)
                 VALUES ('old', 1, 'connected', '100000000001@s.whatsapp.net', 2)",
                [],
            )
            .unwrap();
            tx.execute(
                "INSERT INTO profiles (instance_id, jid, push_name) VALUES ('old', '100000000002@s.whatsapp.net', 'Ada')",
                [],
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let store = Store::open(&path).unwrap();
        let profiles = store
            .profiles(
                InstanceId::new("old"),
                vec!["100000000002@s.whatsapp.net".into()],
            )
            .await
            .unwrap();
        assert_eq!(profiles[0].push_name.as_deref(), Some("Ada"));
        assert!(
            store
                .people_job(InstanceId::new("old"), 1)
                .await
                .unwrap()
                .is_none()
        );
        // A job takes the instance's account epoch.
        let (_, job) = store
            .people_begin(
                InstanceId::new("old"),
                NewJob {
                    job_id: "j".into(),
                    digest: "d".into(),
                    mode: rosty_wa_proto::PeopleSyncMode::Auto,
                    entries: Vec::new(),
                },
                5,
            )
            .await
            .unwrap();
        assert_eq!(job.account_epoch, 2);
        drop(store);
        let store = Store::open(&path).unwrap();
        assert!(
            store
                .people_job(InstanceId::new("old"), 6)
                .await
                .unwrap()
                .is_some()
        );
        let conn = Connection::open(&path).unwrap();
        let version: u32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, MIGRATIONS.len() as u32);
    }

    /// E6-WA R7: a v13 file gains `status_views` and `statuses.recipients_json`; its status rows stay and
    /// read with no views.
    #[tokio::test]
    async fn v13_database_upgrades_to_v14_and_keeps_its_statuses() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gateway.db");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            for sql in &MIGRATIONS[..13] {
                tx.execute_batch(sql).unwrap();
            }
            tx.execute_batch("PRAGMA user_version = 13").unwrap();
            tx.execute(
                "INSERT INTO instances (id, created_ms, state) VALUES ('old', 1, 'connected')",
                [],
            )
            .unwrap();
            tx.execute(
                "INSERT INTO statuses (instance_id, id, author, participant, from_me, ts_ms, expires_ms, item_json)
                 VALUES ('old', 'S1', '100000000001@s.whatsapp.net', '100000000001@s.whatsapp.net', 1, 10,
                         9000000000000, '{\"id\":\"S1\",\"author\":\"100000000001@s.whatsapp.net\",\"timestamp_ms\":10}')",
                [],
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let store = Store::open(&path).unwrap();
        let old = InstanceId::new("old");
        let items = store.statuses(old.clone(), 20).await.unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(
            store.own_status_counts(old.clone()).await.unwrap(),
            vec![("S1".into(), 0, false)]
        );
        assert!(
            store
                .status_recipients(old.clone(), "S1".into())
                .await
                .unwrap()
                .is_none()
        );
        assert!(
            store
                .record_status_view(
                    old.clone(),
                    "S1".into(),
                    "100000000002@s.whatsapp.net".into(),
                    None,
                    30
                )
                .await
                .unwrap()
        );
        drop(store);
        let conn = Connection::open(&path).unwrap();
        let version: u32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 14);
        assert_eq!(MIGRATIONS.len(), 14);
    }

    fn history_chat(jid: &str, ids: std::ops::Range<i64>) -> HistoryChat {
        HistoryChat {
            jid: jid.into(),
            name: Some("n".into()),
            is_group: false,
            unread: 2,
            last_ms: ids.end,
            messages: ids
                .map(|n| HistoryMessage {
                    message: text(jid, &format!("M{n}"), 1000 + n, false),
                    extras: MessageExtras::default(),
                    reactions: vec![],
                })
                .collect(),
            settings: ChatSettings::default(),
        }
    }

    #[test]
    fn history_is_cut_into_bounded_pieces() {
        let sizes = |batches: &[Vec<HistoryChat>]| {
            batches
                .iter()
                .map(|b| b.iter().map(|c| c.messages.len()).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        };
        let chats = vec![
            history_chat("a@s.whatsapp.net", 0..3),
            history_chat("b@s.whatsapp.net", 0..9),
            history_chat("c@s.whatsapp.net", 0..0),
            history_chat("d@s.whatsapp.net", 0..4),
        ];
        let batches = history_batches(chats.clone(), 4);
        // No piece holds more than four messages; the big chat is cut and
        // every piece of it still names the chat.
        assert_eq!(sizes(&batches), [vec![3, 1], vec![4], vec![4], vec![0, 4]]);
        assert!(
            batches
                .iter()
                .all(|b| { b.iter().map(|c| c.messages.len()).sum::<usize>() <= 4 })
        );
        assert_eq!(batches[1][0].jid, "b@s.whatsapp.net");
        assert_eq!(batches[1][0].name.as_deref(), Some("n"));
        // Nothing is lost or reordered.
        let ids = |chats: &[HistoryChat]| {
            chats
                .iter()
                .flat_map(|c| {
                    c.messages
                        .iter()
                        .map(|m| (c.jid.clone(), m.message.id.clone()))
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&batches.concat()), ids(&chats));

        assert_eq!(
            sizes(&history_batches(chats.clone(), usize::MAX)),
            [vec![3, 9, 0, 4]]
        );
        // A limit of zero still makes progress, one message at a time.
        assert_eq!(history_batches(chats, 0).len(), 16);
        assert!(history_batches(Vec::new(), 4).is_empty());
    }

    /// More rows than one transaction takes: all of them arrive, the report
    /// counts what was new, and a second import of the same chunk adds none.
    #[tokio::test]
    async fn a_large_history_is_imported_in_several_transactions() {
        let store = Store::open_in_memory().unwrap();
        store
            .create_instance(id(1), new_key(1, "a").1, 1, 4)
            .await
            .unwrap();
        let rows = HISTORY_ROWS_PER_TX as i64 * 2 + 500;
        let chats = vec![
            history_chat("a@s.whatsapp.net", 0..rows),
            history_chat("b@s.whatsapp.net", 0..10),
        ];
        let report = store.import_history(id(1), chats.clone()).await.unwrap();
        assert_eq!(
            report,
            HistoryImport {
                chats: 2,
                messages: rows as u32 + 10,
                oldest_ms: Some(1000),
            }
        );
        let history = store
            .instance_status(id(1))
            .await
            .unwrap()
            .unwrap()
            .history
            .unwrap();
        assert_eq!((history.chats, history.messages), (2, rows as u64 + 10));
        assert_eq!(history.oldest_ms, Some(1000));
        let summaries = store.chats(id(1)).await.unwrap();
        assert_eq!(summaries.len(), 2);
        assert!(summaries.iter().all(|c| c.unread == 2));

        let again = store.import_history(id(1), chats).await.unwrap();
        assert_eq!((again.chats, again.messages), (2, 0));

        let mut total = report;
        total.absorb(again);
        total.absorb(HistoryImport {
            chats: 1,
            messages: 1,
            oldest_ms: Some(5),
        });
        assert_eq!(
            total,
            HistoryImport {
                chats: 5,
                messages: rows as u32 + 11,
                oldest_ms: Some(5),
            }
        );
    }

    #[tokio::test]
    async fn v5_drops_the_status_chat_an_older_gateway_stored() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gateway.db");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            for sql in &MIGRATIONS[..4] {
                tx.execute_batch(sql).unwrap();
            }
            tx.execute_batch("PRAGMA user_version = 4").unwrap();
            tx.execute_batch(
                "INSERT INTO instances (id, created_ms, state) VALUES ('old', 1, 'connected');
                 INSERT INTO chats (instance_id, jid, unread, last_ms)
                     VALUES ('old', 'status@broadcast', 3, 9),
                            ('old', '1@s.whatsapp.net', 1, 5);
                 INSERT INTO messages (instance_id, chat, id, from_me, ts_ms, body_json)
                     VALUES ('old', 'status@broadcast', 'S1', 0, 9, '{\"text\":\"story\"}'),
                            ('old', '1@s.whatsapp.net', 'M1', 0, 5, '{\"text\":\"hi\"}');
                 INSERT INTO reactions (instance_id, chat, id, sender, emoji)
                     VALUES ('old', 'status@broadcast', 'S1', 'x', 'y');",
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let store = Store::open(&path).unwrap();
        let old = InstanceId::new("old");
        let chats = store.chats(old.clone()).await.unwrap();
        assert_eq!(chats.len(), 1);
        assert_eq!(chats[0].jid, "1@s.whatsapp.net");
        assert!(
            store
                .messages(old.clone(), "status@broadcast".into(), None, 10)
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            store
                .messages(old, "1@s.whatsapp.net".into(), None, 10)
                .await
                .unwrap()
                .len(),
            1
        );
    }

    #[tokio::test]
    async fn status_messages_never_become_chats() {
        let store = Store::open_in_memory().unwrap();
        store
            .create_instance(id(1), new_key(1, "a").1, 10, 4)
            .await
            .unwrap();
        let fresh = store
            .insert_message(id(1), text("status@broadcast", "S1", 5, false), None)
            .await
            .unwrap();
        assert!(!fresh);
        let written = store
            .import_history(
                id(1),
                vec![HistoryChat {
                    jid: "status@broadcast".into(),
                    name: None,
                    is_group: false,
                    unread: 4,
                    last_ms: 5,
                    messages: vec![],
                    settings: ChatSettings::default(),
                }],
            )
            .await
            .unwrap();
        assert_eq!(written, HistoryImport::default());
        assert!(store.chats(id(1)).await.unwrap().is_empty());
        assert!(store.chats_rich(id(1)).await.unwrap().is_empty());
    }

    fn sched(id: &str, at: i64) -> ScheduledText {
        ScheduledText {
            id: id.into(),
            chat: "c@s.whatsapp.net".into(),
            text: format!("t-{id}"),
            send_at_ms: at,
            created_ms: 1,
            state: ScheduledState::Pending,
        }
    }

    #[tokio::test]
    async fn scheduled_lifecycle() {
        let store = Store::open_in_memory().unwrap();
        store
            .create_instance(id(1), new_key(1, "a").1, 1, 4)
            .await
            .unwrap();
        store
            .create_instance(id(2), new_key(2, "b").1, 1, 4)
            .await
            .unwrap();
        store
            .add_scheduled(id(1), sched("a", 300), 2)
            .await
            .unwrap();
        store
            .add_scheduled(id(1), sched("b", 100), 2)
            .await
            .unwrap();
        // The cap counts pending items of one instance only.
        assert!(matches!(
            store.add_scheduled(id(1), sched("c", 1), 2).await,
            Err(StoreError::LimitReached)
        ));
        store.add_scheduled(id(2), sched("d", 50), 2).await.unwrap();

        let ids = |v: Vec<ScheduledText>| v.into_iter().map(|s| s.id).collect::<Vec<_>>();
        assert_eq!(
            ids(store.list_scheduled(id(1), 0).await.unwrap()),
            ["b", "a"]
        );

        let due = store.due_scheduled(200, 10).await.unwrap();
        let due_ids: Vec<_> = due.iter().map(|(i, s)| (i.clone(), s.id.clone())).collect();
        assert_eq!(due_ids, [(id(2), "d".to_owned()), (id(1), "b".to_owned())]);
        assert_eq!(store.due_scheduled(200, 1).await.unwrap().len(), 1);

        let sent = ScheduledState::Sent {
            message_id: "M".into(),
        };
        assert!(
            store
                .finish_scheduled("b".into(), sent.clone())
                .await
                .unwrap()
        );
        // Only a pending item can finish or be cancelled.
        assert!(
            !store
                .finish_scheduled("b".into(), sent.clone())
                .await
                .unwrap()
        );
        assert!(!store.cancel_scheduled(id(1), "b".into()).await.unwrap());
        assert!(!store.cancel_scheduled(id(2), "a".into()).await.unwrap());
        assert!(store.cancel_scheduled(id(1), "a".into()).await.unwrap());
        assert!(!store.cancel_scheduled(id(1), "a".into()).await.unwrap());

        let left = store.list_scheduled(id(1), 0).await.unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].state, sent);
        // Finished items older than the window drop out of the list and are pruned.
        assert!(store.list_scheduled(id(1), 101).await.unwrap().is_empty());
        assert_eq!(store.prune_scheduled(101).await.unwrap(), 1);
        assert!(store.list_scheduled(id(1), 0).await.unwrap().is_empty());
        // Room again after the pending ones are gone.
        store.add_scheduled(id(1), sched("e", 1), 2).await.unwrap();
    }

    #[tokio::test]
    async fn deleting_an_instance_removes_its_scheduled_texts() {
        let store = Store::open_in_memory().unwrap();
        store
            .create_instance(id(1), new_key(1, "a").1, 1, 4)
            .await
            .unwrap();
        store.add_scheduled(id(1), sched("a", 1), 5).await.unwrap();
        assert!(store.delete_instance(id(1)).await.unwrap());
        assert!(store.due_scheduled(i64::MAX, 10).await.unwrap().is_empty());
    }

    #[test]
    fn newer_schema_is_refused() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA user_version = 99").unwrap();
        assert!(matches!(migrate(&mut conn), Err(StoreError::Corrupt(_))));
    }

    #[tokio::test]
    async fn database_holds_no_plaintext_key() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gateway.db");
        let store = Store::open(&path).unwrap();
        let (key, new) = new_key(9, "phone");
        store.create_instance(id(1), new, 1, 4).await.unwrap();
        let (key2, new2) = new_key(8, "second");
        store.mint_key(id(1), new2, 2).await.unwrap();
        // Force everything (WAL included) into the main file.
        store
            .run(|c| Ok(c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")?))
            .await
            .unwrap();
        drop(store);

        for file in std::fs::read_dir(dir.path()).unwrap() {
            let bytes = std::fs::read(file.unwrap().path()).unwrap();
            for secret in [&key, &key2] {
                let needle = secret.as_str().as_bytes();
                assert!(
                    !bytes.windows(needle.len()).any(|w| w == needle),
                    "plaintext key found on disk"
                );
                // Not even the base64 body without the prefix.
                let body = &needle[4..];
                assert!(!bytes.windows(body.len()).any(|w| w == body));
            }
        }
    }

    #[tokio::test]
    async fn lookup_by_hash_and_last_used() {
        let store = Store::open_in_memory().unwrap();
        let (key, new) = new_key(1, "phone");
        store.create_instance(id(1), new, 100, 4).await.unwrap();

        let hit = store.instance_for_key(key.hash(), 555).await.unwrap();
        assert_eq!(hit, Some((id(1), KeyId::from_bytes(&[1; 8]))));
        let keys = store.list_keys(id(1)).await.unwrap();
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0].label, "phone");
        assert_eq!(keys[0].created_ms, 100);
        assert_eq!(keys[0].last_used_ms, Some(555));

        let other = ConnectKey::from_bytes(&[2; 32]);
        assert_eq!(store.instance_for_key(other.hash(), 1).await.unwrap(), None);
    }

    #[tokio::test]
    async fn revoke_blocks_lookup_and_listing() {
        let store = Store::open_in_memory().unwrap();
        let (key, new) = new_key(1, "a");
        let (key2, new2) = new_key(2, "b");
        store.create_instance(id(1), new, 1, 4).await.unwrap();
        store.mint_key(id(1), new2, 2).await.unwrap();
        assert_eq!(store.list_keys(id(1)).await.unwrap().len(), 2);

        let kid = KeyId::from_bytes(&[1; 8]);
        assert!(store.key_active(kid.clone()).await.unwrap());
        assert!(store.revoke_key(id(1), kid.to_string()).await.unwrap());
        assert!(!store.key_active(kid.clone()).await.unwrap());
        // Revoking twice, or through another instance, changes nothing.
        assert!(!store.revoke_key(id(1), kid.to_string()).await.unwrap());
        assert!(
            !store
                .revoke_key(id(2), "0202020202020202".into())
                .await
                .unwrap()
        );

        assert_eq!(store.instance_for_key(key.hash(), 3).await.unwrap(), None);
        assert!(
            store
                .instance_for_key(key2.hash(), 3)
                .await
                .unwrap()
                .is_some()
        );
        let left = store.list_keys(id(1)).await.unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].label, "b");
    }

    #[tokio::test]
    async fn instance_cap_is_enforced() {
        let store = Store::open_in_memory().unwrap();
        for n in 1..=2u8 {
            store
                .create_instance(id(n), new_key(n, "k").1, 1, 2)
                .await
                .unwrap();
        }
        let err = store
            .create_instance(id(3), new_key(3, "k").1, 1, 2)
            .await
            .unwrap_err();
        assert!(matches!(err, StoreError::LimitReached));
        assert_eq!(store.count_instances().await.unwrap(), 2);
        // A refused create leaves no stray key behind.
        let key3 = ConnectKey::from_bytes(&[3; 32]);
        assert_eq!(store.instance_for_key(key3.hash(), 1).await.unwrap(), None);

        // Deleting frees a slot.
        assert!(store.delete_instance(id(1)).await.unwrap());
        store
            .create_instance(id(3), new_key(3, "k").1, 1, 2)
            .await
            .unwrap();
        assert!(!store.delete_instance(id(9)).await.unwrap());
    }

    #[tokio::test]
    async fn mint_key_needs_an_instance_and_has_a_cap() {
        let store = Store::open_in_memory().unwrap();
        let err = store
            .mint_key(id(1), new_key(1, "x").1, 1)
            .await
            .unwrap_err();
        assert!(matches!(err, StoreError::NotFound));

        store
            .create_instance(id(1), new_key(100, "first").1, 1, 4)
            .await
            .unwrap();
        for n in 1..MAX_KEYS_PER_INSTANCE as u8 {
            store.mint_key(id(1), new_key(n, "k").1, 1).await.unwrap();
        }
        let err = store
            .mint_key(id(1), new_key(99, "k").1, 1)
            .await
            .unwrap_err();
        assert!(matches!(err, StoreError::LimitReached));
    }

    #[tokio::test]
    async fn state_is_kept_between_events() {
        let store = Store::open_in_memory().unwrap();
        store
            .create_instance(id(1), new_key(1, "a").1, 1, 4)
            .await
            .unwrap();
        let s = store.instance_status(id(1)).await.unwrap().unwrap();
        assert_eq!(s.state, InstanceState::Linking);
        assert_eq!(s.own_jid, None);

        store
            .set_state(
                id(1),
                InstanceState::Connected,
                Some("1@s.whatsapp.net".into()),
                Some("Ada".into()),
            )
            .await
            .unwrap();
        store
            .set_state(id(1), InstanceState::Disconnected, None, None)
            .await
            .unwrap();
        let s = store.instance_status(id(1)).await.unwrap().unwrap();
        assert_eq!(s.state, InstanceState::Disconnected);
        assert_eq!(s.own_jid.as_deref(), Some("1@s.whatsapp.net"));
        assert_eq!(s.push_name.as_deref(), Some("Ada"));
        assert_eq!(store.instance_status(id(2)).await.unwrap(), None);

        let all = store.list_instances().await.unwrap();
        assert_eq!(
            all,
            vec![StoredInstance {
                id: id(1),
                state: InstanceState::Disconnected
            }]
        );
    }

    #[tokio::test]
    async fn push_tokens_upsert_per_app() {
        let store = Store::open_in_memory().unwrap();
        store
            .create_instance(id(1), new_key(1, "a").1, 1, 4)
            .await
            .unwrap();
        store
            .set_push_token(id(1), AppId::Phone, "t1".into())
            .await
            .unwrap();
        store
            .set_push_token(id(1), AppId::Messages, "t2".into())
            .await
            .unwrap();
        store
            .set_push_token(id(1), AppId::Phone, "t3".into())
            .await
            .unwrap();
        let tokens = store.push_tokens(id(1)).await.unwrap();
        assert_eq!(
            tokens,
            vec![
                (AppId::Messages, "t2".to_owned()),
                (AppId::Phone, "t3".to_owned())
            ]
        );
    }

    fn push_key(n: u8) -> DevicePushKey {
        let mut point = [n; 65];
        point[0] = 4;
        DevicePushKey {
            key_id: format!("k{n}"),
            version: 1,
            point,
        }
    }

    #[tokio::test]
    async fn push_keys_follow_their_token() {
        let store = Store::open_in_memory().unwrap();
        store
            .create_instance(id(1), new_key(1, "a").1, 1, 4)
            .await
            .unwrap();
        store
            .set_push_target(id(1), AppId::Messages, "t1".into(), Some(push_key(1)))
            .await
            .unwrap();
        store
            .set_push_token(id(1), AppId::Phone, "t2".into())
            .await
            .unwrap();
        let targets = store.push_targets(id(1)).await.unwrap();
        assert_eq!(targets.len(), 2);
        assert_eq!(targets[0].app, AppId::Messages);
        assert_eq!(targets[0].key, Some(push_key(1)));
        assert_eq!(targets[1].key, None);
        // A new key replaces the old one (rotation on a reset or a relink).
        store
            .set_push_target(id(1), AppId::Messages, "t1".into(), Some(push_key(2)))
            .await
            .unwrap();
        assert_eq!(
            store.push_targets(id(1)).await.unwrap()[0].key,
            Some(push_key(2))
        );
        // A registration without a key forgets it: content-free pushes again.
        store
            .set_push_token(id(1), AppId::Messages, "t3".into())
            .await
            .unwrap();
        let first = &store.push_targets(id(1)).await.unwrap()[0];
        assert_eq!((first.token.as_str(), &first.key), ("t3", &None));
    }

    #[tokio::test]
    async fn v9_database_upgrades_to_push_keys_and_keeps_its_tokens() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gateway.db");
        {
            let mut conn = Connection::open(&path).unwrap();
            conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
            let tx = conn.transaction().unwrap();
            for sql in &MIGRATIONS[..9] {
                tx.execute_batch(sql).unwrap();
            }
            tx.execute_batch("PRAGMA user_version = 9").unwrap();
            tx.execute(
                "INSERT INTO instances (id, created_ms, state) VALUES ('old', 1, 'connected')",
                [],
            )
            .unwrap();
            tx.execute(
                "INSERT INTO push_tokens (instance_id, app, token) VALUES ('old', 'phone', 'tok')",
                [],
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let store = Store::open(&path).unwrap();
        let targets = store.push_targets(InstanceId::new("old")).await.unwrap();
        assert_eq!(
            targets,
            vec![PushTarget {
                app: AppId::Phone,
                token: "tok".into(),
                key: None,
            }]
        );
    }

    #[tokio::test]
    async fn messages_chats_and_reactions() {
        let store = Store::open_in_memory().unwrap();
        store
            .create_instance(id(1), new_key(1, "a").1, 1, 4)
            .await
            .unwrap();
        let chat = "905@s.whatsapp.net";
        assert!(
            store
                .insert_message(id(1), text(chat, "a", 10, false), Some(vec![1, 2]))
                .await
                .unwrap()
        );
        assert!(
            store
                .insert_message(id(1), text(chat, "b", 20, false), None)
                .await
                .unwrap()
        );
        assert!(
            store
                .insert_message(id(1), text(chat, "c", 30, true), None)
                .await
                .unwrap()
        );
        // A duplicate neither inserts nor counts as unread again.
        assert!(
            !store
                .insert_message(id(1), text(chat, "b", 20, false), None)
                .await
                .unwrap()
        );
        assert!(
            store
                .insert_message(id(1), text("g@g.us", "g1", 5, false), None)
                .await
                .unwrap()
        );

        let page = store.messages(id(1), chat.into(), None, 2).await.unwrap();
        assert_eq!(
            page.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            ["c", "b"]
        );
        let older = store
            .messages(id(1), chat.into(), Some(20), 10)
            .await
            .unwrap();
        assert_eq!(
            older.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            ["a"]
        );
        // Other instances see nothing.
        assert!(
            store
                .messages(id(2), chat.into(), None, 10)
                .await
                .unwrap()
                .is_empty()
        );

        store
            .set_reaction(
                id(1),
                chat.into(),
                "b".into(),
                Reaction {
                    sender: Some("x@s.whatsapp.net".into()),
                    from_me: false,
                    emoji: "👍".into(),
                    sender_alt: None,
                },
            )
            .await
            .unwrap();
        store
            .set_reaction(
                id(1),
                chat.into(),
                "b".into(),
                Reaction {
                    sender: None,
                    from_me: true,
                    emoji: "❤".into(),
                    sender_alt: None,
                },
            )
            .await
            .unwrap();
        let page = store.messages(id(1), chat.into(), None, 10).await.unwrap();
        let b = page.iter().find(|m| m.id == "b").unwrap();
        assert_eq!(b.reactions.len(), 2);
        assert!(
            b.reactions
                .iter()
                .any(|r| r.from_me && r.emoji == "❤" && r.sender.is_none())
        );
        // An empty emoji removes the reaction.
        store
            .set_reaction(
                id(1),
                chat.into(),
                "b".into(),
                Reaction {
                    sender: None,
                    from_me: true,
                    emoji: String::new(),
                    sender_alt: None,
                },
            )
            .await
            .unwrap();
        let page = store.messages(id(1), chat.into(), None, 10).await.unwrap();
        assert_eq!(
            page.iter().find(|m| m.id == "b").unwrap().reactions.len(),
            1
        );

        let chats = store.chats(id(1)).await.unwrap();
        assert_eq!(chats.len(), 2);
        assert_eq!(chats[0].jid, chat);
        assert_eq!(chats[0].unread, 2);
        assert!(!chats[0].is_group);
        assert_eq!(chats[0].last.as_ref().unwrap().id, "c");
        assert!(chats[1].is_group);

        store
            .upsert_chat(id(1), chat.into(), Some("Ada".into()), false, 1, 0)
            .await
            .unwrap();
        store
            .upsert_chat(id(1), chat.into(), None, false, 1, 0)
            .await
            .unwrap();
        let chats = store.chats(id(1)).await.unwrap();
        assert_eq!(chats[0].name.as_deref(), Some("Ada"));
        assert_eq!(chats[0].unread, 2);
    }

    #[tokio::test]
    async fn my_reaction_and_theirs_in_a_dm_do_not_collide() {
        let store = Store::open_in_memory().unwrap();
        store
            .create_instance(id(1), new_key(1, "a").1, 10, 4)
            .await
            .unwrap();
        let chat = "905@s.whatsapp.net";
        store
            .insert_message(id(1), text(chat, "m", 10, false), None)
            .await
            .unwrap();
        for (from_me, emoji) in [(false, "👍"), (true, "❤")] {
            store
                .set_reaction(
                    id(1),
                    chat.into(),
                    "m".into(),
                    Reaction {
                        sender: None,
                        from_me,
                        emoji: emoji.into(),
                        sender_alt: None,
                    },
                )
                .await
                .unwrap();
        }
        let m = store
            .message(id(1), chat.into(), "m".into())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(m.reactions.len(), 2);
        assert!(m.reactions.iter().all(|r| r.sender.is_none()));
    }

    #[tokio::test]
    async fn media_source_rename_chat_and_push_token_delete() {
        let store = Store::open_in_memory().unwrap();
        store
            .create_instance(id(1), new_key(1, "a").1, 10, 4)
            .await
            .unwrap();
        let chat = "123-1@g.us";
        let mut m = text(chat, "img", 10, false);
        m.body = MessageBody::Media {
            kind: rosty_wa_proto::MediaKind::Image,
            caption: None,
            mime: "image/png".into(),
            size: 3,
        };
        store
            .insert_message(id(1), m.clone(), Some(vec![1, 2, 3]))
            .await
            .unwrap();
        let (found, raw) = store
            .media_source(id(1), "img".into())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.chat, chat);
        assert_eq!(found.body, m.body);
        assert_eq!(raw, Some(vec![1, 2, 3]));
        assert!(
            store
                .media_source(id(2), "img".into())
                .await
                .unwrap()
                .is_none()
        );

        store
            .rename_chat(id(1), chat.into(), "Family".into())
            .await
            .unwrap();
        store
            .rename_chat(id(1), "other@g.us".into(), "Nope".into())
            .await
            .unwrap();
        let chats = store.chats(id(1)).await.unwrap();
        assert_eq!(chats.len(), 1);
        assert_eq!(chats[0].name.as_deref(), Some("Family"));

        store
            .set_push_token(id(1), AppId::Phone, "t1".into())
            .await
            .unwrap();
        store
            .set_push_token(id(1), AppId::Stops, "t2".into())
            .await
            .unwrap();
        store.delete_push_token(id(1), "t1".into()).await.unwrap();
        assert_eq!(
            store.push_tokens(id(1)).await.unwrap(),
            vec![(AppId::Stops, "t2".to_owned())]
        );
    }

    #[tokio::test]
    async fn deleting_an_instance_removes_its_data() {
        let store = Store::open_in_memory().unwrap();
        let (key, new) = new_key(1, "a");
        store.create_instance(id(1), new, 1, 4).await.unwrap();
        store
            .insert_message(id(1), text("c@s.whatsapp.net", "m", 1, false), None)
            .await
            .unwrap();
        store
            .set_push_token(id(1), AppId::Stops, "t".into())
            .await
            .unwrap();
        assert!(store.delete_instance(id(1)).await.unwrap());
        assert!(store.chats(id(1)).await.unwrap().is_empty());
        assert!(store.push_tokens(id(1)).await.unwrap().is_empty());
        assert_eq!(store.instance_for_key(key.hash(), 1).await.unwrap(), None);
    }

    async fn store_with_instance() -> Store {
        let store = Store::open_in_memory().unwrap();
        store
            .create_instance(id(1), new_key(1, "a").1, 1, 4)
            .await
            .unwrap();
        store
    }

    #[tokio::test]
    async fn meta_thumbnails_and_push_names_are_stored() {
        use rosty_wa_proto::{DeliveryStatus, MessageMeta, Quoted};
        let store = store_with_instance().await;
        let chat = "g@g.us";
        let mut m = text(chat, "m1", 10, false);
        m.sender = Some("4915@s.whatsapp.net".into());
        let meta = MessageMeta {
            quoted: Some(Quoted {
                id: "q".into(),
                sender: None,
                preview: Some("hi".into()),
            }),
            sender_name: Some(" Ada ".into()),
            ..Default::default()
        };
        let extras = MessageExtras {
            meta: meta.clone(),
            raw_proto: None,
            secret: Some(vec![7; 32]),
            thumbnail: Some(vec![0xFF, 0xD8, 1]),
            wire_chat: None,
            wire_sender: None,
            votes: Vec::new(),
        };
        assert!(
            store
                .insert_message_full(id(1), m.clone(), extras.clone())
                .await
                .unwrap()
        );
        assert!(
            !store
                .insert_message_full(id(1), m.clone(), extras)
                .await
                .unwrap()
        );

        let page = store
            .messages_rich(id(1), chat.into(), None, 10)
            .await
            .unwrap();
        assert_eq!(page.len(), 1);
        assert_eq!(page[0].message, m);
        assert_eq!(page[0].meta, meta);
        // The plain list is the same messages.
        assert_eq!(
            store.messages(id(1), chat.into(), None, 10).await.unwrap(),
            vec![m]
        );
        assert_eq!(
            store.thumbnail(id(1), "m1".into()).await.unwrap(),
            Some(vec![0xFF, 0xD8, 1])
        );
        assert_eq!(
            store
                .message_secret(id(1), chat.into(), "m1".into())
                .await
                .unwrap(),
            Some(vec![7; 32])
        );
        // The author's push name was remembered, trimmed.
        let profiles = store
            .profiles(
                id(1),
                vec!["4915@s.whatsapp.net".into(), "x@s.whatsapp.net".into()],
            )
            .await
            .unwrap();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].push_name.as_deref(), Some("Ada"));

        let chats = store.chats_rich(id(1)).await.unwrap();
        assert_eq!(chats.len(), 1);
        assert_eq!(
            chats[0].last_meta.as_ref().unwrap().sender_name.as_deref(),
            Some(" Ada ")
        );
        // Push names are not a group's name.
        assert_eq!(chats[0].meta.push_name, None);

        // Receipts move my messages only.
        let mine = text(chat, "m2", 20, true);
        store.insert_message(id(1), mine, None).await.unwrap();
        store
            .set_status(
                id(1),
                chat.into(),
                vec!["m2".into(), "m1".into()],
                DeliveryStatus::Delivered,
            )
            .await
            .unwrap();
        let page = store
            .messages_rich(id(1), chat.into(), None, 10)
            .await
            .unwrap();
        assert_eq!(page[0].meta.status, Some(DeliveryStatus::Delivered));
        assert_eq!(page[1].meta.status, None);
    }

    #[tokio::test]
    async fn early_edits_and_deletes_wait_for_their_message() {
        let store = store_with_instance().await;
        let chat = "100000000011@s.whatsapp.net";
        let edit = MessageChange::Edit {
            body: MessageBody::Text("edited".into()),
            edited_ms: 50,
        };
        // The edit comes first: nothing to change yet, it waits.
        let none = store
            .change_message(id(1), chat.into(), "m".into(), edit)
            .await
            .unwrap();
        assert!(none.is_none());
        // A star of an unknown message is not kept.
        store
            .change_message(id(1), chat.into(), "m".into(), MessageChange::Star(true))
            .await
            .unwrap();
        store
            .insert_message(id(1), text(chat, "m", 10, false), None)
            .await
            .unwrap();
        let pending = store
            .take_pending(id(1), chat.into(), "m".into())
            .await
            .unwrap();
        assert_eq!(pending.len(), 1);
        assert!(matches!(
            &pending[0],
            MessageChange::Edit { edited_ms: 50, .. }
        ));
        // Taken once.
        assert!(
            store
                .take_pending(id(1), chat.into(), "m".into())
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn message_info_lists_members_with_times() {
        use rosty_wa_proto::DeliveryStatus;
        let store = store_with_instance().await;
        let group = "120363000000000001@g.us";
        let (a, b, c, gone, me) = (
            "100000000011@s.whatsapp.net",
            "100000000012@s.whatsapp.net",
            "100000000013@s.whatsapp.net",
            "100000000019@s.whatsapp.net",
            "100000000099@s.whatsapp.net",
        );
        store
            .insert_message(id(1), text(group, "m", 1, true), None)
            .await
            .unwrap();
        store
            .insert_message(id(1), text(group, "t", 2, false), None)
            .await
            .unwrap();
        let receipt = |who: &str, status, at| {
            store.record_group_receipt_at(
                id(1),
                group.into(),
                GroupReceipt {
                    participant: who.into(),
                    ids: vec!["m".into()],
                    status,
                    members: Some(3),
                    own: vec![me.into()],
                },
                at,
            )
        };
        receipt(a, DeliveryStatus::Delivered, 100).await.unwrap();
        receipt(a, DeliveryStatus::Read, 200).await.unwrap();
        // A later delivered receipt keeps the first time.
        receipt(a, DeliveryStatus::Delivered, 300).await.unwrap();
        receipt(gone, DeliveryStatus::Played, 400).await.unwrap();
        let members = Some(vec![
            a.to_owned(),
            b.to_owned(),
            c.to_owned(),
            me.to_owned(),
        ]);
        let info = store
            .message_receipts(id(1), group.into(), "m".into(), members, vec![me.into()])
            .await
            .unwrap()
            .expect("mine");
        let of = |jid: &str| info.members.iter().find(|m| m.jid == jid).cloned();
        let a_row = of(a).expect("a");
        assert_eq!(
            (
                a_row.delivered_ms,
                a_row.read_ms,
                a_row.played_ms,
                a_row.left
            ),
            (Some(100), Some(200), None, false)
        );
        let gone_row = of(gone).expect("left member");
        assert!(gone_row.left);
        assert_eq!(gone_row.played_ms, Some(400));
        assert_eq!(gone_row.read_ms, Some(400));
        // Members with nothing yet are listed; I am not.
        assert_eq!(of(b).map(|m| m.delivered_ms), Some(None));
        assert!(of(c).is_some());
        assert!(of(me).is_none());
        // Someone else's message has no info.
        assert!(
            store
                .message_receipts(id(1), group.into(), "t".into(), None, Vec::new())
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn one_to_one_receipts_keep_their_time() {
        use rosty_wa_proto::DeliveryStatus;
        let store = store_with_instance().await;
        let chat = "100000000011@s.whatsapp.net";
        store
            .insert_message(id(1), text(chat, "m", 1, true), None)
            .await
            .unwrap();
        let empty = store
            .message_receipts(id(1), chat.into(), "m".into(), None, Vec::new())
            .await
            .unwrap()
            .expect("mine");
        assert_eq!(empty.members.len(), 1);
        assert_eq!(empty.members[0].jid, chat);
        assert_eq!(empty.members[0].delivered_ms, None);
        let moved = store
            .set_status_at(
                id(1),
                chat.into(),
                vec!["m".into()],
                DeliveryStatus::Read,
                70,
            )
            .await
            .unwrap();
        assert_eq!(moved[0].1.status, Some(DeliveryStatus::Read));
        let info = store
            .message_receipts(id(1), chat.into(), "m".into(), None, Vec::new())
            .await
            .unwrap()
            .expect("mine");
        assert_eq!(info.members[0].read_ms, Some(70));
        assert_eq!(info.members[0].delivered_ms, Some(70));
    }

    #[tokio::test]
    async fn leaving_a_group_is_remembered_until_i_am_back() {
        let store = store_with_instance().await;
        let group = "120363000000000011@g.us";
        let set = |left, at| store.set_group_left(id(1), group.into(), left, at);
        let meta = set(true, 100).await.unwrap().expect("left");
        assert!(meta.left);
        assert!(set(true, 150).await.unwrap().is_none());
        assert!(store.group_left(id(1), group.into()).await.unwrap());
        // An add older than the removal does not bring me back.
        assert!(set(false, 90).await.unwrap().is_none());
        assert!(store.group_left(id(1), group.into()).await.unwrap());
        // Other settings keep it.
        store
            .change_chat(id(1), group.into(), ChatChange::Pinned(true))
            .await
            .unwrap();
        assert!(store.group_left(id(1), group.into()).await.unwrap());
        let back = set(false, 200).await.unwrap().expect("back");
        assert!(!back.left);
        assert!(!store.group_left(id(1), group.into()).await.unwrap());
    }

    #[tokio::test]
    async fn chat_timer_follows_the_newest_setting() {
        let store = store_with_instance().await;
        let chat = "100000000011@s.whatsapp.net";
        let set = |seconds, at| store.set_chat_timer(id(1), chat.into(), seconds, at);
        let meta = set(86_400, 100).await.unwrap().expect("changed");
        assert_eq!(meta.ephemeral_s, Some(86_400));
        // The same timer again is no change; an older setting loses.
        assert!(set(86_400, 150).await.unwrap().is_none());
        assert!(set(0, 120).await.unwrap().is_none());
        assert_eq!(
            store.chat_timer(id(1), chat.into()).await.unwrap(),
            Some(86_400)
        );
        // Clearing the other settings keeps the timer.
        store
            .change_chat(id(1), chat.into(), ChatChange::Pinned(true))
            .await
            .unwrap();
        store
            .change_chat(id(1), chat.into(), ChatChange::Pinned(false))
            .await
            .unwrap();
        assert_eq!(
            store.chat_timer(id(1), chat.into()).await.unwrap(),
            Some(86_400)
        );
        // A history sync without a setting time never overrides it.
        let meta = set(0, 200).await.unwrap().expect("off");
        assert_eq!(meta.ephemeral_s, None);
        assert_eq!(store.chat_timer(id(1), chat.into()).await.unwrap(), None);
    }

    #[tokio::test]
    async fn disappearing_messages_record_when_they_expire() {
        let store = store_with_instance().await;
        let chat = "100000000011@s.whatsapp.net";
        let extras = MessageExtras {
            meta: rosty_wa_proto::MessageMeta {
                expires_s: Some(60),
                ..Default::default()
            },
            ..Default::default()
        };
        store
            .insert_message_full(id(1), text(chat, "m", 1_000, false), extras)
            .await
            .unwrap();
        let conn = lock(&store.conn);
        let expires: Option<i64> = conn
            .query_row("SELECT expires_ms FROM messages WHERE id = 'm'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(expires, Some(61_000));
    }

    #[tokio::test]
    async fn group_receipts_need_every_member() {
        use rosty_wa_proto::DeliveryStatus;
        let store = store_with_instance().await;
        let group = "g@g.us";
        let mine = text(group, "m", 1, true);
        store.insert_message(id(1), mine, None).await.unwrap();
        let theirs = text(group, "t", 2, false);
        store.insert_message(id(1), theirs, None).await.unwrap();
        let receipt = |who: &str, status| {
            store.record_group_receipt(
                id(1),
                group.into(),
                GroupReceipt {
                    participant: who.into(),
                    ids: vec!["m".into(), "t".into(), "unknown".into()],
                    status,
                    members: Some(2),
                    own: Vec::new(),
                },
            )
        };
        let status_of = |page: &[rosty_wa_proto::RichMessage], msg: &str| {
            page.iter()
                .find(|r| r.message.id == msg)
                .and_then(|r| r.meta.status)
        };

        // One of two members read it: not even delivered to all yet.
        assert!(receipt("a", DeliveryStatus::Read).await.unwrap().is_empty());
        // A repeated, older receipt does not count twice or go back.
        assert!(
            receipt("a", DeliveryStatus::Delivered)
                .await
                .unwrap()
                .is_empty()
        );
        let moved = receipt("b", DeliveryStatus::Delivered).await.unwrap();
        assert_eq!(moved.len(), 1);
        assert_eq!(moved[0].0, "m");
        assert_eq!(moved[0].1.status, Some(DeliveryStatus::Delivered));
        let moved = receipt("b", DeliveryStatus::Read).await.unwrap();
        assert_eq!(moved[0].1.status, Some(DeliveryStatus::Read));

        let page = store
            .messages_rich(id(1), group.into(), None, 10)
            .await
            .unwrap();
        // The ticks survive a reload; their message never gets any.
        assert_eq!(status_of(&page, "m"), Some(DeliveryStatus::Read));
        assert_eq!(status_of(&page, "t"), None);

        // Clearing the chat forgets the receipts with the messages.
        store.delete_chat(id(1), group.into(), true).await.unwrap();
        let again = text(group, "m", 1, true);
        store.insert_message(id(1), again, None).await.unwrap();
        assert!(receipt("b", DeliveryStatus::Read).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn edits_revokes_and_deletes() {
        use rosty_wa_proto::{DELETED_BY_ME, EditRecord};
        let store = store_with_instance().await;
        let chat = "c@s.whatsapp.net";
        let thumb = vec![0xff, 0xd8, 1];
        store
            .insert_message_full(
                id(1),
                text(chat, "m", 1, true),
                MessageExtras {
                    raw_proto: Some(vec![1, 2]),
                    secret: Some(vec![3]),
                    thumbnail: Some(thumb.clone()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        store
            .set_reaction(
                id(1),
                chat.into(),
                "m".into(),
                Reaction {
                    sender: None,
                    from_me: false,
                    emoji: "x".into(),
                    sender_alt: None,
                },
            )
            .await
            .unwrap();
        let edit = MessageChange::Edit {
            body: MessageBody::Text("new".into()),
            edited_ms: 5,
        };
        let (body, meta) = store
            .change_message(id(1), chat.into(), "m".into(), edit.clone())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(body, Some(MessageBody::Text("new".into())));
        assert_eq!(meta.edited_ms, Some(5));
        let first_edit = vec![EditRecord {
            text: "hello m".into(),
            edited_at: 5,
        }];
        assert_eq!(meta.edit_history, first_edit, "the edit keeps the old text");
        // A replayed edit changes nothing and records nothing.
        assert_eq!(
            store
                .change_message(id(1), chat.into(), "m".into(), edit)
                .await
                .unwrap(),
            None
        );
        let edit = MessageChange::Edit {
            body: MessageBody::Text("newer".into()),
            edited_ms: 6,
        };
        store
            .change_message(id(1), chat.into(), "m".into(), edit)
            .await
            .unwrap()
            .unwrap();
        let history = vec![
            first_edit[0].clone(),
            EditRecord {
                text: "new".into(),
                edited_at: 6,
            },
        ];
        let rich = |store: Store| async move {
            store
                .message_rich(id(1), chat.into(), "m".into())
                .await
                .unwrap()
                .unwrap()
        };
        assert_eq!(rich(store.clone()).await.meta.edit_history, history);

        let revoke = |at_ms| MessageChange::Revoke {
            by: DELETED_BY_ME.into(),
            at_ms,
        };
        assert_eq!(
            store
                .change_message(id(1), chat.into(), "nope".into(), revoke(7))
                .await
                .unwrap(),
            None
        );
        let (body, meta) = store
            .change_message(id(1), chat.into(), "m".into(), revoke(7))
            .await
            .unwrap()
            .unwrap();
        // Apps see a deleted message, as before ...
        assert_eq!(body, Some(MessageBody::Unsupported));
        assert!(meta.revoked && meta.deleted);
        assert_eq!(
            (meta.deleted_at, meta.deleted_by.as_deref()),
            (Some(7), Some(DELETED_BY_ME))
        );
        // ... and its content is kept, flagged.
        let original = meta.original.as_deref().unwrap();
        assert_eq!(original.body, MessageBody::Text("newer".into()));
        assert_eq!(original.meta.edit_history, history);

        let listed = rich(store.clone()).await;
        assert_eq!(listed.message.body, MessageBody::Unsupported);
        assert!(listed.meta.deleted);
        assert_eq!(listed.meta.original, meta.original);
        assert!(
            listed.message.reactions.is_empty(),
            "a deleted message shows no reactions"
        );
        let plain = store
            .message(id(1), chat.into(), "m".into())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(plain.body, MessageBody::Unsupported, "nothing quotes it");
        let (source, raw) = store
            .media_source(id(1), "m".into())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            raw,
            Some(vec![1, 2]),
            "the media of a deleted message is kept"
        );
        assert_eq!(source.body, MessageBody::Text("newer".into()));
        assert_eq!(
            store.thumbnail(id(1), "m".into()).await.unwrap(),
            Some(thumb)
        );
        assert_eq!(
            store
                .message_secret(id(1), chat.into(), "m".into())
                .await
                .unwrap(),
            Some(vec![3])
        );

        // Deleting it again, either way, and editing it are no-ops.
        assert_eq!(
            store
                .change_message(id(1), chat.into(), "m".into(), revoke(8))
                .await
                .unwrap(),
            None
        );
        assert!(
            !store
                .delete_message(id(1), chat.into(), "m".into(), 8)
                .await
                .unwrap()
        );
        let late = MessageChange::Edit {
            body: MessageBody::Text("too late".into()),
            edited_ms: 9,
        };
        assert_eq!(
            store
                .change_message(id(1), chat.into(), "m".into(), late)
                .await
                .unwrap(),
            None
        );
        let after = rich(store.clone()).await;
        assert_eq!(after.meta.deleted_at, Some(7));
        assert_eq!(after.meta.original, meta.original);
        // A star still applies to the deleted bubble.
        let (_, starred) = store
            .change_message(id(1), chat.into(), "m".into(), MessageChange::Star(true))
            .await
            .unwrap()
            .unwrap();
        assert!(starred.starred && starred.deleted);

        // Delete for me marks too, keeping everything.
        store
            .insert_message(id(1), text(chat, "d", 2, false), Some(vec![4]))
            .await
            .unwrap();
        assert!(
            !store
                .delete_message(id(1), chat.into(), "nope".into(), 10)
                .await
                .unwrap()
        );
        assert!(
            store
                .delete_message(id(1), chat.into(), "d".into(), 10)
                .await
                .unwrap()
        );
        assert!(
            !store
                .delete_message(id(1), chat.into(), "d".into(), 11)
                .await
                .unwrap(),
            "a second delete is a no-op"
        );
        assert_eq!(
            store
                .change_message(id(1), chat.into(), "d".into(), revoke(12))
                .await
                .unwrap(),
            None
        );
        let page = store
            .messages_rich(id(1), chat.into(), None, 10)
            .await
            .unwrap();
        assert_eq!(page.len(), 2, "deleted messages are still listed");
        let d = &page[0];
        assert_eq!(d.message.id, "d");
        assert!(d.meta.deleted && d.meta.revoked);
        assert_eq!(
            (d.meta.deleted_at, d.meta.deleted_by.as_deref()),
            (Some(10), Some(DELETED_BY_ME))
        );
        assert_eq!(
            d.meta.original.as_ref().unwrap().body,
            MessageBody::Text("hello d".into())
        );
        let (_, raw) = store
            .media_source(id(1), "d".into())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(raw, Some(vec![4]));
        // The chat list shows the newest message as deleted.
        let chats = store.chats_rich(id(1)).await.unwrap();
        assert_eq!(
            chats[0].chat.last.as_ref().unwrap().body,
            MessageBody::Unsupported
        );
        assert!(chats[0].last_meta.as_ref().unwrap().deleted);

        // Deleting a whole chat still removes it (edits included).
        store
            .insert_message(id(1), text(chat, "n", 3, false), None)
            .await
            .unwrap();
        assert!(store.delete_chat(id(1), chat.into(), true).await.unwrap());
        let chats = store.chats(id(1)).await.unwrap();
        assert_eq!(chats.len(), 1, "a cleared chat stays");
        assert_eq!((chats[0].unread, chats[0].last.clone()), (0, None));
        store
            .insert_message(id(1), text(chat, "m", 1, true), None)
            .await
            .unwrap();
        assert!(
            rich(store.clone()).await.meta.edit_history.is_empty(),
            "a cleared chat forgets its edits"
        );
        assert!(store.delete_chat(id(1), chat.into(), false).await.unwrap());
        assert!(store.chats(id(1)).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn v5_database_upgrades_to_soft_deletes_and_keeps_its_messages() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gateway.db");
        {
            let mut conn = Connection::open(&path).unwrap();
            let tx = conn.transaction().unwrap();
            for sql in &MIGRATIONS[..5] {
                tx.execute_batch(sql).unwrap();
            }
            tx.execute_batch("PRAGMA user_version = 5").unwrap();
            // A live message, and one an older gateway revoked (its content
            // already wiped).
            tx.execute_batch(
                "INSERT INTO instances (id, created_ms, state) VALUES ('old', 1, 'connected');
                 INSERT INTO chats (instance_id, jid, unread, last_ms)
                     VALUES ('old', '1@s.whatsapp.net', 0, 6);
                 INSERT INTO messages (instance_id, chat, id, from_me, ts_ms, body_json, meta_json)
                     VALUES ('old', '1@s.whatsapp.net', 'M1', 1, 5, '{\"text\":\"hi\"}', NULL),
                            ('old', '1@s.whatsapp.net', 'M2', 0, 6, '\"unsupported\"',
                             '{\"revoked\":true}');",
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let old = InstanceId::new("old");
        let chat = "1@s.whatsapp.net";
        for _ in 0..2 {
            // Opening twice migrates once and keeps everything.
            let store = Store::open(&path).unwrap();
            let page = store
                .messages_rich(old.clone(), chat.into(), None, 10)
                .await
                .unwrap();
            assert_eq!(page.len(), 2);
            let (revoked, live) = (&page[0], &page[1]);
            assert_eq!(live.message.body, MessageBody::Text("hi".into()));
            assert!(!live.meta.deleted);
            assert!(revoked.meta.deleted && revoked.meta.revoked);
            assert_eq!(
                revoked.meta.deleted_at, None,
                "the old delete time is unknown"
            );
            assert_eq!(revoked.meta.original, None, "nothing of it was kept");
        }
        let store = Store::open(&path).unwrap();
        let edit = MessageChange::Edit {
            body: MessageBody::Text("hey".into()),
            edited_ms: 7,
        };
        let (_, meta) = store
            .change_message(old.clone(), chat.into(), "M1".into(), edit)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(meta.edit_history.len(), 1);
        assert!(
            store
                .delete_message(old.clone(), chat.into(), "M1".into(), 8)
                .await
                .unwrap()
        );
        assert!(
            !store
                .delete_message(old.clone(), chat.into(), "M2".into(), 8)
                .await
                .unwrap(),
            "an old revoke counts as deleted"
        );
        let conn = Connection::open(&path).unwrap();
        let version: u32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, MIGRATIONS.len() as u32);
        let (at, by): (Option<i64>, Option<String>) = conn
            .query_row(
                "SELECT deleted_at, deleted_by FROM messages WHERE id = 'M1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((at, by.as_deref()), (Some(8), Some("me")));
    }

    #[tokio::test]
    async fn chat_settings_and_profiles() {
        use rosty_wa_proto::MUTED_FOREVER;
        let store = store_with_instance().await;
        let chat = "c@s.whatsapp.net";
        store
            .insert_message(id(1), text(chat, "m", 1, false), None)
            .await
            .unwrap();
        let meta = store
            .change_chat(id(1), chat.into(), ChatChange::Pinned(true))
            .await
            .unwrap()
            .unwrap();
        assert!(meta.pinned);
        assert_eq!(
            store
                .change_chat(id(1), chat.into(), ChatChange::Pinned(true))
                .await
                .unwrap(),
            None
        );
        store
            .change_chat(id(1), chat.into(), ChatChange::Muted(Some(MUTED_FOREVER)))
            .await
            .unwrap();
        store
            .change_chat(id(1), chat.into(), ChatChange::MarkedUnread(false))
            .await
            .unwrap();
        let rich = store.chats_rich(id(1)).await.unwrap();
        assert_eq!(rich[0].chat.unread, 0, "marking read clears the counter");
        assert!(rich[0].meta.pinned && rich[0].meta.is_muted(0));

        // Profiles: a picture change is visible, a refetch of the same is not.
        let changed = store
            .change_profile(
                id(1),
                chat.into(),
                ProfileChange::Picture(Some("p1".into())),
                5,
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(changed.picture_id.as_deref(), Some("p1"));
        assert_eq!(
            store.picture_state(id(1), chat.into()).await.unwrap(),
            (Some("p1".into()), 5)
        );
        let fetched = FetchedProfile {
            jid: chat.into(),
            about: Some("hey".into()),
            picture_id: Some("p1".into()),
            business: false,
            verified_name: None,
        };
        let after = store
            .change_profile(
                id(1),
                chat.into(),
                ProfileChange::Fetched(fetched.clone()),
                9,
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!((after.about.as_deref(), after.fetched_ms), (Some("hey"), 9));
        assert_eq!(
            store
                .change_profile(id(1), chat.into(), ProfileChange::Fetched(fetched), 10)
                .await
                .unwrap(),
            None
        );
        store
            .change_profile(id(1), chat.into(), ProfileChange::Stale, 11)
            .await
            .unwrap();
        assert_eq!(store.picture_state(id(1), chat.into()).await.unwrap().1, 0);
        store
            .set_push_names(
                id(1),
                vec![(chat.into(), "Bob".into()), (chat.into(), " ".into())],
            )
            .await
            .unwrap();
        let rich = store.chats_rich(id(1)).await.unwrap();
        assert_eq!(rich[0].meta.picture_id.as_deref(), Some("p1"));
        assert_eq!(rich[0].meta.push_name.as_deref(), Some("Bob"));
        // The plain chat list did not change shape.
        assert_eq!(store.chats(id(1)).await.unwrap()[0], rich[0].chat);
    }

    #[test]
    fn hash_bytes_round_trip() {
        let hash = ConnectKey::from_bytes(&[5; 32]).hash();
        let raw = hash_bytes(&hash);
        assert_eq!(raw.len(), 32);
        assert_eq!(hash_from_bytes(&raw), Some(hash));
        assert_eq!(hash_from_bytes(&raw[..31]), None);
    }

    #[test]
    fn instance_id_is_hex() {
        assert_eq!(id(0xab).as_str(), "abababababababababababab");
        assert!(parse_key_id("0102030405060708").is_some());
    }
}
