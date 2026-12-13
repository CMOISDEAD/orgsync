# orgsync

Self-hosted sync for org-mode notes and TODOs. The server is the source of truth; clients edit offline and reconcile on reconnect, headline by headline.

| Crate | Purpose |
|---|---|
| `crates/core` | Lossless org parser and renderer, node edits, repeaters, agenda, three-way merge |
| `crates/protocol` | Wire types shared by server and clients |
| `crates/server` | `orgsync-server`: axum + SQLite sync server |
| `crates/cli` | `orgsync`: syncs `~/org` with the server, local agenda |
| `apps/web` | Web app: dashboard, agenda, tasks, document editor |

Design: [docs/design.md](docs/design.md). Neovim setup: [docs/neovim.md](docs/neovim.md).

## Quick start

```sh
cargo install --path crates/server
cargo install --path crates/cli

orgsync-server --db ~/.local/share/orgsync/server.db device add laptop
orgsync-server --db ~/.local/share/orgsync/server.db serve --bind 127.0.0.1:7878

orgsync init --server http://127.0.0.1:7878 --token <token>
orgsync sync
orgsync agenda --days 7
orgsync status
```

## Web

```sh
cd apps/web && pnpm install && pnpm build
orgsync-server --db ~/.local/share/orgsync/server.db device add web
orgsync-server --db ~/.local/share/orgsync/server.db serve --bind 127.0.0.1:7878 --web-dir apps/web/dist
```

Open the server URL and paste the `web` token. For development, `pnpm dev` in `apps/web` proxies the API to `ORGSYNC_API` (default `http://127.0.0.1:7878`).

Each device gets its own token (`device add <name>`, `device list`, `device revoke <id>`). For other devices, bind the server to the Tailscale address.

## Development

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
UPDATE_OPENAPI=1 cargo test -p orgsync-server   # after API changes
cd apps/web && pnpm gen:api && pnpm lint && pnpm build
```
