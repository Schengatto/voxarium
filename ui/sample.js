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

/* `whole`: the recording is used as it is, with nothing to choose. */
function sampleEditor(x, rate, changed, { whole = false, name = _('registrazione', 'recording') } = {}) {
  const total = x.length / rate, W = 1200, H = 150; let [from, to] = whole ? [0, total] : firstChoice(x, rate), point = from, playing = null, frame = 0;
  /* The clean track covers a stretch of the recording, `a` to `z` in seconds: first the choice, then what is around it. */
  let clean = null, useClean = false; const low = () => useClean ? clean.a : 0, high = () => useClean ? clean.z : total;
  const canvas = el('canvas', { width: W, height: H, 'aria-hidden': 'true' }), before = el('i', { class: 'out' }), after = el('i', { class: 'out' });
  const handle = (cls, text, get, set, far = 1) => el('button', { type: 'button', class: cls, role: 'slider', 'aria-label': text, onkeydown: e => { const d = { ArrowLeft: -.1, ArrowDown: -.1, ArrowRight: .1, ArrowUp: .1, PageDown: -1, PageUp: 1 }[e.key]; if (d) { e.preventDefault(); set(get() + d * far) } } });
  const setFrom = v => { from = Math.max(low(), Math.min(v, to - .5)); edited() }, setTo = v => { to = Math.min(high(), Math.max(v, from + .5)); edited() }, setPoint = v => { stop(); point = Math.max(low(), Math.min(high() - .05, v)); draw() };
  const h1 = handle('handle', _('Inizio del campione', 'Start of the sample'), () => from, setFrom), h2 = handle('handle', _('Fine del campione', 'End of the sample'), () => to, setTo), head = handle('head', _('Punto di ascolto', 'Listening point'), () => point, setPoint, 10);
  const box = el('div', { class: 'cutter' + (whole ? ' whole' : '') }, canvas, before, after, head, ...(whole ? [] : [h1, h2]));
  const c = canvas.getContext('2d'), step = Math.max(1, Math.floor(x.length / W)); let top = 1e-4;
  const peaksOf = (y, off) => Array.from({ length: W }, (_, i) => { let m = 0; for (let k = Math.max(off, i * step); k < Math.min(off + y.length, (i + 1) * step); k += Math.max(1, step >> 6)) m = Math.max(m, Math.abs(y[k - off])); return m });
  const peaks = peaksOf(x, 0); let cleanPeaks = null; top = Math.max(top, ...peaks);
  const paint = () => {
    const bars = (p, alpha) => { c.globalAlpha = alpha; p.forEach((v, i) => { if (!v && alpha === 1 && useClean) return; const h = Math.max(2, Math.min(1, v / top) * (H - 14)); c.fillRect(i, (H - h) / 2, 1, h) }) };
    c.clearRect(0, 0, W, H); c.fillStyle = getComputedStyle(box).color; if (useClean) { bars(peaks, .22); bars(cleanPeaks, 1) } else bars(peaks, 1); c.globalAlpha = 1;
  };
  const number = (text, get, set) => { const i = el('input', { type: 'number', step: .1, min: 0, max: total.toFixed(1), 'aria-label': text, onchange: () => { const v = parseFloat(i.value); if (isFinite(v)) set(v); else draw() } }); i.show = () => { if (document.activeElement !== i) i.value = get().toFixed(1) }; return i };
  const n1 = number(_('Inizio in secondi', 'Start in seconds'), () => from, setFrom), n2 = number(_('Fine in secondi', 'End in seconds'), () => to, setTo);
  const say = el('p', { role: 'status' }), listen = el('button', { type: 'button', class: 'bordo', onclick: () => { stop(); play(from) } }, whole ? _('Ascolta dall’inizio', 'Listen from the start') : _('Ascolta la selezione', 'Listen to the selection')), here = el('button', { type: 'button', class: 'bordo here', onclick: () => playing ? stop() : play(point) });
  const good = () => to - from >= SAMPLE.min && to - from <= SAMPLE.max, place = () => { head.style.left = point / total * 100 + '%'; here.textContent = playing ? _('Ferma', 'Stop') : _(`Ascolta da ${num(point, 1)} s`, `Listen from ${num(point, 1)} s`) };
  function draw() {
    const p = t => t / total * 100 + '%'; h1.style.left = p(from); h2.style.left = p(to); before.style.cssText = `left:0;width:${p(from)}`; after.style.cssText = `left:${p(to)};right:0`; place();
    [[h1, from], [h2, to], [head, point]].forEach(([h, v]) => { h.setAttribute('aria-valuemin', 0); h.setAttribute('aria-valuemax', total.toFixed(1)); h.setAttribute('aria-valuenow', v.toFixed(1)); h.setAttribute('aria-valuetext', num(v) + ' s') });
    n1.show(); n2.show(); const s = to - from; say.className = good() ? 'aiuto' : 'wrong'; say.hidden = whole;
    say.textContent = _(`Scelti ${num(s)} secondi su ${num(total)}. `, `${num(s)} of ${num(total)} seconds chosen. `) + (s < SAMPLE.min ? _('Ne servono almeno 3.', 'At least 3 are needed.') : s > SAMPLE.max ? _('Non più di 30: stringi la selezione.', 'No more than 30: narrow the selection.') : s < SAMPLE.ideal[0] ? _('Va bene, ma con 10-20 somiglia di più.', 'Fine, but 10-20 gives a closer match.') : s > SAMPLE.ideal[1] ? _('Va bene; di solito ne bastano 20.', 'Fine; 20 are usually enough.') : _('È la durata ideale.', 'That is the ideal length.'))
      + (useClean && clean.z - clean.a < total - .1 ? _(` La parte ripulita va da ${num(clean.a)} a ${num(clean.z)} secondi: per scegliere più in là torna all’originale.`, ` The clean part goes from ${num(clean.a)} to ${num(clean.z)} seconds: to choose beyond it, go back to the original.`) : '');
    changed?.(good());
  }
  function edited() { stop(); if (point < from || point > to) point = from; draw() }
  const piece = (a, z) => useClean ? clean.x.slice(Math.max(0, Math.round((a - clean.a) * rate)), Math.round((z - clean.a) * rate)) : x.slice(Math.round(a * rate), Math.round(z * rate));
  function stop() { playing?.pause(); playing = null; cancelAnimationFrame(frame); place() }
  /* From inside the choice up to its end; from outside, on to the end of the recording. */
  function play(start) {
    zitto(); const end = start >= from - .01 && start < to - .05 ? to : Math.min(high(), start + 120), u = URL.createObjectURL(pcmWav(piece(start, end), rate)), a = new Audio(u); playing = a; point = start; place();
    a.onended = () => { if (playing === a) { point = start; stop() } }; a.onerror = () => playing === a && stop();
    const go = () => { if (playing !== a) { URL.revokeObjectURL(u); return } if (!box.isConnected) return stop(); point = Math.min(end, start + a.currentTime); place(); frame = requestAnimationFrame(go) }; a.play().then(go, () => playing === a && stop());
  }
  /* An edge is dragged; the middle moves the whole choice; a press without dragging listens from there. */
  box.onpointerdown = e => {
    const r = box.getBoundingClientRect(), at = ev => Math.max(0, Math.min(total, (ev.clientX - r.left) / r.width * total)), t = at(e), near = r.width ? 18 / r.width * total : 0, gap = t - from, length = to - from;
    let mode = whole ? '' : Math.abs(t - from) < near ? 'from' : Math.abs(t - to) < near ? 'to' : '', moved = !!mode;
    e.preventDefault(); box.setPointerCapture(e.pointerId); if (mode) (mode === 'to' ? h2 : h1).focus({ preventScroll: true });
    box.onpointermove = ev => {
      if (!moved) { if (whole || Math.abs(ev.clientX - e.clientX) < 5) return; moved = true; mode = t < from ? 'from' : t > to ? 'to' : 'both' }
      const v = at(ev); if (mode === 'from') setFrom(v); else if (mode === 'to') setTo(v); else { from = Math.max(low(), Math.min(high() - length, v - gap)); to = from + length; edited() }
    };
    box.onpointerup = () => { box.onpointermove = null; if (!moved) { setPoint(t); play(point) } }; box.onpointercancel = () => { box.onpointermove = null };
  };
  /* Going from one track to the other keeps the point, to compare the same words. */
  const use = on => {
    const on_air = !!playing; stop(); useClean = on && !!clean; if (useClean) { const s = Math.min(to - from, clean.z - clean.a); from = Math.max(clean.a, Math.min(from, clean.z - s)); to = from + s } point = Math.max(low(), Math.min(high() - .05, point)); paint(); draw(); if (on_air) play(point);
  };
  const tracks = el('div', { class: 'tracks', hidden: true }), save = el('button', { type: 'button', class: 'bordo', onclick: () => { const a = el('a', { href: URL.createObjectURL(pcmWav(clean.x, rate)), download: name.replace(/[\\/:*?"<>|]+/g, ' ').trim() + _(' ripulita', ' clean') + '.wav' }); document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 60000) } }, _('Scarica la traccia ripulita', 'Download the clean track'));
  const wash = cleaning({ x, rate, choice: () => [from, to], alive: () => box.isConnected, got: (track, music, first, all) => {
    const s = playing; clean = track; cleanPeaks = peaksOf(track.x, Math.round(track.a * rate)); save.disabled = !all;
    if (first) { tracks.hidden = false; tracks.replaceChildren(el('b', {}, _('Traccia da usare', 'Track to use')), segments([[false, _('Originale', 'Original')], [true, music ? _('Senza musica e rumore', 'No music or noise') : _('Senza rumore', 'No noise')]], true, use, _('Traccia da usare', 'Track to use')), save); if (s) stop(); use(true); if (s) play(point) } else { if (useClean) paint(); draw() }
  } });
  const seconds = whole ? null : [el('label', { class: 'fila' }, _('Da', 'From'), n1), el('label', { class: 'fila' }, _('a', 'to'), n2), el('span', { class: 'aiuto' }, _('secondi', 'seconds'))];
  const all = el('div', { class: 'sample' }, el('p', { class: 'aiuto' }, _('Premi un punto dell’onda per ascoltare da lì.', 'Press a point of the wave to listen from there.') + (whole ? '' : _(' Trascina i due bordi per scegliere il pezzo da usare, o il centro per spostarlo tutto.', ' Drag the two edges to choose the part to use, or the middle to move all of it.'))), tracks, box, el('div', { class: 'fila' }, listen, here, ...(seconds || [])), say, wash);
  queueMicrotask(() => { paint(); draw() });
  return { node: all, wav: () => pcmWav(piece(from, to), rate), good, stop, cleaned: () => useClean, seconds: () => to - from, set: (a, z) => { from = a; to = z; edited() } };
}

function pcmWav(x, rate) {
  const n = x.length, d = new DataView(new ArrayBuffer(44 + n * 2)), text = (o, t) => [...t].forEach((c, i) => d.setUint8(o + i, c.charCodeAt()));
  text(0, 'RIFF'); d.setUint32(4, 36 + n * 2, true); text(8, 'WAVEfmt '); d.setUint32(16, 16, true); d.setUint16(20, 1, true); d.setUint16(22, 1, true); d.setUint32(24, rate, true); d.setUint32(28, rate * 2, true); d.setUint16(32, 2, true); d.setUint16(34, 16, true); text(36, 'data'); d.setUint32(40, n * 2, true);
  for (let i = 0; i < n; i++) d.setInt16(44 + i * 2, Math.max(-1, Math.min(1, x[i])) * 32767, true);
  return new Blob([d], { type: 'audio/wav' });
}

/* Any audio or video the browser can read, as one channel at 48 kHz. */
async function readRecording(blob, shortest = SAMPLE.min) {
  const cx = new (window.AudioContext || webkitAudioContext)({ sampleRate: 48000 }); let a;
  try { a = await cx.decodeAudioData(await blob.arrayBuffer()) } catch { throw Error(_('Non riesco a leggere questo file. Prova con WAV, MP3 o M4A.', 'Can’t read this file. Try WAV, MP3 or M4A.')) } finally { cx.close() }
  if (a.duration < shortest) throw Error(_(`La registrazione dura ${num(a.duration)} secondi: ne servono almeno ${num(shortest)}.`, `The recording is ${num(a.duration)} seconds long: at least ${num(shortest)} are needed.`));
  if (a.duration > SAMPLE.longest) throw Error(_('La registrazione è troppo lunga: al massimo 20 minuti.', 'The recording is too long: 20 minutes at most.'));
  const x = new Float32Array(a.length), n = a.numberOfChannels; for (let k = 0; k < n; k++) { const c = a.getChannelData(k); for (let i = 0; i < x.length; i++) x[i] += c[i] / n }
  return x;
}

/* Takes noise or music away from a recording: first the part that was chosen, which can be used at once, then what is around it, so that the choice can still move.
   `got(track, music, first, all)` receives the clean stretch { x, a, z } every time it grows. */
function cleaning({ x, rate, choice, alive, got }) {
  const AROUND = 120, PIECE = 28, OVER = 1, total = x.length / rate, say = el('p', { class: 'aiuto', role: 'status' }), row = el('div', { class: 'fila' }), node = el('div', { class: 'washing' }, el('b', {}, _('Rumori o musica in sottofondo?', 'Noise or music in the background?')), row, say); let turn = 0, busy = false;
  const send = async (a, z, music) => {
    const r = await fetch('/clean?music=' + (music ? 1 : 0), { method: 'POST', body: pcmWav(x.slice(Math.round(a * rate), Math.round(z * rate)), rate) }); if (!r.ok) throw Error((await r.json()).errore);
    if (music) T.cleaner = true; return (await new OfflineAudioContext(1, 1, rate).decodeAudioData(await r.arrayBuffer())).getChannelData(0);
  };
  /* Two stretches that overlap become one, passing from the first to the second in a third of a second. */
  const join = (l, r) => {
    const off = Math.round((r.a - l.a) * rate), n = Math.max(l.x.length, off + r.x.length), y = new Float32Array(n), over = l.x.length - off, ramp = Math.max(1, Math.min(over, Math.round(rate * .3))), start = off + Math.floor((over - ramp) / 2);
    y.set(l.x.subarray(0, Math.min(l.x.length, start + ramp))); for (let i = start; i < off + r.x.length; i++) { const w = Math.min(1, (i - start) / ramp), v = r.x[i - off] || 0; y[i] = (i < l.x.length ? l.x[i] * (1 - w) : 0) + v * w } return { x: y, a: l.a, z: r.z };
  };
  const go = music => prova(async () => {
    if (busy) return; const mine = ++turn, t = Date.now(), first = music && !T.cleaner, wait = () => say.textContent = (first ? _('Scarico lo strumento (67 MB, solo la prima volta) e pulisco… ', 'Downloading the tool (67 MB, only the first time) and cleaning… ') : _('Pulisco il pezzo scelto… ', 'Cleaning the chosen part… ')) + Math.round((Date.now() - t) / 1000) + ' s'; busy = true; buttons(); wait(); const tick = setInterval(wait, 500); let track;
    try {
      const [from, to] = choice(), a = Math.max(0, from - 1), z = Math.min(total, Math.min(to, from + 30) + 1);
      track = { x: await send(a, z, music), a, z };
    } catch (e) { say.textContent = help; throw e } finally { clearInterval(tick); busy = false; buttons() }
    if (mine !== turn || !alive()) return;
    const more = () => track.z - track.a < Math.min(total, AROUND) - .05, compare = _('Confronta le due tracce qui sopra: durante l’ascolto passi dall’una all’altra senza perdere il punto. Se la voce ha perso qualcosa, meglio l’originale.', 'Compare the two tracks above: while listening you go from one to the other without losing the point. If the voice lost something, the original is better.');
    got(track, music, true, !more()); say.textContent = compare;
    while (more()) {
      const right = track.z < total - .05 && (track.a <= .05 || to_end() <= from_start()), left = Math.min(total, AROUND) - (track.z - track.a); say.textContent = compare + ' ' + _(`Intanto pulisco anche il resto: ${Math.round((track.z - track.a) / Math.min(total, AROUND) * 100)}%.`, `Meanwhile the rest is being cleaned too: ${Math.round((track.z - track.a) / Math.min(total, AROUND) * 100)}%.`);
      try {
        const n = Math.min(PIECE, left); let a, z; if (right) { a = Math.max(track.a, track.z - OVER); z = Math.min(total, track.z + n) } else { a = Math.max(0, track.a - n); z = Math.min(track.z, track.a + OVER) }
        const y = { x: await send(a, z, music), a, z }; if (mine !== turn || !alive()) return; track = right ? join(track, y) : join(y, track); got(track, music, false, !more());
      } catch { if (mine === turn) { got(track, music, false, true); say.textContent = compare } return }
    }
    say.textContent = compare;
    function to_end() { return track.z - choice()[1] } function from_start() { return choice()[0] - track.a }
  });
  const buttons = () => row.replaceChildren(el('button', { type: 'button', class: 'bordo', disabled: busy, onclick: go(false) }, _('Togli il rumore', 'Remove noise')), el('button', { type: 'button', class: 'bordo', disabled: busy, onclick: go(true) }, _('Togli musica e rumore', 'Remove music and noise')));
  const help = _('Il rumore è fruscio, ventole, traffico. Con la musica resta solo la voce: ci vuole di più. Tutto avviene su questo computer, e l’originale resta.', 'Noise is hiss, fans, traffic. With music only the voice stays, and it takes longer. Everything happens on this computer, and the original stays.');
  buttons(); say.textContent = help; return node;
}

/* The sample of a voice that already exists. */
async function cleanSample(v) {
  const x = await readRecording(await (await fetch(`/voce/${v.nome}/riferimento`)).blob()), e = sampleEditor(x, 48000, null, { whole: true, name: bello(v.nome) });
  dialogo(_(`Ripulisci il campione di ${bello(v.nome)}`, `Clean the sample of ${bello(v.nome)}`), [el('p', {}, _('Il campione è la registrazione da cui nasce la voce: più è pulita, meglio suona tutto quello che dice.', 'The sample is the recording the voice comes from: the cleaner it is, the better everything it says sounds.')), e.node, el('p', { class: 'aiuto' }, _('I toni e le battute già registrati restano come sono: rifalli per sentire la differenza. Nello Studio risulteranno da registrare di nuovo.', 'Tones and lines already recorded stay as they are: redo them to hear the difference. In the Studio they will ask to be recorded again.'))], _('Usa il campione ripulito', 'Use the clean sample'), async () => {
    if (!e.cleaned()) throw Error(_('Prima puliscilo, e scegli la traccia ripulita.', 'Clean it first, and choose the clean track.')); e.stop();
    const r = await fetch('/sample?' + new URLSearchParams({ voce: v.nome }), { method: 'POST', body: e.wav() }); if (!r.ok) throw Error((await r.json()).errore); await carica(); disegna() });
  $('#finestra').addEventListener('close', () => e.stop(), { once: true });
}
