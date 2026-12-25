// A small surprise on the empty first page of the website. Hold the right arrow key and the sample goes through
// again, faster each time, until the peaks dance to music made from their own numbers. Let go and the page is
// as it was. hold.js fetches this file when it is wanted, and it is in no other version of the app.
//
// The picture is only ever read. Everything drawn here is on a canvas of its own above the page, and everything
// heard is worked out from the peaks: retention gives the pitch and the place in the bar, height the
// loudness, width the length. The same list of cues drives the sound and the picture, so they cannot part.

const BUILD = [5, 3, 2, 1], HUSH = 1, DROP = 12; // Beats of each pass, of the silence, and where the dance begins.
const CHORDS = [[0, -4, 3, -2], [0, 3, -2, 5], [0, -2, -4, -2], [0, 5, -4, -2]]; // Roots against the key.
const THIRD = { 0: 3, 5: 3, '-4': 4, 3: 4, '-2': 4 }, FIVE = [0, 3, 5, 7, 10], KEYS = ['C', 'C♯', 'D', 'E♭', 'E', 'F', 'F♯', 'G', 'A♭', 'A', 'B♭', 'B'];
const LOUD = 0.3; // Of full. The loudest moment stays 4 dB under the top.
const STORE = 'isocratic-disco-sound';
const mix = (a, b, k) => a + (b - a) * k, clamp = (v, a = 0, b = 1) => Math.max(a, Math.min(b, v)), ease = (k) => 1 - (1 - clamp(k)) ** 3, soft = (k) => { k = clamp(k); return k * k * (3 - 2 * k); };

/** What a run sounds like. `peaks` need only t, h and w: when each comes out, how high and how wide it is. */
export function compose(peaks, x0, x1, calm = false) {
  const seed = Math.round(peaks.reduce((s, p) => s + p.t * 1000 + p.h, 0)), key = ((seed % 12) + 12) % 12, way = CHORDS[(seed >> 2) & 3], bpm = calm ? 76 : 120 + (((seed >> 3) % 7) + 7) % 7;
  const top = Math.max(...peaks.map((p) => p.h)), wide = Math.max(...peaks.map((p) => p.w)), a = Math.min(...peaks.map((p) => p.t)), b = Math.max(...peaks.map((p) => p.t));
  const root = 40 + ((key + 8) % 12); // The bass stays between E2 and E♭3.
  // At most a dozen peaks take part in the tune, the highest first. With few of them the bar is played twice.
  const cast = peaks.map((p, k) => ({ k, p })).sort((m, n) => n.p.h - m.p.h).slice(0, 12), span = cast.length < 6 ? 8 : 16, taken = new Set(), tune = [];
  for (const { k, p } of cast) {
    const u = b > a ? (p.t - a) / (b - a) : 0; let step = Math.round(u * (span - 2));
    for (let i = 0; i < span && taken.has(step); i++) step = (step + 1) % span;
    taken.add(step); tune.push(voice(k, p, u, step));
  }
  function voice(k, p, u, step) { const d = Math.round(u * 9); return { k, step, midi: root + 24 + FIVE[d % 5] + 12 * Math.floor(d / 5), loud: 0.35 + 0.65 * Math.sqrt(p.h / top), long: 0.14 + 0.42 * (p.w / wide) }; }
  const lone = new Map(tune.map((n) => [n.k, n])), all = peaks.map((p, k) => lone.get(k) ?? { ...voice(k, p, b > a ? (p.t - a) / (b - a) : 0, 0), loud: 0.2 });
  const passes = []; let at = 0; for (const beats of calm ? [8] : BUILD) { passes.push({ at, beats }); at += beats; }
  const chord = (bar) => { const r = way[bar & 3]; return [r, r + THIRD[r], r + 7]; };

  /** Everything that starts in one sixteenth, counted from the first. `b` is the beat it falls on. */
  function cues(n) {
    const out = [], from = n / 4, till = from + 0.25, put = (type, b, more) => out.push({ type, b, ...more });
    const sung = (pass, more) => all.forEach((v) => { const b = pass.at + ((peaks[v.k].t - x0) / (x1 - x0)) * pass.beats; if (b >= from && b < till) put('note', b, { ...v, ...more }); });
    if (calm) { const bar = Math.floor(from / 8); if (n % 32 === 0) put('pad', from, { midi: chord(bar).map((m) => root + 12 + m), beats: 8 }); sung({ at: bar * 8, beats: 8 }, { long: 0.9 }); return out; }
    if (from < DROP) {
      const last = from >= 8;
      for (const p of passes) sung(p);
      if (n === 0) { put('pad', 0, { midi: chord(0).map((m) => root + 12 + m), beats: 11 }); put('rise', 0, { beats: 11 }); }
      if (from >= 5 && from < 11 && n % 4 === 0) put('kick', from, { loud: 0.45 });
      if (from >= 8 && from < 11 && (from >= 10 || n % 2 === 0)) put('clap', from, { loud: 0.1 + 0.09 * (from - 8), last });
      return out;
    }
    const s = n % 16, bar = Math.floor((from - DROP) / 4) % 16, first = n === DROP * 4, quiet = bar >= 8 && bar < 12, again = bar >= 12, r = way[bar & 3], notes = chord(bar);
    if (s % 4 === 0 && !quiet && !(bar === 15 && s >= 12)) put('kick', from, { loud: 1 });
    if (s === 0 && (first || bar === 0 || bar === 8)) put('crash', from, {});
    if ((s === 4 || s === 12) && !quiet) put('clap', from, { loud: 0.5 });
    if (again && bar >= 14 && s % (bar === 15 ? 1 : 2) === 0) put('clap', from, { loud: 0.12 + s * 0.012 });
    if (s % 4 === 2) put('open', from, { loud: quiet ? 0.12 : 0.3 }); else if (!quiet) put('hat', from, { loud: s % 2 ? 0.07 : 0.13 });
    if (!quiet && [0, 2, 4, 6, 7, 10, 12, 14].includes(s)) put('bass', from, { midi: root + r + (s % 4 === 2 || s === 7 ? 12 : 0), beats: s === 7 ? 0.2 : 0.36 });
    if (quiet ? s === 0 : [0, 3, 6, 11, 14].includes(s)) put(quiet ? 'pad' : 'stab', from, { midi: notes.map((m) => root + 24 + m), beats: quiet ? 4 : 0.3 });
    if (bar === 12 && s === 0) put('rise', from, { beats: 16 });
    for (const v of tune) if (s % span === v.step) put('note', from, { ...v, midi: v.midi + (span === 8 && s >= 8 ? 12 : 0) });
    return out;
  }
  return { bpm, name: `${KEYS[root % 12]} minor`, cues, passes, calm };
}

