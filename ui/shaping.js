/* Two views: the parameters that shape a voice, and the output profiles that turn it into files.
   Plain script, loaded after the page: it uses the helpers of index.html (el, _, api, T, suona...). */

/* ---------- controls ---------- */
const signed = (unit, digits = 0) => v => (v > 0 ? '+' : '') + num(v, digits) + unit;
const percent = v => Math.round(v) + '%';
/* `words` explains the current value: the first entry whose limit is not exceeded. */
const inWords = (d, v) => { const w = d.words?.find(([max]) => v <= max); return w ? _(w[1], w[2]) : '' };

function knob(d, value, changed) {
  const out = el('output'), say = el('p', { class: 'say' });
  const input = el('input', { type: 'range', min: d.min, max: d.max, step: d.step, 'aria-label': d.label, title: _('Doppio clic per il valore iniziale', 'Double-click to reset') });
  const show = () => {
    const v = +input.value, at = x => (x - d.min) / (d.max - d.min) * 100, a = at(Math.max(d.min, Math.min(d.max, d.origin ?? d.base))), b = at(v);
    input.style.setProperty('--from', Math.min(a, b) + '%'); input.style.setProperty('--to', Math.max(a, b) + '%');
    out.textContent = d.format(v); say.textContent = inWords(d, v); box.classList.toggle('moved', Math.abs(v - d.base) > 1e-6);
  };
  const back = el('button', { type: 'button', class: 'back', title: _('Valore iniziale', 'Reset'), 'aria-label': _('Valore iniziale: ', 'Reset ') + d.label, onclick: () => { input.value = d.base; input.oninput(); input.onchange?.() } }, '↺');
  const box = el('div', { class: 'knob' }, el('div', { class: 'top' }, el('b', {}, d.label), out, back), input, el('div', { class: 'ends' }, el('span', {}, d.ends[0]), el('span', {}, d.ends[1])), say);
  input.value = value; input.oninput = () => { show(); changed(+input.value, false) }; input.onchange = () => changed(+input.value, true); input.ondblclick = () => back.click();
  show(); return box;
}
const check = (label, help, value, changed) => { const i = el('input', { type: 'checkbox', checked: value, onchange: () => changed(i.checked) }); return el('div', { class: 'tick' }, el('label', { class: 'spunta' }, i, label), el('p', { class: 'aiuto' }, help)) };
const segments = (options, value, changed, label) => { const box = el('div', { class: 'segments', role: 'group', 'aria-label': label }); const draw = v => box.replaceChildren(...options.map(([k, t]) => el('button', { type: 'button', 'aria-pressed': String(k === v), onclick: () => { draw(k); changed(k) } }, t))); draw(value); return box };
const field = (label, control, help) => el('div', { class: 'campo' }, el('b', {}, label), control, help ? el('p', { class: 'aiuto' }, help) : null);
async function saveFile(url) {
  const r = await fetch(url); if (!r.ok) throw Error(await r.text());
  const name = decodeURIComponent((r.headers.get('Content-Disposition') || '').split("UTF-8''")[1] || 'voxarium'), a = el('a', { href: URL.createObjectURL(await r.blob()), download: name });
  document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 60000);
}

