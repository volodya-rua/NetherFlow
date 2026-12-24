# Resize test

What Windows really shows of the app's window while it's resized or dragged fast, frame by frame, off screen and muted.

- `wgc/`: a probe (Windows Graphics Capture) that records every frame Windows makes of one window, even off screen:
  its size, the close button's distance from the right edge (`xr`), brightness (`sum`), white and black by edge.
  `cargo build --release --offline` in `wgc/` (the `windows` crate from the cache). Its frame pool is 4096 x 2400,
  bigger than the window ever is: a pool of the window's size cut a growing window's frames.
- `resize.py <netherflow.exe> <out> right|left|corner|top|big|move [steps]`: starts the app off screen and resizes it.
  `PROBE=<wgc-probe.exe>` records it. `ASYNC=1` plays Windows' own drag loop (each step made on the app's thread
  between WM_ENTERSIZEMOVE and WM_EXITSIZEMOVE); without it, another program resizing it (snapping, keys).
  `ONSCREEN=1` puts the window on the real screen instead (its island off, Windows' media box left alone) — only when
  the person at the PC has said so: it shows there, and takes the focus as it starts.
  `FOLLOW=<seconds>`: a pointer that moves by itself (a hand's speed: an edge up to 1360 px a second, a move up to 1960)
  and the window following it a step at a time, as Windows' loop does; prints, at each refresh, how far the window is
  behind the pointer and the refreshes it stood still while the pointer moved. `NETHERFLOW_AS_SCREEN=1`: the app's
  frames made as on the screen (else off screen paces its own at 60 a second). `NETHERFLOW_SIZE_MARK=1`: the app paints
  the size each frame is laid out for as a colour by its top left corner, which the probe reads (`mk`).
- `an3.py <out>`: frames out of place (sideways: `xr` off by more than 2 px; up/down is only meaningful for `top`);
  with the size mark, the frames shown at another size than they were drawn at (stretched or squashed), exactly.
- `bright.py <out>...`: dark frames and the gap between frames. `topng.py <f.bgra>...`: kept frames as PNG.
- `marks.py <out>...`: with the size mark, over the resize (or a drag's run): the frames shown at another size than
  they were drawn at ("stale": an old frame stretched to fit, or a new one a refresh early), white or extra black at an
  edge, and the gaps between frames. The same exe measures both frames: the window's own (frame.rs, Windows' default)
  and, with `--old-frame`, eframe's.
- `timeline.py <out> <trace file> [n]`: with `NETHERFLOW_TRACE=<trace file>` set too, frame.rs writes down what each
  resize step and frame did, and when (Windows' performance counter: the probe's clock); this puts the two on one time
  line round each frame Windows showed at another size than the window's.

PrintWindow is no use here: it waits for the app's thread (about 100 ms a picture), so it never sees a frame between
steps. And off screen is not the screen: the old build showed no black or white frame here, where the user saw both.
