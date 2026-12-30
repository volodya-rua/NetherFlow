# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Settings › Update (update.rs) ----------
# Read in by smoke.sh: its $EXE and $T. GitHub here is a stand-in of this file's own on 127.0.0.1 (the latest release's
# answer, its files, a download's redirect as GitHub's, in ranges) — never the real one. The app runs from a copy in $T
# (what it downloads lands beside it); the swap on another copy there. UPD_SHOTS=<folder>: pictures of the row's states.
U="$T/upd"
MINE=$(grep -m1 '^version' "${CARGO_TOML:-Cargo.toml}" | cut -d'"' -f2) # (this app's own version, as the row says it)
mkdir -p "$U/files" "$U/app" "$U/swap"
cp "$EXE" "$U/app/NetherFlow.exe" || { echo "FAILED: the app wasn't copied for the update's runs"; exit 1; }
cat > "$U/serve.py" <<'EOF'
import http.server, os, sys, time
root, portfile = sys.argv[1], sys.argv[2]
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass
    def answer(self, code, b, kind, extra=()):
        self.send_response(code)
        self.send_header('Content-Type', kind)
        self.send_header('Content-Length', str(len(b)))
        for k, v in extra:
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(b)
    def do_GET(self):
        p = self.path
        with open(os.path.join(root, 'asked.log'), 'a') as f:
            f.write('%s | %s | %s | %s\n' % (p, self.headers.get('User-Agent', '-'), self.headers.get('Accept', '-'), self.headers.get('Range', '-')))
        if p == '/api.github.com/repos/volodya-rua/NetherFlow/releases/latest':
            return self.answer(200, open(os.path.join(root, 'latest.json'), 'rb').read(), 'application/json')
        if p.startswith('/github.com/volodya-rua/NetherFlow/releases/download/'):
            return self.answer(302, b'', 'text/plain', [('Location', 'http://127.0.0.1:%d/objects/%s' % (self.server.server_port, p.rsplit('/', 1)[1]))])
        if p.startswith('/objects/'):
            fp = os.path.join(root, 'files', p[len('/objects/'):])
            if not os.path.isfile(fp):
                return self.answer(404, b'Not Found', 'text/plain')
            b = open(fp, 'rb').read()
            r = self.headers.get('Range', '')
            if os.path.exists(os.path.join(root, 'slow')):
                time.sleep(0.6)
            if r.startswith('bytes='):
                a, _, z = r[6:].partition('-')
                a, z = int(a), min(int(z or len(b) - 1), len(b) - 1)
                return self.answer(206, b[a:z + 1], 'application/octet-stream', [('Content-Range', 'bytes %d-%d/%d' % (a, z, len(b)))])
            return self.answer(200, b, 'application/octet-stream')
        self.answer(404, b'Not Found', 'text/plain')
class S(http.server.ThreadingHTTPServer):
    def handle_error(self, request, client_address):
        if not isinstance(sys.exc_info()[1], ConnectionError):  # (the app closed while a file was coming: not a fault)
            super().handle_error(request, client_address)
s = S(('127.0.0.1', 0), H)
open(portfile, 'w').write(str(s.server_port))
s.serve_forever()
EOF
# the latest release as GitHub's API answers it: up_rel <tag> <its file: digest | sums | bad | none | old>
# (<its file>.br there in files/: listed too, the packed one)
cat > "$U/rel.py" <<'EOF'
import hashlib, json, os, sys
root, tag, how = sys.argv[1], sys.argv[2], sys.argv[3]
v = tag.lstrip('v')
name = 'NetherFlow-%s-windows-x64.exe' % v
f = os.path.join(root, 'files', name)
if not os.path.exists(f):
    open(f, 'wb').write(os.urandom(3 * 1024 * 1024 + 12345))
b = open(f, 'rb').read()
sha = hashlib.sha256(b).hexdigest()
url = lambda n: 'https://github.com/volodya-rua/NetherFlow/releases/download/%s/%s' % (tag, n)
exe = {'name': name, 'size': len(b), 'browser_download_url': url(name)}
if how == 'digest':
    exe['digest'] = 'sha256:' + sha
if how == 'bad':
    exe['digest'] = 'sha256:' + hashlib.sha256(b'something else').hexdigest()
