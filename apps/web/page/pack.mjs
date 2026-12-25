// Puts the styles, code and engine inside a single HTML file. For the web version it also makes dist/web, where
// the engine is a file of its own: the page is there first, and the browser keeps the engine between visits.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { brotliCompressSync, constants } from 'node:zlib';
const read = (f) => readFileSync(new URL(`../apps/web/${f}`, import.meta.url), 'utf8');
const strip = (s) => s.replace(/^import .*$/gm, '').replace(/^export (async function|function|const|let|class)/gm, '$1');
const code = ['blood', 'first', 'engine', 'names', 'view', 'files', 'plot', 'work', 'mark', 'start', 'chart', 'report', 'spectra', 'together', 'two', 'plan', 'steady', 'figure', 'sums', 'why', 'acts', 'take', 'agent', 'wire', 'assistant', 'kits', 'tour', 'hold', 'calc', 'app'].map((f) => read(`${f}.js`)).map(strip).join('\n').replaceAll('</script', '<\\/script');
// The whole engine goes into the file that works offline. The website gets it in two parts: one at once, the tools on first use.
const engine = readFileSync(new URL('../apps/web/isocratic.wasm', import.meta.url)), primary = readFileSync(new URL('../apps/web/primary.wasm', import.meta.url)), extra = readFileSync(new URL('../apps/web/extra.wasm', import.meta.url)), digest = createHash('sha256').update(extra).digest('hex');
// The page may run this one script and nothing else, and may talk to these few places and no other: the
// companies a person can choose under Ask, programs on this computer, and the Mac app around the page.
const script = `\n${code}`, allowed = ['https://api.anthropic.com', 'https://api.openai.com', 'https://openrouter.ai', 'http://localhost:*', 'http://127.0.0.1:*', 'ipc:', 'http://ipc.localhost'];
const policy = (allowed, scripts) => ["default-src 'none'", `script-src ${scripts.map((s) => `'sha256-${createHash('sha256').update(s).digest('base64')}'`).join(' ')} 'wasm-unsafe-eval'`, "style-src 'unsafe-inline'", 'img-src data: blob:', `connect-src ${allowed.join(' ')}`, "base-uri 'none'", "form-action 'none'"].join('; ');
const HEAD = '<meta charset="utf-8">', built = (rules, scripts, head, before) => read('index.html')
  .replace(HEAD, () => `${HEAD}\n<meta http-equiv="Content-Security-Policy" content="${policy(rules, scripts)}">${head}`)
  .replace(/<link rel="stylesheet" href="\.\/(\w+\.css)">/g, (_, f) => `<style>\n${read(f)}</style>`)
  .replace('<script type="module" src="./app.js"></script>', () => `${before}<script type="module">${script}</script>`);
// The engine travels as text, and its letters fall as they may. Where they would spell what only the website
// has, a line break parts them: the page reads the text past line breaks.
const HERE_ONLY = ['bpm'], asText = (bytes) => HERE_ONLY.reduce((text, word) => text.replaceAll(word, `${word[0]}\n${word.slice(1)}`), bytes.toString('base64'));
const page = built(allowed, [script], '', `<script type="text/plain" id="engine-bytes">${asText(engine)}</script>\n`);
// Named after what is in them, so a kept copy is never an old one. The page may fetch these two files, not all of its site.
const named = (kind, bytes, end) => `${kind}-${createHash('sha256').update(bytes).digest('hex').slice(0, 12)}.${end}`, name = named('engine', primary, 'wasm'), other = named('tools', extra, 'wasm');
// The surprise on the first page, with its styles. Only the website has it: a file for the laboratory does not dance.
const dance = `${strip(read('dance.js'))}\ndocument.head.append(Object.assign(document.createElement('style'), { textContent: ${JSON.stringify(read('dance.css'))} }));\ndispatchEvent(new CustomEvent('dance-ready', { detail: play }));\n`, tune = named('dance', dance, 'js');
const HOMES = ['https://isocratic.zayd.wtf/', 'https://zaydiscold.github.io/isocratic/'];
const web = built([...HOMES.flatMap((h) => [h + name, h + other, h + tune]), ...allowed], [script, dance], `\n<meta name="dance" content="./${tune}">\n<link href="./${name}" data-engine><meta name="engine-extra" content="./${other}"><meta name="engine-digest" content="${digest}">`, '');
mkdirSync(new URL('../dist/', import.meta.url), { recursive: true });
// All modules end up in one scope, so two of them may not use the same name at the top level.
const draft = fileURLToPath(new URL('../dist/check.mjs', import.meta.url));
writeFileSync(draft, code);
execFileSync(process.execPath, ['--check', draft], { stdio: 'inherit' });
rmSync(draft);
writeFileSync(new URL('../dist/isocratic.html', import.meta.url), page);
console.log(`dist/isocratic.html  ${(page.length / 1024).toFixed(0)} KB`);

const out = new URL('../dist/web/', import.meta.url), tight = (b) => brotliCompressSync(b, { params: { [constants.BROTLI_PARAM_QUALITY]: 11, [constants.BROTLI_PARAM_LGWIN]: 22, [constants.BROTLI_PARAM_SIZE_HINT]: b.length } });
rmSync(out, { recursive: true, force: true }); mkdirSync(out);
writeFileSync(new URL(tune, out), dance);
for (const [file, bytes] of [['index.html', Buffer.from(web)], [name, primary], [other, extra]]) {
  // GitHub packs with gzip only. The address in front of it hands these out to browsers that can read them.
  const packed = tight(bytes);
  writeFileSync(new URL(file, out), bytes); writeFileSync(new URL(`${file}.br`, out), packed);
  console.log(`dist/web/${file}  ${(packed.length / 1024).toFixed(0)} KB sent`);
}
