// Diode-array spectra: the whole run as a picture, and whether each peak is one thing.
import { el } from './view.js';
import { S } from './work.js';

export function spectraPage() { return el('p', { className: 'lead' }, `${S.name}`); }
