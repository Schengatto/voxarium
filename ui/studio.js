/* The Studio: the list of projects, the page to create or change one, and its script.
   Plain script: it uses the helpers of index.html, which also keeps the open project in P and nomeP. */
const voiceOf = n => T.voci.find(v => v.nome === n);
const castOf = p => [...new Set([...(p.cast || []), ...p.righe.map(r => r.voce)])].filter(voiceOf);
const titleOf = () => P.title || bello(nomeP);
const linesText = n => n === 1 ? _('1 battuta', '1 line') : _(`${n} battute`, `${n} lines`);

const openProject = name => prova(async () => { await invia(); if (name !== nomeP || !P) { P = await api('progetto', { nome: name }); nomeP = name; ricorda.set('progetto', name); draft = null } editing = null; vai('studio', name) })();
/* The list is read again every time, because the project just closed has changed. */
const refreshProjects = async () => { await catena.catch(() => {}); const old = JSON.stringify(T.projects); T = await api('tutto'); if (JSON.stringify(T.projects) !== old && vista === 'studio' && !arg) disegna() };

function vStudio() {
  if (!T.voci.length) return [testata('Studio'), el('div', { class: 'foglio empty' }, el('h2', {}, _('Prima serve una voce', 'You need a voice first')), el('p', { class: 'aiuto' }, _('Nello Studio scrivi le battute e le fai recitare alle voci che hai creato.', 'In the Studio you write lines and have your voices act them out.')), el('button', { class: 'tasto', onclick: () => vai('inventa') }, _('Inventa una voce', 'Invent a voice')))];
  if (arg === '+new') return projectForm();
  if (arg === '+edit' && P) return projectForm(P);
  if (arg && P && arg === nomeP) return projectPage();
  arg = null; queueMicrotask(() => prova(refreshProjects)());
  const create = () => { form = null; vai('studio', '+new') };
  if (!T.projects.length) return [testata('Studio', _('Scrivi un copione, scegli chi lo recita e ascoltalo.', 'Write a script, choose who acts it, and listen.')), el('div', { class: 'foglio empty' }, el('h2', {}, _('Crea il tuo primo progetto', 'Create your first project')), el('p', {}, _('Gli dai un titolo e scegli le voci. Poi aggiungi le battute una alla volta: chi parla, con che tono, che cosa dice.', 'Give it a title and choose the voices. Then add the lines one at a time: who speaks, in what tone, what they say.')), el('button', { class: 'tasto', onclick: create }, _('Nuovo progetto', 'New project')))];
  return [testata('Studio', _('I tuoi progetti.', 'Your projects.'), el('button', { class: 'tasto', onclick: create }, _('Nuovo progetto', 'New project'))),
    el('div', { class: 'projects' }, [...T.projects].sort((a, b) => b.changed - a.changed).map(p => el('button', { class: 'project', onclick: () => openProject(p.name) },
      el('span', { class: 'troupe' }, p.cast.filter(voiceOf).slice(0, 5).map(n => figura(voiceOf(n).personaggio)), p.cast.length > 5 ? el('span', { class: 'aiuto' }, '+' + (p.cast.length - 5)) : null),
      el('b', {}, p.title), p.description ? el('span', { class: 'about' }, p.description) : null,
      el('span', { class: 'aiuto' }, !p.lines ? _('Copione vuoto', 'Empty script') : linesText(p.lines) + (p.recorded === p.lines ? _(', tutte registrate', ', all recorded') : _(`, ${p.lines - p.recorded} da registrare`, `, ${p.lines - p.recorded} to record`))))))];
}

