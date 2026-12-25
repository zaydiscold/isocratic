// The two modules share the original table, stack and memory. A replacement
// instance gets the same extension, even if it was a spare built before loading.
const extraUrl = document.querySelector('meta[name="engine-extra"]')?.content;
const extraInstances = new WeakSet();
let extraModule, extraPending, extraProblem;
function attachExtra(instance) {
  if (extraModule && !extraInstances.has(instance)) {
    new WebAssembly.Instance(extraModule, { primary: instance });
    extraInstances.add(instance);
  }
}
async function loadExtra() {
  if (!extraUrl) return;
  if (!extraPending) {
    extraPending = (async () => {
      try {
        const response = await fetch(extraUrl);
        if (!response.ok) throw new Error();
        const bytes = await response.arrayBuffer();
        const digest = await crypto.subtle.digest('SHA-256', bytes);
        const hex = Array.from(new Uint8Array(digest), n => n.toString(16).padStart(2, '0')).join('');
        if (hex !== document.querySelector('meta[name="engine-digest"]').content) throw new Error();
        extraModule = await WebAssembly.compile(bytes);
        attachExtra(wasm);
        extraProblem = null;
      } catch {
        extraModule = extraPending = null;
        extraProblem = 'Could not load the analysis and export tools. Check your connection and try again. Your open files are unchanged.';
        throw new Error(extraProblem);
      }
    })();
  }
  return extraPending;
}
function extraPage(body) {
  if (!extraUrl || extraModule) return body();
  const request = () => {
    extraProblem = null;
    loadExtra().then(render, render);
  };
  if (!extraPending && !extraProblem) request();
  return [el('div', { className: 'bar', role: 'status' },
    extraProblem || 'Loading analysis tools…',
    extraProblem && button('Try again', () => { request(); render(); }))];
}
async function prepareProject(p) {
  if (extraUrl && !extraModule && extraProject(wasm, p)) await loadExtra();
}
async function prepareFile(bytes) {
  if (extraUrl && !extraModule && extraOperation(wasm, 'open', {}, bytes)) await loadExtra();
}
