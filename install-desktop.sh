#!/usr/bin/env bash
set -euo pipefail

show_error() {
    local message="$1"
    if command -v zenity >/dev/null 2>&1; then
        zenity --error --title="Oha GUI installer" --text="$message" --width=520 || true
        return 0
    fi
    if command -v kdialog >/dev/null 2>&1; then
        kdialog --title "Oha GUI installer" --error "$message" || true
        return 0
    fi
    if command -v xmessage >/dev/null 2>&1; then
        xmessage -center -title "Oha GUI installer" "$message" || true
        return 0
    fi
    printf '%s\n' "$message" >&2
}

if [[ "$(uname -s)" != "Linux" ]]; then
    show_error "The Oha GUI desktop launcher is supported on Linux only."
    exit 1
fi

project_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
if ! command -v cargo >/dev/null 2>&1; then
    show_error "Rust Cargo is required to build Oha GUI."
    exit 1
fi

if ! build_output="$(cargo build --release --manifest-path "$project_root/Cargo.toml" 2>&1)"; then
    details="$(printf '%s\n' "$build_output" | tail -n 25)"
    message="$(printf 'Could not build Oha GUI.\n\n%s' "$details")"
    show_error "$message"
    exit 1
fi

data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
app_home="$data_home/oha-gui"
applications_dir="$data_home/applications"
mkdir -p "$app_home" "$applications_dir"
install -m 755 "$project_root/target/release/oha-gui" "$app_home/oha-gui"
install -m 755 "$project_root/launch-desktop.sh" "$app_home/launch-desktop.sh"
install -m 644 "$project_root/src/assets/oha-icon.svg" "$app_home/oha-icon.svg"

application_entry="$applications_dir/oha-gui.desktop"
cat >"$application_entry" <<EOF
[Desktop Entry]
Type=Application
Name=Oha GUI
Comment=Run HTTP load tests with oha
Exec="/bin/bash" "$app_home/launch-desktop.sh"
TryExec=$app_home/oha-gui
Icon=$app_home/oha-icon.svg
Terminal=false
Categories=Development;Network;
StartupNotify=true
EOF
chmod 755 "$application_entry"

if command -v xdg-user-dir >/dev/null 2>&1; then
    desktop_dir="$(xdg-user-dir DESKTOP)"
else
    desktop_dir="$HOME/Desktop"
fi
if [[ -z "$desktop_dir" ]]; then
    desktop_dir="$HOME/Desktop"
fi
mkdir -p "$desktop_dir"
install -m 755 "$application_entry" "$desktop_dir/Oha GUI.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$applications_dir" >/dev/null 2>&1 || true
fi

printf 'Installed Oha GUI to %s and %s\n' "$application_entry" "$desktop_dir/Oha GUI.desktop"