/* Title, description and voices: the same page creates a project and changes it later. */
let form = null;
function projectForm(p) {
  const key = p ? nomeP : '';
  if (form?.key !== key) form = { key, title: p ? titleOf() : '', description: p?.description || '', cast: new Set(p ? castOf(p) : T.voci.length === 1 ? [T.voci[0].nome] : []) };
  const f = form, used = new Set(p ? p.righe.map(r => r.voce) : []);
  const title = el('input', { value: f.title, maxLength: 100, required: true, placeholder: _('Per esempio: La favola del mulino', 'For example: The mill tale'), oninput: () => f.title = title.value });
  const about = el('textarea', { rows: 3, maxLength: 1000, value: f.description, placeholder: _('Per esempio: audiolibro per bambini, cinque minuti, tono sereno.', 'For example: an audiobook for children, five minutes, calm mood.'), oninput: () => f.description = about.value });
  const count = el('p', { class: 'aiuto', role: 'status' }), say = () => count.textContent = f.cast.size ? (f.cast.size === 1 ? _('1 voce scelta', '1 voice chosen') : _(`${f.cast.size} voci scelte`, `${f.cast.size} voices chosen`)) : _('Tocca le voci che ti servono. Potrai cambiarle quando vuoi.', 'Tap the voices you need. You can change them whenever you like.');
  const cards = T.voci.map(v => { const locked = used.has(v.nome), b = el('button', { type: 'button', class: 'actor', style: `--v:${inchiostro(v.nome)}`, 'aria-pressed': String(f.cast.has(v.nome)), title: locked ? _('Ha già delle battute nel copione', 'It already has lines in the script') : null, onclick: () => { if (locked) return; f.cast.has(v.nome) ? f.cast.delete(v.nome) : f.cast.add(v.nome); b.setAttribute('aria-pressed', String(f.cast.has(v.nome))); say() } }, figura(v.personaggio), el('b', {}, bello(v.nome)), el('small', {}, locked ? _('Già nel copione', 'In the script') : nomeLingua(v.lingua))); return el('div', { class: 'actorbox' }, b, playButton(_('Ascolta', 'Listen'), _('Ascolta la voce ', 'Listen to the voice ') + bello(v.nome), async () => `/voce/${v.nome}/riferimento`)) });
  say();
  const save = prova(async () => {
    if (!f.title.trim()) { title.focus(); throw Error(_('Dai un titolo al progetto.', 'Give the project a title.')) }
    if (!f.cast.size) throw Error(_('Scegli almeno una voce.', 'Choose at least one voice.'));
    if (p) { P.title = f.title.trim(); P.description = f.description.trim(); P.cast = [...f.cast]; sporco = true; await invia(); form = null; if (draft && !P.cast.includes(draft.voce)) draft = null; vai('studio', nomeP) }
    else { const r = await api('crea_progetto', { title: f.title, description: f.description, cast: [...f.cast] }); form = null; await openProject(r.nome) }
  });
  return [el('button', { class: 'piano back', onclick: () => { form = null; vai('studio', p ? nomeP : null) } }, p ? _('‹ Torna al copione', '‹ Back to the script') : _('‹ Tutti i progetti', '‹ All projects')),
    testata(p ? _('Modifica progetto', 'Edit project') : _('Nuovo progetto', 'New project')),
    el('form', { class: 'projectform', onsubmit: e => { e.preventDefault(); save() } },
      el('div', { class: 'foglio cards' }, el('label', { class: 'campo' }, el('b', {}, _('Titolo', 'Title')), title), el('label', { class: 'campo' }, el('b', {}, _('Di che cosa si tratta (facoltativo)', 'What it is about (optional)')), about)),
      el('div', { class: 'foglio cards' }, el('div', { class: 'fila' }, el('div', { style: 'flex:1' }, el('h2', {}, _('Chi recita?', 'Who acts?')), count), el('button', { type: 'button', class: 'piano', onclick: () => vai('inventa') }, _('Crea un’altra voce', 'Create another voice'))), el('div', { class: 'actors' }, cards)),
      el('div', { class: 'fila' }, el('button', { class: 'tasto', type: 'submit' }, p ? _('Salva', 'Save') : _('Crea e scrivi il copione', 'Create and write the script')), el('button', { type: 'button', class: 'bordo', onclick: () => { form = null; vai('studio', p ? nomeP : null) } }, _('Annulla', 'Cancel'))))];
}

