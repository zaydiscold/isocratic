// What to do with the files of a drop: which to read, which belong to another, and which injections of an archive to open.
import { call } from './engine.js';
import { choose, el } from './view.js';
import { fromBase64 } from './work.js';

/** The .D folder a file lies in. An instrument writes one for every run. */
export const folderOf = (path) => path.match(/(.*\.d)\//i)?.[1];
export const rawOf = (path) => path.match(/(.*\.raw)\//i)?.[1];
const base = (path) => path.split('/').pop();
// Settings, reports and logs that instrument software keeps beside its runs. Hidden files too.
const ASIDE = /\.(pdf|xml|m|reg|ini|log|bak|jpg|png|docx?|xls|ms|acaml|scml|rx|amx|sqx|lcm|gcm|lcb|gcb|mtx|met|seq|html?)$|(^|\/)\.[^/]*$/i;

/** Looks at all names together, since what a file is worth depends on what lies beside it. */
export function sortedOut(paths) {
  const traces = new Set(paths.filter((p) => /\.(ch|uv)$/i.test(p)).map(folderOf).filter(Boolean));
  // A workbook beside runs in a folder is somebody's report. Alone, or picked by hand, it may hold a trace.
  const book = /\.xls[xm]$/i, lone = !paths.some((p) => !book.test(p) && !ASIDE.test(p));
  const skip = (path) => {
    const dir = folderOf(path);
    // Text in a run folder is a printed table or a copy of the traces. It counts only where there are no traces.
    if (dir) return !(traces.has(dir) ? /\.(ch|uv|cdf)$/i : /\.(ch|cdf|csv|txt)$/i).test(path);
    if (/\.(rslt|sirslt)\//i.test(path)) return !/\.dx$/i.test(path) || base(path).startsWith('.');
    return paths.length > 1 && (ASIDE.test(path) || book.test(path) && path.includes('/') && !lone);
  };
  // Waters MassLynx keeps a run in a folder too, whose files only make sense together.
  const waters = [...new Set(paths.map(rawOf).filter(Boolean))];
  return { skip, waters, beside: (dir) => paths.filter((p) => folderOf(p) === dir && !/\.(ch|uv)$/i.test(p)).map(base) };
}

/** The files of a Waters folder as the one file the engine reads. Mass spectra, which can be gigabytes, are not touched. */
export async function packedRun(files) {
  const list = files.map((f) => [f.name, f.size]), read = async (f) => new Uint8Array(await f.arrayBuffer()), about = files.find((f) => /^_functns\.inf$/i.test(f.name));
  const need = call('raw_files', { files: list }, about ? await read(about) : undefined).take, all = new Uint8Array(need.reduce((n, i) => n + files[i].size, 0));
  let at = 0;
  for (const i of need) { all.set(await read(files[i]), at); at += files[i].size; }
  return fromBase64(call('raw_pack', { files: need.map((i) => list[i]) }, all).data);
}

/** The injections in a file that holds a sequence. Null for a file that is one run. */
export const inOneArchive = (bytes) => (bytes[0] === 0x50 && bytes[1] === 0x4b ? call('inside', {}, bytes).injections : null);

/** Asks which injections to open. Resolves to their numbers. */
export async function whichToOpen(file, list) {
  const full = list.filter((x) => !x.empty), gone = list.length - full.length;
  // With none left, asking for the first makes the engine say what is wrong with the file.
  if (full.length < 2) return [full[0]?.number ?? 1];
  const boxes = full.map((x) => el('input', { type: 'checkbox', checked: true, value: String(x.number) }));
  const every = el('input', { type: 'checkbox', checked: true, onchange: () => boxes.forEach((b) => { b.checked = every.checked; }) });
  const follow = () => { const on = boxes.filter((b) => b.checked).length; every.checked = on === boxes.length; every.indeterminate = on > 0 && on < boxes.length; };
  const answer = await choose(`${file} holds ${full.length} runs`, el('div', { className: 'ticks inside' }, el('p', {}, `Tick the ones to open.${gone ? ` ${gone} more ${gone > 1 ? 'hold' : 'holds'} no signal and ${gone > 1 ? 'are' : 'is'} left out.` : ''}`),
    el('label', { className: 'tick every' }, every, 'All of them'),
    el('div', { className: 'pile', onchange: follow }, full.map((x, i) => el('label', { className: 'tick' }, boxes[i], el('span', { className: 'soft' }, String(x.number)), x.name)))), ['Open', 'Cancel']);
  return answer === 'Open' ? boxes.filter((b) => b.checked).map((b) => +b.value) : [];
}