assets = [{'name': 'NetherFlow-Setup-%s.exe' % v, 'size': 9, 'browser_download_url': url('NetherFlow-Setup-%s.exe' % v)}]
if how != 'old':
    assets.append(exe)
    if os.path.exists(f + '.br'):
        assets.append({'name': name + '.br', 'size': os.path.getsize(f + '.br'), 'browser_download_url': url(name + '.br')})
if how == 'sums':
    open(os.path.join(root, 'files', 'SHA256SUMS'), 'w').write('%s  NetherFlow-Setup-%s.exe\n%s *%s\n' % ('0' * 64, v, sha, name))
    assets.append({'name': 'SHA256SUMS', 'size': 200, 'browser_download_url': url('SHA256SUMS')})
said = "Which one?\r\n\r\n## What's new in %s\r\n\r\n### New\r\n\r\n- **A thing:** it works\r\n\r\n### Fixed\r\n\r\n- **One:** a\r\n- **Two:** b\r\n\r\nThe full notes\r\n- **not this:** c" % v
json.dump({'tag_name': tag, 'name': 'NetherFlow ' + v, 'assets': assets, 'body': said}, open(os.path.join(root, 'latest.json'), 'w'))
print(sha)
EOF
up_rel() { python -I "$U/rel.py" "$U" "$1" "$2" > "$U/sha" || { echo "FAILED: the stand-in's release wasn't made"; exit 1; }; }
up_rel v0.2.0 digest
python -I "$U/serve.py" "$U" "$U/port" &
UPSERVE=$!
trap 'kill $UPSERVE 2>/dev/null; kill $STANDIN 2>/dev/null; rm -rf "$T"' EXIT
timeout 10 bash -c "until [ -s '$U/port' ]; do sleep 0.1; done" || { echo "FAILED: the update's stand-in didn't start"; exit 1; }
UNET="--net http://127.0.0.1:$(cat "$U/port")"
# (an update put in place as the copy closed: the copy, kept as its .old, put back for the next runs)
up_back() {
    for i in $(seq 60); do mv -f "$U/app/NetherFlow.exe.old" "$U/app/NetherFlow.exe" 2>/dev/null && return; sleep 0.5; done
    echo "FAILED: the app's copy couldn't be put back"
    exit 1
}
# up_go <profile> <presses> <seconds> <picture@seconds or -> <what the log must say>… (each run from the copy, in Settings'
# plain list; with UPD_SHOTS, a run for the picture first — a picture closes the window)
up_go() {
    local prof="$1" acts="$2" secs="$3" pic="$4"
    shift 4
    n=$((n + 1))
    [ -n "$UPD_SHOTS" ] && [ "$pic" != - ] && timeout 180 "$U/app/NetherFlow.exe" --offscreen --mute --demo --size 1280x800 --profile "$U/$prof-pic" ${UNET} --do "$acts" \
        --shot "$UPD_SHOTS/update-${pic%@*}.png" --at "${pic##*@}" --quit "$secs"
    [ -e "$U/app/NetherFlow.exe.old" ] && up_back # (the picture's run put what it got in place as it closed)
    rm -f "$U/log"
    timeout 180 "$U/app/NetherFlow.exe" --offscreen --mute --demo --size 1280x800 --profile "$U/$prof" --log "$U/log" ${UNET} --do "$acts" --quit "$secs" ||
        { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; tail -n 20 "$U/log"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$U/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do|update|notify|   update|said)" "$U/log" | tail -n 30; exit 1; }
    done
    echo "ok $n: update: $acts"
}

# the row before it's asked; then asked: this version is the latest
up_go u1 "settings,look" 2.5 idle@2 "   update Check for updates | You have NetherFlow $MINE. Updates come from GitHub."
up_go u1 "settings,set:Update=,wait:update latest,look" 4 latest@3.5 'update checking' "update latest ($MINE)" "   update Check again | You have the latest ($MINE)."
grep -qF '/api.github.com/repos/volodya-rua/NetherFlow/releases/latest | NetherFlow | application/vnd.github+json' "$U/asked.log" ||
    { echo "FAILED, run $n: the check didn't ask as it should (its User-Agent and Accept)"; cat "$U/asked.log"; exit 1; }
