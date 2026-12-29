# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Voice control's own host for the tests' stand-in (standin.py reads it in): Hugging Face, where the voice pack's files
# come from (Moonshine Tiny, Standard, and Base, Sharper; Whisper base.en, Lyrics timing), a part at a time as the app asks. Each is the real file where
# one is on this computer already (NETHERFLOW_VOICE_FILES: its tiny/ and base/ folders, laid out as on Hugging Face —
# nothing is ever downloaded for a test), or else noughts of its size; "fakevoice" (--net <stand-in>/fakevoice) always
# serves noughts: a pack that isn't what it should be, which the app must refuse. "shakyvoice": the real files over a
# connection that breaks — now and then it hangs up with half of a part sent, with nothing said, or says it's busy.
import os

SIZES = {
    "/onnx-community/moonshine-tiny-ONNX/resolve/a6da1241cd305dcd64eab1edbd615f2bb9aabb95/": ("tiny", {"onnx/encoder_model_int8.onnx": 7919835, "onnx/decoder_model_merged_int8.onnx": 20189512, "tokenizer.json": 3761754}),
    "/onnx-community/moonshine-base-ONNX/resolve/b1e9b6aae3c3c7298f10c3798393fdf38e8fbbad/": ("base", {"onnx/encoder_model_int8.onnx": 20488801, "onnx/decoder_model_merged_int8.onnx": 42427261, "tokenizer.json": 3761754}),
    # (Settings › Lyrics timing's Whisper base.en: its files lie flat in NETHERFLOW_VOICE_FILES itself, as the current app keeps them)
    "/onnx-community/whisper-base.en/resolve/51eefc0af78b103839eda9e7e4f4186acc6517fe/": ("", {"onnx/encoder_model_quantized.onnx": 23201320, "onnx/decoder_model_merged_quantized.onnx": 53692803, "vocab.json": 999186, "merges.txt": 456318, "generation_config.json": 1556}),
}
HERE = os.environ.get("NETHERFLOW_VOICE_FILES") or os.path.join(os.path.expanduser("~"), "netherflow-test-files", "voice")
KEPT = {}
ASKED = []


def data(sub, name, size, fake):
    if fake:
        return bytes(size)
    if (sub, name) not in KEPT:
        f = os.path.join(HERE, sub, name if sub else os.path.basename(name))
        KEPT[sub, name] = open(f, "rb").read() if os.path.isfile(f) and os.path.getsize(f) == size else bytes(size)
    return KEPT[sub, name]


def route(h, me, host, path, q, sent, body):
    fake, shaky = host == "fakevoice", host == "shakyvoice"
    if fake or shaky:
        host, _, rest = path.lstrip("/").partition("/")
        path = "/" + rest
    base = next((k for k in SIZES if path.startswith(k)), None)
    if host != "huggingface.co" or not base:
        return None
    sub, sizes = SIZES[base]
    name = path[len(base):]
    if name not in sizes:
        h.answer(404, "Entry not found", "text/plain")
        return True
    b = data(sub, name, sizes[name], fake)
    rng = h.headers.get("Range", "")
    if shaky:
        ASKED.append(rng)
        n = len(ASKED) % 4 if len(ASKED) <= 8 else 1
        if n == 2:
            h.answer(503, "busy", "text/plain")
            return True
        if n == 3:
            h.close_connection = True
            return True
        if n == 0:
            a, e = (int(x) for x in rng[6:].split("-"))
            h.send_response(206)
            h.send_header("Content-Range", "bytes %d-%d/%d" % (a, e, len(b)))
            h.send_header("Content-Length", str(e - a + 1))
            h.end_headers()
            h.wfile.write(b[a:a + (e - a + 1) // 2])
            h.close_connection = True
            return True
    if rng.startswith("bytes="):
        a, _, e = rng[6:].partition("-")
        a = int(a or 0)
        e = min(int(e), len(b) - 1) if e else len(b) - 1
        if a >= len(b):
            h.answer(416, b"", "application/octet-stream", [("Content-Range", "bytes */%d" % len(b))])
        else:
            h.answer(206, b[a:e + 1], "application/octet-stream", [("Content-Range", "bytes %d-%d/%d" % (a, e, len(b))), ("Accept-Ranges", "bytes")])
        return True
    h.answer(200, b, "application/octet-stream", [("Accept-Ranges", "bytes")])
    return True
