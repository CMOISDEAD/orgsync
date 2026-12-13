# orgsync

Self-hosted sync for org-mode notes and TODOs. The server is the source of truth; clients edit offline and reconcile on reconnect, headline by headline.

| Crate | Purpose |
|---|---|
| `crates/core` | Lossless org parser and renderer, node edits, repeaters, agenda, three-way merge |
| `crates/protocol` | Wire types shared by server and clients |
| `crates/server` | `orgsync-server`: axum + SQLite sync server |
| `crates/cli` | `orgsync`: syncs `~/org` with the server, local agenda |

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

Each device gets its own token (`device add <name>`, `device list`, `device revoke <id>`). For other devices, bind the server to the Tailscale address.

## Development

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
