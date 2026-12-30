/* Where a voice does its work, away from the page. Made by Voxarium. */
let voice, net, text, turn = Promise.resolve();
const utf8 = { to: new TextEncoder(), from: new TextDecoder() };

function ask(name, t) {
  const b = utf8.to.encode(t), at = text.buffer(b.length);
  new Uint8Array(text.memory.buffer, at, b.length).set(b);
  const n = text[name](b.length);
  return utf8.from.decode(new Uint8Array(text.memory.buffer, text.result(), n));
}
async function load(base) {
  const get = async f => { const r = await fetch(new URL(f, base)); if (!r.ok) throw Error(`${f}: ${r.status}`); return r };
  const ort = await import(new URL('ort.wasm.min.mjs', base));
  ort.env.wasm.wasmPaths = base;
  /* More than one processor only where the page allows shared memory; one is enough to keep ahead of the voice. */
  ort.env.wasm.numThreads = self.crossOriginIsolated ? Math.min(4, navigator.hardwareConcurrency || 1) : 1;
  const [v, words, weights] = await Promise.all([get('voice.json').then(r => r.json()), get('voice-text.wasm').then(r => r.arrayBuffer()), get('voice.onnx').then(r => r.arrayBuffer())]);
  text = (await WebAssembly.instantiate(words, {})).instance.exports;
  net = await ort.InferenceSession.create(weights, { executionProviders: ['wasm'] });
  voice = v; voice.ort = ort;
  await make('Ciao.', {}); /* the first time is slower: better now than when it is needed */
  return { name: v.name, language: v.language, rate: v.rate };
}
const sentences = t => ask('sentences', t).split('\n').filter(Boolean);
async function make(sentence, o) {
  const m = voice.symbols, ids = [...m['^'], ...m._];
  for (const c of ask('sounds', voice.language + '\n' + sentence)) if (m[c]) ids.push(...m[c], ...m._);
  ids.push(...m.$);
  const T = voice.ort.Tensor;
  const r = await net.run({
    ids: new T('int64', BigInt64Array.from(ids, BigInt), [1, ids.length]), lengths: new T('int64', BigInt64Array.of(BigInt(ids.length)), [1]),
    scales: new T('float32', Float32Array.of(o.variety ?? voice.variety, 1 / Math.max(.5, Math.min(2, o.speed || 1)), o.rhythm ?? voice.rhythm), [3]) });
  return r.sound.data.slice();
}
onmessage = e => { const { id, what, args } = e.data, does = { load, sentences, make };
  turn = turn.then(async () => { try { const r = await does[what](...args); postMessage({ id, r }, r instanceof Float32Array ? [r.buffer] : []) } catch (x) { postMessage({ id, error: x.message || String(x) }) } }) };
