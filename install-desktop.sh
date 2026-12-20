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
installed_executable="$app_home/oha-gui"
candidate_executable="$project_root/target/release/oha-gui"
mkdir -p "$app_home" "$applications_dir"

candidate_version="$("$candidate_executable" --version)"
installed_version=""
if [[ -x "$installed_executable" ]]; then
    installed_version="$(timeout 2s "$installed_executable" --version 2>/dev/null || true)"
fi
if [[ "$installed_version" != "$candidate_version" ]]; then
    install -m 755 "$candidate_executable" "$installed_executable"
fi

install -m 755 "$project_root/launch-desktop.sh" "$app_home/launch-desktop.sh"
install -m 755 "$project_root/quit-desktop.sh" "$app_home/quit-desktop.sh"
install -m 644 "$project_root/src/assets/oha-icon.svg" "$app_home/oha-icon.svg"

application_entry="$applications_dir/oha-gui.desktop"
cat >"$application_entry" <<EOF
[Desktop Entry]
Type=Application
Name=Oha GUI
Comment=Run HTTP load tests with oha
Exec=/bin/bash "$app_home/launch-desktop.sh"
Icon=$app_home/oha-icon.svg
Terminal=false
Categories=Development;
StartupNotify=true
StartupWMClass=127.0.0.1
Actions=show;quit;

[Desktop Action show]
Name=Show Oha GUI
Exec=/bin/bash "$app_home/launch-desktop.sh"

[Desktop Action quit]
Name=Quit Oha GUI
Exec=/bin/bash "$app_home/quit-desktop.sh"
EOF
chmod 755 "$application_entry"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$applications_dir" >/dev/null 2>&1 || true
fi

printf 'Added Oha GUI to applications at %s\n' "$application_entry"
