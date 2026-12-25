// The few pieces every page is made of: elements, updates in place, dialogs, menus and messages.

import { bloodDoes } from './acts.js';

export const $ = (q) => document.querySelector(q);
export const all = (q) => [...document.querySelectorAll(q)];

const BY_HAND = new Set(['list', 'role']);
// Builds elements. Text from files only ever lands in text nodes.
// Keys are written as on a Mac. Everywhere else they have names: Ctrl K, Ctrl Shift S.
const MAC = /Mac|iP(hone|ad|od)/.test(navigator.platform);
const keyHere = (k) => (MAC || typeof k !== 'string' ? k : k.replace('⇧⌘', 'Ctrl Shift ').replace('⌘', 'Ctrl '));
export function el(tag, props = {}, ...kids) {
  if (tag === 'kbd') kids = kids.map(keyHere);
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (v == null || v === false) continue;
    if (k === 'style') node.style.cssText = v;
    else if (k in node && !BY_HAND.has(k) && !k.startsWith('aria')) node[k] = v;
    else node.setAttribute(k, v);
  }
  node.append(...kids.flat(9).filter((x) => x != null && x !== false && x !== ''));
  return node;
}

/** Elements from a tree that Blood wrote: the tag, the properties, then what stands inside. A property that starts with `on` holds a deed, its name first. `deeds` says what a name does where that is still decided here; every other deed goes back to Blood with what was typed or chosen (acts.js). */
export const grow = (tree, deeds) => (!Array.isArray(tree) ? tree : tree[0] === '' ? tree.slice(2).map((kid) => grow(kid, deeds)) : el(tree[0], Object.fromEntries(Object.entries(tree[1]).map(([k, v]) => [k, k.startsWith('on') ? (e) => (deeds?.[v[0]] ? deeds[v[0]](...v.slice(1)) : bloodDoes(v, e)) : v])), ...tree.slice(2).map((kid) => grow(kid, deeds))));

/**
 * The rows of a table or a list that are alike, from Blood: the shape of one, and what goes into it row by row. A browser
 * copies an element much faster than it builds one. In the shape `[n]` is the n-th thing of the row, and `[n, before, after]`
 * the place of the row counted from n between two texts. A copy hears nothing, so what happens in a row is taken by the whole.
 */
export function fillRows(body, [shape, rows]) {
  const holes = [], hole = (x) => Array.isArray(x) && typeof x[0] === 'number';
  // A hole knows the way to its element, and there a property by its name, or the place among the children that are always the same.
  const whole = ([tag, props, ...kids], way) => {
    let n = 0;
    return [tag, Object.fromEntries(Object.entries(props).filter(([k, v]) => !hole(v) || !holes.push([way, k, v]))), ...kids.flatMap((x) => { if (hole(x)) { holes.push([way, n, x]); return []; } const at = [...way, n++]; return [Array.isArray(x) ? whole(x, at) : x]; })];
  };
  const one = grow(whole(shape, [])), inside = ([, key]) => typeof key === 'number'; holes.sort((a, b) => inside(b) - inside(a));
  body.append(...rows.map((row, i) => {
    const copy = one.cloneNode(true), places = holes.map(([way, key]) => { let at = copy; for (const k of way) at = at.childNodes[k]; return [at, at.childNodes[key]]; });
    holes.forEach((h, j) => {
      const [, key, [n, before, after]] = h, [at, next] = places[j], v = before == null ? row[n] : `${before}${i + n}${after}`; if (v == null || v === false) return;
      if (inside(h)) { const kids = [grow(v)].flat().filter((x) => x != null && x !== false && x !== ''); if (next) next.before(...kids); else at.append(...kids); } else if (key in at) at[key] = v; else at.setAttribute(key, v);
    });
    return copy;
  }));
}

const HANDLERS = ['onclick', 'ondblclick', 'onchange', 'oninput', 'onkeydown', 'onpaste', 'onpointerover', 'onpointerleave'];
// Makes the page look like `b` and leaves everything that already does alone, so the place being
// typed in, the scroll positions and a click in progress all survive.
export function morph(a, b) {
  if (a.nodeType !== b.nodeType || a.nodeName !== b.nodeName || a.id !== b.id) { a.replaceWith(b); return; }
  if (a.nodeType === 3) { if (a.data !== b.data) a.data = b.data; return; }
  // A long list that was built from the same answer as before is left as it stands.
  if (b.keep && a.keep === b.keep) return;
  a.keep = b.keep;
  for (const { name } of [...a.attributes]) if (!b.hasAttribute(name)) a.removeAttribute(name);
  // The desktop app lets a script set a style only this way. As an attribute it is dropped, and a peak keeps the colour of another.
  for (const { name, value } of b.attributes) if (a.getAttribute(name) !== value) { if (name === 'style') a.style.cssText = value; else a.setAttribute(name, value); }
  for (const h of HANDLERS) if (a[h] !== b[h]) a[h] = b[h];
  const old = [...a.childNodes], want = [...b.childNodes];
  want.forEach((w, i) => (old[i] ? morph(old[i], w) : a.append(w)));
  old.slice(want.length).forEach((n) => n.remove());
  if (a.nodeName === 'INPUT') { if (a.checked !== b.checked) a.checked = b.checked; a.indeterminate = b.indeterminate; }
  if ((a.nodeName === 'INPUT' || a.nodeName === 'SELECT') && a.value !== b.value) a.value = b.value;
}

