# E6-WA R7: account and history

Branch `messages-kotlin`. Epic plan: `e6wa-plan.md` (round table, row WA-R7). Research: `../research/e6wa-inventory.md`
(rows View statuses, Post status, Status privacy, Reply to a status, Blocklist get / block / unblock, Privacy settings,
Own push name / about / picture, Media re-upload for expired media, On-demand backfill of older history, Search inside
chats; ranked items 10, 11, 12). Base: `messages-kotlin` at `551acfa4` (R6 closed). The last round of the epic.

Goal of the round: the account is mine to run from Messages. The status row plays video updates as well as text and
pictures; I post a text (coloured background), photo or video update to "My contacts", "My contacts except..." or
"Only share with..."; I reply to an update (the reply lands in the 1:1 chat with the update quoted) and see who viewed
mine; an update older than 24 hours disappears everywhere. I see and change my blocklist (from settings, a thread menu,
a contact's or a group member's sheet), and a blocked chat replaces the composer with "You blocked this contact. Tap
to unblock." I read and change my privacy settings (last seen, online, profile photo, about, groups, read receipts,
status) and my own name, about and picture. A photo whose link expired on WhatsApp's servers is asked again from the
sender's phone ("Asking the sender's phone...") with a clear failure when it never comes. Scrolling past the oldest
stored message asks my phone for older history, with a loading row and an "end of history" row. Search finds words in
every chat or one thread through an FTS5 index inside the vault-keyed `wa_sync` database, folds Turkish and Latin
letters (ı/İ, ş, ğ, ü, ö, ç), highlights the hit and jumps to it; when nothing is found on the phone, "Search on the
gateway" looks through the gateway's own store. Two R6 follow-ups the owner decided are in too.

Library facts (whatsapp-rust 0.7.0 from crates.io, the version `Cargo.lock` pins; `LIB/` =
`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/whatsapp-rust-0.7.0/src/`, `WACORE/` = `.../wacore-0.7.0/src/`,
`BIN/` = `.../wacore-binary-0.7.0/src/`):

- Status send: `client.status()` `LIB/features/status.rs:195`; `send_text(text, background_argb, font, recipients,
  options)` `:56`, `send_image(upload, thumbnail, caption, recipients, options)` `:83`, `send_video(upload,
  thumbnail, duration_seconds, caption, recipients, options)` `:109` (media uploaded first with `client.upload()`),
  `revoke(message_id, recipients, options)` `:151` (the same recipients as the post). `StatusSendOptions.privacy`
  `:30-39` is `StatusPrivacySetting::{Contacts, AllowList, DenyList}` `:15-26`, only the `<meta status_setting>`
  attribute: **the library takes the recipient list from the caller** and keeps no address book. The send
  (`LIB/send/mod.rs:1048-1100`) refuses an empty list and non-user ids, resolves numbers to LIDs and silently skips
  recipients it cannot resolve; it needs my own LID (refused before LID migration).
- Status viewers: a status read receipt is an ordinary `Event::Receipt` (`WACORE/types/events.rs:1643-1652`) whose
  `source.chat` is `status@broadcast` (`BIN/jid.rs:462`) and whose sender is the viewer (`LIB/receipt.rs:111, 391`).
  The library keeps no viewer list: the gateway stores them.
- Status reply: no API; a normal message to the author with `ContextInfo {stanza_id, participant: author,
  remote_jid: "status@broadcast", quoted_message}` (the gateway's `quote_context` `GW/wa/session.rs:404` builds the
  rest). Status mute (`set_user_status_mute` `LIB/features/chat_actions.rs:583`) is not offered.
- Blocklist: `client.blocking()` `LIB/features/blocking.rs:134`: `block(jid)` `:60` (needs a known LID-number pair:
  `InvalidJid` otherwise, `:42-56`), `unblock(jid)` `:72` (a LID needs no pair), `get_blocklist()` `:90` answers
  `BlocklistEntry {jid, timestamp}` `WACORE/iq/blocklist.rs:69-74` (keyed by LID). No event announces a block made on
  another device (the notification router `LIB/handlers/notification/mod.rs:48-77` has no blocklist kind): the list
  is fetched again when the page opens and at each app start.
