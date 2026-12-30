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
    let at = 0, ends = Promise.resolve();
    for (const s of await ask('sentences', String(text))) {
      const sound = await ask('make', s, how); if (mine !== speaking) return false;
      const buffer = context.createBuffer(1, sound.length, about.rate); buffer.copyToChannel(sound, 0);
      const node = new AudioBufferSourceNode(context, { buffer }); node.connect(gain);
      at = Math.max(at, context.currentTime + .02); node.start(at); playing.push(node);
      if (onSentence) setTimeout(() => mine === speaking && onSentence(s), (at - context.currentTime) * 1000);
      ends = new Promise(f => node.onended = () => { playing = playing.filter(p => p !== node); f() });
      at += buffer.duration + .18;
      /* Never more than one sentence ahead, so that stopping wastes little work. */
      while (mine === speaking && at - context.currentTime > 12) await new Promise(f => setTimeout(f, 200));
    }
    await ends; return mine === speaking;
  }
  /* The sound of a text without playing it: { samples: Float32Array, rate }. */
  async function make(text, how = {}) {
    const parts = []; for (const s of await ask('sentences', String(text))) parts.push(await ask('make', s, how), new Float32Array(about.rate * .18));
    parts.pop(); const samples = new Float32Array(parts.reduce((n, p) => n + p.length, 0)); let at = 0; for (const p of parts) { samples.set(p, at); at += p.length }
    return { samples, rate: about.rate };
  }
  return { ...about, speak, stop, make, close() { stop(); worker.terminate(); context?.close() } };
}
