-- Where each call's cost came from: the provider's bill, its model list, the public
-- price list, or the admin's price. NULL when the cost is unknown.
ALTER TABLE llm_usage ADD COLUMN cost_source TEXT
    CHECK (cost_source IN ('reported', 'provider_list', 'public_list', 'manual'));
-- Of tokens_in, those read from and written to the provider's prompt cache, which are
-- billed at their own prices.
ALTER TABLE llm_usage ADD COLUMN cache_read_tokens INTEGER NOT NULL DEFAULT 0;
ALTER TABLE llm_usage ADD COLUMN cache_write_tokens INTEGER NOT NULL DEFAULT 0;