- Privacy: `fetch_privacy_settings()` `LIB/client/iq_ops.rs:66` answers `{category, value}` pairs
  (`WACORE/iq/privacy.rs:155-176`); `set_privacy_setting(category, value)` `:86`; `PrivacyCategory` `:64-93`
  (`last`, `online`, `profile`, `status` (about), `groupadd`, `readreceipts`, `calladd`, `messages`, `defense`),
  `PrivacyValue` `:130-151`, allowed pairs `is_valid_value` `:98-118`. `set_privacy_disallowed_list` `:100` needs the
  list's `dhash` (`:241-249`), which the fetch does not answer (`:203-219` reads only name and value), and no call
  reads who is on the list: **"My contacts except..." cannot be read or set reliably**, so it is shown read-only when
  WhatsApp reports it and is not offered as a choice. No event announces a change made on the phone.
- Profile: `client.profile()` `LIB/features/profile.rs:167`: `set_push_name` `:77` (refuses empty), `set_status_text`
  (about) `:55`, `set_profile_picture(jpeg)` `:124` (caller sizes it; 640x640), `remove_profile_picture` `:137`. My
  about is read as anyone's (`contacts().get_user_info` `LIB/features/contacts.rs:267`, the existing profiles route),
  my picture through `GET /v1/pictures/{jid}`; `Event::SelfPushNameUpdated` `WACORE/types/events.rs:626`.
- Media retry: `client.media_reupload().request(MediaReuploadRequest {msg_id, chat_jid, media_key, is_from_me,
  participant})` `LIB/features/media_reupload.rs:84` (request type `:52-63`), waits at most 30 s
  (`MEDIA_RETRY_TIMEOUT` `:19`, `Timeout` `:44-45`), answers `MediaRetryResult::{Success {direct_path},
  GeneralError, NotFound, DecryptionError}` `WACORE/media_retry.rs:27-35`; newsletters refused (`:89-93`). An expired
  link shows as a download failure: `Client::download` `LIB/download.rs:531` returns `anyhow::Error` after its own
  media-conn refresh, carrying `HttpStatusError {status}` `LIB/http.rs:23` (404 / 410 are "expired or not found",
  `LIB/download.rs:128-150, 200-210`). The new `direct_path` goes into the stored message and the normal download
  runs again.
- On-demand history: `fetch_message_history(chat, oldest_msg_id, oldest_from_me, oldest_ts_ms, count)`
  `LIB/pdo.rs:210` sends a peer message to my phone and answers only its message id. The phone answers later as an
  `Event::HistorySync` with sync type `ON_DEMAND` carrying `peer_data_request_session_id`
  (`WACORE/types/events.rs:48-50, 97, 112`), which the gateway's existing import stores. While the phone is offline
  the request waits on WhatsApp's servers; nothing reports it, so the gateway and the app time out. Whether the
  phone answers at all is gated server-side (`HISTORY_SYNC_ON_DEMAND` A/B prop, default off,
  `WACORE/iq/abprops.rs:5101-5106`): needs a device check.
- Search: none server-side (inventory). SQLite 3.51.3 bundled by `libsqlite3-sys` 0.37 is built with
  `-DSQLITE_ENABLE_FTS5` (`libsqlite3-sys-0.37.0/build.rs:132`) under the workspace's `rusqlite` `bundled` feature
  (`Cargo.toml:73`); `rusqlite`'s `functions` feature is added to `rosty_app_core` for the folding function the
  index triggers call.

## Owner decisions taken into this round

- **R6 follow-ups** (2026-11-24, through the main thread): Messages offers to open `chat.whatsapp.com` invite links
  from other apps through a plain intent filter (VIEW, BROWSABLE, https, host `chat.whatsapp.com`, no `autoVerify`:
  Android asks which app opens it), routed to the R6 join preview. Grouping communities in the chat list is a later
  follow-up (status note); the invite link stays admin-only.

## Decisions made for this round (open to the owner, see questions)

