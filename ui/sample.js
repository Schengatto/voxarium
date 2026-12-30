/* Chooses which part of a recording becomes the sample of a voice: two handles on the waveform, playback of the choice, exact seconds. */
const SAMPLE = { min: 3, max: 30, ideal: [10, 20], longest: 1200 };

/* Where the voice starts and ends, so that the first proposal has no silence around it. */
function speechBounds(x, rate) {
  const step = Math.round(rate * .02), levels = [];
  for (let i = 0; i + step <= x.length; i += step) { let e = 0; for (let k = i; k < i + step; k++) e += x[k] * x[k]; levels.push(Math.sqrt(e / step)) }
  const loud = [...levels].sort((a, b) => a - b)[Math.floor(levels.length * .9)] || 0, over = levels.map(v => v > loud * .12);
  const first = Math.max(0, over.indexOf(true)), last = Math.max(first, over.lastIndexOf(true));
  return [Math.max(0, first * .02 - .1), Math.min(x.length / rate, (last + 1) * .02 + .15), over];
}
/* At most twenty seconds from the start, closed on a pause when there is one. */
function firstChoice(x, rate) {
  const [a, z, over] = speechBounds(x, rate); if (z - a <= SAMPLE.ideal[1]) return [a, z];
  let end = a + SAMPLE.ideal[1];
  for (let t = end; t > a + SAMPLE.ideal[0]; t -= .02) { const i = Math.round(t / .02); if (!over.slice(Math.max(0, i - 8), i + 8).some(Boolean)) { end = t; break } }
  return [a, end];
}

