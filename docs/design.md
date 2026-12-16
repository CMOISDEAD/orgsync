# orgsync — Design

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
crates/replica  offline replica shared by CLI and Android: state, push/pull, local edits
crates/cli      clap; sync, agenda
crates/mobile   uniffi bindings for Android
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
- Repeater (`+N`, `++N`, `.+N` on SCHEDULED/DEADLINE): shift dates, reset keyword to the first todo state, set `:LAST_REPEAT:`, prepend a state-change entry to `:LOGBOOK:`.

`:LOGBOOK:` is the drawer right after the properties drawer (or planning line). It is not part of the body. `clock_in` prepends `CLOCK: [start]`; `clock_out` closes the running entry with its duration. Completions are `CLOSED` plus state-change entries into a done keyword, so repeating tasks count every time they are done.

### Agenda

`agenda(nodes, range, today) -> Vec<AgendaItem>`: expands repeaters within range, applies deadline warning periods (`-Nd`, default 14d), flags overdue items. Active timestamps in the headline or body (`<2026-12-15 Tue 10:00-11:00 +2w>`) are events: they show on every occurrence regardless of state, which is how meetings are written. Timestamps are naive local time; the server holds a configured timezone for reminders.

### Merge

`merge3(base, ours, theirs) -> MergeResult { raw, conflicts }`:
- Per field (keyword, priority, title, tags, planning, each property): if only one side changed, take it; if both changed to different values, take `theirs` (server) and record a conflict.
- Body: line-based 3-way merge (`diffy`). Unresolved hunks → conflict.
- Logbook: entry union. Entries added on either side are kept (ours first); entries removed by ours are dropped. Never a conflict.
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
GET    /health                       unauthenticated
POST   /v1/sync/push
GET    /v1/sync/pull?since=&limit=
GET    /v1/documents                 summaries: title, open/done counts
POST   /v1/documents                 { path, preamble? }
GET    /v1/documents/{id}            document + nodes in tree order with parsed views
GET    /v1/documents/{id}/org        rendered .org text
GET    /v1/nodes?document_id=&keyword=&tag=&done=&q=
POST   /v1/nodes                     { document_id, parent_id?, title, keyword? }, appended as last child
POST   /v1/nodes/{id}/actions        { "action": "set_todo" | "set_priority" | "set_title" | "set_tags"
                                       | "set_planning" | "set_property" | "set_body"
                                       | "clock_in" | "clock_out", ... }
