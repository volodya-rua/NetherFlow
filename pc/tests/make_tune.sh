#!/bin/bash
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The stand-in's two stream files (standin.py), made once and kept beside it: 100 seconds of a made-up tune — nobody's
# song — as YouTube's two kinds of sound: tune.webm (Opus in WebM, its index at the front: format 251) and tune.m4a
# (AAC in MP4, in pieces as a stream is: format 140). Needs ffmpeg; the tests themselves don't.
cd "$(dirname "$0")" || exit 1
python -c "import standin; open('tune.wav', 'wb').write(standin.tune(100, 44100))" || exit 1
ffmpeg -v error -y -i tune.wav -ac 2 -ar 48000 -c:a libopus -b:a 96k -reserve_index_space 20000 tune.webm || exit 1
ffmpeg -v error -y -i tune.wav -ac 2 -c:a aac -b:a 96k -movflags +frag_keyframe+empty_moov+default_base_moof -frag_duration 5000000 tune.m4a || exit 1
rm tune.wav
ls -l tune.webm tune.m4a