function sampleEditor(x, rate, changed) {
  const total = x.length / rate, W = 1200, H = 150; let [from, to] = firstChoice(x, rate), playing = null, frame = 0;
  const canvas = el('canvas', { width: W, height: H, 'aria-hidden': 'true' }), before = el('i', { class: 'out' }), after = el('i', { class: 'out' }), head = el('i', { class: 'head', hidden: true });
  const handle = (text, get, set) => el('button', { type: 'button', class: 'handle', role: 'slider', 'aria-label': text, onkeydown: e => { const d = { ArrowLeft: -.1, ArrowDown: -.1, ArrowRight: .1, ArrowUp: .1, PageDown: -1, PageUp: 1 }[e.key]; if (d) { e.preventDefault(); set(get() + d); draw() } } });
  const setFrom = v => { from = Math.max(0, Math.min(v, to - .5)) }, setTo = v => { to = Math.min(total, Math.max(v, from + .5)) };
  const h1 = handle(_('Inizio del campione', 'Start of the sample'), () => from, setFrom), h2 = handle(_('Fine del campione', 'End of the sample'), () => to, setTo);
  const box = el('div', { class: 'cutter' }, canvas, before, after, head, h1, h2);
  const c = canvas.getContext('2d'), step = Math.max(1, Math.floor(x.length / W)); let top = 1e-4;
  const peaks = Array.from({ length: W }, (_, i) => { let m = 0; for (let k = i * step; k < Math.min(x.length, (i + 1) * step); k += Math.max(1, step >> 6)) m = Math.max(m, Math.abs(x[k])); top = Math.max(top, m); return m });
  const paint = () => { c.clearRect(0, 0, W, H); c.fillStyle = getComputedStyle(box).color; peaks.forEach((p, i) => { const h = Math.max(2, p / top * (H - 14)); c.fillRect(i, (H - h) / 2, 1, h) }) };
  const number = (text, get, set) => { const i = el('input', { type: 'number', step: .1, min: 0, max: total.toFixed(1), 'aria-label': text, onchange: () => { const v = parseFloat(i.value); if (isFinite(v)) set(v); draw() } }); i.show = () => { if (document.activeElement !== i) i.value = get().toFixed(1) }; return i };
  const n1 = number(_('Inizio in secondi', 'Start in seconds'), () => from, setFrom), n2 = number(_('Fine in secondi', 'End in seconds'), () => to, setTo);
  const say = el('p', { role: 'status' }), listen = el('button', { type: 'button', class: 'bordo', onclick: () => playing ? stop() : play() });
  const good = () => to - from >= SAMPLE.min && to - from <= SAMPLE.max;
  function draw() {
    const p = t => t / total * 100 + '%'; h1.style.left = p(from); h2.style.left = p(to); before.style.cssText = `left:0;width:${p(from)}`; after.style.cssText = `left:${p(to)};right:0`;
    [[h1, from], [h2, to]].forEach(([h, v]) => { h.setAttribute('aria-valuemin', 0); h.setAttribute('aria-valuemax', total.toFixed(1)); h.setAttribute('aria-valuenow', v.toFixed(1)); h.setAttribute('aria-valuetext', num(v) + ' s') });
    n1.show(); n2.show(); const s = to - from; say.className = good() ? 'aiuto' : 'wrong';
    say.textContent = _(`Scelti ${num(s)} secondi su ${num(total)}. `, `${num(s)} of ${num(total)} seconds chosen. `) + (s < SAMPLE.min ? _('Ne servono almeno 3.', 'At least 3 are needed.') : s > SAMPLE.max ? _('Non più di 30: stringi la selezione.', 'No more than 30: narrow the selection.') : s < SAMPLE.ideal[0] ? _('Va bene, ma con 10-20 somiglia di più.', 'Fine, but 10-20 gives a closer match.') : s > SAMPLE.ideal[1] ? _('Va bene; di solito ne bastano 20.', 'Fine; 20 are usually enough.') : _('È la durata ideale.', 'That is the ideal length.'));
    if (playing) stop(); if (washed && (washed.from !== from || washed.to !== to)) { washed = null; wash.show(_('Hai cambiato il pezzo: se serve, puliscilo di nuovo.', 'You changed the part: clean it again if needed.')) } wash.ready(good()); changed?.(good());
  }
  let washed = null, useWashed = false; const original = () => x.slice(Math.round(from * rate), Math.round(to * rate)), cut = () => washed && useWashed ? washed.x : original();
  function stop() { playing?.pause(); playing = null; cancelAnimationFrame(frame); head.hidden = true; listen.textContent = _('Ascolta la selezione', 'Listen to the selection') }
  function play() { zitto(); const u = URL.createObjectURL(pcmWav(cut(), rate)), a = new Audio(u); playing = a; listen.textContent = _('Ferma', 'Stop'); a.onended = stop; a.onerror = stop; const go = () => { if (playing !== a) { URL.revokeObjectURL(u); return } if (!box.isConnected) return stop(); head.hidden = false; head.style.left = (from + a.currentTime) / total * 100 + '%'; frame = requestAnimationFrame(go) }; a.play().then(go, stop) }
  /* The nearest handle follows the pointer; in the middle of the choice, the whole choice moves. */
  box.onpointerdown = e => {
    const r = box.getBoundingClientRect(), at = ev => Math.max(0, Math.min(total, (ev.clientX - r.left) / r.width * total)), t = at(e), near = r.width ? 18 / r.width * total : 0;
    const mode = Math.abs(t - from) < near || t < from ? 'from' : Math.abs(t - to) < near || t > to ? 'to' : 'both', gap = t - from, length = to - from;
    const move = ev => { const v = at(ev); if (mode === 'from') setFrom(v); else if (mode === 'to') setTo(v); else { from = Math.max(0, Math.min(total - length, v - gap)); to = from + length } draw() };
    e.preventDefault(); box.setPointerCapture(e.pointerId); (mode === 'to' ? h2 : h1).focus({ preventScroll: true }); if (mode !== 'both') move(e);
    box.onpointermove = move; box.onpointerup = box.onpointercancel = () => { box.onpointermove = null };
  };
  const wash = cleaning(original, rate, got => { washed = got && { x: got, from, to }; useWashed = !!got; stop() }, on => { useWashed = on; stop(); play() });
  stop(); const all = el('div', { class: 'sample' }, el('p', { class: 'aiuto' }, _('Trascina i due bordi per scegliere il pezzo da usare. Trascina al centro per spostarlo tutto.', 'Drag the two edges to choose the part to use. Drag the middle to move all of it.')), box, el('div', { class: 'fila' }, listen, el('label', { class: 'fila' }, _('Da', 'From'), n1), el('label', { class: 'fila' }, _('a', 'to'), n2), el('span', { class: 'aiuto' }, _('secondi', 'seconds'))), say, wash.node);
  queueMicrotask(() => { paint(); draw() });
  return { node: all, wav: () => pcmWav(cut(), rate), good, stop, seconds: () => to - from, set: (a, z) => { from = a; to = z; draw() } };
}

function pcmWav(x, rate) {
  const n = x.length, d = new DataView(new ArrayBuffer(44 + n * 2)), text = (o, t) => [...t].forEach((c, i) => d.setUint8(o + i, c.charCodeAt()));
  text(0, 'RIFF'); d.setUint32(4, 36 + n * 2, true); text(8, 'WAVEfmt '); d.setUint32(16, 16, true); d.setUint16(20, 1, true); d.setUint16(22, 1, true); d.setUint32(24, rate, true); d.setUint32(28, rate * 2, true); d.setUint16(32, 2, true); d.setUint16(34, 16, true); text(36, 'data'); d.setUint32(40, n * 2, true);
  for (let i = 0; i < n; i++) d.setInt16(44 + i * 2, Math.max(-1, Math.min(1, x[i])) * 32767, true);
  return new Blob([d], { type: 'audio/wav' });
}