# a newer release without this app's own file (the current app's, like 1.6.5): nothing to get — the latest
up_rel v9.9.7 old
up_go u1 "settings,set:Update=,wait:update latest,look" 3 - "update latest ($MINE)" '   update Check again |'
# a newer one with it: found, got in ranges by GitHub's redirect, checked by GitHub's digest — Restart to finish; never
# restarted for, put in place as the app closes (not started: the one before kept as .old, deleted at the next start)
up_rel v9.9.9 digest
touch "$U/slow"
up_go u1 "settings,look,set:Update=,wait:update found,look,set:Update=,wait:update got,look" 12 getting@3.6 'update found 9.9.9 (3158073 bytes, digest)' \
    "   news - | box $MINE | New" '   news - | box 9.9.9 | New 1 | Fixed 2' \
    "   update Get NetherFlow 9.9.9 (3.2 MB) | NetherFlow 9.9.9 is out (you have $MINE)." 'update getting 9.9.9' '   update Getting… ' \
    'update got 9.9.9: size and SHA-256 checked' '   update Restart to finish | Downloaded and checked.' 'update 9.9.9 put in place as the app closed'
rm -f "$U/slow"
cmp -s "$U/app/NetherFlow.exe" "$U/files/NetherFlow-9.9.9-windows-x64.exe" && cmp -s "$U/app/NetherFlow.exe.old" "$EXE" && [ ! -e "$U/app/NetherFlow.exe.new" ] ||
    { echo "FAILED, run $n: what was got isn't the release's file, or it wasn't put in place as the app closed"; ls -la "$U/app"; exit 1; }
[ "$(grep -c '/objects/NetherFlow-9.9.9-windows-x64.exe | .* | bytes=' "$U/asked.log")" -ge 4 ] || { echo "FAILED, run $n: not got in ranges"; grep objects "$U/asked.log"; exit 1; }
echo "ok: the new one is the release's file, byte for byte, got a megabyte at a time, put in place as the app closed"
up_back
# (pictures of the found one, and of the got one)
[ -n "$UPD_SHOTS" ] && up_go u1 "settings,set:Update=,wait:update found,look" 3.5 ready@3.2 'update found 9.9.9'
[ -n "$UPD_SHOTS" ] && up_go u1 "settings,set:Update=,wait:update found,set:Update=,wait:update got,look" 5 got@4.6 'update got 9.9.9' && up_back
# no digest from the API: its line in the release's SHA256SUMS
up_rel v9.9.9 sums
up_go u1 "settings,set:Update=,wait:update found,set:Update=,wait:update got" 4.5 - 'update found 9.9.9 (3158073 bytes, SHA256SUMS)' 'update got 9.9.9: size and SHA-256 checked' \
    'update 9.9.9 put in place as the app closed'
up_back
# closed while it's still coming: nothing put in place — NetherFlow.exe as it was
touch "$U/slow"
up_go u1 "settings,set:Update=,wait:update found,set:Update=,wait:update getting" 3 - 'update getting 9.9.9'
rm -f "$U/slow"
cmp -s "$U/app/NetherFlow.exe" "$EXE" && [ ! -e "$U/app/NetherFlow.exe.old" ] && ! grep -q 'update got\|as the app closed' "$U/log" ||
    { echo "FAILED, run $n: one still coming was put in place"; grep -E '^(do|update)' "$U/log"; ls -la "$U/app"; exit 1; }
rm -f "$U/app/NetherFlow.exe.new"
echo "ok $n: update: closed while it's still coming, nothing put in place"
# got and checked, then changed before the app closes (by whatever): never put in place, deleted
n=$((n + 1))
rm -f "$U/log"
timeout 180 "$U/app/NetherFlow.exe" --offscreen --mute --demo --size 1280x800 --profile "$U/u1" --log "$U/log" ${UNET} --do "settings,set:Update=,wait:update found,set:Update=,wait:update got,look,look,look,look,look,look" --quit 6 &
UPAPP=$!
for i in $(seq 300); do grep -q 'update got 9.9.9' "$U/log" 2>/dev/null && break; sleep 0.1; done
printf 'X' >> "$U/app/NetherFlow.exe.new"
wait $UPAPP || { echo "FAILED, run $n: the app stopped answering or fell over (a changed one)"; exit 1; }
grep -qF "update not put in place as the app closed: the new file didn't match, so it was deleted" "$U/log" && cmp -s "$U/app/NetherFlow.exe" "$EXE" &&
    [ ! -e "$U/app/NetherFlow.exe.new" ] && [ ! -e "$U/app/NetherFlow.exe.old" ] ||
    { echo "FAILED, run $n: one changed since it was checked was put in place, or kept"; grep -E '^(do|update)' "$U/log"; ls -la "$U/app"; exit 1; }
