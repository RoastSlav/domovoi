//! The optimistic version check a versioned aggregate write makes before it writes.

use domovoi_core::ports::{AggregateRef, CommitError, Expectation, Expected, Observed};

/// What a write that passed [`check`] does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Next {
    /// Insert the aggregate at version 1.
    Insert,
    /// Update the row stored at this version.
    Update(u64),
}

impl Next {
    /// The version the row is at once the write is done.
    pub(super) fn written(self) -> u64 {
        match self {
            Self::Insert => 1,
            Self::Update(n) => n + 1,
        }
    }
}

/// Compares what the write `expected` with the version `stored` for `aggregate` (`None` when
/// there is no row): a new aggregate must not exist yet, an update must find exactly the
/// version it names. Anything else is a conflict naming both.
pub(super) fn check(
    aggregate: &AggregateRef,
    expected: Expected,
    stored: Option<u64>,
) -> Result<Next, CommitError> {
    let conflict = |expected, found| CommitError::Conflict {
        aggregate: aggregate.clone(),
        expected,
        found,
    };
    match (expected, stored) {
        (Expected::New, None) => Ok(Next::Insert),
        (Expected::New, Some(version)) => {
            Err(conflict(Expectation::New, Observed::Version(version)))
        }
        (Expected::Version(n), None) => Err(conflict(Expectation::Version(n), Observed::Missing)),
        (Expected::Version(n), Some(version)) if version != n => Err(conflict(
            Expectation::Version(n),
            Observed::Version(version),
        )),
        (Expected::Version(n), Some(_)) => Ok(Next::Update(n)),
    }
}

#[cfg(test)]
mod tests {
    use domovoi_core::NoteId;
    use domovoi_core::ports::{AggregateRef, CommitError, Expectation, Expected, Observed};

    use super::{Next, check};

    #[test]
    fn version_check_allows_only_a_matching_expectation() {
        let aggregate = AggregateRef::note(NoteId::new());
        assert_eq!(check(&aggregate, Expected::New, None), Ok(Next::Insert));
        assert_eq!(
            check(&aggregate, Expected::Version(3), Some(3)),
            Ok(Next::Update(3))
        );
        assert_eq!(Next::Insert.written(), 1);
        assert_eq!(Next::Update(3).written(), 4);
        let conflict = |expected, found| {
            Err(CommitError::Conflict {
                aggregate: aggregate.clone(),
                expected,
                found,
            })
        };
        assert_eq!(
            check(&aggregate, Expected::New, Some(2)),
            conflict(Expectation::New, Observed::Version(2))
        );
        assert_eq!(
            check(&aggregate, Expected::Version(2), None),
            conflict(Expectation::Version(2), Observed::Missing)
        );
        assert_eq!(
            check(&aggregate, Expected::Version(2), Some(5)),
            conflict(Expectation::Version(2), Observed::Version(5))
        );
    }
}
