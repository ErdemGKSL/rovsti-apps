//! Media messages: uploaded files to WhatsApp message protobufs, and stored
//! protobufs back to something `client.download` accepts. Pure.

use rosty_wa_proto::MediaKind;
use whatsapp_rust::prelude::*;
use whatsapp_rust::upload::UploadResponse;
use whatsapp_rust::wacore::download::{Downloadable, MediaType};
use whatsapp_rust::waproto::buffa::Message as _;

use crate::driver::DriverError;

/// The CDN encryption class of `kind`.
pub fn media_type(kind: MediaKind) -> MediaType {
    match kind {
        MediaKind::Image => MediaType::Image,
        MediaKind::Video => MediaType::Video,
        MediaKind::Audio => MediaType::Audio,
        MediaKind::Document => MediaType::Document,
        MediaKind::Sticker => MediaType::Sticker,
    }
}

/// What `client.upload` returned, as a plain struct (the library's own type
/// cannot be built outside it, which would make the mapping untestable).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Uploaded {
    pub url: String,
    pub direct_path: String,
    pub media_key: [u8; 32],
    pub file_enc_sha256: [u8; 32],
    pub file_sha256: [u8; 32],
    pub file_length: u64,
    pub media_key_timestamp: i64,
    pub streaming_sidecar: Option<Vec<u8>>,
}

impl From<UploadResponse> for Uploaded {
    fn from(r: UploadResponse) -> Self {
        Self {
            url: r.url,
            direct_path: r.direct_path,
            media_key: r.media_key,
            file_enc_sha256: r.file_enc_sha256,
            file_sha256: r.file_sha256,
            file_length: r.file_length,
            media_key_timestamp: r.media_key_timestamp,
            streaming_sidecar: r.streaming_sidecar,
        }
    }
}

/// Voice notes are Opus in Ogg; WhatsApp shows them as push-to-talk.
fn is_voice_note(mime: &str) -> bool {
    let mime = mime.to_ascii_lowercase();
    mime.contains("opus") || mime.starts_with("audio/ogg")
}

/// Optional details of an outgoing media message.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Details<'a> {
    /// Shown for documents (WhatsApp shows "Untitled" without it).
    pub file_name: Option<&'a str>,
    /// Duration of audio and video.
    pub seconds: Option<u32>,
    /// Mark audio as a voice note whatever its MIME type.
    pub voice_note: bool,
    /// JPEG preview of a photo, video or document.
    pub thumbnail: Option<&'a [u8]>,
    /// Pixel size of a photo, video or sticker.
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Waveform of an audio message (64 samples, 0..=100).
    pub waveform: Option<&'a [u8]>,
    /// A video that plays as a GIF, or an animated sticker.
    pub animated: bool,
    /// View once: photo, video or audio.
    pub view_once: bool,
}

/// The message that sends `up` to a chat.
pub fn build_message(
    kind: MediaKind,
    up: &Uploaded,
    mime: &str,
    caption: Option<&str>,
) -> wa::Message {
    build_message_with(kind, up, mime, caption, &Details::default())
}

/// [`build_message`] with file name, duration, voice-note flag, preview,
/// pixel size, waveform, GIF flag and the inline view-once flag. Nothing is
/// set that `details` does not carry, and a detail that the kind has no
/// field for is left out. A view-once message also needs
/// [`wrap_view_once`], after the reply context is set.
pub fn build_message_with(
    kind: MediaKind,
    up: &Uploaded,
    mime: &str,
    caption: Option<&str>,
    details: &Details<'_>,
) -> wa::Message {
    let mut message = build_plain(kind, up, mime, caption);
    let thumbnail = || {
        details
            .thumbnail
            .filter(|t| !t.is_empty())
            .map(<[u8]>::to_vec)
    };
    let view_once = details.view_once.then_some(true);
    if let Some(m) = message.image_message.as_option_mut() {
        m.jpeg_thumbnail = thumbnail();
        m.width = details.width;
        m.height = details.height;
        m.view_once = view_once;
    }
    if let Some(m) = message.audio_message.as_option_mut() {
        m.seconds = details.seconds;
        if details.voice_note {
            m.ptt = Some(true);
        }
        m.waveform = details
            .waveform
            .filter(|w| !w.is_empty())
            .map(<[u8]>::to_vec);
        m.view_once = view_once;
    }
    if let Some(m) = message.video_message.as_option_mut() {
        m.seconds = details.seconds;
        m.jpeg_thumbnail = thumbnail();
        m.width = details.width;
        m.height = details.height;
        m.gif_playback = details.animated.then_some(true);
        m.view_once = view_once;
    }
    if let Some(m) = message.sticker_message.as_option_mut() {
        m.width = details.width;
        m.height = details.height;
        m.is_animated = details.animated.then_some(true);
    }
    if let Some(m) = message.document_message.as_option_mut() {
        m.jpeg_thumbnail = thumbnail();
        let name = details
            .file_name
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_owned);
        m.title = name.clone();
        m.file_name = name;
    }
    message
}

