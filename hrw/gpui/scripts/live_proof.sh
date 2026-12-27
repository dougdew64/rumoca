#!/bin/bash
# Does the GPUI window show each step while a debugger holds the program?
# See examples/live_proof.rs. Runs on an invisible GNOME desktop: nothing appears on
# screen. Usage: scripts/live_proof.sh [seconds of the long freeze, default 90]
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --example live_proof
export MODEL="$PWD/../test-models/CartesianPendulum.mo" LONG="${1:-90}"
out=$(mktemp)
timeout $((LONG + 120)) dbus-run-session -- mutter --headless --wayland --no-x11 \
    --virtual-monitor 1400x900 --wayland-display hrw-live-proof -- \
    lldb --batch target/debug/examples/live_proof \
    -o "command script import scripts/live_proof.py" \
    -o "script live_proof.run(lldb.debugger)" >"$out" 2>&1 || true
grep -E "^(anchor|stop|drew|finished|exit|unexpected|launch)|panicked" "$out" || cat "$out"
echo "full output: $out"
# Every step drawn before the next stop, and a clean end. Stop 0 is the gate before the
# first step, so `drew N` must sit between stop N - 1 and stop N.
if grep -E "^(stop|drew) " "$out" | awk '
    $1 == "drew" { drawn = $2; next }
    { if (drawn != $2) { print "stop " $2 " came with " drawn + 0 " drawn"; bad = 1 } stops++ }
    END { exit bad || stops < 5 }' && grep -q "^exit 0" "$out"; then
    echo "PASS"
else
    echo "FAIL"
    exit 1
fi
