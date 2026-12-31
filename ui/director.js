/* The director's desk: how a voice does one tone. The user says what to change in words an actor would understand, records some takes, keeps the
   best one or starts again from it. The words are those that moved the real VoxCPM2 the most in the trial of .github/scripts/tones.py. Every control here changes the next recording; what only touches the sound is apart, at the end. */
const DIALS = () => ({
  energy: { label: _('Energia', 'Energy'), ends: [_('Calma', 'Calm'), _('Energica', 'Energetic')], says: [['calm, relaxed and quiet, speaking slowly', _('molto calma', 'very calm')], ['very calm and low energy', _('più calma', 'calmer')], null, ['very energetic and driven', _('più energica', 'more energetic')], ['extremely excited, shouting with enthusiasm', _('molto energica', 'very energetic')]] },
  pace: { label: _('Ritmo', 'Pace'), ends: [_('Lento', 'Slow'), _('Veloce', 'Fast')], says: [['very slow pace with long pauses', _('molto lenta, con pause lunghe', 'very slow, with long pauses')], ['speaking slowly', _('più lenta', 'slower')], null, ['faster pace', _('più veloce', 'faster')], ['very fast pace', _('molto veloce', 'very fast')]] },
  acting: { label: _('Interpretazione', 'Acting'), ends: [_('Naturale', 'Natural'), _('Teatrale', 'Theatrical')], says: [['mumbling casually, without acting', _('appena accennata, spontanea', 'understated, spontaneous')], ['natural delivery', _('più naturale', 'more natural')], null, ['more expressive', _('più espressiva', 'more expressive')], ['theatrical and dramatic', _('molto teatrale', 'very theatrical')]] },
  warmth: { label: _('Calore umano', 'Warmth'), ends: [_('Distaccata', 'Detached'), _('Affettuosa', 'Affectionate')], says: [['cold and distant', _('fredda e distante', 'cold and distant')], ['more detached', _('più distaccata', 'more detached')], null, ['smiling, friendly and cheerful', _('più calda, con un sorriso', 'warmer, with a smile')], ['very warm and affectionate', _('molto affettuosa', 'very affectionate')]] },
  force: { label: _('Forza della voce', 'Strength of the voice'), ends: [_('Sussurro', 'Whisper'), _('A gran voce', 'Loud')], says: [['whispering', _('sussurrata', 'whispered')], ['soft and quiet voice', _('a bassa voce', 'in a low voice')], null, ['speaking loudly and clearly', _('a voce piena', 'in a full voice')], ['shouting loudly to a crowd', _('a gran voce', 'loud')]] },
  melody: { label: _('Intonazione', 'Intonation'), ends: [_('Piatta', 'Flat'), _('Cantilenante', 'Singsong')], says: [['monotone', _('monotona', 'monotone')], ['even intonation', _('più uniforme', 'more even')], null, ['varied pitch', _('più mossa', 'more varied')], ['singsong with a very wide pitch range', _('molto mossa, quasi cantata', 'very varied, almost sung')]] },
});
/* Notes a director gives in a word. They move the controls, so that everyone sees what they mean. */
const NOTES = () => [[_('Più naturale', 'More natural'), { acting: -1, melody: -1 }], [_('Più dolce', 'Sweeter'), { energy: -1, warmth: 1, force: -1 }], [_('Più vivace', 'Livelier'), { energy: 1, pace: 1, melody: 1 }], [_('Più grintosa', 'Bolder'), { energy: 2, force: 1, warmth: -1 }],
  [_('Più teatrale', 'More theatrical'), { acting: 2, melody: 1 }], [_('Più intima', 'More intimate'), { force: -1, pace: -1, warmth: 1 }], [_('Più autorevole', 'More commanding'), { pace: -1, force: 1, melody: -1 }]];
const QUALITY = () => [[10, _('Rapida', 'Quick')], [18, _('Buona', 'Good')], [32, _('Massima', 'Best')]];

