// Draws the logo and writes it everywhere it is used: node scripts/icon.mjs
// Three compounds from one injection, on one line. The solvent stays the same all the way through, so
// each later peak is lower and broader, and every one falls a little slower than it rose.
// The desktop icons need macOS (iconutil) and rsvg-convert. Small sizes have a drawing of their own, so
// do not make them with "tauri icon", which would shrink the large one.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
const at = (path) => fileURLToPath(new URL(`../${path}`, import.meta.url));

const COLOURS = ['#e2485f', '#168fcd', '#eda321'], BOTH = ['#6b3a86', '#4d7f4a'], INK = '#14181b';

/** The rounded square of macOS, with its slow corners: x is the margin and s the side. */
function tile(x, s) {
  const [a, b, c, d, e, f, g] = [1.52866, 1.08849, 0.86841, 0.63149, 0.37282, 0.16906, 0.07491].map((k) => k * s * 0.225);
  const parts = [['M', a, 0], ['L', s - a, 0], ['C', s - b, 0, s - c, 0, s - d, g], ['C', s - e, f, s - f, e, s - g, d], ['C', s, c, s, b, s, a], ['L', s, s - a], ['C', s, s - b, s, s - c, s - g, s - d], ['C', s - f, s - e, s - e, s - f, s - d, s - g], ['C', s - c, s, s - b, s, s - a, s],
    ['L', a, s], ['C', b, s, c, s, d, s - g], ['C', e, s - f, f, s - e, g, s - d], ['C', 0, s - c, 0, s - b, 0, s - a], ['L', 0, a], ['C', 0, b, 0, c, g, d], ['C', f, e, e, f, d, g], ['C', c, 0, b, 0, a, 0]];
  return `${parts.map(([k, ...v]) => k + v.map((q) => +(q + x).toFixed(1)).join(' ')).join('')}Z`;
}
/** A peak of height `a` at `c`: steeper on the left, with a tail on the right. */
const peak = ([c, s, a]) => (x) => { const u = (x - c) / s; return a * (u < 0 ? Math.exp(-0.5 * u * u) : 0.86 * Math.exp(-0.5 * (u / 1.12) ** 2) + 0.14 * Math.exp(-0.5 * (u / 1.9) ** 2)); };
/** Everything under a curve down to the line. */
function under(f, base, x0, x1, steps, places) {
  let d = `M${x0} ${base}`;
  for (let i = 0; i <= steps; i++) { const x = x0 + ((x1 - x0) * i) / steps; d += `L${+x.toFixed(places)} ${+(base - f(x)).toFixed(places)}`; }
  return `${d}L${x1} ${base}Z`;
}
/** The three peaks, and where two of them overlap a colour of its own. */
function peaks(list, base, x0, x1, steps, places = 1) {
  const f = list.map(peak), low = (i) => (x) => Math.min(f[i](x), f[i + 1](x));
  return [...f.map((g, i) => [under(g, base, x0, x1, steps, places), COLOURS[i]]), ...BOTH.map((c, i) => [under(low(i), base, x0, x1, steps, places), c])];
}
const paint = (parts) => parts.map(([d, c]) => `<path d="${d}" fill="${c}"/>`).join('\n');

const defs = (margin) => `<defs>
<clipPath id="tile"><path d="${tile(margin, 1024 - 2 * margin)}"/></clipPath>
<linearGradient id="back" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#e6ecee"/></linearGradient>
<linearGradient id="rim" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#b9c5ca"/></linearGradient>
<linearGradient id="light" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity="0.26"/><stop offset="0.7" stop-color="#ffffff" stop-opacity="0"/></linearGradient>
<filter id="fall" x="-10%" y="-10%" width="120%" height="125%"><feGaussianBlur stdDeviation="14"/></filter>
</defs>`;
const svg = (body) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">\n${body}\n</svg>\n`;
const LARGE = [[304, 48, 462], [488, 65, 328], [682, 82, 212]];
const large = svg(`${defs(100)}
<path d="${tile(100, 824)}" transform="translate(0 12)" fill="#0b1a22" fill-opacity="0.32" filter="url(#fall)"/>
<g clip-path="url(#tile)">
<path d="M0 100H1024V924H0Z" fill="url(#back)"/>
${paint(peaks(LARGE, 690, 100, 924, 206))}
<path d="${under((x) => Math.max(...LARGE.map((p) => peak(p)(x))), 690, 100, 924, 206, 1)}" fill="url(#light)"/>
<path d="M100 678H924V702H100Z" fill="${INK}"/>
<path d="${tile(100, 824)}" fill="none" stroke="url(#rim)" stroke-width="6"/>
</g>`);
// One pixel of the 16 px picture is 64 here, and the line lies on whole pixels.
const small = svg(`${defs(32)}
<g clip-path="url(#tile)">
<path d="M0 0H1024V1024H0Z" fill="url(#back)"/>
${paint(peaks([[272, 62, 540], [480, 74, 380], [704, 84, 256]], 704, 32, 992, 120))}
<path d="M32 704H992V768H32Z" fill="${INK}"/>
</g>`);
writeFileSync(at('scripts/icon.svg'), large); writeFileSync(at('scripts/icon-small.svg'), small); copyFileSync(at('scripts/icon.svg'), at('docs/images/icon.svg'));

