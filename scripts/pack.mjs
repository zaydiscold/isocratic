// Puts the styles, code and engine inside a single HTML file.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
const read = (f) => readFileSync(new URL(`../apps/web/${f}`, import.meta.url), 'utf8');
const strip = (s) => s.replace(/^import .*$/gm, '').replace(/^export (async function|function|const|let|class)/gm, '$1');
const code = ['engine', 'names', 'view', 'files', 'plot', 'work', 'mark', 'start', 'chart', 'report', 'spectra', 'together', 'two', 'plan', 'steady', 'figure', 'sums', 'why', 'take', 'agent', 'wire', 'assistant', 'kits', 'tour', 'app'].map((f) => read(`${f}.js`)).map(strip).join('\n').replaceAll('</script', '<\\/script');
const engine = readFileSync(new URL('../apps/web/isocratic.wasm', import.meta.url)).toString('base64');
// The page may run this one script and nothing else, and may talk to these few places and no other: the
// companies a person can choose under Ask, programs on this computer, and the Mac app around the page.
const script = `\n${code}`, allowed = ['https://api.anthropic.com', 'https://api.openai.com', 'https://openrouter.ai', 'http://localhost:*', 'http://127.0.0.1:*', 'ipc:', 'http://ipc.localhost'];
const policy = ["default-src 'none'", `script-src 'sha256-${createHash('sha256').update(script).digest('base64')}' 'wasm-unsafe-eval'`, "style-src 'unsafe-inline'", 'img-src data: blob:', `connect-src ${allowed.join(' ')}`, "base-uri 'none'", "form-action 'none'"].join('; ');
const page = read('index.html')
  .replace('<meta charset="utf-8">', () => `<meta charset="utf-8">\n<meta http-equiv="Content-Security-Policy" content="${policy}">`)
  .replace(/<link rel="stylesheet" href="\.\/(\w+\.css)">/g, (_, f) => `<style>\n${read(f)}</style>`)
  .replace('<script type="module" src="./app.js"></script>', () => `<script type="text/plain" id="engine-bytes">${engine}</script>\n<script type="module">${script}</script>`);
mkdirSync(new URL('../dist/', import.meta.url), { recursive: true });
// All modules end up in one scope, so two of them may not use the same name at the top level.
const draft = fileURLToPath(new URL('../dist/check.mjs', import.meta.url));
writeFileSync(draft, code);
execFileSync(process.execPath, ['--check', draft], { stdio: 'inherit' });
rmSync(draft);
writeFileSync(new URL('../dist/isocratic.html', import.meta.url), page);
console.log(`dist/isocratic.html  ${(page.length / 1024).toFixed(0)} KB`);
