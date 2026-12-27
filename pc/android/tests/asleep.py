#!/usr/bin/env python3
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# asleep.py: how often the app wakes, and how long it works, with a song playing and the screen off, on the test
# emulator (the app installed, a debug build). The stand-in's song (a made-up tune of 230 s, made with ffmpeg) with
# timed made-up lyrics; muted. Over 60 s with the screen off: each thread's voluntary context switches and processor
# time. A build that logs "NFM: lyric ..." as a line reaches Kotlin also gets each line's time against the song's.
#   python android/tests/asleep.py --out <folder> [--serial emulator-5560]
import argparse, glob, json, os, re, shutil, subprocess, sys, time

PKG = 'io.github.volodya_rua.netherflow.native'
ACT = PKG + '/io.github.volodya_rua.netherflow.MainActivity'
F = '/data/user/0/' + PKG + '/files'
SDK = os.environ.get('ANDROID_HOME') or os.path.join(os.environ.get('LOCALAPPDATA', ''), 'Android', 'Sdk')
ADB = os.path.join(SDK, 'platform-tools', 'adb.exe' if os.name == 'nt' else 'adb')
TESTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'tests')

a = argparse.ArgumentParser()
a.add_argument('--out', required=True)
a.add_argument('--serial', default='emulator-5560')
a.add_argument('--secs', type=int, default=60)
o = a.parse_args()
if not o.serial.startswith('emulator-') or o.serial in ('emulator-5554', 'emulator-5580'):
    sys.exit('our test emulator only')
OUT = os.path.abspath(o.out); NET = os.path.join(OUT, 'standin'); os.makedirs(NET, exist_ok=True)


def adb(*args, timeout=60):
    return subprocess.run([ADB, '-s', o.serial, *args], capture_output=True, timeout=timeout).stdout.decode('utf-8', 'replace')


def sh(cmd, timeout=60):
    return adb('shell', cmd, timeout=timeout)


def threads(pid):
    """tid -> (name, wake-ups so far, processor time so far in ms)"""
    t = sh(f"run-as {PKG} sh -c 'for t in /proc/{pid}/task/*; do cat $t/stat; grep ^voluntary $t/status; done'")
    out, last = {}, None
    for line in t.splitlines():
        m = re.match(r'^(\d+) \((.*)\) (.*)$', line)
        if m:
            f = m.group(3).split()
            last = (m.group(1), m.group(2), (int(f[11]) + int(f[12])) * 10)
        elif line.startswith('voluntary') and last:
            out[last[0]] = (last[1], int(line.split()[1]), last[2])
    return out


for f in glob.glob(os.path.join(TESTS, 'standin*.py')):
    shutil.copy(f, NET)
if not os.path.exists(os.path.join(NET, 'tune.webm')):
    subprocess.run([sys.executable, '-B', '-c', "import standin; open('tune.wav', 'wb').write(standin.tune(230, 44100))"], cwd=NET, check=True)
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-i', 'tune.wav', '-ac', '2', '-ar', '48000', '-c:a', 'libopus', '-b:a', '96k', '-reserve_index_space', '40000', 'tune.webm'], cwd=NET, check=True)
    os.remove(os.path.join(NET, 'tune.wav'))

portfile = os.path.join(OUT, 'port')
if os.path.exists(portfile):
    os.remove(portfile)
SP = subprocess.Popen([sys.executable, os.path.join(NET, 'standin.py'), portfile], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env={**os.environ, 'PYTHONDONTWRITEBYTECODE': '1'})
try:
    for _ in range(50):
        if os.path.exists(portfile) and open(portfile).read().strip():
            break
        time.sleep(0.2)
    port = re.search(r'\d+$', open(portfile).read().strip()).group(0)
    adb('reverse', f'tcp:{port}', f'tcp:{port}')
    sh('am force-stop ' + PKG)
    args = os.path.join(OUT, 'args.txt')
    open(args, 'w', encoding='utf-8', newline='\n').write('\n'.join(['--mute', '--profile', F + '/t', '--net', f'http://127.0.0.1:{port}', '--log', F + '/t/run.log',
                                                                   '--do', 'set:Background quality=Off,find:crystal,look,look,look,result:0']) + '\n')
    adb('push', args, '/data/local/tmp/nf-args.txt')
    sh(f"run-as {PKG} sh -c 'rm -rf files/t; mkdir -p files/t; cat /data/local/tmp/nf-args.txt > files/args.txt'")
    sh('input keyevent 224'); sh('wm dismiss-keyguard')
    adb('logcat', '-c'); adb('logcat', '-G', '4M')
    sh('am start -n ' + ACT)
    sound = None
    for _ in range(40):
        time.sleep(1)
        sound = re.search(r'sound (\d+) ([\d.]+)', sh(f'run-as {PKG} cat files/t/run.log'))
        if sound:
            break
    if not sound:
        sys.exit('no song heard')
    time.sleep(3)
    sh('input keyevent 223')  # (the screen off)
    time.sleep(5)
    pid = sh('pidof ' + PKG).strip()
    one, t0 = threads(pid), time.time()
    time.sleep(o.secs)
    two, t1 = threads(pid), time.time()
    playing = 'state=PlaybackState {state=PLAYING(3)' in sh('dumpsys media_session') or 'state=3' in sh('dumpsys media_session')
    log = adb('logcat', '-d', '-v', 'epoch', 'NFM:V', '*:S')
    s = t1 - t0
    rows = sorted(((two[k][0], two[k][1] - one.get(k, (0, 0, 0))[1], two[k][2] - one.get(k, (0, 0, 0))[2]) for k in two), key=lambda r: -r[1])
    print(f"screen off, {s:.0f} s, playing {playing}: {sum(r[1] for r in rows) / s:.1f} wake-ups a second, {sum(r[2] for r in rows)} ms of processor time")
    for name, w, ms in rows:
        if w / s >= 0.5 or ms >= 100:
            print(f"  {name:16} {w / s:6.1f} a second {ms:6} ms")
    # (a line's time: when Kotlin had it, against when the song reached it — a line shows 0.25 s before it's sung)
    sys.path.insert(0, NET); sys.dont_write_bytecode = True
    from standin_lyrics import CRYSTAL
    start = int(sound.group(1)) / 1000 - float(sound.group(2))
    late = {}
    for line in log.splitlines():
        m = re.match(r'\s*([\d.]+)\s.*NFM\s*: lyric \["(.+?)",', line)
        if m:
            i = next((i for i, (t, text) in enumerate(CRYSTAL) if text == m.group(2) and abs(float(m.group(1)) - start - t) < 2 and i not in late), None)
            if i is not None:
                late[i] = (float(m.group(1)) - start - (CRYSTAL[i][0] - (0.25 if i else 0))) * 1000
    if late:
        v = list(late.values())
        print(f"lyric lines: {len(v)} | late by ms: mean {sum(v) / len(v):.0f}, least {min(v):.0f}, most {max(v):.0f}")
        print('  ' + ' '.join(f'{i}:{late[i]:.0f}' for i in sorted(late)))
    open(os.path.join(OUT, 'late.json'), 'w').write(json.dumps(late))
finally:
    sh('input keyevent 224'); sh('am force-stop ' + PKG)
    sh(f"run-as {PKG} sh -c 'rm -rf files/t files/args.txt'")
    adb('reverse', '--remove-all')
    SP.terminate()
