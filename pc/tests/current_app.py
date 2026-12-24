# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The current app's storage as the tests have it (takeover.rs) — never the person's own: written here from known data,
# by hand, the way Chromium writes it (held against its sources, as takeover/chromium.rs is). LevelDB under
# localStorage (Local Storage/leveldb) and IndexedDB (IndexedDB/http_localhost_41739.indexeddb.leveldb): a log, a table
# of blocks some Snappy-packed, a MANIFEST and CURRENT; the page's names and values as Chromium keeps them; IndexedDB's
# own keys; V8's serialized values in Blink's envelope, and the files values keep beside them (.indexeddb.blob) — the
# library among them, packed and kept as a file as Chromium keeps a big value. Then what the app took in, checked
# against the same data.
#   python -I tests/current_app.py make <folder> <whole|electron-whole|electron-newer|no-idb>
#   python -I tests/current_app.py mine <profile>   (a library here already: this app's own, before)
#   python -I tests/current_app.py check <profile> <whole|electron-whole|electron-newer|no-idb|mine>
import json, os, struct, sys

HERE = os.path.dirname(os.path.abspath(__file__))
ORIGIN = 'http://localhost:41739'
IDB = 'http_localhost_41739'
SHELL = os.path.join('io.github.volodya-rua.netherflow.shell', 'cef', 'Default')
ELECTRON = 'NetherFlow'

# ---------- LevelDB, as third_party/leveldatabase writes it ----------
CRC = []
for i in range(256):
    c = i
    for _ in range(8):
        c = (c >> 1) ^ 0x82F63B78 if c & 1 else c >> 1
    CRC.append(c)


def crc32c(b):
    c = 0xFFFFFFFF
    for x in b:
        c = CRC[(c ^ x) & 0xFF] ^ (c >> 8)
    return c ^ 0xFFFFFFFF


def mask(c):  # (util/crc32c.h: a CRC kept masked)
    return (((c >> 15) | (c << 17)) + 0xA282EAD8) & 0xFFFFFFFF


def var(n):
    out = bytearray()
    while n >= 0x80:
        out.append(n & 0x7F | 0x80)
        n >>= 7
    out.append(n)
    return bytes(out)


BLOCK = 32768


def log(records):  # db/log_writer.cc: 32 KiB blocks, a record cut into pieces across them
    out = bytearray()
    for rec in records:
        left, first = rec, True
        while True:
            room = BLOCK - len(out) % BLOCK
            if room < 7:
                out += bytes(room)
                continue
            n = min(len(left), room - 7)
            last = n == len(left)
            ty = 1 if first and last else 2 if first else 4 if last else 3
            out += struct.pack('<IHB', mask(crc32c(bytes([ty]) + left[:n])), n, ty) + left[:n]
            left, first = left[n:], False
            if last:
                break
    return bytes(out)


def batch(seq, ops):  # db/write_batch.cc: its sequence number, its count, each a put (1) or a deletion (0)
    b = struct.pack('<QI', seq, len(ops))
    for k, v in ops:
        b += (b'\x00' + var(len(k)) + k) if v is None else (b'\x01' + var(len(k)) + k + var(len(v)) + v)
    return b


def snappy(d):  # Snappy's raw format: literals, and copies of what's just been written (two-byte places)
    out = bytearray(var(len(d)))

    def literal(s):
        n = len(s) - 1
        if n < 60:
            out.append(n << 2)
        else:
            k = (n.bit_length() + 7) // 8
            out.append(59 + k << 2)
            out.extend(n.to_bytes(k, 'little'))
        out.extend(s)

    seen, i, start = {}, 0, 0
    while i + 4 <= len(d):
        k = d[i:i + 4]
        j = seen.get(k)
        seen[k] = i
        if j is None or i - j > 65535:
            i += 1
            continue
        n = 4
        while i + n < len(d) and d[j + n] == d[i + n]:
            n += 1
        if start < i:
            literal(d[start:i])
        while n:
            c = min(n, 64)
            out.append(c - 1 << 2 | 2)
            out.extend((i - j).to_bytes(2, 'little'))
            i, j, n = i + c, j + c, n - c
        start = i
    if start < len(d):
        literal(d[start:])
    return bytes(out)


def block(entries, interval=16):  # table/block_builder.cc: each key what it doesn't share with the last, a restart every 16
    out, restarts, last = bytearray(), [0], b''
    for i, (k, v) in enumerate(entries):
        shared = 0
        if i % interval:
            while shared < min(len(k), len(last)) and k[shared] == last[shared]:
                shared += 1
        elif i:
            restarts.append(len(out))
        out += var(shared) + var(len(k) - shared) + var(len(v)) + k[shared:] + v
        last = k
    for r in restarts:
        out += struct.pack('<I', r)
    return bytes(out + struct.pack('<I', len(restarts)))


