-- transactional outbox: events are written in the same transaction as the state
-- they describe and published later, so a crash between commit and publish
-- cannot lose them

CREATE TABLE outbox
(
    -- identity, not uuid: the publishing order must follow the commit order
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    -- routing key on the events exchange, for example file.received
    routing_key TEXT NOT NULL,
    -- serialized protobuf message, the message type goes into the amqp headers
    payload BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- set only after the broker confirms the message: a failed publish stays
    -- in the table and is retried on the next pass
    published_at TIMESTAMPTZ,
    -- incremented on every publish attempt, to find messages that never confirm
    attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0)
);

-- the publisher reads unpublished rows in commit order; published rows are
-- removed by the retention cleanup, so the partial index stays small
CREATE INDEX idx_outbox_unpublished ON outbox (id) WHERE published_at IS NULL;
