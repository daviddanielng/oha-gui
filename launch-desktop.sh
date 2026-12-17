#!/usr/bin/env bash
set -u
set -o pipefail

if [[ "$(uname -s)" != "Linux" ]]; then
    printf 'Oha GUI desktop launcher is supported on Linux only.\n' >&2
    exit 1
fi

APP_HOME="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
URL="http://127.0.0.1:56603"
LOG_FILE="$APP_HOME/oha-gui.log"

show_error() {
    local message="$1"
    if command -v zenity >/dev/null 2>&1; then
        zenity --error --title="Oha GUI" --text="$message" --width=520 || true
        return 0
    fi
    if command -v kdialog >/dev/null 2>&1; then
        kdialog --title "Oha GUI" --error "$message" || true
        return 0
    fi
    if command -v xmessage >/dev/null 2>&1; then
        xmessage -center -title "Oha GUI" "$message" || true
        return 0
    fi
    printf '%s\n' "$message" >&2
}

if ! command -v curl >/dev/null 2>&1; then
    show_error "Oha GUI launcher requires curl to check port 56603."
    exit 1
fi

app_is_running() {
    curl --fail --silent --max-time 1 "$URL/healthz" 2>/dev/null |
        grep --fixed-strings --line-regexp --quiet "oha-gui"
}

open_browser_app() {
    local browser
    for browser in google-chrome-stable google-chrome chromium chromium-browser microsoft-edge brave-browser; do
        if command -v "$browser" >/dev/null 2>&1; then
            nohup "$browser" --app="$URL" >/dev/null 2>&1 </dev/null &
            return 0
        fi
    done
    if ! command -v xdg-open >/dev/null 2>&1; then
        show_error "Could not open Oha GUI: install Chromium/Chrome for app mode or install xdg-open."
        return 1
    fi
    if ! xdg-open "$URL" >/dev/null 2>&1; then
        show_error "Oha GUI is running, but the browser could not be opened."
        return 1
    fi
}

if app_is_running; then
    open_browser_app
    exit $?
fi

if [[ ! -x "$APP_HOME/oha-gui" ]]; then
    show_error "Oha GUI is not installed at $APP_HOME/oha-gui. Run install-desktop.sh first."
    exit 1
fi

if ! : >"$LOG_FILE"; then
    show_error "Could not write the Oha GUI log at $LOG_FILE."
    exit 1
fi

nohup "$APP_HOME/oha-gui" >>"$LOG_FILE" 2>&1 </dev/null &
server_pid=$!
for ((attempt = 0; attempt < 50; attempt++)); do
    if app_is_running; then
        open_browser_app
        exit $?
    fi
    if ! kill -0 "$server_pid" 2>/dev/null; then
        break
    fi
    sleep 0.2
done

details="$(tail -n 25 "$LOG_FILE" 2>/dev/null || true)"
if [[ -z "$details" ]]; then
    details="No startup output was produced."
fi
message="$(printf 'Could not start Oha GUI on port 56603.\n\n%s' "$details")"
show_error "$message"
exit 1
