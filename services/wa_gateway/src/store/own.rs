//! The account and its history (E6-WA R7, schema v14): who viewed my status updates and who my own posts went to,
//! the anchor of an older-history request, a re-uploaded media path, and searching the stored messages.

use rosty_core::wa_account::search::{self, Term};
use rosty_wa_proto::{MessageBody, SearchHit, StatusViewer};
use rusqlite::{OptionalExtension, params};

use super::{InstanceId, Store, StoreError};

/// How many rows a search reads at most (newest first) before it stops and says there is more.
pub const SEARCH_SCAN_ROWS: usize = 200_000;

/// The oldest stored message of a chat: what an older-history request starts from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryAnchor {
    pub id: String,
    pub from_me: bool,
    pub ts_ms: i64,
}

/// What a search found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchPage {
    pub hits: Vec<SearchHit>,
    pub more: bool,
}

/// The searchable text of a stored body: a text, or a caption.
fn body_text(json: &str) -> Option<String> {
    match serde_json::from_str::<MessageBody>(json).ok()? {
        MessageBody::Text(text) => Some(text),
        MessageBody::Media { caption, .. } => caption,
        MessageBody::Unsupported => None,
    }
}

impl Store {
    /// Records that `viewer` saw my update `id`. False when the update is not mine, gone, or seen already.
    pub async fn record_status_view(
        &self,
        instance: InstanceId,
        id: String,
        viewer: String,
        viewer_alt: Option<String>,
        viewed_ms: i64,
    ) -> Result<bool, StoreError> {
        self.run(move |conn| {
            let n = conn.execute(
                "INSERT OR IGNORE INTO status_views (instance_id, status_id, viewer, viewer_alt, viewed_ms)
                 SELECT ?1, ?2, ?3, ?4, ?5 FROM statuses
                 WHERE instance_id = ?1 AND id = ?2 AND from_me = 1",
                params![instance.as_str(), id, viewer, viewer_alt, viewed_ms],
            )?;
            Ok(n > 0)
        })
        .await
    }

