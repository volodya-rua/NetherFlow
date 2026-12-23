// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The app's backgrounds, live: its own shaders (media/site/bg/<key>.glsl.txt, made for the web by a tool), fed the
// frame's numbers as the app feeds them. One canvas, any number of scenes. No beat: kick and bass stay 0.
// A scene is drawn into a picture of its own at its own sharpness (render), then put on the canvas (put): a heavy scene
// can be softer than a light one beside it, a slow device draws a frame a piece at a time, and a scene it can't keep moving
// stands still, sharp.
window.NFBG = (canvas, o = {}) => {
  const gl = canvas.getContext('webgl2', { antialias: false, alpha: false, powerPreference: 'high-performance', preserveDrawingBuffer: !!o.keep });
  if (!gl) return null;
  const base = o.base || 'media/site/bg/';
  const VS = '#version 300 es\nsmooth out vec2 _vs2fs_location0;\nvoid main(){ vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2)); gl_Position = vec4(p * 2. - 1., 0., 1.); _vs2fs_location0 = vec2(p.x, 1. - p.y); }';
  // (e: the picture goes to black towards its left edge, from e.x over e.y pixels, and towards its top, from e.z down over e.w)
  const PUT = '#version 300 es\nprecision highp float;\nuniform sampler2D t; uniform vec4 r, u, e;\nout vec4 c;\nvoid main(){ float m = (e.y > 0. ? clamp((gl_FragCoord.x - e.x) / e.y, 0., 1.) : 1.) * (e.w > 0. ? clamp((e.z - gl_FragCoord.y) / e.w, 0., 1.) : 1.); c = vec4(texture(t, min((gl_FragCoord.xy - r.xy) / r.zw * u.xy, u.zw)).rgb * m, 1.); }';
  const G = new Float32Array(48), scenes = {}, rgb = h => [parseInt(h.slice(0, 2), 16) / 255, parseInt(h.slice(2, 4), 16) / 255, parseInt(h.slice(4, 6), 16) / 255, 1];
  let par, ubo, tex, put, putR, putU, putE, timer, lost = false, targets = {}, asked = null, worst = 0, built = 0;
  const sh = (t, src) => { const s = gl.createShader(t); gl.shaderSource(s, src); gl.compileShader(s); return s; };
  const link = (vs, fs) => { const p = gl.createProgram(); gl.attachShader(p, sh(gl.VERTEX_SHADER, vs)); gl.attachShader(p, sh(gl.FRAGMENT_SHADER, fs)); gl.linkProgram(p); return p; };
  const start = () => {
    par = gl.getExtension('KHR_parallel_shader_compile'); timer = gl.getExtension('EXT_disjoint_timer_query_webgl2'); tex = {}; targets = {}; asked = null;
    ubo = gl.createBuffer(); gl.bindBuffer(gl.UNIFORM_BUFFER, ubo); gl.bufferData(gl.UNIFORM_BUFFER, G.byteLength, gl.DYNAMIC_DRAW); gl.bindBufferBase(gl.UNIFORM_BUFFER, 0, ubo);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1); gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE);
    put = link(VS, PUT); putR = gl.getUniformLocation(put, 'r'); putU = gl.getUniformLocation(put, 'u'); putE = gl.getUniformLocation(put, 'e');
  };
  start();
  const r8 = (w, h, data, img) => {
    const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t);
    if (img) gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, gl.RED, gl.UNSIGNED_BYTE, img); else gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, w, h, 0, gl.RED, gl.UNSIGNED_BYTE, data);
    for (const p of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, p, gl.NEAREST);
    for (const p of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, p, gl.CLAMP_TO_EDGE);
    return t;
  };
  // what a scene reads beside the numbers: the tile its noise is read from (the app's grain: 512 a side, its first row and
  // column again at its end), or Soul's figures (the app's souls.png, as it is)
  const want = {
    grain() {
      const d = new Uint8Array(513 * 513);
      for (let y = 0; y < 513; y++) for (let x = 0; x < 513; x++) { let h = Math.imul(x % 512, 1597334677) ^ Math.imul(y % 512, 3812015801); h = Math.imul(h ^ (h >>> 16), 2246822519); h = Math.imul(h ^ (h >>> 13), 3266489917); d[y * 513 + x] = h >>> 24; }
      return Promise.resolve(r8(513, 513, d));
    },
    souls: () => pull(base + 'souls.png', 'blob').then(b => createImageBitmap(b, { colorSpaceConversion: 'none', premultiplyAlpha: 'none' })).then(i => r8(0, 0, null, i)),
  };
  // (a file that didn't come is asked for once more, a moment later)
  const pull = (u, as, again = true) => fetch(u).then(r => r.ok ? r[as]() : Promise.reject(r.status)).catch(e => again ? new Promise(r => setTimeout(r, 1500)).then(() => pull(u, as, false)) : Promise.reject(e));
  // (where the browser can't say that a program is still being made, a mark is left behind it: the program is asked
  // about only once the card has done everything up to the mark, so the asking doesn't have to wait for it)
  const make = s => { const [fs, dvs, dfs] = s.src.split(/\/\/==\r?\n/); s.P = link(VS, fs); s.D = dvs ? link(dvs, dfs) : null; s.state = 'made'; if (!par) { s.mark = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0); s.at = performance.now(); gl.flush(); } };
  const need = s => s.tex && want[s.tex] ? (tex[s.tex] = tex[s.tex] || want[s.tex]()).then(t => { s.t = t; }) : Promise.resolve();
  // on the way from one mood's colour to another's: by its hue, the short way round, and its strength and its
  // brightness (not straight from one to the other: half way between two opposite colours that is grey)
  const hsv = ([r, g, b]) => { const v = Math.max(r, g, b), d = v - Math.min(r, g, b); return [d ? (v === r ? (g - b) / d + 6 : v === g ? (b - r) / d + 2 : (r - g) / d + 4) % 6 : 0, v ? d / v : 0, v]; };
  const blend = (a, b, t) => {
    const x = hsv(a), y = hsv(b), dh = x[1] && y[1] ? ((y[0] - x[0]) % 6 + 9) % 6 - 3 : 0, h = ((x[1] ? x[0] : y[0]) + dh * t + 6) % 6, s = x[1] + (y[1] - x[1]) * t, v = x[2] + (y[2] - x[2]) * t;
    return [5, 3, 1].map(n => { const k = (n + h) % 6; return v - v * s * Math.max(0, Math.min(k, 4 - k, 1)); });
  };
  const fill = (m, t, q, W, H) => {
    const f = q.frame || [W, H, 0, 0], rs = q.res || [W, H], c = q.to ? i => blend(rgb(m[i]), rgb(q.to[i]), q.mix) : i => rgb(m[i]);
    G.fill(0); G[0] = rs[0]; G[1] = rs[1]; G[2] = f[0]; G[3] = f[1];
    G.set(c(1), 4); G.set(c(2), 8); G.set(c(3), 12); G.set(c(4), 20);
    for (let i = 0; i < 4; i++) G[16 + i] = q.to ? m[5 + i] + (q.to[5 + i] - m[5 + i]) * q.mix : m[5 + i];
    G[24] = t; G[29] = .006; G[30] = q.oct || 7; G[31] = q.qf === undefined ? 3 : q.qf; G[35] = -.36; G[36] = q.ppp || 1; G[40] = q.step || 0; G[41] = q.done || 0; G[42] = q.since === undefined ? t : q.since; G[44] = q.win === undefined ? 1 : q.win; G[45] = f[2]; G[46] = f[3];
    gl.bindBuffer(gl.UNIFORM_BUFFER, ubo); gl.bufferSubData(gl.UNIFORM_BUFFER, 0, G);
  };
  const pass = (s, a) => {
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, s.t);
    gl.enable(gl.BLEND); gl.blendColor(0, 0, 0, a); gl.blendFunc(gl.CONSTANT_ALPHA, gl.ZERO);
    gl.useProgram(s.P); gl.drawArrays(gl.TRIANGLES, 0, 3);
    if (s.D) { gl.blendFunc(gl.CONSTANT_ALPHA, gl.ONE); gl.useProgram(s.D); gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, s.dots); }
  };
  const target = (g, i, W, H) => {
    let t = g.t[i];
    if (!t) { t = g.t[i] = { fb: gl.createFramebuffer(), tex: gl.createTexture(), w: 0, h: 0 }; gl.bindTexture(gl.TEXTURE_2D, t.tex);
      for (const p of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, p, gl.LINEAR); for (const p of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, p, gl.CLAMP_TO_EDGE); }
    // (its height kept in steps of 64, the picture in the rows it needs: one that grows or shrinks with the scroll isn't made anew each frame)
    const ah = Math.ceil(H / 64) * 64;
    if (t.w !== W || t.ah !== ah) { gl.bindTexture(gl.TEXTURE_2D, t.tex); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, W, ah, 0, gl.RGBA, gl.UNSIGNED_BYTE, null); gl.bindFramebuffer(gl.FRAMEBUFFER, t.fb); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t.tex, 0); t.w = W; t.ah = ah; }
    t.h = H; return t;
  };
  const api = {
    gl, G, scenes, get timed() { return !!timer; }, get par() { return !!par; },
    // (does the page have to wait while a scene is made? Not where the browser says when one is done. Elsewhere it is
    // found out, once the first one is made (known): how long the longest answer about one took)
    get known() { return !!par || built > 0; }, get waits() { return !par && !(built && worst < 30); },
    // ask for a scene ahead of time: its file, its picture, its program made off the main thread where the browser can
    ask(key, meta = {}) {
      let s = scenes[key]; if (s) return s;
      s = scenes[key] = { key, state: 'asked', dots: meta.dots || 0, tex: meta.tex || '', t: null, ms: 0 };
      Promise.all([pull(base + key + '.glsl.txt', 'text'), need(s)]).then(([src]) => { s.src = src; if (!lost) make(s); }).catch(e => { s.state = 'bad'; console.warn('background', key, e); });
      return s;
    },
    // is it ready to draw? (never waits: a program still being made says no)
    ready(key) {
      const s = scenes[key]; if (!s || lost) return false;
      if (s.state === 'ok') return true; if (s.state !== 'made') return false;
      const ps = [s.P, s.D].filter(Boolean), t0 = performance.now();
      if (par) { if (ps.some(p => !gl.getProgramParameter(p, par.COMPLETION_STATUS_KHR))) return false; }
      else if (s.mark) { const w = gl.clientWaitSync(s.mark, 0, 0); worst = Math.max(worst, performance.now() - t0); if (w === gl.TIMEOUT_EXPIRED && performance.now() - s.at < 12000) return false; gl.deleteSync(s.mark); s.mark = null; }
      const ok = ps.every(p => gl.getProgramParameter(p, gl.LINK_STATUS)); if (!par) { worst = Math.max(worst, performance.now() - t0); built++; }
      if (!ok) { s.state = 'bad'; console.warn('background', key, gl.getProgramInfoLog(s.P), s.D && gl.getProgramInfoLog(s.D)); return false; }
      s.state = 'ok'; return true;
    },
    bad: key => !!scenes[key] && scenes[key].state === 'bad',
    clear() { gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.disable(gl.SCISSOR_TEST); gl.viewport(0, 0, canvas.width, canvas.height); gl.clearColor(0, 0, 0, 1); gl.clear(gl.COLOR_BUFFER_BIT); },
    // straight onto the canvas (the lab page): mood [name, bg, a, b, ink, zoom, swirl, speed, glow]; t its clock (the app's:
    // 40 + seconds * speed) | q.a how much of it shows (from black) | q.frame [W, H, x, y] the canvas as a window of a bigger frame
    draw(key, m, t, q = {}) {
      if (!api.ready(key)) return false;
      gl.bindFramebuffer(gl.FRAMEBUFFER, null); fill(m, t, q, canvas.width, canvas.height);
      gl.viewport(0, 0, canvas.width, canvas.height); gl.disable(gl.SCISSOR_TEST); pass(scenes[key], q.a === undefined ? 1 : q.a);
      return true;
    },
    // into a picture of its own, W by H pixels: rows y0 to y1 of it (from the bottom) when a frame is drawn a piece at a time.
    // With q.back the pieces go into a second picture, shown only once whole (swap): the one on screen is never half new.
    // q.to q.mix: on the way to another mood's colours | q.since | q.oct q.qf | q.ppp | q.win
    // q.step q.done: Soul's film (the step of its loop the film's round starts at, and how many films are over)
    // q.frame [W, H, x, y]: the picture as a window of a frame of that size | q.res [W, H]: the size it counts as drawn
    // at, where that is not its own (a picture that reaches out of its frame, drawn as the frame alone would be)
    render(key, m, t, W, H, q = {}) {
      if (!api.ready(key)) return false;
      const s = scenes[key], g = targets[key] || (targets[key] = { t: [null, null], front: 0, has: false }), T = target(g, q.back ? 1 - g.front : g.front, W, H);
      gl.bindFramebuffer(gl.FRAMEBUFFER, T.fb); fill(m, t, q, W, H); gl.viewport(0, 0, W, H);
      const y0 = Math.max(0, Math.floor(q.y0 === undefined ? 0 : q.y0)), y1 = Math.min(H, Math.ceil(q.y1 === undefined ? H : q.y1)); if (y1 <= y0) return true;
      gl.enable(gl.SCISSOR_TEST); gl.scissor(0, y0, W, y1 - y0);
      // how long the card takes over it, where the browser tells: one piece at a time, read a few frames later
      const time = timer && !asked && !gl.getParameter(timer.GPU_DISJOINT_EXT) ? gl.createQuery() : null;
      if (time) gl.beginQuery(timer.TIME_ELAPSED_EXT, time);
      pass(s, 1);
      if (time) { gl.endQuery(timer.TIME_ELAPSED_EXT); asked = { time, s, px: W * (y1 - y0) }; }
      if (!q.back) g.has = true;
      return true;
    },
    swap(key) { const g = targets[key]; if (g && g.t[1 - g.front]) { g.front = 1 - g.front; g.has = true; } },
    // the card's time for a scene's last timed frame: { key, ms, px } once, when it is known
    took() {
      if (!asked || !gl.getQueryParameter(asked.time, gl.QUERY_RESULT_AVAILABLE)) return null;
      const a = asked, bad = gl.getParameter(timer.GPU_DISJOINT_EXT), ns = gl.getQueryParameter(a.time, gl.QUERY_RESULT); gl.deleteQuery(a.time); asked = null;
      return bad ? null : { key: a.s.key, ms: ns / 1e6, px: a.px };
    },
    has: key => !!targets[key] && targets[key].has,
    // a scene's picture onto the canvas: box [x, y, w, h] where the whole picture goes, clip [x, y, w, h] the part of the
    // canvas that is drawn (both in the canvas's pixels, y up) | a how much of it shows, over what is there
    put(key, box, clip, a = 1, soft) {
      const g = targets[key]; if (!g || !g.has || clip[2] <= 0 || clip[3] <= 0) return false;
      gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, canvas.width, canvas.height);
      gl.enable(gl.SCISSOR_TEST); gl.scissor(clip[0], clip[1], clip[2], clip[3]);
      gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, g.t[g.front].tex);
      gl.enable(gl.BLEND); gl.blendColor(0, 0, 0, a); gl.blendFunc(gl.CONSTANT_ALPHA, gl.ONE_MINUS_CONSTANT_ALPHA);
      const T = g.t[g.front]; gl.useProgram(put); gl.uniform4f(putR, box[0], box[1], box[2], box[3]); gl.uniform4f(putU, 1, T.h / T.ah, 1, (T.h - .5) / T.ah); gl.uniform4fv(putE, soft || [0, 0, 0, 0]); gl.drawArrays(gl.TRIANGLES, 0, 3);
      return true;
    },
    // pictures no longer shown are given back (all but `keep`)
    drop(keep) { for (const k of Object.keys(targets)) if (!keep.includes(k)) { for (const t of targets[k].t) if (t) { gl.deleteFramebuffer(t.fb); gl.deleteTexture(t.tex); } delete targets[k]; } },
  };
  // the browser took the graphics away (a phone left in a pocket): made again when it gives them back
  canvas.addEventListener('webglcontextlost', e => { e.preventDefault(); lost = true; });
  canvas.addEventListener('webglcontextrestored', () => { lost = false; start(); for (const s of Object.values(scenes)) if (s.src) { s.t = null; s.mark = null; s.state = 'asked'; need(s).then(() => make(s)).catch(e => { s.state = 'bad'; console.warn('background', s.key, e); }); } });
  return api;
};