/** The instruments, on any audio context, so that the same music can also be written to a file. */
export function band(ctx, out) {
  const hz = (m) => 440 * 2 ** ((m - 69) / 12), gain = (v, to) => { const g = ctx.createGain(); g.gain.value = v; g.connect(to); return g; };
  const press = ctx.createDynamicsCompressor(); Object.assign(press.threshold, { value: -16 }); press.ratio.value = 5; press.attack.value = 0.004; press.release.value = 0.16;
  const tone = ctx.createBiquadFilter(); tone.type = 'lowpass'; tone.frequency.value = 18000; tone.Q.value = 0.5;
  const master = gain(LOUD, out); tone.connect(press); press.connect(master);
  const drums = gain(0.9, tone), pump = gain(1, tone), echo = ctx.createDelay(1), back = gain(0.34, echo), wet = gain(0.3, pump); echo.connect(back); echo.connect(wet);
  const hiss = ctx.createBuffer(1, ctx.sampleRate, ctx.sampleRate), raw = hiss.getChannelData(0); let r = 7; for (let i = 0; i < raw.length; i++) { r = (r * 48271) % 2147483647; raw[i] = r / 1073741823.5 - 1; }
  const osc = (type, f, t, end, to, cents = 0) => { const o = ctx.createOscillator(); o.type = type; o.frequency.setValueAtTime(f, t); o.detune.value = cents; o.connect(to); o.start(t); o.stop(end); return o; };
  const env = (t, v, len, to, rise = 0.003) => { const g = gain(0, to); g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(v, t + rise); g.gain.setTargetAtTime(0, t + rise, len / 4); return g; };
  const sieve = (type, f, q, to) => { const b = ctx.createBiquadFilter(); b.type = type; b.frequency.value = f; b.Q.value = q; b.connect(to); return b; };
  const noise = (t, len, to) => { const s = ctx.createBufferSource(); s.buffer = hiss; s.loop = true; s.connect(to); s.start(t, (t * 7.3) % 0.9); s.stop(t + len); };
  const play = {
    kick(t, c) { const g = env(t, 0.95 * c.loud, 0.3, drums, 0.002), o = osc('sine', 150, t, t + 0.5, g); o.frequency.exponentialRampToValueAtTime(48, t + 0.09); if (c.loud > 0.9) { pump.gain.cancelScheduledValues(t); pump.gain.setValueAtTime(0.32, t); pump.gain.linearRampToValueAtTime(1, t + 0.26); } },
    clap(t, c) { for (const late of [0, 0.011, 0.023]) noise(t + late, 0.3, sieve('bandpass', 1500, 0.9, env(t + late, c.loud * 0.8, late ? 0.16 : 0.03, drums, 0.001))); },
    hat(t, c) { noise(t, 0.08, sieve('highpass', 8500, 0.7, env(t, c.loud, 0.05, drums, 0.001))); },
    open(t, c) { noise(t, 0.4, sieve('highpass', 7000, 0.7, env(t, c.loud, 0.24, drums, 0.001))); },
    crash(t) { noise(t, 1, sieve('highpass', 4200, 0.4, env(t, 0.34, 1.6, tone, 0.001))); osc('sine', 62, t, t + 0.9, env(t, 0.5, 0.8, tone)).frequency.exponentialRampToValueAtTime(30, t + 0.7); },
    bass(t, c, beat) { const len = c.beats * beat, f = sieve('lowpass', 300, 5, env(t, 0.42, len * 1.5, pump, 0.005)); f.frequency.setValueAtTime(1300, t); f.frequency.exponentialRampToValueAtTime(240, t + 0.16); osc('sawtooth', hz(c.midi), t, t + len * 2.4, f); osc('sine', hz(c.midi), t, t + len * 2.4, f); },
    stab(t, c, beat) { const f = sieve('lowpass', 2600, 1, env(t, 0.075, c.beats * beat * 2.2, pump, 0.004)); f.frequency.setTargetAtTime(700, t, 0.08); for (const m of c.midi) for (const d of [-9, 9]) osc('sawtooth', hz(m), t, t + 0.5, f, d); f.connect(echo); },
    pad(t, c, beat) { const len = c.beats * beat, g = gain(0, pump), f = sieve('lowpass', 500, 0.8, g); g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(0.045, t + len * 0.45); g.gain.setValueAtTime(0.045, t + len * 0.9); g.gain.linearRampToValueAtTime(0, t + len); f.frequency.setValueAtTime(400, t); f.frequency.linearRampToValueAtTime(1500, t + len); for (const m of c.midi) for (const d of [-7, 7]) osc('sawtooth', hz(m), t, t + len, f, d); },
    rise(t, c, beat) { const len = c.beats * beat, g = gain(0, tone), f = sieve('bandpass', 400, 1.6, g); g.gain.setValueAtTime(0.0001, t); g.gain.exponentialRampToValueAtTime(0.16, t + len); g.gain.linearRampToValueAtTime(0, t + len + 0.02); f.frequency.setValueAtTime(300, t); f.frequency.exponentialRampToValueAtTime(7000, t + len); noise(t, len + 0.05, f); },
    // One peak. A struck string with a little glass on top, brighter the higher the peak.
    note(t, c) { const g = env(t, 0.3 * c.loud, c.long * 2.4, pump, 0.004), f = sieve('lowpass', 900 + 5200 * c.loud, 2, g); f.frequency.setTargetAtTime(700, t, c.long * 0.5); osc('triangle', hz(c.midi), t, t + c.long * 4, f); osc('sawtooth', hz(c.midi), t, t + c.long * 4, gain(0.3, f), 6); osc('sine', hz(c.midi + 12), t, t + c.long * 3, gain(0.35, f)); g.connect(echo); },
  };
  return { master, tone, tempo: (bpm) => { echo.delayTime.value = 45 / bpm; }, play: (c, t, beat) => play[c.type]?.(t, c, beat) };
}