/* A button that plays something and becomes Stop while it plays. `source` may take a while: the voice could have to record it first. */
function playButton(text, label, source, wait) {
  const b = el('button', { type: 'button', class: 'bordo listento', 'aria-label': label });
  const rest = () => { b.dataset.on = ''; b.disabled = false; b.replaceChildren(el('span', { 'aria-hidden': 'true' }, '▶'), text) };
  b.onclick = prova(async () => {
    if (b.dataset.on) { zitto(); rest(); return }
    try { if (wait) { b.disabled = true; b.replaceChildren(wait) } const url = await source(); if (!url || !b.isConnected) return rest(); b.disabled = false; b.dataset.on = 1; b.replaceChildren(el('span', { 'aria-hidden': 'true' }, '■'), _('Ferma', 'Stop')); suona(null, url, t => { if (t == null || !b.isConnected) rest() }) } catch (e) { rest(); throw e }
  });
  rest(); return b;
}
/* The sample of a voice in a tone: the one of its page, recorded now when it is missing. */
const sampleOf = (v, tone, l) => Object.entries(v.provini || {}).find(([, x]) => x.tono === tone && x.lingua === l);
function toneSample(r) {
  const v = voiceOf(r.voce), l = r.lingua || v.lingua, url = () => { const f = sampleOf(voiceOf(r.voce), r.tono, l); return f && `/voce/${v.nome}/p_${f[0]}?${f[1].quando}` }, there = !!url();
  return playButton(there ? _(`Ascolta ${bello(v.nome)}, ${nomeTono(r.tono).toLowerCase()}`, `Hear ${bello(v.nome)}, ${nomeTono(r.tono).toLowerCase()}`) : _(`Registra un’anteprima di questo tono`, `Record a preview of this tone`), _('Anteprima di voce e tono', 'Preview of voice and tone'), async () => {
    if (!url()) { const n = S.n_errore; await api('provino', { voce: v.nome, lingua: l, righe: [{ tono: r.tono, testo: esempi(l, r.tono)[0], seed: null }] }); do { await new Promise(f => setTimeout(f, 400)); await guarda() } while (S.titolo || S.coda); if (S.n_errore !== n) return null; T = await api('tutto') }
    return url();
  }, there ? null : _('Registro l’anteprima…', 'Recording the preview…'));
}

/* ---- the script ---- */
let draft = null, editing = null;
const newLine = (voce, over = {}) => ({ id: Math.random().toString(16).slice(2, 10), voce, tono: 'neutro', indicazione: '', testo: '', lingua: '', pausa: .45, velocita: 1, altezza: 0, volume: 0, takes: [], scelto: null, ...over });
/* In a dialogue the next line belongs to whoever spoke before the last one. */
const nextSpeaker = () => { const c = castOf(P), r = P.righe, last = r.at(-1)?.voce, before = r.findLast(x => x.voce !== last)?.voce; return before && c.includes(before) ? before : last && c.length > 1 && !before ? c.find(x => x !== last) : last || c[0] || T.voci[0].nome };

/* Who, how, what: the three choices of a line, the same for a new one and for one to change. */
function lineChoices(r, changed, enter) {
  const box = el('div', { class: 'choices' });
  const draw = () => {
    const cast = castOf(P); if (voiceOf(r.voce) && !cast.includes(r.voce)) cast.push(r.voce);
    const pick = (k, x) => { r[k] = x; box.style.setProperty('--v', inchiostro(r.voce)); changed(); draw() };
    const who = el('div', { class: 'speakers', role: 'group', 'aria-label': _('Chi parla', 'Who speaks') }, cast.map(n => el('button', { type: 'button', style: `--v:${inchiostro(n)}`, 'aria-pressed': String(n === r.voce), onclick: () => pick('voce', n) }, figura(voiceOf(n).personaggio), bello(n))));
    const how = el('div', { class: 'tonepick', role: 'group', 'aria-label': _('Tono', 'Tone') }, Object.keys(T.toni).map(t => el('button', { type: 'button', 'aria-pressed': String(t === r.tono), onclick: () => pick('tono', t) }, maschera(t), nomeTono(t))));
    const focus = box.contains(document.activeElement) ? [...box.querySelectorAll('button')].indexOf(document.activeElement) : -1;
    metti(box, el('div', { class: 'step' }, el('b', {}, _('Chi parla?', 'Who speaks?')), who), el('div', { class: 'step' }, el('b', {}, _('Con che tono?', 'In what tone?')), how, toneNotice(), voiceOf(r.voce) ? el('div', {}, toneSample(r)) : null));
    if (focus >= 0) box.querySelectorAll('button')[focus]?.focus();
  };
  box.style.setProperty('--v', inchiostro(r.voce)); draw();
  const text = el('textarea', { class: 'battutalibera', rows: 2, value: r.testo, placeholder: _('Scrivi la battuta', 'Write the line'), oninput: () => { r.testo = text.value; alza(text); changed() }, onkeydown: e => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); enter() } } });
  const direction = el('input', { value: r.indicazione, placeholder: _('Per esempio: tired but amused, slow', 'For example: tired but amused, slow'), oninput: () => { r.indicazione = direction.value; changed() } });
  const language = scelta([['', _('Quella della voce', 'The voice’s own')], ...lingue()], r.lingua || '', { onchange: () => { r.lingua = language.value; changed(); draw() } });
  return el('div', { class: 'line-editor' }, box, el('label', { class: 'step' }, el('b', {}, _('Che cosa dice?', 'What do they say?')), text),
    el('details', {}, el('summary', {}, _('Altre regolazioni', 'More settings')), el('div', { class: 'cards' }, el('div', { class: 'comelodice' }, el('label', { class: 'campo' }, el('b', {}, _('Lingua', 'Language')), language), el('label', { class: 'campo' }, el('b', {}, _('Indicazione per chi recita', 'Direction for the actor')), direction)), el('div', { class: 'fini' }, FINI().map(d => cursore(d, r[d.k], v => { r[d.k] = v; changed() }))), el('p', { class: 'aiuto letto' }))));
}

