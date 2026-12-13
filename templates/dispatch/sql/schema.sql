CREATE TABLE IF NOT EXISTS dispatch_shipments (
    id text COLLATE "C" PRIMARY KEY CHECK (id <> ''),
    client text NOT NULL, destination text NOT NULL, service text NOT NULL, status text NOT NULL,
    units integer NOT NULL CHECK (units BETWEEN 1 AND 9999),
    cents integer NOT NULL CHECK (cents BETWEEN 0 AND 2000000000),
    version integer NOT NULL DEFAULT 1,
    searchable text GENERATED ALWAYS AS
        (lower(id || ' ' || client || ' ' || destination || ' ' || service || ' ' || status || ' ' || units::text || ' ' || cents::text)) STORED
);
CREATE TABLE IF NOT EXISTS dispatch_state (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    revision bigint NOT NULL DEFAULT 0
);
INSERT INTO dispatch_state DEFAULT VALUES ON CONFLICT DO NOTHING;
CREATE INDEX IF NOT EXISTS dispatch_fee ON dispatch_shipments(cents,id);
CREATE INDEX IF NOT EXISTS dispatch_units ON dispatch_shipments(units,id);
CREATE INDEX IF NOT EXISTS dispatch_client ON dispatch_shipments(client,id);
CREATE INDEX IF NOT EXISTS dispatch_city ON dispatch_shipments(destination,id);
CREATE INDEX IF NOT EXISTS dispatch_service ON dispatch_shipments(service,id);
CREATE INDEX IF NOT EXISTS dispatch_status ON dispatch_shipments(status,id);
CREATE INDEX IF NOT EXISTS dispatch_status_fee ON dispatch_shipments(status,cents,id);
CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE INDEX IF NOT EXISTS dispatch_search ON dispatch_shipments USING gin(searchable gin_trgm_ops);
