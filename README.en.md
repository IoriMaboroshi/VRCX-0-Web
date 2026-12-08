<div align="center">

# <img src="images/brand/VRCX-0.png" alt="VRCX-0" width="25"> VRCX-0 Web

### Your VRChat friend status, friend log and feed — in a browser

[简体中文](README.md) | English

[![License](https://img.shields.io/badge/license-GPL--3.0-4c566a?style=flat&labelColor=1f2328)](LICENSE)
[![Upstream](https://img.shields.io/badge/upstream-Map1en%2FVRCX--0-4c566a?style=flat&labelColor=1f2328)](https://github.com/Map1en/VRCX-0)

Linux · macOS · Windows (anything that can build Rust)

</div>

VRCX-0 Web is a **self-hosted web version** of [VRCX-0](https://github.com/Map1en/VRCX-0). It puts the VRCX-0 interface in a browser: friend list and online status, friend locations, friend log, feed, notifications, favorites, groups, activity timeline and charts are all viewable from a phone or a laptop, and every write that does not need the game client (block / mute, invites, friend requests, profile, favorites, group management) works from the browser too.

The server logs into VRChat on its own and keeps the realtime connection alive. **No game client and no game log are required.** It fits on an always-on Linux box, a NAS or a container.

> This is a third-party project. It is not affiliated with, endorsed by, or sponsored by VRChat Inc. VRChat and all associated properties are trademarks or registered trademarks of VRChat Inc.

## What it does

- Friend list with online / active / offline status, friend locations, friend log
- Feed and notifications, browse history, activity timeline, charts and mutual friends
- Favorites (friends / groups / worlds / avatars), my avatars, search, groups, gallery
- Writes that need no game client: block / mute, sending or answering invites, handling friend requests, editing your profile, boops, adding / removing / importing favorites, group management, creating / closing instances, avatar and media uploads
- Responsive phone shell: bottom five-tab navigation on narrow screens, UI zoom, light / dark / system theme
- 11 UI languages, sharing the same frontend code as the desktop build

## What it does not include

These depend on a desktop environment or the VRChat game client and are removed from the web build:

- Game log, instance history, player list, chatbox
- Local-file tools (screenshots, photos, Steam screenshots), crash dumps, registry backup, app launcher
- VR settings, media settings, desktop notifications, taskbar / tray icons, desktop widget, TTS
- Autostart, automatic updates, Discord integration, background mode, window controls

## Writes and safety — please read

The web host **does modify your VRChat account**. Blocking, muting, sending or answering invites, handling friend requests, editing your profile, boops, adding / removing / importing favorites, group management, creating / closing instances, renaming instances and linking them to a calendar event, avatar upload / delete, media and print uploads are all implemented — clicking them in the browser acts on your account.

So: **a browser session that holds the access token is equivalent to control of your VRChat account.** Always set a token, put HTTPS in front of the host when you expose it to a LAN or the internet, and never run a tokenless host (`VRCX0_WEB_NO_TOKEN=1`) on an untrusted network.

It also writes its own local database (feed, notifications, browse history, memos, local settings) and your stored login. "Share world collection" is not a VRChat write: it publishes the worlds you picked to the public `worlds.vrcx-0.dev` directory and returns a public link.

Still not provided: anything that needs the game client or a desktop OS (see "What it does not include"), plus the remaining unimplemented commands, which return `501` and are logged. Status automation rules can be saved and toggled from the browser, but they only run in the desktop background worker; the web build has no game-running state and never applies them.

**One thing to watch**: the realtime module's built-in "Auto-decline friend requests from people you've never met" (Settings → Social). It is off by default, but the web UI can still turn it on. Because the web build has no game log, "never met" is always true — **if you enable it, you will decline every friend request.** Leave it off.

The web host collects no telemetry: the telemetry upload command is accepted and dropped, and the host does not link any telemetry upload component.

## How it works

- **Zero frontend changes**: `src/` is identical to upstream. `vite.web.config.mts` aliases `@tauri-apps/*` to `web-shims/` (command invocation, event subscription, image URLs, window and filesystem access) and strips desktop / game UI at build time with regular expressions. If an upstream change makes a rule stop matching, **the build fails loudly** instead of silently degrading.
- **The backend is a new host**: `crates/host-web` (binary `vrcx-0-web`), built on axum + tokio, depending only on host-neutral upstream crates and not on Tauri.
    - `GET /api/health`, `POST /api/command`, `GET /api/events` (WebSocket), `GET /media/{protocol}/{*path}`; everything else falls back to the single-page frontend.
    - 332 of the 622 frontend commands are implemented; the rest return `501` and are logged. The write commands live in `crates/host-web/src/write_world_group.rs`, `write_social.rs` and `write_account.rs`.
- The data directory defaults to `~/.config/VRCX-0` on Linux and can be overridden with `--data-dir`. Only one host instance may use a data directory at a time (`runtime.lock`).
- This repository is a fork of upstream VRCX-0 (`src/` matches upstream), so it also carries upstream's desktop documentation: `README.zh-Hant.md`, `README.ja-JP.md`, `README.ko-KR.md`, `README.fr-FR.md`, and upstream's `LICENSE`.

## Quick start

Requires Node.js ≥ 24.10, npm ≥ 11.5 and Rust (developed against 1.100.1).

```bash
git clone https://github.com/IoriMaboroshi/VRCX-0-Web.git
cd VRCX-0-Web

npm ci
npm run build:web                              # produces dist-web/

cargo build --release -p vrcx-0-host-web
VRCX0_WEB_STATIC_DIR="$PWD/dist-web" \
VRCX0_WEB_TOKEN_FILE="$PWD/web-token" \
VRCX0_WEB_SECRETS_KEY="your own stable passphrase" \
  ./target/release/vrcx-0-web
```

On the first start `web-token` does not exist yet: the host generates a random token, writes it to that file and prints it once; every later start reads the file.

Keep the token in a file (`VRCX0_WEB_TOKEN_FILE`) rather than in `VRCX0_WEB_TOKEN`: a token that came from a file is written back to it when you rotate it in the settings page, so the new token survives a restart. A token passed through `VRCX0_WEB_TOKEN` has nowhere to be saved and a restart reverts it.

For development, `bash crates/host-web/run.sh` runs the debug binary and reads `crates/host-web/.web-token` and `.web-secrets-key`; `npm run dev:web` serves the frontend with hot reload on port 9001 and proxies to 8790.

Open `http://127.0.0.1:8790`, paste the access token, then log into VRChat in the page. The login is stored on the server, so later visits do not need it again.

## Docker

Image: `ghcr.io/iorimaboroshi/vrcx-0-web` (`linux/amd64` and `linux/arm64`). The repository ships a [`compose.yaml`](compose.yaml):

```bash
printf 'VRCX0_WEB_SECRETS_KEY=%s\n' "$(head -c 32 /dev/urandom | base64)" > .env
docker compose up -d
docker compose exec vrcx-0-web cat /data/web-token     # access token generated on first start
```

- The data lives in the named volume `vrcx-0-web-data` (mounted at `/data` in the container). `web-token` inside it is the token file: the host creates it on first start and writes back to it when you rotate the token in the settings page, so the new token survives a restart.
- A named volume is used instead of a `./data` bind mount: Docker creates a bind-mounted directory as root while the image runs as a non-root user (uid `10001`), and the host could not write to it.
- `VRCX0_WEB_SECRETS_KEY` is required: it encrypts the stored VRChat login, and without it the login is written to the volume in clear text. **Keep it stable** — changing it invalidates the saved account.
- The port mapping defaults to `0.0.0.0:8790`; set `VRCX0_WEB_BIND=127.0.0.1` for local access only. Pick a version with `VRCX0_WEB_TAG` (default `0.2.1`).
- The container health check uses the host's own `--healthcheck` flag (probes `/api/health`, no token needed).
- Build it yourself with `docker build -t vrcx-0-web:0.2.1 .` (requires BuildKit).

## Automated releases

Pushing a tag shaped `v<web host version>` (currently `v0.2.1`) triggers [`.github/workflows/web-release.yml`](.github/workflows/web-release.yml): it builds the frontend and the `x86_64` / `aarch64` host binaries, pushes the image to ghcr and creates a release. The release notes state which upstream VRCX-0 version it is based on (currently `2.36.0`). You can also run it manually from Actions and supply the tag.

## Configuration

| Variable                    | Default                 | Meaning                                                                                                                |
| --------------------------- | ----------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| `VRCX0_WEB_PORT`            | `8790`                  | Listen port                                                                                                            |
| `VRCX0_WEB_ALLOW_LAN`       | unset                   | `1` / `true` / `yes` / `on` listens on `0.0.0.0`, otherwise `127.0.0.1` only                                           |
| `VRCX0_WEB_STATIC_DIR`      | unset                   | Frontend output directory (`dist-web`); without it only the API is served                                              |
| `VRCX0_WEB_TOKEN`           | generated               | Token the browser must present to the API                                                                              |
| `VRCX0_WEB_TOKEN_FILE`      | unset                   | Read the token from a file (takes precedence over `VRCX0_WEB_TOKEN`); the only source a rotation can be saved back to  |
| `VRCX0_WEB_NO_TOKEN`        | unset                   | `1` disables the token (highest precedence) — **only on a trusted network**                                            |
| `VRCX0_WEB_SECRETS_KEY`     | machine-derived         | Passphrase that encrypts the stored VRChat login; keep it stable across machines and containers to avoid re-logging in |
| `VRCX0_WEB_REALTIME_ORIGIN` | `http://localhost:9000` | Origin sent with VRChat requests                                                                                       |

If none of the three token variables is set, the host generates a random token and prints it once at startup. **Set your own fixed token**, otherwise you have to paste a new one after every restart.

## Access and authentication

- The token can be presented as `Authorization: Bearer <token>`, `?token=<token>`, the `vrcx0_web_token` cookie, or a WebSocket subprotocol (browsers use the cookie).
- The first page load shows a token prompt; once verified it is stored in the browser. You can also change or clear it under **Settings → System → Web access token**, which rotates the token on the server when saved.
- A rotation is saved back to `VRCX0_WEB_TOKEN_FILE`, so it survives a restart. Started from `VRCX0_WEB_TOKEN` or from a generated token, the host has nowhere to store it: the rotation takes effect immediately but the next restart reverts to the configured token, and the host logs a warning saying so. Start the host from a token file to keep rotations.
- `/api/health` and the frontend static files need no token; `/api/*` and `/media/*` do.
- `/media` serves only png / webp / jpg / jpeg, and only from paths inside the data directory.
- **Always set a token before exposing the host to a LAN or the internet**, and put your own HTTPS reverse proxy in front of it.

## Verification scripts

Stop the running host first — the data directory has a single-instance lock.

```bash
node crates/host-web/check-args.cjs      # argument names of implemented commands vs frontend bindings
bash crates/host-web/smoke.sh            # API smoke test (port 8791)
bash crates/host-web/ws-smoke.sh         # WebSocket opening frames and auth (port 8792)
bash crates/host-web/web-smoke.sh        # static assets + auth (port 8793)
bash crates/host-web/auth-modes.sh       # open mode / token mode
bash crates/host-web/chrome-check.sh     # confirms desktop-only strings are absent from the bundle
bash crates/host-web/token-rotate-check.sh
```

## Maintenance and upstream sync

- The frontend matches upstream exactly, so merging upstream does not conflict. The only manual sync surface is the 21 files rewritten in `vite.web.config.mts` (routes, navigation, settings pages, status bar).
- Commands added upstream return `501` in the web build until implemented. `node crates/host-web/check-args.cjs --list-unserved` lists every unimplemented command.
- Adding or removing desktop-only features means updating the rules in `vite.web.config.mts` to match.

## Known limitations

- It is not the full VRCX-0: anything needing the game client or a desktop OS is absent (see "What it does not include").
- After the realtime connection drops and reconnects, the frontend receives one full friend projection; in rare cases a manual page reload is still needed.
- The first deployment needs one manual VRChat login, and you must log in again if the account is signed out.

## License

This project is based on [VRCX-0](https://github.com/Map1en/VRCX-0) (v2.36.0) and is licensed under the GNU General Public License v3.0 (GPLv3) — see [LICENSE](LICENSE). Upstream's `vrchat-output-log` and `vrchat-location` crates are licensed separately under MIT or Apache-2.0.