- **Status audience is Rosty's**: WhatsApp's own status privacy list cannot be read through the library, so the
  audience (my contacts, my contacts except..., only share with...) and its lists are kept on the phone in `wa_sync`
  (last choice remembered, as WhatsApp does). The gateway builds the recipient list: "my contacts" are the
  address-book contacts WhatsApp synced to it (the `profiles` rows with a contact name, by number), minus or limited
  by the lists the app sends. The rule (`rosty_core::wa_account::status`) is shared and tested.
- **Viewers kept by the gateway**: status read receipts for my updates go into a new table and purge with the
  update after 24 hours.
- **Blocklist on the phone**: `wa_sync` keeps the last list fetched (`blocked`), so a thread knows at once whether to
  show the composer; a block or unblock updates it after WhatsApp answers. A block made on the WhatsApp phone shows
  at the next fetch (page open, app start).
- **Privacy**: offered values are the library's valid pairs minus `contact_blacklist`. The value read last is kept in
  `wa_sync` (`account_settings`) so the thread header can apply "my last seen is Nobody, so I see nobody's".
- **Expired media**: the gateway answers a failed download whose link expired with `not_found` and the new optional
  `reason: "media_expired"`; the app then asks `POST .../media/reupload`, which waits for the phone (30 s in the
  library) and stores the new path. The state machine lives in `rosty_core::wa_account::media_retry`.
- **Older history**: the app pages the store, then the gateway, then asks the phone through the gateway
  (`POST /v1/chats/{jid}/history`); the phone's answer arrives as the new event `HistoryAnswered {chat, older}`; no
  older message in the answer is the end of history. The cursor rules are `rosty_core::wa_account::history`.
- **Search index**: an FTS5 table over the folded text (`rosty_core::wa_account::search::fold`, the contact search
  fold), kept by triggers on `messages` that call a registered `rosty_fold()` function, so every insert, edit and
  delete (also for everyone) updates it in the same transaction; existing rows are indexed after the migration in
  batches of 2000 (`wa_sync.search_index_step`, run by the sync worker in the background), and a search during the
  build says so. Terms without letters or digits (emoji) match the folded text by substring.

## Wire additions (agreed up front; all additive)

- `StatusItem` gains `views: Option<u32>` (my updates: how many viewed) and `revocable: bool` (my updates posted
  through this gateway).
- `POST /v1/statuses {kind: text | image | video, text?, background_argb?, font?, media_b64?, mime?, seconds?,
  thumbnail_b64?, audience: {mode: contacts | except | only, jids: [jid]}}` -> `StatusPosted {id, recipients}`. 400
  for an empty text, a missing or oversized file (the media limit), "only" with no one, or no recipient at all; an
  older gateway answers 404.
- `GET /v1/statuses/{id}/viewers` -> `[StatusViewer {jid, jid_alt?, viewed_ms}]` (my updates only, newest first).
- `POST /v1/statuses/{id}/revoke` -> 204 (my updates posted through this gateway).
- `POST /v1/statuses/reply {id, text}` -> `Sent` (the 1:1 chat of the author, quoted).
- `GET /v1/blocklist` -> `[BlockedContact {jid, jid_alt?, blocked_ms?}]`; `POST /v1/blocklist {jid, block}` -> 204;
  409 `conflict` when WhatsApp refuses (no LID pair known for a number).
- `GET /v1/privacy` -> `PrivacySettings {settings: [{category, value}]}` (wire words, unknown ones passed through);
  `POST /v1/privacy {category, value}` -> 204; 400 for a pair the library would refuse.
