//! Readers for the small untagged scalar enums: [`EvidenceValue`], [`FactValue`] and
//! [`ArgValue`].
//!
//! They read the value straight from the input instead of buffering it and trying each variant
//! in turn, and pick the same variant `#[serde(untagged)]` picked: text, then a whole number
//! that fits `i64`, then a float, then a flag, in each enum's declaration order. An input no
//! variant takes fails with the same message the derived reader gave.

use std::fmt;

use serde::Deserialize as _;
use serde::de::{self, Deserializer, EnumAccess, IgnoredAny, MapAccess, SeqAccess, Visitor};

use crate::digest::FactValue;
use crate::meta::ArgValue;
use crate::signal::EvidenceValue;

/// How one enum maps each scalar kind; `None` means no variant takes it.
trait Scalar: Sized {
    /// The enum's name, as the derived reader named it in errors.
    const NAME: &'static str;
    fn text(text: String) -> Option<Self>;
    fn signed(value: i64) -> Option<Self>;
    fn unsigned(value: u64) -> Option<Self>;
    fn float(value: f64) -> Option<Self>;
    fn flag(value: bool) -> Option<Self>;
}

impl Scalar for EvidenceValue {
    const NAME: &'static str = "EvidenceValue";
    fn text(text: String) -> Option<Self> {
        Some(Self::Text(text))
    }
    fn signed(value: i64) -> Option<Self> {
        Some(Self::Int(value))
    }
    fn unsigned(value: u64) -> Option<Self> {
        // Above `i64::MAX` the integer variant refuses it and the float variant takes it.
        Some(i64::try_from(value).map_or(Self::Float(value as f64), Self::Int))
    }
    fn float(value: f64) -> Option<Self> {
        Some(Self::Float(value))
    }
    fn flag(value: bool) -> Option<Self> {
        Some(Self::Bool(value))
    }
}

impl Scalar for FactValue {
    const NAME: &'static str = "FactValue";
    fn text(text: String) -> Option<Self> {
        Some(Self::Text(text))
    }
    fn signed(value: i64) -> Option<Self> {
        Some(Self::Number(value as f64))
    }
    fn unsigned(value: u64) -> Option<Self> {
        Some(Self::Number(value as f64))
    }
    fn float(value: f64) -> Option<Self> {
        Some(Self::Number(value))
    }
    fn flag(_: bool) -> Option<Self> {
        None
    }
}

impl Scalar for ArgValue {
    const NAME: &'static str = "ArgValue";
    fn text(text: String) -> Option<Self> {
        Some(Self::Text(text))
    }
    fn signed(value: i64) -> Option<Self> {
        Some(Self::Int(value))
    }
    fn unsigned(value: u64) -> Option<Self> {
        i64::try_from(value).ok().map(Self::Int)
    }
    fn float(_: f64) -> Option<Self> {
        None
    }
    fn flag(value: bool) -> Option<Self> {
        Some(Self::Flag(value))
    }
}

/// Reads one value and maps it, yielding `None` when no variant takes it.
///
/// A refused value is read to its end first and the error is raised only after the
/// deserializer returns, as the buffering untagged reader did, so the error carries the same
/// position.
struct ScalarVisitor<T>(std::marker::PhantomData<T>);

impl<'de, T: Scalar> Visitor<'de> for ScalarVisitor<T> {
    type Value = Option<T>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "untagged enum {}", T::NAME)
    }

    fn visit_bool<E: de::Error>(self, v: bool) -> Result<Option<T>, E> {
        Ok(T::flag(v))
    }

    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Option<T>, E> {
        Ok(T::signed(v))
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Option<T>, E> {
        Ok(T::unsigned(v))
    }

    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Option<T>, E> {
        Ok(T::float(v))
    }

    fn visit_char<E: de::Error>(self, v: char) -> Result<Option<T>, E> {
        Ok(T::text(v.to_string()))
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<Option<T>, E> {
        Ok(T::text(v.to_owned()))
    }

    fn visit_string<E: de::Error>(self, v: String) -> Result<Option<T>, E> {
        Ok(T::text(v))
    }

    fn visit_bytes<E: de::Error>(self, v: &[u8]) -> Result<Option<T>, E> {
        // Text accepted UTF-8 bytes; nothing else accepted bytes.
        Ok(std::str::from_utf8(v)
            .ok()
            .and_then(|text| T::text(text.to_owned())))
    }

    fn visit_none<E: de::Error>(self) -> Result<Option<T>, E> {
        Ok(None)
    }

    fn visit_unit<E: de::Error>(self) -> Result<Option<T>, E> {
        Ok(None)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Option<T>, D::Error> {
        IgnoredAny::deserialize(deserializer)?;
        Ok(None)
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> Result<Option<T>, D::Error> {
        IgnoredAny::deserialize(deserializer)?;
        Ok(None)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Option<T>, A::Error> {
        while seq.next_element::<IgnoredAny>()?.is_some() {}
        Ok(None)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Option<T>, A::Error> {
        while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
        Ok(None)
    }

    fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<Option<T>, A::Error> {
        IgnoredAny.visit_enum(data)?;
        Ok(None)
    }
}

fn read<'de, T: Scalar, D: Deserializer<'de>>(deserializer: D) -> Result<T, D::Error> {
    deserializer
        .deserialize_any(ScalarVisitor(std::marker::PhantomData))?
        .ok_or_else(|| {
            de::Error::custom(format_args!(
                "data did not match any variant of untagged enum {}",
                T::NAME
            ))
        })
}

impl<'de> serde::Deserialize<'de> for EvidenceValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        read(deserializer)
    }
}

impl<'de> serde::Deserialize<'de> for FactValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        read(deserializer)
    }
}

impl<'de> serde::Deserialize<'de> for ArgValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        read(deserializer)
    }
}
