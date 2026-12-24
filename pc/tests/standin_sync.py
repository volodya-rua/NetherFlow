# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Sync everywhere's host in the tests' stand-in for the internet (standin.py loads this file): NetherFlow's own relay as
# relay/worker.js answers a library's copy, /l/<32 hex> — kept in memory here, as the worker keeps it in storage: GET
# gives it (404 none, 410 deleted, 304 when X-Have is its version) with X-Version; PUT puts a new one on top of the
# version in X-Base (409 Changed, with the version there is, when it isn't; 403 when X-Write isn't its maker's; 413 too
# big; 429 after 20 at once, then one every 2 s), and its version goes up by one; DELETE marks it gone (204), so its other
# devices stop. A PUT's and a DELETE's bytes come here by standin_people.py's do_PUT/do_DELETE.
import hashlib, re, sys, threading, time

RELAY = "netherflow-relay.netherflow.workers.dev"
LIB = re.compile(r"/l/([0-9a-f]{32})")
LIB_MAX = 4 * 1024 * 1024
LIBS = {}  # a library's id: { v, copy, w: the write token's SHA-256, tokens, at } — or { gone: True }
LOCK = threading.Lock()


def said(h, code, words="", more=()):
    h.answer(code, words, "text/plain;charset=UTF-8", more)
    return True


# ponytail: the worker's per-address limit on writes (120 at once, then 360 an hour) isn't kept; a test never comes near it
def route(h, me, host, path, q, sent, body):
    m = LIB.fullmatch(path)
    if host != RELAY or not m:
        return None
    if h.command not in ("GET", "PUT", "DELETE"):
        return said(h, 404, "Not found")
    with LOCK:
        lib = LIBS.get(m.group(1))
        if h.command == "GET":
            if not lib:
                return said(h, 404, "Not found")
            if lib.get("gone"):
                return said(h, 410, "Gone")
            if h.headers.get("X-Have") == str(lib["v"]):
                return said(h, 304, more=[("X-Version", str(lib["v"]))])
            h.answer(200, lib["copy"], "application/octet-stream", [("Cache-Control", "no-store"), ("X-Version", str(lib["v"]))])
            return True
        token = h.headers.get("X-Write") or ""
        if not re.fullmatch(r"[0-9a-f]{64}", token):
            return said(h, 403, "Not yours")
        w = hashlib.sha256(token.encode()).hexdigest()
        if int(h.headers.get("Content-Length") or 0) > LIB_MAX:
            return said(h, 413, "Too big")
        if h.command == "PUT" and (not body or len(body) > LIB_MAX):
            return said(h, 413, "Too big")
        if lib and lib.get("gone"):
            return said(h, 410, "Gone")
        if lib and lib["w"] != w:
            return said(h, 403, "Not yours")
        if h.command == "DELETE":
            if not lib:
                return said(h, 404, "Not found")
            LIBS[m.group(1)] = {"gone": True}
            return said(h, 204)
        v = lib["v"] if lib else 0
        if str(v) != h.headers.get("X-Base"):
            return said(h, 409, "Changed", [("X-Version", str(v))])
        now = time.time() * 1000
        tokens = min(20, (lib or {}).get("tokens", 20) + (now - (lib or {}).get("at", now)) / 2000)
        if lib:
            lib["at"] = now
        if tokens < 1:
            lib["tokens"] = tokens
            return said(h, 429, "Slow down")
        LIBS[m.group(1)] = {"v": v + 1, "copy": bytes(body), "w": w, "tokens": tokens - 1, "at": now}
        return said(h, 200, more=[("X-Version", str(v + 1))])


# (standin_people.py answers every other address of the relay's, 404 as the worker does: a library's are tried here first)
_people = sys.modules["standin_people"]
_their = _people.route
_people.route = lambda h, me, host, path, q, sent, body: route(h, me, host, path, q, sent, body) or _their(h, me, host, path, q, sent, body)
