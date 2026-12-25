// Lays the page out as its tests expect it, with the engine inside, and packs it into target/page/dist:
// isocratic.html, one file that works offline, and web/, what the website serves.
//
//   sh scripts/build-web.sh                 builds the engine and calls this
//   cd target/page && node --test apps/web/test/names.test.mjs
import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, readdirSync, rmSync, statSync, symlinkSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkDownload } from '../../../bench/download.mjs';

const here = fileURLToPath(new URL('.', import.meta.url)), root = resolve(here, '../../..'), to = join(root, 'target/page');
rmSync(to, { recursive: true, force: true });
for (const d of ['apps/web/test', 'scripts', 'target/bin', 'tests']) mkdirSync(join(to, d), { recursive: true });
for (const f of readdirSync(here)) if (statSync(join(here, f)).isFile() && !/^(stage|pack|late)\.mjs$/.test(f)) cpSync(join(here, f), join(to, 'apps/web', f));
cpSync(join(here, 'test'), join(to, 'apps/web/test'), { recursive: true });
cpSync(join(here, 'pack.mjs'), join(to, 'scripts/pack.mjs'));
// The whole engine for the packed file, and its two parts for the website.
for (const [from, as] of [['combined', 'isocratic'], ['first-out', 'primary'], ['more-out', 'extra']]) cpSync(join(root, `target/bench/${from}.wasm`), join(to, `apps/web/${as}.wasm`));
for (const f of ['node_modules', 'package.json', 'tests/fixtures', 'target/bin/isocratic']) symlinkSync(join(root, f), join(to, f));
execFileSync(process.execPath, [join(to, 'scripts/pack.mjs')], { stdio: 'inherit' });
checkDownload(join(to, 'dist/web'));