/* ---------- shape the voice ---------- */
const NEUTRAL = { direction: '', adherence: 2, steps: 10, faithful: false, seed: null, volume: 0, speed: 1, pitch: 0, pauses: 1, warmth: 0, presence: 0, brightness: 0, evenness: 0, radio: 0, room: 0, room_size: 40 };
const ACTING = ['direction', 'adherence', 'steps', 'faithful', 'seed'];
const db = signed(' dB', 1);
const KNOBS = () => ({
  adherence: { label: _('Aderenza al tono', 'Tone adherence'), min: 1, max: 5, step: .1, base: 2, origin: 1, format: v => num(v, 1), ends: [_('Naturale', 'Natural'), _('Teatrale', 'Theatrical')], words: [[1.5, 'Segue poco le indicazioni, molto spontanea.', 'Follows directions loosely, very spontaneous.'], [2.5, 'Equilibrio tra spontaneità e recitazione.', 'A balance of spontaneous and acted.'], [3.5, 'Recita con decisione.', 'Acts with conviction.'], [5, 'Molto caricata: può suonare forzata o distorta.', 'Very pushed: it can sound forced or distorted.']] },
  steps: { label: _('Rifinitura', 'Polish'), min: 4, max: 50, step: 1, base: 10, origin: 4, format: v => num(v, 0) + _(' passi', ' steps'), ends: [_('Più veloce', 'Faster'), _('Più pulita', 'Cleaner')], words: [[7, 'Più rapida, ma sbaglia qualche parola in più.', 'Faster, but a few more words come out wrong.'], [14, 'Qualità piena.', 'Full quality.'], [25, 'Una volta e mezza il tempo: nelle misure suona uguale a 10.', 'One and a half times as long: it measured the same as 10.'], [50, 'Il doppio del tempo o più: nelle misure suona uguale a 10.', 'Twice as long or more: it measured the same as 10.']] },
  pitch: { label: _('Altezza', 'Pitch'), min: -8, max: 8, step: .5, base: 0, format: signed(_(' semitoni', ' semitones'), 1), ends: [_('Più grave', 'Deeper'), _('Più acuta', 'Higher')], words: [[-5, 'Da gigante o mostro.', 'A giant or a monster.'], [-1.5, 'Più adulta e autorevole.', 'Older and more commanding.'], [1.4, 'Come il campione.', 'As in the sample.'], [4.5, 'Più giovane e leggera.', 'Younger and lighter.'], [8, 'Da folletto o cartone animato.', 'An elf or a cartoon.']] },
  warmth: { label: _('Calore', 'Warmth'), min: -10, max: 10, step: .5, base: 0, format: db, ends: [_('Sottile', 'Thin'), _('Corposa', 'Full')], words: [[-2, 'Toglie corpo: utile se rimbomba.', 'Removes body: useful if it booms.'], [1.9, 'Bassi come nel campione.', 'Low end as in the sample.'], [6, 'Più vicina e avvolgente.', 'Closer and more enveloping.'], [10, 'Molto piena: può coprire le parole.', 'Very full: it can cover the words.']] },
  presence: { label: _('Presenza', 'Presence'), min: -10, max: 10, step: .5, base: 0, format: db, ends: [_('Discreta', 'Distant'), _('In primo piano', 'Up front')], words: [[-2, 'Sta dietro: buona sotto la musica.', 'Sits back: good under music.'], [1.9, 'Medi come nel campione.', 'Mids as in the sample.'], [6, 'Parole più nitide, anche dal telefono.', 'Clearer words, even on a phone speaker.'], [10, 'Tagliente: alla lunga stanca.', 'Piercing: tiring after a while.']] },
  brightness: { label: _('Brillantezza', 'Brightness'), min: -10, max: 10, step: .5, base: 0, format: db, ends: [_('Morbida', 'Soft'), _('Ariosa', 'Airy')], words: [[-2, 'Smussa le «s» e il fruscio.', 'Softens the “s” and hiss.'], [1.9, 'Acuti come nel campione.', 'Highs as in the sample.'], [6, 'Più aria e dettaglio.', 'More air and detail.'], [10, 'Le «s» possono dare fastidio.', 'The “s” can become harsh.']] },
  speed: { label: _('Velocità', 'Speed'), min: .5, max: 2, step: .05, base: 1, format: v => num(v, 2) + '×', ends: [_('Lenta', 'Slow'), _('Veloce', 'Fast')], words: [[.8, 'Da favola della buonanotte.', 'A bedtime story.'], [.94, 'Calma, facile da seguire.', 'Calm, easy to follow.'], [1.06, 'Passo del campione.', 'The pace of the sample.'], [1.3, 'Svelta, da pubblicità.', 'Brisk, like an advert.'], [2, 'Concitata: controlla che si capisca.', 'Frantic: check it can be understood.']] },
  pauses: { label: _('Pause tra le frasi', 'Pauses between sentences'), min: .3, max: 2.5, step: .1, base: 1, format: v => num(v, 1) + '×', ends: [_('Serrate', 'Tight'), _('Ampie', 'Wide')], words: [[.7, 'Tutto d’un fiato.', 'All in one breath.'], [1.2, 'Respiri come registrati.', 'Breaths as recorded.'], [1.8, 'Lascia tempo per pensare.', 'Leaves time to think.'], [2.5, 'Pause a effetto, da teatro.', 'Dramatic, theatrical pauses.']] },
  evenness: { label: _('Uniformità', 'Evenness'), min: 0, max: 100, step: 5, base: 0, format: percent, ends: [_('Espressiva', 'Dynamic'), _('Costante', 'Constant')], words: [[10, 'Tutte le differenze tra piano e forte.', 'All the difference between soft and loud.'], [50, 'Parole deboli più udibili.', 'Weak words are easier to hear.'], [100, 'Volume costante, da radio: meno emozione.', 'Constant level, like radio: less emotion.']] },
  volume: { label: 'Volume', min: -12, max: 6, step: 1, base: 0, format: signed(' dB'), ends: [_('Più piano', 'Quieter'), _('Più forte', 'Louder')], words: [[-4, 'In secondo piano rispetto alle altre voci.', 'In the background compared with other voices.'], [2, 'Allo stesso livello delle altre voci.', 'Level with the other voices.'], [6, 'Sopra le altre voci.', 'Above the other voices.']] },
  room: { label: _('Ambiente', 'Room'), min: 0, max: 100, step: 5, base: 0, format: percent, ends: [_('Asciutta', 'Dry'), _('Immersa', 'Immersed')], words: [[4, 'Da studio, senza eco.', 'Studio, no echo.'], [35, 'Si sente appena lo spazio intorno.', 'You can just hear the space around it.'], [65, 'Dentro una stanza vera.', 'Inside a real room.'], [100, 'Lontana, quasi in un sogno.', 'Far away, almost a dream.']] },
  room_size: { label: _('Grandezza dell’ambiente', 'Room size'), min: 0, max: 100, step: 5, base: 40, origin: 0, format: percent, ends: [_('Armadio', 'Closet'), _('Cattedrale', 'Cathedral')], words: [[20, 'Uno spazio stretto.', 'A tight space.'], [50, 'Una stanza.', 'A room.'], [80, 'Un teatro.', 'A theatre.'], [100, 'Una cattedrale.', 'A cathedral.']] },
  radio: { label: _('Vecchia radio', 'Old radio'), min: 0, max: 100, step: 5, base: 0, format: percent, ends: [_('Pulita', 'Clean'), _('Gracchiante', 'Crackling')], words: [[4, 'Nessun effetto.', 'No effect.'], [50, 'Dall’altoparlante di una stazione.', 'From a station loudspeaker.'], [100, 'Radio d’epoca o telefono.', 'Vintage radio or telephone.']] },
});
const PRESETS = () => [
  [_('Naturale', 'Natural'), {}],
  [_('Audiolibro', 'Audiobook'), { speed: .95, pauses: 1.3, warmth: 2.5, evenness: 35 }],
  [_('Buonanotte', 'Bedtime'), { direction: 'soft, close and unhurried', speed: .85, pauses: 1.6, warmth: 4, brightness: -3 }],
  [_('Annuncio', 'Announcer'), { adherence: 2.6, speed: 1.05, presence: 3, brightness: 2, evenness: 70 }],
  [_('Gigante', 'Giant'), { pitch: -5, speed: .9, warmth: 5, room: 30, room_size: 70 }],
  [_('Folletto', 'Elf'), { pitch: 5, speed: 1.1, brightness: 3, warmth: -3 }],
  [_('Cattedrale', 'Cathedral'), { pauses: 1.4, room: 65, room_size: 95 }],
  [_('Vecchia radio', 'Old radio'), { radio: 80, evenness: 60 }],
];
/* Starting points for a single tone: they change the settings it has now. */
const TONE_PRESETS = () => [
  [_('Come la voce', 'Like the voice'), null],
  [_('Più pulito', 'Cleaner'), { adherence: 1.6, steps: 24, brightness: -1 }],
  [_('Più naturale', 'More natural'), { adherence: 1.4, steps: 16 }],
  [_('Più dolce', 'Softer'), { direction: 'soft, gentle and smooth', adherence: 1.8, speed: .95, presence: -1.5, brightness: -2 }],
  [_('Più vivace', 'Livelier'), { direction: 'lively, smiling, varied pitch', adherence: 2.3, speed: 1.05 }],
  [_('Più teatrale', 'More theatrical'), { direction: 'theatrical, expressive, dramatic pauses', adherence: 2.8, pauses: 1.3 }],
];
/* Automatic variants: three readings around the settings of the moment. */
const plus = (a, b) => (a ? a + ', ' : '') + b, tenth = x => Math.round(x * 10) / 10;
const VARIANTS = t => [
  [_('Più naturale', 'More natural'), { ...t, seed: null, adherence: tenth(Math.max(1, t.adherence - .5)), steps: Math.max(16, t.steps) }],
  [_('Più morbida', 'Softer'), { ...t, seed: null, adherence: tenth(Math.max(1, t.adherence - .2)), direction: plus(t.direction, 'soft, gentle, relaxed').slice(0, 200) }],
  [_('Più espressiva', 'More expressive'), { ...t, seed: null, adherence: tenth(Math.min(3.2, t.adherence + .4)), direction: plus(t.direction, 'more expressive, varied pitch').slice(0, 200) }],
];
const drafts = {}, shapeState = {};

