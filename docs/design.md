# orgsync — Design (Phase 0 & 1)

Working name: `orgsync`. Single-user, self-hosted org-mode sync server. The server is the source of truth; clients work offline and reconcile on reconnect.

## Decisions

| Area | Decision |
|---|---|
| Users | Single user, per-device tokens |
| Hosting | Main laptop first (reachable over Tailscale), VPS later by copying the SQLite file |
| Neovim | nvim-orgmode, default config (`TODO \| DONE`, `org_log_done = time`) |
| Core, server, CLI | Rust |
| Storage | SQLite (`sqlx`) |
| Web | Vite + React + TypeScript + shadcn/ui + TanStack Query, online-only, no WASM |
| API contract | `utoipa` → OpenAPI → `openapi-typescript` for web, same spec for Android/Emacs |
| Unit of sync | Headline (node), identified by its `:ID:` property (UUIDv7) |

## Workspace layout

```
crates/core     parser, renderer, node edits, repeaters, agenda, 3-way merge
crates/server   axum + sqlx
crates/cli      clap; sync, agenda, todo
crates/ffi      uniffi bindings (Phase 4)
apps/web
apps/android
```

## Phase 0 — core

### Parsing model

Own section-level parser instead of a full org AST. The structure we need is headline-level; bodies stay opaque text. This keeps round-trip lossless by construction.

```
Document
  preamble: String            text before the first headline (#+TITLE, #+TODO, ...)
  nodes: Vec<Node>            flat, in document order; tree derived via parents()

Node
  level: usize                number of stars
  raw: String                 section text after "<stars> ", without children
  derived (read-only, parsed from raw):
    id (from :ID:, UUIDv7 generated if missing),
    keyword, is_done, priority, title, tags,
    scheduled, deadline, closed, properties
```

Rules:
- A headline is any line matching `^\*+ `, blocks included, as in org itself (org escapes stars inside blocks as `,*`).
- `level` is stored to keep skipped levels lossless; a move only recomputes `level`, never `raw`.
- TODO keywords come from the preamble `#+TODO:` line, default `TODO | DONE`.
- `render(parse(text)) == text` for any input except when IDs are injected.

### Edit operations

Surgical edits on `raw`; they touch only the affected line(s):

`set_keyword`, `set_priority`, `set_title`, `set_tags`, `set_scheduled`, `set_deadline`, `set_property`, `set_body`.

`set_keyword` to a done state implements org semantics:
- No repeater: add `CLOSED: [timestamp]`.
- Repeater (`+N`, `++N`, `.+N` on SCHEDULED/DEADLINE): shift dates, reset keyword to the first todo state, set `:LAST_REPEAT:`, append a state-change entry.

### Agenda

`agenda(nodes, range, today) -> Vec<AgendaItem>`: expands repeaters within range, applies deadline warning periods (`-Nd`, default 14d), flags overdue items. Timestamps are naive local time; the server holds a configured timezone for reminders.

### Merge

`merge3(base, ours, theirs) -> MergeResult { raw, conflicts }`:
- Per field (keyword, priority, title, tags, planning, each property): if only one side changed, take it; if both changed to different values, take `theirs` (server) and record a conflict.
- Body: line-based 3-way merge (`diffy`). Unresolved hunks → conflict.
- On any conflict the caller creates a sibling node with the client's version, tagged `:CONFLICT:`. No data is lost.

### Tests

Kept lean: byte-equal round-trip on fixtures (sprint and notes files) plus edge cases, one test per behavior (edits, done/reopen, repeaters, agenda, merge, custom keywords).

## Phase 1 — server

### Schema

