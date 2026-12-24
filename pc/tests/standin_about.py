# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The install count's relay, for about.rs's Count me once: as relay/worker.js answers POST /c, an empty 204 (the count
# one more). A count with anything in it (a body, a query) isn't a bare one: refused, so a test sees it.


def route(h, me, host, path, q, sent, body):
    if host != "netherflow-relay.netherflow.workers.dev" or path != "/c":
        return None
    if h.command != "POST" or body or q:
        h.answer(400, "Not a bare count", "text/plain")
    else:
        h.answer(204, b"", "text/plain")
    return True
