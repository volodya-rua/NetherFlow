# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The equalizer's own host for the tests' stand-in (standin.py reads it in): AutoEq's results on GitHub, as the
# Headphones row asks for them — its index of models, and each one's correction (made up: no real measurement here).
#   Testers One        measured twice: oratory1990's is the one kept (AutoEq's own order of trust)
#   Testers Two Pro    a correction with nothing in it ("no correction for these")
#   Studio Monitor 7   no file at all (a 404: "its correction didn't load")
BASE = "/jaakkopasanen/AutoEq/master/results/"
INDEX = [("Testers One", "Rtings/over-ear/Testers%20One", "Rtings"), ("Testers One", "oratory1990/over-ear/Testers%20One", "oratory1990"),
         ("Testers Two Pro", "crinacle/in-ear/Testers%20Two%20Pro", "crinacle"), ("Studio Monitor 7", "Innerfidelity/over-ear/Studio%20Monitor%207", "Innerfidelity")]
FILES = {
    "oratory1990/over-ear/Testers%20One": "Preamp: -6.2 dB\nFilter 1: ON LSC Fc 105 Hz Gain 5.5 dB Q 0.70\nFilter 2: ON PK Fc 180 Hz Gain -3.1 dB Q 0.80\n"
    "Filter 3: ON PK Fc 3200 Hz Gain 4.0 dB Q 2.00\nFilter 4: ON HSC Fc 10000 Hz Gain -2.5 dB Q 0.70\nFilter 5: OFF PK Fc 50 Hz Gain 1.0 dB Q 1.00\n",
    "Rtings/over-ear/Testers%20One": "Preamp: -1.0 dB\nFilter 1: ON PK Fc 1000 Hz Gain 1.0 dB Q 1.00\n",
    "crinacle/in-ear/Testers%20Two%20Pro": "Preamp: 0.0 dB\n",
}


def route(h, me, host, path, q, sent, body):
    if host != "raw.githubusercontent.com" or not path.startswith(BASE):
        return None
    rest = path[len(BASE):]
    if rest == "INDEX.md":
        lines = ["# Index", "", "This is a list of all the headphones and earphones."] + ["- [%s](./%s) by %s" % m for m in INDEX]
        h.answer(200, "\n".join(lines) + "\n", "text/plain; charset=utf-8")
        return True
    folder, _, name = rest.rpartition("/")
    if folder in FILES and name == folder.split("/")[-1] + "%20ParametricEQ.txt":
        h.answer(200, FILES[folder], "text/plain; charset=utf-8")
    else:
        h.answer(404, "404: Not Found", "text/plain; charset=utf-8")
    return True
