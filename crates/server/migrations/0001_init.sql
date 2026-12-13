CREATE TABLE sequence (
    id    INTEGER PRIMARY KEY CHECK (id = 1),
    value INTEGER NOT NULL
);
INSERT INTO sequence (id, value) VALUES (1, 0);

CREATE TABLE devices (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    token_hash  TEXT NOT NULL UNIQUE,
    created_at  TEXT NOT NULL,
    last_seen   TEXT,
    revoked_at  TEXT
);

CREATE TABLE documents (
    id        TEXT PRIMARY KEY,
    path      TEXT NOT NULL,
    preamble  TEXT NOT NULL,
    version   INTEGER NOT NULL,
    seq       INTEGER NOT NULL,
    deleted   INTEGER NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX documents_live_path ON documents(path) WHERE deleted = 0;
CREATE INDEX documents_seq ON documents(seq);

CREATE TABLE nodes (
    id            TEXT PRIMARY KEY,
    document_id   TEXT NOT NULL REFERENCES documents(id),
    parent_id     TEXT,
    position      TEXT NOT NULL,
    level         INTEGER NOT NULL,
    raw           TEXT NOT NULL,
    version       INTEGER NOT NULL,
    seq           INTEGER NOT NULL,
    deleted       INTEGER NOT NULL DEFAULT 0,
    keyword       TEXT,
    is_done       INTEGER NOT NULL DEFAULT 0,
    priority      TEXT,
    title         TEXT NOT NULL,
    tags          TEXT NOT NULL,
    scheduled     TEXT,
    scheduled_on  TEXT,
    deadline      TEXT,
    deadline_on   TEXT,
    closed_at     TEXT
);
CREATE INDEX nodes_seq ON nodes(seq);
CREATE INDEX nodes_tree ON nodes(document_id, parent_id, position);
CREATE INDEX nodes_agenda ON nodes(scheduled_on, deadline_on) WHERE deleted = 0;

CREATE TABLE revisions (
    entity_id   TEXT NOT NULL,
    version     INTEGER NOT NULL,
    content     TEXT NOT NULL,
    device_id   TEXT,
    created_at  TEXT NOT NULL,
    PRIMARY KEY (entity_id, version)
);

CREATE TABLE applied_mutations (
    device_id    TEXT NOT NULL,
    mutation_id  TEXT NOT NULL,
    result       TEXT NOT NULL,
    created_at   TEXT NOT NULL,
    PRIMARY KEY (device_id, mutation_id)
);
