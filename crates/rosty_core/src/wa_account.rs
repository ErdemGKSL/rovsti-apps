//! The WhatsApp account and its history (E6-WA R7): status updates (expiry, the audience and its recipients, the
//! feed rules), privacy settings, the own profile's limits, search inside chats (Turkish-aware folding, the FTS
//! query, snippets and highlight ranges), the older-history cursor and the expired-media re-upload machine. No I/O:
//! the gateway, the device store and the apps call these.

pub mod history;
pub mod media_retry;
pub mod privacy;
pub mod profile;
pub mod search;
pub mod status;