/// Puts a view-once media message in the wrapper WhatsApp clients send it
/// in (`viewOnceMessage`). The media message inside keeps its own
/// `view_once` flag; the library marks the stanza from either
/// (`MessageExt::is_view_once`).
pub fn wrap_view_once(message: wa::Message) -> wa::Message {
    wa::Message {
        view_once_message: MessageField::some(wa::message::FutureProofMessage {
            message: MessageField::some(message),
        }),
        ..Default::default()
    }
}

fn build_plain(kind: MediaKind, up: &Uploaded, mime: &str, caption: Option<&str>) -> wa::Message {
    let url = Some(up.url.clone());
    let mimetype = Some(mime.to_owned());
    let file_sha256 = Some(up.file_sha256.to_vec());
    let file_enc_sha256 = Some(up.file_enc_sha256.to_vec());
    let media_key = Some(up.media_key.to_vec());
    let direct_path = Some(up.direct_path.clone());
    let file_length = Some(up.file_length);
    let media_key_timestamp = Some(up.media_key_timestamp);
    let caption = caption.filter(|c| !c.is_empty()).map(str::to_owned);

    let mut message = wa::Message::default();
    match kind {
        MediaKind::Image => {
            message.image_message = MessageField::some(wa::message::ImageMessage {
                url,
                mimetype,
                caption,
                file_sha256,
                file_length,
                media_key,
                file_enc_sha256,
                direct_path,
                media_key_timestamp,
                ..Default::default()
            });
        }
        MediaKind::Video => {
            message.video_message = MessageField::some(wa::message::VideoMessage {
                url,
                mimetype,
                caption,
                file_sha256,
                file_length,
                media_key,
                file_enc_sha256,
                direct_path,
                media_key_timestamp,
                streaming_sidecar: up.streaming_sidecar.clone(),
                ..Default::default()
            });
        }
        MediaKind::Audio => {
            message.audio_message = MessageField::some(wa::message::AudioMessage {
                url,
                mimetype: mimetype.clone(),
                file_sha256,
                file_length,
                media_key,
                file_enc_sha256,
                direct_path,
                media_key_timestamp,
                streaming_sidecar: up.streaming_sidecar.clone(),
                ptt: Some(is_voice_note(mime)),
                ..Default::default()
            });
        }
        MediaKind::Document => {
            message.document_message = MessageField::some(wa::message::DocumentMessage {
                url,
                mimetype,
                caption,
                file_sha256,
                file_length,
                media_key,
                file_enc_sha256,
                direct_path,
                media_key_timestamp,
                ..Default::default()
            });
        }
        MediaKind::Sticker => {
            message.sticker_message = MessageField::some(wa::message::StickerMessage {
                url,
                mimetype,
                file_sha256,
                file_length,
                media_key,
                file_enc_sha256,
                direct_path,
                media_key_timestamp,
                ..Default::default()
            });
        }
    }
    message
}