/* Words of the controls up to version 1.7.0, still saved with some tones. */
const FORMER = { calmer: ['energy', -1], 'more energetic': ['energy', 1], 'slower pace': ['pace', -1], 'understated and spontaneous': ['acting', -2], 'warmer and smiling': ['warmth', 1], 'in a low voice': ['force', -1], 'full and clear voice': ['force', 1], 'loud projected voice': ['force', 2] };
/* The direction saved with a tone, back into controls and free words. */
function readNotes(direction) {
  const dials = {}, known = [...Object.entries(DIALS()).flatMap(([k, d]) => d.says.flatMap((s, i) => s ? [[s[0], k, i - 2]] : [])), ...Object.entries(FORMER).map(([s, x]) => [s, ...x])].sort((a, b) => b[0].length - a[0].length);
  let left = `, ${splitDirections(direction).join(', ')}, `; // some words of the controls hold commas: whole ones first
  for (const [s, k, n] of known) { const at = left.toLowerCase().indexOf(`, ${s}, `); if (at >= 0 && !(k in dials)) { dials[k] = n; left = left.slice(0, at) + left.slice(at + s.length + 2) } }
  return { dials, words: splitDirections(left).join(', ') };
}
/* These three come out only when the model follows the directions more closely. */
const push = dials => Math.abs(dials.energy) === 2 || dials.melody === -2 || dials.force === 2 ? 1 : 0;
const notesText = (dials, words) => [...Object.entries(DIALS()).map(([k, d]) => dials[k] ? d.says[dials[k] + 2][1] : null), ...splitDirections(words).map(w => !EN && /^as if /i.test(w) && directionName(w) !== w ? 'come se ' + directionName(w) : directionName(w))].filter(Boolean).join(', ');
const SOUND = Object.keys(NEUTRAL).filter(k => !ACTING.includes(k)), desks = {};