/* The three tone controls as one curve. */
function toneCurve(t) {
  const w = 420, h = 92, y = g => h / 2 - g * 3.4, points = [];
  for (let i = 0; i <= 60; i++) {
    const hz = 60 * 2 ** (i / 60 * 8), low = 1 / (1 + (hz / 220) ** 2), high = 1 / (1 + (6500 / hz) ** 2), mid = 1 / (1 + (Math.log2(hz / 2800) / .9) ** 2);
    points.push([i / 60 * w, y(t.warmth * low + t.presence * mid + t.brightness * high)]);
  }
  const d = points.map((p, i) => (i ? 'L' : 'M') + p[0].toFixed(1) + ' ' + p[1].toFixed(1)).join('');
  const box = el('div', { class: 'curve', role: 'img', 'aria-label': _('Curva del timbro', 'Tone curve') });
  box.innerHTML = `<svg viewBox="0 0 ${w} ${h}" preserveAspectRatio="none"><path class="zero" d="M0 ${h / 2}H${w}"/><path class="area" d="${d}L${w} ${h / 2}L0 ${h / 2}Z"/><path class="line" d="${d}"/></svg><div><span>${_('Bassi', 'Low')}</span><span>${_('Parole', 'Words')}</span><span>${_('Aria', 'Air')}</span></div>`;
  return box;
}