/** Reads the run into one number for every pixel across, so a long run costs a frame no more than a short one. */
function survey(look, box) {
  const { signal: s, peaks, colour } = look, f = look.place, left = f.pad.l + box.x, n = Math.max(2, Math.floor(f.iw)), lift = new Float32Array(n), foot = new Float32Array(n), who = new Int16Array(n).fill(-1);
  const seen = peaks.map((p, i) => ({ p, i })).filter(({ p }) => { const x = f.x(p.retention_min); return x >= f.pad.l && x <= f.pad.l + f.iw && p.height > 0; }).sort((a, b) => a.p.retention_min - b.p.retention_min);
  const cast = seen.map(({ p, i }) => ({ i, t: p.retention_min, h: p.height, w: p.width_half_min || (p.end_min - p.start_min) / 4, colour: colour(i), x: clamp(Math.round(f.x(p.retention_min) - f.pad.l), 0, n - 1), a: clamp(Math.floor(f.x(p.start_min) - f.pad.l), 0, n - 1), b: clamp(Math.ceil(f.x(p.end_min) - f.pad.l), 0, n - 1), y: p.baseline }));
  if (!cast.length) return null;
  const top = Math.max(...cast.map((c) => c.h));
  for (let c = 0; c < n; c++) {
    let i = 0; while (i < cast.length - 1 && cast[i + 1].x <= c) i++;
    const p = cast[i], q = cast[i + 1];
    const k = c <= p.b ? clamp((c - p.a) / (p.b - p.a || 1)) : 1, level = c > p.b && q ? mix(p.y[1], q.y[0], clamp((c - p.b) / (q.a - p.b || 1))) : mix(p.y[0], p.y[1], k);
    const from = Math.max(0, Math.floor((f.t(c + f.pad.l) - s.start_min) / s.step_min)), to = Math.min(s.values.length - 1, Math.max(from, Math.floor((f.t(c + 1 + f.pad.l) - s.start_min) / s.step_min)));
    let far = 0; for (let j = from; j <= to; j++) { const v = s.values[j] - level; if (Math.abs(v) > Math.abs(far)) far = v; }
    foot[c] = f.y(level) + box.y; lift[c] = clamp(far, -top * 0.1, top * 1.05) * (f.ih / (look.view.y1 - look.view.y0));
  }
  // Two peaks that share a stretch are parted at the lowest point between them.
  cast.forEach((p, i) => { const q = cast[i + 1]; if (q && p.b >= q.a) { let low = p.x; for (let c = p.x; c <= q.x; c++) if (lift[c] < lift[low]) low = c; p.b = low; q.a = low; } });
  cast.forEach((p, i) => who.fill(i, p.a, p.b + 1));
  return { n, left, lift, foot, who, cast, top, floor: f.pad.t + f.ih + box.y, x0: f.t(f.pad.l), x1: f.t(f.pad.l + f.iw) };
}

