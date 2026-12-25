#!/bin/sh
# Everything at once: tests, demos and one WAV per instrument, and what the numbers say. check.sh DIR
set -e
cd "$(dirname "$0")"
d=${1:?where to leave the WAVs}
mkdir -p "$d/aud"
cargo build --release --bins --examples 2>&1 | grep -E '^(error|warning)' -A6 || true
(cargo test --release >"$d/test.log" 2>&1 || true) &
for f in demo/*.mid; do ./target/release/msynth "$f" "$d/$(basename "$f" .mid).wav" 2>/dev/null & done
./target/release/msynth --audition "$d/aud" 2>/dev/null &
wait
grep -E 'test result|panicked' -A1 "$d/test.log" | grep -v '^--' | head -30
./target/release/examples/analyse "$d"/*.wav
./target/release/examples/analyse "$d"/aud/*.wav | awk '{for(i=1;i<=NF;i++)if($i=="jumps"&&$(i+1)>0)printf "%s:%s  ",$1,$(i+1)} END{print ""}'
