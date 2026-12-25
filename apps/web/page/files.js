// Files that hold more than one run, or that are only one together. What the files of a drop are is said in Blood (apps/page/work_open.blood).
import { askRuns } from './acts.js';
import { call } from './engine.js';
import { choose, el } from './view.js';
import { fromBase64 } from './work.js';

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
  await loadExtra();
  const { open, title, said, every: all, full, ways } = askRuns('workInside', file, list.map((x) => [x.number, x.name, !!x.empty])); if (open) return open;
  const boxes = full.map(([number]) => el('input', { type: 'checkbox', checked: true, value: String(number) }));
  const every = el('input', { type: 'checkbox', checked: true, onchange: () => boxes.forEach((b) => { b.checked = every.checked; }) });
  const follow = () => { const on = boxes.filter((b) => b.checked).length; every.checked = on === boxes.length; every.indeterminate = on > 0 && on < boxes.length; };
  const answer = await choose(title, el('div', { className: 'ticks inside' }, el('p', {}, said), el('label', { className: 'tick every' }, every, all),
    el('div', { className: 'pile', onchange: follow }, full.map(([number, name], i) => el('label', { className: 'tick' }, boxes[i], el('span', { className: 'soft' }, String(number)), name)))), ways);
  return answer === ways[0] ? boxes.filter((b) => b.checked).map((b) => +b.value) : [];
}
