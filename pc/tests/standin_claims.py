# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The stand-in's answers for the claims part's runs (smoke-claims.sh):
#   - YouTube Music's own lyrics of Crystal Orchard's upload there (as left-d's answers them: its lyrics tab), for the
#     song played from Audius — its words, made up
#   - "Night Shift Stories" (standin_shows.py's, used by no other run): its Episode 6's host fails twice (404), then
#     sends it; its Episode 5's sends a sign-in page in place of the audio
import standin_left_d as LD

LD.LISTED["vid00001106"] = [(4.0 + 4 * i, x) for i, x in enumerate(["Apples falling in the orchard light", "Every branch is holding on tight",
                                                                    "Crystal orchard, crystal orchard", "Picking every hour we can"])]
ASKED = {}


def route(h, me, host, path, q, sent, body):
    if host != "media.standin.example" or not path.startswith("/night-shift/"):
        return None
    ASKED[path] = ASKED.get(path, 0) + 1
    if path == "/night-shift/6.mp3" and ASKED[path] <= 2:
        h.answer(404, "<html><body>Not found</body></html>", "text/html")
    elif path == "/night-shift/5.mp3":
        h.answer(200, "<!doctype html><html><body><h1>Sign in to listen</h1></body></html>", "text/html; charset=utf-8")
    else:
        return None  # (standin_shows.py's: the tune)
    return True
