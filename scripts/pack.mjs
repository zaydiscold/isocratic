// Puts the styles, code and engine inside a single HTML file.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
const read = (f) => readFileSync(new URL(`../apps/web/${f}`, import.meta.url), 'utf8');
const strip = (s) => s.replace(/^import .*$/gm, '').replace(/^export (async function|function|const|let|class)/gm, '$1');
const code = ['engine', 'names', 'view', 'plot', 'work', 'chart', 'report', 'app'].map((f) => read(`${f}.js`)).map(strip).join('\n').replaceAll('</script', '<\\/script');
const engine = readFileSync(new URL('../apps/web/isocratic.wasm', import.meta.url)).toString('base64');
const page = read('index.html')
  .replace('<link rel="stylesheet" href="./style.css">', () => `<style>\n${read('style.css')}</style>`)
  .replace('<script type="module" src="./app.js"></script>', () => `<script type="text/plain" id="engine-bytes">${engine}</script>\n<script type="module">\n${code}</script>`);
mkdirSync(new URL('../dist/', import.meta.url), { recursive: true });
writeFileSync(new URL('../dist/isocratic.html', import.meta.url), page);
console.log(`dist/isocratic.html  ${(page.length / 1024).toFixed(0)} KB`);
