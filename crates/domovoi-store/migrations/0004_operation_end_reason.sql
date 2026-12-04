-- Why an operation ended, kept on the row so it outlives the journal.
ALTER TABLE operations ADD COLUMN end_reason TEXT;
