# orgsync

Self-hosted sync for org-mode notes and TODOs. The server is the source of truth; clients edit offline and reconcile on reconnect, headline by headline.

| Crate | Purpose |
|---|---|
| `crates/core` | Lossless org parser and renderer, node edits, repeaters, agenda, three-way merge |
| `crates/protocol` | Wire types shared by server and clients |
| `crates/server` | `orgsync-server`: axum + SQLite sync server |
| `crates/cli` | `orgsync`: syncs `~/org` with the server, local agenda |
| `crates/replica` | Offline replica shared by the CLI and Android |
| `crates/mobile` | uniffi bindings used by the Android app |
| `apps/web` | Web app: dashboard, agenda, tasks, document editor |
| `apps/android` | Android app: offline agenda, tasks, outline editor, reminders |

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

## Android

```sh
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk
cd apps/android && ./gradlew assembleDebug
adb install app/build/outputs/apk/debug/app-debug.apk
```

Needs JDK 21 and the Android SDK with `platforms;android-37.2`, `build-tools;37.0.0` and the NDK (`ANDROID_HOME`, `ANDROID_NDK_HOME`). On first launch enter the server URL (the Tailscale address, or `http://10.0.2.2:7979` from the emulator) and a token from `orgsync-server device add phone`; Android 17 asks for the local network permission before connecting.

Each device gets its own token (`device add <name>`, `device list`, `device revoke <id>`). For other devices, bind the server to the Tailscale address.

## Service

`deploy/orgsync-server.service` runs the server as a systemd user unit with the database and web build under `~/.local/share/orgsync`, listening on `0.0.0.0:7878`.

```sh
cargo install --path crates/server
(cd apps/web && pnpm build) && cp -r apps/web/dist ~/.local/share/orgsync/web
cp deploy/orgsync-server.service ~/.config/systemd/user/
systemctl --user enable --now orgsync-server
journalctl --user -u orgsync-server -f
```

Run `loginctl enable-linger $USER` to keep it running without an open session. Restrict `ORGSYNC_BIND` to the Tailscale address once Tailscale is set up.

## Development

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
UPDATE_OPENAPI=1 cargo test -p orgsync-server   # after API changes
cd apps/web && pnpm gen:api && pnpm lint && pnpm build
```
