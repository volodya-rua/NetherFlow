#!/usr/bin/env python3
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# every.py: EVERY button of the Android app pressed, one by one, on the test emulator — never at random.
#
# HOW TO RUN (from pc/, the emulator up; emulator-5560 is the default, emulator-5554 and real phones are refused):
#   the APK: cd android && ABIS=x86_64 bash build.sh      (a debug build: app/build/outputs/apk/debug/app-debug.apk)
#   python android/tests/every.py --apk <that apk> --out <folder> --fresh      (installs it, starts a new walk)
#   python android/tests/every.py --out <folder>        (the same folder again: it carries on where it stopped)
#   python android/tests/every.py --out <folder> --against <an older run's folder>   (what's new since that run)
# Each run stops by itself after --minutes (4.5): run it again with the same --out until the report's first line says
# ALL PRESSED (exit 0; 3: not finished; 1: finished with crashes). A press takes 8-10 s; a return by starting the app
# again ~30 s, so the whole app is many runs. The report: <folder>/report.txt (and report.json); pictures in <folder>/pics.
# A debug APK only: the robot gives the app its test words through run-as (files/args.txt): muted (--mute), the
# tests' stand-in for the internet (../tests/standin.py, reached by adb reverse), a test profile of its own. While it
# runs the emulator's own proxy points nowhere (a link opened in a browser reaches no real site); put back at the end.
#
# What it does: the app started, the screen read (uiautomator: what can be pressed, held, and the sliders, found by
# the number beside them); each thing pressed once, from the same screen each time (put back by Back, or by starting
# the app again and pressing the way there); every screen and panel a press opens walked the same way, as deep as
# they go (lists scrolled to their end too). After each press: is the app still running (no crash of its own in the
# log), does it still answer (the screen read again in time), and did the press do something (the screen changed, or
# the app's core got a word from it). Presses that did nothing are listed as possible dead buttons, with a picture.
# Sliders: pressed low, middle and high. Steppers (− number +): both ends pressed.
import argparse, json, os, re, subprocess, sys, time
import xml.etree.ElementTree as ET

PKG = 'io.github.volodya_rua.netherflow.native'
ACT = PKG + '/io.github.volodya_rua.netherflow.MainActivity'
F = '/data/user/0/' + PKG + '/files'
SDK = os.environ.get('ANDROID_HOME') or os.path.join(os.environ.get('LOCALAPPDATA', ''), 'Android', 'Sdk')
ADB = os.path.join(SDK, 'platform-tools', 'adb.exe' if os.name == 'nt' else 'adb')
STANDIN = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'tests', 'standin.py')
NUM = re.compile(r'^[-+]?\d+(\.\d+)?\s?[%a-zA-Z×°]{0,4}$')  # (a slider's or a stepper's own number: Blocks.kt's said())
MAXDEPTH = 7

a = argparse.ArgumentParser()
a.add_argument('--out', required=True)
a.add_argument('--apk')
a.add_argument('--serial', default='emulator-5560')
a.add_argument('--minutes', type=float, default=4.5)
a.add_argument('--fresh', action='store_true')
a.add_argument('--against')
o = a.parse_args()
if not o.serial.startswith('emulator-') or o.serial == 'emulator-5554':
    sys.exit('an emulator only, never emulator-5554 (kept for other work) nor a real phone')
OUT = os.path.abspath(o.out); PICS = os.path.join(OUT, 'pics'); os.makedirs(PICS, exist_ok=True)
STATE = os.path.join(OUT, 'state.json')
T0 = time.time()


def adb(*args, timeout=30):
    try:
        return subprocess.run([ADB, '-s', o.serial, *args], capture_output=True, timeout=timeout).stdout.decode('utf-8', 'replace')
    except subprocess.TimeoutExpired:
        return ''


def sh(cmd, timeout=30):
    return adb('shell', cmd, timeout=timeout)


def save():
    json.dump(S, open(STATE + '.new', 'w', encoding='utf-8'), ensure_ascii=False, indent=1)
    os.replace(STATE + '.new', STATE)


# ---- the screen, as uiautomator reads it
def dump():
    for _ in range(3):
        x = adb('exec-out', 'uiautomator', 'dump', '/dev/tty', timeout=25)
        i, j = x.find('<?xml'), x.rfind('</hierarchy>')
        if i >= 0 and j > i:
            try:
                return ET.fromstring(x[i:j + 12])
            except ET.ParseError:
                pass
        time.sleep(0.6)
    return None


