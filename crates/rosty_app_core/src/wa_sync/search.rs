//! The account and history on the device (E6-WA R7): search inside chats through the FTS5 index of `wa_sync`
//! (schema v9), its batched build for rows stored before v9, the blocklist as the gateway last answered, small
//! account settings (privacy as read, the status audience) and the older-history cursor of a chat.
//!
//! The index is kept by triggers (`schema.rs` v9) that call `rosty_fold()`; a query is folded by the same
//! `rosty_core::wa_account::search` rules, so `ışık`, `IŞIK` and `isik` find each other.

use rosty_core::wa_account::history::Cursor;
use rosty_core::wa_account::search::{self, Snippet};
use rosty_wa_proto::BlockedContact;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::{Result, Store};

/// How many rows one build step indexes.
pub const INDEX_BATCH: u32 = 2_000;
/// Most hits one search page answers.
pub const MAX_HITS: u32 = 100;
/// A symbol-only query (emoji) scans at most this many of the newest texts.
pub const SYMBOL_SCAN_ROWS: u32 = 50_000;

/// One message a search found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SearchHit {
    /// The chat's stored key.
    pub chat: String,
    pub id: String,
    pub ts: i64,
    pub from_me: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sender: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sender_name: Option<String>,
    /// The text around the first match, with the match ranges.
    pub snippet: Snippet,
}

/// A page of hits, newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct SearchPage {
    pub hits: Vec<SearchHit>,
    /// Older hits remain: ask again with the last hit as `before`.
    pub more: bool,
    /// Rows stored before the index existed are still being indexed: some older hits may be missing.
    pub indexing: bool,
}

/// Where the next page starts: older than this message.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SearchBefore {
    pub ts: i64,
    pub id: String,
}

/// What one build step did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct IndexStep {
    /// Messages indexed in this step.
    pub indexed: u32,
    /// Every stored message is indexed.
    pub done: bool,
}

/// The build cursor kept in `sync_state.fts_state` while it runs.
#[derive(Debug, Serialize, Deserialize)]
struct BuildCursor {
    chat: String,
    id: String,
}

const FTS_DONE: &str = "done";

/// What a chat's older history looks like for the cursor (`rosty_core::wa_account::history`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct HistoryRead {
    /// The gateway has nothing older (`chat_sync.reached_start`).
    pub gateway_done: bool,
    /// My phone answered with nothing older.
    pub phone_start: bool,
    /// When my phone was last asked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ask_ms: Option<i64>,
}

impl HistoryRead {
    /// The cursor these give (the store page state is the reader's).
    #[must_use]
    pub fn cursor(self, store_done: bool, now_ms: i64) -> Cursor {
        Cursor {
            store_done,
            gateway_done: self.gateway_done,
            phone_start: self.phone_start,
            asked_ms: self.ask_ms,
            silent: false,
        }
        .step(rosty_core::wa_account::history::Event::Tick { now_ms })
    }
}

/// The settings key of the status audience.
pub const SETTING_AUDIENCE: &str = "status_audience";
/// The settings key of the privacy settings as last read (JSON `[[category, value], ...]`).
pub const SETTING_PRIVACY: &str = "privacy";

