// Asks Blood. The page's rules live in the engine's file; this hands a question over and brings the
// answer back. A question is a list as JSON, the name of what is asked first, and the answer is JSON.
// Nothing in here knows what is asked.
const toBytes = new TextEncoder(), toText = new TextDecoder();
let inside = null, whenStopped = () => {}, whenLater = () => {}, bloodSaw;
// What Blood says when it is asked for something that arrives with the tools (LATER in apps/page/ask.blood).
const LATER = 'Load the analysis tools first.';

/** Says which engine answers, what to do when it stops in the middle of an answer, and what when it wants the tools. A new one has seen nothing. */
export function bloodIn(wasm, onStop = () => {}, onLater = () => {}) { inside = wasm; whenStopped = onStop; whenLater = onLater; bloodSaw = undefined; }
/** Lets Blood see the page's state before it is asked about it: `show` is run once for each new `mark`, and again after a new start. */
export function bloodSees(mark, show) { if (bloodSaw !== mark || mark === undefined) { show(); bloodSaw = mark; } }

// JSON has no number that is not finite and drops the sign of a zero, so those travel as `{"~":"NaN"}`.
const odd = (v) => !Number.isFinite(v) || Object.is(v, -0);
const simple = (v) => v == null || typeof v === 'string' || typeof v === 'boolean' || (typeof v === 'number' && !odd(v));
const outward = (k, v) => (typeof v === 'number' && odd(v) ? { '~': Object.is(v, -0) ? '-0' : String(v) } : v);
const inward = (k, v) => (v && typeof v['~'] === 'string' && Object.keys(v).length === 1 ? Number(v['~']) : v);

// One exchange with Blood: the request goes in as JSON, and a copy of the bytes of the reply comes back.
function bloodExchange(list) {
  if (!inside) throw new Error('The engine is still arriving');
  const w = inside, asked = toBytes.encode(list.every(simple) ? JSON.stringify(list) : JSON.stringify(list, outward));
  try {
    const at = w.iso_alloc(asked.length);
    new Uint8Array(w.memory.buffer, at, asked.length).set(asked);
    const packed = BigInt.asUintN(64, w.iso_page(at, asked.length)), reply = Number(packed & 0xffffffffn), length = Number(packed >> 32n);
    const bytes = new Uint8Array(w.memory.buffer, reply, length).slice();
    w.iso_free(at, asked.length); w.iso_free(reply, length);
    return bytes;
  } catch (e) { whenStopped(); throw e; }
}
const bloodRefused = (text) => { if (text.slice(1) === LATER) whenLater(); return new Error(text.slice(1)); };
const bloodJson = (text) => JSON.parse(text, text.includes('"~"') ? inward : undefined);

/** What Blood answers to `name` with what follows it. What Blood refuses is thrown in its words. */
export function blood(name, ...args) {
  const text = toText.decode(bloodExchange([name, ...args]));
  if (text[0] === '!') throw bloodRefused(text);
  return bloodJson(text);
}

// Drawings ------------------------------------------------------------------

// A drawing comes back as numbers: the code of a stroke, then what it needs (apps/page/pen.blood has
// the same codes). Here each code is what a canvas calls it and how many numbers it takes; a third
// entry says that a text comes first, by its place in the list of texts.
const PEN = [null, ['beginPath', 0], ['closePath', 0], ['stroke', 0], ['fill', 0], ['save', 0], ['restore', 0], ['clip', 0], ['moveTo', 2], ['lineTo', 2], ['rect', 4], ['fillRect', 4], ['strokeRect', 4], ['clearRect', 4], ['arc', 5],
  ['quadraticCurveTo', 4], ['bezierCurveTo', 6], ['translate', 2], ['rotate', 1], ['scale', 2], ['fillText', 2, true], ['strokeText', 2, true]];
const PEN_WORD = { 22: 'fillStyle', 23: 'strokeStyle', 24: 'font', 25: 'textAlign', 26: 'textBaseline', 27: 'lineCap', 28: 'lineJoin' }, PEN_NUMBER = { 29: 'lineWidth', 30: 'globalAlpha', 31: 'lineDashOffset' };
// A picture of points in one colour, from how much of it covers each.
function dotted(cols, rows, tint, covers) {
  const box = new OffscreenCanvas(cols, rows || 1), image = new ImageData(cols, rows || 1), points = new Uint32Array(image.data.buffer), colour = (tint >> 16) | (tint & 0xff00) | ((tint & 255) << 16);
  covers.forEach((c, i) => { points[i] = (c << 24) | colour; });
  box.getContext('2d').putImageData(image, 0, 0); return box;
}
function playStrokes(ctx, n, texts) {
  let picture;
  for (let i = 0; i < n.length;) {
    const code = n[i++], stroke = PEN[code];
    if (stroke) { const [name, count, worded] = stroke; if (worded) ctx[name](texts[n[i++]], n[i], n[i + 1]); else if (count === 2) ctx[name](n[i], n[i + 1]); else ctx[name](...n.subarray(i, i + count)); i += count; }
    else if (PEN_WORD[code]) ctx[PEN_WORD[code]] = texts[n[i++]];
    else if (PEN_NUMBER[code]) ctx[PEN_NUMBER[code]] = n[i++];
    else if (code === 32) { const k = n[i++]; ctx.setLineDash([...n.subarray(i, i + k)]); i += k; }
    else if (code === 33) { const k = n[i++]; for (let p = 0; p < k; p++) { if (p) ctx.lineTo(n[i + 2 * p], n[i + 2 * p + 1]); else ctx.moveTo(n[i], n[i + 1]); } i += 2 * k; }
    else if (code === 34) { const cols = n[i++], rows = n[i++], tint = parseInt(texts[n[i++]].slice(1), 16); picture = dotted(cols, rows, tint, new Uint8Array(n.buffer, n.byteOffset + 8 * i, cols * rows)); i += Math.ceil(cols * rows / 8); }
    else if (code === 35) { const [row, x, y, w, h] = n.subarray(i, i += 5); ctx.imageSmoothingEnabled = false; ctx.drawImage(picture, 0, row, picture.width, 1, x, y, w, h); }
    else throw new Error(`A drawing holds a stroke that nobody knows: ${code}`);
  }
}
/**
 * Has Blood make the drawing `name` and plays it on `ctx`: a canvas, or a pen that answers to the same words.
 * Gives back what the drawing says besides. A text whose width Blood has not seen is measured here, once, and
 * the drawing is asked for again; `ctx.penKind` names a pen that measures in its own way.
 */
export function bloodDraws(ctx, name, ...args) {
  const kind = ctx.penKind ?? '';
  for (let round = 0; ; round++) {
    const bytes = bloodExchange(['draw', name, kind, ...args]);
    if (bytes[0] !== 35) throw bloodRefused(toText.decode(bytes));
    const count = new DataView(bytes.buffer).getUint32(4, true), more = bloodJson(toText.decode(bytes.subarray(8 + 8 * count)));
    if (more.wants.length && round < 2) { const was = ctx.font; blood('widths', kind, more.wants.map(([font, text]) => { ctx.font = font; return [font, text, ctx.measureText(text).width]; })); ctx.font = was; continue; }
    playStrokes(ctx, new Float64Array(bytes.buffer, 8, count), more.texts);
    return more.answer;
  }
}