echo "ok $n: update: one changed since it was checked never put in place as the app closed, deleted"
# the release's packed one (.br, tools/pack_br.js): downloaded in its place, unpacked, and the program checked and put
# in place byte for byte; cut short, another program inside, or listed and not there: the plain one, in the same press,
# nothing said. (A made-up program that packs to about 2 MB: more than one range.)
V="$U/files/NetherFlow-9.8.0-windows-x64.exe"
python -I -c "import os,sys; open(sys.argv[1],'wb').write(os.urandom(2<<20)+bytes(4<<20))" "$V" && node "${PACK_BR:-../tools/pack_br.js}" "$V" &&
    cp "$V.br" "$U/good.br" && python -I -c "import sys; b=open(sys.argv[1],'rb').read(); open(sys.argv[2],'wb').write(b'n'+b[1:])" "$V" "$U/other" &&
    node "${PACK_BR:-../tools/pack_br.js}" "$U/other" || { echo "FAILED: the packed one wasn't made"; exit 1; }
# up_br <what's in files/ as .br: good | cut | other | gone>
up_br() {
    cp "$U/good.br" "$V.br"
    [ "$1" = cut ] && truncate -s -1000 "$V.br"
    [ "$1" = other ] && cp "$U/other.br" "$V.br"
    up_rel v9.8.0 digest
    [ "$1" = gone ] && rm "$V.br"
    rm -f "$U/asked.log"
    up_go u1 "settings,set:Update=,wait:update found,set:Update=,wait:update got,look" 6 - 'update found 9.8.0 (6291456 bytes, digest)' \
        'update got 9.8.0: size and SHA-256 checked' '   update Restart to finish | Downloaded and checked.' 'update 9.8.0 put in place as the app closed'
    cmp -s "$U/app/NetherFlow.exe" "$V" || { echo "FAILED, run $n: the program in place isn't the release's (packed: $1)"; exit 1; }
    up_back
    br=$(grep -c '^/objects/NetherFlow-9.8.0-windows-x64.exe.br ' "$U/asked.log")
    plain=$(grep -c '^/objects/NetherFlow-9.8.0-windows-x64.exe ' "$U/asked.log")
}
up_br good
[ "$br" -ge 2 ] && [ "$plain" = 0 ] || { echo "FAILED, run $n: not got by the packed one alone ($br, $plain)"; grep objects "$U/asked.log"; exit 1; }
for how in cut other gone; do
    up_br $how
    [ "$br" -ge 1 ] && [ "$plain" -ge 6 ] || { echo "FAILED, run $n: a $how packed one didn't end in the plain one ($br, $plain)"; grep objects "$U/asked.log"; exit 1; }
done
echo "ok: the packed one unpacked to the release's program; cut short, wrong or missing: the plain one, in the same press"
# a wrong checksum: refused, deleted, said plainly
up_rel v9.9.9 bad
up_go u1 "settings,set:Update=,wait:update found,set:Update=,wait:update refused,look" 5 refused@4.6 \
    "update refused: the download wasn't the right file, so it was deleted" \
    "   update Try again | You have NetherFlow $MINE. Couldn't update: the download wasn't the right file, so it was deleted."