/* The user says the line as it should sound. The recording stays in this page: the program measures it and forgets it. */
let ownVoice = null;
function showHow(v, d, { line, language, changed }) {
  const box = el('div', { class: 'showhow' }), mic = !!navigator.mediaDevices?.getUserMedia, file = el('input', { type: 'file', accept: 'audio/*,video/*', hidden: true });
  const learn = async blob => {
    const text = line.value.trim(); if (!text) { line.focus(); throw Error(_('Prima scrivi la battuta da leggere.', 'First write the line to read.')) }
    const x = await readRecording(blob, .6); if (x.length > 48000 * 30) throw Error(_('La registrazione è troppo lunga: basta la battuta, al massimo 30 secondi.', 'The recording is too long: the line is enough, 30 seconds at most.'));
    const wav = pcmWav(x, 48000), r = await fetch('/perform?' + new URLSearchParams({ voce: v.nome, testo: text, lingua: language }), { method: 'POST', body: wav }), j = await r.json(); if (!r.ok) throw Error(j.errore);
    if (d.mine) URL.revokeObjectURL(d.mine.url); d.mine = { id: Math.random(), text, performance: j.performance, shape: j.shape, dials: j.dials, url: URL.createObjectURL(wav), speed: null }; d.text = text; d.dials = { ...d.dials, ...j.dials }; d.near = false; d.count = Math.max(4, d.count); changed();
  };
  file.onchange = prova(async () => { const f = file.files[0]; file.value = ''; if (f) await learn(f) });
  const rec = el('button', { type: 'button', class: 'bordo', hidden: !mic, onclick: prova(async () => {
    if (ownVoice) return void ownVoice.stop(); if (!line.value.trim()) { line.focus(); throw Error(_('Prima scrivi la battuta da leggere.', 'First write the line to read.')) } zitto(); let m;
    try { m = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: false, noiseSuppression: true, autoGainControl: false } }) } catch { throw Error(_('Microfono non disponibile. Consenti l’accesso e controlla le impostazioni di privacy del sistema.', 'Microphone not available. Allow access and check your system’s privacy settings.')) }
    const parts = [], from = Date.now(), r = ownVoice = new MediaRecorder(m), tick = setInterval(() => { const s = (Date.now() - from) / 1000; rec.textContent = _(`Ferma (${Math.floor(s)} s)`, `Stop (${Math.floor(s)} s)`); if (s > 29 || !box.isConnected) r.state !== 'inactive' && r.stop() }, 200);
    rec.textContent = _('Ferma (0 s)', 'Stop (0 s)'); rec.classList.add('live'); r.ondataavailable = e => parts.push(e.data);
    r.onstop = prova(async () => { clearInterval(tick); m.getTracks().forEach(t => t.stop()); ownVoice = null; rec.classList.remove('live'); label(); if (box.isConnected) await learn(new Blob(parts, { type: r.mimeType })) }); r.start();
  }) }), label = () => rec.textContent = d.mine ? _('Registrala di nuovo', 'Record it again') : _('Registra come la diresti tu', 'Record how you would say it'); label();
  const heard = d.mine && notesText(d.mine.dials, ''), other = d.mine && d.mine.text !== line.value.trim();
  box.append(el('b', {}, _('Fammi sentire come', 'Show me how')), ...(d.mine ? [el('div', { class: 'player' }, tratto(d.mine.shape, { w: 400, h: 48, suona: () => d.mine.url, etichetta: _('Ascolta la tua registrazione', 'Listen to your recording') })),
    el('p', {}, heard ? [_('Rispetto a come parla di solito questa voce, la vuoi: ', 'Compared with how this voice usually speaks, you want it: '), el('b', {}, heard), _('. Ho regolato i comandi qui sotto.', '. The controls below are set.')] : _('Il tuo modo di dirla è vicino a quello della voce: i comandi restano come sono.', 'Your way of saying it is close to that of the voice: the controls stay as they are.')),
    el('p', { class: 'aiuto' }, other ? _('Hai cambiato la battuta: per il confronto serve la stessa frase, quindi registrala di nuovo.', 'You changed the line: the comparison needs the same words, so record it again.') : d.mine.speed ? _(`Ho portato la velocità a ${num(d.mine.speed, 2)}×, per avvicinarla al tuo ritmo. Vale per tutto il tono e la trovi nei ritocchi al suono.`, `The speed is now ${num(d.mine.speed, 2)}×, to get closer to your pace. It holds for the whole tone, and you find it in the touches to the sound.`) : _('Le riprese arriveranno ordinate dalla più vicina alla tua.', 'The takes will be sorted from the closest to yours.'))]
    : [el('p', { class: 'aiuto' }, _('Leggi la battuta come vorresti sentirla. Misuro ritmo, pause e intonazione, regolo i comandi e ti dico quale ripresa ti somiglia di più. La tua voce non viene copiata né conservata.', 'Read the line as you would like to hear it. Pace, pauses and intonation are measured, the controls are set, and you are told which take is the closest. Your voice is neither copied nor kept.'))]),
    el('div', { class: 'fila' }, rec, el('button', { type: 'button', class: mic ? 'piano' : 'bordo', onclick: () => file.click() }, _('Usa un file', 'Use a file')), file, d.mine ? el('button', { type: 'button', class: 'piano', onclick: () => { zitto(); URL.revokeObjectURL(d.mine.url); if (d.mine.speed) d.sound.speed = (v.tones?.[toneKey] || v.tuning).speed ?? 1; for (const k of Object.keys(d.mine.dials)) if (d.dials[k] === d.mine.dials[k]) d.dials[k] = 0; d.mine = null; changed() } }, _('Togli', 'Remove')) : null));
  return box;
}

