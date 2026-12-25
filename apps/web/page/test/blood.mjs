// Puts the engine where the page's rules in Blood can be asked without a browser.
import { readFileSync } from 'node:fs';
import { bloodIn } from '../blood.js';

bloodIn(new WebAssembly.Instance(new WebAssembly.Module(readFileSync(new URL('../isocratic.wasm', import.meta.url))), {}).exports);