function viewShape() {
  const v = T.voci.find(x => x.nome === arg); if (!v) { vista = 'voci'; return vVoci() }
  /* The same page shapes the whole voice or, from "Regenerate tone", one tone of it. */
  const only = vista === 'tone' ? toneKey : null, key = v.nome + (only ? '/' + only : ''), language = only && linguaP[v.nome] || v.lingua, own = only && v.tones?.[only];
  const [heardId, heard] = Object.entries(v.provini || {}).find(([, p]) => only && p.tono === only && p.lingua === language) || [];
  const here = () => vista === (only ? 'tone' : 'shape') && arg === v.nome && (!only || toneKey === only);
  const saved = { ...NEUTRAL, ...(own || v.tuning) }, t = drafts[key] ??= { ...saved }, k = KNOBS();
  const st = shapeState[key] ??= { source: heardId ? 'p_' + heardId : '', shaped: true, auto: true, tone: only || 'neutro', text: only ? testiP[v.nome + '/' + language + '/' + only] ?? heard?.testo ?? '' : '', takes: [], waiting: [] };
  const same = (a, b, keys) => keys.every(x => a[x] === b[x]), keys = Object.keys(NEUTRAL);
  const sources = [['', _('Il campione della voce', 'The sample of the voice')], ...st.takes.map(x => [x.id, (x.label || _('Prova', 'Test')) + ': ' + (x.text.length > 26 ? x.text.slice(0, 25).trim() + '…' : x.text)]), ...Object.entries(v.provini || {}).filter(([id]) => !only || id === heardId).map(([id, p]) => ['p_' + id, _('Tono: ', 'Tone: ') + nomeTono(p.tono)])];
  if (!sources.some(s => s[0] === st.source)) st.source = '';
  const take = () => st.takes.find(x => x.id === st.source), stroke = () => take()?.segno || (st.source ? v.provini[st.source.slice(2)]?.segno : v.segno) || onda;
  const url = () => `/preview/${encodeURIComponent(v.nome)}?source=${st.source}&tuning=${encodeURIComponent(JSON.stringify(st.shaped ? t : NEUTRAL))}`;
  const wave = el('div'), play = () => { const b = wave.firstElementChild; if (quale === b) zitto(); suona(b, url) };
  const drawWave = () => wave.replaceChildren(tratto(stroke(), { w: 400, h: 84, suona: url, etichetta: _('Ascolta la voce modellata', 'Listen to the shaped voice') }));
  drawWave();
  const bar = el('div', { class: 'savebar' }), note = el('p', { class: 'needs' }), curve = el('div'), rec = el('button', { class: 'tasto', disabled: !!st.waiting.length, 'aria-busy': st.waiting.length ? 'true' : null, onclick: prova(() => record([['', { ...t }]])) }, st.waiting.length ? _('Registro…', 'Recording…') : only ? _('Registra con questi parametri', 'Record with these settings') : _('Registra una prova', 'Record a test'));
  const refresh = () => {
    const dirty = !same(t, saved, keys), base = take()?.tuning || saved;
    metti(bar, dirty ? el('span', {}, _('Modifiche non salvate', 'Unsaved changes')) : el('span', { class: 'aiuto' }, !only ? _('Salvata: vale per provini, Studio e agenti', 'Saved: used by auditions, Studio and agents') : own ? _('Questo tono ha parametri suoi, anche in Studio e per gli agenti', 'This tone has its own settings, in Studio and for agents too') : _('Questo tono segue i parametri della voce', 'This tone follows the settings of the voice')),
      dirty ? el('button', { class: 'bordo', onclick: () => { delete drafts[key]; zitto(); disegna() } }, _('Annulla', 'Discard')) : null,
      el('button', { class: 'tasto', disabled: !dirty, onclick: prova(async e => { e.currentTarget.disabled = true; await (only ? api('set_tone_tuning', { voce: v.nome, tono: only, tuning: t }) : api('set_tuning', { voce: v.nome, tuning: t })); delete drafts[key]; await carica(); disegna() }) }, only ? _('Salva il tono', 'Save tone') : _('Salva la voce', 'Save voice')),
      own && !dirty ? el('button', { class: 'piano', onclick: prova(async () => { await api('set_tone_tuning', { voce: v.nome, tono: only, tuning: null }); delete drafts[key]; await carica(); disegna() }) }, _('Torna ai parametri della voce', 'Use the settings of the voice')) : null);
    const stale = !same(t, base, ACTING); note.hidden = !stale; rec.classList.toggle('pulse', stale);
    note.textContent = _('Hai cambiato la recitazione: registra una prova per sentirla.', 'You changed the acting: record a test to hear it.');
    curve.replaceChildren(toneCurve(t));
  };
  let wait, redraw; const changed = (key, value, done) => { t[key] = value; refresh(); if (done && !ACTING.includes(key)) { clearTimeout(redraw); redraw = setTimeout(() => wave.firstElementChild?.drawView?.(true), 150) } if (done && !ACTING.includes(key) && st.auto) { st.shaped = true; compare(); clearTimeout(wait); wait = setTimeout(play, 120) } };
  const put = key => knob(k[key], t[key], (x, done) => changed(key, x, done));
  const card = (title, help, tag, ...body) => el('section', { class: 'foglio shape' }, el('header', {}, el('h2', {}, title), el('span', { class: 'tag ' + tag }, tag === 'live' ? _('Si sente subito', 'Heard at once') : _('Serve una nuova registrazione', 'Needs a new recording')), el('p', { class: 'aiuto' }, help)), ...body);
  const versus = el('div'), compare = () => versus.replaceChildren(segments([[false, _('Originale', 'Original')], [true, _('Modellata', 'Shaped')]], st.shaped, x => { st.shaped = x; wave.firstElementChild?.drawView?.(true); play() }, _('Confronto', 'Compare')));
  compare();
  /* Records one take for every set of parameters, and shows each as soon as it is ready. */
  async function record(sets) {
    if (!line.value.trim()) line.value = esempi(language, st.tone)[0];
    const text = st.text = line.value, jobs = [];
    for (const [label, tuning] of sets) jobs.push({ label, tuning, id: (await api('prova', { voce: v.nome, testo: text, tono: st.tone, indicazione: '', lingua: language, tuning })).id });
    st.waiting = jobs.map(j => j.id); if (here()) disegna();
    try {
      for (const j of jobs) for (;;) {
        await guarda(); const x = await api('esito_prova', { id: j.id });
        if (x) { st.takes.unshift({ id: j.id, label: j.label, text, tuning: j.tuning, segno: x.segno, seed: x.seed }); st.takes.length = Math.min(only ? 9 : 6, st.takes.length); st.waiting = st.waiting.filter(i => i !== j.id); st.source = j.id; st.shaped = true; if (here()) { disegna(); if (jobs.length === 1) document.querySelector('.listen .tratto')?.click() } break }
        if (!S.titolo && !S.coda) throw Error(S.errore || _('Registrazione interrotta.', 'Recording stopped.'));
        await new Promise(f => setTimeout(f, 350));
      }
    } finally { if (st.waiting.length) { st.waiting = []; if (here()) disegna() } }
  }
  const keep = prova(async x => {
    const tuning = x.id === st.source ? { ...t, ...Object.fromEntries(ACTING.map(a => [a, x.tuning[a]])) } : x.tuning;
    await api('keep_take', { voce: v.nome, tono: only, lingua: language, testo: x.text, id: x.id, tuning });
    testiP[v.nome + '/' + language + '/' + only] = x.text; delete drafts[key]; delete shapeState[key]; await carica(); vai('voce', v.nome);
  });
  /* What makes a take different from the settings of the tone. */
  const differs = x => Object.entries(k).filter(([n]) => x.tuning[n] !== saved[n]).map(([n, d]) => d.label.toLowerCase() + ' ' + d.format(x.tuning[n])).concat(x.tuning.direction !== saved.direction && x.tuning.direction ? ['«' + x.tuning.direction + '»'] : []).join(', ') || _('stessi parametri, altra lettura', 'same settings, another reading');
  const takes = () => el('section', { class: 'foglio takes' }, el('h2', {}, _('Varianti da confrontare', 'Variants to compare')),
    st.takes.length || st.waiting.length ? el('p', { class: 'aiuto' }, _('Ascoltale e tieni la migliore: diventa la registrazione del tono, con i suoi parametri.', 'Listen and keep the best one: it becomes the recording of the tone, with its settings.')) : el('p', { class: 'aiuto' }, _('Non sai che cosa toccare? Creane tre in automatico: una più naturale, una più morbida e una più espressiva, a partire dai parametri qui sotto.', 'Not sure what to change? Create three automatically: more natural, softer and more expressive, starting from the settings below.')),
    ...st.waiting.map((id, i) => el('div', { class: 'variant' }, tratto(onda, { fermo: 1, w: 400, h: 60, punto: 0 }), el('p', { class: 'aiuto' }, i ? _('In attesa', 'Waiting') : _('Registro…', 'Recording…')))),
    ...st.takes.map(x => el('div', { class: 'variant' }, tratto(x.segno, { w: 400, h: 60, suona: `/prova/${x.id}`, scena: { ...inScena(v, x.text, language), tono: st.tone }, etichetta: _('Ascolta la variante', 'Listen to the variant') }),
      el('div', {}, el('b', {}, x.label || _('Con i tuoi parametri', 'With your settings')), el('p', { class: 'aiuto' }, differs(x))),
      el('div', { class: 'fila' }, el('button', { class: 'tasto', onclick: () => keep(x) }, _('Tieni questa', 'Keep this one')), el('button', { class: 'piano', onclick: () => { Object.assign(t, x.tuning); st.source = x.id; disegna() } }, _('Parti da qui', 'Start from here'))))),
    el('div', {}, el('button', { class: st.takes.length ? 'bordo' : 'tasto', disabled: !!st.waiting.length, 'aria-busy': st.waiting.length ? 'true' : null, onclick: prova(() => record(VARIANTS(t))) }, st.waiting.length > 1 ? _(`Registro, restano ${st.waiting.length} varianti…`, `Recording, ${st.waiting.length} variants left…`) : st.waiting.length ? _('Registro…', 'Recording…') : _('Crea 3 varianti automatiche', 'Create 3 automatic variants'))));
  const line = el('textarea', { rows: 2, value: st.text || esempi(language, st.tone)[0], 'aria-label': _('Frase di prova', 'Test line'), oninput: () => { st.text = line.value; alza(line) } });
  const tone = scelta(Object.keys(T.toni).map(x => [x, nomeTono(x)]), st.tone, { 'aria-label': _('Tono', 'Tone'), onchange: () => { const old = esempi(v.lingua, st.tone); if (!st.text || old.includes(line.value)) { line.value = esempi(v.lingua, tone.value)[0]; st.text = ''; alza(line) } st.tone = tone.value } });
  const src = scelta(sources, st.source, { 'aria-label': _('Che cosa ascolti', 'What you listen to'), onchange: () => { st.source = src.value; zitto(); drawWave(); refresh() } });
  const direction = directionField(t.direction, x => changed('direction', x, false));
  const last = st.takes[0]?.seed;
  refresh();
  return [
    el('button', { class: 'piano', style: 'justify-self:start;margin:0 0 -1rem -.5rem', onclick: () => vai('voce', v.nome) }, '‹ ' + bello(v.nome)),
    only ? testata(_('Tono: ', 'Tone: ') + nomeTono(only), _('Rigenera questo tono con varianti automatiche, oppure regola tu ogni parametro. Il resto della voce non cambia.', 'Regenerate this tone with automatic variants, or adjust every setting yourself. The rest of the voice stays the same.'))
      : testata(_('Modella voce', 'Shape voice'), _('Parti da uno stile, poi ritocca. Ogni comando dice che cosa cambia.', 'Start from a style, then adjust. Every control says what it changes.'), el('div', { class: 'fila voiceactions' }, voiceActions(v))),
    el('div', { class: 'toni presets' }, (only ? TONE_PRESETS() : PRESETS()).map(([name, p]) => { const base = { ...NEUTRAL, ...v.tuning }, want = only ? { ...base, ...p, direction: p?.direction ? plus(base.direction, p.direction) : base.direction } : { ...NEUTRAL, ...p, seed: t.seed, faithful: t.faithful, steps: t.steps }; return el('button', { 'aria-pressed': String(same(t, want, keys)), onclick: () => { Object.assign(t, want); st.shaped = true; disegna(); if (st.auto) document.querySelector('.listen .tratto')?.click() } }, name) })),
    el('div', { class: 'shaping', style: `--v:${inchiostro(v.nome)}` },
      el('div', { class: 'cards' },
        only ? takes() : null,
        card(_('Timbro', 'Timbre'), _('Il colore della voce: grave o acuta, corposa o sottile.', 'The colour of the voice: deep or high, full or thin.'), 'live', curve, el('div', { class: 'knobs' }, put('pitch'), put('warmth'), put('presence'), put('brightness'))),
        card(_('Ritmo e forza', 'Pace and strength'), _('Quanto corre, quanto respira e quanto cambia di volume.', 'How fast it goes, how much it breathes and how its level changes.'), 'live', el('div', { class: 'knobs' }, put('speed'), put('pauses'), put('evenness'), put('volume'))),
        card(_('Luogo', 'Place'), _('Dove si trova chi parla.', 'Where the speaker is.'), 'live', el('div', { class: 'knobs' }, put('room'), put('room_size'), put('radio'))),
        card(_('Recitazione', 'Acting'), _('Come il modello interpreta le frasi.', 'How the model performs the lines.'), 'model', field(only ? _('Come deve recitare', 'How it should act') : _('Carattere costante', 'Standing direction'), direction, only ? _('Si aggiunge all’indicazione del tono: ', 'Added to the direction of the tone: ') + (T.toni[only] ? '«' + T.toni[only] + '». ' : _('nessuna. ', 'none. ')) + _('In inglese funziona meglio.', 'English works best.') : _('Si aggiunge al tono di ogni battuta. In inglese funziona meglio.', 'Added to the tone of every line. English works best.')),
          el('div', { class: 'knobs' }, put('adherence'), put('steps')),
          T.modello&&!T.modello.can.faithful?null:check(_('Massima somiglianza al campione', 'Maximum likeness to the sample'), _('Copia anche il modo di parlare del campione. Vale solo per le battute senza tono né indicazioni.', 'Also copies the way the sample speaks. Only for lines without tone or direction.'), t.faithful, x => changed('faithful', x, false)),
          check(_('Sempre la stessa lettura', 'Always the same reading'), t.seed != null ? _(`La stessa frase esce sempre uguale (lettura ${t.seed}).`, `The same line always comes out the same (reading ${t.seed}).`) : _('Spenta: ogni registrazione è un po’ diversa. Accesa, ripete quella dell’ultima prova.', 'Off: every recording is a little different. On, it repeats the one of the last test.'), t.seed != null, x => { t.seed = x ? last ?? Math.floor(Math.random() * 2 ** 31) : null; disegna() }))),
      el('aside', { class: 'foglio listen' }, el('div', { class: 'who' }, figura(v.personaggio), el('div', {}, el('b', { class: 'nome-v' }, bello(v.nome)), el('p', { class: 'aiuto' }, chiE(v.personaggio)))), versus, wave, src,
        el('label', { class: 'spunta' }, (() => { const i = el('input', { type: 'checkbox', checked: st.auto, onchange: () => st.auto = i.checked }); return i })(), _('Riascolta a ogni ritocco', 'Play after every change')),
        el('div', { class: 'test' }, el('b', {}, only ? _('La frase', 'The line') : _('Prova con una frase', 'Test with a line')), only ? null : tone, line, note, rec), bar))];
}