/// The media sub-message of a stored message, as `client.download` takes it.
#[derive(Clone, Copy, Debug)]
pub enum MediaRef<'a> {
    Image(&'a wa::message::ImageMessage),
    Video(&'a wa::message::VideoMessage),
    Audio(&'a wa::message::AudioMessage),
    Document(&'a wa::message::DocumentMessage),
    Sticker(&'a wa::message::StickerMessage),
}

impl MediaRef<'_> {
    pub fn kind(&self) -> MediaKind {
        match self {
            Self::Image(_) => MediaKind::Image,
            Self::Video(_) => MediaKind::Video,
            Self::Audio(_) => MediaKind::Audio,
            Self::Document(_) => MediaKind::Document,
            Self::Sticker(_) => MediaKind::Sticker,
        }
    }

    pub fn downloadable(&self) -> &dyn Downloadable {
        match self {
            Self::Image(m) => *m,
            Self::Video(m) => *m,
            Self::Audio(m) => *m,
            Self::Document(m) => *m,
            Self::Sticker(m) => *m,
        }
    }
}

/// Finds the media in `message` (looking through ephemeral / view-once /
/// device-sent wrappers).
pub fn media_of(message: &wa::Message) -> Option<MediaRef<'_>> {
    let base = message.get_base_message();
    if let Some(m) = base.image_message.as_option() {
        return Some(MediaRef::Image(m));
    }
    if let Some(m) = base.video_message.as_option() {
        return Some(MediaRef::Video(m));
    }
    if let Some(m) = base.audio_message.as_option() {
        return Some(MediaRef::Audio(m));
    }
    if let Some(m) = base.document_message.as_option() {
        return Some(MediaRef::Document(m));
    }
    base.sticker_message.as_option().map(MediaRef::Sticker)
}

/// The media key of the media in `message` (E6-WA R7: a re-upload request is encrypted with it).
pub fn media_key(message: &wa::Message) -> Option<Vec<u8>> {
    let key = match media_of(message)? {
        MediaRef::Image(m) => m.media_key.clone(),
        MediaRef::Video(m) => m.media_key.clone(),
        MediaRef::Audio(m) => m.media_key.clone(),
        MediaRef::Document(m) => m.media_key.clone(),
        MediaRef::Sticker(m) => m.media_key.clone(),
    };
    key.filter(|k| !k.is_empty())
}

/// The message inside the ephemeral, view-once and device-sent wrappers, to change.
fn base_mut(message: &mut wa::Message) -> &mut wa::Message {
    if message
        .ephemeral_message
        .as_option()
        .is_some_and(|w| w.message.as_option().is_some())
    {
        return base_mut(
            message
                .ephemeral_message
                .get_or_insert_default()
                .message
                .get_or_insert_default(),
        );
    }
    if message
        .view_once_message
        .as_option()
        .is_some_and(|w| w.message.as_option().is_some())
    {
        return base_mut(
            message
                .view_once_message
                .get_or_insert_default()
                .message
                .get_or_insert_default(),
        );
    }
    if message
        .view_once_message_v2
        .as_option()
        .is_some_and(|w| w.message.as_option().is_some())
    {
        return base_mut(
            message
                .view_once_message_v2
                .get_or_insert_default()
                .message
                .get_or_insert_default(),
        );
    }
    if message
        .device_sent_message
        .as_option()
        .is_some_and(|w| w.message.as_option().is_some())
    {
        return base_mut(
            message
                .device_sent_message
                .get_or_insert_default()
                .message
                .get_or_insert_default(),
        );
    }
    message
}

/// Points the media in `message` at `direct_path` (a re-upload's answer) and drops its old URL, so the next
/// download derives the URL from the new path. False when the message has no media.
pub fn set_direct_path(message: &mut wa::Message, direct_path: &str) -> bool {
    let base = base_mut(message);
    macro_rules! point {
        ($field:ident) => {
            if let Some(m) = base.$field.as_option_mut() {
                m.direct_path = Some(direct_path.to_owned());
                m.url = None;
                return true;
            }
        };
    }
    point!(image_message);
    point!(video_message);
    point!(audio_message);
    point!(document_message);
    point!(sticker_message);
    false
}

/// Decodes a stored protobuf (`raw_proto` column).
pub fn decode(raw: &[u8]) -> Result<wa::Message, DriverError> {
    wa::Message::decode_from_slice(raw)
        .map_err(|e| DriverError::Failed(format!("stored message is unreadable: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uploaded() -> Uploaded {
        Uploaded {
            url: "https://mmg.whatsapp.net/o1/v/t62/abc".into(),
            direct_path: "/o1/v/t62/abc".into(),
            media_key: [1; 32],
            file_enc_sha256: [2; 32],
            file_sha256: [3; 32],
            file_length: 4096,
            media_key_timestamp: 1_700_000_000,
            streaming_sidecar: Some(vec![9, 9]),
        }
    }

    #[test]
    fn upload_response_maps_to_an_image_message() {
        let msg = build_message(MediaKind::Image, &uploaded(), "image/jpeg", Some("kedi"));
        let m = msg.image_message.as_option().unwrap();
        assert_eq!(
            m.url.as_deref(),
            Some("https://mmg.whatsapp.net/o1/v/t62/abc")
        );
        assert_eq!(m.direct_path.as_deref(), Some("/o1/v/t62/abc"));
        assert_eq!(m.mimetype.as_deref(), Some("image/jpeg"));
        assert_eq!(m.caption.as_deref(), Some("kedi"));
        assert_eq!(m.media_key.as_deref(), Some(&[1u8; 32][..]));
        assert_eq!(m.file_enc_sha256.as_deref(), Some(&[2u8; 32][..]));
        assert_eq!(m.file_sha256.as_deref(), Some(&[3u8; 32][..]));
        assert_eq!(m.file_length, Some(4096));
        assert_eq!(m.media_key_timestamp, Some(1_700_000_000));
        // Nothing else is set on the envelope.
        assert!(msg.video_message.as_option().is_none());
        assert!(msg.conversation.is_none());
    }

    #[test]
    fn empty_captions_are_dropped() {
        let msg = build_message(MediaKind::Image, &uploaded(), "image/png", Some(""));
        assert_eq!(msg.image_message.as_option().unwrap().caption, None);
    }

    #[test]
    fn audio_and_video_carry_the_streaming_sidecar() {
        let video = build_message(MediaKind::Video, &uploaded(), "video/mp4", None);
        assert_eq!(
            video.video_message.as_option().unwrap().streaming_sidecar,
            Some(vec![9, 9])
        );
        let voice = build_message(
            MediaKind::Audio,
            &uploaded(),
            "audio/ogg; codecs=opus",
            None,
        );
        let a = voice.audio_message.as_option().unwrap();
        assert_eq!(a.streaming_sidecar, Some(vec![9, 9]));
        assert_eq!(a.ptt, Some(true));
        let song = build_message(MediaKind::Audio, &uploaded(), "audio/mpeg", None);
        assert_eq!(song.audio_message.as_option().unwrap().ptt, Some(false));
    }

    #[test]
    fn details_name_documents_and_time_audio() {
        let details = Details {
            file_name: Some(" report.pdf "),
            seconds: Some(12),
            voice_note: true,
            ..Default::default()
        };
        let doc = build_message_with(
            MediaKind::Document,
            &uploaded(),
            "application/pdf",
            None,
            &details,
        );
        let d = doc.document_message.as_option().unwrap();
        assert_eq!(d.file_name.as_deref(), Some("report.pdf"));
        assert_eq!(d.title.as_deref(), Some("report.pdf"));
        let voice = build_message_with(MediaKind::Audio, &uploaded(), "audio/mp4", None, &details);
        let a = voice.audio_message.as_option().unwrap();
        assert_eq!((a.seconds, a.ptt), (Some(12), Some(true)));
        let video = build_message_with(MediaKind::Video, &uploaded(), "video/mp4", None, &details);
        assert_eq!(video.video_message.as_option().unwrap().seconds, Some(12));
    }

    const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 1];

    fn rich() -> Details<'static> {
        Details {
            file_name: Some("a.pdf"),
            seconds: Some(5),
            voice_note: true,
            thumbnail: Some(JPEG),
            width: Some(640),
            height: Some(480),
            waveform: Some(&[42; 64]),
            animated: true,
            view_once: true,
        }
    }

    #[test]
    fn details_reach_the_fields_each_kind_has() {
        let up = uploaded();
        let image = build_message_with(MediaKind::Image, &up, "image/jpeg", None, &rich());
        let m = image.image_message.as_option().unwrap();
        assert_eq!(m.jpeg_thumbnail.as_deref(), Some(JPEG));
        assert_eq!((m.width, m.height), (Some(640), Some(480)));
        assert_eq!(m.view_once, Some(true));

        let video = build_message_with(MediaKind::Video, &up, "video/mp4", None, &rich());
        let m = video.video_message.as_option().unwrap();
        assert_eq!(m.jpeg_thumbnail.as_deref(), Some(JPEG));
        assert_eq!((m.width, m.height), (Some(640), Some(480)));
        assert_eq!((m.seconds, m.gif_playback), (Some(5), Some(true)));
        assert_eq!(m.view_once, Some(true));

        let voice = build_message_with(MediaKind::Audio, &up, "audio/ogg", None, &rich());
        let m = voice.audio_message.as_option().unwrap();
        assert_eq!(m.waveform.as_deref(), Some(&[42u8; 64][..]));
        assert_eq!((m.seconds, m.ptt), (Some(5), Some(true)));
        assert_eq!(m.view_once, Some(true));

        let doc = build_message_with(MediaKind::Document, &up, "application/pdf", None, &rich());
        let m = doc.document_message.as_option().unwrap();
        assert_eq!(m.jpeg_thumbnail.as_deref(), Some(JPEG));
        assert_eq!(m.file_name.as_deref(), Some("a.pdf"));

        let sticker = build_message_with(MediaKind::Sticker, &up, "image/webp", None, &rich());
        let m = sticker.sticker_message.as_option().unwrap();
        assert_eq!((m.width, m.height), (Some(640), Some(480)));
        assert_eq!(m.is_animated, Some(true));
    }

    #[test]
    fn nothing_is_made_up_without_details() {
        let up = uploaded();
        let image = build_message(MediaKind::Image, &up, "image/jpeg", None);
        let m = image.image_message.as_option().unwrap();
        assert_eq!(m.jpeg_thumbnail, None);
        assert_eq!((m.width, m.height, m.view_once), (None, None, None));
        let video = build_message(MediaKind::Video, &up, "video/mp4", None);
        let m = video.video_message.as_option().unwrap();
        assert_eq!((m.jpeg_thumbnail.clone(), m.gif_playback), (None, None));
        assert_eq!((m.width, m.height, m.view_once), (None, None, None));
        let voice = build_message(MediaKind::Audio, &up, "audio/ogg", None);
        let m = voice.audio_message.as_option().unwrap();
        assert_eq!((m.waveform.clone(), m.view_once), (None, None));
        let sticker = build_message(MediaKind::Sticker, &up, "image/webp", None);
        assert_eq!(
            sticker.sticker_message.as_option().unwrap().is_animated,
            None
        );
        // An empty preview or waveform is no preview or waveform.
        let empty = Details {
            thumbnail: Some(&[]),
            waveform: Some(&[]),
            ..Default::default()
        };
        let image = build_message_with(MediaKind::Image, &up, "image/jpeg", None, &empty);
        assert_eq!(
            image.image_message.as_option().unwrap().jpeg_thumbnail,
            None
        );
        let voice = build_message_with(MediaKind::Audio, &up, "audio/ogg", None, &empty);
        assert_eq!(voice.audio_message.as_option().unwrap().waveform, None);
    }

    #[test]
    fn view_once_wrapper_is_seen_by_the_library_and_keeps_the_media() {
        let up = uploaded();
        let plain = build_message(MediaKind::Image, &up, "image/jpeg", None);
        assert!(!plain.is_view_once());
        let inner = build_message_with(MediaKind::Image, &up, "image/jpeg", None, &rich());
        assert!(inner.is_view_once());
        let wrapped = wrap_view_once(inner);
        assert!(wrapped.is_view_once());
        assert!(wrapped.image_message.as_option().is_none());
        let decoded = decode(&wrapped.encode_to_vec()).unwrap();
        let media = media_of(&decoded).expect("media under the wrapper");
        assert_eq!(media.kind(), MediaKind::Image);
        assert_eq!(media.downloadable().direct_path(), Some("/o1/v/t62/abc"));
    }

    #[test]
    fn every_kind_round_trips_to_its_downloadable() {
        for kind in [
            MediaKind::Image,
            MediaKind::Video,
            MediaKind::Audio,
            MediaKind::Document,
            MediaKind::Sticker,
        ] {
            let msg = build_message(kind, &uploaded(), "x/y", None);
            let decoded = decode(&msg.encode_to_vec()).unwrap();
            let media = media_of(&decoded).expect("media found");
            assert_eq!(media.kind(), kind);
            let d = media.downloadable();
            assert_eq!(d.direct_path(), Some("/o1/v/t62/abc"));
            assert_eq!(d.media_key(), Some(&[1u8; 32][..]));
            assert_eq!(d.app_info(), media_type(kind));
        }
    }

    #[test]
    fn text_messages_have_no_media_and_garbage_does_not_decode() {
        let text = wa::Message {
            conversation: Some("hi".into()),
            ..Default::default()
        };
        assert!(media_of(&text).is_none());
        assert!(decode(&[0xff, 0xff, 0xff]).is_err());
    }
}
