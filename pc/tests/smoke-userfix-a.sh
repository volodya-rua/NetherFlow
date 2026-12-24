# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- three the user found (read in by smoke.sh: go, $T): the island held to move it, Ctrl+Alt+I, the scroll bars ----------
# (a test run's island is off the screen and never shown; no key is taken from Windows — Ctrl+Alt+I's own message is
# posted to the key's thread, as Windows posts it)
# the pill pressed and held a second (Settings › Hold to move's, till picked): being moved (the ring, "Drag me anywhere",
# Done), the app told; Done ends it
go "look,island:hold,wait:island cmd move,look,island:done,look" 4 \
    'island cmd move' 'island On | glow true | shown true | moving true' 'island cmd move-done'
held=$(awk '/^do island:hold / { w = 1 } /^do island:done / { w = 0 } w && /   island On .*\| moving true/ { print "moving"; exit }' "$T/log")
last=$(grep '   island On |' "$T/log" | tail -n 1)
[ "$held" = "moving" ] && [[ "$last" == *"moving false"* ]] || { echo "FAILED: held, the island should be being moved, and Done should end it ($held / $last)"; exit 1; }
# how long it was held before it moved: the wait's own line (from the press of island:hold), s seconds at least
held_for() {
    local at
    at=$(sed -n 's/^do wait:island cmd move -> heard \([0-9.]*\) s after the press.*/\1/p' "$T/log" | tail -n 1)
    awk -v a="$at" -v s="$1" 'BEGIN { exit !(a != "" && a >= s - 0.1 && a < s + 3) }' || { echo "FAILED: held, the island should move after $1 s, not before ($at s)"; exit 1; }
    echo "ok: moved after $at s held (Hold to move: $1 s)"
}
held_for 1
# Settings › Hold to move at 3 s: held, not moving at 2 s, moving at 3 s; kept (started again, still 3 s); back to 1 s
go "set:Hold to move=3,look,island:hold,wait:island cmd move,look,island:done,look" 4.5 'island cmd move' 'island cmd move-done'
held_for 3
grep -qF '"netherflow.islandhold":"3"' "$T/p/store.json" || { echo "FAILED: Hold to move's 3 s wasn't kept"; exit 1; }
go "look,island:hold,wait:island cmd move,look,island:done,set:Hold to move=1,look" 4.5 'island cmd move' 'island cmd move-done'
held_for 3
! grep -qF '"netherflow.islandhold"' "$T/p/store.json" || { echo "FAILED: Hold to move back at 1 s should keep nothing"; exit 1; }
# Ctrl+Alt+I: moved, then done — its message, through the key's own thread, the same as the key's
go "look,island:hotkey,look,look,island:hotkey,look,look" 4 \
    'hotkey Ctrl+Alt+I not asked for (a test run)' 'island hotkey'
seq=$(awk '/^do island:hotkey / { w = 1; next } w == 1 && /^do look/ { w = 2; next } w == 2 && /   island On \|/ { printf "%s ", ($0 ~ /moving true/) ? "moving" : "done"; w = 0 }' "$T/log")
[ "$seq" = "moving done " ] || { echo "FAILED: Ctrl+Alt+I should move the island, and again end it ($seq)"; exit 1; }
# (Settings' own scroll bar went with its scrolling: its groups are pages swiped round now — tests/smoke-swipe.sh)
# a page's list has the same bar (pages.rs, through the same code): a playlist of 8 at Interface size 150 % (in a
# profile of its own: the size is kept), a press low on its track — the end —, then its thumb dragged back up
timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/uf-a" --log "$T/uf-a-log" --quit 5.5 \
    --do "set:Interface size=150%,newlist:Road songs,addall:0,list:0,look,click:814:505,look,look,look,drag:814:500:814:380,look,look" ||
    { echo "FAILED: the list page's scroll bar run"; exit 1; }
pbars=$(awk '/^do / && $2 != "look" { d = $2 } /   bars \| scroll / { s[d] = $8 } END { printf "%d %d", s["click:814:505"], s["drag:814:500:814:380"] }' "$T/uf-a-log")
read -r p1 p2 <<< "$pbars"
[ "$p1" -gt 100 ] && [ "$p2" -lt "$p1" ] || { echo "FAILED: a page's scroll bar should take a press on its track and a drag ($pbars)"; exit 1; }
echo "ok: a page's scroll bar ($pbars)"
