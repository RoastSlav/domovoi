//! Compiled parameter patterns, built once per distinct pattern and reused.
//!
//! A manifest's patterns are stable, so validating arguments for every run must not pay for a
//! regex compile each time. Patterns are cached by their text; only patterns that compiled
//! are kept, so a broken one reports the same error on every call.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use regex::Regex;

/// Cap on compiled regex size, so a manifest cannot make validation expensive.
const REGEX_SIZE_LIMIT: usize = 1 << 20;

/// The most distinct patterns kept; the cache starts over when it is full.
const MAX_CACHED: usize = 512;

/// Compiled patterns by their manifest text.
type Cache = Mutex<HashMap<String, Arc<Regex>>>;

fn cache() -> &'static Cache {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// `pattern` compiled to match the whole value, from the cache when it was built before.
///
/// # Errors
/// The text `pattern does not compile: ...` when the regex is invalid or too large.
pub(crate) fn compiled(pattern: &str) -> Result<Arc<Regex>, String> {
    if let Ok(cached) = cache().lock()
        && let Some(regex) = cached.get(pattern)
    {
        return Ok(Arc::clone(regex));
    }
    let regex = Arc::new(compile(pattern)?);
    if let Ok(mut cached) = cache().lock() {
        if cached.len() >= MAX_CACHED {
            cached.clear();
        }
        cached.insert(pattern.to_owned(), Arc::clone(&regex));
    }
    Ok(regex)
}

fn compile(pattern: &str) -> Result<Regex, String> {
    regex::RegexBuilder::new(&format!("^(?:{pattern})$"))
        .size_limit(REGEX_SIZE_LIMIT)
        .build()
        .map_err(|e| format!("pattern does not compile: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_is_compiled_once_and_reused() {
        let first = compiled("^[a-z]+_reuse$").unwrap();
        let second = compiled("^[a-z]+_reuse$").unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        assert!(first.is_match("abc_reuse"));
        assert!(!first.is_match("abc_reuse\nx"));
    }

    #[test]
    fn a_broken_pattern_reports_the_same_error_every_time() {
        let first = compiled("^(unclosed$").unwrap_err();
        let second = compiled("^(unclosed$").unwrap_err();
        assert!(first.starts_with("pattern does not compile: "), "{first}");
        assert_eq!(first, second);
    }
}