DELETE /v1/nodes/{id}                deletes the subtree
GET    /v1/agenda?from=&to=&today=   range up to 400 days; today defaults to server local date
GET    /v1/review?from=&to=&today=   weekly review: clocked time per day/tag/task, completions, overdue, events, next 7 days
GET    /v1/clock                     the running clock, or null
```

Actions go through the same mutation pipeline, so they produce seqs and revisions like any push. `ID` cannot be set through `set_property`. `clock_in` closes any other running clock first, so at most one runs. Phase 3 adds `move`, `stats` and the OpenAPI spec (see below).

### Implementation notes

- Writes are serialized by an in-process mutex; each pushed mutation runs in its own transaction, so a partial push keeps what was applied and a retry is idempotent.
- `revisions` stores node raws and document preambles in one table keyed by entity id.
- The global counter lives in a single-row `sequence` table; every write (including each tombstone in a cascade) takes a new seq.
- Documents: a stale `upsert_document` merges the preamble with `diffy`; the server path wins. A path already used by another live document is rejected as `path_taken:<id>`; the CLI resolves it in Phase 2.
- The server derives a document's TODO keywords from its preamble only.
- Push results: `applied`, `merged` (current record returned), `conflict` (current record plus `conflict_node_id` for node forks), `ignored` (unknown entity on delete), `rejected` (reason).

### Auth

- `orgsync-server device add <name>` prints a random 32-byte token (`osk_…`) once; the server stores its SHA-256.
- `Authorization: Bearer <token>`; `device list`, `device revoke <id>`.

### Running

```
orgsync-server --db orgsync.db device add laptop
orgsync-server --db orgsync.db serve --bind 127.0.0.1:7878
```

`ORGSYNC_DB` and `ORGSYNC_BIND` work as env vars. To reach it from other devices over Tailscale, bind to the Tailscale address or `0.0.0.0`.

### Stack

`axum`, `tokio`, `sqlx` (SQLite, WAL, embedded migrations), `serde`, `uuid` (v7), `tracing`, `clap`. Deployment: single binary or Docker image; Tailscale for access; `litestream` for backups.

## Phase 2 — CLI

Binary `orgsync`. Config at `$XDG_CONFIG_HOME/orgsync/config.toml` (`server`, `token`, `root`, default `~/org`, mode 600); state at `$XDG_STATE_HOME/orgsync/state.json`. `ORGSYNC_CONFIG` and `ORGSYNC_STATE` override both paths.

### State

JSON snapshot of what the device last agreed with the server: `cursor`, documents (`path`, `preamble`, `version`), nodes (`document_id`, `parent_id`, `position`, `level`, `raw`, `version`), `pending` mutations and document `aliases`. Written atomically; a file lock (`state.lock`) keeps a single sync at a time.

### `orgsync sync`

1. Scan `*.org` under the root, skipping hidden entries.
2. Give every headline an `:ID:`; duplicated IDs (copy-pasted headlines) get a fresh one. Files are rewritten only if an ID was added.
3. Diff against the snapshot and enqueue mutations in order: document upserts, node upserts, node deletes, document deletes. A file maps to a document by path, so a renamed file is a new document plus moved headlines.
4. Positions: a headline keeps its stored position while the order among its siblings still holds; otherwise it gets a new one between its neighbours.
5. The snapshot takes the local state at once and `pending` is saved before any network call, so a crash or going offline never loses work.
6. Push `pending` in batches of 200 and apply each result: `applied` stores the new version; `merged` or `conflict` replace the snapshot entry and mark the document for re-rendering; `path_taken` maps the local document to the existing server document (alias), and node upserts rejected as `unknown_document` are requeued with fresh mutation ids.
7. Pull only once `pending` is empty, until `has_more` is false.
8. Re-render the affected documents from the snapshot. A file is written or removed only if its content is still what was read in step 1; otherwise it is skipped with a warning and picked up next time.

Offline: the queue stays, the process exits with code `3`, and the next sync pushes it (stale bases merge on the server).

### Other commands

- `orgsync agenda [--days N]`: computed locally from the files, works offline.
- `orgsync status`: server, root, cursor, counts, pending changes.
- `orgsync init --server URL --token TOKEN [--root DIR]`.

Neovim wiring: [neovim.md](neovim.md).

## Phase 3 — web

`apps/web`: Vite, React 19, TypeScript, Tailwind v4, shadcn/ui, TanStack Query, react-router, openapi-fetch, recharts (through shadcn `chart`). Online-only; every write goes through the action API.

### API additions

```
GET    /openapi.json                 unauthenticated
POST   /v1/nodes/{id}/move           { parent_id?, after_id? }; subtree levels shift with the node
GET    /v1/stats?today=&days=        open, done, overdue, due within 7 days, scheduled up to today,
                                     counts per keyword / document / top 10 tags, completed per day (1..=90 days)
```

- `move` rejects moving a node into its own subtree or under a parent from another document. The new position is fractional between `after_id` and its next sibling (first child when `after_id` is null).
- `DocumentSummary` and `DocumentDetail` carry `todo: { todo, done }`, the document's keywords; `NodeView` carries `body`.
- The spec is generated with `utoipa` behind the `openapi` feature of core and protocol. `crates/server/openapi.json` is committed and a test fails when it drifts: regenerate with `UPDATE_OPENAPI=1 cargo test -p orgsync-server`, then `pnpm gen:api` in `apps/web`.

### Serving

`orgsync-server serve --web-dir apps/web/dist` (or `ORGSYNC_WEB_DIR`) serves the built app from the same origin, with an `index.html` fallback for client routes. In development `pnpm dev` proxies `/v1` and `/health` to `ORGSYNC_API` (default `http://127.0.0.1:7878`).

### Auth

The web signs in with a device token pasted once (`orgsync-server device add web`), kept in `localStorage` and sent as a bearer token; a 401 signs out.

### Screens