[ ! -e "$U/app/NetherFlow.exe.new" ] || { echo "FAILED, run $n: the refused download was kept"; exit 1; }
# no checksum at all: never downloaded
up_rel v9.9.9 none
rm -f "$U/asked.log"
up_go u1 "settings,set:Update=,wait:update found,set:Update=,wait:update refused" 4.5 - "update refused: the release can't be checked, so it wasn't downloaded"
! grep -q objects "$U/asked.log" && [ ! -e "$U/app/NetherFlow.exe.new" ] || { echo "FAILED, run $n: downloaded without a checksum"; exit 1; }
# GitHub unreachable: said plainly (Windows tries a refused connection again for a second or two: Checking… meanwhile)
[ -n "$UPD_SHOTS" ] && UNET="--net http://127.0.0.1:9" up_go u1 "settings,set:Update=,look" 3 checking@2.6 'update checking'
UNET="--net http://127.0.0.1:9" up_go u1 "settings,set:Update=,wait:update error,look" 6 error@5.6 \
    "update error: GitHub couldn't be reached (check the connection)" "   update Try again | You have NetherFlow $MINE. Couldn't update: GitHub couldn't be reached (check the connection)."
# a folder that can't be written (here: a folder where the new one would go): the release page instead
up_rel v9.9.9 digest
mkdir -p "$U/app/NetherFlow.exe.new"
up_go u1 "settings,set:Update=,wait:update found,look,set:Update=,look" 4 place@3 '   update Open the release page | NetherFlow 9.9.9 is out. It can'"'"'t update in this folder' \
    'open https://github.com/volodya-rua/NetherFlow/releases/latest'
rmdir "$U/app/NetherFlow.exe.new"

# the quiet check: a newer one told once — the system's notification (the window isn't in front), clicked: Settings,
# at the Update row (Settings open on another of its pages: swiped round to the one with it — swipe.rs)
up_go q1 "settings,set:Settings=Advanced,page:Basics,look,updquiet,wait:update found,island:clicked:update,look,look" 5 - \
    'update checking quietly' 'notify NetherFlow 9.9.9 is out | Click to update it in Settings | update' 'notify clicked update' '   update Get NetherFlow 9.9.9 (3.2 MB)'
far=$(sed -n '/^do island:clicked:update/q;p' "$U/log" | grep -F '   swipe settings |' | tail -1)
last=$(grep -F '   swipe settings |' "$U/log" | tail -1)
echo "$far" | grep -qE ' Basics \| pos' && echo "$last" | grep -qE ' Updates \| pos' || { echo "FAILED, run $n: Settings wasn't brought to the Update row's page (on \"$far\", then \"$last\")"; exit 1; }
up_go q1 "updquiet" 2 - 'update quiet check skipped: checked within 20 hours'
! grep -q '^notify' "$U/log" || { echo "FAILED, run $n: told twice"; exit 1; }
# Update notifications Off: a word in the app instead
up_go q2 "set:Update notifications=Off,updquiet,wait:update found" 3.5 - 'update said NetherFlow 9.9.9 is out | Settings › Update'
! grep -q '^notify' "$U/log" || { echo "FAILED, run $n: a notification while they're off"; exit 1; }
# offline: not tried
UNET= up_go q3 "updquiet" 2 - 'update quiet check skipped: offline'
# by itself, 12 s after the start (a run without the pretend songs: theirs, every other part's tests, never look by
# themselves)
n=$((n + 1))
rm -f "$U/log"
timeout 180 "$U/app/NetherFlow.exe" --offscreen --mute --size 1280x800 --profile "$U/q4" --log "$U/log" ${UNET} --quit 14 ||
    { echo "FAILED, run $n: the app stopped answering or fell over (no pretend songs)"; tail -n 20 "$U/log"; exit 1; }
grep -q 'update checking quietly' "$U/log" && grep -q 'notify NetherFlow 9.9.9 is out' "$U/log" ||
    { echo "FAILED, run $n: no quiet check by itself"; grep -E '^(update|notify)' "$U/log"; exit 1; }
echo "ok $n: update: the quiet check by itself, 12 s after the start"
up_go q5 "look" 14 - 'do look'
! grep -q 'update checking' "$U/log" || { echo "FAILED, run $n: a pretend songs' run looked by itself"; exit 1; }
# Settings opened (a run without the pretend songs): looked for 300 ms on, as the current app does — once; opened
# again within the hour of "up to date", not again
up_rel v0.2.0 digest
n=$((n + 1))
rm -f "$U/log"
timeout 180 "$U/app/NetherFlow.exe" --offscreen --mute --size 1280x800 --profile "$U/q6" --log "$U/log" ${UNET} --do "settings,wait:update latest,back,look,settings,look,look,look" --quit 4 ||
    { echo "FAILED, run $n: the app stopped answering or fell over (Settings opened)"; tail -n 20 "$U/log"; exit 1; }
