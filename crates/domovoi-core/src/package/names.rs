//! Grammar-checked package name, version and signing key id.

use sha2::{Digest as _, Sha256};

use crate::error::ValidationError;
use crate::newtype::{lower_alnum_or, string_newtype};

string_newtype!(
    /// A package name: `^[a-z][a-z0-9]*(-[a-z0-9]+)*$`, 2 to 48 characters.
    PackageName,
    check = check_package_name
);
string_newtype!(
    /// A package version: `MAJOR.MINOR.PATCH` without leading zeros, optionally followed by
    /// `-` and dot-separated `[0-9a-z]+` pre-release parts; at most 32 characters, no `+`.
    /// Compared as exact text; this type does not order versions.
    PackageVersion,
    check = check_package_version
);
string_newtype!(
    /// The id of a signing key: 16 lowercase hex characters, the start of the SHA-256 of the
    /// key's 32 public bytes.
    KeyId,
    check = check_key_id
);

/// Checks `input` is a package name.
fn check_package_name(input: &str) -> Result<(), ValidationError> {
    let bad = |reason: &str| ValidationError::new("package name", reason);
    if !(2..=48).contains(&input.len()) {
        return Err(bad("must be 2 to 48 characters"));
    }
    if !input.as_bytes()[0].is_ascii_lowercase() {
        return Err(bad("must start with a lowercase letter"));
    }
    if !lower_alnum_or(input, b"-") {
        return Err(bad("may contain only a-z, 0-9 and hyphen"));
    }
    if input.ends_with('-') || input.contains("--") {
        return Err(bad("hyphens must separate non-empty parts"));
    }
    Ok(())
}

/// Checks `input` is a package version.
fn check_package_version(input: &str) -> Result<(), ValidationError> {
    let bad = |reason: &str| ValidationError::new("package version", reason);
    if input.is_empty() || input.len() > 32 {
        return Err(bad("must be 1 to 32 characters"));
    }
    let (core, pre) = match input.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (input, None),
    };
    let numbers: Vec<&str> = core.split('.').collect();
    if numbers.len() != 3 {
        return Err(bad("must be MAJOR.MINOR.PATCH"));
    }
    for number in numbers {
        let digits = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
        if !digits || (number.len() > 1 && number.starts_with('0')) {
            return Err(bad("numbers must be digits without leading zeros"));
        }
    }
    if let Some(pre) = pre {
        let ok = pre
            .split('.')
            .all(|part| !part.is_empty() && lower_alnum_or(part, b""));
        if !ok {
            return Err(bad("pre-release parts must be [0-9a-z]+ separated by dots"));
        }
    }
    Ok(())
}

/// Checks `input` is a key id.
fn check_key_id(input: &str) -> Result<(), ValidationError> {
    let ok = input.len() == 16
        && input
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if !ok {
        return Err(ValidationError::new(
            "key id",
            "must be 16 lowercase hex characters",
        ));
    }
    Ok(())
}

impl KeyId {
    /// The first 16 hex characters of the SHA-256 of the 32 raw public-key bytes.
    #[must_use]
    pub fn of_public_key(public_key: &[u8; 32]) -> KeyId {
        let digest = Sha256::digest(public_key);
        KeyId(hex::encode(&digest[..8]))
    }
}
