#!/bin/sh
# USB deployment only. Keep the network encryption key outside the repository.
set -eu
cd "$(dirname "$0")/.."
action=${1-}
if [ "$#" -gt 0 ]; then shift; fi
target=xtensa-esp32s3-none-elf
dir="${CARGO_TARGET_DIR:-target}/$target/release"
table=software/device/partitions.csv
umask 077
key=${CLOCK_KEY_FILE:-"$HOME/.alarm-clock/config.key"}
# Reuse the encryption key from the older two-key release.
if [ -z "${CLOCK_KEY_FILE:-}" ] && [ ! -e "$key" ] && [ -f "$HOME/.alarm-clock/ota.key.config" ]; then
    key=$HOME/.alarm-clock/ota.key.config
fi
case "$action" in
    keygen)
        mkdir -p "$(dirname "$key")"
        if [ -e "$key" ]; then echo "Already configured. Keep a private backup of $key"; exit 0; fi
        secret=$(od -An -N32 -tx1 /dev/urandom | tr -d '[:space:]')
        [ "${#secret}" -eq 64 ] || exit 1
        (set -C; printf '%s\n' "$secret" > "$key")
        echo "Back up $key privately."
        exit ;;
    build|flash|provision) ;;
    *) echo "Usage: $0 keygen | build | flash --port PORT | provision --port PORT" >&2; exit 2 ;;
esac
if [ -f "$HOME/export-esp.sh" ]; then . "$HOME/export-esp.sh"; fi
unset CLOCK_CONFIG_KEY
if [ -f "$key" ]; then
    CLOCK_CONFIG_KEY=$(cat "$key")
    case "$CLOCK_CONFIG_KEY" in *[!0-9a-fA-F]*) echo "Invalid configuration key" >&2; exit 1 ;; esac
    [ "${#CLOCK_CONFIG_KEY}" -eq 64 ] || { echo "Expected a 32-byte hex key" >&2; exit 1; }
    export CLOCK_CONFIG_KEY
elif [ "$action" != build ]; then
    echo "Restore your configuration key, or run ./software/deploy.sh keygen for a new installation." >&2
    exit 1
fi
export CARGO_TARGET_XTENSA_ESP32S3_NONE_ELF_RUSTFLAGS="-C link-arg=-Tlinkall.x"
cargo +esp build --locked --release -p device -Zbuild-std=core,alloc --target "$target"
unset CLOCK_CONFIG_KEY
if [ "$action" = flash ] || [ "$action" = provision ]; then
    case "$#:${1-}" in
        2:--port) port=$2 ;;
        0:) port=${ESPFLASH_PORT:?Use flash --port PORT to keep backup and write on the same board} ;;
        *) echo "Usage: $0 flash --port PORT" >&2; exit 2 ;;
    esac
fi
set -- --chip esp32s3 --flash-size 16mb --partition-table-offset 0x8000 \
    --partition-table "$table" --target-app-partition factory
espflash save-image "$@" "$dir/device" "$dir/alarm-clock.bin"
chmod 600 "$dir/alarm-clock.bin"
if [ "$action" = build ]; then exit; fi

# Hold in the serial bootloader during the backup and readback so the
# application cannot append a journal record between the two reads.
backup="$HOME/.alarm-clock/backups"
mkdir -p "$backup"
backup=$(mktemp -d "$backup/$(date +%Y%m%d-%H%M%S)-XXXXXX")
echo "Clock backup in $backup"
read_clock() {
    espflash read-flash --port "$port" --chip esp32s3 --after no-reset "$@"
}
read_clock 0x8000 0xc00 "$backup/partitions.bin" > "$backup/board.txt"
cat "$backup/board.txt"
grep -Eiq '^Flash size: *[_ ]*16[_ ]*MB' "$backup/board.txt" || { echo "Expected 16 MB flash" >&2; exit 1; }
read_clock 0x410000 8192 "$backup/settings.bin"
read_clock 0x410000 8192 "$backup/verify.bin"
[ "$(wc -c < "$backup/settings.bin")" -eq 8192 ]
cmp "$backup/settings.bin" "$backup/verify.bin"
# The legacy factory app occupied today's artwork region and may contain
# build-time Wi-Fi credentials. Preserve artwork on subsequent USB installs.
printf 'factory,app,factory,0x10000,4M\nclock,data,undefined,0x410000,8K\n' > "$backup/legacy.csv"
espflash partition-table --to-binary "$backup/legacy.csv" --output "$backup/legacy.bin"
espflash partition-table --to-binary "$table" --output "$backup/current.bin"
espflash partition-table --to-binary software/device/previous-partitions.csv --output "$backup/previous.bin"
if cmp -s "$backup/legacy.bin" "$backup/partitions.bin"; then
    set -- "$@" --erase-parts art,config
elif ! cmp -s "$backup/current.bin" "$backup/partitions.bin" && ! cmp -s "$backup/previous.bin" "$backup/partitions.bin"; then
    if [ "$action" != provision ]; then
        echo "Unrecognized flash layout. No writes made. See software/FLASH.md." >&2
        exit 1
    fi
    set -- "$@" --erase-parts art,config
fi
espflash flash "$@" --port "$port" --after no-reset "$dir/device"
read_clock 0x410000 8192 "$backup/after.bin"
cmp "$backup/settings.bin" "$backup/after.bin"
echo "Verified settings. Starting the clock."
espflash reset --chip esp32s3 --port "$port"
