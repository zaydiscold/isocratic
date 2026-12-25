// Every name one part of the page takes from another must be there. The packed page is one file, where
// a wrong address goes unseen; opened as separate files it would stay blank.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';

const at = new URL('../', import.meta.url);
const text = Object.fromEntries(readdirSync(at).filter((f) => f.endsWith('.js')).map((f) => [f, readFileSync(new URL(f, at), 'utf8')]));

function given(source) {
  const names = new Set([...source.matchAll(/^export\s+(?:async\s+)?(?:function\s*\*?|class|const|let|var)\s+([\w$]+)/gm)].map((m) => m[1]));
  for (const m of source.matchAll(/^export\s*\{([^}]*)\}/gm)) m[1].split(',').map((s) => s.trim().split(/\s+as\s+/).pop()).filter(Boolean).forEach((n) => names.add(n));
  // Further names of one statement: export let a = 1, b = 2;
  for (const m of source.matchAll(/^export\s+(?:const|let|var)\s+(.*)$/gm)) for (const n of m[1].matchAll(/,\s*([\w$]+)\s*(?==[^=>]|;|,)/g)) names.add(n[1]);
  return names;
}

test('every import names something the other file exports', () => {
  const missing = [];
  let seen = 0;
  for (const [file, source] of Object.entries(text)) {
    for (const m of source.matchAll(/^import\s*\{([^}]*)\}\s*from\s*'\.\/([\w-]+\.js)'/gm)) {
      const there = given(text[m[2]] ?? '');
      for (const name of m[1].split(',').map((s) => s.trim().split(/\s+as\s+/)[0]).filter(Boolean)) {
        seen += 1;
        if (!there.has(name)) missing.push(`${file} takes ${name} from ${m[2]}`);
      }
    }
  }
  assert.ok(seen > 100, `only ${seen} imports read`);
  assert.deepEqual(missing, []);
});
