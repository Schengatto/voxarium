/* A voice that reads any text at once, inside your app and without a server. Made by Voxarium, https://github.com/Schengatto/voxarium
 *
 *   import { loadVoice } from './my-voice/voxarium-voice.js';
 *   const voice = await loadVoice();
 *   button.onclick = () => voice.speak('Ciao, come stai?');
 */
export async function loadVoice(folder = new URL('./', import.meta.url)) {
  const base = new URL(folder, location.href).href, worker = new Worker(new URL('voxarium-worker.js', base), { type: 'module' }), waiting = new Map();
  let last = 0, context, speaking = 0, playing = [];
  worker.onmessage = ({ data: { id, r, error } }) => { const w = waiting.get(id); waiting.delete(id); error ? w[1](Error(error)) : w[0](r) };
  worker.onerror = e => { for (const w of waiting.values()) w[1](Error(e.message || 'The voice could not start.')); waiting.clear() };
  const ask = (what, ...args) => new Promise((ok, no) => { waiting.set(++last, [ok, no]); worker.postMessage({ id: last, what, args }) });
  const about = await ask('load', base);

  /* Stops at once whatever is being said. */
  function stop() { speaking++; for (const p of playing) { p.onended?.(); try { p.stop() } catch {} } playing = [] }

  /* Says a text and resolves when it is over: true, or false if something else stopped it.
     speed 0.5 to 2, volume 0 to 1, onSentence(sentence) as each one starts, queue: true waits for what is being said. */
  let tail = Promise.resolve();
  function speak(text, options = {}) { if (options.queue) return tail = tail.catch(() => {}).then(() => say(text, options)); stop(); return tail = say(text, options) }
  async function say(text, { volume = 1, onSentence, ...how }) {
    const mine = speaking; context ??= new AudioContext();
    /* Browsers let a page speak only after a click or a key. */
    if (context.state !== 'running') await Promise.race([context.resume(), new Promise(f => setTimeout(f, 800))]);
    if (context.state !== 'running') throw Error('The browser lets a page speak only after the user clicks or presses a key.');
    const gain = new GainNode(context, { gain: volume }); gain.connect(context.destination);
    let at = 0, began, ends = Promise.resolve();
    for (const s of await ask('sentences', String(text))) {
      const sound = await ask('make', s, how, began === undefined ? 0 : Math.max(0, at - began)); if (mine !== speaking) return false;
      const buffer = context.createBuffer(1, sound.length, about.rate); buffer.copyToChannel(sound, 0);
      const node = new AudioBufferSourceNode(context, { buffer }); node.connect(gain);
      at = Math.max(at, context.currentTime + .02); began ??= at; node.start(at); playing.push(node);
      if (onSentence) setTimeout(() => mine === speaking && onSentence(s), (at - context.currentTime) * 1000);
      ends = new Promise(f => node.onended = () => { playing = playing.filter(p => p !== node); f() });
      at += buffer.duration + .18;
      /* Never more than one sentence ahead, so that stopping wastes little work. */
      while (mine === speaking && at - context.currentTime > 12) await new Promise(f => setTimeout(f, 200));
    }
    await ends; return mine === speaking;
  }
  /* The sound of a text without playing it: { samples: Float32Array, rate, synthetic: true }. */
  async function make(text, how = {}) {
    const parts = []; let size = 0;
    for (const s of await ask('sentences', String(text))) for (const p of [await ask('make', s, how, size / about.rate), new Float32Array(about.rate * .18)]) { parts.push(p); size += p.length }
    size -= parts.pop()?.length || 0; const samples = new Float32Array(size); let at = 0; for (const p of parts) { samples.set(p, at); at += p.length }
    return { samples, rate: about.rate, synthetic: true };
  }
  /* The sound of a text as a WAV file, a Blob, with the note that says it was made with AI. */
  async function file(text, how) {
    const { samples, rate } = await make(text, how), note = new TextEncoder().encode(about.note), long = note.length + 1 + (note.length + 1) % 2, sound = samples.length * 2;
    const d = new DataView(new ArrayBuffer(44 + sound + 20 + long)); let at = 0;
    const word = t => { for (const c of t) d.setUint8(at++, c.charCodeAt(0)) }, n4 = n => { d.setUint32(at, n, true); at += 4 }, n2 = n => { d.setUint16(at, n, true); at += 2 };
    word('RIFF'); n4(d.byteLength - 8); word('WAVEfmt '); n4(16); n2(1); n2(1); n4(rate); n4(rate * 2); n2(2); n2(16); word('data'); n4(sound);
    for (const x of samples) { d.setInt16(at, Math.max(-1, Math.min(1, x)) * 32767, true); at += 2 }
    word('LIST'); n4(12 + long); word('INFOICMT'); n4(note.length + 1); new Uint8Array(d.buffer).set(note, at);
    return new Blob([d], { type: 'audio/wav' });
  }
  return { ...about, speak, stop, make, file, close() { stop(); worker.terminate(); context?.close() } };
}