/* Any audio or video the browser can read, as one channel at 48 kHz. */
async function readRecording(blob) {
  const cx = new (window.AudioContext || webkitAudioContext)({ sampleRate: 48000 }); let a;
  try { a = await cx.decodeAudioData(await blob.arrayBuffer()) } catch { throw Error(_('Non riesco a leggere questo file. Prova con WAV, MP3 o M4A.', 'Can’t read this file. Try WAV, MP3 or M4A.')) } finally { cx.close() }
  if (a.duration < SAMPLE.min) throw Error(_(`La registrazione dura ${num(a.duration)} secondi: ne servono almeno 3.`, `The recording is ${num(a.duration)} seconds long: at least 3 are needed.`));
  if (a.duration > SAMPLE.longest) throw Error(_('La registrazione è troppo lunga: al massimo 20 minuti.', 'The recording is too long: 20 minutes at most.'));
  const x = new Float32Array(a.length), n = a.numberOfChannels; for (let k = 0; k < n; k++) { const c = a.getChannelData(k); for (let i = 0; i < x.length; i++) x[i] += c[i] / n }
  return x;
}

/* Takes noise or music away from a recording, with the original always one click away. `part` gives the sound to clean, `done` gets the clean one. */
function cleaning(part, rate, done, choose) {
  const say = el('p', { class: 'aiuto', role: 'status' }), row = el('div', { class: 'fila' }), node = el('div', { class: 'washing' }, el('b', {}, _('Rumori o musica in sottofondo?', 'Noise or music in the background?')), row, say); let ok = true, busy = false;
  const go = music => prova(async () => {
    if (busy) return; busy = true; zitto(); const t = Date.now(), first = music && !T.cleaner; buttons(); const tick = setInterval(() => say.textContent = (first ? _('Scarico lo strumento (67 MB, solo la prima volta) e pulisco… ', 'Downloading the tool (67 MB, only the first time) and cleaning… ') : _('Pulisco… ', 'Cleaning… ')) + Math.round((Date.now() - t) / 1000) + ' s', 500);
    try {
      const r = await fetch('/clean?music=' + (music ? 1 : 0), { method: 'POST', body: pcmWav(part(), rate) }); if (!r.ok) throw Error((await r.json()).errore);
      const cx = new OfflineAudioContext(1, 1, rate), a = await cx.decodeAudioData(await r.arrayBuffer()); if (music) T.cleaner = true; done(a.getChannelData(0)); clearInterval(tick);
      say.textContent = _('Confronta le due versioni: userò quella scelta qui. Se la voce ha perso qualcosa, meglio l’originale.', 'Compare the two versions: the one chosen here is used. If the voice lost something, the original is better.'); busy = false; buttons(true)
    } catch (e) { say.textContent = ''; busy = false; buttons(); throw e } finally { clearInterval(tick); busy = false }
  });
  const buttons = compared => row.replaceChildren(...(compared ? [segments([[false, _('Originale', 'Original')], [true, _('Ripulita', 'Clean')]], true, choose, _('Quale usare', 'Which one to use'))] : []),
    el('button', { type: 'button', class: 'bordo', disabled: busy || !ok, onclick: go(false) }, _('Togli il rumore', 'Remove noise')), el('button', { type: 'button', class: 'bordo', disabled: busy || !ok, onclick: go(true) }, _('Togli musica e rumore', 'Remove music and noise')));
  const help = _('Il rumore è fruscio, ventole, traffico. Con la musica resta solo la voce: ci vuole di più. Tutto avviene su questo computer.', 'Noise is hiss, fans, traffic. With music only the voice stays, and it takes longer. Everything happens on this computer.');
  buttons(); say.textContent = help;
  return { node, show: t => { say.textContent = t; buttons() }, ready: g => { if (g !== ok) { ok = g; buttons() } } };
}

/* The sample of a voice that already exists. */
async function cleanSample(v) {
  const x = await readRecording(await (await fetch(`/voce/${v.nome}/riferimento`)).blob()); let clean = null, use = false, a = null;
  const hear = () => { a?.pause(); a = new Audio(URL.createObjectURL(pcmWav(use && clean ? clean : x, 48000))); a.play().catch(() => {}) };
  const w = cleaning(() => x, 48000, got => { clean = got; use = !!got; hear() }, on => { use = on; hear() });
  dialogo(_(`Ripulisci il campione di ${bello(v.nome)}`, `Clean the sample of ${bello(v.nome)}`), [el('p', {}, _('Il campione è la registrazione da cui nasce la voce: più è pulita, meglio suona tutto quello che dice.', 'The sample is the recording the voice comes from: the cleaner it is, the better everything it says sounds.')), w.node, el('p', { class: 'aiuto' }, _('I toni e le battute già registrati restano come sono: rifalli per sentire la differenza. Nello Studio risulteranno da registrare di nuovo.', 'Tones and lines already recorded stay as they are: redo them to hear the difference. In the Studio they will ask to be recorded again.'))], _('Usa il campione ripulito', 'Use the clean sample'), async () => {
    if (!clean || !use) throw Error(_('Prima puliscilo, e scegli «Ripulita».', 'Clean it first, and choose “Clean”.')); a?.pause();
    const r = await fetch('/sample?' + new URLSearchParams({ voce: v.nome }), { method: 'POST', body: pcmWav(clean, 48000) }); if (!r.ok) throw Error((await r.json()).errore); await carica(); disegna() });
  $('#finestra').addEventListener('close', () => a?.pause(), { once: true });
}
