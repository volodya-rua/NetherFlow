# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# A recording of the test VM's sound card (tests/linux/vm.sh snd): how long, how much of it had sound, how loud.
#   python tests/linux/wav.py <file.wav>
import math, struct, sys, wave

w = wave.open(sys.argv[1])
b = w.readframes(w.getnframes())
s = struct.unpack("<%dh" % (len(b) // 2), b)
step = w.getframerate() * w.getnchannels() // 10
loud = [math.sqrt(sum(x * x for x in s[i:i + step]) / step) for i in range(0, len(s) - step, step)]
print("recorded %.1f s, %d of %d tenths with sound, loudest %.0f" % (w.getnframes() / w.getframerate(), sum(v > 30 for v in loud), len(loud), max(loud or [0])))