def text_of(n):
    t = (n.get('text') or n.get('content-desc') or '').strip()
    if t:
        return t
    return ' '.join(filter(None, ((c.get('text') or c.get('content-desc') or '').strip() for c in n.iter('node'))))[:80]


def read(root):
    """What's on the screen: things to press, the texts, the scrollables."""
    if root is None:
        return None
    W = H = 0
    ns = []
    for n in root.iter('node'):
        b = [int(v) for v in re.findall(r'-?\d+', n.get('bounds', ''))]
        if len(b) != 4:
            continue
        W, H = max(W, b[2]), max(H, b[3])
        if n.get('package') != PKG or b[2] - b[0] < 6 or b[3] - b[1] < 6:
            continue
        on = n.get('enabled') != 'false'  # (a press the app turned off — a row with nothing to do, the open page's name —: no button)
        c, lc = on and n.get('clickable') == 'true', on and n.get('long-clickable') == 'true'
        ns.append({'t': text_of(n) if (c or lc) else (n.get('text') or n.get('content-desc') or '').strip(), 'c': c, 'lc': lc,
                   'sc': n.get('scrollable') == 'true', 'ed': 'EditText' in (n.get('class') or ''), 'b': b})
    return {'ns': ns, 'W': W, 'H': H}


def norm(t):
    return re.sub(r'\d+', '#', t.replace('\n', ' '))[:48]


def sig(scr):
    """A screen's own marks: what can be pressed on it (by its words, else by where it is). Plain texts are left out:
    home's own line changes at each start."""
    W, H = scr['W'] or 1080, scr['H'] or 2400
    return sorted({norm(n['t']) if n['t'] else f"@{(n['b'][0] + n['b'][2]) * 5 // W},{(n['b'][1] + n['b'][3]) * 10 // H}" for n in scr['ns'] if n['c'] or n['lc']})


def alike(s1, s2):
    a1, a2 = set(s1), set(s2)
    return not (a1 or a2) or len(a1 & a2) / max(1, len(a1 | a2)) >= 0.75