- `POST /v1/profile` tagged by `type`: `name {name}` (1 to 25 characters), `about {about}` (at most 139),
  `picture {jpeg_b64?}` (none removes; at most 1 MiB) -> 204. (Limits are WhatsApp's app limits as remembered.)
- `ApiError.reason: Option<String>`; `media_expired` on a message media download whose link expired.
- `POST /v1/messages/{message_id}/media/reupload?chat=` -> `MediaReuploaded {state: ok | not_found | failed |
  timeout}`.
- `POST /v1/chats/{jid}/history {count}` -> `HistoryAsked {state: asked | no_anchor}`; the new event
  `HistoryAnswered {chat, older, oldest_ms?}` when the phone answers (`older` of its messages are older than the
  anchor; 0 is the start). Older apps skip an event kind they do not know (`rosty_wa_client` `events.rs`).
- `GET /v1/search?q=&chat=&before_ms=&limit=` -> `SearchHits {hits: [SearchHit {chat, id, ts_ms, sender?, from_me,
  text}], more}`; at most 50 a page, terms folded as on the phone, newest first.
- Gateway store **schema v14**: table `status_views`, column `statuses.recipients_json`. Only additions.

## Steps (one story each)

| Step | What | Layers |
|---|---|---|
| 1 | R6 follow-ups (owner): the `chat.whatsapp.com` intent filter routed to the join preview (test); the status note on communities and the admin-only link. Own commits. | Messages, docs |
| 2 | Domain rules in `rosty_core::wa_account`: `status` (expiry, the audience model and recipients, feed rules: blocked authors hidden, LID-only authors named), `privacy` (categories, valid values, offered choices, the last-seen reciprocity), `search` (Turkish fold with an index map, tokens and the FTS query, snippet and highlight ranges in UTF-16), `history` (the older-history cursor: store, gateway, phone, timeout, end), `media_retry` (the re-upload state machine with its timeout), `profile` (name and about limits). Unit tests. | `rosty_core` |
| 3 | Wire and client: the routes and fields above in `rosty_wa_proto` (`account.rs`, `status.rs`, `api.rs`, `event.rs`), client calls; wire tests. | proto, client |
| 4 | Gateway (own commit, not deployed): schema v14; status post, viewers (receipts stored), revoke, reply; blocklist; privacy; profile; expired media reason and re-upload; on-demand history with the anchor and the answer's chat; search over its store. Tests. | `services/wa_gateway` |
| 5 | Device store `wa_sync` **v9**: `message_fts` (FTS5) with its row map and triggers, the batched build, `search` (global, one chat, ranges, paging, "still indexing"); `blocked`; `account_settings` (privacy, status audience); `chat_sync.phone_start` and `ask_ms` for the older-history cursor. Migration tests (v8 to v9 with rows), the 100k-row timing test, edited and deleted hits. | `rosty_app_core` |
| 6 | FFI and bridge: ops for every route, the store ops and the pure rules; fixtures, `OPS.md`, Kotlin models, facades and fakes; the pinned schema version test. | `rosty_ffi`, `:core-bridge` |
| 7 | Messages UI: status video playback, status composer with audience, reply, viewers; blocklist page and block or unblock from the thread, contact and member sheets, the blocked composer line; privacy page; my profile page; the media "asking the sender's phone" state; history loading and end rows; global search results with "Search on the gateway" and in-thread search with jump. Goldens light and dark, strings en and tr. | Messages |

Order: 1 (own commits), 2, 3, 4 (gateway commit), 5, 6, 7.

Edge cases and the tests that cover them:
- A status of a contact I blocked: hidden from the feed while blocked (rosty_core feed test; Kotlin feed model).
- A status from a LID-only author: named by push name, else "WhatsApp user", never digits; the reply goes to the
  LID chat (rosty_core feed test, gateway reply test).
- Privacy "Nobody" for my last seen: the header shows no one's last seen (rosty_core reciprocity test, thread header
  model test).
- Blocking a group member: the member sheet offers Block; the block names the person, not the group; the group
  composer stays (gateway block test with a LID member, Kotlin model test).
- A re-upload the sender's phone never answers: the gateway answers `timeout` after the library's 30 s; the app's
  machine times out on its own after 45 s too and offers "Try Again" (rosty_core machine test, gateway test).
- History asked while the phone is offline: the ask is accepted, nothing answers, the cursor times out after 30 s
  into "Your phone didn't answer" with a retry; a late answer still lands and pages (rosty_core cursor test).
- A very large store: 100k messages, a search answers in under 100 ms (wa_sync test, checks profile).
- Emoji and mixed-script terms: substring match for symbol-only terms, unicode61 prefix match for words in any
  script, ranges cover the original characters (rosty_core and wa_sync tests).
- A hit in a message since edited or deleted: the trigger reindexes the new text and drops a deleted message, so the
  old words no longer find it (wa_sync test).

