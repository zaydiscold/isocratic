// The first visit must fit the page and engine that shipped in 1.0.
import { readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

const limit = 825724;
export function checkDownload(site) {
  const files = readdirSync(site).filter(f => /^engine-\w+\.wasm\.br$/.test(f));
  if (files.length !== 1) throw new Error('Expected one compressed first module in ' + site);
  const size = name => statSync(join(site, name)).size;
  const page = size('index.html.br'), engine = size(files[0]);
  console.log(`First download: ${page} + ${engine} = ${page + engine} of ${limit} bytes`);
  if (page + engine > limit) throw new Error('First download exceeds 1.0 by ' + (page + engine - limit) + ' bytes');
}
