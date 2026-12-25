// Results for other programs: AIA files, workbooks with live formulas, and one plain table.
import { call } from './engine.js';
import { toast } from './view.js';
import { S, asked, fromBase64, now, saveText } from './work.js';

const TYPE = { aia: 'application/x-netcdf', csv: 'text/csv', xlsx: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet' };
/** Makes the file, asks where it goes, and says what a reader of it should know. */
export async function takeAway(kind) {
  await loadExtra();
  const out = call('export', { kind, method: S.method, runs: S.runs.map(asked), saved: true, ...(kind === 'aia' ? { run: now().id } : {}) }), [file] = out.files;
  await saveText(kind === 'aia' ? file.name : `${S.name}.${kind}`, fromBase64(file.data), TYPE[kind]);
  if (out.notes.length) toast(out.notes.join('. '), 9000);
}
export const takeWays = () => [['Excel workbook', () => takeAway('xlsx'), 'with formulas'], [S.method.compounds.length ? 'One table of the named compounds' : 'One table of every peak', () => takeAway('csv'), '.csv, tidy'], ['This run for other software', () => takeAway('aia'), 'AIA .cdf']];