| Route | Content |
|---|---|
| `/` | KPI tiles, completed per day (chart and table view), progress per document, open headings per tag |
| `/agenda` | Week view (Monday first), same semantics as the CLI agenda, quick done toggle |
| `/tasks` | Every TODO heading; text search, state, document and tag filters kept in the URL |
| `/documents/:id` | Outline with collapse, edit sheet (state, priority, title, tags, scheduled, deadline, notes), add, delete, move up/down, promote/demote, rendered `.org` source |

Charts follow one series per chart in a single hue, status colors only with icon and label, and a dark mode with its own steps.

## Phase 4 — Android

`apps/android`: Kotlin, Jetpack Compose (Material 3), WorkManager, AlarmManager. All org logic and sync run in Rust through `crates/mobile` (uniffi, JNA); Kotlin only renders and schedules.

### Shared crates

- `orgsync-protocol` gained the node operations the server already ran (`NodeAction`, `apply_action`, `new_node`, `plan_move`, `subtree_ids`), so the server, the CLI and the phone apply identical semantics.
- `orgsync-replica` holds what the CLI and the phone share: the JSON state (`cursor`, documents, nodes with their server versions, pending mutations, path aliases), the HTTP client, and the exchange in small steps (`next_batch`, `acknowledge`, `absorb`) so a caller can release its lock during network calls.
- Local edits (`edit_node`, `create_node`, `move_node`, `delete_node`, `create_document`) update the state at once and queue mutations:
  - repeated edits to one node coalesce into a single pending upsert;
  - when an upsert is applied, later pending upserts of that node move their `base_version` forward, so an edit made while a push is in flight does not merge against itself;
  - pulled or merged records never overwrite a node that still has a pending mutation; the server reconciles on the next push and returns the merged record;
  - deleting a node drops its subtree and any pending upserts in it; nodes never pushed need no delete.

### `crates/mobile`

`Replica` object exported with uniffi proc-macros: `open(data_dir)`, `configure`, `sign_out`, `sync`, `documents`, `outline`, `node`, `tasks`, `agenda`, `org_source`, `toggle_done`, `update_node` (full form diffed into actions; changing a date keeps its time, repeater and warning), `create_node`, `move_node` (up, down, demote, promote), `delete_node`, `create_document`. Every `NodeItem` carries its ancestor titles and direct subtask counts; `tasks` returns groups rooted at the highest matching task, with each descendant's depth. State and settings live in the app's private files directory. Sync holds the state lock only between network calls, so the UI keeps editing while it runs.

### App

| Screen | Content |
|---|---|
| Setup | Server URL and device token; connects with a first sync |
| Agenda | Week view, Monday first, one card per day, document and parent breadcrumb, done toggle |
| Tasks | TODO headings grouped in cards under their parent task, tree guides for subtasks, breadcrumb when the parent is hidden; search over title, notes, tags and ancestors, done filter |
| Documents | List with done/total, new document |
| Outline | Collapsible tree, one card per top-level heading with guide lines to its children, notes preview; long press opens add, move, promote/demote and delete |
| Editor | State, priority, title, tags, scheduled, deadline, notes |
| Settings | Server, last sync, pending changes, notification and exact-alarm settings, sign out |

- Sync: periodic WorkManager job every 15 minutes with network, plus a one-off job a few seconds after each edit; offline results retry with backoff.
- Reminders: after every sync, alarms for today's and tomorrow's scheduled items and deadlines that have a time, at that time; a daily agenda notification at 08:00. Exact alarms when the user allows them, inexact otherwise. Rescheduled on boot.
- Cleartext HTTP is allowed because the server is reached over Tailscale.

### Build

`./gradlew assembleDebug` in `apps/android` runs `cargo ndk` for `arm64-v8a` and `x86_64` (API 28) into `src/main/jniLibs`, then `uniffi-bindgen`, registered as a generated source through the AGP Variant API. Compose requires `compileSdk` 37.2. Needs JDK 21, the Android SDK (platform 37.2, build-tools, NDK), `cargo-ndk` and the Rust targets `aarch64-linux-android` and `x86_64-linux-android`. The uniffi error fields are named `reason` because `message` clashes with `Throwable.message` in Kotlin. Targeting API 37 requires `ACCESS_LOCAL_NETWORK` to reach LAN/emulator hosts; the setup screen requests it before connecting.