impl Store {
    /// Indexes up to `batch` messages stored before the index existed. Cheap once done; run it in the background
    /// until it says `done`.
    pub fn search_index_step(&mut self, batch: u32) -> Result<IndexStep> {
        let state: Option<String> =
            self.conn
                .query_row("SELECT fts_state FROM sync_state WHERE id = 1", [], |r| {
                    r.get(0)
                })?;
        if state.as_deref() == Some(FTS_DONE) {
            return Ok(IndexStep {
                indexed: 0,
                done: true,
            });
        }
        let after: Option<BuildCursor> =
            state.as_deref().and_then(|s| serde_json::from_str(s).ok());
        let (chat, id) = after.map_or((String::new(), String::new()), |c| (c.chat, c.id));
        let tx = self.conn.transaction()?;
        let rows: Vec<(String, String, String)> = {
            let mut stmt = tx.prepare(
                "SELECT chat, id, text FROM messages
                 WHERE (chat > ?1 OR (chat = ?1 AND id > ?2)) AND text IS NOT NULL AND deleted = 0
                 ORDER BY chat, id LIMIT ?3",
            )?;
            stmt.query_map(params![chat, id, batch.max(1)], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?
            .collect::<std::result::Result<_, _>>()?
        };
        let mut indexed = 0;
        for (chat, id, text) in &rows {
            let fresh = tx.execute(
                "INSERT OR IGNORE INTO message_fts_rows (chat, id) VALUES (?1, ?2)",
                params![chat, id],
            )?;
            // A row the triggers indexed already (written since v9) is left as it is.
            if fresh > 0 {
                tx.execute(
                    "INSERT INTO message_fts (rowid, body) VALUES (last_insert_rowid(), ?1)",
                    [search::fold(text)],
                )?;
                indexed += 1;
            }
        }
        let done = rows.len() < batch.max(1) as usize;
        let next = if done {
            FTS_DONE.to_owned()
        } else {
            let (chat, id, _) = rows.last().cloned().unwrap_or_default();
            serde_json::to_string(&BuildCursor { chat, id })?
        };
        tx.execute("UPDATE sync_state SET fts_state = ?1 WHERE id = 1", [next])?;
        tx.commit()?;
        Ok(IndexStep { indexed, done })
    }

    /// Whether the index still misses rows stored before it existed.
    pub fn search_indexing(&self) -> Result<bool> {
        let state: Option<String> =
            self.conn
                .query_row("SELECT fts_state FROM sync_state WHERE id = 1", [], |r| {
                    r.get(0)
                })?;
        if state.as_deref() == Some(FTS_DONE) {
            return Ok(false);
        }
        // Nothing stored from before: there is nothing to build.
        let unindexed: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM messages m WHERE m.text IS NOT NULL AND m.deleted = 0
             AND NOT EXISTS (SELECT 1 FROM message_fts_rows r WHERE r.chat = m.chat AND r.id = m.id))",
            [],
            |r| r.get(0),
        )?;
        Ok(unindexed)
    }

    /// Messages with every term of `query`, newest first: in `chat` (any of its ids) or every chat, older than
    /// `before`. Messages deleted for everyone or for me, cleared from their chat, or in a hidden chat are left
    /// out; edits are found by their new text.
    pub fn search(
        &self,
        query: &str,
        chat: Option<&str>,
        before: Option<&SearchBefore>,
        limit: u32,
    ) -> Result<SearchPage> {
        let terms = search::terms(query);
        let limit = limit.clamp(1, MAX_HITS) as usize;
        let mut page = SearchPage {
            indexing: self.search_indexing()?,
            ..SearchPage::default()
        };
        if terms.is_empty() {
            return Ok(page);
        }
        let chat = chat.map(|c| self.stored_key(c));
        let (before_ts, before_id) =
            before.map_or((i64::MAX, String::new()), |b| (b.ts, b.id.clone()));
        let filters = "m.deleted = 0 AND m.hidden_ms IS NULL AND m.text IS NOT NULL
             AND (?2 IS NULL OR m.chat = ?2)
             AND (m.ts < ?3 OR (m.ts = ?3 AND ?4 <> '' AND m.id < ?4))
             AND NOT EXISTS (SELECT 1 FROM chats c WHERE c.jid = m.chat
                 AND (c.hidden = 1 OR (c.cleared_ts IS NOT NULL AND m.ts <= c.cleared_ts)))";
        let columns = "m.chat, m.id, m.ts, m.from_me, m.sender, m.sender_name, m.text";
        let rows: Vec<(
            String,
            String,
            i64,
            bool,
            Option<String>,
            Option<String>,
            String,
        )> = match search::fts_query(&terms) {
            Some(fts) => {
                let sql = format!(
                    "SELECT {columns} FROM message_fts f
                     JOIN message_fts_rows r ON r.rowid = f.rowid
                     JOIN messages m ON m.chat = r.chat AND m.id = r.id
                     WHERE message_fts MATCH ?1 AND {filters}
                     ORDER BY m.ts DESC, m.id DESC LIMIT ?5"
                );
                let mut stmt = self.conn.prepare_cached(&sql)?;
                stmt.query_map(
                    params![fts, chat, before_ts, before_id, (limit * 4 + 1) as i64],
                    read_row,
                )?
                .collect::<std::result::Result<_, _>>()?
            }
            // Symbols (emoji) fold to themselves: a plain substring scan, checked by `matches` below.
            None => {
                let symbol = search::symbol_terms(&terms)
                    .first()
                    .map(|s| (*s).to_owned())
                    .unwrap_or_default();
                let sql = format!(
                    "SELECT {columns} FROM messages m
                     WHERE instr(m.text, ?1) > 0 AND {filters}
                     ORDER BY m.ts DESC, m.id DESC LIMIT ?5"
                );
                let mut stmt = self.conn.prepare_cached(&sql)?;
                stmt.query_map(
                    params![
                        symbol,
                        chat,
                        before_ts,
                        before_id,
                        i64::from(SYMBOL_SCAN_ROWS).min((limit * 4 + 1) as i64)
                    ],
                    read_row,
                )?
                .collect::<std::result::Result<_, _>>()?
            }
        };
        let fetched = rows.len();
        for (chat, id, ts, from_me, sender, sender_name, text) in rows {
            // The index matches words by prefix; symbols and word starts are checked on the text itself.
            if !search::matches(&text, &terms) {
                continue;
            }
            if page.hits.len() == limit {
                page.more = true;
                break;
            }
            page.hits.push(SearchHit {
                snippet: search::snippet(&text, &terms),
                chat,
                id,
                ts,
                from_me,
                sender,
                sender_name,
            });
        }
        if fetched > limit * 4 {
            page.more = true;
        }
        Ok(page)
    }

    /// Keeps the blocklist the gateway answered, replacing the one before.
    pub fn blocked_store(&mut self, list: &[BlockedContact]) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM blocked", [])?;
        for entry in list {
            tx.execute(
                "INSERT OR REPLACE INTO blocked (jid, alt, blocked_ms) VALUES (?1, ?2, ?3)",
                params![entry.jid, entry.jid_alt, entry.blocked_ms],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// One person blocked or unblocked here (after WhatsApp said yes).
    pub fn blocked_set(
        &mut self,
        jid: &str,
        alt: Option<&str>,
        block: bool,
        now_ms: i64,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM blocked WHERE jid = ?1 OR alt = ?1", [jid])?;
        if let Some(alt) = alt {
            tx.execute("DELETE FROM blocked WHERE jid = ?1 OR alt = ?1", [alt])?;
        }
        if block {
            tx.execute(
                "INSERT INTO blocked (jid, alt, blocked_ms) VALUES (?1, ?2, ?3)",
                params![jid, alt, now_ms],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The blocklist as last stored, newest first.
    pub fn blocked_read(&self) -> Result<Vec<BlockedContact>> {
        let mut stmt = self
            .conn
            .prepare("SELECT jid, alt, blocked_ms FROM blocked ORDER BY blocked_ms DESC, jid")?;
        let rows = stmt
            .query_map([], |r| {
                Ok(BlockedContact {
                    jid: r.get(0)?,
                    jid_alt: r.get(1)?,
                    blocked_ms: r.get(2)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(rows)
    }

    /// Whether `jid` (any id of the person) is blocked.
    pub fn is_blocked(&self, jid: &str) -> Result<bool> {
        let list = self.blocked_read()?;
        let set = rosty_core::wa_account::status::BlockSet::new(
            list.iter().map(|b| (b.jid.as_str(), b.jid_alt.as_deref())),
        );
        let key = self.stored_key(jid);
        Ok(set.contains(jid, Some(&key)))
    }

    /// A small account value (JSON text), or `None`.
    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT value FROM account_settings WHERE key = ?1",
                [key],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Keeps a small account value; `None` forgets it.
    pub fn set_setting(&mut self, key: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(value) => self.conn.execute(
                "INSERT INTO account_settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )?,
            None => self
                .conn
                .execute("DELETE FROM account_settings WHERE key = ?1", [key])?,
        };
        Ok(())
    }

    /// What `chat` knows about its older history.
    pub fn history_read(&self, chat: &str) -> Result<HistoryRead> {
        let key = self.stored_key(chat);
        Ok(self
            .conn
            .query_row(
                "SELECT reached_start, phone_start, ask_ms FROM chat_sync WHERE jid = ?1",
                [key],
                |r| {
                    Ok(HistoryRead {
                        gateway_done: r.get(0)?,
                        phone_start: r.get(1)?,
                        ask_ms: r.get(2)?,
                    })
                },
            )
            .optional()?
            .unwrap_or_default())
    }

    /// My phone was asked for older messages of `chat` at `now_ms`.
    pub fn history_asked(&mut self, chat: &str, now_ms: i64) -> Result<()> {
        let key = self.stored_key(chat);
        self.conn.execute(
            "INSERT INTO chat_sync (jid, ask_ms) VALUES (?1, ?2)
             ON CONFLICT (jid) DO UPDATE SET ask_ms = excluded.ask_ms",
            params![key, now_ms],
        )?;
        Ok(())
    }
}

type Row = (
    String,
    String,
    i64,
    bool,
    Option<String>,
    Option<String>,
    String,
);

fn read_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Row> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
        r.get(6)?,
    ))
}

/// My phone answered a request for older messages of `chat` (the stored key): nothing older is the start; older
/// messages mean the gateway has more pages.
pub(super) fn history_answered(conn: &rusqlite::Connection, chat: &str, older: u32) -> Result<()> {
    if older == 0 {
        conn.execute(
            "INSERT INTO chat_sync (jid, phone_start) VALUES (?1, 1)
             ON CONFLICT (jid) DO UPDATE SET phone_start = 1, ask_ms = NULL",
            [chat],
        )?;
    } else {
        conn.execute(
            "INSERT INTO chat_sync (jid) VALUES (?1)
             ON CONFLICT (jid) DO UPDATE SET reached_start = 0, ask_ms = NULL",
            [chat],
        )?;
    }
    Ok(())
}
