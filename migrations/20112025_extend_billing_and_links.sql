
ALTER TABLE payments
    ADD COLUMN IF NOT EXISTS server_id UUID NULL REFERENCES servers(id),
    ADD COLUMN IF NOT EXISTS subscription_id UUID NULL REFERENCES subscriptions(id),
    ADD COLUMN IF NOT EXISTS currency TEXT NOT NULL DEFAULT 'RUB',
    ADD COLUMN IF NOT EXISTS raw_payload_json JSONB NULL;

ALTER TABLE subscriptions
    ADD COLUMN IF NOT EXISTS period_months INT NOT NULL DEFAULT 1,
    ADD COLUMN IF NOT EXISTS grace_end_at TIMESTAMPTZ NULL,
    ADD COLUMN IF NOT EXISTS delete_at TIMESTAMPTZ NULL,
    ADD COLUMN IF NOT EXISTS auto_renew BOOLEAN NOT NULL DEFAULT FALSE;

CREATE INDEX IF NOT EXISTS idx_subscriptions_status_expires
    ON subscriptions (status, expires_at);

ALTER TABLE server_channel_links
    ADD COLUMN IF NOT EXISTS control_message_id BIGINT NULL,
    ADD COLUMN IF NOT EXISTS is_primary BOOLEAN NOT NULL DEFAULT TRUE;

CREATE INDEX IF NOT EXISTS idx_server_channel_links_server
    ON server_channel_links (server_id, active);

CREATE INDEX IF NOT EXISTS idx_server_channel_links_channel
    ON server_channel_links (channel_id, active);
