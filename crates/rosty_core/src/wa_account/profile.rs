//! My own WhatsApp profile: the limits of the name and about text and of a picture.
//!
//! WhatsApp's apps cap the name at 25 and the about at 139 characters (as remembered; the library checks only that
//! the name is not empty, `whatsapp-rust` `features/profile.rs` `set_push_name`).

use serde::Serialize;

/// The longest name, in characters.
pub const MAX_NAME_CHARS: usize = 25;
/// The longest about text, in characters.
pub const MAX_ABOUT_CHARS: usize = 139;
/// The largest picture (a 640 px JPEG made on the phone).
pub const MAX_PICTURE_BYTES: usize = 1024 * 1024;

/// Why a profile change is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileError {
    #[error("the name is empty")]
    EmptyName,
    #[error("the name is longer than 25 characters")]
    NameTooLong,
    #[error("the about text is longer than 139 characters")]
    AboutTooLong,
    #[error("the picture is empty or larger than 1 MiB")]
    BadPicture,
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A name, trimmed and on one line.
pub fn check_name(name: &str) -> Result<String, ProfileError> {
    let name = one_line(name);
    if name.is_empty() {
        return Err(ProfileError::EmptyName);
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(ProfileError::NameTooLong);
    }
    Ok(name)
}

/// An about text, trimmed (an empty one is allowed: it clears the about).
pub fn check_about(about: &str) -> Result<String, ProfileError> {
    let about = about.trim().to_owned();
    if about.chars().count() > MAX_ABOUT_CHARS {
        return Err(ProfileError::AboutTooLong);
    }
    Ok(about)
}

/// A picture's size.
pub fn check_picture(len: usize) -> Result<(), ProfileError> {
    if len == 0 || len > MAX_PICTURE_BYTES {
        return Err(ProfileError::BadPicture);
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn names_are_one_line_and_bounded() {
        assert_eq!(
            check_name("  Ayşe \n Yılmaz ").as_deref(),
            Ok("Ayşe Yılmaz")
        );
        assert_eq!(check_name(" \t"), Err(ProfileError::EmptyName));
        assert!(check_name(&"ğ".repeat(25)).is_ok());
        assert_eq!(check_name(&"ğ".repeat(26)), Err(ProfileError::NameTooLong));
    }

    #[test]
    fn about_may_be_empty_but_not_long() {
        assert_eq!(check_about("  ").as_deref(), Ok(""));
        assert!(check_about(&"ü".repeat(139)).is_ok());
        assert_eq!(
            check_about(&"ü".repeat(140)),
            Err(ProfileError::AboutTooLong)
        );
    }

    #[test]
    fn pictures_are_bounded() {
        assert_eq!(check_picture(0), Err(ProfileError::BadPicture));
        assert!(check_picture(MAX_PICTURE_BYTES).is_ok());
        assert_eq!(
            check_picture(MAX_PICTURE_BYTES + 1),
            Err(ProfileError::BadPicture)
        );
    }
}
