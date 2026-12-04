#!/bin/sh
# Boot entry for Slot on the RetroPixel Pocket, run by emustation.service (see pocket/README.md).
# Falls back to the stock EmulationStation when:
#   - Select is held while booting,
#   - /storage/.slot-off exists, or
#   - Slot has crashed 3 times within 30 seconds.
ROOT=/storage/roms/slot
RUN=/run/slot
STOCK=/usr/bin/emulationstation
mkdir -p "$RUN" "$ROOT/Logs"
log() { echo "$(date '+%F %T') boot: $*" >> "$ROOT/Logs/boot.log"; }

stock() {
	log "stock menu ($1)"
	exec "$STOCK"
}

[ -e /storage/.slot-off ] && stock "/storage/.slot-off present"
[ -x "$ROOT/System/slot" ] || stock "no Slot binary"
evtest --query /dev/input/event1 EV_KEY BTN_TRIGGER_HAPPY1 >/dev/null 2>&1
[ $? = 10 ] && stock "Select held"

# Crash-loop guard: timestamps of recent failed starts.
now=$(cut -d. -f1 /proc/uptime)
recent=$(awk -v n="$now" '$1 > n - 30' "$RUN/fails" 2>/dev/null | wc -l)
[ "$recent" -ge 3 ] && stock "Slot failed $recent times in 30 s"

# A cart with a native port (Config/native_ports.txt, the "Native" core) makes Slot write the
# port's command to $RUN/handoff and exit; run it, then start Slot again.
while :; do
	log "slot"
	rm -f "$RUN/handoff"
	"$ROOT/System/launch-pocket.sh"
	code=$?
	log "slot exited $code"
	if [ "$code" = 0 ] && [ -s "$RUN/handoff" ]; then
		cmd=$(cat "$RUN/handoff")
		rm -f "$RUN/handoff"
		log "native: $cmd"
		sh -c "$cmd" >> "$ROOT/Logs/native.log" 2>&1
		log "native exited $?"
		continue
	fi
	break
done
[ "$code" = 0 ] || echo "$now" >> "$RUN/fails"
exit "$code"
