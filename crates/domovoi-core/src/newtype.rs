//! Shared plumbing for validated string newtypes and the byte classes their grammars use.
//!
//! Every validated string type in the crate is a `String` checked once at parse time. The
//! [`string_newtype!`] macro writes the struct and its conversions around one validator, so
//! serialising borrows the text and deserialising moves the decoded `String` in instead of
//! copying it.

/// Whether every byte of `text` is an ASCII lowercase letter, an ASCII digit or one of `extra`.
///
/// Non-ASCII text never passes, so this is the same as checking each `char`.
pub(crate) fn lower_alnum_or(text: &str, extra: &[u8]) -> bool {
    text.bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || extra.contains(&b))
}

/// Whether every byte of `text` matches `[a-z0-9_]`.
pub(crate) fn is_snake(text: &str) -> bool {
    lower_alnum_or(text, b"_")
}

/// Defines a validated string newtype around a validator `Fn(&str) -> Result<(), ValidationError>`.
///
/// The type gets `parse`, `as_str`, `Display`, `FromStr`, `TryFrom<String>` (which validates
/// the borrowed text and then moves it in), `From<Self> for String`, and serde impls that
/// write the text as a plain string and read it back through `TryFrom<String>`.
macro_rules! string_newtype {
    ($(#[$meta:meta])* $name:ident, check = $check:expr $(,)?) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            /// Validates `input` and copies it into a new value.
            pub fn parse(input: &str) -> Result<Self, $crate::error::ValidationError> {
                ($check)(input)?;
                Ok(Self(input.to_owned()))
            }

            /// The validated text as a string slice.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl std::str::FromStr for $name {
            type Err = $crate::error::ValidationError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Self::parse(s)
            }
        }

        impl TryFrom<String> for $name {
            type Error = $crate::error::ValidationError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                ($check)(value.as_str())?;
                Ok(Self(value))
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(&self.0)
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = <String as serde::Deserialize>::deserialize(deserializer)?;
                Self::try_from(text).map_err(serde::de::Error::custom)
            }
        }
    };
}

pub(crate) use string_newtype;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ValidationError;

    string_newtype!(
        /// A test type that accepts only snake text.
        Snake,
        check = |input: &str| {
            if is_snake(input) {
                Ok(())
            } else {
                Err(ValidationError::new(
                    "snake",
                    "may contain only a-z, 0-9 and underscore",
                ))
            }
        }
    );

    #[test]
    fn a_string_newtype_serialises_as_a_plain_string_and_rejects_bad_text_on_read() {
        let value = Snake::parse("disk_free").unwrap();
        assert_eq!(serde_json::to_string(&value).unwrap(), "\"disk_free\"");
        let back: Snake = serde_json::from_str("\"disk_free\"").unwrap();
        assert_eq!(back, value);
        let err = serde_json::from_str::<Snake>("\"Disk\"").unwrap_err();
        assert!(
            err.to_string()
                .starts_with("invalid snake: may contain only a-z, 0-9 and underscore"),
            "{err}"
        );
        assert!(Snake::try_from("Disk".to_owned()).is_err());
        assert_eq!("ok".parse::<Snake>().unwrap().as_str(), "ok");
    }

    #[test]
    fn charset_helpers_accept_only_the_named_bytes() {
        assert!(is_snake("a_1"));
        assert!(!is_snake("a-1"));
        assert!(!is_snake("é"));
        assert!(lower_alnum_or("a-1.b", b"-."));
        assert!(!lower_alnum_or("A", b"-"));
        assert!(lower_alnum_or("", b""));
    }
}
