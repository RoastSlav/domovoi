-- What each notifier has been told about each incident. `last_seq` is the last
-- `incident_events.seq` it was sent, or skipped on purpose. The row with an empty
-- `incident_id` is the notifier's baseline: it is never told about older events.
CREATE TABLE notifier_events (
    notifier    TEXT    NOT NULL,
    incident_id TEXT    NOT NULL,
    last_seq    INTEGER NOT NULL,
    last_kind   TEXT    NOT NULL,
    announced   INTEGER NOT NULL DEFAULT 0 CHECK (announced IN (0, 1)),
    sent_at     INTEGER NOT NULL,
    PRIMARY KEY (notifier, incident_id)
) STRICT;
