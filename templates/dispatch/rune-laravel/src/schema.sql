CREATE TABLE grid_users (
    tenant text NOT NULL, login text NOT NULL, digest bytea NOT NULL UNIQUE,
    role text NOT NULL CHECK(role IN ('reader','editor','admin')), enabled boolean NOT NULL DEFAULT true,
    PRIMARY KEY(tenant,login)
);
CREATE TABLE grid_preferences(
    tenant text NOT NULL, login text NOT NULL, dataset text NOT NULL, settings jsonb NOT NULL,
    PRIMARY KEY(tenant,login,dataset), FOREIGN KEY(tenant,login) REFERENCES grid_users
);
CREATE TABLE grid_records(
    tenant text NOT NULL, dataset text NOT NULL, id text NOT NULL, version integer NOT NULL DEFAULT 1,
    label text NOT NULL, category text NOT NULL, owner text NOT NULL, stage text NOT NULL,
    qty bigint NOT NULL, cents bigint NOT NULL, base bigint NOT NULL,
    PRIMARY KEY(tenant,dataset,id)
);
CREATE INDEX grid_by_category ON grid_records(tenant,dataset,category,id);
CREATE TABLE grid_revisions(
    tenant text NOT NULL,dataset text NOT NULL, revision bigint NOT NULL DEFAULT 0,
    PRIMARY KEY(tenant,dataset)
);
CREATE TABLE grid_audit(
    seq bigserial PRIMARY KEY, occurred timestamptz NOT NULL DEFAULT now(),
    tenant text NOT NULL, actor text NOT NULL, dataset text NOT NULL, row_id text NOT NULL,
    version integer NOT NULL, previous jsonb NOT NULL, changes jsonb NOT NULL
);
CREATE INDEX grid_history ON grid_audit(tenant,dataset,seq DESC);