export const button = (text, onclick, more = {}) => el('button', { className: 'btn', type: 'button', onclick, ...more }, text);

let toastTimer;
/** A message at the bottom for a while, with one thing to do about it if there is one. */
export function toast(text, stay = 6000, [word, act] = []) {
  $('.toast')?.remove();
  document.body.append(el('div', { className: 'toast', role: 'status' }, text, word && el('button', { type: 'button', onclick: () => { $('.toast')?.remove(); act(); } }, word)));
  clearTimeout(toastTimer); if (stay < Infinity) toastTimer = setTimeout(() => $('.toast')?.remove(), stay);
}
/** What went wrong stays until it was read. */
export const trouble = (text) => toast(text, Infinity, ['Close', () => {}]);
/** Tells a screen reader what changed without showing anything. */
export function say(text) { const box = $('#said'); if (box && box.textContent !== text) box.textContent = text; }

export function overlay(box, gone, more = {}) {
  const back = document.activeElement, veil = el('div', { className: 'veil', ...more }, box);
  const close = () => { if (!veil.isConnected) return; veil.remove(); if (back?.isConnected) back.focus(); gone?.(); };
  veil.addEventListener('pointerdown', (e) => { if (e.target === veil && !more.stay) close(); });
  veil.addEventListener('keydown', (e) => {
    e.stopPropagation();
    if (e.key === 'Escape') close();
    if (e.key !== 'Tab') return;
    // Tab stays inside while the box is open.
    const stops = [...box.querySelectorAll('input, button, select, a[href]')], first = stops[0], last = stops.at(-1);
    if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); } else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
  });
  document.body.append(veil); box.querySelector('input, button')?.focus();
  return close;
}
/** Offers a few answers. The first is the default, and leaving without one gives nothing back. */
export function choose(title, body, answers) {
  return new Promise((done) => {
    const close = overlay(el('div', { className: 'box choice', role: 'alertdialog', 'aria-label': title }, el('h2', {}, title), typeof body === 'string' ? el('p', {}, body) : body, el('div', { className: 'row' }, answers.map((a, i) => button(a, () => { done(a); close(); }, { className: i ? 'btn' : 'btn solid' })))), done);
  });
}
export function ask(title, value = '') {
  return new Promise((done) => {
    let answered = false;
    // Tapping outside on a phone blurs the box without throwing away what was typed.
    const finish = (v) => { if (answered) return; answered = true; done(v); close(); };
    const input = el('input', { value, placeholder: title, 'aria-label': title, onkeydown: (e) => { if (e.key === 'Enter') { e.preventDefault(); finish(input.value.trim()); } } });
    const close = overlay(el('div', { className: 'box ask', role: 'dialog', 'aria-label': title }, el('h2', {}, title), input,
      el('div', { className: 'row' }, button('OK', () => finish(input.value.trim()), { className: 'btn solid' }), button('Cancel', () => finish(undefined)))), () => { if (!answered) done(undefined); }, { stay: true });
    input.focus(); input.select();
  });
}
/** A short list of commands under the button that opened it. */
export function menu(anchor, items) {
  const at = anchor.getBoundingClientRect();
  const list = el('div', { className: 'box menu', role: 'menu', style: `top:${at.bottom + 4}px;right:${Math.max(8, innerWidth - at.right)}px` }, items.map(([text, act, note]) => el('button', { type: 'button', role: 'menuitem', onclick: () => { close(); act(); } }, text, note && el('small', {}, note))));
  list.addEventListener('keydown', (e) => { const step = { ArrowDown: 1, ArrowUp: -1 }[e.key]; if (!step) return; e.preventDefault(); const kids = [...list.children]; kids[(kids.indexOf(document.activeElement) + step + kids.length) % kids.length].focus(); });
  const close = overlay(list, null, { className: 'veil clear' });
}
