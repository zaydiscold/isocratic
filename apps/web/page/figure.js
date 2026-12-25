// A figure for a journal: true size in millimetres, letters in points, and nothing that a drawing
// program would have to undo. Blood lays it out, writes the SVG and builds the box (apps/page/figure.blood);
// here stands what only a browser does: a canvas that measures and makes a PNG, the box over the page and the file.
import { $, grow, morph, overlay, toast } from './view.js';
import { blood, bloodDraws } from './blood.js';
import { bloodDoes } from './acts.js';
import { S, compared, now, saveText } from './work.js';

/** Writes the size on paper into a PNG, right behind its first block. Without it, programs guess 72 or 96 dots an inch. */
export function withDots(png, dpi) {
  const block = blood('figureDots', dpi), out = new Uint8Array(png.length + block.length);
  out.set(png.subarray(0, 33)); out.set(block, 33); out.set(png.subarray(33), 33 + block.length); return out;
}
// A long name is cut after it was measured, which moves what is measured next, so the drawing is asked for until nothing is missing.
const figureMade = (pen, name) => { let made; do made = bloodDraws(pen, name); while (made.again); return made; };
let figureBox, figureClose, figureText;
const FIGURE_USES = {
  show: (settings) => {
    if (settings) localStorage.setItem('isocratic-figure', settings);
    const made = figureMade(document.createElement('canvas').getContext('2d'), 'figureBox'), page = grow(made.tree), sheet = page.querySelector('.sheet'); figureText = made.svg;
    sheet.innerHTML = figureText; const shape = sheet.firstChild; shape.removeAttribute('width'); shape.removeAttribute('height'); shape.style.maxWidth = `min(100%, ${made.wide * 9}px)`; shape.style.aspectRatio = `${made.wide} / ${made.high}`;
    if (settings) { morph(figureBox, page); return; }
    figureBox = page; figureClose = overlay(page); page.querySelector('.pickruns input:checked')?.closest('label').scrollIntoView({ block: 'nearest' });
  },
  shut: () => figureClose(),
  svg: (name) => saveText(name, figureText, 'image/svg+xml'),
  png: async (name, width, height, dpi) => {
    try {
      const box = Object.assign(document.createElement('canvas'), { width, height }), pen = box.getContext('2d');
      pen.fillStyle = '#fff'; pen.fillRect(0, 0, width, height); pen.scale(dpi / 72, dpi / 72); figureMade(pen, 'figurePicture');
      const blob = await new Promise((done) => box.toBlob(done, 'image/png'));
      if (!blob) throw new Error('This window cannot draw a picture that large. Choose 300 dots per inch, or save the SVG');
      await saveText(name, withDots(new Uint8Array(await blob.arrayBuffer()), dpi), 'image/png');
    } catch (e) { toast(e.message); }
  },
};
export const figureUses = (what, ...more) => FIGURE_USES[what](...more);
export const figure = () => withTools(() => { if (!$('.veil') && S.runs.length) bloodDoes(['figureOpen', localStorage.getItem('isocratic-figure'), (S.mode === 'One' ? [now()] : compared()).map((r) => r.id), S.view.x0, S.view.x1]); });
