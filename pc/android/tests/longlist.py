#!/usr/bin/env python3
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# longlist.py: Edit order on a playlist of 3,000 songs, on the test emulator. The app (a debug build, installed) given a
# made-up playlist and the background standing still; Edit order tapped; the first song dragged by its handle to the foot
# of the screen and let go; pictures on the way (compare two builds' with each other). Says how long the tap took to the
# list drawn (the app's own word of the press to the screen's next picture with the handles: its janky frames too) and
# checks that the song moved in the kept playlist. Muted; its internet is the tests' stand-in alone.
#   python android/tests/longlist.py --out <folder> [--serial emulator-5560] [--songs 3000]
import argparse, json, os, re, subprocess, sys, time

PKG = 'io.github.volodya_rua.netherflow.native'
ACT = PKG + '/io.github.volodya_rua.netherflow.MainActivity'
F = '/data/user/0/' + PKG + '/files'
SDK = os.environ.get('ANDROID_HOME') or os.path.join(os.environ.get('LOCALAPPDATA', ''), 'Android', 'Sdk')
ADB = os.path.join(SDK, 'platform-tools', 'adb.exe' if os.name == 'nt' else 'adb')
STANDIN = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'tests', 'standin.py')

a = argparse.ArgumentParser()
a.add_argument('--out', required=True)
a.add_argument('--serial', default='emulator-5560')
a.add_argument('--songs', type=int, default=3000)
o = a.parse_args()
if not o.serial.startswith('emulator-') or o.serial in ('emulator-5554', 'emulator-5580'):
    sys.exit('our test emulator only')
OUT = os.path.abspath(o.out); os.makedirs(OUT, exist_ok=True)


def adb(*args, timeout=60):
    return subprocess.run([ADB, '-s', o.serial, *args], capture_output=True, timeout=timeout).stdout.decode('utf-8', 'replace')


def sh(cmd, timeout=60):
    return adb('shell', cmd, timeout=timeout)


def give(name, words):
    p = os.path.join(OUT, name)
    open(p, 'w', encoding='utf-8', newline='\n').write(words)
    adb('push', p, '/data/local/tmp/nf-' + name)
    sh(f"run-as {PKG} sh -c 'cat /data/local/tmp/nf-{name} > files/{'t/' if name == 'store.json' else ''}{name}'")


def pic(name):
    with open(os.path.join(OUT, name + '.png'), 'wb') as f:
        subprocess.run([ADB, '-s', o.serial, 'exec-out', 'screencap', '-p'], stdout=f, timeout=30)


def center(word):
    x = adb('exec-out', 'uiautomator', 'dump', '/dev/tty', timeout=60)
    for m in re.finditer(r'<node [^>]*?(?:text|content-desc)="([^"]*)"[^>]*?bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', x):
        if m.group(1).lower() == word.lower():
            x0, y0, x1, y1 = map(int, m.groups()[1:])
            return (x0 + x1) // 2, (y0 + y1) // 2
    return None


def order():
    j = json.loads(sh(f'run-as {PKG} cat files/t/store.json', timeout=120))
    return [t['trackName'] for t in j['netherflow.playlists' if 'netherflow.playlists' in j else 'netherflow.library']['playlists'][0]['tracks']]


portfile = os.path.join(OUT, 'port')
if os.path.exists(portfile):
    os.remove(portfile)
SP = subprocess.Popen([sys.executable, STANDIN, portfile], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env={**os.environ, 'PYTHONDONTWRITEBYTECODE': '1'})
try:
    for _ in range(50):
        if os.path.exists(portfile) and open(portfile).read().strip():
            break
        time.sleep(0.2)
    port = re.search(r'\d+$', open(portfile).read().strip()).group(0)
    adb('reverse', f'tcp:{port}', f'tcp:{port}')
    sh('am force-stop ' + PKG)
    sh(f"run-as {PKG} sh -c 'rm -rf files/t; mkdir -p files/t'")
    tracks = [{'trackId': f's{i}', 'trackName': f'Song {i:04d}', 'artistName': f'Artist {i % 40}', 'trackTimeMillis': 200000,
               'artworkUrl100': f'https://is1-ssl.mzstatic.com/image/thumb/c{i % 60}/100x100bb.jpg'} for i in range(1, o.songs + 1)]
    give('store.json', json.dumps({'netherflow.library': {'liked': [], 'playlists': [{'id': 'long', 'name': 'Long', 'tracks': tracks}]}}))
    give('args.txt', '\n'.join(['--mute', '--profile', F + '/t', '--net', f'http://127.0.0.1:{port}', '--do', 'agree,insta,set:Background quality=Off,list:0']) + '\n')
    sh('input keyevent 224'); sh('wm dismiss-keyguard')
    sh('am start -n ' + ACT)
    chip = None
    for _ in range(20):
        time.sleep(3)
        chip = center('Edit order')
        if chip:
            break
    if not chip:
        pic('lost')
        sys.exit('no Edit order chip (see lost.png)')
    pic('list')
    adb('logcat', '-c')
    sh(f'dumpsys gfxinfo {PKG} reset')
    sh(f'input tap {chip[0]} {chip[1]}')
    time.sleep(9)
    log = adb('logcat', '-d', '-v', 'epoch', 'NetherFlow:V', 'NFM:V', '*:S')
    at = lambda words: next((float(l.split()[0]) for l in log.splitlines() if words in l), None)
    t0, t1 = at('from Kotlin: do editorder'), at('edit drawn')
    g = sh(f'dumpsys gfxinfo {PKG} framestats')
    head, long_ms = None, 0.0
    for line in g.splitlines():
        if line.startswith('Flags,'):
            head = line.strip(',').split(',')
        elif head and re.match(r'^\d+,', line):
            row = dict(zip(head, line.strip(',').split(',')))
            long_ms = max(long_ms, (int(row['FrameCompleted']) - int(row['IntendedVsync'])) / 1e6)
    print(f"tap to drawn: {(t1 - t0) * 1000:.0f} ms" if t0 and t1 else 'tap to drawn: not timed (no "edit drawn" line)', f'| longest frame after the tap: {long_ms:.0f} ms')
    pic('edit')
    # the first row's handle: at the right end of its row, under the chips
    m = re.search(r'(\d+)x(\d+)', sh('wm size')); W, H = int(m.group(1)), int(m.group(2))
    x, y = W - 79, chip[1] + 165
    mid, foot = y + (H - 140 - y) // 2, H - 140
    sh(f'input motionevent DOWN {x} {y}')
    def go(a_, b, n=8):
        for k in range(1, n + 1):
            sh(f'input motionevent MOVE {x} {a_ + (b - a_) * k // n}')
    go(y, mid); time.sleep(0.8); pic('held-middle')
    go(mid, foot); time.sleep(0.8); pic('held-foot')
    sh(f'input motionevent UP {x} {foot}')
    time.sleep(1.5); pic('dropped')
    sh('input keyevent 3'); time.sleep(3)  # (Home: what's kept is written as the app leaves the screen)
    names = []
    for _ in range(8):
        names = order()
        if names[0] != 'Song 0001':
            break
        time.sleep(3)
    at_ = names.index('Song 0001')
    print(f"dragged: Song 0001 now at place {at_ + 1} of {len(names)}: {'ok' if at_ > 3 and len(set(names)) == o.songs else 'FAILED'}")
finally:
    sh('am force-stop ' + PKG)
    sh(f"run-as {PKG} sh -c 'rm -rf files/t files/args.txt'")
    adb('reverse', '--remove-all')
    SP.terminate()