let on = null;
/** Starts the dance. `look` says what is on the page; `again` asks the page to paint its own charts once more. */
export function play(look, again = () => {}) {
  if (on) return on;
  const root = document.documentElement, calm = matchMedia('(prefers-reduced-motion: reduce)').matches, real = look.canvas, at = real.getBoundingClientRect(), room = look.stage.getBoundingClientRect();
  const W = Math.round(room.width), H = Math.round(at.bottom - room.top), run = survey(look, { x: at.left - room.left, y: at.top - room.top });
  if (!run) return null;
  const song = compose(run.cast, run.x0, run.x1, calm), beat = 60 / song.bpm, { n, cast } = run;
  const layer = document.createElement('div'), canvas = document.createElement('canvas'), pen = canvas.getContext('2d'), dots = Math.min(2, devicePixelRatio || 1);
  layer.className = 'disco'; layer.style.cssText = `left:${room.left}px;top:${room.top}px;width:${W}px;height:${H}px`; canvas.width = W * dots; canvas.height = H * dots; canvas.setAttribute('aria-hidden', 'true');
  const bar = document.createElement('div'), title = document.createElement('span'), mute = document.createElement('button'), pace = document.createElement('b');
  bar.className = 'disco-bar'; title.textContent = `${look.title} in ${song.name}`; mute.type = 'button'; mute.tabIndex = -1; bar.append(pace, title, mute); layer.append(canvas, bar); document.body.append(layer);

  // Sound. It is made on the key press that began all this, never before.
  let quiet = false; try { quiet = localStorage.getItem(STORE) === 'off'; } catch { /* Not remembered here. */ }
  let ctx = null, music = null; try { ctx = new AudioContext({ latencyHint: 'interactive' }); music = band(ctx, ctx.destination); music.tempo(song.bpm); ctx.resume().catch(() => {}); } catch { ctx = null; }
  const loud = () => { mute.textContent = quiet ? 'Sound off' : 'Sound on'; mute.setAttribute('aria-pressed', String(quiet)); mute.title = 'Mute (M)'; music?.master.gain.setTargetAtTime(quiet ? 0 : LOUD, ctx.currentTime, 0.015); };
  const hush = () => { quiet = !quiet; try { localStorage.setItem(STORE, quiet ? 'off' : 'on'); } catch { /* Not remembered here. */ } loud(); };
  if (quiet && music) music.master.gain.value = 0;
  loud();

  // Time comes from the sound when there is one, smoothed, because it moves in blocks.
  const LEAD = 0.06, t0 = performance.now(); let zero = null, drift = 0, asked = 0, drawn = 0, ended = 0, raf = 0, timer = 0, wasDark = false;
  const clock = () => {
    const p = (performance.now() - t0) / 1000 - LEAD;
    if (ctx?.state === 'running') { if (zero == null) { zero = ctx.currentTime + LEAD - Math.max(0, p + LEAD); drift = 0; } const off = ctx.currentTime - zero - (ctx.outputLatency || 0) - p; drift = Math.abs(off - drift) > 0.08 ? off : drift + (off - drift) * 0.04; }
    return p + drift;
  };
  const book = [], fill = () => { if (ended) return; const now = clock(); while (asked * 0.25 * beat < now + 0.18) { for (const c of song.cues(asked)) { book.push(c); if (zero != null) { const t = zero + c.b * beat; if (t > ctx.currentTime - 0.03) music.play(c, Math.max(t, ctx.currentTime), beat); } } asked++; } };

  // Picture. `hit` is when each peak last sounded, in beats, and `ghosts` are the traces of the beats gone by.
  const hit = cast.map(() => [-9, 0]), ghosts = []; let kicked = -9, dropped = false, lean = 0;
  const bounce = (age, stiff = 5.5, turn = 13) => (age < 0 ? 0 : Math.min(1, age / 0.035) * Math.exp(-stiff * age) * Math.cos(turn * age));
  const goal = cast.map((c) => ((H * 0.62) * (0.4 + 0.6 * Math.sqrt(c.h / run.top))) / Math.max(1, Math.max(...run.lift.subarray(Math.max(0, c.x - 2), c.x + 3)))), size = new Float32Array(cast.length), up = new Float32Array(n), scale = new Float32Array(n), high = new Float32Array(n);
  const css = getComputedStyle(root), ink = () => css.getPropertyValue('--ink').trim(), axis = css.getPropertyValue('--axis').trim(); let line = ink();
  const wideX = (c, m) => mix(run.left + c, 26 + (c / (n - 1)) * (W - 52), m);
  const rainbow = () => { const g = pen.createLinearGradient(26, 0, W - 26, 0); let last = -1; for (const c of cast) { const x = clamp(c.x / (n - 1)); if (x > last) { g.addColorStop(x, c.colour); last = x; } } return g; }, colours = rainbow();
  const jump = (el, k, tall = 1, wait = 0) => el?.animate?.([{ transform: 'none', easing: 'cubic-bezier(.15,.7,.3,1)' }, { transform: k, offset: 0.24, easing: 'cubic-bezier(.4,0,.3,1)' }, { transform: 'none' }], { duration: beat * 900 * tall, delay: wait });
  const crowd = look.crowd?.() ?? [];
  let turn = 0;

  function react(c) {
    if (c.type === 'note') { const k = c.k; hit[k] = [c.b, c.loud]; }
    if (c.type === 'kick') { kicked = c.b; if (dropped && !calm) { turn++; crowd.forEach((el, i) => jump(el, i % 2 === turn % 2 ? `translateY(${c.b === DROP ? -14 : -6}px)` : 'translateY(2px)', 1, (i % 7) * 12)); } }
  }
  function heights(b, m) {
    const since = (x) => (b - x) * beat, k = bounce(since(kicked), 7, 11);
    for (let i = 0; i < cast.length; i++) { const own = bounce(since(hit[i][0])) * (0.4 + 0.6 * hit[i][1]); size[i] = mix(1 + 0.16 * own, goal[i] * (0.62 + 0.55 * own + 0.12 * k + 0.35 * bounce(since(DROP), 3.2, 9)), m); }
    // How much each column is enlarged changes softly from one peak to the next. What lies between peaks stays as low as it is.
    const R = 6; let sum = 0; const of = (c) => { const i = run.who[clamp(c, 0, n - 1)]; return i < 0 ? 1 : size[i]; };
    for (let c = -R; c < R; c++) sum += of(c); for (let c = 0; c < n; c++) { sum += of(c + R); scale[c] = sum / (2 * R + 1); sum -= of(c - R); }
    for (let c = 0; c < n; c++) { up[c] = run.lift[c] * scale[c]; if (up[c] > high[c]) high[c] = up[c]; }
  }
  const trace = (path, m, a = 0, z = n - 1, step = 1, from = up) => { for (let c = a; c <= z; c += step) { const h = from[c]; path.lineTo(wideX(c, m) + lean * h, mix(run.foot[c], run.floor - 6, m) - h); } };

  function picture(now) {
    const b = now / beat, going = ended ? clamp((performance.now() - ended) / 380) : 0, m = calm ? 0 : ease((b - DROP) * 2.4) * (1 - soft(going)) * (b >= DROP ? 1 : 0);
    pen.setTransform(dots, 0, 0, dots, 0, 0); pen.clearRect(0, 0, W, H); pen.lineJoin = 'round'; pen.lineCap = 'round';
    heights(b, m); lean = m * 0.16 * Math.sin(b * Math.PI) * (0.7 + 0.3 * Math.cos(b * Math.PI * 2));
    const floor = run.floor - 6, far = m * (ended ? clamp(1 - going * 4.5) : 1);
    // The way back: each beat one more injection stands behind the last, and all of them move off.
    if (far > 0) for (let g = ghosts.length - 1; g >= 0; g--) {
      const age = b - ghosts[g].b, s = 0.87 ** age, y = mix(H * 0.2, floor, s); if (age > 13) { ghosts.length = g; continue; }
      pen.setTransform(dots * s, 0, 0, dots * s, dots * (W / 2) * (1 - s), dots * (y - floor * s));
      pen.globalAlpha = far; pen.fillStyle = 'rgba(9,12,16,.82)'; pen.fill(ghosts[g].path); pen.globalAlpha = far * clamp(age * 3) * (0.16 + 0.84 * s); pen.strokeStyle = colours; pen.lineWidth = 1.9 / s ** 0.6; pen.stroke(ghosts[g].path);
    }
    pen.setTransform(dots, 0, 0, dots, 0, 0); pen.globalAlpha = 1;
    // Light from the detector lamp, through whichever peak is sounding.
    if (far > 0) { pen.globalCompositeOperation = 'lighter'; cast.forEach((c, i) => { const age = (b - hit[i][0]) * beat, v = Math.exp(-4.2 * age) * Math.min(1, age / 0.05) * hit[i][1] * far; if (v < 0.03) return; const x = wideX(c.x, m) + lean * up[c.x], y = floor - up[c.x], way = lean * 1100, g = pen.createLinearGradient(0, y, 0, 0); g.addColorStop(0, c.colour); g.addColorStop(1, 'transparent'); pen.globalAlpha = 0.95 * v; pen.fillStyle = g; pen.beginPath(); pen.moveTo(x - 3, y); pen.lineTo(x + way - 80, 0); pen.lineTo(x + way + 80, 0); pen.lineTo(x + 3, y); pen.fill(); }); pen.globalCompositeOperation = 'source-over'; pen.globalAlpha = 1; }

    // Where the sample is on its way through, and how much of the trace is there.
    let head = n - 1, pass = -1, flat = 1;
    if (calm) head = ((b % 8) / 8) * (n - 1);
    else if (b < DROP) { pass = song.passes.findIndex((p) => b >= p.at && b < p.at + p.beats); if (pass >= 0) head = ((b - song.passes[pass].at) / song.passes[pass].beats) * (n - 1); else if (b >= DROP - HUSH) flat = 1 - ease((b - DROP + HUSH) * 2.6); }
    if (b < 0) head = 0;
    if (flat < 1) for (let c = 0; c < n; c++) up[c] = up[c] * flat + Math.sin(c * 1.7 + b * 90) * 0.7 * (1 - flat);
    if (far > 0) { const body = new Path2D(); body.moveTo(wideX(0, m), floor + 6); trace(body, m); body.lineTo(wideX(n - 1, m), floor + 6); body.closePath(); pen.globalAlpha = 0.86 * far; pen.fillStyle = 'rgb(9,12,16)'; pen.fill(body); pen.globalAlpha = 1; }
    const z = Math.round(head), whole = calm || ended ? 1 : 0;
    cast.forEach((c, i) => {
      const lit = Math.exp(-3.4 * Math.max(0, (b - hit[i][0]) * beat)) * (b >= hit[i][0] ? 1 : 0), shape = (to) => { const p = new Path2D(); p.moveTo(wideX(c.a, m), mix(run.foot[c.a], floor, m)); trace(p, m, c.a, to); p.lineTo(wideX(to, m), mix(run.foot[to], floor, m)); p.closePath(); return p; };
      if ((pass > 0 || whole) && z < c.b) { pen.globalAlpha = calm ? 0.28 : 0.1; pen.fillStyle = c.colour; pen.fill(shape(c.b)); }
      if (z > c.a) { pen.globalAlpha = mix(0.34 + 0.5 * lit, 0.62 + 0.38 * lit, m); pen.fillStyle = c.colour; pen.fill(shape(Math.min(z, c.b))); }
    });
    const path = (a, to) => { const p = new Path2D(); trace(p, m, a, to); return p; };
    if (z < n - 1) { pen.globalAlpha = pass > 0 || whole ? 0.35 : 1; pen.strokeStyle = axis; pen.lineWidth = 1; if (pass > 0 || whole) pen.stroke(path(z, n - 1)); else { pen.beginPath(); pen.moveTo(run.left + z, run.foot[z]); pen.lineTo(run.left + n - 1, run.foot[n - 1]); pen.stroke(); } }
    const lead = path(0, z); pen.globalAlpha = 1;
    if (m > 0) { pen.globalAlpha = 0.34 * m; pen.strokeStyle = colours; pen.lineWidth = 12; pen.stroke(lead); pen.globalAlpha = 1; }
    pen.strokeStyle = wasDark ? '#fff' : line; pen.lineWidth = mix(1.35, 2.8, m); pen.stroke(lead);
    if (z < n - 1 && !ended) { const x = run.left + z, y = run.foot[z] - up[z]; pen.strokeStyle = axis; pen.lineWidth = 1; pen.beginPath(); pen.moveTo(x, at.top - room.top + 26); pen.lineTo(x, run.floor); pen.stroke(); pen.fillStyle = line; pen.beginPath(); pen.arc(x, y, 3.5, 0, 7); pen.fill(); }
    // The page's own picture fades out at the start and in at the end, so nothing jumps.
    const still = ended ? soft(going * 1.6 - 0.6) : 1 - clamp((b * beat + LEAD) / 0.25);
    const part = (x, y, w, h) => { const q = real.width / at.width; pen.drawImage(real, x * q, y * q, w * q, h * q, at.left - room.left + x, at.top - room.top + y, w, h); };
    if (m === 0 && !ended && real.isConnected) { const l = run.left - (at.left - room.left) - 6, f = run.floor - (at.top - room.top) + 1; if (l > 30) part(0, 0, l, at.height); if (at.height - f > 12) part(l, f, at.width - l, at.height - f); }
    if (still > 0 && real.isConnected) { pen.globalAlpha = still; pen.drawImage(real, at.left - room.left, at.top - room.top, at.width, at.height); pen.globalAlpha = 1; }
    return { b, m, pass, going };
  }
  function lights(want) { if (want === wasDark) return; wasDark = want; root.dataset.disco = want ? 'drop' : 'on'; line = ink(); }
  function frame() {
    raf = 0; const now = clock(), b = now / beat;
    while (book.length && book[0].b <= b) react(book.shift());
    if (!calm && !dropped && b >= DROP && !ended) { dropped = true; high.fill(0); drawn = DROP; lights(true); }
    if (ended && dropped && performance.now() - ended > 80) lights(false);
    const seen = picture(now);
    if (dropped && !ended && Math.floor(b) > drawn) { drawn = Math.floor(b); const p = new Path2D(), was = lean; lean = 0; trace(p, 1, 0, n - 1, 2, high); lean = was; high.fill(0); ghosts.unshift({ b, path: p }); }
    const speed = calm ? '' : b < 11 ? `${(BUILD[0] / BUILD[Math.max(0, seen.pass)]).toFixed(1)}×` : b < DROP ? '' : `${song.bpm} bpm`; if (pace.textContent !== speed) pace.textContent = speed;
    if (!ended && (!real.isConnected || !look.still())) { stop(true); return; }
    if (ended && seen.going >= 1) { leave(); return; }
    raf = requestAnimationFrame(frame);
  }

  function stop(now) {
    if (ended && !now) return;
    if (!ended) { ended = performance.now(); clearInterval(timer); bar.remove(); if (music) { const t = ctx.currentTime; music.tone.frequency.cancelScheduledValues(t); music.tone.frequency.setValueAtTime(9000, t); music.tone.frequency.exponentialRampToValueAtTime(160, t + 0.3); music.master.gain.setTargetAtTime(0, t + 0.06, 0.07); } }
    if (now || calm) leave();
  }
  function leave() {
    if (on !== self) return;
    on = null; cancelAnimationFrame(raf); clearInterval(timer); for (const [type, f] of ears) removeEventListener(type, f, true); document.removeEventListener('visibilitychange', gone);
    for (const el of crowd) for (const a of el.getAnimations()) if (!(a instanceof CSSTransition) && !(a instanceof CSSAnimation)) a.cancel();
    layer.remove(); delete root.dataset.disco; if (dropped && !calm) afresh(); again(); const c = ctx; if (c) setTimeout(() => c.close().catch(() => {}), 350);
  }
  // Small text beside a hopping row keeps faintly different edges until the whole page is drawn again. Two frames of this do it, unseen.
  function afresh() { root.dataset.discoEnd = ''; const off = () => delete root.dataset.discoEnd; requestAnimationFrame(() => requestAnimationFrame(off)); setTimeout(off, 200); }
  const gone = () => stop(true), ears = [
    ['keyup', (e) => { if (e.key === 'ArrowRight') stop(); }],
    // Any other key or a click ends it, and then does what it always does.
    ['keydown', (e) => { if (e.key === 'ArrowRight') { if (e.repeat || ended) { e.preventDefault(); e.stopImmediatePropagation(); } } else if (e.key.toLowerCase() === 'm' && !e.metaKey && !e.ctrlKey && !e.altKey) { e.preventDefault(); e.stopImmediatePropagation(); if (!e.repeat) hush(); } else stop(true); }],
    ['pointerdown', (e) => { if (mute.contains(e.target)) { e.preventDefault(); hush(); } else stop(true); }],
    ['wheel', gone], ['resize', gone], ['blur', (e) => { if (e.target === window) gone(); }], ['pagehide', gone],
  ];
  for (const [type, f] of ears) addEventListener(type, f, { capture: true, passive: false }); document.addEventListener('visibilitychange', gone);
  root.dataset.disco = 'on'; fill(); timer = setInterval(fill, 30); const self = { stop, song, state: () => ({ beat: clock() / beat, dropped, ended: !!ended, sound: ctx?.state, quiet, nodes: ghosts.length }) }; on = self; raf = requestAnimationFrame(frame);
  return self;
}
