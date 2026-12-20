#!/usr/bin/env bash
set -u
set -o pipefail

PORT=56603

if ! command -v ss >/dev/null 2>&1; then
    printf 'Oha GUI quit action requires ss (iproute2) to find listeners on port %s.\n' "$PORT" >&2
    exit 1
fi

if ! listeners="$(ss -H -ltnp "sport = :$PORT")"; then
    printf 'Could not inspect listeners on port %s.\n' "$PORT" >&2
    exit 1
fi

pids="$(printf '%s\n' "$listeners" | sed -nE 's/.*pid=([0-9]+).*/\1/p' | sort -u)"
if [[ -z "$pids" ]]; then
    printf 'Oha GUI is not running on port %s.\n' "$PORT"
    exit 0
fi

for pid in $pids; do
    if kill -0 "$pid" 2>/dev/null; then
        kill -TERM "$pid" 2>/dev/null || {
            printf 'Could not stop process %s listening on port %s.\n' "$pid" "$PORT" >&2
            exit 1
        }
    fi
done

for ((attempt = 0; attempt < 20; attempt++)); do
    remaining=""
    for pid in $pids; do
        if kill -0 "$pid" 2>/dev/null; then
            remaining+="$pid "
        fi
    done
    if [[ -z "$remaining" ]]; then
        printf 'Stopped process(es) listening on port %s.\n' "$PORT"
        exit 0
    fi
    sleep 0.1
done

for pid in $pids; do
    if kill -0 "$pid" 2>/dev/null; then
        kill -KILL "$pid" 2>/dev/null || {
            printf 'Could not force-stop process %s listening on port %s.\n' "$pid" "$PORT" >&2
            exit 1
        }
    fi
done

printf 'Stopped process(es) listening on port %s.\n' "$PORT"
