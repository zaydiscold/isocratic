// Puts the styles, code and engine inside a single HTML file.
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
const read = (f) => readFileSync(new URL(`../apps/web/${f}`, import.meta.url), 'utf8');
const strip = (s) => s.replace(/^import .*$/gm, '').replace(/^export (async function|function|const|let|class)/gm, '$1');
const code = ['engine', 'names', 'view', 'files', 'plot', 'work', 'chart', 'report', 'spectra', 'together', 'plan', 'steady', 'figure', 'sums', 'take', 'agent', 'app'].map((f) => read(`${f}.js`)).map(strip).join('\n').replaceAll('</script', '<\\/script');
const engine = readFileSync(new URL('../apps/web/isocratic.wasm', import.meta.url)).toString('base64');
const page = read('index.html')
  .replace(/<link rel="stylesheet" href="\.\/(\w+\.css)">/g, (_, f) => `<style>\n${read(f)}</style>`)
  .replace('<script type="module" src="./app.js"></script>', () => `<script type="text/plain" id="engine-bytes">${engine}</script>\n<script type="module">\n${code}</script>`);
mkdirSync(new URL('../dist/', import.meta.url), { recursive: true });
// All modules end up in one scope, so two of them may not use the same name at the top level.
const draft = fileURLToPath(new URL('../dist/check.mjs', import.meta.url));
writeFileSync(draft, code);
execFileSync(process.execPath, ['--check', draft], { stdio: 'inherit' });
rmSync(draft);
writeFileSync(new URL('../dist/isocratic.html', import.meta.url), page);
console.log(`dist/isocratic.html  ${(page.length / 1024).toFixed(0)} KB`);
