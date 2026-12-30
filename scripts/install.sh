#!/bin/bash
set -euo pipefail

usage() {
  printf '%s\n' 'Usage: scripts/install.sh [--configure-claude|--restore-claude]'
}

case "${1:-}" in
  "") ;;
  --configure-claude|--restore-claude) ;;
  -h|--help) usage; exit 0 ;;
  *) usage >&2; exit 2 ;;
esac
if (( $# > 1 )); then
  usage >&2
  exit 2
fi

project=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
herdr_home=${HERDR_APP_HOME:-"$HOME/.config/herdr-app"}
claude_home=${CLAUDE_CONFIG_DIR:-"$HOME/.claude"}
binary="$herdr_home/mods/usage/herdr-usage"
pending_binary=
trap 'if [[ -n "$pending_binary" ]]; then rm -f -- "$pending_binary"; fi' EXIT

if [[ "${1:-}" == --restore-claude ]]; then
  exec /bin/bash "$project/scripts/claude-statusline.sh" restore "$claude_home" "$binary"
fi

cd -- "$project"
host=$(rustc -vV | sed -n 's/^host: //p')
cargo build --release --locked --target "$host" --target-dir "$project/target"

mkdir -p -- "$herdr_home/mods/usage" "$herdr_home/mods/usage-tabs" "$herdr_home/layouts"
pending_binary=$(mktemp "$herdr_home/mods/usage/.herdr-usage.XXXXXX")
install -m 755 "$project/target/$host/release/herdr-usage" "$pending_binary"
mv -f -- "$pending_binary" "$binary"
pending_binary=
cp -R mods/usage/. "$herdr_home/mods/usage/"
cp -R mods/usage-tabs/. "$herdr_home/mods/usage-tabs/"
cp layouts/main-usage.json "$herdr_home/layouts/"

if [[ "${1:-}" == --configure-claude ]]; then
  /bin/bash "$project/scripts/claude-statusline.sh" configure "$claude_home" "$binary"
fi

printf '%s\n' 'Installed. Select the main-usage layout in Herdr.'
