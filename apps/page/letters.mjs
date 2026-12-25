// Writes letters_table.blood: what a browser says of every character there is, for the four questions
// the page asks of letters. Run it again when the browsers move to a newer Unicode.
//
//   node apps/page/letters.mjs
import { writeFileSync } from 'node:fs';

const ranges = (re) => {
  const out = []; let from = -1;
  for (let c = 0; c <= 0x110000; c++) {
    const yes = c < 0x110000 && !(c >= 0xd800 && c < 0xe000) && re.test(String.fromCodePoint(c));
    if (yes && from < 0) from = c;
    if (!yes && from >= 0) { out.push(from, c - 1); from = -1; }
  }
  return out;
};
const table = (name, what, re) => {
  const r = ranges(re), rows = [];
  for (let i = 0; i < r.length; i += 16) rows.push(`    ${r.slice(i, i + 16).map((v) => `0x${v.toString(16)}`).join(', ')},`);
  return `/// ${what}\nconst ${name}: [u32; ${r.length}] = [\n${rows.join('\n')}\n]\n`;
};
const text = `// Letters as browsers know them (Unicode ${process.versions.unicode}). Written by letters.mjs: change that, not this.
// Each table holds the first and the last of each range, one after the other, in order.
namespace page

${table('LETTERS', 'Letters of any kind.', /\p{L}/u)}
${table('SMALL', 'Small letters.', /\p{Ll}/u)}
${table('CASED', 'Letters that are small or capital.', /\p{Cased}/u)}
${table('LOOKED_PAST', 'Marks that do not end a word, such as an apostrophe.', /\p{Case_Ignorable}/u)}`;
writeFileSync(new URL('./letters_table.blood', import.meta.url), text);