def targets(scr):
    """Each thing to press here: ('tap'|'hold'|'slide'|'step', label, x, y, extra)."""
    out, seen = [], {}
    W = scr['W'] or 1080
    def add(kind, label, x, y, extra=None):
        k = f'{kind}:{norm(label)}'
        seen[k] = seen.get(k, 0) + 1
        out.append({'id': f'{k}#{seen[k]}', 'kind': kind, 'label': label, 'x': x, 'y': y, 'extra': extra})
    ns = scr['ns']
    big = 0.1 * W * (scr['H'] or 2400)
    def under(i):  # (a big node later in the tree over its middle: a panel, or the veil under one, drawn over it)
        b = ns[i]['b']; x, y = (b[0] + b[2]) // 2, (b[1] + b[3]) // 2
        return any(m['b'][0] <= x <= m['b'][2] and m['b'][1] <= y <= m['b'][3] and (m['b'][2] - m['b'][0]) * (m['b'][3] - m['b'][1]) >= big for m in ns[i + 1:])
    pressable = [(i, n) for i, n in enumerate(ns) if (n['c'] or n['lc']) and n['b'][3] - n['b'][1] >= 20 and n['b'][2] - n['b'][0] >= 20]
    clickables = [n for i, n in pressable if not under(i)] or [n for _, n in pressable]
    for n in clickables:
        b = n['b']; x, y = (b[0] + b[2]) // 2, (b[1] + b[3]) // 2
        label = n['t'] or f'(no words, at {x},{y})'
        if n['ed']:  # (a typed field: pressed, the keyboard comes; held, Android's own text menu: not the app's)
            add('type', label, x, y)
            continue
        if n['c']:
            add('tap', label, x, y)
        if n['lc']:
            add('hold', label, x, y)
    for n in scr['ns']:
        if n['c'] or n['lc'] or not NUM.match(n['t']):
            continue
        b = n['b']; y = (b[1] + b[3]) // 2
        if any(c['b'][1] <= y <= c['b'][3] and c['b'][0] <= b[0] <= c['b'][2] for c in clickables):
            continue  # (a number inside a button: its own words)
        side = int(W * 0.05)
        if b[2] >= W - side - 60:  # (a slider's number sits at the row's end, the line before it)
            add('slide', f'slider before "{norm(n["t"])}"', side, y, [side, b[0] - 32])
        else:  # (a stepper: − the number +)
            add('step', f'stepper at "{norm(n["t"])}"', (b[0] + b[2]) // 2, y, [b[0] - 52, b[2] + 52])
    return out


# ---- the app
def front():
    m = re.search(r'mCurrentFocus=Window\{\S+ \S+ ([^/\s}]+)', sh('dumpsys window | grep -m1 mCurrentFocus'))
    return m.group(1) if m else ''


def pid():
    return sh('pidof ' + PKG).strip()


class Log:
    """The emulator's log, followed: the app's own lines, its crashes, its not-answering."""
    def __init__(s):
        adb('logcat', '-c')
        s.path = os.path.join(OUT, 'logcat.txt')
        s.f = open(s.path, 'ab')
        s.at = s.f.tell()
        s.p = subprocess.Popen([ADB, '-s', o.serial, 'logcat', '-v', 'brief', 'NetherFlow:V', 'AndroidRuntime:E', 'ActivityManager:W',
                                'DEBUG:V', 'libc:F', '*:S'], stdout=s.f, stderr=subprocess.DEVNULL)

    def new(s):
        time.sleep(0.15)
        with open(s.path, 'rb') as f:
            f.seek(s.at); b = f.read()
        s.at += len(b)
        return b.decode('utf-8', 'replace').splitlines()

    def stop(s):
        s.p.terminate(); s.f.close()


def crashed(lines, p):
    bad = []
    for i, l in enumerate(lines):
        if 'FATAL EXCEPTION' in l and any(PKG in x for x in lines[i:i + 3]) or f'ANR in {PKG}' in l or 'panicked at' in l \
                or ('Fatal signal' in l and p and f'({p})' in l) or (l.startswith('F/DEBUG') and PKG in l):
            bad.append(l.strip())
    return bad


def start(fresh_profile):
    sh('am force-stop ' + PKG)
    words = ['--demo', '--mute', '--log', F + '/run.log', '--net', f'http://127.0.0.1:{PORT}', '--profile', F + '/every']
    tmp = os.path.join(OUT, 'args.txt')
    open(tmp, 'w', newline='\n').write('\n'.join(words) + '\n')
    adb('push', tmp, '/data/local/tmp/nf-every-args.txt')
    sh(f"run-as {PKG} sh -c '{'rm -rf files/every; ' if fresh_profile else ''}mkdir -p files; cat /data/local/tmp/nf-every-args.txt > files/args.txt'")
    sh('am start -n ' + ACT)
    last, t = None, time.time()
    time.sleep(2.5)
    while time.time() - t < 30:  # (till the start film is over: the screen read twice the same)
        hush()
        scr = read(dump())
        if scr and front() == PKG and sum(1 for n in scr['ns'] if n['c']) >= 3:  # (the start film has nothing to press)
            s = sig(scr)
            home = S['screens'].get('home')
            if s == last and (not home or alike(s, home['sig'])):
                return scr
            last = s
    return read(dump())


def hush():
    """The song paused (Android's media key): the screen reads quicker still. A press of play shows itself first."""
    sh('input keyevent KEYCODE_MEDIA_PAUSE')


def find(scr, step):
    """The thing a step pressed, on this screen: the same words, the nearest."""
    want = norm(step['label'])
    c = [n for n in scr['ns'] if (n['c'] or n['lc']) and norm(n['t'] or '') == want] if not want.startswith('(no words') else \
        [n for n in scr['ns'] if (n['c'] or n['lc']) and not n['t']]
    if not c:
        return None
    n = min(c, key=lambda n: abs((n['b'][0] + n['b'][2]) / 2 - step['x']) + abs((n['b'][1] + n['b'][3]) / 2 - step['y']))
    return (n['b'][0] + n['b'][2]) // 2, (n['b'][1] + n['b'][3]) // 2


def scroll(scr):
    s = [n for n in scr['ns'] if n['sc']]
    if not s:
        return False
    b = max(s, key=lambda n: (n['b'][2] - n['b'][0]) * (n['b'][3] - n['b'][1]))['b']
    x, y0, y1 = (b[0] + b[2]) // 2, b[1] + (b[3] - b[1]) * 4 // 5, b[1] + (b[3] - b[1]) // 4
    ys = [y0 + (y1 - y0) * k // 4 for k in range(5)]
    # (a slow finger that stops before it lifts: no fling, so the same scroll lands in the same place each time)
    sh(f'input motionevent DOWN {x} {ys[0]}; ' + ''.join(f'input motionevent MOVE {x} {y}; ' for y in ys[1:]) + f'sleep 0.4; input motionevent UP {x} {ys[-1]}')
    time.sleep(0.6)
    return True


def act(t, x=None, y=None):
    x = t['x'] if x is None else x; y = t['y'] if y is None else y
    if t['kind'] in ('tap', 'step', 'type'):
        sh(f'input tap {x} {y}')
    elif t['kind'] == 'hold':
        sh(f'input swipe {x} {y} {x} {y} 900')


def go(path):
    """Home again (Back, at most three times; else the app started again) and pressed along `path`: that screen read, or None."""
    scr = None
    if front() == PKG and S['screens'].get('home'):
        for _ in range(3):
            scr = read(dump())
            if scr is None or front() != PKG:
                scr = None; break
            if alike(sig(scr), S['screens']['home']['sig']):
                break
            sh('input keyevent 4'); time.sleep(0.8); scr = None
    if scr is None:
        scr = start(True)
    for st in path:
        if scr is None:
            return None
        if st['kind'] == 'scroll':
            if not scroll(scr):
                return None
        else:
            p = find(scr, st)
            if p is None:
                return None
            act(st, *p)
            time.sleep(1.0)
        scr = read(dump())
    return scr


def other_app(pk):
    """Another app came to the front (a link, a picker, a permission): noted, closed, ours brought back."""
    if pk and pk != PKG and 'launcher' not in pk and pk != 'com.android.systemui':
        sh('input keyevent 4'); time.sleep(0.6)
        if front() == pk:
            sh('am force-stop ' + pk)


def pic(name):
    p = os.path.join(PICS, name + '.png')
    with open(p, 'wb') as f:
        subprocess.run([ADB, '-s', o.serial, 'exec-out', 'screencap', '-p'], stdout=f, timeout=20)
    return os.path.relpath(p, OUT)


# ---- the walk
def same(t):
    return f"{t['kind']}:{norm(t['label']) if not t['label'].startswith('(no words') else ''}@{t['x'] // 24},{t['y'] // 24}"


def done_below(t, sc):
    """Pressed already: the same words in the same place on any screen; with no words, in the same place on a screen
    this one lies over (a panel over home still shows home's own buttons)."""
    where = S['pressed'].get(same(t), [])
    if not t['label'].startswith('(no words'):
        return bool(where)
    a = set(sc['sig'])
    return any(len(a & set(S['screens'][w]['sig'])) / max(1, len(a | set(S['screens'][w]['sig']))) >= 0.3 for w in where if w in S['screens'])


if o.fresh or not os.path.exists(STATE):
    S = {'screens': {}, 'queue': [], 'results': [], 'started': time.strftime('%Y-%m-%d %H:%M'), 'apk': o.apk or '(as installed)'}
else:
    S = json.load(open(STATE, encoding='utf-8'))
S.setdefault('pressed', {})
if 'debuggable' not in sh(f'run-as {PKG} echo debuggable'):
    sys.exit('the app here is not a debug build (run-as fails): install one with --apk (pc/android: bash build.sh)')
if o.apk:
    print(adb('install', '-r', o.apk, timeout=180).strip().splitlines()[-1:])

portfile = os.path.join(OUT, 'port')
if os.path.exists(portfile):
    os.remove(portfile)
SP = subprocess.Popen([sys.executable, STANDIN, portfile, os.path.join(OUT, 'standin.log')], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                      env={**os.environ, 'PYTHONDONTWRITEBYTECODE': '1'})
for _ in range(50):
    if os.path.exists(portfile) and open(portfile).read().strip():
        break
    time.sleep(0.2)
PORT = re.search(r'\d+$', open(portfile).read().strip()).group(0)
adb('reverse', f'tcp:{PORT}', f'tcp:{PORT}')
proxy = sh('settings get global http_proxy').strip()
if proxy == '127.0.0.1:9':
    proxy = 'null'  # (our own, left by a run that was stopped midway: there was none before it)
sh('settings put global http_proxy 127.0.0.1:9')
L = Log()
finished = False
try:
    if not S['screens']:
        scr = start(True)
        k = 'home'
        S['screens'][k] = {'sig': sig(scr), 'path': [], 'done': [], 'depth': 0}
        S['queue'] = [k]
        pic('screen-home')
        save()
    while S['queue'] and time.time() - T0 < o.minutes * 60:
        k = S['queue'][0]; sc = S['screens'][k]
        scr = go(sc['path'])
        if scr is None or not alike(sig(scr), sc['sig']):
            sc['unreached'] = sc.get('unreached', 0) + 1
            S['queue'].pop(0)
            if sc['unreached'] < 2:
                S['queue'].append(k)
            save(); continue
        L.new()
        while time.time() - T0 < o.minutes * 60:
            todo = [t for t in targets(scr) if t['id'] not in sc['done'] and not done_below(t, sc)]
            if not todo:
                if not sc.get('scrolled') and sum(1 for p in sc['path'] if p['kind'] == 'scroll') < 12:  # (what's below: the same screen scrolled, a screen of its own)
                    sc['scrolled'] = True
                    before = sig(scr)
                    if scroll(scr):
                        s2 = read(dump())
                        if s2 and sig(s2) != before:
                            nk = k + '>scroll'
                            S['screens'][nk] = {'sig': sig(s2), 'path': sc['path'] + [{'kind': 'scroll'}], 'done': list(sc['done']), 'depth': sc['depth'], 'parent': k}
                            S['queue'].append(nk)
                S['queue'].pop(0); save()
                break
            t = todo[0]
            p0 = pid(); before = sig(scr)
            res = {'screen': k, 'kind': t['kind'], 'what': t['label'], 'at': [t['x'], t['y']]}
            spots = []
            if t['kind'] == 'slide':
                x0, x1 = t['extra']
                spots = [(f, x0 + 21 + int((x1 - x0 - 42) * f), t['y']) for f in (0.1, 0.5, 0.9)]
            elif t['kind'] == 'step':
                spots = [('−', t['extra'][0], t['y']), ('+', t['extra'][1], t['y'])]
            else:
                spots = [(None, t['x'], t['y'])]
            said, lines = [], []
            L.new()  # (what came before this press is not its doing)
            for f, x, y in spots:
                act(dict(t, kind='tap') if t['kind'] in ('slide', 'step') else t, x, y)
                time.sleep(1.0)
                lines += L.new()
            after_root = dump(); after = read(after_root)
            lines += L.new()
            said = [w for w in (l.split('from Kotlin: ', 1)[1].strip() for l in lines if 'from Kotlin: ' in l) if w.split(' ')[0] not in ('shown', 'route', 'hello', 'key')]
            pk = front(); p1 = pid()
            keyboard = 'mInputShown=true' in sh('dumpsys input_method | grep -m1 mInputShown')
            bad = crashed(lines, p0)
            if bad or not p1 or p1 != p0:
                res['result'] = 'CRASH' if bad else 'app closed' if not p1 else 'app started over'
                res['log'] = bad[:6]
                res['pic'] = pic(f'crash-{len(S["results"])}')
            elif after is None:
                res['result'] = 'NOT ANSWERING'
                res['pic'] = pic(f'stuck-{len(S["results"])}')
            elif pk != PKG and pk:
                res['result'] = 'opened ' + pk
                other_app(pk)
            else:
                s2 = sig(after)
                if s2 != before:
                    res['result'] = 'changed'
                    known = next((kk for kk, v in S['screens'].items() if alike(v['sig'], s2)), None)
                    if known is None and sc['depth'] < MAXDEPTH:
                        nk = f'{k}>{t["id"][:40]}'
                        S['screens'][nk] = {'sig': s2, 'path': sc['path'] + [t], 'done': [], 'depth': sc['depth'] + 1}
                        S['queue'].append(nk)
                        res['opened'] = nk
                        pic('screen-' + re.sub(r'[^\w-]+', '_', nk)[-80:])
                    elif known:
                        res['opened'] = known
                elif said:
                    res['result'] = 'told the core'
                elif keyboard:
                    res['result'] = 'keyboard shown'
                    sh('input keyevent 4'); time.sleep(0.5)
                    after = read(dump())
                else:
                    res['result'] = 'DEAD?'
                    res['pic'] = pic(f'dead-{len(S["results"])}')
            if said:
                res['core'] = said[:4]
            S['results'].append(res); sc['done'].append(t['id']); S['pressed'].setdefault(same(t), []).append(k)
            print(f"{time.strftime('%H:%M:%S')} {k} | {t['kind']} {t['label'][:50]!r}: {res['result']}", flush=True)
            # back to the same screen: Back, else the app started again and pressed the way here
            hush()
            scr = read(dump()) if res['result'].startswith('opened') and front() == PKG else after if p1 and front() == PKG else None
            if scr is None or not alike(sig(scr), sc['sig']):
                scr = None
                for _ in range(2):  # (a keyboard first, then the page)
                    if not p1 or front() != PKG:
                        break
                    sh('input keyevent 4'); time.sleep(0.8)
                    scr = read(dump())
                    if scr is not None and alike(sig(scr), sc['sig']):
                        break
                    if scr is not None and S['screens'].get('home') and alike(sig(scr), S['screens']['home']['sig']):
                        break  # (home: never Back from there, it leaves the app)
                if scr is None or not alike(sig(scr), sc['sig']):
                    scr = go(sc['path'])
                    if scr is None or not alike(sig(scr), sc['sig']):
                        save(); break
            save()
    finished = not S['queue']
finally:
    L.stop()
    sh('settings put global http_proxy ' + (proxy if proxy not in ('', 'null') else ':0'))
    if proxy in ('', 'null'):
        sh('settings delete global http_proxy')
    sh('am force-stop ' + PKG)
    adb('reverse', '--remove', f'tcp:{PORT}')
    SP.terminate()
    save()

# ---- the report
R = S['results']
count = lambda w: sum(1 for r in R if r['result'] == w)
dead = [r for r in R if r['result'] == 'DEAD?']
bad = [r for r in R if r['result'] in ('CRASH', 'app closed', 'app started over', 'NOT ANSWERING')]
opened = [r for r in R if r['result'].startswith('opened ')]
lines = [f'every.py — {S["started"]}, {S["apk"]}', 'ALL PRESSED' if finished else f'NOT FINISHED: {len(S["queue"])} screens still to walk (run it again with the same --out)',
         f'screens seen {len(S["screens"])} | presses {len(R)} | changed the screen {count("changed")} | told the core {count("told the core")} | '
         f'possible dead {len(dead)} | crashes, closes, stuck {len(bad)} | other apps opened {len(opened)}',
         f'sliders {sum(1 for r in R if r["kind"] == "slide")} | steppers {sum(1 for r in R if r["kind"] == "step")} | held {sum(1 for r in R if r["kind"] == "hold")}', '']
for title, rs in (('CRASHES, CLOSES, NOT ANSWERING', bad), ('POSSIBLE DEAD BUTTONS (nothing changed, nothing told the core)', dead), ('OTHER APPS OPENED', opened)):
    lines.append(title + (':' if rs else ': none'))
    lines += [f'  {r["screen"]} | {r["kind"]} {r["what"][:60]!r} at {r["at"]}' + (f' -> {r["pic"]}' if r.get('pic') else '') + (f' {r.get("log")}' if r.get('log') else '') + (f' ({r["result"]})' if title.startswith('OTHER') or title.startswith('CRASH') else '') for r in rs]
unreached = [k for k, v in S['screens'].items() if v.get('unreached', 0) >= 2]
lines.append('SCREENS NOT REACHED AGAIN: ' + (', '.join(unreached) if unreached else 'none'))
if o.against:
    old = json.load(open(os.path.join(o.against, 'state.json'), encoding='utf-8'))['results']
    key = lambda r: (r['screen'], r['kind'], norm(r['what']))
    was = {key(r): r['result'] for r in old}
    new_bad = [r for r in R if r['result'] in ('DEAD?', 'CRASH', 'app closed', 'app started over', 'NOT ANSWERING') and was.get(key(r)) != r['result']]
    lines.append(f'AGAINST {o.against}: {len(new_bad)} new' + ''.join(f'\n  {r["screen"]} | {r["what"][:60]!r}: {r["result"]} (was {was.get(key(r), "not pressed")})' for r in new_bad))
open(os.path.join(OUT, 'report.txt'), 'w', encoding='utf-8').write('\n'.join(lines) + '\n')
json.dump({'finished': finished, 'dead': dead, 'bad': bad, 'opened': opened, 'presses': len(R), 'screens': len(S['screens'])},
          open(os.path.join(OUT, 'report.json'), 'w', encoding='utf-8'), ensure_ascii=False, indent=1)
print('\n'.join(lines))
sys.exit(0 if finished and not bad else 3 if not finished else 1)