def table(blocks):  # table/table_builder.cc, format.cc: the data blocks, the metaindex, the index, the footer
    out, index, packed = bytearray(), [], 0

    def put(raw, snap):
        nonlocal packed
        body, ty = raw, 0
        z = snappy(raw) if snap else raw
        if snap and len(z) < len(raw) - len(raw) // 8:  # (packed only when it saves an eighth: as LevelDB decides)
            body, ty, packed = z, 1, packed + 1
        h = var(len(out)) + var(len(body))
        out.extend(body + bytes([ty]) + struct.pack('<I', mask(crc32c(body + bytes([ty])))))
        return h

    for b in blocks:
        index.append((b[-1][0], put(block(b), True)))
    meta = put(block([]), False)
    ix = put(block(index, 1), False)
    assert packed, 'a table with no block worth packing'
    return bytes(out + (meta + ix).ljust(40, b'\0') + struct.pack('<Q', 0xdb4775248b80fb57))


def ikey(k, seq, put):  # a table's key: the key, then its sequence number and kind (1 a value, 0 a deletion)
    return k + struct.pack('<Q', seq << 8 | put)


def leveldb(d, comparator, older, newer):
    # older: (key, value or None) flushed to a table (000005.ldb); newer: batches since, in the log (000006.log)
    os.makedirs(d, exist_ok=True)
    seq, ents = 0, []
    for k, v in sorted(older):
        seq += 1
        ents.append((ikey(k, seq, v is not None), v or b''))
    t = table([ents[i:i + 6] for i in range(0, len(ents), 6)])
    with open(os.path.join(d, '000005.ldb'), 'wb') as f:
        f.write(t)
    recs, last = [], seq
    for ops in newer:
        recs.append(batch(seq + 1, ops))
        seq += len(ops)
    with open(os.path.join(d, '000006.log'), 'wb') as f:
        f.write(log(recs))
    # the MANIFEST (db/version_edit.cc): the comparator; then the log in use, the next file, the last sequence, the table
    edit = var(2) + var(6) + var(9) + var(0) + var(3) + var(7) + var(4) + var(last)
    edit += var(7) + var(0) + var(5) + var(len(t)) + var(len(ents[0][0])) + ents[0][0] + var(len(ents[-1][0])) + ents[-1][0]
    with open(os.path.join(d, 'MANIFEST-000001'), 'wb') as f:
        f.write(log([var(1) + var(len(comparator)) + comparator, edit]))
    with open(os.path.join(d, 'CURRENT'), 'w', newline='\n') as f:
        f.write('MANIFEST-000001\n')
    open(os.path.join(d, 'LOCK'), 'wb').close()
    with open(os.path.join(d, 'LOG'), 'w') as f:
        f.write('2026/12/06-09:00:00.000 3f0 Recovering log #6\n')


# ---------- localStorage (components/services/storage/dom_storage) ----------
def dom(s):  # a name or a value: 1 and Latin-1 when it can be, else 0 and UTF-16
    return b'\x01' + s.encode('latin-1') if all(ord(c) < 256 for c in s) else b'\x00' + s.encode('utf-16-le')


def ls_key(name, origin=ORIGIN):
    return b'_' + origin.encode() + b'\x00' + dom(name)


# ---------- V8's ValueSerializer (15), in Blink's envelope (21) ----------
class Blob:  # a Blob in a value: which of its record's files it is
    def __init__(self, i):
        self.i = i


def ssv(x):
    out = bytearray(b'\xff' + var(21) + b'\xfe' + bytes(12) + b'\xff' + var(15))

    def w(x):
        if x is None:
            out.extend(b'0')
        elif x is True or x is False:
            out.extend(b'T' if x else b'F')
        elif isinstance(x, Blob):
            out.extend(b'\\i' + var(x.i))  # (Blink's host object: a Blob by its index among the record's files)
        elif isinstance(x, int) and -2 ** 30 <= x < 2 ** 30:
            out.extend(b'I' + var((x << 1) ^ (x >> 31)))  # (a small integer, zigzagged)
        elif isinstance(x, (int, float)):
            out.extend(b'N' + struct.pack('<d', x))
        elif isinstance(x, str):
            if all(ord(c) < 256 for c in x):
                b = x.encode('latin-1')
                out.extend(b'"' + var(len(b)) + b)
            else:
                b = x.encode('utf-16-le')
                if (len(out) + 1 + len(var(len(b)))) & 1:
                    out.append(0)  # (padding: a two-byte string's bytes start at an even place)
                out.extend(b'c' + var(len(b)) + b)
        elif isinstance(x, list):
            out.extend(b'A' + var(len(x)))
            for y in x:
                w(y)
            out.extend(b'$' + var(0) + var(len(x)))
        else:
            out.extend(b'o')
            for k, v in x.items():
                w(k)
                w(v)
            out.extend(b'{' + var(len(x)))

    w(x)
    return bytes(out)