function riga(r) {
  const open = editing === r.id, v = voiceOf(r.voce), i = P.righe.indexOf(r), at = () => P.righe.indexOf(r);
  const move = d => () => { const i = at(), j = i + d; if (j < 0 || j >= P.righe.length) return; P.righe.splice(i, 1); P.righe.splice(j, 0, r); salva(); disegna(); $(`#r${r.id} .${d < 0 ? 'up' : 'down'}`)?.focus() };
  const remove = () => { const f = () => { P.righe.splice(at(), 1); if (editing === r.id) editing = null; salva(); disegna() }; r.takes.length ? conferma(_('Togliere questa battuta?', 'Remove this line?'), _('Anche le sue versioni registrate escono dal progetto.', 'Its takes leave the project too.'), _('Togli', 'Remove'), async () => f()) : f() };
  const close = () => { editing = null; disegna(); $(`#r${r.id} .change`)?.focus() }, change = () => { zitto(); editing = r.id; disegna(); const t = $(`#r${r.id} textarea`); t.focus(); t.setSelectionRange(t.value.length, t.value.length) };
  const rec = el('button', { class: 'bordo rec', onclick: prova(() => genera([r.id])) }, _('Registra', 'Record'));
  const c = el('li', { class: 'battuta' + (open ? ' open' : ''), id: 'r' + r.id, style: `--v:${inchiostro(r.voce)}` });
  c.append(v ? figura(v.personaggio) : el('div', { class: 'figura' }), el('div', { class: 'body' },
    open ? lineChoices(r, () => { salva(); takes(r, c) }, close) : [el('p', { class: 'speaker' }, el('b', {}, v ? bello(r.voce) : r.voce ? bello(r.voce) + _(' (voce eliminata)', ' (deleted voice)') : _('Scegli una voce', 'Choose a voice')), el('span', { class: 'withtone' }, maschera(r.tono), nomeTono(r.tono)), r.indicazione ? el('span', { class: 'aiuto' }, r.indicazione) : null), el('p', { class: 'said dire' }, r.testo || _('Battuta vuota', 'Empty line'))],
    el('div', { class: 'takes' }),
    el('div', { class: 'fila tools' }, open ? el('button', { class: 'tasto', onclick: close }, _('Fatto', 'Done')) : null, rec, open ? null : el('button', { class: 'piano change', onclick: change }, _('Modifica', 'Edit')), el('button', { class: 'piano up', disabled: !i, 'aria-label': _('Sposta su', 'Move up'), title: _('Sposta su', 'Move up'), onclick: move(-1) }, '↑'), el('button', { class: 'piano down', disabled: i === P.righe.length - 1, 'aria-label': _('Sposta giù', 'Move down'), title: _('Sposta giù', 'Move down'), onclick: move(1) }, '↓'), el('button', { class: 'piano', onclick: remove }, _('Togli', 'Remove')))));
  takes(r, c); return c;
}
/* A line at rest shows the take in use; while it is open, all of them. */
function takes(r, c = $('#r' + r.id)) {
  if (!c) return; const open = editing === r.id, read = c.querySelector('.letto'); if (read) read.textContent = r.detto ? _('Verrà letto così: ', 'It will be read as: ') + r.detto : '';
  const usa = (t, elimina) => prova(async () => { await invia(); unisci(await api('take', { nome: nomeP, riga: r.id, file: t.file, elimina })); if ($('#esporta')) metti($('#esporta'), exportRow()) });
  const nasce = S.titolo && S.ora === r.id ? el('div', { class: 'take', id: 'nasce' }, tratto(onda, { fermo: 1, w: 240, h: 60, punto: 0 }), el('small', {}, _('Sta recitando', 'Acting'))) : null, chosen = r.takes.find(t => t.file === r.scelto);
  const rec = c.querySelector('.rec'); if (rec) rec.textContent = r.takes.length ? _('Registra ancora', 'Record again') : _('Registra', 'Record');
  const one = (t, i) => { const s = t.file === r.scelto, x = t.errore; return el('div', { class: 'take' + (s && open ? ' scelto' : '') + (t.attuale ? '' : ' vecchio'), title: _('Seme ', 'Seed ') + t.seme },
    tratto(t.segno, { w: 240, h: 60, etichetta: _('Ascolta la versione ', 'Listen to take ') + (i + 1), suona: () => `/ascolta/${nomeP}/${r.id}/${t.file}?${r.velocita}_${r.altezza}_${r.volume}_${encodeURIComponent(JSON.stringify(voiceOf(r.voce)?.tuning || 0))}` }),
    el('small', { class: x == null ? null : x > .08 ? 'male' : 'bene', title: t.sentito ? _('Ho sentito: ', 'Heard: ') + t.sentito : null }, x == null ? num(t.durata) + ' s' : x > .08 ? _('Parole diverse', 'Words differ') : _('Parole giuste', 'Words match')),
    open ? el('button', { disabled: s, onclick: usa(t, false) }, s ? _('Scelto', 'Chosen') : _('Usa', 'Use')) : null, open ? el('button', { 'aria-label': _('Elimina', 'Delete'), title: _('Elimina', 'Delete'), onclick: usa(t, true) }, '×') : null) };
  c.querySelector('.takes').replaceChildren(...(open ? r.takes : chosen ? [chosen] : []).map(t => one(t, r.takes.indexOf(t))), ...(nasce ? [nasce] : []), ...(!open && chosen && !chosen.attuale ? [el('span', { class: 'aiuto' }, _('È cambiata: registrala di nuovo.', 'It changed: record it again.'))] : []), ...(!open && r.takes.length > 1 ? [el('span', { class: 'aiuto' }, _(`${r.takes.length} versioni`, `${r.takes.length} takes`))] : []));
}