function viewDirector() {
  const v = T.voci.find(x => x.nome === arg), tone = toneKey; if (!v || !tone) { vista = 'voci'; return vVoci() }
  const language = linguaP[v.nome] || v.lingua, key = `${v.nome}/${language}/${tone}`, own = v.tones?.[tone], saved = { ...NEUTRAL, ...(own || v.tuning) };
  const [nowId, now] = Object.entries(v.provini || {}).find(([, p]) => p.tono === tone && p.lingua === language) || [];
  const first = () => { const n = readNotes(saved.direction); return { ...n, base: 'now', near: false, count: 2, steps: saved.steps, adherence: Math.max(1, saved.adherence - push(n.dials)), faithful: saved.faithful, sound: Object.fromEntries(SOUND.map(k => [k, saved[k]])), text: testiP[key] ?? now?.testo ?? esempi(language, tone)[0], takes: [], waiting: [] } };
  const d = desks[key] ??= first(), here = () => vista === 'tone' && arg === v.nome && toneKey === tone, follows = !T.modello || T.modello.can.direction;
  const base = d.takes.find(x => x.id === d.base); if (!base) d.base = 'now';
  const direction = () => [...Object.entries(DIALS()).map(([k, x]) => d.dials[k] ? x.says[d.dials[k] + 2][0] : null), ...splitDirections(d.words)].filter(Boolean).join(', ').slice(0, 200);
  const tuning = () => ({ ...NEUTRAL, ...d.sound, direction: direction(), adherence: Math.round(Math.max(1, Math.min(5, d.adherence + push(d.dials))) * 10) / 10, steps: d.steps, faithful: d.faithful, seed: null });
  const heard = t => ({ ...t, ...d.sound }), listenTo = (source, t) => `/preview/${encodeURIComponent(v.nome)}?source=${source}&tuning=${encodeURIComponent(JSON.stringify(heard(t)))}`;
  const player = (shape, source, t, name) => { const w = tratto(shape, { w: 400, h: 56, suona: () => listenTo(source, t), etichetta: name }); return el('div', { class: 'player' }, el('button', { class: 'play', 'aria-label': name, title: name, onclick: () => au.paused || quale !== w ? w.click() : zitto() }, icon('play'), icon('stop')), w) };

  /* ---------- what to say to the actor ---------- */
  const said = el('p', { class: 'said', role: 'status' }), notes = el('div', { class: 'toni notes', role: 'group', 'aria-label': _('Note veloci', 'Quick notes') }), dials = el('div', { class: 'knobs' }), record = el('button', { class: 'tasto', disabled: !!d.waiting.length });
  const tell = () => {
    const t = notesText(d.dials, d.words), n = d.count;
    said.replaceChildren(t ? _('Al doppiatore dirai: ', 'You will tell the actor: ') : _('Nessuna nota: rifarà il tono «', 'No notes: the tone “'), t ? el('b', {}, t) : '', t ? '.' : nomeTono(tone).toLowerCase() + _('» come lo sente, ogni volta in modo un po’ diverso.', '” is read again as it comes, a little different every time.'));
    record.replaceChildren(d.waiting.length ? (d.waiting.length > 1 ? _(`Registro, restano ${d.waiting.length} riprese…`, `Recording, ${d.waiting.length} takes left…`) : _('Registro…', 'Recording…')) : n > 1 ? _(`Registra ${n} riprese così`, `Record ${n} takes like this`) : _('Registra una ripresa così', 'Record one take like this'));
    d.waiting.length ? record.setAttribute('aria-busy', 'true') : record.removeAttribute('aria-busy');
    notes.replaceChildren(...NOTES().map(([name, set]) => { const on = Object.keys(DIALS()).every(k => (d.dials[k] || 0) === (set[k] || 0)); return el('button', { type: 'button', 'aria-pressed': String(on), onclick: () => { d.dials = on ? {} : { ...set }; draw(); tell() } }, name) }));
  };
  const draw = () => dials.replaceChildren(...Object.entries(DIALS()).map(([k, x]) => knob({ label: x.label, min: -2, max: 2, step: 1, base: 0, ends: x.ends, format: () => '', words: x.says.map((s, i) => [i - 2, s ? s[1][0].toUpperCase() + s[1].slice(1) : _('Come il tono', 'As the tone'), s ? s[1][0].toUpperCase() + s[1].slice(1) : 'As the tone']) }, d.dials[k] || 0, n => { d.dials[k] = n; tell() })));
  const words = directionField(d.words, x => { d.words = x; tell() });
  const line = el('textarea', { rows: 2, class: 'dire', value: d.text, lang: language, 'aria-label': _('La battuta', 'The line'), oninput: () => { d.text = testiP[key] = line.value; alza(line) } });
  const near = el('input', { type: 'checkbox', checked: d.near, onchange: () => d.near = near.checked });
  record.onclick = prova(async () => {
    if (!line.value.trim()) line.value = d.text = esempi(language, tone)[0];
    const t = tuning(), text = line.value, label = notesText(d.dials, d.words), set = { dials: { ...d.dials }, words: d.words, adherence: d.adherence }, follow = d.near ? (d.takes.some(x => x.id === d.base) ? d.base : now ? 'tone' : '') : '', jobs = [];
    for (let i = 0; i < d.count; i++) jobs.push((await api('prova', { voce: v.nome, testo: text, tono: tone, indicazione: '', lingua: language, tuning: t, follow })).id);
    d.waiting = [...jobs]; if (here()) disegna();
    try {
      for (const id of jobs) for (;;) {
        await guarda(); const x = await api('esito_prova', { id });
        if (x) { const take = { id, label, text, tuning: t, set, near: !!follow, segno: x.segno, n: d.last = (d.last || 0) + 1 }; await compare(take); d.takes.unshift(take); d.takes.length = Math.min(12, d.takes.length); d.waiting = d.waiting.filter(i => i !== id); if (here()) disegna(); break }
        if (!S.titolo && !S.coda) throw Error(S.errore || _('Registrazione interrotta.', 'Recording stopped.'));
        await new Promise(f => setTimeout(f, 350));
      }
      sameSpeed(); if (here()) disegna();
    } finally { if (d.waiting.length) { d.waiting = []; if (here()) disegna() } }
  });
  draw(); tell();

  /* ---------- the user shows how ---------- */
  const mine = showHow(v, d, { line, language, changed: () => { if (here()) disegna() } });
  const compare = async x => { if (!d.mine || d.mine.text !== x.text) return; const r = await api('compare_take', { id: x.id, text: x.text, mine: d.mine.performance }).catch(() => null); if (r) Object.assign(x, { like: r.distance, speed: r.speed, to: d.mine.id }) };
  /* The nearest take gets the same speed as the recording: it is a touch to the sound, so it is saved with the tone and holds for every line. */
  const sameSpeed = () => { const best = ranked()[0]; if (!best || best.to !== d.mine?.id) return; const s = Math.round(Math.max(.8, Math.min(1.25, best.speed)) * 20) / 20; d.mine.speed = Math.abs(best.speed - 1) > .07 ? s : null; d.sound.speed = d.mine.speed || saved.speed };
  const likes = x => d.mine && x.to === d.mine.id, ranked = () => d.mine ? [...d.takes].sort((a, b) => likes(b) - likes(a) || (likes(a) ? a.like - b.like : 0)) : d.takes;
  const likeness = x => !likes(x) ? null : el('em', { class: x.like < .85 ? 'near' : '' }, x === ranked()[0] ? _('La più vicina alla tua', 'The closest to yours') : '', x === ranked()[0] ? ': ' : '', x.like < .85 ? _('molto simile', 'very similar') : x.like < 1.25 ? _('abbastanza simile', 'fairly similar') : _('diversa', 'different'));

  /* ---------- the takes ---------- */
  const keep = x => prova(async () => { zitto(); await api('keep_take', { voce: v.nome, tono: tone, lingua: language, testo: x.text, id: x.id, tuning: heard(x.tuning) }); testiP[key] = x.text; delete desks[key]; await carica(); vai('voce', v.nome) });
  const from = x => () => { d.base = x.id; d.near = true; Object.assign(d, { dials: { ...x.set.dials }, words: x.set.words, adherence: x.set.adherence, text: x.text }); disegna(); $('.desk h2')?.scrollIntoView({ block: 'center', behavior: 'smooth' }) };
  const takes = el('section', { class: 'foglio reel' }, el('h2', {}, _('Le riprese', 'The takes')),
    ...d.waiting.map((id, i) => el('div', { class: 'shot' }, tratto(onda, { fermo: 1, w: 400, h: 56, punto: 0 }), el('p', { class: 'aiuto' }, i ? _('In attesa', 'Waiting') : _('Il doppiatore sta recitando…', 'The actor is performing…')))),
    ...ranked().map(x => el('div', { class: 'shot' + (x.id === d.base ? ' chosen' : '') }, el('div', { class: 'slate' }, el('b', {}, _('Ripresa ', 'Take ') + x.n), el('span', {}, x.label || _('senza note', 'no notes'), x.near ? _(', vicina a quella di partenza', ', close to where it started') : ''), likeness(x)),
      player(x.segno, x.id, x.tuning, _('Ascolta la ripresa ', 'Listen to take ') + x.n),
      el('div', { class: 'fila' }, withIcon('star', 'tasto', _('Tieni questa', 'Keep this one'), keep(x)), el('button', { class: 'bordo', disabled: x.id === d.base, onclick: from(x) }, x.id === d.base ? _('Stai partendo da qui', 'Starting from here') : _('Riparti da questa', 'Start from this')), el('button', { class: 'bin', 'aria-label': _('Scarta la ripresa ', 'Discard take ') + x.n, title: _('Scarta', 'Discard'), onclick: () => { zitto(); d.takes = d.takes.filter(y => y !== x); disegna() } }, icon('bin'))))),
    !d.takes.length && !d.waiting.length ? el('p', { class: 'aiuto' }, _('Qui arrivano le riprese che registri. Ascoltale, tieni la migliore, oppure riparti da una per avvicinarti a quella che hai in mente.', 'The takes you record arrive here. Listen, keep the best one, or start again from one to get closer to what you have in mind.')) : null,
    now ? el('div', { class: 'shot today' }, el('div', { class: 'slate' }, el('b', {}, _('In uso ora', 'In use now')), el('span', {}, notesText(readNotes(saved.direction).dials, readNotes(saved.direction).words) || _('senza note', 'no notes'))), player(now.segno, 'p_' + nowId, saved, _('Ascolta quella in uso', 'Listen to the one in use')), d.base !== 'now' ? el('button', { class: 'bordo', onclick: () => { const f = first(); Object.assign(d, { base: 'now', near: false, dials: f.dials, words: f.words, adherence: f.adherence }); disegna() } }, _('Riparti da questa', 'Start from this')) : null) : null);

  /* ---------- the sound, after the recording ---------- */
  const k = KNOBS(), touched = () => SOUND.some(x => d.sound[x] !== saved[x]), bar = el('div', { class: 'savebar' }); let wait;
  const refresh = () => metti(bar, el('span', { class: 'aiuto' }, touched() ? _('Valgono per tutte le riprese qui accanto, e si salvano con quella che tieni.', 'They apply to all the takes here, and are saved with the one you keep.') : _('Nessun ritocco: il suono è quello della voce.', 'No touches: the sound is that of the voice.')),
    touched() ? el('button', { class: 'bordo', onclick: () => { SOUND.forEach(x => d.sound[x] = saved[x]); disegna(); $('.finish').open = true } }, _('Annulla', 'Undo')) : null, touched() && now ? el('button', { class: 'bordo', onclick: prova(async () => { await api('set_tone_tuning', { voce: v.nome, tono: tone, tuning: { ...saved, ...d.sound } }); await carica(); disegna() }) }, _('Applica a quella in uso', 'Apply to the one in use')) : null);
  const put = x => knob(k[x], d.sound[x], (n, done) => { d.sound[x] = n; refresh(); if (done) { clearTimeout(wait); wait = setTimeout(() => { const w = $('.shot.chosen .tratto') || $('.shot .player .tratto'); if (w) { if (quale === w) zitto(); w.click() } }, 150) } });
  const group = (title, ...x) => el('div', {}, el('h3', {}, title), el('div', { class: 'knobs' }, x.map(put))), sound = el('details', { class: 'foglio finish', open: touched() || !!d.open, ontoggle: e => d.open = e.currentTarget.open }, el('summary', {}, el('b', {}, _('Ritocchi al suono', 'Touches to the sound')), el('span', { class: 'aiuto' }, _('Come il fonico dopo la ripresa: più grave, più vicina, con l’eco. Si sentono subito, senza registrare di nuovo.', 'Like the sound engineer after the take: deeper, closer, with echo. Heard at once, without recording again.'))),
    group(_('Timbro', 'Timbre'), 'pitch', 'warmth', 'presence', 'brightness'), group(_('Velocità e volume', 'Speed and level'), 'speed', 'pauses', 'evenness', 'volume'), group(_('Luogo', 'Place'), 'room', 'room_size', 'radio'), bar);
  refresh();

  const start = base ? _('Parti dalla ripresa ', 'You start from take ') + base.n + '.' : now ? _('Parti dal tono in uso ora.', 'You start from the tone in use now.') : _('Questo tono non è ancora stato registrato.', 'This tone has not been recorded yet.');
  return [el('button', { class: 'piano', style: 'justify-self:start;margin:0 0 -1rem -.5rem', onclick: () => vai('voce', v.nome) }, '‹ ' + bello(v.nome)),
    testata(_('Dirigi il tono: ', 'Direct the tone: ') + nomeTono(tone), _('Sei tu il regista. Di’ che cosa deve cambiare, registra qualche ripresa e tieni quella giusta: farà da modello per tutto ciò che la voce dirà in questo tono.', 'You are the director. Say what should change, record some takes and keep the right one: it becomes the model for whatever the voice says in this tone.')), toneNotice(),
    el('div', { class: 'desk', style: `--v:${inchiostro(v.nome)}` },
      el('section', { class: 'foglio console' }, el('div', { class: 'who' }, figura(v.personaggio), el('div', {}, el('h2', {}, _('Che cosa deve cambiare?', 'What should change?')), el('p', { class: 'aiuto' }, start))),
        el('label', { class: 'campo' }, el('b', {}, _('La battuta', 'The line')), line), wordHints(line, () => language),
        mine, follows ? el('div', { class: 'campo' }, el('b', {}, _('Note veloci', 'Quick notes')), notes) : null, follows ? dials : null, follows ? el('p', { class: 'aiuto' }, _('Ritmo, energia e voce bassa si sentono bene. Calore, intonazione mossa e voce forte cambiano poco: registra più riprese e riparti dalla più vicina a quella che vuoi.', 'Pace, energy and a low voice come out well. Warmth, a varied intonation and a loud voice change little: record more takes and start again from the closest one.')) : null,
        follows ? el('div', { class: 'campo' }, el('b', {}, _('Con parole tue', 'In your own words')), words, el('p', { class: 'aiuto' }, _('Stati d’animo, modi di fare, situazioni: «come se raccontasse un segreto». Se scrivi tu, in inglese funziona meglio.', 'Moods, manners, situations: “as if telling a secret”. If you type your own, English works best.'))) : null,
        now || base ? el('label', { class: 'spunta near' }, near, el('span', {}, el('b', {}, _('Resta vicina alla ripresa di partenza', 'Stay close to the starting take')), el('small', {}, _('Accesa, ne imita il modo di parlare e cambia poco. Spenta, segue solo le tue note.', 'On, it follows the way that take speaks and changes little. Off, it follows only your notes.')))) : null,
        el('div', { class: 'shoot' }, el('div', { class: 'campo' }, el('b', {}, _('Quante riprese', 'How many takes')), segments([1, 2, 3, 4, 6].map(n => [n, String(n)]), d.count, n => { d.count = n; tell() }, _('Quante riprese', 'How many takes'))), el('div', { class: 'campo' }, el('b', {}, _('Pulizia', 'Polish')), segments(QUALITY(), QUALITY().map(q => q[0]).reduce((a, b) => Math.abs(b - d.steps) < Math.abs(a - d.steps) ? b : a), n => d.steps = n, _('Pulizia', 'Polish')))),
        said, record),
      el('div', { class: 'reels' }, takes, sound))];
}
