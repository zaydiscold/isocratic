// Reading what people write: sample names, numbers, units, dates and pasted cells. Nothing in here
// touches the page, so every rule can be tested by itself.

// Numbers ---------------------------------------------------------------

// "1,000" is a thousand and "31,25" is thirty-one and a quarter. "1.234,5" and "1,234.5" both work.
export function readNumber(text) {
  let t = String(text ?? '').trim().replace(/[\s\u00a0\u202f']/g, '').replace(/^\u2212/, '-');
  const comma = t.lastIndexOf(','), point = t.lastIndexOf('.');
  if (comma >= 0 && point >= 0) t = comma > point ? t.replaceAll('.', '').replace(',', '.') : t.replaceAll(',', '');
  else if (/^-?[1-9]\d{0,2}(,\d{3})+$/.test(t)) t = t.replaceAll(',', '');
  else if (comma >= 0) t = t.replace(',', '.');
  else if (/^-?[1-9]\d{0,2}(\.\d{3}){2,}$/.test(t)) t = t.replaceAll('.', '');
  return /^-?(\d+\.?\d*|\.\d+)(e[-+]?\d+)?$/i.test(t) ? Number(t) : null;
}

export const fixed = (v, places = 2) => (v == null || !Number.isFinite(v) ? '' : v.toLocaleString('en-US', { minimumFractionDigits: places, maximumFractionDigits: places }));

// Four significant digits, whatever the size. A trace amount must never read as 0.000.
export function short(v, digits = 4) {
  if (v == null || !Number.isFinite(v)) return '';
  if (v === 0) return '0';
  const size = Math.floor(Math.log10(Math.abs(v) * (1 + 1e-12)));
  if (size < -5 || size > 8) return v.toExponential(digits - 1).replace('e', ' × 10^').replace('^+', '^');
  return fixed(v, Math.max(0, digits - 1 - size));
}
// Areas and heights: two decimals, and more only when they are small.
export const size = (v) => (v == null || !Number.isFinite(v) ? '' : Math.abs(v) >= 1 || v === 0 ? fixed(v) : short(v, 3));
// A number a person typed, given back the way it was meant.
export const plain = (v) => (v == null ? '' : v.toLocaleString('en-US', { maximumSignificantDigits: 12 }));
// Nothing is "−0.0": the sign goes when the digits shown are all zero.
export const signed = (v, places = 1) => { if (v == null) return ''; const t = fixed(Math.abs(v), places); return `${!/[1-9]/.test(t) ? '' : v > 0 ? '+' : '−'}${t}`; };

// Units -----------------------------------------------------------------

// How many of the first unit in its family one of these is. Only units in one family convert.
const FAMILIES = [
  { 'pg/mL': 1e-6, 'ng/L': 1e-6, 'ng/mL': 1e-3, 'µg/L': 1e-3, 'mg/L': 1, 'µg/mL': 1, 'ng/µL': 1, 'g/L': 1e3, 'mg/mL': 1e3, 'µg/µL': 1e3 },
  { ppt: 1e-6, ppb: 1e-3, ppm: 1 },
  { pM: 1e-6, 'pmol/L': 1e-6, nM: 1e-3, 'nmol/L': 1e-3, 'pmol/mL': 1e-3, 'µM': 1, 'µmol/L': 1, 'nmol/mL': 1, mM: 1e3, 'mmol/L': 1e3, 'µmol/mL': 1e3 },
  { pg: 1e-6, ng: 1e-3, 'µg': 1, mg: 1e3 },
];
export function convert(value, from, to) {
  if (from === to || !from || !to) return value;
  const f = FAMILIES.find((x) => from in x && to in x);
  return f ? Number((value * f[from] / f[to]).toPrecision(12)) : null;
}

// "ugml", "UG/ML" and "ug-mL" all mean µg/mL, since a file name cannot hold a slash.
function readUnit(t) {
  const u = t.toLowerCase().replace(/μ|µ/g, 'u').replace(/[\s/_-]+/g, '');
  if (/^pp[mbt]$/.test(u)) return u;
  const m = u.match(/^([pnum]?)(g|mol)([mu]?l)$/);
  if (m) return `${m[1].replace('u', 'µ')}${m[2]}/${{ l: 'L', ml: 'mL', ul: 'µL' }[m[3]]}`;
  if (/^[pnu]g$|^mg$/.test(u)) return u.replace('u', 'µ');
  return /^\s*[pnumµμ]M$/.test(t) ? t.trim().replace(/u|μ/, 'µ') : null;
}
const MASS = /^(pg|ng|µg|mg)$/;

// Sample names ----------------------------------------------------------

// What a run is for, read from its name. It only says what the name says: a standard without a
// stated amount stays without one, and "Tablet 200 mg" is a sample.
export function guess(name) {
  const t = ` ${String(name).replace(/\.[a-z]{1,5}$/i, '').replace(/([A-Za-z]{2,})(\d)/g, '$1 $2').replace(/_+/g, ' ').replace(/-+(?=\D)|(?<=\D)-+/g, ' ')} `;
  const has = (...words) => new RegExp(`(^|[^a-z])(${words.join('|')})(?![a-z])`, 'i').test(t);
  const spiked = has('spiked?', 'spike', 'fortified', 'recovery');
  if (!spiked && (has('blank', 'blk', 'diluent') || /^[\s\d.]*(solvent|meoh|methanol|acetonitrile|acn|water|h2o|h2 o|mobile phase|buffer)[\s\d.]*$/i.test(t))) return { role: 'blank', amount: null, unit: null };
  const found = [...t.matchAll(/(\d[\d.,]*)\s*((?:[pnumµμ]?(?:g|mol)[\s/-]*[mµμu]?l|pp[mbt]|[pnumµμ]M|[pnumµμ]g)(?![A-Za-z]))/gi)]
    .map((m) => ({ amount: readNumber(m[1].replace(/[.,]+$/, '')), unit: readUnit(m[2]) })).filter((x) => x.unit && x.amount != null);
  const check = has('qc', 'qcs', 'check', 'ccv', 'icv', 'control', 'lqc', 'mqc', 'hqc'), standard = has('std', 'stds', 'standard', 'standards', 'cal', 'calib', 'calibration', 'calibrator', 'level', 'lvl');
  // A bare mass is an amount only where the name also says standard or check.
  const dose = found.find((x) => !MASS.test(x.unit)) ?? (check || standard ? found[0] : null);
  const role = spiked ? 'unknown' : check ? 'check' : standard || (dose && !has('samples?', 'unknown', 'unk')) ? 'standard' : 'unknown';
  return role === 'unknown' || !dose ? { role, amount: null, unit: null } : { role, ...dose };
}

// Orders names as a person would: 5 before 10.
export function inOrder(a, b) {
  const cut = (s) => String(s).split(/(\d[\d.,]*)/).map((v, i) => (i % 2 ? readNumber(v.replace(/[.,]+$/, '')) ?? 0 : v.toLowerCase()));
  const [p, q] = [cut(a), cut(b)];
  for (let i = 0; i < Math.min(p.length, q.length); i++) if (p[i] !== q[i]) return p[i] < q[i] ? -1 : 1;
  return p.length - q.length;
}

// Dates -----------------------------------------------------------------

const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'];
// The clock on the instrument as a number to sort by, without moving it between time zones.
export function clock(text) {
  const t = String(text ?? '').trim();
  const m = t.match(/^(\d{4})(\d\d)(\d\d)(\d\d)(\d\d)(\d\d)?/) ?? t.match(/^(\d{4})-(\d\d)-(\d\d)[T ](\d\d):(\d\d)(?::(\d\d))?/);
  if (m) return Date.UTC(+m[1], m[2] - 1, +m[3], +m[4], +m[5], +(m[6] ?? 0));
  const w = t.match(/^(\d{1,2})[-/. ]([a-z]{3})[a-z]*[-/. ](\d{4}|\d\d),?\s+(\d{1,2}):(\d\d)(?::(\d\d))?$/i), month = w ? MONTHS.indexOf(w[2].toLowerCase()) : -1;
  if (month < 0) return null;
  return Date.UTC(w[3].length === 4 ? +w[3] : +w[3] + (+w[3] < 70 ? 2000 : 1900), month, +w[1], +w[4], +w[5], +(w[6] ?? 0));
}
// Shows it as it was. Whatever is not a known pattern stays as written: 8/11 could be either month.
export function when(text) {
  const d = clock(text);
  return d == null || Number.isNaN(d) ? String(text ?? '').trim() : new Date(d).toLocaleString('en-GB', { day: 'numeric', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit', timeZone: 'UTC' });
}

// Tables ----------------------------------------------------------------

// A cell that starts like a formula would run in a spreadsheet. Text gets a quote in front. A
// number stays a number.
const safe = (v) => { const s = v == null ? '' : String(v); return typeof v !== 'number' && /^[=+\-@\t\r]/.test(s) && readNumber(s) == null ? `'${s}` : s; };
export const toCsv = (rows) => rows.map((r) => r.map((v) => { const s = safe(v); return /[",\n\r]/.test(s) ? `"${s.replaceAll('"', '""')}"` : s; }).join(',')).join('\r\n');
export const toTabs = (rows) => rows.map((r) => r.map((v) => safe(v).replace(/[\t\r\n]+/g, ' ')).join('\t')).join('\n');

// Cells copied from a spreadsheet, as rows of text.
export function readCells(text) {
  const rows = [[]];
  let cell = '', quoted = false;
  const t = text.replace(/\r\n?/g, '\n').replace(/\n$/, '');
  for (let i = 0; i < t.length; i++) {
    const c = t[i];
    if (quoted) { if (c === '"' && t[i + 1] === '"') { cell += '"'; i++; } else if (c === '"') quoted = false; else cell += c; }
    else if (c === '"' && cell === '') quoted = true;
    else if (c === '\t' || c === '\n') { rows.at(-1).push(cell.trim()); cell = ''; if (c === '\n') rows.push([]); }
    else cell += c;
  }
  rows.at(-1).push(cell.trim());
  return rows;
}

// What a pasted word means as a sample type.
export function readRole(text) {
  const t = text.trim().toLowerCase();
  if (/^(standard|std|cal|calibrator|calibration)/.test(t)) return 'standard';
  if (/^(check|qc|quality|control|ccv)/.test(t)) return 'check';
  if (/^(blank|blk|solvent)/.test(t)) return 'blank';
  return /^(sample|unknown|unk|test)/.test(t) ? 'unknown' : null;
}

// Settings from a file on top of the usual ones. Names that would reach into the language are left out.
export function merge(base, over) {
  for (const [k, v] of Object.entries(over ?? {})) {
    if (k === '__proto__' || k === 'constructor' || k === 'prototype') continue;
    const both = v && typeof v === 'object' && !Array.isArray(v) && base[k] && typeof base[k] === 'object' && !Array.isArray(base[k]);
    base[k] = both ? merge(base[k], v) : v;
  }
  return base;
}
