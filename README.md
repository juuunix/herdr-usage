# Herdr Usage

Herdr Usage displays remaining five-hour and weekly limits for Claude Code and Codex. The bottom bar shows the active provider. Select the bar or **Usage** to see both providers and their reset times.

## Install from source

Requires the Herdr desktop app and Rust 1.89 or later. The supplied installer uses Bash. Run it from the repository root.

```sh
./scripts/install.sh
```

Select the **main-usage** layout in Herdr. To include Claude Code limits, enable the optional integration:

```sh
./scripts/install.sh --configure-claude
```

The integration requires `jq` during setup. It saves the previous Claude Code `statusLine` settings and points Claude Code at a script in the Herdr mod directory. The script records rate limits and passes the same input to your existing status-line command, if configured, so its output still appears in Claude Code. Other settings are preserved.

To restore the previous `statusLine` settings:

```sh
./scripts/install.sh --restore-claude
```

Restoration applies to changes made by this installer version. It stops if the status-line settings have been edited since installation. If setup or restoration detects that Claude Code saved its settings while the command was running, run the command again. Run the installer again after editing the source to apply your changes.

## Data sources

- Claude Code sends rate-limit data to its status-line command, which writes a local cache.
- Codex records rate-limit data in local session logs under `CODEX_HOME`, which defaults to `~/.codex`.

The mod reads both sources every 15 seconds while the Herdr window is visible and rechecks them when a displayed limit reaches its reset time. It shows **Waiting for update** until the provider records a new limit.

## Upstream code

The layout and tab mod are adapted from [Herdr](https://github.com/herdrdev/herdr-app). The bundled editor declarations and tab assets also come from Herdr. See [LICENSE-HERDR](LICENSE-HERDR) for the upstream Apache 2.0 license.
