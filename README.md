# Herdr Usage

Herdr Usage displays remaining five-hour and weekly limits for Claude Code and Codex. The bottom bar shows the active provider. Select the bar or **Usage** to see both providers and their reset times.

## Build from source

Install Rust 1.89 or later with Cargo. From the repository root, build the release executable:

```sh
cargo build --release --locked
```

On macOS and Linux, the default output path is `target/release/herdr-usage`. This repository does not include a prebuilt executable.

## Install from source

Install the Herdr desktop app and make sure Rust and Cargo are available. Run one of the commands below from the repository root. Both commands build the executable and install it with the mods and layout. The standalone build step above is optional.

For Codex usage:

```sh
./scripts/install.sh
```

For Codex and Claude Code usage:

```sh
./scripts/install.sh --configure-claude
```

Select the **main-usage** layout in Herdr after installation.

## Claude Code settings

Setup and restoration require `jq`. The integration saves the previous user-level `statusLine` entry and points Claude Code at a script in the Herdr mod directory. The script records rate limits and passes the same input to the previous status-line command, if configured, so its output still appears in Claude Code.

To restore just the saved `statusLine` entry:

```sh
./scripts/install.sh --restore-claude
```

Restoration stops if the status-line entry has been edited since installation. If setup or restoration detects a concurrent change to the settings file, run the command again.

## Data sources

- Claude Code sends rate-limit data to its status-line command, which writes a local cache.
- Codex records rate-limit data in local session logs under `CODEX_HOME`, which defaults to `~/.codex`.

The mod reads both sources every 15 seconds while the Herdr window is visible and rechecks them when a known limit reaches its reset time. An expired limit shows **Waiting for update** in the detail panel until the provider records a fresh value.

## Upstream code

The layout and tab mod are adapted from [Herdr](https://github.com/herdrdev/herdr-app). The bundled editor declarations and tab assets also come from Herdr. See [LICENSE-HERDR](LICENSE-HERDR) for the upstream Apache 2.0 license.
