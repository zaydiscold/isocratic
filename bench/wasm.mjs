import fs from 'node:fs';
const [path, script, extension] = process.argv.slice(2);
const w = (await WebAssembly.instantiate(fs.readFileSync(path), {})).instance.exports;
const profile = process.env.ISO_PROFILE;
let inspector, post;
if (profile) {
  const { Session } = await import('node:inspector/promises');
  inspector = new Session();
  inspector.connect();
  post = inspector.post.bind(inspector);
  await post('Profiler.enable');
  await post('Profiler.setSamplingInterval', {interval: 100});
}
function put(bytes) {
  const p = w.iso_alloc(bytes.length);
  new Uint8Array(w.memory.buffer, p, bytes.length).set(bytes);
  return p;
}
for (const line of fs.readFileSync(script,'utf8').trimEnd().split('\n')) {
  const [op, params, path] = line.split('\t');
  const req = Buffer.from(`{"op":"${op}","params":${params}}`);
  const data = path === '-' ? Buffer.alloc(0) : fs.readFileSync(path);
  if (profile && op === 'process') {
    console.error('WebAssembly bytes after opens', w.memory.buffer.byteLength);
    await post('Profiler.start');
  }
  const start = process.hrtime.bigint();
  if (op === 'export' && extension)
    await WebAssembly.instantiate(fs.readFileSync(extension), {primary:w});
  const a = put(req), b = data.length ? put(data) : 0;
  const pair = BigInt.asUintN(64, w.iso_call(a, req.length, b, data.length));
  const addr = Number(pair & 0xffffffffn), len = Number(pair >> 32n);
  const reply = Buffer.from(new Uint8Array(w.memory.buffer, addr, len));
  w.iso_free(a, req.length);
  if (b) w.iso_free(b, data.length);
  w.iso_free(addr, len);
  const ns = process.hrtime.bigint() - start;
  if (reply.subarray(0,6).toString() !== '{"ok":' || reply.at(-1) !== 125) throw Error(reply.toString());
  if (profile && op === 'process') {
    const result = await post('Profiler.stop');
    inspector.disconnect();
    console.error('WebAssembly bytes after process', w.memory.buffer.byteLength);
    fs.writeFileSync(profile, JSON.stringify(result.profile));
    break;
  }
  fs.writeFileSync(1, ns + '\t');
  fs.writeFileSync(1, reply.subarray(6,-1));
  fs.writeFileSync(1, '\n');
}
