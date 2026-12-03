//! Validated identifiers a capability contract is named by.
//!
//! Every value is an opaque string checked at parse time: a contract id or category is
//! dot-separated lowercase words, a target name is free text an owner typed, and a target
//! identity is the canonical `<scheme>:<rest>` string permits and plan hashes bind to.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::newtype::{is_snake, lower_alnum_or, string_newtype};

use crate::error::ValidationError;
use crate::skill::SkillName;

/// The longest contract id, in bytes.
const MAX_CONTRACT_ID: usize = 80;
/// The longest contract category, in bytes.
const MAX_CATEGORY: usize = 64;
/// The longest fact id, in bytes.
const MAX_FACT_ID: usize = 64;
/// The most characters a target name may hold.
const MAX_TARGET_NAME: usize = 128;
/// The most characters the rest of a target identity may hold.
const MAX_IDENTITY_REST: usize = 300;
/// The longest target identity, scheme and separator included.
const MAX_IDENTITY: usize = 310;

string_newtype!(
    /// A capability contract's stable id, for example `container.list` or `skill.backup_db`.
    ///
    /// One or more `.`-separated segments each matching `[a-z][a-z0-9_]*`, at least two
    /// segments, at most 80 bytes. The id names a capability in the registry and in policy
    /// rules; it is never a model-facing tool name.
    ContractId,
    check = |input: &str| check_dotted(input, "contract id", MAX_CONTRACT_ID, 2)
);

string_newtype!(
    /// The coarse family a contract belongs to, for example `container.observe`.
    ///
    /// Same grammar as [`ContractId`], at most 64 bytes. Every category belongs to exactly
    /// one effect class, which the policy evaluator's specificity order depends on.
    ContractCategory,
    check = |input: &str| check_dotted(input, "contract category", MAX_CATEGORY, 2)
);

string_newtype!(
    /// The name of a fact the policy evaluator may require to be known before allowing a
    /// capability, for example `host.not_in_maintenance`.
    ///
    /// `[a-z][a-z0-9_.]*`, at most 64 bytes; dots are allowed and a single segment is fine.
    FactId,
    check = check_fact_id
);

string_newtype!(
    /// What an owner types in a policy rule to name a target, for example `plex`.
    ///
    /// Free text of 1 to 128 characters with no control characters and no leading or
    /// trailing whitespace. Matching is exact and case-sensitive.
    TargetName,
    check = check_target_name
);

string_newtype!(
    /// The canonical identity of a target, for example `container:2b0c.../plex-id`.
    ///
    /// The shape is `<scheme>:<rest>` where the scheme is `host`, `container`, `unit` or
    /// `ipnet` and the rest is 1 to 300 printable ASCII characters without spaces. Only the
    /// shape is checked here; the registry resolves names to identities.
    TargetIdentity,
    check = check_target_identity
);

impl ContractId {
    /// Builds an id from a literal the crate itself owns.
    ///
    /// Only the fixed built-in contract table uses this; every value from a provider or an
    /// owner goes through [`parse`](Self::parse).
    pub(crate) fn from_static(value: &'static str) -> Self {
        Self(value.to_owned())
    }

    /// The id of the skill family member `name`: `skill.<name>`.
    ///
    /// Cannot fail: a skill name already matches the segment grammar.
    #[must_use]
    pub fn skill(name: &SkillName) -> ContractId {
        Self(format!("skill.{}", name.as_str()))
    }

    /// The skill name when this id is a `skill.<name>` member.
    #[must_use]
    pub fn skill_name(&self) -> Option<SkillName> {
        self.0
            .strip_prefix("skill.")
            .and_then(|name| SkillName::parse(name).ok())
    }

    /// Whether this id belongs to the `skill.` family.
    #[must_use]
    pub fn is_skill(&self) -> bool {
        self.0.starts_with("skill.")
    }
}

impl ContractCategory {
    /// Builds a category from a literal the crate itself owns.
    ///
    /// Only the fixed built-in and skill tables use this; every value from a provider or
    /// an owner goes through [`parse`](Self::parse).
    pub(crate) fn from_static(value: &'static str) -> Self {
        Self(value.to_owned())
    }
}

/// Checks `input` is a fact id.
fn check_fact_id(input: &str) -> Result<(), ValidationError> {
    if input.is_empty() {
        return Err(ValidationError::new("fact id", "must not be empty"));
    }
    if input.len() > MAX_FACT_ID {
        return Err(ValidationError::new(
            "fact id",
            format!("must be at most {MAX_FACT_ID} characters"),
        ));
    }
    let bytes = input.as_bytes();
    if !bytes[0].is_ascii_lowercase() {
        return Err(ValidationError::new(
            "fact id",
            "must start with a lowercase letter",
        ));
    }
    if !lower_alnum_or(input, b"_.") {
        return Err(ValidationError::new(
            "fact id",
            "may contain only a-z, 0-9, underscore and dot",
        ));
    }
    Ok(())
}

