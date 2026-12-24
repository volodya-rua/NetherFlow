# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Settings › Update on Android, stood in for: with NETHERFLOW_UPDATE_APK naming an APK, GitHub's latest release is
# NetherFlow 9.9.9 with that APK as NetherFlow-9.9.9-android.apk (its digest GitHub's way), served a part at a time.
import hashlib, json, os

APK = os.environ.get("NETHERFLOW_UPDATE_APK", "")
NAME = "NetherFlow-9.9.9-android.apk"
DL = "/volodya-rua/NetherFlow/releases/download/v9.9.9/" + NAME
DATA = [None]


def data():
    if DATA[0] is None:
        with open(APK, "rb") as f:
            DATA[0] = f.read()
    return DATA[0]


def route(h, me, host, path, q, sent, body):
    if not APK:
        return None
    if host == "api.github.com" and path == "/repos/volodya-rua/NetherFlow/releases/latest":
        b = data()
        a = {"name": NAME, "size": len(b), "digest": "sha256:" + hashlib.sha256(b).hexdigest(), "browser_download_url": "https://github.com" + DL}
        return h.answer(200, json.dumps({"tag_name": "v9.9.9", "assets": [a]})) or True
    if host == "github.com" and path == DL:
        b, rng = data(), h.headers.get("Range", "")
        if rng.startswith("bytes="):
            x, _, y = rng[6:].partition("-")
            x, y = int(x or 0), min(int(y), len(b) - 1) if y else len(b) - 1
            return h.answer(206, b[x:y + 1], "application/octet-stream", [("Content-Range", "bytes %d-%d/%d" % (x, y, len(b)))]) or True
        return h.answer(200, b, "application/octet-stream") or True
    return None