/* ---------- output profiles ---------- */
const FORMATS = () => ({
  opus: ['Opus', _('Il più leggero', 'The lightest'), _('Aperto. Ottimo per la voce già a 24 kb/s. App Android, siti e browser recenti; per dispositivi Apple meno nuovi scegli MP3.', 'Open. Excellent for speech from 24 kb/s. Android apps, sites and recent browsers; for older Apple devices choose MP3.')],
  ogg: ['Ogg Vorbis', _('Per i giochi', 'For games'), _('Aperto. Letto da Unity, Godot, Unreal e dalla maggior parte dei motori.', 'Open. Read by Unity, Godot, Unreal and most engines.')],
  mp3: ['MP3', _('Ovunque', 'Everywhere'), _('Si apre su qualsiasi dispositivo. A parità di qualità pesa più di Opus.', 'Opens on any device. Larger than Opus at the same quality.')],
  flac: ['FLAC', _('Archivio', 'Archive'), _('Aperto e senza perdite: identico all’originale in circa metà spazio.', 'Open and lossless: identical to the original in about half the space.')],
  wav: ['WAV', _('Montaggio', 'Editing'), _('Senza compressione, per i programmi audio e video. Molto pesante.', 'Uncompressed, for audio and video editors. Very large.')],
});
const lossy = o => ['mp3', 'opus', 'ogg'].includes(o.format);
const perMinute = o => lossy(o) ? o.bitrate * 7500 * (o.format === 'ogg' ? .92 : 1.02) : (o.format === 'opus' ? 48000 : o.sample_rate) * o.channels * o.bits / 8 * 60 * (o.format === 'flac' ? .5 : 1);
const weight = b => b >= 1e6 ? num(b / 1e6, 1) + ' MB' : num(b / 1e3, b < 1e4 ? 1 : 0) + ' KB';
const summary = o => FORMATS()[o.format][0] + (lossy(o) ? `, ${o.bitrate} kb/s` : `, ${o.bits} bit`) + (o.format === 'opus' ? '' : `, ${num(o.sample_rate / 1000, o.sample_rate % 1000 ? 1 : 0)} kHz`) + (o.channels === 2 ? ', stereo' : '');
let outDraft = null, outIndex = 0, outVoice = null;
/* The sample as a file, made again after every change: what is weighed is what is heard. `was` is the file before the change. */
const outFile = { key: '', made: null, was: null, turn: 0, wait: 0 };
const outKey = (o, voice) => voice + JSON.stringify({ ...o, name: '', production: undefined });
const kilobytes = b => b < 1e6 ? num(b / 1e3, 1) + ' KB' : num(b / 1e6, 2) + ' MB';

