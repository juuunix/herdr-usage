#!/bin/bash
set -euo pipefail

action=$1
claude_home=$2
binary=$3
settings="$claude_home/settings.json"
backup="$claude_home/.herdr-usage-statusline.json"
wrapper="${binary%/*}/claude-statusline"
settings_snapshot=
settings_existed=false
pending_settings=
pending_wrapper=
pending_backup=
trap 'for file in "$settings_snapshot" "$pending_settings" "$pending_wrapper" "$pending_backup"; do
        if [[ -n "$file" ]]; then rm -f -- "$file"; fi
      done' EXIT

command -v jq >/dev/null || { printf '%s\n' 'jq is required to change Claude Code settings.' >&2; exit 1; }

statusline_entry() {
  jq -ce 'if type == "object" then {present: has("statusLine"), value: .statusLine}
          else error("Claude Code settings must be a JSON object") end'
}

snapshot_settings() {
  settings_snapshot=$(mktemp "$claude_home/.settings-original.XXXXXX")
  if [[ -e "$settings" || -L "$settings" ]]; then
    settings_existed=true
    cat -- "$settings" > "$settings_snapshot"
  else
    printf '{}\n' > "$settings_snapshot"
  fi
}

save_settings() {
  if "$settings_existed"; then
    if ! cmp -s -- "$settings_snapshot" "$settings"; then
      printf '%s\n' 'Claude Code settings changed during this operation. Run the command again.' >&2
      return 1
    fi
  elif [[ -e "$settings" || -L "$settings" ]]; then
    printf '%s\n' 'Claude Code settings were created during this operation. Run the command again.' >&2
    return 1
  fi
  mv -f -- "$pending_settings" "$settings"
  pending_settings=
}

restore() {
  if [[ ! -f "$backup" ]]; then
    printf '%s\n' 'No saved Claude Code statusLine configuration.' >&2
    return 1
  fi

  snapshot_settings
  local current
  current=$(statusline_entry < "$settings_snapshot")
  if ! jq -e --argjson current "$current" '.installed == $current' "$backup" >/dev/null; then
    printf '%s\n' 'Claude Code statusLine has changed since installation. The saved configuration was kept for manual recovery.' >&2
    return 1
  fi

  pending_settings=$(mktemp "$claude_home/.settings.XXXXXX")
  jq -e --slurpfile backup "$backup" '
    if $backup[0].previous.present then .statusLine = $backup[0].previous.value
    else del(.statusLine) end
  ' "$settings_snapshot" > "$pending_settings"
  save_settings
  rm -- "$backup"
  printf '%s\n' 'Restored the previous Claude Code statusLine.'
}

configure() {
  mkdir -p -- "$claude_home"
  snapshot_settings

  local previous
  previous=$(statusline_entry < "$settings_snapshot")
  if [[ -f "$backup" ]]; then
    if ! jq -e --argjson current "$previous" '.installed == $current or .previous == $current' "$backup" >/dev/null; then
      printf '%s\n' 'Claude Code statusLine has changed since installation. Resolve the saved configuration before reinstalling.' >&2
      return 1
    fi
    previous=$(jq -ce '.previous' "$backup")
  fi

  local original
  original=$(jq -er '
    if (.present | not) or .value == null then ""
    elif .value.type == "command" and (.value.command | type) == "string" then .value.command
    else error("Unsupported existing Claude Code statusLine") end
  ' <<< "$previous")
  local direct_command
  direct_command=$(jq -nr --arg binary "$binary" '($binary | @sh) + " claude-statusline"')
  if [[ "$original" == "$direct_command" ]]; then
    original=
  fi

  local wrapper_command
  wrapper_command=$(jq -nr --arg wrapper "$wrapper" '$wrapper | @sh')
  pending_settings=$(mktemp "$claude_home/.settings.XXXXXX")
  jq -e --argjson previous "$previous" --arg command "$wrapper_command" '
    .statusLine = (($previous.value // {}) + {type: "command", command: $command})
  ' "$settings_snapshot" > "$pending_settings"

  local installed
  installed=$(statusline_entry < "$pending_settings")
  if [[ -f "$backup" ]]; then
    jq -e --argjson installed "$installed" '.installed == $installed' "$backup" >/dev/null
  else
    pending_backup=$(mktemp "$claude_home/.herdr-usage-statusline.XXXXXX")
    jq -n --argjson previous "$previous" --argjson installed "$installed"       '{previous: $previous, installed: $installed}' > "$pending_backup"
    ln -- "$pending_backup" "$backup"
  fi

  pending_wrapper=$(mktemp "${wrapper%/*}/.claude-statusline.XXXXXX")
  {
    printf '%s\n' '#!/bin/bash'
    jq -nr --arg binary "$binary" --arg original "$original" '
      "binary=" + ($binary | @sh), "original=" + ($original | @sh)
    '
    cat <<'WRAPPER'
# Read once and supply the same status-line payload to both commands.
IFS= read -r -d '' input || :
printf '%s' "$input" | "$binary" claude-statusline >/dev/null 2>&1 || :
if [[ -n "$original" ]]; then
  printf '%s' "$input" | /bin/bash -c "$original"
fi
WRAPPER
  } > "$pending_wrapper"
  chmod 700 "$pending_wrapper"
  mv -f -- "$pending_wrapper" "$wrapper"
  pending_wrapper=

  save_settings
}

case "$action" in
  configure) configure ;;
  restore) restore ;;
  *) exit 2 ;;
esac
