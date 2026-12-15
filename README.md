# orgsync

Self-hosted sync for org-mode notes and TODOs. One server is the source of truth; Neovim (through the CLI), the web app and the Android app edit offline and reconcile heading by heading.

```sh
cargo install --path crates/server
orgsync-server --db ~/.local/share/orgsync/server.db device add laptop
orgsync-server --db ~/.local/share/orgsync/server.db serve
```

See [docs/setup.md](docs/setup.md) to run the server, the CLI, the web and Android apps, [docs/neovim.md](docs/neovim.md) for the Neovim workflow and [docs/design.md](docs/design.md) for how it works.