function composer() {
  draft ??= newLine(nextSpeaker());
  const add = prova(async () => { if (!draft.testo.trim()) { $('#composer textarea').focus(); throw Error(_('Scrivi che cosa deve dire.', 'Type what it should say.')) } draft.testo = draft.testo.trim(); P.righe.push(draft); draft = null; salva(); disegna(); const t = $('#composer textarea'); t.focus({ preventScroll: true }); $('#composer').scrollIntoView({ block: 'end', behavior: 'smooth' }) });
  return el('section', { class: 'foglio', id: 'composer' }, el('div', { class: 'fila' }, el('h2', { style: 'flex:1' }, P.righe.length ? _('Prossima battuta', 'Next line') : _('Scrivi la prima battuta', 'Write the first line')), el('button', { class: 'piano', onclick: pasteScript }, _('Incolla un testo già pronto', 'Paste a text you already have'))),
    lineChoices(draft, () => {}, add), el('div', { class: 'fila' }, el('button', { class: 'tasto', onclick: add }, _('Aggiungi al copione', 'Add to the script')), el('span', { class: 'aiuto' }, _('Oppure premi Invio', 'Or press Enter'))));
}

/* A ready text: names are optional, and what was understood is shown before adding it. */
function readScript(text, first) {
  const same = (a, b) => a.trim().toLowerCase() === b.trim().toLowerCase(), tones = Object.keys(T.toni), unknown = new Set(); let who = first; const lines = [];
  for (const raw of text.split('\n')) {
    const t = raw.trim(); if (!t) continue; let tone = 'neutro', say = t;
    const m = t.match(/^([^:()]{1,60}?)\s*(?:\(([^)]*)\))?\s*:\s+(.+)$/s), v = m && T.voci.find(v => same(bello(v.nome), m[1]) || same(v.nome, m[1]));
    if (v) { who = v.nome; say = m[3]; const k = m[2] && tones.find(k => same(k, m[2]) || same(nomeTono(k), m[2])); if (k) tone = k; lines.push(newLine(who, { tono: tone, testo: say, indicazione: m[2] && !k ? m[2].trim() : '' })); continue }
    if (m && m[1].split(' ').length <= 3) unknown.add(m[1].trim());
    lines.push(newLine(who, { testo: say }));
  }
  return { lines, unknown: [...unknown] };
}
function pasteScript() {
  const cast = castOf(P), a = bello(cast[0] || T.voci[0].nome), b = bello(cast[1] || cast[0] || T.voci[0].nome);
  const area = el('textarea', { rows: 8, 'aria-label': _('Testo', 'Text'), oninput: () => look() }), found = el('p', { role: 'status', class: 'aiuto' });
  const look = () => { const { lines, unknown } = readScript(area.value, cast[0] || T.voci[0].nome), n = {}; lines.forEach(l => n[l.voce] = (n[l.voce] || 0) + 1);
    found.replaceChildren(lines.length ? linesText(lines.length) + ': ' + Object.entries(n).map(([k, x]) => `${bello(k)} ${x}`).join(', ') + '.' : _('Una riga per battuta. Se non scrivi il nome, continua a parlare chi parlava prima.', 'One line per row. Without a name, whoever was speaking goes on.'), ...(unknown.length ? [el('br'), el('b', {}, _('Non trovo queste voci: ', 'These voices are missing: ') + unknown.join(', ') + '.')] : [])) };
  look();
  dialogo(_('Incolla un testo già pronto', 'Paste a text you already have'), [el('p', {}, _('Scrivi chi parla prima dei due punti, e il tono tra parentesi se serve:', 'Write who speaks before the colon, and the tone in brackets if needed:')), el('pre', { class: 'codice' }, EN ? `${a}: Good morning everyone.\n${b} (angry): Who knocked at the door?` : `${a}: Buongiorno a tutti.\n${b} (arrabbiato): Chi ha bussato alla porta?`), area, found], _('Aggiungi al copione', 'Add to the script'), async () => {
    const { lines } = readScript(area.value, cast[0] || T.voci[0].nome); if (!lines.length) throw Error(_('Non c’è ancora nessuna battuta.', 'There are no lines yet.'));
    P.righe.push(...lines); P.cast = castOf(P); draft = null; salva(); disegna();
  });
}

