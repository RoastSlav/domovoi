-- Repeated observations of the same condition fold into one row: the repeat counter and the
-- lookup index the store uses to find the row to fold into.
ALTER TABLE signals ADD COLUMN repeats INTEGER NOT NULL DEFAULT 1;
CREATE INDEX signals_repeat ON signals (host_id, check_key, target, status, observed_at);