function viewOutput() {
  outDraft ??= structuredClone(T.outputs); outIndex = Math.min(outIndex, outDraft.outputs.length - 1);
  const d = outDraft, o = d.outputs[outIndex], F = FORMATS(), redraw = () => { const y = $('#palco').scrollTop; disegna(); $('#palco').scrollTop = y };
  const list = el('div', { class: 'profiles' }), size = el('div', { class: 'size' }), bar = el('div', { class: 'savebar' });
  const heaviest = 48000 * 2 * 60, room = b => _(`In 10 MB stanno circa ${num(1e7 / b, b < heaviest * .9 ? 0 : 1)} minuti.`, `10 MB hold about ${num(1e7 / b, b < heaviest * .9 ? 0 : 1)} minutes.`);
  const meter = b => el('div', { class: 'meter' }, el('i', { style: `width:${Math.max(1, Math.min(100, b / heaviest * 100))}%` }));
  const guess = () => { const b = perMinute(o); metti(size, el('b', {}, weight(b)), el('span', {}, _('stimati per un minuto di voce', 'estimated for one minute of speech')), meter(b), el('p', { class: 'aiuto' }, room(b))) };
  const show = () => {
    const m = outFile.made, w = outFile.was, b = m.bytes / m.seconds * 60, diff = w && w.voice === m.voice ? m.bytes - w.bytes : null; size.classList.remove('busy');
    metti(size, el('b', {}, kilobytes(m.bytes)), el('span', {}, _(`il file di prova, ${num(m.seconds, 1)} secondi`, `the test file, ${num(m.seconds, 1)} seconds`)),
      diff === null ? null : el('span', { class: 'change' }, Math.abs(diff) < Math.max(60, m.bytes * .002) ? _('Stesso peso di prima: è cambiato solo il suono.', 'Same size as before: only the sound changed.') : diff > 0 ? _(`${kilobytes(diff)} più di prima (${kilobytes(w.bytes)}).`, `${kilobytes(diff)} more than before (${kilobytes(w.bytes)}).`) : _(`${kilobytes(-diff)} meno di prima (${kilobytes(w.bytes)}).`, `${kilobytes(-diff)} less than before (${kilobytes(w.bytes)}).`)),
      meter(b), el('p', { class: 'aiuto' }, _(`Circa ${weight(b)} al minuto. `, `About ${weight(b)} a minute. `) + room(b)));
  };
  /* Changes in a row make one file; if the sample was playing, it starts again with the new settings. */
  const measure = () => {
    const voice = who.value, key = outKey(o, voice); if (outFile.key === key) { if (outFile.made?.key === key) show(); return }
    outFile.key = key; const turn = ++outFile.turn, again = quale === listen; if (again) zitto(); if (outFile.made) show(); else guess(); size.classList.add('busy'); listen.disabled = true; clearTimeout(outFile.wait);
    outFile.replay ||= again; outFile.wait = setTimeout(async () => {
      try {
        const r = await fetch(`/preview/${encodeURIComponent(voice)}?output=${encodeURIComponent(JSON.stringify(o))}`); if (!r.ok) throw Error(await r.text());
        const f = await r.blob(); if (turn !== outFile.turn) return;
        if (outFile.was) URL.revokeObjectURL(outFile.was.url); outFile.was = outFile.made; outFile.made = { key, voice, bytes: f.size, seconds: +r.headers.get('x-seconds'), url: URL.createObjectURL(f) };
        if (!size.isConnected) { outFile.replay = false; return }
        show(); listen.disabled = false; if (outFile.replay) { outFile.replay = false; suona(listen, outFile.made.url) }
      } catch (e) { if (turn !== outFile.turn) return; outFile.key = ''; outFile.replay = false; if (size.isConnected) { guess(); listen.disabled = false; avvisa(e.message) } }
    }, 300);
  };
  const refresh = () => {
    metti(list, d.outputs.map((p, i) => el('button', { type: 'button', 'aria-pressed': String(i === outIndex), onclick: () => { outIndex = i; zitto(); redraw() } }, el('b', {}, p.name || _('Senza nome', 'No name')), el('span', {}, summary(p)), el('small', {}, _('circa ', 'about ') + weight(perMinute(p)) + _(' al minuto', ' a minute') + (p.name === d.default ? _(', predefinito', ', default') : '')))),
      el('button', { type: 'button', class: 'new', onclick: () => { d.outputs.push({ ...structuredClone(o), name: unique(o.name) }); outIndex = d.outputs.length - 1; redraw() } }, _('+ Copia questo profilo', '+ Copy this profile')));
    if (T.voci.length) measure(); else guess();
    const dirty = JSON.stringify(d) !== JSON.stringify(T.outputs);
    metti(bar, el('span', { class: dirty ? null : 'aiuto' }, dirty ? _('Modifiche non salvate', 'Unsaved changes') : _('Profili salvati', 'Profiles saved')), dirty ? el('button', { class: 'bordo', onclick: () => { outDraft = null; redraw() } }, _('Annulla', 'Discard')) : null,
      el('button', { class: 'tasto', disabled: !dirty, onclick: prova(async () => { await api('save_outputs', d); outDraft = null; await carica(); redraw() }) }, _('Salva i profili', 'Save profiles')));
  };
  const unique = n => { let i = 2; while (d.outputs.some(p => p.name === `${n} ${i}`)) i++; return `${n} ${i}` };
  const set = (key, v) => { o[key] = v; refresh() };
  const seconds = v => num(v, 2) + ' s', k = {
    bitrate: { label: _('Bitrate', 'Bitrate'), min: o.format === 'opus' ? 8 : 32, max: o.format === 'opus' ? 128 : 192, step: o.format === 'opus' ? 2 : 8, base: { opus: 32, ogg: 72, mp3: 96 }[o.format], origin: 0, format: v => v + ' kb/s', ends: [_('File piccolo', 'Small file'), _('Suono migliore', 'Better sound')], words: o.format === 'opus' ? [[14, 'Si capisce tutto, suono da telefono.', 'Fully understandable, telephone sound.'], [22, 'Buono per app con molte frasi.', 'Good for apps with many lines.'], [40, 'Voce naturale: il miglior compromesso.', 'Natural voice: the best compromise.'], [128, 'Indistinguibile dall’originale.', 'Indistinguishable from the original.']] : [[48, 'Difetti udibili: meglio Opus, se puoi.', 'Audible artefacts: prefer Opus if you can.'], [72, 'Buono per la voce.', 'Good for speech.'], [112, 'Voce pulita: il miglior compromesso.', 'Clean voice: the best compromise.'], [192, 'Più di quanto serva alla sola voce.', 'More than speech alone needs.']] },
    loudness: { label: _('Volume percepito', 'Loudness'), min: -30, max: -9, step: 1, base: -16, origin: -30, format: v => v + ' LUFS', ends: [_('Piano', 'Quiet'), _('Forte', 'Loud')], words: [[-21, 'Televisione e radio (-23).', 'Television and radio (-23).'], [-18, 'Lascia spazio a musica ed effetti.', 'Leaves room for music and effects.'], [-15, 'Podcast, siti e app (-16).', 'Podcasts, sites and apps (-16).'], [-12, 'Video per i social (-14).', 'Social media videos (-14).'], [-9, 'Molto forte: perde dinamica.', 'Very loud: loses dynamics.']] },
    peak: { label: _('Picco massimo', 'Peak ceiling'), min: -9, max: 0, step: .5, base: -1, origin: -9, format: v => num(Math.min(v, -.1), 1) + ' dB', ends: [_('Prudente', 'Safe'), _('Al limite', 'At the limit')], words: [[-2, 'Margine ampio, chiesto dalle emittenti.', 'Wide margin, as broadcasters ask.'], [-.6, 'Evita distorsioni dopo la compressione.', 'Avoids distortion after compression.'], [0, 'Rischio di distorsione su MP3 e Opus.', 'Risk of distortion with MP3 and Opus.']] },
    silence_before: { label: _('Silenzio prima', 'Silence before'), min: 0, max: 3, step: .05, base: 0, format: seconds, ends: [_('Subito', 'At once'), '3 s'], words: [[0, 'La voce parte subito.', 'The voice starts at once.'], [.3, 'Evita che gli altoparlanti Bluetooth taglino l’inizio.', 'Keeps Bluetooth speakers from cutting the start.'], [3, 'Un’attesa prima di parlare.', 'A wait before speaking.']] },
    silence_after: { label: _('Silenzio dopo', 'Silence after'), min: 0, max: 3, step: .05, base: 0, format: seconds, ends: [_('Niente', 'None'), '3 s'], words: [[0, 'Il file finisce con la voce.', 'The file ends with the voice.'], [3, 'Respiro tra un file e l’altro.', 'Breathing space between files.']] },
    fade_in: { label: _('Entrata graduale', 'Fade in'), min: 0, max: 2, step: .05, base: 0, format: seconds, ends: [_('Netta', 'Sharp'), _('Lenta', 'Slow')], words: [[0, 'Nessuna.', 'None.'], [2, 'Può coprire la prima parola.', 'It can cover the first word.']] },
    fade_out: { label: _('Uscita graduale', 'Fade out'), min: 0, max: 2, step: .05, base: 0, format: seconds, ends: [_('Netta', 'Sharp'), _('Lenta', 'Slow')], words: [[0, 'Nessuna.', 'None.'], [2, 'La voce sfuma alla fine.', 'The voice fades at the end.']] },
  }, put = key => knob(k[key], o[key], x => set(key, x));
  const name = el('input', { value: o.name, maxLength: 40, 'aria-label': _('Nome del profilo', 'Profile name'), oninput: () => { if (d.default === o.name) d.default = name.value; set('name', name.value) } });
  const who = scelta(T.voci.map(v => [v.nome, bello(v.nome)]), T.voci.some(v => v.nome === outVoice) ? outVoice : T.impostazioni.voce || T.voci[0]?.nome, { 'aria-label': _('Voce', 'Voice'), onchange: () => { outVoice = who.value; measure() } });
  const listen = el('button', { class: 'bordo hear', onclick: prova(async () => { if (outFile.made?.key === outKey(o, who.value)) suona(listen, outFile.made.url); else { outFile.replay = true; measure() } }) }, _('Ascolta con queste impostazioni', 'Listen with these settings'));
  listen.punto = () => {};
  refresh();
  const affects = size => el('p', { class: 'aiuto' }, size ? _('Cambia il suono e il peso del file.', 'Changes the sound and the size of the file.') : _('Cambia come suona la voce, quasi mai il peso del file.', 'Changes how the voice sounds, hardly ever the size of the file.'));
  const box = (title, ...body) => el('section', { class: 'foglio shape' }, el('header', {}, el('h2', {}, title)), ...body);
  return [
    testata(_('Tracce di uscita', 'Output tracks'), _('Un profilo dice come diventano file le tue voci. Lo scegli nello Studio e gli agenti lo usano per nome.', 'A profile says how your voices become files. You choose it in the Studio, and agents use it by name.')), list,
    el('div', { class: 'shaping' }, el('div', { class: 'cards' },
      box(_('Formato', 'Format'), affects(true), el('div', { class: 'formats' }, Object.entries(F).map(([id, [n, tag, help]]) => el('button', { type: 'button', 'aria-pressed': String(o.format === id), onclick: () => { if (o.format === id) return; o.format = id; o.bitrate = { opus: 32, ogg: 72, mp3: 96 }[id] ?? o.bitrate; outFile.replay = quale?.isConnected && quale.classList.contains('hear'); zitto(); redraw() } }, el('b', {}, n), el('em', {}, tag), el('span', {}, help))))),
      box(_('Qualità', 'Quality'), affects(true), el('div', { class: 'knobs' }, lossy(o) ? put('bitrate') : field(_('Profondità', 'Bit depth'), segments([[16, '16 bit'], [24, '24 bit']], o.bits, x => set('bits', x), _('Profondità', 'Bit depth')), _('24 bit se poi lavorerai ancora l’audio, 16 bit se è finito.', '24 bit if you will edit the audio again, 16 bit if it is final.')),
        o.format === 'opus' ? check(_('Bitrate variabile', 'Variable bitrate'), _('Spende di più dove serve: meglio lasciarlo acceso. Spento, il peso è prevedibile.', 'Spends more where needed: best left on. Off, the size is predictable.'), o.variable, x => set('variable', x))
          : field(_('Frequenza di campionamento', 'Sample rate'), scelta([[8000, '8 kHz'], [16000, '16 kHz'], [22050, '22.05 kHz'], [24000, '24 kHz'], [32000, '32 kHz'], [44100, '44.1 kHz'], [48000, '48 kHz']], o.sample_rate, { onchange: e => set('sample_rate', +e.target.value) }), _('44.1 o 48 kHz per tutto. 24 kHz basta alla voce, 8 kHz per i centralini.', '44.1 or 48 kHz for everything. 24 kHz is enough for speech, 8 kHz for phone systems.')),
        field(_('Canali', 'Channels'), segments([[1, 'Mono'], [2, 'Stereo']], o.channels, x => set('channels', x), _('Canali', 'Channels')), o.format === 'wav' ? _('Una voce è mono. Lo stereo ripete lo stesso suono e in WAV pesa il doppio: usalo solo dove è richiesto.', 'A voice is mono. Stereo repeats the same sound and doubles the size of a WAV: use it only where it is required.') : _('Una voce è mono: lo stereo ripete lo stesso suono, e serve solo dove è richiesto. Qui non pesa di più, perché il bitrate è il totale dei due canali e il secondo, identico, si salva quasi gratis.', 'A voice is mono: stereo repeats the same sound, and is only for where it is required. Here it is not heavier, because the bitrate is the total of both channels, and the second one, identical, is stored almost for free.')))),
      box(_('Velocità di produzione', 'Production speed'), el('p', { class: 'aiuto' }, _('Quanto lavoro mettere in ogni registrazione. Non cambia il peso del file: cambiano il tempo che ci vuole e come suona.', 'How much work to put into each recording. The size of the file stays the same: what changes is the time it takes and how it sounds.')), productionPanel(o, () => who.value, refresh)),
      box(_('Livello', 'Level'), affects(false), el('div', { class: 'knobs' }, put('loudness'), put('peak'))),
      box(_('Inizio e fine', 'Start and end'), el('p', { class: 'aiuto' }, _('I silenzi allungano il file e lo rendono un po’ più pesante. Entrata e uscita graduali cambiano solo il suono.', 'Silences make the file longer and a little heavier. Fades only change the sound.')), el('div', { class: 'knobs' }, put('silence_before'), put('silence_after'), put('fade_in'), put('fade_out')))),
      el('aside', { class: 'foglio listen' }, field(_('Nome del profilo', 'Profile name'), name), size, T.voci.length ? el('div', { class: 'test' }, el('label', { class: 'campo' }, el('b', {}, _('Voce di prova', 'Test voice')), who), listen) : null,
        el('div', { class: 'fila' }, o.name === d.default ? el('p', { class: 'aiuto' }, _('Questo è il profilo predefinito.', 'This is the default profile.')) : el('button', { class: 'bordo', onclick: () => { d.default = o.name; redraw() } }, _('Usa come predefinito', 'Make default')),
          d.outputs.length > 1 ? el('button', { class: 'piano', onclick: () => { d.outputs.splice(outIndex, 1); if (!d.outputs.some(p => p.name === d.default)) d.default = d.outputs[0].name; outIndex = 0; redraw() } }, _('Elimina', 'Delete')) : null), bar))];
}

/* Studio: choose a profile, then the whole script or one file per line. */
function exportRow() {
  const names = T.outputs.outputs.map(o => o.name), now = names.includes(P.output) ? P.output : T.outputs.default;
  const pick = scelta(T.outputs.outputs.map(o => [o.name, `${o.name} (${FORMATS()[o.format][0]})`]), now, { class: 'breve', 'aria-label': _('Profilo di uscita', 'Output profile'), onchange: () => { P.output = pick.value; salva() } });
  const get = (text, extra) => { const b = el('button', { class: 'bordo', disabled: !P.righe.some(r => r.scelto), onclick: prova(async () => { b.disabled = true; try { await invia(); await saveFile(`/export/${encodeURIComponent(nomeP)}?output=${encodeURIComponent(pick.value)}${extra}`) } finally { b.disabled = false } }) }, text); return b };
  return [pick, get(_('Scarica l’audio', 'Download audio'), ''), get(_('Un file per battuta', 'One file per line'), '&split=1')];
}