[ "$(grep -c '^update checking$' "$U/log")" = 1 ] && grep -qF "update latest ($MINE)" "$U/log" && ! grep -q 'update checking quietly' "$U/log" ||
    { echo "FAILED, run $n: Settings opened didn't look once, as the current app does"; grep -E '^(do|update)' "$U/log"; exit 1; }
echo "ok $n: update: Settings opened looks once, not again within the hour"
up_rel v9.9.9 digest

# the swap, on a copy: the new one (here the app itself, a mark at its end) in place, started with the same arguments;
# the one before deleted at that start
S="$U/swap"
cp "$EXE" "$S/NetherFlow.exe" && cp "$EXE" "$S/NetherFlow.exe.new" && printf 'NEW' >> "$S/NetherFlow.exe.new" || { echo "FAILED: the swap's copy wasn't made"; exit 1; }
was=$(stat -c %s "$S/NetherFlow.exe")
# (a .new that isn't the file that was checked — changed since, by whatever: never put in place, deleted)
n=$((n + 1))
timeout 180 "$S/NetherFlow.exe" --offscreen --mute --net 127.0.0.1:9 --quit 3 --log "$S/log0" --do "updswap:$(printf '%064d' 0)" || { echo "FAILED, run $n: the unchecked swap's run fell over"; exit 1; }
grep -q "update swap failed: the new file didn't match, so it was deleted" "$S/log0" && [ ! -e "$S/NetherFlow.exe.new" ] && [ ! -e "$S/NetherFlow.exe.old" ] && [ "$(stat -c %s "$S/NetherFlow.exe")" = "$was" ] ||
    { echo "FAILED, run $n: a new one that isn't the checked file was put in place, or kept"; grep -E '^(do|update)' "$S/log0"; ls -la "$S"; exit 1; }
echo "ok $n: update: a new one that isn't the checked file never put in place, deleted"
cp "$EXE" "$S/NetherFlow.exe.new" && printf 'NEW' >> "$S/NetherFlow.exe.new" || { echo "FAILED: the swap's copy wasn't made"; exit 1; }
n=$((n + 1))
timeout 180 "$S/NetherFlow.exe" --offscreen --mute --net 127.0.0.1:9 --quit 3 --log "$S/log" --do "updswap:$(sha256sum "$S/NetherFlow.exe.new" | cut -c1-64)" || { echo "FAILED, run $n: the swap's run fell over"; exit 1; }
# (the restarted one's start deletes the .old; its own presses come a moment later)
for i in $(seq 120); do grep -q 'update old deleted' "$S/log" 2>/dev/null && [ ! -e "$S/NetherFlow.exe.old" ] && grep -q 'update swap failed' "$S/log" && break; sleep 0.5; done
grep -q 'update swapped: restarting' "$S/log" && grep -q 'update old deleted' "$S/log" && [ ! -e "$S/NetherFlow.exe.old" ] && [ ! -e "$S/NetherFlow.exe.new" ] ||
    { echo "FAILED, run $n: the swap or the restart's clean-up"; cat "$S/log" | grep -E '^(do|update)'; ls -la "$S"; exit 1; }
[ "$(stat -c %s "$S/NetherFlow.exe")" = $((was + 3)) ] || { echo "FAILED, run $n: NetherFlow.exe isn't the new one"; exit 1; }
grep -q 'update swap failed: there'"'"'s no new one to put in place' "$S/log" || { echo "FAILED, run $n: the restarted one didn't run (its own updswap)"; exit 1; }
# (the restarted one's own 3 s: gone once its file can be deleted)
for i in $(seq 120); do rm -f "$S/NetherFlow.exe" 2>/dev/null && break; sleep 0.5; done
[ ! -e "$S/NetherFlow.exe" ] || { echo "FAILED, run $n: the restarted one didn't end"; exit 1; }
echo "ok $n: update: swapped on a copy, restarted with the same arguments, the one before deleted"
kill $UPSERVE 2>/dev/null
