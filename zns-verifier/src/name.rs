//! Name input normalization (client side; the protocol compares bytes).
//!
//! Per the ZNS name-validation rules a name is `[a-z0-9]{1,63}`. Clients trim,
//! lowercase, and strip one `.zcash` or `.zec` suffix before lookup.

use thiserror::Error;

/// Longest name the mint accepts.
pub const MAX_NAME_LEN: usize = 63;

/// Why an input is not a ZNS name.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum NameError {
    /// Empty after trimming and suffix removal.
    #[error("empty name")]
    Empty,
    /// Longer than [`MAX_NAME_LEN`].
    #[error("name longer than {MAX_NAME_LEN} characters")]
    TooLong,
    /// Contains a character outside `[a-z0-9]`.
    #[error("name may contain only a-z and 0-9 (found {0:?})")]
    BadChar(char),
}

/// Normalizes user input (`" Alice.ZEC "`) to the registry form (`"alice"`).
pub fn normalize(input: &str) -> Result<String, NameError> {
    let lower = input.trim().to_ascii_lowercase();
    let bare = lower
        .strip_suffix(".zcash")
        .or_else(|| lower.strip_suffix(".zec"))
        .unwrap_or(&lower);
    if bare.is_empty() {
        return Err(NameError::Empty);
    }
    if bare.len() > MAX_NAME_LEN {
        return Err(NameError::TooLong);
    }
    if let Some(c) = bare
        .chars()
        .find(|c| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
    {
        return Err(NameError::BadChar(c));
    }
    Ok(bare.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_one_suffix_and_lowercases() {
        assert_eq!(normalize(" Alice.ZEC ").unwrap(), "alice");
        assert_eq!(normalize("alice.zcash").unwrap(), "alice");
        assert_eq!(normalize("alice").unwrap(), "alice");
    }

    #[test]
    fn rejects_invalid_names() {
        assert_eq!(normalize(".zec"), Err(NameError::Empty));
        assert_eq!(normalize("al-ice"), Err(NameError::BadChar('-')));
        assert_eq!(normalize("alice.zec.zec"), Err(NameError::BadChar('.')));
        assert_eq!(normalize("álice"), Err(NameError::BadChar('á')));
        assert_eq!(normalize(&"a".repeat(64)), Err(NameError::TooLong));
        assert!(normalize(&"a".repeat(63)).is_ok());
    }
}