    /// Who viewed my update `id`, newest first; `None` when it is not mine or gone.
    pub async fn status_viewers(
        &self,
        instance: InstanceId,
        id: String,
        now_ms: i64,
    ) -> Result<Option<Vec<StatusViewer>>, StoreError> {
        self.run(move |conn| {
            let mine: Option<bool> = conn
                .query_row(
                    "SELECT from_me FROM statuses WHERE instance_id = ?1 AND id = ?2 AND expires_ms > ?3",
                    params![instance.as_str(), id, now_ms],
                    |r| r.get(0),
                )
                .optional()?;
            if mine != Some(true) {
                return Ok(None);
            }
            let mut stmt = conn.prepare(
                "SELECT viewer, viewer_alt, viewed_ms FROM status_views
                 WHERE instance_id = ?1 AND status_id = ?2 ORDER BY viewed_ms DESC, viewer",
            )?;
            let rows = stmt
                .query_map(params![instance.as_str(), id], |r| {
                    Ok(StatusViewer {
                        jid: r.get(0)?,
                        jid_alt: r.get(1)?,
                        viewed_ms: r.get(2)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Some(rows))
        })
        .await
    }

    /// Keeps who my update `id` went to, so it can be deleted for the same people.
    pub async fn set_status_recipients(
        &self,
        instance: InstanceId,
        id: String,
        recipients: Vec<String>,
    ) -> Result<(), StoreError> {
        self.run(move |conn| {
            conn.execute(
                "UPDATE statuses SET recipients_json = ?3 WHERE instance_id = ?1 AND id = ?2",
                params![instance.as_str(), id, serde_json::to_string(&recipients)?],
            )?;
            Ok(())
        })
        .await
    }

    /// Who my update `id` went to; `None` when it is not mine, gone, or not posted through this gateway.
    pub async fn status_recipients(
        &self,
        instance: InstanceId,
        id: String,
    ) -> Result<Option<Vec<String>>, StoreError> {
        self.run(move |conn| {
            let json: Option<String> = conn
                .query_row(
                    "SELECT recipients_json FROM statuses WHERE instance_id = ?1 AND id = ?2 AND from_me = 1",
                    params![instance.as_str(), id],
                    |r| r.get(0),
                )
                .optional()?
                .flatten();
            json.map(|j| serde_json::from_str(&j).map_err(StoreError::from))
                .transpose()
        })
        .await
    }

    /// The views of my updates and which ones this gateway can delete: `(id, views, revocable)`.
    pub async fn own_status_counts(
        &self,
        instance: InstanceId,
    ) -> Result<Vec<(String, u32, bool)>, StoreError> {
        self.run(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT s.id, (SELECT COUNT(*) FROM status_views v
                               WHERE v.instance_id = s.instance_id AND v.status_id = s.id),
                        s.recipients_json IS NOT NULL
                 FROM statuses s WHERE s.instance_id = ?1 AND s.from_me = 1",
            )?;
            let rows = stmt
                .query_map([instance.as_str()], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .await
    }

    /// Drops the views of updates that are gone.
    pub async fn purge_status_views(&self) -> Result<usize, StoreError> {
        self.run(move |conn| {
            Ok(conn.execute(
                "DELETE FROM status_views WHERE NOT EXISTS (SELECT 1 FROM statuses s
                 WHERE s.instance_id = status_views.instance_id AND s.id = status_views.status_id)",
                [],
            )?)
        })
        .await
    }

    /// My own ids, bare: the phone-number JID first, then the LID.
    pub async fn own_jid(&self, instance: InstanceId) -> Result<Vec<String>, StoreError> {
        self.run(move |conn| {
            let row: Option<(Option<String>, Option<String>)> = conn
                .query_row(
                    "SELECT own_jid, own_lid FROM instances WHERE id = ?1",
                    [instance.as_str()],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let (pn, lid) = row.unwrap_or_default();
            Ok([pn, lid]
                .into_iter()
                .flatten()
                .filter_map(|j| rosty_core::wa_identity::parse(&j).map(|p| p.id.bare()))
                .collect())
        })
        .await
    }

    /// My name as I set it here (until WhatsApp's own state says it).
    pub async fn set_push_name(
        &self,
        instance: InstanceId,
        name: String,
    ) -> Result<(), StoreError> {
        self.run(move |conn| {
            conn.execute(
                "UPDATE instances SET push_name = ?2 WHERE id = ?1",
                params![instance.as_str(), name],
            )?;
            Ok(())
        })
        .await
    }

    /// The address-book contacts WhatsApp synced (profiles with a contact name), by phone-number JID: "my
    /// contacts" for a status update.
    pub async fn contact_jids(&self, instance: InstanceId) -> Result<Vec<String>, StoreError> {
        self.run(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT jid FROM profiles WHERE instance_id = ?1 AND contact_name IS NOT NULL
                 AND TRIM(contact_name) <> '' AND jid LIKE '%@s.whatsapp.net' ORDER BY jid",
            )?;
            let rows = stmt
                .query_map([instance.as_str()], |r| r.get(0))?
                .collect::<Result<Vec<String>, _>>()?;
            Ok(rows)
        })
        .await
    }

    /// The oldest stored message of `chat` (deleted ones count: the phone knows them).
    pub async fn history_anchor(
        &self,
        instance: InstanceId,
        chat: String,
    ) -> Result<Option<HistoryAnchor>, StoreError> {
        self.run(move |conn| {
            Ok(conn
                .query_row(
                    "SELECT id, from_me, ts_ms FROM messages WHERE instance_id = ?1 AND chat = ?2
                     ORDER BY ts_ms, id LIMIT 1",
                    params![instance.as_str(), chat],
                    |r| {
                        Ok(HistoryAnchor {
                            id: r.get(0)?,
                            from_me: r.get(1)?,
                            ts_ms: r.get(2)?,
                        })
                    },
                )
                .optional()?)
        })
        .await
    }

    /// How many messages of `chat` are older than `ts_ms`, and the oldest time among them.
    pub async fn older_than(
        &self,
        instance: InstanceId,
        chat: String,
        ts_ms: i64,
    ) -> Result<(u32, Option<i64>), StoreError> {
        self.run(move |conn| {
            Ok(conn.query_row(
                "SELECT COUNT(*), MIN(ts_ms) FROM messages WHERE instance_id = ?1 AND chat = ?2 AND ts_ms < ?3",
                params![instance.as_str(), chat, ts_ms],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
    }

    /// Replaces the encoded message of `id` in `chat` (a re-upload gave its media a new path).
    pub async fn replace_raw_proto(
        &self,
        instance: InstanceId,
        chat: String,
        id: String,
        raw: Vec<u8>,
    ) -> Result<bool, StoreError> {
        self.run(move |conn| {
            Ok(conn.execute(
                "UPDATE messages SET raw_proto = ?4 WHERE instance_id = ?1 AND chat = ?2 AND id = ?3",
                params![instance.as_str(), chat, id, raw],
            )? > 0)
        })
        .await
    }

    /// The encoded message of `id` in `chat`, with who sent it.
    pub async fn raw_message(
        &self,
        instance: InstanceId,
        chat: String,
        id: String,
    ) -> Result<Option<(Option<Vec<u8>>, bool, Option<String>)>, StoreError> {
        self.run(move |conn| {
            Ok(conn
                .query_row(
                    "SELECT raw_proto, from_me, sender FROM messages
                     WHERE instance_id = ?1 AND chat = ?2 AND id = ?3",
                    params![instance.as_str(), chat, id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?)
        })
        .await
    }

    /// Messages whose text or caption has every term, newest first, older than `before_ms`, in `chat` or every
    /// chat; deleted messages are left out. Reads at most `scan` rows.
    pub async fn search_messages(
        &self,
        instance: InstanceId,
        terms: Vec<Term>,
        chat: Option<String>,
        before_ms: Option<i64>,
        limit: usize,
        scan: usize,
    ) -> Result<SearchPage, StoreError> {
        self.run(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT chat, id, ts_ms, sender, from_me, body_json FROM messages
                 WHERE instance_id = ?1 AND (?2 IS NULL OR chat = ?2) AND ts_ms < ?3
                   AND deleted_at IS NULL AND chat <> 'status@broadcast'
                 ORDER BY ts_ms DESC, id DESC LIMIT ?4",
            )?;
            let before = before_ms.unwrap_or(i64::MAX);
            let mut rows = stmt.query(params![instance.as_str(), chat, before, scan as i64 + 1])?;
            let mut page = SearchPage::default();
            let mut read = 0;
            while let Some(r) = rows.next()? {
                read += 1;
                if read > scan {
                    page.more = true;
                    break;
                }
                let body: String = r.get(5)?;
                let Some(text) = body_text(&body) else {
                    continue;
                };
                if !search::matches(&text, &terms) {
                    continue;
                }
                if page.hits.len() == limit {
                    page.more = true;
                    break;
                }
                page.hits.push(SearchHit {
                    chat: r.get(0)?,
                    id: r.get(1)?,
                    ts_ms: r.get(2)?,
                    sender: r.get(3)?,
                    from_me: r.get(4)?,
                    text,
                });
            }
            Ok(page)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_text_reads_texts_and_captions() {
        assert_eq!(body_text(r#"{"text":"çay"}"#).as_deref(), Some("çay"));
        assert_eq!(
            body_text(
                r#"{"media":{"kind":"image","caption":"kedi","mime":"image/jpeg","size":3}}"#
            )
            .as_deref(),
            Some("kedi")
        );
        assert_eq!(body_text(r#""unsupported""#), None);
    }
}
