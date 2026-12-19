#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --quiet --locked --release -p asm-kit --example memory_probe
binary="${CARGO_TARGET_DIR:-target}/release/examples/memory_probe"
export LC_ALL=C
metrics=$(mktemp)
trap 'rm -f "$metrics"' EXIT
measure() {
    local row rss method
    case "$(uname -s)" in
        Darwin)
            row=$(/usr/bin/time -l "$binary" "$@" 2>"$metrics")
            rss=$(awk '/maximum resident set size/ {print $1}' "$metrics")
            method=darwin-time-l ;;
        Linux)
            if [[ -x /usr/bin/time ]]; then
                row=$(/usr/bin/time -f %M -o "$metrics" "$binary" "$@")
                rss=$(awk '/^[0-9]+$/ {printf "%.0f", $1 * 1024}' "$metrics")
                method=gnu-time-M
            else
                row=$("$binary" "$@"); method=unavailable
            fi ;;
        *) row=$("$binary" "$@"); method=unavailable ;;
    esac
    printf '%s,%s,%s\n' "$row" "${rss:-unavailable}" "$method"
}
echo shape,lines,source_bytes,output_bytes,peak_rss_bytes,method
measure control
for shape in comments blank; do
    for lines in 1 100 1000; do measure "$shape" "$lines"; done
done
