//! Removal of secrets from inspect output.

/// Replaces every `Config.Env` entry with its variable name alone, since values often hold
/// secrets. The one implementation lives in `domovoi-core`, shared with the checks crate.
pub use domovoi_core::container_env::strip_env;