function projectPage() {
  const cast = castOf(P), edit = () => { form = null; vai('studio', '+edit') };
  queueMicrotask(conta);
  return [el('button', { class: 'piano back', onclick: () => vai('studio') }, _('‹ Tutti i progetti', '‹ All projects')),
    el('div', { class: 'testata' }, el('div', {}, el('h1', {}, titleOf()), P.description ? el('p', { class: 'aiuto about' }, P.description) : null), el('div', { class: 'troupe', 'aria-label': _('Voci del progetto', 'Voices of the project') }, cast.map(n => el('button', { class: 'member', title: _('Modella ', 'Shape ') + bello(n), onclick: () => vai('shape', n) }, figura(voiceOf(n).personaggio), el('small', {}, bello(n))))), el('button', { class: 'bordo', onclick: edit }, _('Modifica titolo e voci', 'Edit title and voices'))),
    P.righe.length ? el('div', { class: 'foglio bar' }, el('button', { class: 'tasto', id: 'bGenera', onclick: prova(async () => { await invia(); await genera(mancanti().map(r => r.id)) }) }), el('button', { class: 'bordo', id: 'bMonta', onclick: prova(monta) }, _('Ascolta tutto', 'Listen to it all')), el('span', { style: 'flex:1' }), el('span', { id: 'esporta', class: 'fila' }, exportRow())) : null,
    P.righe.length ? el('ol', { class: 'foglio copione' }, P.righe.map(riga)) : null, editing ? null : composer(),
    el('details', { class: 'foglio' }, el('summary', {}, _('Come registrare, ed eliminare il progetto', 'How to record, and deleting the project')), el('div', { class: 'cards' }, recordingOptions(), el('div', {}, el('button', { class: 'bordo pericolo', onclick: () => conferma(_(`Eliminare «${titleOf()}»?`, `Delete “${titleOf()}”?`), _('Finisce nel cestino dell’app.', 'It goes to the app’s bin.'), _('Elimina', 'Delete'), async () => { clearTimeout(timer); sporco = false; await api('elimina_progetto', { nome: nomeP }); P = nomeP = draft = null; await carica(); vai('studio') }) }, _('Elimina progetto', 'Delete project')))))];
}
function recordingOptions() {
  const o = P.opzioni, check = el('input', { type: 'checkbox', checked: o.verifica, onchange: () => { o.verifica = check.checked; salva() } });
  return el('div', { class: 'griglia' }, cursore({ etichetta: _('Versioni per ogni battuta', 'Takes for each line'), min: 1, max: 8, passo: 1, base: 2 }, o.take, v => { o.take = v; salva() }), S.orecchio ? el('div', {}, el('label', { class: 'spunta' }, check, _('Controlla le parole', 'Check the words')), el('p', { class: 'aiuto' }, _('Riascolta ogni versione e sceglie la più fedele al testo.', 'Listens back to every take and picks the most faithful.'))) : null);
}