// The tab of a browser: the small drawing, in few bytes.
const tab = `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32'><rect width='32' height='32' rx='7' fill='#fff'/>${peaks([[9, 2.1, 18], [16.2, 2.5, 12.6], [23.8, 2.9, 8.4]], 24, 2, 30, 56).map(([d, c]) => `<path d='${d}' fill='${c}'/>`).join('')}<path d='M0 23h32v2H0z' fill='${INK}'/></svg>`;
const page = readFileSync(at('apps/web/page/index.html'), 'utf8');
writeFileSync(at('apps/web/page/index.html'), page.replace(/<link rel="icon".*>/, () => `<link rel="icon" href="data:image/svg+xml,${tab.replaceAll('#', '%23')}">`));

// The mark beside the name. Its line takes the colour of the text, light or dark.
const mark = peaks([[6, 1.75, 15], [12.4, 2.2, 10.4], [19.2, 2.7, 6.8]], 17, 0, 26, 52).map(([d, c], i) => `<path class="${['m0', 'm1', 'm2', 'm1', 'm2'][i]}" fill="${c}" d="${d}"/>`).join('');
writeFileSync(at('apps/web/page/mark.js'), `// The logo beside the name. Written by scripts/icon.mjs.\nexport const LOGO = '${mark}<path class="ml" d="M0 17H26"/>';\n`);

if (process.platform === 'darwin') {
  const dir = mkdtempSync(join(tmpdir(), 'icon-')), set = join(dir, 'icon.iconset'), png = (px) => join(dir, `${px}.png`); mkdirSync(set);
  for (const px of [16, 24, 32, 48, 64, 128, 256, 512, 1024]) execFileSync('rsvg-convert', ['-w', px, '-h', px, at(px < 48 ? 'scripts/icon-small.svg' : 'scripts/icon.svg'), '-o', png(px)]);
  const to = (name, px) => copyFileSync(png(px), at(`apps/desktop/pack/${name}`));
  to('32x32.png', 32); to('64x64.png', 64); to('128x128.png', 128); to('128x128@2x.png', 256); to('icon.png', 512);
  // Without the plain 16 and 32: macOS puts a grey frame round those two on screens that are not Retina.
  for (const px of [16, 32, 128, 256, 512]) { if (px > 32) copyFileSync(png(px), join(set, `icon_${px}x${px}.png`)); copyFileSync(png(px * 2), join(set, `icon_${px}x${px}@2x.png`)); }
  execFileSync('iconutil', ['-c', 'icns', set, '-o', at('apps/desktop/pack/icon.icns')]);
  // Six sizes in one Windows icon: a list of where each picture lies, then the pictures.
  const files = [16, 24, 32, 48, 64, 256].map((px) => [px, readFileSync(png(px))]), head = Buffer.alloc(6 + 16 * files.length); head.writeUInt16LE(1, 2); head.writeUInt16LE(files.length, 4);
  let from = head.length;
  files.forEach(([px, bytes], i) => { const o = 6 + 16 * i; head[o] = head[o + 1] = px % 256; head.writeUInt16LE(1, o + 4); head.writeUInt16LE(32, o + 6); head.writeUInt32LE(bytes.length, o + 8); head.writeUInt32LE(from, o + 12); from += bytes.length; });
  writeFileSync(at('apps/desktop/pack/icon.ico'), Buffer.concat([head, ...files.map(([, b]) => b)]));
  rmSync(dir, { recursive: true });
}