# ---------- IndexedDB (content/browser/indexed_db/indexed_db_leveldb_coding.cc) ----------
def s16(s):  # a string with its length (in UTF-16 units) first, big-endian UTF-16
    b = s.encode('utf-16-be')
    return var(len(b) // 2) + b


def enc_int(x):
    return x.to_bytes(max(1, (x.bit_length() + 7) // 8), 'little')


def prefix(db, os_, ix):
    def n(x, most):
        k = 1
        while k < most and x >> 8 * k:
            k += 1
        return k
    a, b, c = n(db, 8), n(os_, 8), n(ix, 4)
    return bytes([(a - 1) << 5 | (b - 1) << 2 | (c - 1)]) + db.to_bytes(a, 'little') + os_.to_bytes(b, 'little') + ix.to_bytes(c, 'little')


def idb_key(k):
    return b'\x01' + s16(k) if isinstance(k, str) else b'\x03' + struct.pack('<d', k)


def blob_path(blobs, db, n):
    return os.path.join(blobs, '%x' % db, '%02x' % (n >> 8 & 0xff), '%x' % n)


def externals(files):  # a record's files: each a Blob (0), its number, its type, its size
    return b''.join(b'\x00' + var(n) + s16(mime) + var(size) for n, mime, size in files)


# ---------- the known data: the page's own shapes ----------
def song(i, name, artist='The Testers', album='Glass', **more):
    t = {'trackId': i, 'trackName': name, 'artistId': 909, 'artistName': artist, 'collectionName': album, 'trackNumber': 1 + i % 12, 'discNumber': 1,
         'artworkUrl100': 'https://is1-ssl.mzstatic.com/image/thumb/Music/a%s/100x100bb.jpg' % i, 'trackTimeMillis': 150000 + i % 97 * 1000,
         'previewUrl': 'https://audio-ssl.itunes.apple.com/p%s.m4a' % i, 'releaseDate': '2024-03-01T12:00:00Z', 'primaryGenreName': ['Pop', 'Rock', 'Jazz'][i % 3], 'kind': 'song'}
    t.update(more)
    return t


def filler(i):
    return song(i, 'Filler %d: %s' % (i, ['Night drive 🌙', 'Glass harbour', '夜の街', 'Café au lait', 'Ünïcødé', 'Paper moons'][i % 6]), ['The Testers', 'Somebody Else', 'Ana & Ben'][i % 3], 'Album %d' % (i // 10))


A = song(1001, 'Crystal Clear')
B = song(1002, 'Crystal Garden', 'Somebody Else Entirely With A Long Name', 'Garden')
D = {'trackId': 'yt:vid00009999', 'trackName': 'Harbour Lights (Live)', 'artistName': 'The Testers', 'collectionName': '', 'trackTimeMillis': 215000, 'kind': 'song', 'ytId': 'vid00009999', 'ytTitle': 'Harbour Lights (Live at the Harbour)'}
LIKED = [A, B, song(1004, 'नया गीत', album='गीत'), song(1005, 'Ünïcødé ✨ song'), D] + [filler(i) for i in range(3000, 4500)]
BY = {t['trackId']: t for t in LIKED}
PLAYLISTS = [
    {'id': 'pA', 'name': 'Road songs', 'tracks': [BY[1004], A, BY[1005], BY[3007], BY[3003]]},
    {'id': 'pB', 'name': 'Spotify import ✨', 'tracks': [BY[3010], BY[3011]], 'src': 'https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M', 'store': 'spotify',
     'seen': ['k1x9a', 'k2b7c'], 'synced': 1796000000000, 'rest': 2,
     'left': [{'title': 'Left behind', 'artist': 'The Testers', 'dur': 200}, {'title': 'Never got to', 'artist': 'Somebody Else', 'album': 'Later', 'dur': 190}]},  # (cut short by an earlier version: Finish import)
    {'id': 'pC', 'name': 'Shared with me', 'tracks': [BY[3020]], 'src': 'https://volodya-rua.github.io/NetherFlow/p/#s.AbCdEf12.Zz9_-Yy'},
    {'id': 'pD', 'name': 'Mixed with Ana', 'tracks': [BY[3030], BY[3031]], 'collab': 'c0ffee12ab', 'ops': {}, 'nameAt': 0, 'nameSeen': 'Mixed with Ana'},
    {'id': 'pE', 'name': 'Empty one', 'tracks': []},
]
ALBUMS = [
    {'k': 'album', 'a': {'collectionId': 1440833000, 'collectionName': 'Glass', 'artistName': 'The Testers', 'artworkUrl100': 'https://is1-ssl.mzstatic.com/image/thumb/Music/g/100x100bb.jpg'}, 'title': 'Glass'},
    {'k': 'yt', 'key': 'album:MPREb_Harbour01', 'title': 'Live at the Harbour', 'sub': 'The Testers'},
]
LIB = {'liked': LIKED, 'playlists': PLAYLISTS, 'albums': ALBUMS}
OLD_LIB = {'liked': [A], 'playlists': [{'id': 'pOld', 'name': 'An older copy', 'tracks': []}], 'albums': []}  # (in the table: the log's is newer)
LS_LIB = {'liked': [A, B] + [filler(i) for i in range(5000, 5250)], 'playlists': [{'id': 'pLs', 'name': 'Kept in localStorage', 'tracks': [A]}], 'albums': []}
HIST = {'tracks': [BY[1004], A, BY[3050]], 'terms': ['crystal', 'नया गीत', 'harbour lights'],
        'lists': [{'k': 'liked', 'cover': ''}, {'k': 'playlist', 'id': 'pA', 'title': 'Road songs', 'cover': 'https://is1-ssl.mzstatic.com/image/thumb/Music/a1004/300x300bb.jpg'}, {'k': 'album', 'a': ALBUMS[0]['a'], 'title': 'Glass'}]}
FRESH = {'d': {'2026-12-01': 3600, '2026-12-02': 1800}, 'h': [0] * 20 + [600, 1200, 0, 0], 'songs': {'1001': {'n': 12, 's': 2400, 't': 'Crystal Clear', 'a': 'The Testers'}}, 'artists': {'The Testers': 2400}, 'genres': {'Pop': 2400}}
STATS = {'mine': FRESH, 'others': {'phone123': {'d': {'2026-11-30': 900}, 'h': [0] * 24, 'songs': {}, 'artists': {}, 'genres': {}}}}
FOLLOWS = [{'id': 909, 'name': 'The Testers', 'seen': '2026-11-01T00:00:00Z'}, {'id': 910, 'name': 'Somebody Else', 'seen': '2026-10-01T00:00:00Z'}]
PODS = [{'id': 1500000001, 'feed': 'https://feeds.example.com/endings.xml', 'name': 'Endings', 'artist': 'Someone', 'art': 'https://is1-ssl.mzstatic.com/image/thumb/Podcasts/e/600x600bb.jpg', 'genre': 'Arts'}]
BOOKS = [{'id': 'bk-77', 'title': 'A Long Book', 'author': 'Some Writer'}]
LIVES = [{'id': 'gd1977-05-08', 'band': 'The Testers', 'venue': 'Barton Hall', 'art': ''}]
VIDS = [['1001', [{'id': 'vid00001001', 'dur': 215, 'title': 'Crystal Clear', 'channel': 'The Testers - Topic'}]], ['3005', [{'id': 'vid00003005', 'dur': 151, 'title': 'Filler 3005', 'channel': 'Somebody Else - Topic'}]]]
# the settings both apps have, as words — and those this app keeps as JSON, and those that are lists of choices
WORDS = {'vol': '0.6', 'repeat': 'all', 'shuffle': 'On', 'mood': 'Ember', 'font': 'Neon', 'view': 'Cover', 'lsize': 'Large', 'align': 'Center', 'jump': '15', 'folders': 'On', 'bar': 'Aurora',
         'beat': 'Flame', 'tgname': 'Sâm ✨', 'romanize': 'On', 'island': 'Off', 'quality': 'Normal', 'loud': 'Levelled', 'theme': 'Glass', 'setmode': 'Advanced', 'autoplay': 'Off', 'mix': 'On',
         'skin': 'Glass', 'kinlook': 'slam', 'voice': '35', 'agent': 'Kestrel', 'flashnote': '1'}  # (the theme, Extreme lyrics' look, Sing's voice level, Tactical's agent, the flash warning said)
JSONS = {'eq': {'on': True, 'preset': 'Bass', 'gains': [6, 5, 4, 2, 0, 0, 0, 1, 2, 3]}, 'tools': {'cross': 'Light', 'clarity': 'On'},
         'hpfav': [{'name': 'Studio', 'path': 'oratory1990/Studio.txt', 'by': 'oratory1990'}]}
LT = {'lt.crystal clear|the testers': [2, 5.5, 9, 12.5]}  # (a song's lyrics timed by listening: its lines' starts)
MEM = {'heard': ['paper moons|somebody else', 'harbour lights|the testers'], 'taste': {'the testers': 3}}  # (Autoplay's memory: added to this app's own)
CHOICES = {'eqsongs': {'1001': {'on': True, 'preset': 'Rock', 'gains': [4, 3, 2, 0, -1, -1, 0, 2, 3, 4]}}, 'libsort': {'liked:': 'Title', 'playlist:pA': 'Artist'}, 'eppos': {'ep:abc123': 120, 'bk:def456': -1},
           'shares': {'0f1e2d3c4b5a69788796a5b4c3d2e1f0': {'id': 'AbCdEf12', 'key': 'Zz9_-Yy', 'del': 'Dl3t3K3y00', 'at': 1796000000000}}}  # (a short link made there: stopped from here too)
# (the whole stand-in's) the last song, from Road songs, picked from that playlist — its list as the page keeps it, by ids —
# shuffled, four of its five heard in this go round; a song still to save (its search has no internet: it waits)
QUEUE = {'last': {'t': BY[3007], 'at': 42}, 'lastq': {'p': 'pA', 'ids': [1004, 1001, 1005, 3007, 3003], 'f': {'name': 'Road songs', 'keep': {'k': 'playlist', 'id': 'pA', 'title': 'Road songs', 'cover': ''}}},
         'shufround': {'key': 'p:pA', 'heard': [1004, 1001, 1005, 3007], 'order': [3003]}, 'dlpending': [{'t': song(1099, 'Nointernet waits'), 'withLyrics': True, 'upgrade': False}]}
# what never comes: this device's own and what's agreed to here, the page's alone — and another address's
NOT = {'terms': '3', 'counted': '1', 'wake': 'On', 'heyok': '1', 'voiceoffer': 'no', 'libsync': 'On', 'fsvisitor': 'Cgt2aXNpdG9yMTIz', 'device': 'pagedev1', 'vids.own': '1',
       'discord': 'On', 'likedoff': 'On', 'sink': 'f3c1d2a9b8e7', 'glasslight': 'On'}  # (Off kept as nothing here: asked here again, never turned back On; the speakers a browser's id there; a Glass row: the theme taken out at the user's word, 14 Dec)


def js(x):  # JSON.stringify's own way: no spaces, the characters as they are
    return json.dumps(x, ensure_ascii=False, separators=(',', ':'))


def page(prof, lib, ls_lib=None, offline=True, idb=True, device='pagedev1', words=None, history=None, full=False):
    # localStorage: older values flushed to the table (a deletion, and a value the log has newer), the rest in the log
    # (full: the last song, its list and go round, a song still to save — QUEUE — and a picture of your own)
    ls = os.path.join(prof, 'Local Storage', 'leveldb')
    older = [(b'VERSION', b'1'), (b'META:' + ORIGIN.encode(), b'\x08\xb0\xf0\xa1\xc8\xe8\x33\x10\xe4\x5c'), (ls_key('netherflow.vol'), dom('0.3')), (ls_key('netherflow.lanim'), dom('Pop'))]
    older += [(ls_key('netherflow.%s' % k), dom(js(v))) for k, v in [('follows', FOLLOWS), ('pods', PODS), ('books', BOOKS), ('lives', LIVES)]]
    older += [(ls_key('netherflow.%s' % k), dom(js(v))) for k, v in CHOICES.items()]
    newer = [[(ls_key('netherflow.%s' % k), dom(v)) for k, v in (words or WORDS).items()]]
    newer.append([(ls_key('netherflow.%s' % k), dom(js(v))) for k, v in list(JSONS.items()) + list(LT.items()) + [('autoplay.mem', MEM)]])
    newer.append([(ls_key('netherflow.history'), dom(js(history or HIST))), (ls_key('netherflow.stats'), dom(js(STATS))), (ls_key('netherflow.vids'), dom(js(VIDS)))])
    newer.append([(ls_key('netherflow.%s' % k), dom(v)) for k, v in NOT.items() if k != 'device'] + [(ls_key('netherflow.device'), dom(device))])
    newer.append([(ls_key('netherflow.lanim'), None), (ls_key('netherflow.picblur', 'http://localhost:5173'), dom('30')), (b'METAACCESS:' + ORIGIN.encode(), b'\x08\x80\xa4\xe8\x03')])
    if ls_lib:
        newer.append([(ls_key('netherflow.library'), dom(js(ls_lib)))])  # (a library copy over 32 KiB: a record in pieces)
    if full:
        newer.append([(ls_key('netherflow.%s' % k), dom(js(v))) for k, v in QUEUE.items()])
    leveldb(ls, b'leveldb.BytewiseComparator', older, newer)
    if not idb:
        return
    # IndexedDB: its databases (the library's, the saved songs', your pictures'), their object stores, their records
    d = os.path.join(prof, 'IndexedDB', IDB + '.indexeddb.leveldb')
    blobs = os.path.join(prof, 'IndexedDB', IDB + '.indexeddb.blob')
    g = prefix(0, 0, 0)
    older = [(g + b'\x00', enc_int(5)), (g + b'\x01', enc_int(3)), (g + b'\x02', enc_int(0x0000004200000014))]
    for name, db in [('netherflow-library', 1), ('netherflow', 2), ('netherflow-pictures', 3)]:
        older.append((g + b'\xc9' + s16(IDB) + s16(name), enc_int(db)))
        m = prefix(db, 0, 0)
        older += [(m + b'\x00', IDB.encode('utf-16-be')), (m + b'\x01', name.encode('utf-16-be')), (m + b'\x03', enc_int(1)), (m + b'\x04', var(1)), (m + b'\x05', var(1024))]
        store = {1: 'kv', 2: 'offline', 3: 'pics'}[db]
        older += [(m + b'\x32' + var(1) + b'\x00', store.encode('utf-16-be')), (m + b'\x32' + var(1) + b'\x02', b'\x00' if db < 3 else b'\x01'),
                  (m + b'\x32' + var(1) + b'\x04', enc_int(1)), (m + b'\x32' + var(1) + b'\x07', enc_int(1)), (m + b'\x33' + s16(store), var(1))]
    libkey = idb_key('netherflow.library')
    older.append((prefix(1, 1, 1) + libkey, var(1) + ssv(js(OLD_LIB))))  # (an older library: the log's own is the one)
    older.append((prefix(1, 1, 2) + libkey, var(1)))
    # the library now: its text, packed, then kept in a file of its own (its record's first)
    inner = b'\xff\x11\x02' + snappy(ssv(js(lib)))
    write(blob_path(blobs, 1, 1024), inner)
    newer = [[(prefix(1, 1, 1) + libkey, var(2) + b'\xff\x11\x01' + var(len(inner)) + var(0)), (prefix(1, 1, 2) + libkey, var(2)),
              (prefix(1, 1, 3) + libkey, externals([(1024, 'application/vnd.blink-idb-value-wrapper', len(inner))])), (prefix(1, 0, 0) + b'\x05', var(1025))]]
    if offline:
        # saved songs: A and D with their files; B, whose file is gone; C, saved then removed (a deletion)
        audio, m4a, pic = (read(os.path.join(HERE, f)) for f in ('tune.webm', 'tune.m4a', 'pic.webp'))
        rec = lambda t, mime, cover, at, files: (var(1) + ssv({'trackId': t['trackId'], 'track': t, 'audio': Blob(0), 'mime': mime, 'cover': Blob(1) if cover else None,
                                                               'lyrics': {'raw': '[00:01.00]Crystal clear\n', 'source': 'lrclib'} if cover else None, 'dur': 100.0, 'startAt': 0,
                                                               'ytId': t.get('ytId', 'vid0000%s' % t['trackId']), 'offKey': t.get('ytId', 'vid0000%s' % t['trackId']), 'method': 'file',
                                                               'size': sum(f[2] for f in files), 'savedAt': at}), externals(files))
        C = song(1003, 'Glass Harbour')
        for t, files, at in [(C, [(1027, 'audio/webm', len(audio))], 1795000000000)]:
            k = idb_key(t['trackId'])
            v, e = rec(t, 'audio/webm', False, at, files)
            older += [(prefix(2, 1, 1) + k, v), (prefix(2, 1, 2) + k, var(1)), (prefix(2, 1, 3) + k, e)]
        ops = []
        for t, mime, files, at in [(A, 'audio/webm', [(1024, 'audio/webm', len(audio)), (1025, 'image/webp', len(pic))], 1796000200000),
                                   (B, 'audio/webm', [(1026, 'audio/webm', len(audio))], 1796000150000),
                                   (D, 'audio/mp4', [(1029, 'audio/mp4', len(m4a))], 1796000100000)]:
            k = idb_key(t['trackId'])
            v, e = rec(t, mime, len(files) > 1, at, files)
            ops += [(prefix(2, 1, 1) + k, v), (prefix(2, 1, 2) + k, var(1)), (prefix(2, 1, 3) + k, e)]
        write(blob_path(blobs, 2, 1024), audio)
        write(blob_path(blobs, 2, 1025), pic)
        write(blob_path(blobs, 2, 1029), m4a)  # (1026, B's, isn't there: its record is all that's left)
        k = idb_key(1003)
        newer += [ops, [(prefix(2, 1, 1) + k, None), (prefix(2, 1, 2) + k, None), (prefix(2, 1, 3) + k, None), (prefix(2, 0, 0) + b'\x05', var(1030))]]
    if full:
        # your pictures for the background: one (a Blob by itself, under the store's own number)
        pic = read(os.path.join(HERE, 'pic.webp'))
        k = idb_key(1)
        newer.append([(prefix(3, 1, 1) + k, var(1) + ssv(Blob(0))), (prefix(3, 1, 2) + k, var(1)), (prefix(3, 1, 3) + k, externals([(1024, 'image/webp', len(pic))]))])
        write(blob_path(blobs, 3, 1024), pic)
    leveldb(d, b'idb_cmp1', older, newer)


def read(f):
    with open(f, 'rb') as x:
        return x.read()


def write(f, b):
    os.makedirs(os.path.dirname(f), exist_ok=True)
    with open(f, 'wb') as x:
        x.write(b)


def make(root, variant):
    shell = os.path.join(root, SHELL)
    if variant == 'whole':
        page(shell, LIB, full=True)
    elif variant == 'no-lib':
        page(shell, LIB)  # (the library's file gone, and no copy of it in localStorage: it can't be read)
        os.remove(blob_path(os.path.join(shell, 'IndexedDB', IDB + '.indexeddb.blob'), 1, 1024))
    elif variant == 'no-idb':
        page(shell, LIB, ls_lib=LS_LIB, idb=False)  # (IndexedDB not there at all: the library's copy in localStorage)
    elif variant == 'vol-zero':
        page(shell, LIB, words={'vol': '0'})  # (its volume at nothing: not taken, this app would start silent)
    elif variant == 'electron-whole':
        page(os.path.join(root, ELECTRON), LIB, full=True)  # (all of it in Electron's own: as 1.6.5 keeps it on Linux, in ~/.config)
    elif variant == 'electron-newer':
        page(shell, LIB)
        el_lib = {'liked': [song(7001, 'From Electron')], 'playlists': [{'id': 'pEl', 'name': 'Electron list', 'tracks': [song(7002, 'Electron two')]}], 'albums': []}
        page(os.path.join(root, ELECTRON), el_lib, offline=False, device='eldev1', words={'vol': '0.2'}, history={'tracks': [], 'terms': ['electron'], 'lists': []})
        for top, _, files in os.walk(shell):  # (the shell's, used last in 2021)
            for f in files:
                os.utime(os.path.join(top, f), (1609459200, 1609459200))
    else:
        sys.exit('no such stand-in: ' + variant)


# ---------- what came over, checked ----------
KEEP = ['trackName', 'artistName', 'collectionName', 'artworkUrl100', 'ytId', 'previewUrl', 'primaryGenreName', 'artistId', 'trackNumber', 'discNumber', 'trackTimeMillis']
bad = []


def need(ok, what):
    if not ok:
        bad.append(what)


def same(mine, t):  # a song as this app keeps it, against the page's: every field this app keeps
    return str(mine.get('trackId')) == str(t['trackId']) and all(mine.get(k) == t[k] for k in KEEP if t.get(k) not in (None, '', 0))


def songs(mine, want, what):
    need(len(mine) == len(want), '%s: %d songs, not %d' % (what, len(mine), len(want)))
    for i, (m, t) in enumerate(zip(mine, want)):
        if not same(m, t):
            need(False, '%s, song %d: %s, not %s' % (what, i, js(m)[:300], js(t)[:300]))
            break


def check(prof, variant):
    s = json.load(open(os.path.join(prof, 'store.json'), encoding='utf-8'))
    lib, hist = s.get('netherflow.library', {}), s.get('netherflow.history', {})
    get = lambda k: s.get('netherflow.' + k)
    if variant == 'vol-zero':
        need(get('vol') is None, 'a volume of nothing taken: %s' % get('vol'))
        return
    if variant == 'electron-newer':
        songs(lib['liked'], [song(7001, 'From Electron')], 'liked')
        need([p['name'] for p in lib['playlists']] == ['Electron list'], 'playlists: %s' % [p['name'] for p in lib['playlists']])
        need(get('vol') == '0.2' and hist.get('terms') == ['electron'], "the shell's, not Electron's (used last): vol %s, terms %s" % (get('vol'), hist.get('terms')))
        return
    want = LS_LIB if variant == 'no-idb' else LIB
    if variant == 'mine':
        # (this library had songs already: kept first, the page's added after them, none twice)
        songs(lib['liked'], [A, MINE] + [t for t in LIKED if t is not A], 'liked')
        pa = next(p for p in lib['playlists'] if p['id'] == 'pA')
        songs(pa['tracks'], [A, BY[1004], BY[1005], BY[3007], BY[3003]], 'Road songs (its own song first)')
        need(len(lib['playlists']) == 5, 'playlists: %d, not 5' % len(lib['playlists']))
        need(get('vol') == '0.9' and get('mood') == 'Glacier', 'a setting here changed: vol %s, mood %s' % (get('vol'), get('mood')))
        need(hist.get('terms') == ['harbour'] + HIST['terms'], 'searches: %s' % hist.get('terms'))
        need(get('follows') == FOLLOWS, 'follows: %s' % get('follows'))
        need(get('libsort') == {'liked:': 'Artist', 'playlist:pA': 'Artist'}, 'list orders: %s (this one\'s own wins)' % get('libsort'))
        saved_files(prof)
        return
    songs(lib['liked'], want['liked'], 'liked')
    need([p['id'] for p in lib['playlists']] == [p['id'] for p in want['playlists']], 'playlists: %s' % [p['id'] for p in lib['playlists']])
    for m, p in zip(lib['playlists'], want['playlists']):
        need(m['name'] == p['name'], 'a playlist\'s name: %s, not %s' % (m['name'], p['name']))
        songs(m['tracks'], p['tracks'], 'playlist ' + p['name'])
        need(m.get('src', '') == p.get('src', ''), 'playlist %s\'s link: %s' % (p['name'], m.get('src')))
    need(lib['albums'] == want['albums'], 'albums: %s' % js(lib['albums'])[:300])
    songs(hist.get('tracks', []), HIST['tracks'], 'played lately')
    need(hist.get('terms') == HIST['terms'], 'searches: %s' % hist.get('terms'))
    need(hist.get('lists') == HIST['lists'], 'lists played from: %s' % js(hist.get('lists'))[:300])
    st = get('stats') or {}
    need(st.get('others', {}).get('pagedev1') == STATS['mine'] and st.get('others', {}).get('phone123') == STATS['others']['phone123'], 'stats: %s' % js(st.get('others'))[:300])
    for k, v in [('follows', FOLLOWS), ('pods', PODS), ('books', BOOKS), ('lives', LIVES)]:
        need(get(k) == v, '%s: %s' % (k, js(get(k))[:200]))
    for k, v in list(WORDS.items()) + list(JSONS.items()) + list(CHOICES.items()) + list(LT.items()):
        need(get(k) == v, 'setting %s: %s, not %s' % (k, js(get(k)), js(v)))
    m = get('autoplay.mem') or {}
    need(m.get('heard', [])[-2:] == MEM['heard'] and m.get('taste') == MEM['taste'], "Autoplay's memory: %s" % js(m))
    for k, v in NOT.items():
        need(get(k) != v, 'not to come, but here: %s = %s' % (k, v))
    need(get('lanim') is None and get('picblur') is None, 'deleted, or another address\'s: lanim %s, picblur %s' % (get('lanim'), get('picblur')))
    vids = {x[0]: x[1] for x in get('vids') or []}
    need(all(vids.get(k) == v for k, v in VIDS), 'uploads found: %s' % js(get('vids'))[:300])
    need(str(get('takeover') or '').isdigit(), 'when it came: %s' % get('takeover'))
    br = get('bridge.lists') or {}
    pb = {'pB': {'src': PLAYLISTS[1]['src'], 'seen': PLAYLISTS[1]['seen'], 'synced': PLAYLISTS[1]['synced'], 'rest': 2, 'left': PLAYLISTS[1]['left']}} if want is LIB else {}
    need(br == pb, 'imported playlists\' records: %s' % js(br))
    if variant in ('whole', 'electron-whole'):
        saved_files(prof)
        # a playlist edited together there: edited together here too (what the page keeps with it, kept with it)
        pd = next((p for p in lib['playlists'] if p['id'] == 'pD'), {})
        need(all(pd.get(k) == PLAYLISTS[3][k] for k in ['collab', 'ops', 'nameAt', 'nameSeen']), 'edited together: %s' % js({k: pd.get(k) for k in ['collab', 'ops', 'nameAt', 'nameSeen']}))
        # the last song, its list (by the page's ids, as words), where it was picked from; its go round, under its list's first
        last = get('last') or {}
        need(last.get('id') == '3007' and last.get('at') == 42 and [t['trackId'] for t in last.get('q', [])] == ['1004', '1001', '1005', '3007', '3003'] and last.get('f') == {'v': 'playlist:pA'},
             'the last song: %s' % js(last)[:300])
        need(get('shufround') == {'key': '1004', 'heard': ['1004', '1001', '1005', '3007'], 'order': ['3003']}, "shuffle's go round: %s" % js(get('shufround')))
    else:
        need(not get('saved'), 'saved songs, with none readable: %s' % get('saved'))


MINE = song(5001, 'Mine only', 'Me')


def mine(prof):  # this app's own library first: a song the page has too, one it hasn't, Road songs with that one song
    tj = lambda t: {k: str(v) if k == 'trackId' else v for k, v in t.items() if k in ['trackId'] + KEEP}
    store = {'netherflow.library': {'liked': [tj(A), tj(MINE)], 'playlists': [{'id': 'pA', 'name': 'Road songs', 'tracks': [tj(A)]}], 'albums': []},
             'netherflow.history': {'tracks': [], 'terms': ['harbour'], 'lists': []}, 'netherflow.vol': '0.9', 'netherflow.mood': 'Glacier',
             'netherflow.follows': [FOLLOWS[0]], 'netherflow.libsort': {'liked:': 'Artist'}}
    write(os.path.join(prof, 'store.json'), js(store).encode())


def saved_files(prof):
    kept = json.load(open(os.path.join(prof, 'store.json'), encoding='utf-8')).get('netherflow.saved') or []
    need([k['track']['trackId'] for k in kept] == ['1001', 'yt:vid00009999'], 'saved songs: %s' % [k['track']['trackId'] for k in kept])
    sd = os.path.join(prof, 'saved')
    files = sorted(os.listdir(sd)) if os.path.isdir(sd) else []
    need(files == ['1001.cover', '1001.webm', 'yt_3Avid00009999.m4a'], 'saved files: %s' % files)
    if files == ['1001.cover', '1001.webm', 'yt_3Avid00009999.m4a']:
        need(read(os.path.join(sd, '1001.webm')) == read(os.path.join(HERE, 'tune.webm')) and read(os.path.join(sd, '1001.cover')) == read(os.path.join(HERE, 'pic.webp'))
             and read(os.path.join(sd, 'yt_3Avid00009999.m4a')) == read(os.path.join(HERE, 'tune.m4a')), 'a saved song\'s file isn\'t its own bytes')
    for k in kept:
        need(k['ytId'] == {'1001': 'vid00001001', 'yt:vid00009999': 'vid00009999'}.get(k['track']['trackId']) and k['dur'] == 100 and k['savedAt'] in (1796000200000, 1796000100000), 'a saved song\'s record: %s' % js(k)[:300])


if __name__ == '__main__':
    sys.stdout.reconfigure(encoding='utf-8')
    if sys.argv[1] == 'make':
        make(sys.argv[2], sys.argv[3])
    elif sys.argv[1] == 'mine':
        mine(sys.argv[2])
    else:
        check(sys.argv[2], sys.argv[3])
        if bad:
            print('\n'.join(bad[:12]))
            sys.exit(1)
