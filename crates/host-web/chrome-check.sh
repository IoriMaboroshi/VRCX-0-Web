#!/usr/bin/env bash
# Verify the web bundle no longer ships desktop window chrome that was stripped.
set -uo pipefail
cd "$(dirname "$0")/../.."
export PATH="$HOME/.local/node/bin:$PATH"

app_chunk="$(ls -1 dist-web/assets/App-*.js | head -1)"
echo "app chunk: $app_chunk"

check_absent() {
    local label="$1"
    local pattern="$2"
    local count
    count="$(grep -o -- "$pattern" "$app_chunk" | wc -l | tr -d ' ')"
    if [ "$count" = "0" ]; then
        echo "  OK   $label: 0"
    else
        echo "  FAIL $label: $count"
    fi
}

check_absent "status_bar.zoom" 'status_bar\.zoom'
check_absent "ZoomSegment text" 'zoom_tooltip'
check_absent "sidebar mode card" 'title_bar_card\.sidebar_mode'
check_absent "enter_sidebar_mode" 'app_menu\.enter_sidebar_mode'
check_absent "restore_full_window" 'app_menu\.restore_full_window'
check_absent "minimize_window" 'app_menu\.label\.minimize_window'
check_absent "app_menu.quit" 'app_menu\.quit'
check_absent "app_menu.restart" 'app_menu\.restart'
check_absent "start_background_mode" 'app_menu\.start_background_mode'
