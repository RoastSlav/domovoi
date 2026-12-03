//! Listing queries whose `WHERE` clause holds only the filters that are set.
//!
//! A fixed statement with `(?1 IS NULL OR col = ?1)` per filter keeps SQLite from using the
//! index on `col`; leaving an unset filter out of the statement lets the planner pick it.
//! Only fixed SQL text is pushed here: every value is bound.

use sqlx::{QueryBuilder, Sqlite};

/// A `SELECT` that grows one `AND`-joined predicate per set filter.
pub(crate) struct Filtered {
    query: QueryBuilder<Sqlite>,
    any: bool,
}

impl Filtered {
    /// Starts from `select`, a statement with no `WHERE` clause yet.
    pub(crate) fn new(select: &str) -> Self {
        Self {
            query: QueryBuilder::new(select),
            any: false,
        }
    }

    /// Opens the next predicate (with `WHERE` or `AND`) and returns the builder to write it.
    pub(crate) fn and(&mut self) -> &mut QueryBuilder<Sqlite> {
        self.query.push(if self.any { " AND " } else { " WHERE " });
        self.any = true;
        &mut self.query
    }

    /// Adds `predicate` followed by one bound `value`, as in `and().push(p).push_bind(v)`.
    pub(crate) fn and_bind<'t, T>(&mut self, predicate: &str, value: T)
    where
        T: sqlx::Encode<'t, Sqlite> + sqlx::Type<Sqlite>,
    {
        self.and().push(predicate).push_bind(value);
    }

    /// Appends the rest of the statement (ordering and limit) after the predicates.
    pub(crate) fn finish(mut self, tail: &str) -> QueryBuilder<Sqlite> {
        self.query.push(tail);
        self.query
    }
}

#[cfg(test)]
mod tests {
    use super::Filtered;

    #[test]
    fn unset_filters_leave_no_where_clause() {
        let query = Filtered::new("SELECT x FROM t").finish(" ORDER BY x");
        assert_eq!(query.sql().as_str(), "SELECT x FROM t ORDER BY x");
    }

    #[test]
    fn set_filters_are_joined_with_and() {
        let mut filtered = Filtered::new("SELECT x FROM t");
        filtered.and_bind("a = ", 1_i64);
        filtered.and_bind("b >= ", 2_i64);
        let query = filtered.finish(" LIMIT 3");
        assert_eq!(
            query.sql().as_str(),
            "SELECT x FROM t WHERE a = ? AND b >= ? LIMIT 3"
        );
    }
}
