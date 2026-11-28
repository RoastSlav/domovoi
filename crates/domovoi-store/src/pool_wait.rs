//! Opening a write transaction, and saying so when the wait for the single writer was long.
//!
//! The database has one writer connection, so a slow task holds every other write behind it.
//! sqlx logs a slow wait without saying who waited or how busy the pool was; this logs it
//! with what was waiting, how long and how many connections were in use.

use std::time::{Duration, Instant};

use sqlx::{Sqlite, SqlitePool, Transaction};

/// A wait for the writer longer than this is worth a log line.
const SLOW_WAIT: Duration = Duration::from_secs(1);

/// `BEGIN IMMEDIATE` on `pool` for `what` (the work that wants to write), logging a warning
/// when the wait took at least a second.
pub(crate) async fn begin_immediate(
    pool: &SqlitePool,
    what: &str,
) -> Result<Transaction<'static, Sqlite>, sqlx::Error> {
    begin_immediate_after(pool, what, SLOW_WAIT).await
}

async fn begin_immediate_after(
    pool: &SqlitePool,
    what: &str,
    threshold: Duration,
) -> Result<Transaction<'static, Sqlite>, sqlx::Error> {
    let started = Instant::now();
    let tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let waited = started.elapsed();
    if waited >= threshold {
        let size = pool.size();
        tracing::warn!(
            waiting = what,
            waited_ms = u64::try_from(waited.as_millis()).unwrap_or(u64::MAX),
            pool_connections = size,
            pool_idle_before = pool.num_idle(),
            "waited for the database writer; another write held it (see slow statement lines for what)"
        );
    }
    Ok(tx)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use domovoi_testkit::log_capture::LogCapture;
    use sqlx::sqlite::SqlitePoolOptions;

    use super::{begin_immediate, begin_immediate_after};

    async fn one_connection_pool() -> sqlx::SqlitePool {
        SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn a_long_wait_for_the_writer_says_what_waited_and_for_how_long() {
        let (logs, _guard) = LogCapture::start();
        let pool = one_connection_pool().await;
        let holder = pool.acquire().await.unwrap();
        let waiting = {
            let pool = pool.clone();
            tokio::spawn(async move {
                begin_immediate_after(&pool, "commit of 3 writes", Duration::ZERO).await
            })
        };
        tokio::task::yield_now().await;
        drop(holder);
        waiting.await.unwrap().unwrap();
        let lines = logs.lines_with("waited for the database writer");
        assert_eq!(lines.len(), 1, "{}", logs.text());
        assert!(lines[0].contains("WARN"), "{}", lines[0]);
        assert!(lines[0].contains("commit of 3 writes"), "{}", lines[0]);
        assert!(lines[0].contains("waited_ms="), "{}", lines[0]);
        assert!(lines[0].contains("pool_connections=1"), "{}", lines[0]);
    }

    #[tokio::test]
    async fn a_short_wait_is_not_logged() {
        let (logs, _guard) = LogCapture::start();
        let pool = one_connection_pool().await;
        begin_immediate(&pool, "commit").await.unwrap();
        assert!(
            logs.lines_with("waited for the database writer").is_empty(),
            "{}",
            logs.text()
        );
    }
}
