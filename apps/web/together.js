// Many runs side by side, and what stands out in one of them.
import { el } from './view.js';
import { S } from './work.js';

export function togetherPage() { return el('p', { className: 'lead' }, `${S.name}`); }
