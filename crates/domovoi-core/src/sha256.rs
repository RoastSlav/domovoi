//! A macro for SHA-256 newtypes that display and serialize as lowercase hex.

/// Defines a `Copy` newtype over `[u8; 32]` with hex `Display`, `FromStr`, `Debug` and serde.
///
/// The plain form adds a crate-private `digest(&[u8])`; the `@parts` form leaves it out, for
/// a type its own module builds with [`digest_parts`].
macro_rules! sha256_newtype {
    ($(#[$meta:meta])* $name:ident) => {
        $crate::sha256::sha256_newtype!(@parts $(#[$meta])* $name);

        impl $name {
            /// Hashes `input` with SHA-256.
            #[must_use]
            pub(crate) fn digest(input: &[u8]) -> Self {
                use sha2::Digest as _;
                Self(sha2::Sha256::digest(input).into())
            }
        }
    };
    (@parts $(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name([u8; 32]);

        impl $name {
            /// The raw 32 bytes of the hash.
            #[must_use]
            pub fn as_bytes(&self) -> &[u8; 32] {
                &self.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str($crate::sha256::Hex64::of(&self.0).as_str())
            }
        }

        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}({self})", stringify!($name))
            }
        }

        impl std::str::FromStr for $name {
            type Err = hex::FromHexError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                let mut bytes = [0u8; 32];
                hex::decode_to_slice(s, &mut bytes)?;
                Ok(Self(bytes))
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str($crate::sha256::Hex64::of(&self.0).as_str())
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = String::deserialize(deserializer)?;
                text.parse().map_err(serde::de::Error::custom)
            }
        }
    };
}

pub(crate) use sha256_newtype;

sha256_newtype!(
    /// SHA-256 over the raw bytes of a skill's resolved entry executable.
    ///
    /// Not a manifest hash and not a plan hash: it says which file bytes the agent will run.
    /// Never produced from text that has been normalized, re-encoded or line-ending converted.
    ScriptDigest
);

impl ScriptDigest {
    /// Hashes exactly `bytes`, byte for byte, with no normalization of any kind.
    #[must_use]
    pub fn of_bytes(bytes: &[u8]) -> Self {
        Self::digest(bytes)
    }
}

/// SHA-256 of the concatenation of `parts`, fed to the hasher one by one instead of joined.
pub(crate) fn digest_parts(parts: &[&[u8]]) -> [u8; 32] {
    use sha2::Digest as _;
    let mut hasher = sha2::Sha256::new();
    for part in parts {
        hasher.update(part);
    }
    hasher.finalize().into()
}

/// 32 bytes written as 64 lowercase hex characters on the stack.
pub(crate) struct Hex64([u8; 64]);

impl Hex64 {
    /// Encodes `bytes`.
    pub(crate) fn of(bytes: &[u8; 32]) -> Self {
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        let mut out = [0u8; 64];
        let (pairs, _) = out.as_chunks_mut::<2>();
        for (pair, byte) in pairs.iter_mut().zip(bytes) {
            *pair = [
                DIGITS[usize::from(byte >> 4)],
                DIGITS[usize::from(byte & 0x0f)],
            ];
        }
        Self(out)
    }

    /// The hex text.
    pub(crate) fn as_str(&self) -> &str {
        // Every byte is an ASCII hex digit, so this never falls back.
        std::str::from_utf8(&self.0).unwrap_or_default()
    }
}

/// Serde helpers for raw 32-byte values written as lowercase hex.
pub(crate) mod hex32 {
    /// Writes `bytes` as lowercase hex.
    pub(crate) fn serialize<S: serde::Serializer>(
        bytes: &[u8; 32],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(super::Hex64::of(bytes).as_str())
    }

    /// Reads 32 bytes from a hex string.
    pub(crate) fn deserialize<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<[u8; 32], D::Error> {
        let text = <String as serde::Deserialize>::deserialize(deserializer)?;
        let mut bytes = [0u8; 32];
        hex::decode_to_slice(&text, &mut bytes).map_err(serde::de::Error::custom)?;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_display_and_serialize_as_the_same_lowercase_hex_as_before() {
        let samples: [[u8; 32]; 3] = [
            [0; 32],
            [0xff; 32],
            std::array::from_fn(|i| u8::try_from(i * 37 % 256).unwrap_or_default()),
        ];
        for bytes in samples {
            let digest = ScriptDigest(bytes);
            let hex = hex::encode(bytes);
            assert_eq!(digest.to_string(), hex);
            assert_eq!(Hex64::of(&bytes).as_str(), hex);
            assert_eq!(format!("{digest:?}"), format!("ScriptDigest({hex})"));
            assert_eq!(
                serde_json::to_string(&digest).unwrap(),
                format!("\"{hex}\"")
            );
            let mut json = Vec::new();
            hex32::serialize(&bytes, &mut serde_json::Serializer::new(&mut json)).unwrap();
            assert_eq!(String::from_utf8(json).unwrap(), format!("\"{hex}\""));
        }
    }

    #[test]
    fn digest_parts_equals_the_digest_of_the_joined_bytes() {
        assert_eq!(
            ScriptDigest(digest_parts(&[b"ab", b"", b"cd"])),
            ScriptDigest::digest(b"abcd")
        );
    }
}