```sql
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
-- holds 'seq' (global monotonic counter) and 'timezone'

CREATE TABLE devices (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL,
  token_hash  BLOB NOT NULL UNIQUE,
  created_at  TEXT NOT NULL,
  last_seen   TEXT,
  revoked_at  TEXT
);

CREATE TABLE documents (
  id          TEXT PRIMARY KEY,
  path        TEXT NOT NULL,
  preamble    TEXT NOT NULL,
  version     INTEGER NOT NULL,
  seq         INTEGER NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX documents_path ON documents(path) WHERE deleted = 0;

CREATE TABLE nodes (
  id            TEXT PRIMARY KEY,
  document_id   TEXT NOT NULL REFERENCES documents(id),
  parent_id     TEXT REFERENCES nodes(id),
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

CREATE TABLE node_revisions (
  node_id     TEXT NOT NULL,
  version     INTEGER NOT NULL,
  raw         TEXT NOT NULL,
  device_id   TEXT,
  created_at  TEXT NOT NULL,
  PRIMARY KEY (node_id, version)
);

CREATE TABLE applied_mutations (
  device_id    TEXT NOT NULL,
  mutation_id  TEXT NOT NULL,
  result       TEXT NOT NULL,
  PRIMARY KEY (device_id, mutation_id)
);
```

Notes:
- `position` is a fractional index string: insert between siblings without renumbering.
- Deletes are tombstones (`deleted = 1`), kept indefinitely (single user, small data).
- `node_revisions` provides merge bases and full history.
- `applied_mutations` makes push idempotent: a retried request returns the stored result.

### Sync protocol

State-based delta sync over a global sequence.

**Pull** `GET /v1/sync/pull?since=<seq>&limit=500`

```json
{ "documents": [...], "nodes": [...], "next_since": 1234, "has_more": false }
```

Returns the current state (tombstones included) of every entity with `seq > since`.

**Push** `POST /v1/sync/push`

```json
{
  "mutations": [
    {
      "mutation_id": "uuid",
      "kind": "upsert_node",
      "node_id": "uuid",
      "base_version": 3,
      "document_id": "uuid",
      "parent_id": null,
      "position": "a0V",
      "raw": "TODO Fix login :work:\nSCHEDULED: <2026-12-15 Tue>\n..."
    }
  ]
}
```

Kinds: `upsert_document`, `delete_document`, `upsert_node`, `delete_node`.

Per mutation result: `applied { version, seq }`, `merged { node }`, `conflict { node, conflict_node_id }`.

Server, per mutation, in one transaction:
1. Seen `mutation_id` → return stored result.
2. `base_version == current.version` (or new node) → apply, bump version and seq.
3. Otherwise load base from `node_revisions`, run `core::merge3(base, client, server)`, persist, create conflict sibling if needed.
4. Delete vs edit: an edit on a tombstoned node resurrects it; a delete on a node edited since base becomes a conflict (node kept).

**Client cycle:** push pending queue → pull until `has_more = false` → apply locally.

### Action API (web)

Online clients do not need core logic; the server runs it:

```
GET   /v1/agenda?from=&to=
GET   /v1/documents
GET   /v1/documents/{id}
GET   /v1/nodes?keyword=&tag=&q=
POST  /v1/nodes/{id}/actions/{set-keyword|schedule|deadline|tags|priority|title|body}
POST  /v1/nodes
POST  /v1/nodes/{id}/move
DELETE /v1/nodes/{id}
GET   /v1/stats
```

Actions go through the same mutation pipeline, so they produce seqs and revisions like any push.

### Auth

- `orgsync-server device add <name>` prints a random 32-byte token once; the server stores its SHA-256.
- `Authorization: Bearer <token>`; revocation via `device revoke`.

### Stack

`axum`, `tokio`, `sqlx` (SQLite, WAL), `serde`, `uuid` (v7), `utoipa`, `tracing`, `clap`. Deployment: single binary or Docker image; Tailscale for access; `litestream` for backups.

## Phase 2 — CLI (outline)

- Local state in `.orgsync/state.db`: cursor, snapshot of `{node_id, version, raw}` per node, `path → document_id`, pending mutations.
- `orgsync sync`: parse files → inject missing `:ID:` → diff against snapshot → enqueue mutations → push → pull → re-render changed documents.
- Before writing a file, compare its hash with the one read at the start; if it changed, skip it and retry on the next sync.
- Neovim: `BufWritePost *.org` runs `orgsync sync` in the background, then `:checktime`.