## Out of this round

- "My contacts except..." for last seen, photo, about and groups (the library cannot read the list or its hash).
- Status mute, status reactions, status of a group (newsletter-like), status link previews and mentions.
- Call privacy (`calladd`), messages privacy, defense mode, default disappearing timer.
- Media re-upload of status media (statuses expire in 24 h) and bulk re-upload of a whole chat.
- History for a chat whose start the first sync already delivered (nothing older exists).
- Grouping communities in the chat list (owner: later).

## Open owner questions

1. The status audience is kept by Rosty, not read from WhatsApp (the library cannot read WhatsApp's own list). An
   update posted from the WhatsApp phone uses WhatsApp's list; one posted from Rosty uses Rosty's. Fine?
2. "My contacts except..." for last seen, photo, about and groups is shown read-only when set on the phone. Fine?
3. Gateway search scans the gateway's store with the phone's folding (no index on the gateway). Fine for now?

## Evidence

Branch: the round's worktree branch, from `messages-kotlin` at `551acfa4`.

| Step | Commits |
|---|---|
| Plan | `0b661fdc` |
| 1 R6 follow-ups | `8ccfe53a` (intent filter, join preview, status note) |
| 2 rosty_core | `2c1e7cc4` |
| 3 wire and client | `7fed2b3e`, `4dfb5d15` |
| 4 gateway (schema v14) | `401ff6ad` |
| 5 wa_sync v9 | `f1f52f14` |
| 6 FFI and bridge | `41c9fe36`, `97f85f6c`, `3ad7eb53` |
| R6 golden review | `97ae5d7d` (sheet inset below the grabber, group glyph) |
| Switch SMS and WhatsApp (owner) | `9854925c` |
| 7 Messages UI | `47ca444b`, `006ffaf2`, `ff33b465`, `2827179c`, `42aca7b4`, `56991b96`, `4fa9a821`, `fc351722`, `5b76d9c7` |

Checks at the close:
- Rust (package set, `--profile checks`): fmt clean, clippy clean, 3546 tests passed, 0 failed, 3 ignored;
  `cargo check --release -p rosty_android --target aarch64-linux-android` passes.
- `:core-bridge`: 140 unit tests, 118 `testRustBridge` tests, `lintRelease` clean.
- `:messages`: `verifyRoborazziPlainRelease` (742 tests, every golden compared, no orphan), `testFirebaseReleaseUnitTest`
  (742), `lintPlainRelease` clean.
- `:design:testReleaseUnitTest` (ConventionTest, 404 tests) and `lintRelease`; `spotlessCheck` clean.

Goldens (light and dark): `wa-r7-status-video`, `wa-r7-status-mine` (Viewed by and Delete), `wa-r7-status-composer`,
`wa-r7-status-audience`, `wa-r7-status-viewers`, `wa-r7-blocklist`, `wa-r7-privacy`, `wa-r7-profile`,
`wa-r7-media-asking`, `wa-r7-history-asking`, `wa-r7-history-silent`, `wa-r7-history-start`, `wa-r7-blocked-composer`,
`wa-r7-search-results`, `wa-r7-thread-find`, `wa-r7-switch-to-whatsapp`, `wa-r7-switch-to-sms`. Re-recorded: the R6
sheets (join preview and invalid link, invite link, add members, add results, new group) and every golden with a group
placeholder (now the group glyph: inbox, starred, forward chooser, status row, history row).

Deviations from the plan:
- The phone's answer to an on-demand history ask reaches the app as a new event `history_answered {chat, older,
  oldest_ms}` rather than new fields on `history_synced` (older clients skip unknown kinds).
- Block and Unblock are offered in the thread header and on a group member's sheet; the contact sheets of the address
  book have no WhatsApp block entry yet.
- In-thread search goes past the loaded messages through the store's index one match at a time (Older at the oldest
  loaded hit loads the thread down to the next match); the count shows the loaded matches.
- The text-update colours are kept in Kotlin (`AccountMetrics.STATUS_BACKGROUNDS`), the same list as
  `rosty_core::wa_account::status::TEXT_BACKGROUNDS`.
