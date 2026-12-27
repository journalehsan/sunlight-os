#!/usr/bin/env bash
# Keep a sparse durable copy while an isolated stage writes on transient storage.
set -euo pipefail
source_file=$(realpath -e "${1:?live endurance JSON required}")
archive=${2:?absolute archive path inside the owned evidence directory required}
supervisor=${3:?owning systemd user unit required}
[[ $archive = /* && ! -L $archive && -O $(dirname "$archive") && -O $source_file ]]
deadline=$((SECONDS + 26 * 60 * 60))
next_save=0
while (( SECONDS < deadline )); do
    running=0
    if systemctl --user is-active --quiet "$supervisor"; then running=1; fi
    if (( SECONDS >= next_save || ! running )); then
        if scratch=$(mktemp "${archive}.XXXXXXXX"); then
            if ! { gzip -nc -- "$source_file" > "$scratch" && mv -- "$scratch" "$archive"; }; then
                rm -f -- "$scratch"
                echo "Could not publish checkpoint archive. Live checkpoint remains at $source_file." >&2
            fi
        else
            echo "Could not allocate checkpoint archive. Live checkpoint remains at $source_file." >&2
        fi
        next_save=$((SECONDS + 300))
    fi
    if (( ! running )); then exit 0; fi
    sleep 30
done
echo 'The checkpoint archive watcher reached its maximum run window.' >&2
exit 1
