# ---------- What strangers can send (the relayfix part: sync.rs's swap server) ----------
# Read in by smoke.sh: it uses $EXE, $T and n from there. The rest of the part's checks are unit tests (cargo test):
# a relay saying a message of 2^64 bytes (people/relay.rs, against a stand-in relay on 127.0.0.1), another device's song
# carrying a place (sync/merge.rs, stats.rs), a removal flood on a playlist edited together (collab.rs), a link of
# 6,000 songs (people/share.rs).

# the computer's swap open (a test run's: on 127.0.0.1 alone), and fifty wrong codes sent to it at once from "the Wi-Fi",
# then more one after another till it closes: five answered as wrong codes, never a sixth; the swap closed by them; the
# app on, its steps pressed to the end
n=$((n + 1))
rm -f "$T/log-rf"
timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/rf-pc" --log "$T/log-rf" --do "swap:open=123456789012,$(for i in $(seq 30); do printf 'look,'; done)look" --quit 14 &
RF=$!
timeout 30 bash -c "until grep -q '^   swap open' '$T/log-rf' 2>/dev/null; do sleep 0.2; done" || { echo "FAILED, run $n: the computer's swap didn't open"; tail -n 20 "$T/log-rf"; exit 1; }
port=$(grep -o '^   swap open [0-9 ]* port [0-9]* on 127.0.0.1 ' "$T/log-rf" | head -n 1 | awk '{print $8}')
[ -n "$port" ] || { echo "FAILED, run $n: the swap opened elsewhere than 127.0.0.1"; exit 1; }
wrong=$(python - "$port" <<'EOF'
import socket, sys, threading, time
port = int(sys.argv[1])
def post():
    try:
        s = socket.create_connection(("127.0.0.1", port), timeout=10)
        body = b"not a library sealed with this code"
        s.sendall(b"POST /nf-sync/swap HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: %d\r\nConnection: close\r\n\r\n" % len(body) + body)
        got = b""
        while True:
            c = s.recv(4096)
            if not c:
                break
            got += c
        s.close()
        return int(got.split(b" ")[1]) if got.startswith(b"HTTP/") else None
    except (OSError, ValueError, IndexError):
        return None
came, lock = [], threading.Lock()
def one():
    r = post()
    with lock:
        came.append(r)
ts = [threading.Thread(target=one) for _ in range(50)]
for t in ts:
    t.start()
for t in ts:
    t.join()
wrong = came.count(403)
for _ in range(400):
    r = post()
    if r == 403:
        wrong += 1
    elif r == 410:
        break
    elif r is None:
        try:
            socket.create_connection(("127.0.0.1", port), timeout=2).close()
        except OSError:
            break  # (refused: the swap's closed)
        time.sleep(0.05)
print(wrong)
EOF
)
wait $RF || { echo "FAILED, run $n: the app fell over or stopped answering under fifty wrong codes at once"; tail -n 20 "$T/log-rf"; exit 1; }
[ "$wrong" = 5 ] || { echo "FAILED, run $n: $wrong answered as wrong codes, not 5"; exit 1; }
grep -qF "swap closed | status A phone tried a code that isn't this one" "$T/log-rf" || { echo "FAILED, run $n: the swap didn't close after the wrong codes"; grep -E "^(do|   swap)" "$T/log-rf" | tail -n 20; exit 1; }
echo "ok $n: fifty wrong codes at once to the swap: 5 tried, then closed, the app on"
