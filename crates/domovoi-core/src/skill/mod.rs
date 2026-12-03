//! Skills: manifests that describe a script an agent may run, and validation of its arguments.

mod manifest;
mod params;
mod pattern;
mod validate;
#[cfg(test)]
mod validate_tests;
mod view;

pub use manifest::{
    ManifestHash, RevertSpec, Risk, SkillManifest, SkillName, SkillSummary, VerifySpec,
};
pub use params::{ParamKind, ParamName, ParamSpec};
pub use validate::{ArgError, ManifestError, ValidatedArgs};
pub use view::{AgentRead, HostNeed};

/// Defines a validated identifier newtype matching `^[a-z][a-z0-9_]{0,MAX-1}$`.
macro_rules! ident_newtype {
    ($(#[$meta:meta])* $name:ident, $field:literal, $max:literal) => {
        $crate::newtype::string_newtype!(
            $(#[$meta])*
            $name,
            check = |input: &str| $crate::skill::check_ident(input, $field, $max)
        );
    };
}

pub(crate) use ident_newtype;

/// Checks `input` against `^[a-z][a-z0-9_]{0,max-1}$`.
pub(crate) fn check_ident(
    input: &str,
    field: &'static str,
    max: usize,
) -> Result<(), crate::error::ValidationError> {
    use crate::error::ValidationError;
    let bytes = input.as_bytes();
    let Some(first) = bytes.first() else {
        return Err(ValidationError::new(field, "must not be empty"));
    };
    if bytes.len() > max {
        return Err(ValidationError::new(
            field,
            format!("must be at most {max} characters"),
        ));
    }
    if !first.is_ascii_lowercase() {
        return Err(ValidationError::new(
            field,
            "must start with a lowercase letter",
        ));
    }
    if !crate::newtype::is_snake(input) {
        return Err(ValidationError::new(
            field,
            "may contain only a-z, 0-9 and underscore",
        ));
    }
    Ok(())
}