/// Checks `input` is a target name.
fn check_target_name(input: &str) -> Result<(), ValidationError> {
    let mut chars = input.chars();
    let Some(first) = chars.next() else {
        return Err(ValidationError::new("target name", "must not be empty"));
    };
    if input.chars().count() > MAX_TARGET_NAME {
        return Err(ValidationError::new(
            "target name",
            format!("must be at most {MAX_TARGET_NAME} characters"),
        ));
    }
    if input.chars().any(char::is_control) {
        return Err(ValidationError::new(
            "target name",
            "must not contain control characters",
        ));
    }
    if first.is_whitespace() || chars.next_back().is_some_and(char::is_whitespace) {
        return Err(ValidationError::new(
            "target name",
            "must not start or end with whitespace",
        ));
    }
    Ok(())
}

/// Checks `input` is a target identity.
fn check_target_identity(input: &str) -> Result<(), ValidationError> {
    if input.len() > MAX_IDENTITY {
        return Err(ValidationError::new(
            "target identity",
            format!("must be at most {MAX_IDENTITY} characters"),
        ));
    }
    let Some((scheme, rest)) = input.split_once(':') else {
        return Err(ValidationError::new(
            "target identity",
            "must be `<scheme>:<rest>`",
        ));
    };
    if !matches!(scheme, "host" | "container" | "unit" | "ipnet") {
        return Err(ValidationError::new(
            "target identity",
            "scheme must be host, container, unit or ipnet",
        ));
    }
    if rest.is_empty() {
        return Err(ValidationError::new(
            "target identity",
            "the rest after the scheme must not be empty",
        ));
    }
    if rest.chars().count() > MAX_IDENTITY_REST {
        return Err(ValidationError::new(
            "target identity",
            format!("the rest after the scheme must be at most {MAX_IDENTITY_REST} characters"),
        ));
    }
    if !rest.chars().all(|c| c.is_ascii_graphic()) {
        return Err(ValidationError::new(
            "target identity",
            "the rest after the scheme must be printable ASCII without spaces",
        ));
    }
    Ok(())
}

/// A capability contract's version, starting at 1 and never 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ContractVersion(u32);

impl ContractVersion {
    /// The version a contract starts at, which is always valid.
    pub(crate) const fn first() -> Self {
        Self(1)
    }

    /// Validates `value` as a contract version; 0 is refused.
    pub fn new(value: u32) -> Result<Self, ValidationError> {
        if value == 0 {
            return Err(ValidationError::new(
                "contract version",
                "must be at least 1",
            ));
        }
        Ok(Self(value))
    }

    /// The version as a number.
    #[must_use]
    pub const fn get(&self) -> u32 {
        self.0
    }
}

impl fmt::Display for ContractVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<ContractVersion> for u32 {
    fn from(value: ContractVersion) -> Self {
        value.0
    }
}

/// Checks a dot-separated identifier with `min_segments` segments, each `[a-z][a-z0-9_]*`.
fn check_dotted(
    input: &str,
    field: &'static str,
    max: usize,
    min_segments: usize,
) -> Result<(), ValidationError> {
    if input.is_empty() {
        return Err(ValidationError::new(field, "must not be empty"));
    }
    if input.len() > max {
        return Err(ValidationError::new(
            field,
            format!("must be at most {max} characters"),
        ));
    }
    let mut segments = 0usize;
    for segment in input.split('.') {
        check_segment(segment, field)?;
        segments += 1;
    }
    if segments < min_segments {
        return Err(ValidationError::new(
            field,
            format!("must have at least {min_segments} dot-separated segments"),
        ));
    }
    Ok(())
}

/// Checks one segment matches `[a-z][a-z0-9_]*`.
fn check_segment(segment: &str, field: &'static str) -> Result<(), ValidationError> {
    let bytes = segment.as_bytes();
    let Some(first) = bytes.first() else {
        return Err(ValidationError::new(field, "segments must not be empty"));
    };
    if !first.is_ascii_lowercase() {
        return Err(ValidationError::new(
            field,
            "each segment must start with a lowercase letter",
        ));
    }
    if !is_snake(segment) {
        return Err(ValidationError::new(
            field,
            "segments may contain only a-z, 0-9 and underscore",
        ));
    }
    Ok(())
}
